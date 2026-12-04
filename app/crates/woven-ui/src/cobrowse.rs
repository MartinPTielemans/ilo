use std::sync::Arc;

use gpui::{
    Context, ElementId, Entity, FontWeight, IntoElement, ParentElement, Render, SharedString,
    Styled, Window, div, prelude::*, px, rgba,
};

use crate::button::{Weight, button};
use crate::cell::monogram;
use crate::handoff::{HandoffBar, Move, hairline};
use crate::layout::Rect;
use crate::model::{self, Agent, AgentState};
use crate::tokens::{Theme, radius, size, space, text};
use crate::view::WovenShell;

pub const SHARE: f32 = 0.5;
pub const MIN_SHARE: f32 = 0.3;
pub const MAX_SHARE: f32 = 0.7;

#[derive(Clone, Debug, PartialEq)]
pub struct CoBrowse {
    pub agent: Arc<str>,
    pub tab: u64,
    pub share: f32,
    pub agent_left: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Panes {
    pub user: Rect,
    pub agent: Rect,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Control {
    Swap,
    Resize(f32),
    Close,
    Stop,
}

fn shown_tab(agent: &Agent) -> Option<u64> {
    (agent.handover.as_ref().map(|handover| handover.tab)).or(agent.tab)
}

impl CoBrowse {
    pub fn open(agent: &Agent) -> Option<CoBrowse> {
        (agent.state != AgentState::Idle).then_some(())?;
        Some(CoBrowse {
            agent: agent.id.clone(),
            tab: shown_tab(agent)?,
            share: SHARE,
            agent_left: false,
        })
    }

    pub fn follow(self, agents: &[Agent]) -> Option<CoBrowse> {
        let agent = agents.iter().find(|agent| agent.id == self.agent)?;
        (agent.state != AgentState::Idle).then_some(())?;
        Some(CoBrowse {
            tab: shown_tab(agent).unwrap_or(self.tab),
            ..self
        })
    }

    pub fn swap(&mut self) {
        self.agent_left = !self.agent_left;
    }

    pub fn resize(&mut self, share: f32) {
        self.share = share.clamp(MIN_SHARE, MAX_SHARE);
    }

    pub fn panes(&self, width: f32, height: f32) -> Panes {
        let agent_width = (width * self.share).round();
        let user_width = width - agent_width;
        let (user_x, agent_x) = match self.agent_left {
            true => (agent_width, 0.),
            false => (0., user_width),
        };
        let pane = |x: f32, width: f32| Rect {
            x,
            y: 0.,
            width,
            height,
        };
        Panes {
            user: pane(user_x, user_width),
            agent: pane(agent_x, agent_width),
        }
    }

    pub fn seam(&self, width: f32) -> f32 {
        let panes = self.panes(width, 0.);
        match self.agent_left {
            true => panes.agent.right(),
            false => panes.user.right(),
        }
    }

    pub fn ribbon(&self, width: f32, height: f32, need: bool) -> Rect {
        let agent = self.panes(width, height).agent;
        let tall = match need {
            true => size::NEED,
            false => size::RIBBON,
        };
        Rect {
            x: agent.x + space::RIBBON_INSET,
            y: agent.bottom() - space::RIBBON_INSET - tall,
            width: agent.width - 2. * space::RIBBON_INSET,
            height: tall,
        }
    }

    pub fn frame(&self, width: f32, height: f32) -> Rect {
        let agent = self.panes(width, height).agent;
        Rect {
            x: agent.x + space::FRAME_INSET,
            y: agent.y + space::FRAME_INSET,
            width: agent.width - 2. * space::FRAME_INSET,
            height: agent.height - 2. * space::FRAME_INSET,
        }
    }
}

pub const CONTROLS: [(Control, &str, Weight); 3] = [
    (Control::Swap, "Swap", Weight::Quiet),
    (Control::Close, "Hide", Weight::Plain),
    (Control::Stop, "Stop", Weight::Plain),
];

fn placed(rect: Rect) -> gpui::Div {
    div()
        .absolute()
        .left(px(rect.x))
        .top(px(rect.y))
        .w(px(rect.width))
        .h(px(rect.height))
}

fn frosted(theme: &Theme, rect: Rect, rounded: f32) -> gpui::Div {
    placed(rect)
        .rounded(px(rounded))
        .bg(rgba(theme.glass_solid))
        .shadow(vec![crate::cell::line(theme.glass_line)])
}

pub struct CoBrowseView {
    shell: Entity<WovenShell>,
}

impl CoBrowseView {
    pub fn new(shell: Entity<WovenShell>, cx: &mut Context<Self>) -> Self {
        cx.observe(&shell, |_, _, cx| cx.notify()).detach();
        Self { shell }
    }

    fn work_ribbon(
        &self,
        theme: &'static Theme,
        agent: &Agent,
        rect: Rect,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let shell = self.shell.clone();
        frosted(theme, rect, radius::RIBBON)
            .pl(px(space::RIBBON_LEFT))
            .pr(px(space::RIBBON_RIGHT))
            .flex()
            .items_center()
            .gap(px(space::RIBBON_GAP))
            .child(monogram(theme, size::ICON, model::monogram(&agent.name)))
            .child(
                div()
                    .flex_none()
                    .text_size(px(text::LABEL))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgba(theme.ink))
                    .child(SharedString::from(agent.name.to_string())),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(text::RIBBON))
                    .text_color(rgba(theme.ink2))
                    .child(SharedString::from(agent.doing.to_string())),
            )
            .children(CONTROLS.map(|(control, label, weight)| {
                let shell = shell.clone();
                button(
                    ElementId::Name(format!("woven-ribbon-{label}").into()),
                    theme,
                    label,
                    weight,
                )
                .on_click(cx.listener(move |_, _, _, cx| {
                    shell.update(cx, |shell, cx| shell.control(control, cx))
                }))
            }))
    }
}

