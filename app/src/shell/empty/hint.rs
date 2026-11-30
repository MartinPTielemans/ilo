use gpui::{App, Context, div, prelude::*, px};

use super::super::{Command, Shell, commands::ShellHandle, keys::user_keys};
use crate::command_bar;
use crate::tokens::command_bar::HEIGHT as BAR_HEIGHT;
use crate::tokens::shell::empty::{HINT_GAP, WORDS_SIZE};

const BRINGS_IT_BACK: &str = "brings this back anywhere.";

impl Shell {
    pub(in crate::shell) fn show_hint(&mut self, cx: &mut Context<Self>) {
        self.in_hint = true;
        self.hint_keys = Some(cx.observe_keystrokes(|shell, event, _, cx| {
            let key = event.keystroke.key.as_str();
            if ["shift", "control", "alt", "platform", "function"].contains(&key) {
                return;
            }
            shell.in_hint = false;
            let keys = shell.hint_keys.take();
            cx.defer(move |_| drop(keys));
            cx.notify();
        }));
    }

    pub(in crate::shell) fn drop_hint(&mut self) {
        self.in_hint = false;
        self.hint_keys = None;
    }

    pub(in crate::shell) fn landing_hint(
        &self,
        top: f32,
        width: f32,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Div> {
        if !self.in_hint {
            return None;
        }
        let keys = user_keys(cx).label(Command::NewTab)?;
        let palette = self.palette;
        Some(
            div()
                .debug_selector(|| "landing-hint".into())
                .absolute()
                .top(px(top + BAR_HEIGHT + HINT_GAP))
                .left_0()
                .w(px(width))
                .flex()
                .justify_center()
                .text_size(px(WORDS_SIZE))
                .text_color(palette.gray(palette.tertiary()))
                .child(format!("{keys} {BRINGS_IT_BACK}")),
        )
    }

    pub(in crate::shell) fn welcome_hint(
        &self,
        card_top: f32,
        width: f32,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Div> {
        if !self.bar_over_card {
            return None;
        }
        self.landing_hint(self.opened_bar_top(card_top), width, cx)
    }

    pub(in crate::shell) fn opened_bar_top(&self, card_top: f32) -> f32 {
        command_bar::centered_top(f32::from(self.viewport.height)) - card_top
    }
}

pub fn field_typed(cx: &mut App) {
    let Some(shell) = (cx.try_global::<ShellHandle>()).and_then(|handle| handle.0.upgrade()) else {
        return;
    };
    if !shell.read(cx).in_hint {
        return;
    }
    cx.defer(move |cx| {
        shell.update(cx, |shell, cx| {
            shell.drop_hint();
            cx.notify();
        })
    });
}
