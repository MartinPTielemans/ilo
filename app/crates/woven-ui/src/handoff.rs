use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    App, BoxShadow, Div, FontWeight, IntoElement, ParentElement, RenderOnce, SharedString, Styled,
    Window, div, point, prelude::*, px, rgba,
};

use crate::button::{Weight, button};
use crate::model::{AgentState, AgentSummary as Agent};
use crate::tokens::{Theme, radius, size, space, text};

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

pub const AMBER_LINE: u32 = 0x99;

pub fn amber_line(theme: &Theme) -> u32 {
    (theme.signal & !0xFF) | AMBER_LINE
}

pub fn framed(frame: Div, theme: &Theme, amber: bool) -> Div {
    frame.border_1().border_color(rgba(match amber {
        true => amber_line(theme),
        false => theme.well_line,
    }))
}

pub fn amber_card(card: Div, theme: &Theme) -> Div {
    framed(card.bg(rgba(theme.glass_solid)), theme, true)
}

pub fn needs_badge(theme: &Theme, label: &'static str) -> Div {
    div()
        .flex_none()
        .h(px(size::BADGE))
        .px(px(space::PILL_PAD + 2.))
        .flex()
        .items_center()
        .gap(px(5.))
        .rounded(px(size::BADGE / 2.))
        .bg(rgba(theme.signal_halo))
        .text_size(px(text::CUE))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgba(theme.ink))
        .child(
            div()
                .flex_none()
                .size(px(size::STATUS_DOT))
                .rounded(px(size::STATUS_DOT / 2.))
                .bg(rgba(theme.signal)),
        )
        .child(label)
}

pub fn need_dot(theme: &Theme) -> impl IntoElement {
    div()
        .flex_none()
        .size(px(size::NEED_DOT))
        .rounded(px(size::NEED_DOT / 2.))
        .bg(rgba(theme.signal))
        .shadow(vec![BoxShadow {
            color: rgba(theme.signal_halo).into(),
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(size::NEED_HALO),
            inset: false,
        }])
}

pub const NEEDS_YOU: &str = "Needs you";

pub fn needing(count: usize) -> Option<String> {
    match count {
        0 => None,
        1 => Some("1 needs you".into()),
        count => Some(format!("{count} need you")),
    }
}

pub fn title(name: &str, phase: Phase) -> String {
    match phase {
        Phase::Asked => format!("{name} needs you"),
        Phase::Yours => format!("You have {name}’s tab"),
    }
}

pub fn moves(phase: Phase) -> &'static [(Move, &'static str, Weight)] {
    match phase {
        Phase::Asked => &[
            (Move::Stop, "Stop", Weight::Plain),
            (Move::HandBack, "Hand Back", Weight::Quiet),
            (Move::StepIn, "Step In", Weight::Strong),
        ],
        Phase::Yours => &[
            (Move::Stop, "Stop", Weight::Plain),
            (Move::HandBack, "Hand Back", Weight::Strong),
        ],
    }
}

type OnMove = Rc<dyn Fn(Move, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct HandoffBar {
    theme: &'static Theme,
    name: SharedString,
    line: SharedString,
    phase: Phase,
    width: Option<f32>,
    on_move: OnMove,
}

impl HandoffBar {
    pub fn new(
        theme: &'static Theme,
        name: impl Into<SharedString>,
        line: impl Into<SharedString>,
        phase: Phase,
        on_move: impl Fn(Move, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            theme,
            name: name.into(),
            line: line.into(),
            phase,
            width: None,
            on_move: Rc::new(on_move),
        }
    }

    pub fn stacked(mut self, width: f32) -> Self {
        self.width = Some(width);
        self
    }
}

impl RenderOnce for HandoffBar {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let theme = self.theme;
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(px(3.))
            .child(
                div()
                    .truncate()
                    .text_size(px(text::NEED_TITLE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgba(theme.ink))
                    .child(title(&self.name, self.phase)),
            )
            .child(
                div()
                    .truncate()
                    .text_size(px(text::RIBBON))
                    .text_color(rgba(theme.ink2))
                    .child(self.line),
            );
        let buttons = moves(self.phase).iter().map(|&(step, label, weight)| {
            let on_move = self.on_move.clone();
            button(("woven-handoff", step as usize), theme, label, weight)
                .on_click(move |_, window, cx| on_move(step, window, cx))
        });
        match self.width {
            None => div()
                .h(px(size::NEED))
                .pl(px(space::NEED_LEFT))
                .pr(px(space::NEED_RIGHT))
                .flex()
                .items_center()
                .gap(px(space::NEED_GAP))
                .rounded(px(radius::NEED))
                .child(need_dot(theme))
                .child(words)
                .children(buttons),
            Some(width) => amber_card(
                div()
                    .w(px(width))
                    .p(px(space::CARD_PAD))
                    .flex()
                    .flex_col()
                    .gap(px(space::CELL_GAP))
                    .rounded(px(radius::CARD)),
                theme,
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(space::CELL_GAP))
                    .child(need_dot(theme))
                    .child(words),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .justify_end()
                    .gap(px(space::LIST_GAP))
                    .children(buttons),
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Handover;
    use crate::tokens::{DARK, LIGHT};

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
    fn every_phase_has_a_way_out_and_a_way_back() {
        for phase in [Phase::Asked, Phase::Yours] {
            let steps: Vec<Move> = moves(phase).iter().map(|(step, ..)| *step).collect();
            assert!(
                steps.contains(&Move::Stop),
                "{phase:?} can't stop the agent"
            );
            assert!(
                steps.contains(&Move::HandBack),
                "{phase:?} can't hand the tab back"
            );
            let strong = moves(phase)
                .iter()
                .filter(|(.., weight)| *weight == Weight::Strong);
            assert_eq!(strong.count(), 1, "{phase:?} has no single next step");
        }
        assert_eq!(title("Claude", Phase::Asked), "Claude needs you");
    }

    #[test]
    fn the_attention_count_reads_in_words() {
        assert_eq!(needing(0), None);
        assert_eq!(needing(1).as_deref(), Some("1 needs you"));
        assert_eq!(needing(2).as_deref(), Some("2 need you"));
        assert!(!NEEDS_YOU.contains("Guard"));
    }

    #[test]
    fn the_amber_frame_is_the_signal_over_a_solid_card() {
        for theme in [&LIGHT, &DARK] {
            assert_eq!(amber_line(theme) >> 8, theme.signal >> 8);
            assert_eq!(amber_line(theme) & 0xFF, AMBER_LINE);
        }
    }
}
