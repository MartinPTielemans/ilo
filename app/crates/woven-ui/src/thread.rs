use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    App, Context, Entity, FocusHandle, Focusable, FontWeight, KeyDownEvent, Render, SharedString,
    Window, div, prelude::*, px, rgba,
};
use woven_text_input::TextInput;

use crate::agents_row::cue;
use crate::button::{Weight, button, icon_button};
use crate::cell::{line, monogram};
use crate::field::{ComposerState, Effort, ModelChoice, PILLS, Pill};
use crate::glass;
use crate::handoff::{Handoff, HandoffBar, Move, hairline};
use crate::icon::{Icon, icon};
use crate::layout::Rect;
use crate::model::{self, AgentSummary, SurfaceStyle, Tier};
use crate::tokens::{Theme, radius, size, space, text};
use crate::view::theme_of;

pub const CONVERSATION: f32 = 0.4;
pub const MIN_CONVERSATION: f32 = 360.;
pub const TILE_GAP: f32 = 12.;
pub const PAD: f32 = 16.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presence {
    Quiet,
    Workspace,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Speaker {
    You,
    Agent,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Message {
    pub from: Speaker,
    pub text: Arc<str>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    pub tab: u64,
    pub title: Arc<str>,
    pub host: Arc<str>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Thread {
    pub agent: AgentSummary,
    pub messages: Vec<Message>,
    pub tiles: Vec<Tile>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ThreadAction {
    Send {
        prompt: String,
        model: ModelChoice,
        effort: Effort,
        tier: Tier,
    },
    Tile(u64, Move),
    Stop,
    Close,
}

pub trait ThreadHost {
    fn thread(&self, agent: &str, action: ThreadAction, cx: &mut App);
}

pub fn tile_move(tab: u64, yours: &[u64]) -> (Move, &'static str) {
    match yours.contains(&tab) {
        true => (Move::HandBack, "Hand Back"),
        false => (Move::StepIn, "Step In"),
    }
}

pub fn layout(width: f32, height: f32) -> (Rect, Rect) {
    let left = (width * CONVERSATION).max(MIN_CONVERSATION).min(width);
    let conversation = Rect {
        x: 0.,
        y: 0.,
        width: left,
        height,
    };
    let tiles = Rect {
        x: left,
        y: 0.,
        width: (width - left).max(0.),
        height,
    };
    (conversation, tiles)
}

pub fn grid(count: usize, area: Rect) -> Vec<Rect> {
    if count == 0 {
        return Vec::new();
    }
    let columns = match count {
        1 => 1,
        2..=4 => 2,
        _ => 3,
    };
    let rows = count.div_ceil(columns);
    let inner = |extent: f32, cells: usize| {
        (extent - 2. * PAD - (cells - 1) as f32 * TILE_GAP) / cells as f32
    };
    let (width, height) = (inner(area.width, columns), inner(area.height, rows));
    (0..count)
        .map(|at| Rect {
            x: area.x + PAD + (at % columns) as f32 * (width + TILE_GAP),
            y: area.y + PAD + (at / columns) as f32 * (height + TILE_GAP),
            width,
            height,
        })
        .collect()
}

pub struct ThreadWorkspace {
    host: Rc<dyn ThreadHost>,
    thread: Thread,
    handoff: Option<Handoff>,
    yours: Vec<u64>,
    input: Entity<TextInput>,
    composer: ComposerState,
    surface: SurfaceStyle,
    focus_handle: FocusHandle,
}

impl ThreadWorkspace {
    pub fn new(
        host: Rc<dyn ThreadHost>,
        thread: Thread,
        composer: ComposerState,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| TextInput::new("Reply or steer the agent", cx).multi_line(4));
        let handoff = Handoff::follow(None, std::slice::from_ref(&thread.agent));
        Self {
            host,
            thread,
            handoff,
            yours: Vec::new(),
            input,
            composer,
            surface: SurfaceStyle::default(),
            focus_handle: cx.focus_handle(),
        }
    }

    pub fn thread(&self) -> &Thread {
        &self.thread
    }

    pub fn handoff(&self) -> Option<&Handoff> {
        self.handoff.as_ref()
    }

    pub fn yours(&self) -> &[u64] {
        &self.yours
    }

    pub fn input(&self) -> &Entity<TextInput> {
        &self.input
    }

    pub fn set_thread(&mut self, thread: Thread, surface: SurfaceStyle, cx: &mut Context<Self>) {
        self.handoff = Handoff::follow(self.handoff.take(), std::slice::from_ref(&thread.agent));
        let tabs: Vec<u64> = thread.tiles.iter().map(|tile| tile.tab).collect();
        self.yours.retain(|tab| tabs.contains(tab));
        self.thread = thread;
        self.surface = surface;
        cx.notify();
    }

    fn tell(&self, action: ThreadAction, cx: &mut Context<Self>) {
        self.host.thread(&self.thread.agent.id, action, cx);
    }

    pub fn tile(&mut self, tab: u64, step: Move, cx: &mut Context<Self>) {
        match step {
            Move::StepIn if !self.yours.contains(&tab) => self.yours.push(tab),
            Move::HandBack => self.yours.retain(|yours| *yours != tab),
            Move::StepIn => {}
            Move::Stop => return self.stop(cx),
        }
        if let Some(handoff) = self.handoff.as_ref().filter(|handoff| handoff.tab == tab) {
            self.handoff = Some(handoff.step(step));
        }
        self.tell(ThreadAction::Tile(tab, step), cx);
        cx.notify();
    }

    pub fn handoff_move(&mut self, step: Move, cx: &mut Context<Self>) {
        if let Some(handoff) = self.handoff.clone() {
            self.tile(handoff.tab, step, cx);
        }
    }

    pub fn stop(&mut self, cx: &mut Context<Self>) {
        self.yours.clear();
        self.tell(ThreadAction::Stop, cx);
        cx.notify();
    }

    pub fn close(&mut self, cx: &mut Context<Self>) {
        self.tell(ThreadAction::Close, cx);
    }

    pub fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.input.read(cx).text().trim().to_string();
        let Some(model) = self.composer.model().cloned() else {
            return;
        };
        if typed.is_empty() {
            return;
        }
        let composer = self.composer.composer;
        self.tell(
            ThreadAction::Send {
                prompt: typed,
                model,
                effort: composer.effort,
                tier: composer.tier,
            },
            cx,
        );
        self.input
            .update(cx, |input, cx| input.reset("".into(), window, cx));
    }

    pub fn choose(&mut self, pill: Pill, at: usize, cx: &mut Context<Self>) {
        self.composer.choose(pill, at);
        cx.notify();
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keys = &event.keystroke;
        if self.input.read(cx).composing() {
            return;
        }
        match (keys.key.as_str(), keys.modifiers.shift) {
            ("enter", false) => self.send(window, cx),
            ("escape", _) if self.composer.menu.is_some() => {
                self.composer.menu = None;
                cx.notify();
            }
            ("escape", _) => self.close(cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    fn header(&self, theme: &'static Theme, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let agent = &self.thread.agent;
        div()
            .flex_none()
            .h(px(size::SPACE_HEADER))
            .flex()
            .items_center()
            .gap(px(space::CELL_GAP))
            .child(monogram(
                theme,
                size::ICON + 4.,
                model::monogram(&agent.name),
            ))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .truncate()
                            .text_size(px(text::SPACE))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgba(theme.ink))
                            .child(SharedString::from(agent.name.to_string())),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(text::CUE))
                            .text_color(rgba(match agent.state.amber() {
                                true => theme.signal,
                                false => theme.ink3,
                            }))
                            .child(match agent.doing.is_empty() {
                                true => cue(agent).to_string(),
                                false => agent.doing.to_string(),
                            }),
                    ),
            )
            .child(
                button("woven-thread-stop", theme, "Stop", Weight::Plain)
                    .on_click(cx.listener(|view, _, _, cx| view.stop(cx))),
            )
            .child(
                icon_button("woven-thread-close", theme, Icon::Close, "Close Thread")
                    .on_click(cx.listener(|view, _, _, cx| view.close(cx))),
            )
    }

    fn messages(&self, theme: &'static Theme) -> impl IntoElement {
        div()
            .id("woven-thread-messages")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(space::CELL_GAP))
            .py(px(space::SHEET_PAD))
            .children(self.thread.messages.iter().map(|message| {
                let mine = message.from == Speaker::You;
                div().flex().when(mine, |row| row.justify_end()).child(
                    div()
                        .max_w(px(MIN_CONVERSATION - 2. * PAD))
                        .px(px(space::CARD_PAD))
                        .py(px(8.))
                        .rounded(px(radius::CARD))
                        .text_size(px(text::LABEL))
                        .text_color(rgba(theme.ink))
                        .when(mine, |bubble| bubble.bg(rgba(theme.fill2)))
                        .when(!mine, |bubble| {
                            bubble
                                .bg(rgba(theme.well))
                                .shadow(vec![line(theme.well_line)])
                        })
                        .child(SharedString::from(message.text.to_string())),
                )
            }))
    }

    fn composer(&self, theme: &'static Theme, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let menu = self.composer.menu.map(|pill| {
            let chosen = self.composer.chosen(pill);
            div()
                .flex()
                .flex_col()
                .gap(px(space::LIST_GAP))
                .p(px(space::PILL_PAD))
                .rounded(px(radius::CARD))
                .bg(rgba(theme.well))
                .shadow(vec![line(theme.well_line)])
                .children(self.composer.options(pill).into_iter().enumerate().map(
                    |(at, (label, detail))| {
                        div()
                            .id(("woven-thread-option", at))
                            .h(px(size::CELL - 4.))
                            .px(px(space::CELL_PAD))
                            .flex()
                            .items_center()
                            .rounded(px(radius::CELL))
                            .when(at == chosen, |row| row.bg(rgba(theme.fill)))
                            .hover(|row| row.bg(rgba(theme.fill)))
                            .text_size(px(text::LABEL))
                            .text_color(rgba(theme.ink))
                            .child(div().flex_1().child(label))
                            .child(
                                div()
                                    .text_size(px(text::CUE))
                                    .text_color(rgba(theme.ink3))
                                    .child(detail),
                            )
                            .on_click(cx.listener(move |view, _, _, cx| view.choose(pill, at, cx)))
                    },
                ))
        });
        div()
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(space::DETACHED))
            .children(menu)
            .child(
                div()
                    .min_h(px(size::FIELD))
                    .px(px(space::CARD_PAD))
                    .py(px(space::CELL_PAD))
                    .rounded(px(radius::FIELD))
                    .bg(rgba(theme.lift))
                    .shadow(vec![line(theme.lift_line)])
                    .text_size(px(text::LABEL))
                    .text_color(rgba(theme.ink))
                    .child(self.input.clone()),
            )
            .child(div().flex().gap(px(space::DETACHED)).children(
                PILLS.into_iter().enumerate().map(|(at, pill)| {
                    let label = self.composer.label(pill);
                    #[cfg(test)]
                    crate::button::BUILT.with_borrow_mut(|built| built.push(label.clone()));
                    div()
                        .id(("woven-thread-pill", at))
                        .h(px(size::COMPOSER))
                        .px(px(space::CELL_PAD + 3.))
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .rounded(px(radius::PILL))
                        .bg(rgba(theme.fill))
                        .hover(|pill| pill.bg(rgba(theme.fill2)))
                        .text_size(px(text::CUE))
                        .text_color(rgba(theme.ink2))
                        .child(label)
                        .child(icon(Icon::ChevronDown, 11., theme.ink3))
                        .on_click(cx.listener(move |view, _, _, cx| {
                            view.composer.toggle(pill);
                            cx.notify();
                        }))
                }),
            ))
    }

    fn tiles(
        &self,
        theme: &'static Theme,
        area: Rect,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let rects = grid(self.thread.tiles.len(), area);
        let handing = self.handoff.as_ref().map(|handoff| handoff.tab);
        div()
            .absolute()
            .left(px(area.x))
            .top(px(area.y))
            .size_full()
            .children(self.thread.tiles.iter().zip(rects).map(|(tile, rect)| {
                let (step, label) = tile_move(tile.tab, &self.yours);
                let tab = tile.tab;
                let amber = handing == Some(tab);
                div()
                    .absolute()
                    .left(px(rect.x - area.x))
                    .top(px(rect.y - area.y))
                    .w(px(rect.width))
                    .h(px(rect.height))
                    .flex()
                    .flex_col()
                    .rounded(px(radius::CARD))
                    .shadow(match amber {
                        true => hairline(theme).to_vec(),
                        false => glass::shadows(theme),
                    })
                    .child(
                        div()
                            .flex_none()
                            .h(px(size::RIBBON))
                            .px(px(space::CARD_PAD))
                            .flex()
                            .items_center()
                            .gap(px(space::CELL_GAP))
                            .rounded_t(px(radius::CARD))
                            .bg(glass::fill(theme, self.surface))
                            .child(icon(Icon::Globe, size::ICON, theme.ink3))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(px(text::CUE))
                                    .text_color(rgba(theme.ink2))
                                    .child(SharedString::from(tile.host.to_string())),
                            )
                            .child(
                                button(
                                    ("woven-tile", tab),
                                    theme,
                                    label,
                                    match step {
                                        Move::HandBack => Weight::Strong,
                                        _ => Weight::Quiet,
                                    },
                                )
                                .on_click(
                                    cx.listener(move |view, _, _, cx| view.tile(tab, step, cx)),
                                ),
                            ),
                    )
                    .child(div().flex_1())
            }))
    }
}

