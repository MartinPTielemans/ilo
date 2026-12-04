use std::cmp::Reverse;
use std::sync::Arc;

use gpui::{
    Context, ElementId, FontWeight, ParentElement, SharedString, Styled, div, prelude::*, px, rgba,
};

use crate::button::{Weight, button};
use crate::cell::{Cell, LIST_WIDTH, Look};
use crate::handoff::{HandoffBar, Move, NEEDS_YOU, needing};
use crate::model::{self, AgentState, AgentSummary as Agent, Ask, Tier};
use crate::tokens::{Theme, radius, size, space, text};
use crate::view::WovenShell;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Deny,
    Task(Tier),
}

#[derive(Debug, PartialEq)]
pub struct Row<'a> {
    pub agents: Vec<&'a Agent>,
    pub needs_you: bool,
}

pub fn row(agents: &[Agent]) -> Option<Row<'_>> {
    let mut active: Vec<&Agent> = (agents.iter())
        .filter(|agent| agent.state != AgentState::Idle)
        .collect();
    active.sort_by_key(|agent| Reverse(agent.state));
    let needs_you = active.first()?.state.needs_you();
    Some(Row {
        agents: active,
        needs_you,
    })
}

pub fn attention(agent: &Agent) -> bool {
    match agent.state {
        AgentState::Handoff => true,
        AgentState::Waiting => agent.ask.is_some(),
        AgentState::Idle | AgentState::Working => false,
    }
}

pub fn cue(agent: &Agent) -> &'static str {
    match agent.state {
        _ if attention(agent) => NEEDS_YOU,
        AgentState::Idle => "",
        AgentState::Working => "working",
        AgentState::Waiting | AgentState::Handoff => "waiting",
    }
}

pub fn needs_you(agents: &[Agent]) -> Option<String> {
    needing(agents.iter().filter(|agent| attention(agent)).count())
}

pub fn asked(name: &str, ask: &Ask) -> String {
    format!("{name} needs {}", ask.lift.label())
}

pub const NEVER_SEES: &str = "Never sees passwords or cookies";

pub const ANSWERS: [(&str, Weight); 2] = [("Deny", Weight::Ghost), ("This task", Weight::Strong)];

