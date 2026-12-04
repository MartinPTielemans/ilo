use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    App, Context, Entity, FocusHandle, Focusable, FontWeight, KeyDownEvent, MouseButton,
    MouseDownEvent, MouseMoveEvent, Render, ScrollEvent, SharedString, Window, div, prelude::*, px,
    rgba,
};
use woven_text_input::TextInput;

use crate::agents_row::{attention, cue};
use crate::button::{Weight, button, icon_button};
use crate::cell::{line, monogram};
use crate::field::{ComposerState, Effort, ModelChoice, Pill};
use crate::glass;
use crate::handoff::{Handoff, HandoffBar, Move, NEEDS_YOU, Phase, hairline, need_dot, title};
use crate::icon::{Icon, icon};
use crate::layout::Rect;
use crate::model::{self, AgentSummary, Ask, SurfaceStyle, Tier};
use crate::tokens::{Theme, radius, size, space, text};
use crate::view::theme_of;

pub const MIN_CONVERSATION: f32 = 360.;
pub const TRAY: f32 = 296.;
pub const MIN_TRAY: f32 = 220.;
pub const MAX_TRAY: f32 = 540.;
pub const FOCUS_CHAT: f32 = 0.25;
pub const MIN_FOCUS_CHAT: f32 = 280.;
pub const COMPACT_BELOW: f32 = 380.;
pub const TILE_ASPECT: f32 = 0.625;
pub const SPLITTER: f32 = 8.;
pub const TILE_GAP: f32 = 12.;
pub const PAD: f32 = 16.;
pub const BUBBLE: f32 = MIN_CONVERSATION - 2. * PAD;

pub const HAND_BACK: &str = "Hand back ↩";
pub const ESC_TO_RETURN: &str = "Esc to return";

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Approve,
    AlwaysOnSite,
    Deny,
}

pub const VERDICTS: [(Verdict, &str, Weight); 3] = [
    (Verdict::AlwaysOnSite, "Always on site", Weight::Plain),
    (Verdict::Deny, "Deny ⎋", Weight::Quiet),
    (Verdict::Approve, "Approve ↩", Weight::Strong),
];

#[derive(Clone, Debug, PartialEq)]
pub enum ThreadAction {
    Send {
        prompt: String,
        model: ModelChoice,
        effort: Effort,
        tier: Tier,
    },
    Tile(u64, Move),
    Verdict(Verdict),
    CollapseSidebar(bool),
    Stop,
    Close,
}

pub trait ThreadHost {
    fn thread(&self, agent: &str, action: ThreadAction, cx: &mut App);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileFocusState {
    Overview,
    WatchingLive { tab_id: u64 },
    InteractingPaused { tab_id: u64 },
}

pub fn tray_width(wanted: f32, width: f32) -> f32 {
    wanted
        .clamp(MIN_TRAY, MAX_TRAY)
        .min((width - MIN_CONVERSATION).max(0.))
}

pub fn overview(width: f32, height: f32, tray: f32) -> (Rect, Rect) {
    let tray = tray_width(tray, width);
    let chat = Rect {
        x: 0.,
        y: 0.,
        width: width - tray,
        height,
    };
    let tiles = Rect {
        x: chat.right(),
        y: 0.,
        width: tray,
        height,
    };
    (chat, tiles)
}

pub fn focus(width: f32, height: f32) -> (Rect, Rect) {
    let left = (width * FOCUS_CHAT).round().max(MIN_FOCUS_CHAT).min(width);
    let chat = Rect {
        x: 0.,
        y: 0.,
        width: left,
        height,
    };
    let site = Rect {
        x: left,
        y: 0.,
        width: width - left,
        height,
    };
    (chat, site)
}

pub fn compact(chat_width: f32) -> bool {
    chat_width < COMPACT_BELOW
}

pub fn pill_rows(compact: bool) -> &'static [&'static [Pill]] {
    match compact {
        true => &[&[Pill::Model], &[Pill::Effort, Pill::Tier]],
        false => &[&[Pill::Model, Pill::Effort, Pill::Tier]],
    }
}

pub fn live_tiles(count: usize) -> String {
    match count {
        1 => "1 live tile".into(),
        count => format!("{count} live tiles"),
    }
}