impl Render for CoBrowseView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = crate::view::theme_of(window);
        let viewport = window.viewport_size();
        let (width, height) = (f32::from(viewport.width), f32::from(viewport.height));
        let shell = self.shell.read(cx);
        let layer = div().id("woven-co-browse").size_full().relative();
        let Some(split) = shell.co_browse().cloned() else {
            return layer;
        };
        let Some(agent) = shell.snapshot().agent(&split.agent).cloned() else {
            return layer;
        };
        let handoff = (shell.handoff().cloned()).filter(|handoff| handoff.agent == split.agent);
        let seam = split.seam(width);
        let layer = layer.child(
            placed(Rect {
                x: seam - size::SEAM / 2.,
                y: 0.,
                width: size::SEAM,
                height,
            })
            .bg(rgba(theme.glass_line)),
        );
        match handoff {
            Some(handoff) => {
                let frame = split.frame(width, height);
                let rect = split.ribbon(width, height, true);
                let line = (agent.handover.as_ref())
                    .map(|handover| handover.line.to_string())
                    .unwrap_or_default();
                let target = self.shell.clone();
                let bar = HandoffBar::new(theme, agent.name.to_string(), line, handoff.phase, {
                    move |step: Move, _: &mut Window, cx: &mut gpui::App| {
                        target.update(cx, |shell, cx| shell.handoff_move(step, cx))
                    }
                });
                layer
                    .child(
                        placed(frame)
                            .rounded(px(radius::FRAME))
                            .shadow(hairline(theme).to_vec()),
                    )
                    .child(frosted(theme, rect, radius::NEED).child(bar))
            }
            None => {
                let rect = split.ribbon(width, height, false);
                layer.child(self.work_ribbon(theme, &agent, rect, cx))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Handover;

    fn working(tab: Option<u64>) -> Agent {
        Agent {
            tab,
            doing: "Checking fares".into(),
            ..Agent::new("task-1", "Claude", AgentState::Working)
        }
    }

    #[test]
    fn a_split_opens_only_on_an_active_agent_with_a_tab() {
        assert_eq!(CoBrowse::open(&working(None)), None);
        let idle = Agent {
            state: AgentState::Idle,
            ..working(Some(4))
        };
        assert_eq!(CoBrowse::open(&idle), None);
        let split = CoBrowse::open(&working(Some(4))).expect("a working agent opens a split");
        assert_eq!(
            (split.tab, split.share, split.agent_left),
            (4, SHARE, false)
        );
    }

    #[test]
    fn the_split_follows_a_handover_tab_and_closes_when_the_agent_rests() {
        let split = CoBrowse::open(&working(Some(4))).unwrap();
        let handing = Agent {
            state: AgentState::Handoff,
            handover: Some(Handover {
                tab: 9,
                line: "Sign in".into(),
            }),
            ..working(Some(4))
        };
        let followed = split
            .clone()
            .follow(&[handing])
            .expect("a handoff keeps the split");
        assert_eq!(followed.tab, 9);
        let resting = Agent {
            state: AgentState::Idle,
            ..working(Some(4))
        };
        assert_eq!(split.clone().follow(&[resting]), None);
        assert_eq!(split.follow(&[]), None, "a gone agent left its split open");
    }

    #[test]
    fn the_panes_tile_the_viewport_and_swap_sides() {
        let mut split = CoBrowse::open(&working(Some(4))).unwrap();
        let panes = split.panes(1200., 800.);
        assert_eq!(panes.user.x, 0.);
        assert_eq!(panes.user.right(), panes.agent.x);
        assert_eq!(panes.agent.right(), 1200.);
        assert_eq!(split.seam(1200.), 600.);
        split.swap();
        let swapped = split.panes(1200., 800.);
        assert_eq!(swapped.agent.x, 0.);
        assert_eq!(swapped.agent.right(), swapped.user.x);
        assert_eq!(swapped.user.right(), 1200.);
        split.swap();
        assert_eq!(
            split.panes(1200., 800.),
            panes,
            "swapping twice isn't the way back"
        );
    }

    #[test]
    fn a_resize_keeps_both_panes_usable() {
        let mut split = CoBrowse::open(&working(Some(4))).unwrap();
        split.resize(0.95);
        assert_eq!(split.share, MAX_SHARE);
        split.resize(0.05);
        assert_eq!(split.share, MIN_SHARE);
        split.resize(0.6);
        let panes = split.panes(1000., 700.);
        assert_eq!((panes.agent.width, panes.user.width), (600., 400.));
    }

    #[test]
    fn the_ribbon_floats_inside_the_agents_pane_and_grows_for_a_handover() {
        let mut split = CoBrowse::open(&working(Some(4))).unwrap();
        for agent_left in [false, true] {
            split.agent_left = agent_left;
            let agent = split.panes(1200., 800.).agent;
            let ribbon = split.ribbon(1200., 800., false);
            assert_eq!(ribbon.x - agent.x, space::RIBBON_INSET);
            assert_eq!(agent.right() - ribbon.right(), space::RIBBON_INSET);
            assert_eq!(agent.bottom() - ribbon.bottom(), space::RIBBON_INSET);
            assert_eq!(ribbon.height, size::RIBBON);
            assert_eq!(split.ribbon(1200., 800., true).height, size::NEED);
            let frame = split.frame(1200., 800.);
            assert!(frame.x > agent.x && frame.right() < agent.right());
        }
    }

    #[test]
    fn the_ribbon_always_offers_a_way_out() {
        let controls: Vec<Control> = CONTROLS.iter().map(|(control, ..)| *control).collect();
        assert!(controls.contains(&Control::Close) && controls.contains(&Control::Stop));
    }
}
