use std::sync::Arc;

use crate::model::{AgentState, AgentSummary as Agent};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Asked,
    Yours,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    StepIn,
    HandBack,
    Stop,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Handoff {
    pub agent: Arc<str>,
    pub tab: u64,
    pub phase: Phase,
}

fn asking(agent: &Agent) -> Option<u64> {
    let handover = agent.handover.as_ref()?;
    (agent.state == AgentState::Handoff).then_some(handover.tab)
}

impl Handoff {
    pub fn follow(current: Option<Handoff>, agents: &[Agent]) -> Option<Handoff> {
        let kept = current.filter(|current| {
            (agents.iter())
                .any(|agent| agent.id == current.agent && asking(agent) == Some(current.tab))
        });
        kept.or_else(|| {
            agents.iter().find_map(|agent| {
                Some(Handoff {
                    agent: agent.id.clone(),
                    tab: asking(agent)?,
                    phase: Phase::Asked,
                })
            })
        })
    }

    pub fn step(&self, step: Move) -> Handoff {
        let phase = match step {
            Move::StepIn => Phase::Yours,
            Move::HandBack | Move::Stop => self.phase,
        };
        Handoff {
            phase,
            ..self.clone()
        }
    }
}

pub const NEEDS_YOU: &str = "Needs you";

pub fn needing(count: usize) -> Option<String> {
    match count {
        0 => None,
        1 => Some("1 needs you".into()),
        count => Some(format!("{count} need you")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Handover;

    fn handing(id: &str, tab: u64) -> Agent {
        Agent {
            handover: Some(Handover {
                tab,
                line: "Enter the code from your phone".into(),
            }),
            ..Agent::new(id, id, AgentState::Handoff)
        }
    }

    #[test]
    fn a_handover_starts_asked_and_vanishes_once_the_agent_has_the_tab_again() {
        let agents = vec![Agent::new("a", "A", AgentState::Working), handing("b", 7)];
        let asked = Handoff::follow(None, &agents).expect("the handover shows");
        assert_eq!(
            asked,
            Handoff {
                agent: "b".into(),
                tab: 7,
                phase: Phase::Asked
            }
        );
        let working = vec![Agent::new("b", "B", AgentState::Working)];
        assert_eq!(Handoff::follow(Some(asked), &working), None);
    }

    #[test]
    fn stepping_in_hands_the_user_the_tab_and_survives_new_snapshots() {
        let agents = vec![handing("b", 7)];
        let asked = Handoff::follow(None, &agents).unwrap();
        let yours = asked.step(Move::StepIn);
        assert_eq!(yours.phase, Phase::Yours);
        let still = Handoff::follow(Some(yours.clone()), &agents);
        assert_eq!(
            still,
            Some(yours.clone()),
            "a new snapshot took the tab back"
        );
        assert_eq!(
            yours.step(Move::HandBack).phase,
            Phase::Yours,
            "the core decides when it ends"
        );
        let moved = vec![handing("b", 8)];
        assert_eq!(
            Handoff::follow(Some(yours), &moved).map(|handoff| (handoff.tab, handoff.phase)),
            Some((8, Phase::Asked)),
            "a new tab is a new handover"
        );
    }

    #[test]
    fn a_waiting_handover_keeps_its_place_ahead_of_a_newer_one() {
        let agents = vec![handing("a", 1), handing("b", 2)];
        let first = Handoff::follow(None, &agents).unwrap();
        let reordered = vec![handing("b", 2), handing("a", 1)];
        assert_eq!(
            Handoff::follow(Some(first.clone()), &reordered),
            Some(first)
        );
    }

    #[test]
    fn the_attention_count_reads_in_words() {
        assert_eq!(needing(0), None);
        assert_eq!(needing(1).as_deref(), Some("1 needs you"));
        assert_eq!(needing(2).as_deref(), Some("2 need you"));
        assert!(!NEEDS_YOU.contains("Guard"));
    }
}