pub fn tile_height(tray: f32) -> f32 {
    size::RIBBON + (tray - 2. * PAD) * TILE_ASPECT
}

pub fn tile_cue(tab: u64, handing: Option<u64>, yours: &[u64]) -> Option<(&'static str, bool)> {
    match (handing == Some(tab), yours.contains(&tab)) {
        (true, _) => Some((NEEDS_YOU, true)),
        (false, true) => Some(("Paused", false)),
        (false, false) => None,
    }
}

pub struct ThreadWorkspace {
    host: Rc<dyn ThreadHost>,
    thread: Thread,
    handoff: Option<Handoff>,
    yours: Vec<u64>,
    focused: Option<u64>,
    tray: f32,
    resizing: bool,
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
            focused: None,
            tray: TRAY,
            resizing: false,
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

    pub fn tray(&self) -> f32 {
        self.tray
    }

    pub fn focus_state(&self) -> TileFocusState {
        match self.focused {
            None => TileFocusState::Overview,
            Some(tab_id) if self.yours.contains(&tab_id) => {
                TileFocusState::InteractingPaused { tab_id }
            }
            Some(tab_id) => TileFocusState::WatchingLive { tab_id },
        }
    }

    pub fn guard(&self) -> Option<&Ask> {
        self.thread.agent.ask.as_ref()
    }