impl Focusable for ThreadWorkspace {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl Render for ThreadWorkspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = theme_of(window);
        let viewport = window.viewport_size();
        let (conversation, tiles) = layout(viewport.width.into(), viewport.height.into());
        let agent = self.thread.agent.clone();
        let bar = self.handoff.clone().map(|handoff| {
            let line = (agent.handover.as_ref())
                .map(|handover| handover.line.to_string())
                .unwrap_or_default();
            let view = cx.entity().downgrade();
            HandoffBar::new(
                theme,
                agent.name.to_string(),
                line,
                handoff.phase,
                move |step, _, cx| {
                    view.update(cx, |view, cx| view.handoff_move(step, cx)).ok();
                },
            )
            .stacked(conversation.width - 2. * PAD)
        });
        div()
            .id("woven-thread")
            .track_focus(&self.focus_handle)
            .size_full()
            .relative()
            .capture_key_down(cx.listener(Self::key_down))
            .child(
                glass::pane(theme, self.surface, 0.)
                    .absolute()
                    .left_0()
                    .top_0()
                    .w(px(conversation.width))
                    .h(px(conversation.height))
                    .p(px(PAD))
                    .flex()
                    .flex_col()
                    .gap(px(space::CELL_GAP))
                    .child(self.header(theme, cx))
                    .child(self.messages(theme))
                    .children(bar)
                    .child(self.composer(theme, cx)),
            )
            .child(self.tiles(theme, tiles, cx))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{TestAppContext, VisualTestContext};

