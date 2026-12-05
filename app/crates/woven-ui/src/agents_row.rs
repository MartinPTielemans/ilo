use std::cmp::Reverse;

use gpui::{
    Context, ElementId, FontWeight, ParentElement, SharedString, Styled, div, prelude::*, px, rgba,
};

use crate::cell::LIST_WIDTH;
use crate::handoff::{NEEDS_YOU, needing};
use crate::icon::{Icon, icon};
use crate::model::{AgentState, AgentSummary as Agent, Ask, Tier};
use crate::thread::short_time;
use crate::tokens::{Theme, space};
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

pub const DONE: &str = "Done";
pub const ROW: f32 = 33.;

pub fn row(agents: &[Agent]) -> Option<Row<'_>> {
    let mut shown: Vec<&Agent> = agents.iter().collect();
    shown.sort_by_key(|agent| (Reverse(attention(agent)), Reverse(agent.state)));
    let needs_you = attention(shown.first()?);
    Some(Row {
        agents: shown,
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

pub fn cue(agent: &Agent) -> String {
    match agent.state {
        _ if attention(agent) => NEEDS_YOU.into(),
        AgentState::Idle => DONE.into(),
        AgentState::Working | AgentState::Waiting | AgentState::Handoff => {
            agent.running.map(short_time).unwrap_or_default()
        }
    }
}

pub fn title(agent: &Agent) -> &str {
    match agent.title.is_empty() {
        true => &agent.name,
        false => &agent.title,
    }
}

pub fn needs_you(agents: &[Agent]) -> Option<String> {
    needing(agents.iter().filter(|agent| attention(agent)).count())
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
        let open = self.workspace().map(str::to_string);
        let entries = row.agents.into_iter().map(|agent| {
            let id = agent.id.clone();
            let amber = attention(agent);
            let lifted = amber || open.as_deref() == Some(agent.id.as_ref());
            let words = title(agent).to_string();
            let cue = cue(agent);
            #[cfg(test)]
            crate::button::BUILT
                .with_borrow_mut(|built| built.extend([words.clone(), cue.clone()]));
            let lead = match (amber, agent.state) {
                (true, _) => div()
                    .flex_none()
                    .size(px(6.))
                    .rounded_full()
                    .bg(rgba(theme.signal)),
                (false, AgentState::Idle) => {
                    div().flex_none().child(icon(Icon::Check, 12., theme.ink3))
                }
                (false, _) => div()
                    .flex_none()
                    .size(px(5.5))
                    .rounded_full()
                    .bg(rgba(theme.ink3)),
            };
            div()
                .id(id_of("agent", agent))
                .w(px(LIST_WIDTH))
                .h(px(ROW))
                .px(px(space::CELL_PAD))
                .flex()
                .items_center()
                .gap(px(8.))
                .rounded(px(10.))
                .cursor_pointer()
                .when(lifted, |cell| {
                    cell.bg(rgba(theme.lift))
                        .shadow(vec![crate::cell::line(theme.lift_line)])
                })
                .when(!lifted, |cell| cell.hover(|cell| cell.bg(rgba(theme.fill))))
                .text_size(px(12.5))
                .font_weight(if lifted {
                    FontWeight::MEDIUM
                } else {
                    FontWeight::NORMAL
                })
                .text_color(rgba(if lifted { theme.ink } else { theme.ink2 }))
                .child(lead)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(SharedString::from(words)),
                )
                .child(
                    div()
                        .flex_none()
                        .text_size(px(11.))
                        .font_weight(if amber {
                            FontWeight::SEMIBOLD
                        } else {
                            FontWeight::NORMAL
                        })
                        .text_color(rgba(if amber { theme.signal } else { theme.ink3 }))
                        .child(SharedString::from(cue)),
                )
                .on_click(cx.listener(move |shell, _, _, cx| shell.agent_pressed(&id, cx)))
        });
        Some(
            div()
                .flex_none()
                .mt(px(space::FOOT))
                .flex()
                .flex_col()
                .gap(px(space::LIST_GAP))
                .children(entries),
        )
    }
}

pub fn asked(name: &str, ask: &Ask) -> String {
    format!("{name} needs {}", ask.lift.label())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agent(id: &str, state: AgentState) -> Agent {
        Agent::new(id, id, state)
    }

    #[test]
    fn finished_threads_stay_listed_and_the_row_needs_an_agent() {
        assert_eq!(row(&[]), None);
        let agents = vec![
            agent("claude", AgentState::Idle),
            agent("codex", AgentState::Working),
        ];
        let shown = row(&agents).expect("finished and working threads both list");
        let ids: Vec<&str> = shown.agents.iter().map(|agent| agent.id.as_ref()).collect();
        assert_eq!(ids, ["codex", "claude"], "work comes before what's done");
        assert!(!shown.needs_you);
    }

    #[test]
    fn whatever_needs_you_leads_then_work_then_done() {
        let asking = Agent {
            ask: Some(Ask {
                line: "Post the comment".into(),
                lift: Tier::Full,
            }),
            ..agent("b", AgentState::Waiting)
        };
        let agents = [
            agent("a", AgentState::Working),
            asking,
            agent("c", AgentState::Handoff),
            agent("e", AgentState::Idle),
            agent("f", AgentState::Waiting),
        ];
        let shown = row(&agents).unwrap();
        let ids: Vec<&str> = shown.agents.iter().map(|agent| agent.id.as_ref()).collect();
        assert_eq!(ids, ["c", "b", "f", "a", "e"]);
        assert!(shown.needs_you);
    }

    #[test]
    fn each_row_says_its_time_done_or_needs_you() {
        let asking = Agent {
            ask: Some(Ask {
                line: "Sending a message as you isn't part of Guard.".into(),
                lift: Tier::Full,
            }),
            ..agent("a", AgentState::Waiting)
        };
        assert_eq!(cue(&asking), "Needs you");
        assert_eq!(cue(&agent("a", AgentState::Handoff)), "Needs you");
        assert_eq!(cue(&agent("a", AgentState::Idle)), "Done");
        let running = Agent {
            running: Some(14),
            ..agent("a", AgentState::Working)
        };
        assert_eq!(cue(&running), "14s");
        assert_eq!(cue(&agent("a", AgentState::Working)), "");
        let titled = Agent {
            title: "Verify Depot CI".into(),
            ..agent("a", AgentState::Working)
        };
        assert_eq!(title(&titled), "Verify Depot CI");
        assert_eq!(title(&agent("Claude", AgentState::Working)), "Claude");
        assert_eq!(
            asked("Claude", asking.ask.as_ref().unwrap()),
            "Claude needs Full access"
        );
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
    }
}