    pub fn set_thread(&mut self, thread: Thread, surface: SurfaceStyle, cx: &mut Context<Self>) {
        self.handoff = Handoff::follow(self.handoff.take(), std::slice::from_ref(&thread.agent));
        let tabs: Vec<u64> = thread.tiles.iter().map(|tile| tile.tab).collect();
        self.yours.retain(|tab| tabs.contains(tab));
        self.thread = thread;
        self.surface = surface;
        if self.focused.is_some_and(|tab| !tabs.contains(&tab)) {
            self.leave_focus(cx);
        }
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
            if step == Move::StepIn {
                self.focus_tile(handoff.tab, cx);
            }
            self.tile(handoff.tab, step, cx);
        }
    }

    pub fn focus_tile(&mut self, tab: u64, cx: &mut Context<Self>) {
        if !self.thread.tiles.iter().any(|tile| tile.tab == tab) || self.focused == Some(tab) {
            return;
        }
        if self.focused.replace(tab).is_none() {
            self.tell(ThreadAction::CollapseSidebar(true), cx);
        }
        cx.notify();
    }

    pub fn page_input(&mut self, cx: &mut Context<Self>) {
        if let TileFocusState::WatchingLive { tab_id } = self.focus_state() {
            self.tile(tab_id, Move::StepIn, cx);
        }
    }

    pub fn hand_back(&mut self, cx: &mut Context<Self>) {
        if let TileFocusState::InteractingPaused { tab_id } = self.focus_state() {
            self.tile(tab_id, Move::HandBack, cx);
        }
    }

    pub fn leave_focus(&mut self, cx: &mut Context<Self>) {
        if self.focused.take().is_some() {
            self.tell(ThreadAction::CollapseSidebar(false), cx);
            cx.notify();
        }
    }

    pub fn verdict(&mut self, verdict: Verdict, cx: &mut Context<Self>) {
        if self.guard().is_some() {
            self.tell(ThreadAction::Verdict(verdict), cx);
        }
    }

    pub fn drag_tray(&mut self, x: f32, width: f32, cx: &mut Context<Self>) {
        self.tray = tray_width(width - x, width);
        cx.notify();
    }

    pub fn stop(&mut self, cx: &mut Context<Self>) {
        self.yours.clear();
        self.tell(ThreadAction::Stop, cx);
        cx.notify();
    }

    pub fn close(&mut self, cx: &mut Context<Self>) {
        self.leave_focus(cx);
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
        let empty = self.input.read(cx).text().trim().is_empty();
        let paused = matches!(self.focus_state(), TileFocusState::InteractingPaused { .. });
        match (keys.key.as_str(), keys.modifiers.shift) {
            ("enter", false) if empty && self.guard().is_some() => {
                self.verdict(Verdict::Approve, cx)
            }
            ("enter", false) if empty && paused => self.hand_back(cx),
            ("enter", false) => self.send(window, cx),
            ("escape", _) if self.composer.menu.is_some() => {
                self.composer.menu = None;
                cx.notify();
            }
            ("escape", _) if self.focused.is_some() => self.leave_focus(cx),
            ("escape", _) if self.guard().is_some() => self.verdict(Verdict::Deny, cx),
            ("escape", _) => self.close(cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    fn header(&self, theme: &'static Theme, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let agent = &self.thread.agent;
        let needs_you = attention(agent);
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
                            .text_color(rgba(match needs_you {
                                true => theme.signal,
                                false => theme.ink3,
                            }))
                            .child(match needs_you || agent.doing.is_empty() {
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

    fn messages(&self, theme: &'static Theme, width: f32) -> impl IntoElement {
        let bubble = (width - 2. * PAD).min(BUBBLE);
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
                        .max_w(px(bubble))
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

    fn guard_card(
        &self,
        theme: &'static Theme,
        width: f32,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let ask = self.guard()?;
        let buttons = VERDICTS.map(|(verdict, label, weight)| {
            button(
                ("woven-thread-verdict", verdict as usize),
                theme,
                label,
                weight,
            )
            .on_click(cx.listener(move |view, _, _, cx| view.verdict(verdict, cx)))
        });
        Some(
            div()
                .flex_none()
                .w(px(width))
                .p(px(space::CARD_PAD))
                .flex()
                .flex_col()
                .gap(px(space::CELL_GAP))
                .rounded(px(radius::CARD))
                .bg(rgba(theme.well))
                .shadow(hairline(theme).to_vec())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(space::CELL_GAP))
                        .child(need_dot(theme))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(text::NEED_TITLE))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(rgba(theme.ink))
                                .child(title(&self.thread.agent.name, Phase::Asked)),
                        ),
                )
                .child(
                    div()
                        .px(px(space::CARD_PAD))
                        .py(px(space::CELL_PAD))
                        .rounded(px(radius::CELL))
                        .bg(rgba(theme.fill))
                        .text_size(px(text::LABEL))
                        .text_color(rgba(theme.ink))
                        .child(SharedString::from(ask.line.to_string())),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .justify_end()
                        .gap(px(space::LIST_GAP))
                        .children(buttons),
                ),
        )
    }

    fn composer(
        &self,
        theme: &'static Theme,
        compact: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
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
        let rows = pill_rows(compact).iter().map(|row| {
            div()
                .flex()
                .min_w_0()
                .gap(px(space::DETACHED))
                .children(row.iter().map(|&pill| {
                    let label = self.composer.label(pill);
                    #[cfg(test)]
                    crate::button::BUILT.with_borrow_mut(|built| built.push(label.clone()));
                    div()
                        .id(("woven-thread-pill", pill as usize))
                        .h(px(size::COMPOSER))
                        .min_w_0()
                        .when(compact && pill == Pill::Model, |pill| pill.flex_1())
                        .px(px(space::CELL_PAD + 3.))
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .rounded(px(radius::PILL))
                        .bg(rgba(theme.fill))
                        .hover(|pill| pill.bg(rgba(theme.fill2)))
                        .text_size(px(text::CUE))
                        .text_color(rgba(theme.ink2))
                        .child(div().min_w_0().truncate().child(label))
                        .child(icon(Icon::ChevronDown, 11., theme.ink3))
                        .on_click(cx.listener(move |view, _, _, cx| {
                            view.composer.toggle(pill);
                            cx.notify();
                        }))
                }))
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
            .children(rows)
    }

    fn chat(
        &self,
        theme: &'static Theme,
        area: Rect,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let inner = area.width - 2. * PAD;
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
            .stacked(inner)
        });
        div()
            .absolute()
            .left(px(area.x))
            .top(px(area.y))
            .w(px(area.width))
            .h(px(area.height))
            .p(px(PAD))
            .flex()
            .flex_col()
            .gap(px(space::CELL_GAP))
            .child(self.header(theme, cx))
            .child(self.messages(theme, area.width))
            .children(self.guard_card(theme, inner, cx))
            .children(bar)
            .child(self.composer(theme, compact(area.width), cx))
    }

    fn ribbon(&self, theme: &'static Theme, tile: &Tile) -> gpui::Div {
        div()
            .flex_none()
            .h(px(size::RIBBON))
            .px(px(space::CARD_PAD))
            .flex()
            .items_center()
            .gap(px(space::CELL_GAP))
            .child(icon(Icon::Globe, size::ICON, theme.ink3))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .truncate()
                            .text_size(px(text::CUE))
                            .text_color(rgba(theme.ink))
                            .child(SharedString::from(tile.title.to_string())),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(text::CUE))
                            .text_color(rgba(theme.ink3))
                            .child(SharedString::from(tile.host.to_string())),
                    ),
            )
    }

    fn tray_view(
        &self,
        theme: &'static Theme,
        area: Rect,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let handing = self.handoff.as_ref().map(|handoff| handoff.tab);
        let height = tile_height(area.width);
        let header = live_tiles(self.thread.tiles.len());
        #[cfg(test)]
        crate::button::BUILT.with_borrow_mut(|built| built.push(header.clone()));
        let tiles = self.thread.tiles.iter().map(|tile| {
            let tab = tile.tab;
            let cue = tile_cue(tab, handing, &self.yours).map(|(label, amber)| {
                div()
                    .flex_none()
                    .text_size(px(text::CUE))
                    .text_color(rgba(match amber {
                        true => theme.signal,
                        false => theme.ink3,
                    }))
                    .child(label)
            });
            div()
                .id(("woven-tile", tab))
                .flex_none()
                .h(px(height))
                .flex()
                .flex_col()
                .rounded(px(radius::CARD))
                .bg(rgba(theme.well))
                .shadow(match handing == Some(tab) {
                    true => hairline(theme).to_vec(),
                    false => vec![line(theme.well_line)],
                })
                .cursor_pointer()
                .child(self.ribbon(theme, tile).children(cue))
                .child(div().flex_1())
                .on_click(cx.listener(move |view, _, _, cx| view.focus_tile(tab, cx)))
        });
        div()
            .absolute()
            .left(px(area.x))
            .top(px(area.y))
            .w(px(area.width))
            .h(px(area.height))
            .flex()
            .flex_col()
            .child(
                div()
                    .flex_none()
                    .h(px(size::SPACE_HEADER))
                    .px(px(PAD))
                    .pt(px(PAD))
                    .flex()
                    .items_center()
                    .text_size(px(text::CUE))
                    .text_color(rgba(theme.ink3))
                    .child(header),
            )
            .child(
                div()
                    .id("woven-thread-tray")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p(px(PAD))
                    .flex()
                    .flex_col()
                    .gap(px(TILE_GAP))
                    .children(tiles),
            )
    }

    fn splitter(&self, theme: &'static Theme, at: f32, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("woven-thread-splitter")
            .absolute()
            .left(px(at - SPLITTER / 2.))
            .top_0()
            .w(px(SPLITTER))
            .h_full()
            .cursor_col_resize()
            .flex()
            .justify_center()
            .child(
                div()
                    .w(px(size::SEAM))
                    .h_full()
                    .when(self.resizing, |seam| seam.bg(rgba(theme.fill2))),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|view, _: &MouseDownEvent, _, cx| {
                    view.resizing = true;
                    cx.stop_propagation();
                    cx.notify();
                }),
            )
    }

    fn site(
        &self,
        theme: &'static Theme,
        area: Rect,
        tab: u64,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let paused = self.yours.contains(&tab);
        let amber = self
            .handoff
            .as_ref()
            .is_some_and(|handoff| handoff.tab == tab);
        let tile = self.thread.tiles.iter().find(|tile| tile.tab == tab);
        let state = div()
            .flex_none()
            .text_size(px(text::CUE))
            .text_color(rgba(match amber {
                true => theme.signal,
                false => theme.ink3,
            }))
            .child(match (amber, paused) {
                (true, _) => NEEDS_YOU,
                (false, true) => "Agent paused",
                (false, false) => "Agent working",
            });
        let ribbon = tile
            .map(|tile| self.ribbon(theme, tile))
            .unwrap_or_else(|| div().h(px(size::RIBBON)))
            .child(state)
            .when(paused, |ribbon| {
                ribbon.child(
                    button("woven-thread-hand-back", theme, HAND_BACK, Weight::Strong)
                        .on_click(cx.listener(|view, _, _, cx| view.hand_back(cx))),
                )
            })
            .child(
                button("woven-thread-overview", theme, ESC_TO_RETURN, Weight::Plain)
                    .on_click(cx.listener(|view, _, _, cx| view.leave_focus(cx))),
            );
        div()
            .absolute()
            .left(px(area.x))
            .top(px(area.y))
            .w(px(area.width))
            .h(px(area.height))
            .py(px(PAD))
            .pr(px(PAD))
            .child(
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .rounded(px(radius::CARD))
                    .bg(rgba(theme.well))
                    .shadow(match amber {
                        true => hairline(theme).to_vec(),
                        false => vec![line(theme.well_line)],
                    })
                    .child(ribbon)
                    .child(
                        div()
                            .id("woven-thread-site")
                            .flex_1()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(|view, _: &MouseDownEvent, _, cx| view.page_input(cx)),
                            )
                            .on_scroll(
                                cx.listener(|view, _: &ScrollEvent, _, cx| view.page_input(cx)),
                            ),
                    ),
            )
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
        let (width, height): (f32, f32) = (viewport.width.into(), viewport.height.into());
        let root = div()
            .id("woven-thread")
            .track_focus(&self.focus_handle)
            .size_full()
            .relative()
            .capture_key_down(cx.listener(Self::key_down));
        let pane = glass::pane(theme, self.surface, 0.).absolute().size_full();
        match self.focused {
            Some(tab) => {
                let (chat, site) = focus(width, height);
                root.child(pane)
                    .child(self.chat(theme, chat, cx))
                    .child(self.site(theme, site, tab, cx))
            }
            None => {
                let (chat, tray) = overview(width, height, self.tray);
                root.on_mouse_move(cx.listener(move |view, event: &MouseMoveEvent, _, cx| {
                    match (view.resizing, event.pressed_button) {
                        (true, Some(MouseButton::Left)) => {
                            view.drag_tray(event.position.x.into(), width, cx)
                        }
                        (true, _) => {
                            view.resizing = false;
                            cx.notify();
                        }
                        _ => {}
                    }
                }))
                .on_mouse_up(
                    MouseButton::Left,
                    cx.listener(|view, _, _, cx| {
                        view.resizing = false;
                        cx.notify();
                    }),
                )
                .on_mouse_up_out(
                    MouseButton::Left,
                    cx.listener(|view, _, _, cx| {
                        view.resizing = false;
                        cx.notify();
                    }),
                )
                .child(pane)
                .child(self.chat(theme, chat, cx))
                .child(self.tray_view(theme, tray, cx))
                .child(self.splitter(theme, tray.x, cx))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{TestAppContext, VisualTestContext};

    use super::*;
    use crate::field::Composer;
    use crate::model::{AgentState, Handover};

    fn thread(state: AgentState) -> Thread {
        Thread {
            agent: AgentSummary {
                tab: Some(4),
                doing: "Comparing fares".into(),
                handover: (state == AgentState::Handoff).then(|| Handover {
                    tab: 5,
                    line: "Enter the code from your phone, then hand the tab back.".into(),
                }),
                ask: (state == AgentState::Waiting).then(|| Ask {
                    line: "Post the comment “Looks good, merging after CI” on pull request 4792."
                        .into(),
                    lift: Tier::Full,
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
                Tile {
                    tab: 6,
                    title: "Seats".into(),
                    host: "rail.example".into(),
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
    fn the_overview_keeps_one_chat_and_a_resizable_tile_tray() {
        let (chat, tray) = overview(1400., 900., TRAY);
        assert_eq!(tray.width, 296.);
        assert_eq!(chat.right(), tray.x);
        assert_eq!(tray.right(), 1400.);
        assert_eq!(overview(1400., 900., 900.).1.width, MAX_TRAY);
        assert_eq!(overview(1400., 900., 10.).1.width, MIN_TRAY);
        let (narrow, rest) = overview(800., 900., MAX_TRAY);
        assert_eq!(narrow.width, MIN_CONVERSATION, "the chat never gives way");
        assert_eq!(rest.width, 440.);
        assert!(tile_height(MAX_TRAY) > tile_height(TRAY));
    }

    #[test]
    fn focus_gives_the_site_three_quarters_and_the_chat_a_slim_quarter() {
        let (chat, site) = focus(1424., 900.);
        assert_eq!(chat.width, 356.);
        assert_eq!(site.width, 1068.);
        assert_eq!(site.width / 1424., 0.75);
        assert_eq!(chat.right(), site.x);
        assert_eq!(focus(900., 900.).0.width, MIN_FOCUS_CHAT);
        assert!(compact(chat.width), "a 356 px chat keeps the model in view");
        assert!(compact(379.5));
        assert!(!compact(COMPACT_BELOW));
        assert!(!compact(focus(1600., 900.).0.width));
    }

    #[test]
    fn the_compact_composer_gives_the_model_its_own_row() {
        assert_eq!(pill_rows(true)[0], [Pill::Model]);
        assert_eq!(pill_rows(false), [[Pill::Model, Pill::Effort, Pill::Tier]]);
        for compact in [true, false] {
            let pills: Vec<Pill> = pill_rows(compact)
                .iter()
                .flat_map(|row| row.to_vec())
                .collect();
            assert_eq!(pills, crate::field::PILLS);
        }
    }

    #[test]
    fn the_tray_counts_live_tiles_in_words_and_uses_amber_only_for_attention() {
        assert_eq!(live_tiles(1), "1 live tile");
        assert_eq!(live_tiles(3), "3 live tiles");
        assert!(!live_tiles(3).contains("px"));
        assert_eq!(tile_cue(4, None, &[]), None, "a working tile says nothing");
        assert_eq!(tile_cue(4, None, &[4]), Some(("Paused", false)));
        assert_eq!(tile_cue(5, Some(5), &[]), Some(("Needs you", true)));
        assert_eq!(tile_cue(5, Some(5), &[5]), Some(("Needs you", true)));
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

    fn state(view: &Entity<ThreadWorkspace>, cx: &mut VisualTestContext) -> TileFocusState {
        view.read_with(cx, |view, _| view.focus_state())
    }

    #[gpui::test]
    fn enter_sends_with_the_composers_model_and_clears_the_reply(cx: &mut TestAppContext) {
        let (view, host, cx) = open(AgentState::Working, cx);
        assert!(drawn("Opus 5.5", &view, cx), "the composer names its model");
        assert!(drawn("3 live tiles", &view, cx));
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
    fn a_clicked_tile_focuses_live_pauses_on_touch_and_escape_returns(cx: &mut TestAppContext) {
        let (view, host, cx) = open(AgentState::Working, cx);
        assert_eq!(state(&view, cx), TileFocusState::Overview);
        assert!(!drawn(ESC_TO_RETURN, &view, cx));

        view.update(cx, |view, cx| view.focus_tile(4, cx));
        assert_eq!(state(&view, cx), TileFocusState::WatchingLive { tab_id: 4 });
        assert_eq!(
            *host.actions.borrow(),
            [ThreadAction::CollapseSidebar(true)],
            "focus asks the sidebar to fold away and leaves the agent working"
        );
        assert!(drawn(ESC_TO_RETURN, &view, cx));
        assert!(!drawn(HAND_BACK, &view, cx), "nothing to hand back yet");
        assert!(!drawn("3 live tiles", &view, cx), "the tray steps aside");

        view.update(cx, |view, cx| view.page_input(cx));
        assert_eq!(
            state(&view, cx),
            TileFocusState::InteractingPaused { tab_id: 4 }
        );
        assert_eq!(
            host.actions.borrow().last(),
            Some(&ThreadAction::Tile(4, Move::StepIn))
        );
        assert!(drawn(HAND_BACK, &view, cx));
        view.update(cx, |view, cx| view.page_input(cx));
        assert_eq!(
            host.actions.borrow().len(),
            2,
            "a second touch pauses nothing new"
        );

        cx.simulate_keystrokes("enter");
        assert_eq!(state(&view, cx), TileFocusState::WatchingLive { tab_id: 4 });
        assert_eq!(
            host.actions.borrow().last(),
            Some(&ThreadAction::Tile(4, Move::HandBack))
        );

        view.update(cx, |view, cx| view.focus_tile(6, cx));
        assert_eq!(state(&view, cx), TileFocusState::WatchingLive { tab_id: 6 });
        assert_eq!(
            host.actions.borrow().len(),
            3,
            "switching tiles keeps the sidebar folded"
        );

        cx.simulate_keystrokes("escape");
        assert_eq!(state(&view, cx), TileFocusState::Overview);
        assert_eq!(
            host.actions.borrow().last(),
            Some(&ThreadAction::CollapseSidebar(false))
        );
        assert!(drawn("3 live tiles", &view, cx), "every tile is back");
        cx.simulate_keystrokes("escape");
        assert_eq!(host.actions.borrow().last(), Some(&ThreadAction::Close));
    }

    #[gpui::test]
    fn leaving_a_paused_tile_keeps_it_yours_and_a_vanished_tile_ends_focus(
        cx: &mut TestAppContext,
    ) {
        let (view, host, cx) = open(AgentState::Working, cx);
        view.update(cx, |view, cx| {
            view.focus_tile(6, cx);
            view.page_input(cx);
            view.leave_focus(cx);
        });
        assert_eq!(view.read_with(cx, |view, _| view.yours().to_vec()), [6]);
        view.update(cx, |view, cx| view.focus_tile(6, cx));
        assert_eq!(
            state(&view, cx),
            TileFocusState::InteractingPaused { tab_id: 6 },
            "a tile you hold opens paused"
        );
        let mut fewer = thread(AgentState::Working);
        fewer.tiles.retain(|tile| tile.tab != 6);
        view.update(cx, |view, cx| {
            view.set_thread(fewer, SurfaceStyle::Glass, cx)
        });
        assert_eq!(state(&view, cx), TileFocusState::Overview);
        assert_eq!(
            host.actions.borrow().last(),
            Some(&ThreadAction::CollapseSidebar(false))
        );
        view.update(cx, |view, cx| view.focus_tile(99, cx));
        assert_eq!(state(&view, cx), TileFocusState::Overview);
    }

    #[gpui::test]
    fn the_guard_card_docks_above_the_composer_and_answers_by_key(cx: &mut TestAppContext) {
        let (view, host, cx) = open(AgentState::Waiting, cx);
        for label in ["Approve ↩", "Always on site", "Deny ⎋"] {
            assert!(drawn(label, &view, cx), "{label} is missing");
        }
        cx.simulate_keystrokes("enter");
        cx.simulate_keystrokes("escape");
        view.update(cx, |view, cx| view.verdict(Verdict::AlwaysOnSite, cx));
        assert_eq!(
            *host.actions.borrow(),
            [
                ThreadAction::Verdict(Verdict::Approve),
                ThreadAction::Verdict(Verdict::Deny),
                ThreadAction::Verdict(Verdict::AlwaysOnSite),
            ]
        );
        cx.simulate_input("only the first one");
        cx.simulate_keystrokes("enter");
        assert!(
            matches!(
                host.actions.borrow().last(),
                Some(ThreadAction::Send { .. })
            ),
            "typed words still send"
        );
        let working = thread(AgentState::Working);
        view.update(cx, |view, cx| {
            view.set_thread(working, SurfaceStyle::Glass, cx)
        });
        assert!(!drawn("Approve ↩", &view, cx));
        view.update(cx, |view, cx| view.verdict(Verdict::Approve, cx));
        assert_eq!(host.actions.borrow().len(), 4, "no ask, no verdict");
    }

    #[gpui::test]
    fn dragging_the_splitter_resizes_the_tray_within_bounds(cx: &mut TestAppContext) {
        let (view, _, cx) = open(AgentState::Working, cx);
        assert_eq!(view.read_with(cx, |view, _| view.tray()), TRAY);
        view.update(cx, |view, cx| view.drag_tray(1000., 1400., cx));
        assert_eq!(view.read_with(cx, |view, _| view.tray()), 400.);
        view.update(cx, |view, cx| view.drag_tray(100., 1400., cx));
        assert_eq!(view.read_with(cx, |view, _| view.tray()), MAX_TRAY);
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
        assert_eq!(
            state(&view, cx),
            TileFocusState::InteractingPaused { tab_id: 5 },
            "stepping in opens the tile it asked about"
        );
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
                ThreadAction::CollapseSidebar(true),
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