    use super::*;
    use crate::field::Composer;
    use crate::handoff::Phase;
    use crate::model::{AgentState, Handover};

    fn thread(state: AgentState) -> Thread {
        Thread {
            agent: AgentSummary {
                tab: Some(4),
                doing: "Comparing fares".into(),
                handover: (state == AgentState::Handoff).then(|| Handover {
                    tab: 5,
                    line: "Approve the payment, then hand the tab back.".into(),
                }),
                ..AgentSummary::new("task-1", "Claude", state)
            },
            messages: vec![
                Message {
                    from: Speaker::You,
                    text: "Find the cheapest train to Oslo".into(),
                },
                Message {
                    from: Speaker::Agent,
                    text: "Two options on the screen.".into(),
                },
            ],
            tiles: vec![
                Tile {
                    tab: 4,
                    title: "Fares".into(),
                    host: "rail.example".into(),
                },
                Tile {
                    tab: 5,
                    title: "Checkout".into(),
                    host: "pay.example".into(),
                },
            ],
        }
    }

    fn composer() -> ComposerState {
        ComposerState::new(
            vec![ModelChoice {
                provider: "Anthropic".into(),
                id: "claude-opus-5-5".into(),
                label: "Opus 5.5".into(),
            }],
            Composer::default(),
        )
    }

