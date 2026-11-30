use gpui::{App, Context, SharedString};

use super::{Shell, commands::keystroke_label, extensions::keystroke_text};
use crate::agents::Status;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Bar {
    Working {
        agent: SharedString,
        name: SharedString,
        doing: SharedString,
        tab: u64,
    },
    Held {
        name: SharedString,
        why: SharedString,
        tab: u64,
    },
}

impl Bar {
    pub(super) fn name(&self) -> SharedString {
        match self {
            Bar::Working { name, .. } | Bar::Held { name, .. } => name.clone(),
        }
    }
}

const STOP_KEY: &str = "cmd-.";

pub(super) fn bind(cx: &mut App) {
    cx.intercept_keystrokes(|event, _, cx| {
        if crate::dialog::awaits_answer(cx) {
            return;
        }
        let Some(shell) = super::commands::key_shell(cx) else {
            return;
        };
        let keystroke = keystroke_text(&event.keystroke);
        if shell
            .update(cx, |shell, cx| shell.run_agent_key(&keystroke, cx))
            .unwrap_or(false)
        {
            cx.stop_propagation();
        }
    })
    .detach();
}

impl Shell {
    pub fn run_agent_key(&mut self, keystroke: &str, cx: &mut Context<Self>) -> bool {
        if keystroke == STOP_KEY && self.stop_talk(cx) {
            return true;
        }
        let Some(Bar::Working { agent, .. }) = self.agent_bar().filter(|_| keystroke == STOP_KEY)
        else {
            return false;
        };
        self.browser.stop_agent(agent, cx);
        true
    }

    pub fn run_agent_page_key(&mut self, keystroke: &str, cx: &mut Context<Self>) -> bool {
        self.run_agent_key(keystroke, cx)
    }

    pub fn set_agent_status(&mut self, status: Vec<Status>, cx: &mut Context<Self>) {
        if self.agent_status != status {
            self.agent_status = status;
            cx.notify();
        }
    }

    pub fn page_pressed(&mut self, tab: u64, cx: &mut Context<Self>) {
        let Some((space, shown)) = self.agent_page() else {
            return;
        };
        if !space.pinned.contains(&tab) && !space.today.contains(&tab) {
            return;
        }
        let space = space.id;
        if !self.agent_status.iter().any(|each| each.space == space) {
            return;
        }
        log!("browser: agent page pressed in {tab}");
        if self.page_dialogs.contains_key(&tab) {
            return;
        }
        if tab != shown {
            self.task_select(tab, cx);
        }
        self.browser.focus_page(cx);
    }

    pub(super) fn agent_bar(&self) -> Option<Bar> {
        let (space, shown) = self.agent_page()?;
        let status = self
            .agent_status
            .iter()
            .find(|status| status.space == space.id)?;
        let name = status.name.clone();
        if let Some((tab, why)) = status.held.iter().find(|(tab, _)| *tab == shown) {
            return Some(Bar::Held {
                name,
                why: why.clone(),
                tab: *tab,
            });
        }
        let tab = self.agents_at.get(&status.agent).copied()?;
        let doing = status.doing.clone();
        Some(Bar::Working {
            agent: status.agent.clone(),
            name,
            doing,
            tab,
        })
    }

    pub(super) fn held_why(&self, tab: u64) -> Option<SharedString> {
        (self.agent_status.iter())
            .flat_map(|status| status.held.iter())
            .find(|(each, _)| *each == tab)
            .map(|(_, why)| why.clone())
    }
}

pub(super) fn stop_keys() -> String {
    keystroke_label(STOP_KEY)
}