pub fn answer_of(label: &str, ask: &Ask) -> Answer {
    match label {
        "Deny" => Answer::Deny,
        _ => Answer::Task(ask.lift),
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drawer {
    open: Option<Arc<str>>,
}

impl Drawer {
    pub fn open(&self) -> Option<&str> {
        self.open.as_deref()
    }

    pub fn toggle(&mut self, agent: &Arc<str>) {
        self.open = match self.open.as_ref() == Some(agent) {
            true => None,
            false => Some(agent.clone()),
        };
    }

    pub fn close(&mut self) {
        self.open = None;
    }

    pub fn follow(&mut self, agents: &[Agent]) {
        let shown = (self.open.as_ref()).is_some_and(|open| {
            (agents.iter()).any(|agent| agent.id == *open && agent.state != AgentState::Idle)
        });
        if !shown {
            self.open = None;
        }
    }
}

fn id_of(kind: &str, agent: &Agent) -> ElementId {
    ElementId::Name(format!("woven-{kind}-{}", agent.id).into())
}

impl WovenShell {
    pub(crate) fn agents_foot(
        &self,
        theme: &'static Theme,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Div> {
        let agents = &self.snapshot().agents;
        let row = row(agents)?;
        let handoff = self.handoff().cloned();
        let summary = needs_you(agents)
            .filter(|_| handoff.is_none())
            .map(|summary| {
                div()
                    .px(px(space::CELL_PAD))
                    .text_size(px(text::CUE))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgba(theme.signal))
                    .child(summary)
            });
        let open = self.drawer().open().map(str::to_string);
        let entries = row.agents.into_iter().map(|agent| {
            let id = agent.id.clone();
            let opened = open.as_deref() == Some(agent.id.as_ref());
            let color = match attention(agent) {
                true => theme.signal,
                false => theme.ink3,
            };
            let cell = Cell::new(
                id_of("agent", agent),
                theme,
                LIST_WIDTH,
                model::monogram(&agent.name),
                SharedString::from(agent.name.to_string()),
            )
            .cue(cue(agent), color)
            .look(match opened {
                true => Look::Lifted,
                false => Look::Plain,
            })
            .on_click(cx.listener(move |shell, _, _, cx| shell.agent_pressed(&id, cx)));
            let handing = (handoff.as_ref()).filter(|handoff| handoff.agent == agent.id);
            div()
                .flex()
                .flex_col()
                .gap(px(space::LIST_GAP))
                .child(cell)
                .when_some(handing, |entry, handoff| {
                    let line = (agent.handover.as_ref())
                        .map(|handover| handover.line.to_string())
                        .unwrap_or_default();
                    let shell = cx.entity().downgrade();
                    entry.child(
                        HandoffBar::new(
                            theme,
                            agent.name.to_string(),
                            line,
                            handoff.phase,
                            move |step: Move, _, cx| {
                                shell
                                    .update(cx, |shell, cx| shell.handoff_move(step, cx))
                                    .ok();
                            },
                        )
                        .stacked(LIST_WIDTH),
                    )
                })
                .when_some(agent.ask.as_ref(), |entry, ask| {
                    entry.child(self.ask_card(theme, agent, ask, cx))
                })
                .when(opened, |entry| {
                    entry.child(self.log_drawer(theme, agent, cx))
                })
        });
        Some(
            div()
                .flex_none()
                .mt(px(space::FOOT))
                .flex()
                .flex_col()
                .gap(px(space::LIST_GAP))
                .children(summary)
                .children(entries),
        )
    }

    fn ask_card(
        &self,
        theme: &'static Theme,
        agent: &Agent,
        ask: &Ask,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let buttons = ANSWERS.map(|(label, weight)| {
            let (id, answer) = (agent.id.clone(), answer_of(label, ask));
            button(id_of(label, agent), theme, label, weight)
                .on_click(cx.listener(move |shell, _, _, cx| shell.answer(&id, answer, cx)))
        });
        div()
            .w(px(LIST_WIDTH))
            .p(px(space::CARD_PAD))
            .flex()
            .flex_col()
            .gap(px(space::LIST_GAP))
            .rounded(px(radius::CARD))
            .bg(rgba(theme.well))
            .shadow(vec![crate::cell::line(theme.well_line)])
            .child(
                div()
                    .text_size(px(text::LABEL))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgba(theme.ink))
                    .child(asked(&agent.name, ask)),
            )
            .child(
                div()
                    .text_size(px(text::RIBBON))
                    .text_color(rgba(theme.ink2))
                    .child(SharedString::from(ask.line.to_string())),
            )
            .child(
                div()
                    .text_size(px(text::CUE))
                    .text_color(rgba(theme.ink3))
                    .child(NEVER_SEES),
            )
            .child(
                div()
                    .mt(px(space::LIST_GAP))
                    .flex()
                    .justify_end()
                    .gap(px(space::LIST_GAP))
                    .children(buttons),
            )
    }

    fn log_drawer(
        &self,
        theme: &'static Theme,
        agent: &Agent,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let lines: Vec<String> = (agent.log.iter().take(size::LOG_LINES))
            .map(model::ActivityEntry::line)
            .collect();
        let empty = lines.is_empty();
        let watch = {
            let id = agent.id.clone();
            button(id_of("thread", agent), theme, "Open Thread", Weight::Quiet)
                .on_click(cx.listener(move |shell, _, _, cx| shell.open_workspace(&id, cx)))
        };
        let stop = {
            let id = agent.id.clone();
            button(id_of("stop", agent), theme, "Stop", Weight::Plain)
                .on_click(cx.listener(move |shell, _, _, cx| shell.stop_agent(&id, cx)))
        };
        div()
            .w(px(LIST_WIDTH))
            .px(px(space::CELL_PAD))
            .flex()
            .flex_col()
            .gap(px(space::LIST_GAP))
            .text_size(px(text::CUE))
            .text_color(rgba(theme.ink2))
            .when(empty, |drawer| {
                drawer.child(div().text_color(rgba(theme.ink3)).child("Nothing yet"))
            })
            .children(lines.into_iter().map(|line| div().truncate().child(line)))
            .child(
                div()
                    .mt(px(space::LIST_GAP))
                    .flex()
                    .justify_end()
                    .gap(px(space::LIST_GAP))
                    .child(watch)
                    .child(stop),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agent(id: &str, state: AgentState) -> Agent {
        Agent::new(id, id, state)
    }

    #[test]
    fn the_row_vanishes_when_every_agent_is_idle() {
        assert_eq!(row(&[]), None);
        let mut agents = vec![
            agent("claude", AgentState::Idle),
            agent("codex", AgentState::Idle),
        ];
        assert_eq!(row(&agents), None);
        agents[1].state = AgentState::Working;
        let shown = row(&agents).expect("a working agent shows the row");
        assert_eq!(shown.agents.len(), 1);
        assert!(!shown.needs_you);
        agents[1].state = AgentState::Idle;
        assert_eq!(row(&agents), None);
    }

    #[test]
    fn a_handover_leads_then_a_wait_then_work_in_their_given_order() {
        let agents = [
            agent("a", AgentState::Working),
            agent("b", AgentState::Waiting),
            agent("c", AgentState::Handoff),
            agent("d", AgentState::Working),
            agent("e", AgentState::Idle),
        ];
        let shown = row(&agents).unwrap();
        let ids: Vec<&str> = shown.agents.iter().map(|agent| agent.id.as_ref()).collect();
        assert_eq!(ids, ["c", "b", "a", "d"]);
        assert!(shown.needs_you);
    }

    #[test]
    fn each_state_says_its_own_cue() {
        let asking = Agent {
            ask: Some(Ask {
                line: "Sending a message as you isn't part of Work on pages.".into(),
                lift: Tier::Full,
            }),
            ..agent("a", AgentState::Waiting)
        };
        assert_eq!(cue(&asking), "Needs you");
        assert_eq!(cue(&agent("a", AgentState::Waiting)), "waiting");
        assert_eq!(cue(&agent("a", AgentState::Working)), "working");
        assert_eq!(cue(&agent("a", AgentState::Handoff)), "Needs you");
        let ask = asking.ask.as_ref().unwrap();
        assert_eq!(asked("Claude", ask), "Claude needs Full access");
        assert_eq!(answer_of("Deny", ask), Answer::Deny);
        assert_eq!(answer_of("This task", ask), Answer::Task(Tier::Full));
    }

    #[test]
    fn only_a_guard_ask_or_a_handover_needs_you_in_amber() {
        let asking = Agent {
            ask: Some(Ask {
                line: "Post the comment “Ship it” on pull request 4792.".into(),
                lift: Tier::Full,
            }),
            ..agent("a", AgentState::Waiting)
        };
        assert!(attention(&asking));
        assert!(attention(&agent("b", AgentState::Handoff)));
        assert!(!attention(&agent("c", AgentState::Waiting)));
        assert!(!attention(&agent("d", AgentState::Working)));
        let agents = [asking, agent("d", AgentState::Working)];
        assert_eq!(needs_you(&agents).as_deref(), Some("1 needs you"));
        assert_eq!(needs_you(&agents[1..]), None);
        for agent in &agents {
            assert_ne!(cue(agent), "Guard");
        }
    }

    #[test]
    fn the_drawer_toggles_and_closes_when_its_agent_rests() {
        let mut drawer = Drawer::default();
        let id: Arc<str> = "a".into();
        drawer.toggle(&id);
        assert_eq!(drawer.open(), Some("a"));
        drawer.follow(&[agent("a", AgentState::Working)]);
        assert_eq!(drawer.open(), Some("a"));
        drawer.follow(&[agent("a", AgentState::Idle)]);
        assert_eq!(drawer.open(), None);
        drawer.toggle(&id);
        drawer.toggle(&id);
        assert_eq!(drawer.open(), None);
    }
}
