use std::cell::RefCell;
use std::ffi::c_void;
use std::rc::Rc;

use browser::agents::task::{Card, Dot, TaskAction, Wait};
use browser::agents::{self, Agents, Step};
use browser::log;
use browser::shell::{Command, Shell};
use gpui::{
    AnyWindowHandle, App, Bounds, Entity, TitlebarOptions, WeakEntity, WindowBackgroundAppearance,
    WindowBounds, WindowKind, WindowOptions, point, prelude::*, px, size,
};
use woven_ui::{
    Agent, AgentState, Answer, Ask, CoBrowse, Handover, LogLine, Move, Snapshot, TabInfo,
    WovenShell,
};

use crate::{CX, ns_view, platform};

thread_local! {
    static SHELLS: RefCell<Vec<(*mut c_void, WeakEntity<WovenShell>)>> =
        const { RefCell::new(Vec::new()) };
}

struct Glue {
    shell: WeakEntity<Shell>,
    ui_view: *mut c_void,
}

impl woven_ui::Host for Glue {
    fn select(&self, tab: u64, cx: &mut App) {
        if let Some(shell) = self.shell.upgrade() {
            shell.update(cx, |shell, cx| shell.script_select(tab, cx));
        }
    }

    fn place(&self, panel_width: f32, _: &mut App) {
        unsafe { platform::host_show_reveal(self.ui_view, panel_width.into()) };
    }

    fn focus_agent(&self, agent: &str, _: Option<u64>, cx: &mut App) {
        show_task(agent, cx);
    }

    fn co_browse(&self, split: Option<&CoBrowse>, cx: &mut App) {
        match split {
            Some(split) => {
                log!(
                    "browser: ui2 co-browse {} tab {} share {}",
                    split.agent,
                    split.tab,
                    split.share
                );
                show_task(&split.agent, cx);
            }
            None => {
                log!("browser: ui2 co-browse closed");
                if let Some(shell) = self.shell.upgrade() {
                    shell.update(cx, |shell, cx| shell.close_task(cx));
                }
            }
        }
    }

    fn handoff(&self, agent: &str, tab: u64, step: Move, cx: &mut App) {
        log!("browser: ui2 handoff {agent} tab {tab} {step:?}");
        match step {
            Move::StepIn => show_task(agent, cx),
            Move::HandBack => with_agents(cx, |agents, cx| agents.hand_back(tab, cx)),
            Move::Stop => {}
        }
    }

    fn answer(&self, agent: &str, answer: Answer, cx: &mut App) {
        log!("browser: ui2 access {agent} {answer:?}");
        let agent = agent.to_string();
        with_agents(cx, move |agents, cx| match answer {
            Answer::Task(tier) => _ = agents.task_action(&agent, TaskAction::SetTier(tier), cx),
            Answer::Deny => agents.keep_access(&agent, cx),
        });
    }

    fn stop(&self, agent: &str, cx: &mut App) {
        log!("browser: ui2 stop {agent}");
        let agent = agent.to_string();
        with_agents(cx, move |agents, cx| match agents::is_task(&agent) {
            true => agents.stop_task(&agent, cx),
            false => agents.stop_agent(&agent, cx),
        });
    }
}

fn with_agents(cx: &mut App, change: impl FnOnce(&mut Agents, &mut gpui::Context<Agents>)) {
    if let Some(agents) = agents::global(cx) {
        agents.update(cx, change);
    }
}

fn show_task(agent: &str, cx: &mut App) {
    with_agents(cx, |agents, cx| {
        agents.task_shown(agent, cx);
        cx.notify();
    });
}

const LOG_LINES: usize = 12;

fn log_of(agents: &Agents, agent: &str) -> Vec<LogLine> {
    (agents.activity(agent).take(LOG_LINES))
        .map(|entry| LogLine {
            action: entry.action.as_ref().into(),
            site: entry.site.as_ref().into(),
            refused: entry.refused.as_ref().into(),
        })
        .collect()
}

fn handover_line(step: Step) -> &'static str {
    match step {
        Step::SignIn => "Sign in, then hand the tab back.",
        Step::Files { .. } => "Choose the files, then hand the tab back.",
        Step::Back => "It asks for its tab back.",
        Step::HandOff => "Finish this step, then hand the tab back.",
    }
}

fn card_agent(card: &Card, agents: &Agents) -> Agent {
    let question = card.question.as_ref();
    let state = match (card.dot, card.wait) {
        (Dot::Done | Dot::Ended, _) => AgentState::Idle,
        (Dot::Working, _) => AgentState::Working,
        (Dot::Waiting, Wait::Step(_) | Wait::Paused(_)) if question.is_some() => {
            AgentState::Handoff
        }
        (Dot::Waiting, _) => AgentState::Waiting,
    };
    let ask = match card.wait {
        Wait::Refused(why, Some(lift)) if state == AgentState::Waiting => Some(Ask {
            line: agents::tier::why_line(why, card.tier, "").into(),
            lift,
        }),
        _ => None,
    };
    let handover = question
        .filter(|_| state == AgentState::Handoff)
        .map(|question| Handover {
            tab: question.tab,
            line: match question.why.is_empty() {
                true => handover_line(question.step).into(),
                false => question.why.as_ref().into(),
            },
        });
    Agent {
        id: card.agent.as_ref().into(),
        name: card.name.as_ref().into(),
        state,
        doing: (card.line.as_ref()).unwrap_or(&card.status).as_ref().into(),
        tab: card.last_tab,
        ask,
        handover,
        log: log_of(agents, logged_as(agents, &card.agent)),
    }
}