    #[test]
    fn the_conversation_takes_the_left_and_tiles_fill_the_rest() {
        let (left, right) = layout(1400., 900.);
        assert_eq!(left.width, 560.);
        assert_eq!(left.right(), right.x);
        assert_eq!(right.right(), 1400.);
        let (narrow, rest) = layout(700., 900.);
        assert_eq!(narrow.width, MIN_CONVERSATION);
        assert_eq!(rest.width, 340.);
    }

    #[test]
    fn tiles_grid_without_overlapping_and_inside_their_area() {
        let area = Rect {
            x: 560.,
            y: 0.,
            width: 840.,
            height: 900.,
        };
        assert!(grid(0, area).is_empty());
        assert_eq!(grid(1, area)[0].width, 840. - 2. * PAD);
        for count in 1..=7 {
            let rects = grid(count, area);
            assert_eq!(rects.len(), count);
            for (at, rect) in rects.iter().enumerate() {
                assert!(
                    rect.x >= area.x && rect.right() <= area.right() + 0.01,
                    "{count} {rect:?}"
                );
                assert!(rect.bottom() <= area.bottom() + 0.01);
                for other in &rects[at + 1..] {
                    let apart = rect.right() <= other.x
                        || other.right() <= rect.x
                        || rect.bottom() <= other.y
                        || other.bottom() <= rect.y;
                    assert!(apart, "{rect:?} overlaps {other:?}");
                }
            }
        }
    }