fn logged_as<'a>(agents: &'a Agents, key: &'a str) -> &'a str {
    (agents.task(key))
        .and_then(|task| task.session.as_ref())
        .map_or(key, |session| session.agent.as_str())
}

fn live_agents(cx: &App) -> Vec<Agent> {
    let Some(agents) = agents::global(cx) else {
        return Vec::new();
    };
    let agents = agents.read(cx);
    let cards = agents.shown_cards(cx);
    let mut live: Vec<Agent> = cards.iter().map(|card| card_agent(card, agents)).collect();
    let outside = (agents.status().into_iter())
        .filter(|status| !cards.iter().any(|card| card.space == status.space))
        .map(|status| {
            let held = status.held.first();
            Agent {
                id: status.agent.as_ref().into(),
                name: status.name.as_ref().into(),
                state: match held {
                    Some(_) => AgentState::Handoff,
                    None => AgentState::Working,
                },
                doing: status.doing.as_ref().into(),
                tab: held.map(|(tab, _)| *tab),
                ask: None,
                handover: held.map(|(tab, why)| Handover {
                    tab: *tab,
                    line: why.as_ref().into(),
                }),
                log: log_of(agents, &status.agent),
            }
        });
    live.extend(outside);
    live
}

fn snapshot(shell: &Shell, cx: &App) -> Snapshot {
    let space = shell.script_space();
    let pinned = shell.pinned();
    let tabs = (shell.script_tabs(space).into_iter())
        .map(|id| TabInfo {
            id,
            title: shell.title(id).as_ref().into(),
            url: shell.page(id).url.as_ref().into(),
            pinned: pinned.contains(&id),
        })
        .collect();
    Snapshot {
        space: shell
            .script_space_name(space)
            .unwrap_or_default()
            .as_ref()
            .into(),
        tabs,
        selected: shell.selected(),
        agents: live_agents(cx),
    }
}

#[cfg(target_os = "macos")]
fn tell_glass(window: &gpui::Window, plate: woven_ui::glass::Plate) -> bool {
    let (at, size) = (plate.bounds.origin, plate.bounds.size);
    unsafe {
        platform::host_set_glass(
            ns_view(window),
            f64::from(at.x),
            f64::from(at.y),
            f64::from(size.width),
            f64::from(size.height),
            f64::from(plate.radius),
            1.,
            !plate.dark,
        )
    }
}

pub fn open(shell: Entity<Shell>, ui_view: *mut c_void, cx: &mut App) -> Option<AnyWindowHandle> {
    #[cfg(target_os = "macos")]
    woven_ui::glass::set_host(tell_glass);
    if !shell.read(cx).script_sidebar_hidden() {
        shell.update(cx, |shell, cx| shell.run(Command::ToggleSidebar, "ui2", cx));
    }
    let glue: Rc<dyn woven_ui::Host> = Rc::new(Glue {
        shell: shell.downgrade(),
        ui_view,
    });
    let first = snapshot(shell.read(cx), cx);
    let width = woven_ui::layout::panel_width(woven_ui::Mode::Rail);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            point(px(0.), px(0.)),
            size(px(width), px(width)),
        ))),
        titlebar: Some(TitlebarOptions {
            title: None,
            appears_transparent: true,
            traffic_light_position: None,
        }),
        kind: WindowKind::PopUp,
        show: false,
        focus: false,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    };
    let window = cx.open_window(options, |_, cx| {
        cx.new(|cx| {
            cx.observe(&shell, |woven: &mut WovenShell, shell, cx| {
                woven.set_snapshot(snapshot(shell.read(cx), cx), cx);
            })
            .detach();
            if let Some(agents) = agents::global(cx) {
                let watched = shell.downgrade();
                cx.observe(&agents, move |woven: &mut WovenShell, _, cx| {
                    if let Some(shell) = watched.upgrade() {
                        woven.set_snapshot(snapshot(shell.read(cx), cx), cx);
                    }
                })
                .detach();
            }
            WovenShell::new(glue, first)
        })
    });
    let window = match window {
        Ok(window) => window,
        Err(error) => {
            log!("browser: ui2 shell couldn't open: {error}");
            return None;
        }
    };
    let view = window.update(cx, |_, window, _| ns_view(window)).ok()?;
    let woven = window.entity(cx).ok()?;
    let width = woven.read(cx).panel_width();
    SHELLS.with_borrow_mut(|all| {
        all.retain(|(each, shell)| *each != ui_view && shell.upgrade().is_some());
        all.push((ui_view, woven.downgrade()));
    });
    unsafe {
        platform::host_add_reveal(ui_view, view, pointer_moved);
        platform::host_show_reveal(ui_view, width.into());
    }
    log!("browser: ui2 shell opened");
    Some(window.into())
}

extern "C" fn pointer_moved(ui_view: *mut c_void, x: f64) {
    let woven = SHELLS.with_borrow(|all| {
        (all.iter())
            .find(|(each, _)| *each == ui_view)
            .and_then(|(_, shell)| shell.upgrade())
    });
    let (Some(woven), Some(cx)) = (woven, CX.with_borrow(Clone::clone)) else {
        return;
    };
    cx.update(|cx| woven.update(cx, |woven, cx| woven.pointer_at(x as f32, cx)));
}