    #[test]
    fn a_tile_offers_step_in_until_you_have_it_then_hand_back() {
        assert_eq!(tile_move(4, &[]), (Move::StepIn, "Step In"));
        assert_eq!(tile_move(4, &[4]), (Move::HandBack, "Hand Back"));
    }

    #[derive(Default)]
    struct Recorder {
        actions: RefCell<Vec<ThreadAction>>,
    }

    impl ThreadHost for Recorder {
        fn thread(&self, agent: &str, action: ThreadAction, _: &mut App) {
            assert_eq!(agent, "task-1");
            self.actions.borrow_mut().push(action);
        }
    }

    fn open(
        state: AgentState,
        cx: &mut TestAppContext,
    ) -> (
        Entity<ThreadWorkspace>,
        Rc<Recorder>,
        &mut VisualTestContext,
    ) {
        cx.update(woven_text_input::bind_keys);
        let host = Rc::new(Recorder::default());
        let thread_host: Rc<dyn ThreadHost> = host.clone();
        let (view, cx) = cx.add_window_view(|_, cx| {
            ThreadWorkspace::new(thread_host, thread(state), composer(), cx)
        });
        cx.update(|window, cx| {
            let focus = view.read(cx).input().focus_handle(cx);
            window.focus(&focus, cx)
        });
        cx.run_until_parked();
        (view, host, cx)
    }

    fn drawn(label: &str, view: &Entity<ThreadWorkspace>, cx: &mut VisualTestContext) -> bool {
        crate::button::BUILT.take();
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        crate::button::BUILT
            .take()
            .iter()
            .any(|built| built == label)
    }

    #[gpui::test]
    fn enter_sends_with_the_composers_model_and_clears_the_reply(cx: &mut TestAppContext) {
        let (view, host, cx) = open(AgentState::Working, cx);
        assert!(drawn("Opus 5.5", &view, cx), "the composer names its model");
        cx.simulate_input("take the earlier one");
        cx.simulate_keystrokes("enter");
        let Some(ThreadAction::Send { prompt, model, .. }) = host.actions.borrow().first().cloned()
        else {
            panic!("nothing was sent");
        };
        assert_eq!(
            (prompt.as_str(), model.label.as_ref()),
            ("take the earlier one", "Opus 5.5")
        );
        assert_eq!(
            view.read_with(cx, |view, cx| view.input().read(cx).text().to_string()),
            ""
        );
        cx.simulate_keystrokes("escape");
        assert_eq!(host.actions.borrow().last(), Some(&ThreadAction::Close));
    }

    #[gpui::test]
    fn the_amber_handoff_steps_in_on_its_tile_and_hands_back(cx: &mut TestAppContext) {
        let (view, host, cx) = open(AgentState::Handoff, cx);
        let phase = |cx: &mut VisualTestContext| {
            view.read_with(cx, |view, _| view.handoff().map(|handoff| handoff.phase))
        };
        assert_eq!(phase(cx), Some(Phase::Asked));
        assert!(drawn("Step In", &view, cx));
        view.update(cx, |view, cx| view.handoff_move(Move::StepIn, cx));
        assert_eq!(phase(cx), Some(Phase::Yours));
        assert_eq!(view.read_with(cx, |view, _| view.yours().to_vec()), [5]);
        assert!(
            drawn("Hand Back", &view, cx),
            "the tile you hold offers a way back"
        );
        view.update(cx, |view, cx| view.tile(5, Move::HandBack, cx));
        view.update(cx, |view, cx| view.tile(4, Move::StepIn, cx));
        view.update(cx, |view, cx| view.stop(cx));
        assert_eq!(
            *host.actions.borrow(),
            [
                ThreadAction::Tile(5, Move::StepIn),
                ThreadAction::Tile(5, Move::HandBack),
                ThreadAction::Tile(4, Move::StepIn),
                ThreadAction::Stop
            ]
        );
        assert!(
            view.read_with(cx, |view, _| view.yours().is_empty()),
            "stopping returns every tab"
        );
        let working = thread(AgentState::Working);
        view.update(cx, |view, cx| {
            view.set_thread(working, SurfaceStyle::Glass, cx)
        });
        assert_eq!(phase(cx), None, "the amber leaves with the handover");
    }
}
