use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{
    App, Context, Entity, FocusHandle, Focusable, FontWeight, KeyDownEvent, MouseButton,
    NavigationDirection, PathBuilder, Render, SharedString, Window, canvas, div, point, prelude::*,
    px, rgba,
};
use woven_text_input::TextInput;

use crate::button::{Weight, button, icon_button};
use crate::glass;
use crate::icon::{Icon, icon};
use crate::layout::Rect;
use crate::model::{Matches, PageState, SecurityVerdict, SurfaceStyle};
use crate::tokens::{Theme, motion, radius, size, space, text};
use crate::view::theme_of;

pub const MAX_WIDTH: f32 = 560.;
pub const MIN_WIDTH: f32 = 300.;
pub const POPOVER_WIDTH: f32 = 300.;
pub const NOT_SECURE: &str = "Not Secure";
pub const WHISPER: f32 = 22.;
pub const WHISPER_PAD: f32 = 12.;
pub const WHISPER_MIN: f32 = 72.;
pub const WHISPER_MAX: f32 = 240.;
pub const WHISPER_GLYPH: f32 = 8.0;
const PILL_MORPH: Duration = Duration::from_millis(180);
pub const NOTCH_WIDTH: f32 = 56.;
pub const NOTCH_HEIGHT: f32 = 4.;
pub const NOTCH_TOP: f32 = 3.;
pub const HEADER_MIN: f32 = 36.;
pub const HEADER_MAX: f32 = 68.;
pub const REST_TOP: f32 = 10.;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TopBarProbe {
    pub top_center_occupied: bool,
    pub header_height_px: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RestPreference {
    #[default]
    Smart,
    Minimal,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Notch,
    Whisper { top: f32 },
    Pill { top: f32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpaceStep {
    Previous,
    Next,
}

pub fn header_band(header_height_px: f32) -> bool {
    (HEADER_MIN..=HEADER_MAX).contains(&header_height_px)
}

pub fn whisper_top(header_height_px: f32) -> f32 {
    match header_band(header_height_px) {
        true => (header_height_px / 2. - WHISPER / 2.).clamp(8., 22.),
        false => REST_TOP,
    }
}

pub fn pill_top(header_height_px: f32) -> f32 {
    let centre = whisper_top(header_height_px) + WHISPER / 2.;
    (centre - size::PILL / 2.).clamp(6., 14.)
}

pub fn rest(probe: TopBarProbe, preference: RestPreference) -> Shape {
    match (preference, probe.top_center_occupied) {
        (RestPreference::Minimal, _) | (RestPreference::Smart, true) => Shape::Notch,
        (RestPreference::Smart, false) => Shape::Whisper {
            top: whisper_top(probe.header_height_px),
        },
    }
}

pub fn space_step(button: MouseButton) -> Option<SpaceStep> {
    match button {
        MouseButton::Navigate(NavigationDirection::Back) => Some(SpaceStep::Previous),
        MouseButton::Navigate(NavigationDirection::Forward) => Some(SpaceStep::Next),
        _ => None,
    }
}

pub fn whisper_width(host: &str) -> f32 {
    let glyphs = host.chars().count() as f32 * WHISPER_GLYPH;
    (glyphs + 2. * WHISPER_PAD).clamp(WHISPER_MIN, WHISPER_MAX)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Morph {
    Page,
    Find,
    Call,
    Zoom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Popover {
    SiteControls,
    Extensions,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindStep {
    Next,
    Previous,
    Close,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ZoomStep {
    Out,
    In,
    Reset,
}

#[derive(Clone, Debug, PartialEq)]
pub enum CapsuleAction {
    OpenField,
    Back,
    Forward,
    Spaces,
    StepSpace(SpaceStep),
    Find(String),
    FindStep(FindStep),
    Mute(bool),
    Zoom(ZoomStep),
    ShowSecurity,
    BlockAgents(bool),
    Extension(Arc<str>),
}

pub trait CapsuleHost {
    fn capsule(&self, action: CapsuleAction, cx: &mut App);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Capsule {
    finding: bool,
    zooming: bool,
    hovered: bool,
    popover: Option<Popover>,
}

impl Capsule {
    pub fn morph(&self, page: &PageState) -> Morph {
        match (self.finding, page.call.is_some(), self.zooming) {
            (true, ..) => Morph::Find,
            (false, true, _) => Morph::Call,
            (false, false, true) => Morph::Zoom,
            (false, false, false) => Morph::Page,
        }
    }

    pub fn popover(&self) -> Option<Popover> {
        self.popover
    }

    pub fn shape(&self, page: &PageState, probe: TopBarProbe, preference: RestPreference) -> Shape {
        let open = self.hovered || self.popover.is_some() || self.morph(page) != Morph::Page;
        match open {
            true => Shape::Pill {
                top: pill_top(probe.header_height_px),
            },
            false => rest(probe, preference),
        }
    }

    pub fn hover(&mut self, hovered: bool) -> bool {
        let changed = self.hovered != hovered;
        self.hovered = hovered;
        changed
    }

    pub fn find(&mut self) {
        self.finding = true;
        self.popover = None;
    }

    pub fn stop_find(&mut self) {
        self.finding = false;
    }

    pub fn zoomed(&mut self, page: &PageState) {
        self.zooming = page.zoom != 100;
    }

    pub fn toggle(&mut self, popover: Popover) {
        self.popover = match self.popover == Some(popover) {
            true => None,
            false => Some(popover),
        };
    }

    pub fn dismiss(&mut self) -> bool {
        let shown = self.popover.is_some() || self.zooming;
        self.popover = None;
        self.zooming = false;
        shown
    }

    pub fn follow(&mut self, before: &PageState, after: &PageState) {
        if before.host != after.host {
            *self = Capsule {
                finding: self.finding,
                ..Capsule::default()
            };
        }
        if after.zoom == 100 {
            self.zooming = false;
        }
    }
}

pub fn badge(verdict: SecurityVerdict) -> Option<&'static str> {
    match verdict {
        SecurityVerdict::NotSecure => Some(NOT_SECURE),
        SecurityVerdict::Secure | SecurityVerdict::Internal => None,
    }
}

pub const AGENTS_ROW: &str = "Agents on this site";

pub fn agents_value(blocked: bool) -> &'static str {
    match blocked {
        true => "Blocked",
        false => "Allowed",
    }
}

pub fn security_link(verdict: SecurityVerdict) -> Option<&'static str> {
    match verdict {
        SecurityVerdict::Secure => Some("Secure"),
        SecurityVerdict::NotSecure => Some("Not private"),
        SecurityVerdict::Internal => None,
    }
}

pub fn count(matches: Option<Matches>) -> String {
    match matches {
        None => String::new(),
        Some(Matches { of: 0, .. }) => "No matches".into(),
        Some(Matches { at, of }) => format!("{} of {of}", at.min(of).max(1)),
    }
}

pub fn frame(viewport_width: f32, page_left: f32, shape: Shape, host: &str) -> Rect {
    let page = (viewport_width - page_left).max(0.);
    let (y, width, height) = match shape {
        Shape::Notch => (NOTCH_TOP, NOTCH_WIDTH, NOTCH_HEIGHT),
        Shape::Whisper { top } => (top, whisper_width(host).min(page), WHISPER),
        Shape::Pill { top } => (
            top,
            (page - 2. * space::TOP).clamp(MIN_WIDTH.min(page), MAX_WIDTH),
            size::PILL,
        ),
    };
    Rect {
        x: page_left + (page - width) / 2.,
        y,
        width,
        height,
    }
}

fn chevron(back: bool, color: u32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let k = f32::from(bounds.size.width) / 16.;
            let at = |x: f32, y: f32| {
                let x = match back {
                    true => 16. - x,
                    false => x,
                };
                point(bounds.origin.x + px(x * k), bounds.origin.y + px(y * k))
            };
            let mut builder = PathBuilder::stroke(px(1.5 * k));
            builder.add_polygon(&[at(6., 3.5), at(10.5, 8.), at(6., 12.5)], false);
            if let Ok(path) = builder.build() {
                window.paint_path(path, rgba(color));
            }
        },
    )
    .flex_none()
    .size(px(size::ICON))
}

#[derive(Clone, Copy, Debug)]
struct MorphAnim {
    from: f32,
    to: f32,
    started: Instant,
}

impl MorphAnim {
    fn value(self, now: Instant) -> (f32, bool) {
        let elapsed = now.saturating_duration_since(self.started).as_secs_f32();
        let total = PILL_MORPH.as_secs_f32();
        if elapsed >= total {
            return (self.to, false);
        }
        let eased = motion::ease(elapsed / total);
        (self.from + (self.to - self.from) * eased, true)
    }
}

pub struct CapsuleView {
    host: Rc<dyn CapsuleHost>,
    page: PageState,
    title: Arc<str>,
    space: Arc<str>,
    probe: TopBarProbe,
    preference: RestPreference,
    surface: SurfaceStyle,
    capsule: Capsule,
    anim: Option<MorphAnim>,
    open_at: f32,
    query: String,
    find_input: Entity<TextInput>,
    focus_handle: FocusHandle,
}

impl CapsuleView {
    pub fn new(
        host: Rc<dyn CapsuleHost>,
        space: Arc<str>,
        page: PageState,
        cx: &mut Context<Self>,
    ) -> Self {
        let find_input = cx.new(|cx| TextInput::new("Find on page", cx));
        cx.observe(&find_input, |view: &mut Self, input, cx| {
            let typed = input.read(cx).text().to_string();
            if view.capsule.morph(&view.page) == Morph::Find && typed != view.query {
                view.query = typed.clone();
                view.host.capsule(CapsuleAction::Find(typed), cx);
            }
        })
        .detach();
        Self {
            host,
            page,
            title: "".into(),
            space,
            probe: TopBarProbe::default(),
            preference: RestPreference::default(),
            surface: SurfaceStyle::default(),
            capsule: Capsule::default(),
            anim: None,
            open_at: 0.,
            query: String::new(),
            find_input,
            focus_handle: cx.focus_handle(),
        }
    }

    pub fn capsule(&self) -> Capsule {
        self.capsule
    }

    pub fn morph(&self) -> Morph {
        self.capsule.morph(&self.page)
    }

    pub fn shape(&self) -> Shape {
        self.capsule.shape(&self.page, self.probe, self.preference)
    }

    pub fn animating(&self) -> bool {
        self.anim.is_some()
    }

    fn sync_morph(&mut self, was_open: bool) {
        let open = matches!(self.shape(), Shape::Pill { .. });
        if open == was_open {
            return;
        }
        let now = Instant::now();
        let from = match self.anim {
            Some(anim) => anim.value(now).0,
            None => self.open_at,
        };
        let to = match open {
            true => 1.,
            false => 0.,
        };
        self.open_at = from;
        self.anim = Some(MorphAnim {
            from,
            to,
            started: now,
        });
    }

    pub fn set_title(&mut self, title: Arc<str>, cx: &mut Context<Self>) {
        if self.title == title {
            return;
        }
        self.title = title;
        cx.notify();
    }

    pub fn set_probe(
        &mut self,
        probe: TopBarProbe,
        preference: RestPreference,
        cx: &mut Context<Self>,
    ) {
        if self.probe == probe && self.preference == preference {
            return;
        }
        self.probe = probe;
        self.preference = preference;
        cx.notify();
    }

    pub fn hover(&mut self, hovered: bool, cx: &mut Context<Self>) {
        let was = matches!(self.shape(), Shape::Pill { .. });
        if self.capsule.hover(hovered) {
            self.sync_morph(was);
            cx.notify();
        }
    }

    pub fn side_button(&mut self, button: MouseButton, cx: &mut Context<Self>) -> bool {
        let Some(step) = space_step(button) else {
            return false;
        };
        self.host.capsule(CapsuleAction::StepSpace(step), cx);
        true
    }

    pub fn set_page(
        &mut self,
        space: Arc<str>,
        page: PageState,
        surface: SurfaceStyle,
        cx: &mut Context<Self>,
    ) {
        if self.space == space && self.page == page && self.surface == surface {
            return;
        }
        let was = matches!(self.shape(), Shape::Pill { .. });
        self.capsule.follow(&self.page, &page);
        self.space = space;
        self.page = page;
        self.surface = surface;
        self.sync_morph(was);
        cx.notify();
    }

    pub fn start_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let was = matches!(self.shape(), Shape::Pill { .. });
        self.capsule.find();
        self.sync_morph(was);
        let focus = self.find_input.focus_handle(cx);
        window.focus(&focus, cx);
        cx.notify();
    }

    pub fn zoomed(&mut self, cx: &mut Context<Self>) {
        let was = matches!(self.shape(), Shape::Pill { .. });
        self.capsule.zoomed(&self.page);
        self.sync_morph(was);
        cx.notify();
    }

    pub fn act(&mut self, action: CapsuleAction, window: &mut Window, cx: &mut Context<Self>) {
        let was = matches!(self.shape(), Shape::Pill { .. });
        match &action {
            CapsuleAction::FindStep(FindStep::Close) => {
                self.capsule.stop_find();
                self.query.clear();
                self.find_input
                    .update(cx, |input, cx| input.reset("".into(), window, cx));
            }
            CapsuleAction::Zoom(ZoomStep::Reset) => self.capsule.dismiss_zoom(),
            _ => {}
        }
        self.sync_morph(was);
        self.host.capsule(action, cx);
        cx.notify();
    }

    pub fn toggle(&mut self, popover: Popover, cx: &mut Context<Self>) {
        let was = matches!(self.shape(), Shape::Pill { .. });
        self.capsule.toggle(popover);
        self.sync_morph(was);
        cx.notify();
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keys = &event.keystroke;
        let step = match (keys.key.as_str(), keys.modifiers.shift) {
            ("escape", _) if self.morph() == Morph::Find => FindStep::Close,
            ("enter", false) if self.morph() == Morph::Find => FindStep::Next,
            ("enter", true) if self.morph() == Morph::Find => FindStep::Previous,
            ("escape", _) => {
                let was = matches!(self.shape(), Shape::Pill { .. });
                if self.capsule.dismiss() {
                    self.sync_morph(was);
                    cx.stop_propagation();
                    cx.notify();
                }
                return;
            }
            _ => return,
        };
        cx.stop_propagation();
        self.act(CapsuleAction::FindStep(step), window, cx);
    }

    fn on(
        &self,
        action: CapsuleAction,
        cx: &mut Context<Self>,
    ) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static {
        cx.listener(move |view, _, window, cx| view.act(action.clone(), window, cx))
    }

    fn space_pill(
        &self,
        theme: &'static Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .id("woven-capsule-space")
            .flex_none()
            .h(px(size::PILL - 2. * space::PILL_PAD + 4.))
            .pl(px(space::CELL_PAD))
            .pr(px(space::PILL_PAD))
            .flex()
            .items_center()
            .gap(px(4.))
            .rounded(px(radius::PILL))
            .bg(rgba(theme.fill))
            .hover(|pill| pill.bg(rgba(theme.fill2)))
            .text_size(px(text::CUE))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgba(theme.ink))
            .whitespace_nowrap()
            .child(SharedString::from(self.space.to_string()))
            .child(icon(Icon::ChevronDown, 12., theme.ink3))
            .on_click(self.on(CapsuleAction::Spaces, cx))
            .on_mouse_down(Self::BACK, self.step_on(Self::BACK, cx))
            .on_mouse_down(Self::FORWARD, self.step_on(Self::FORWARD, cx))
    }

    const BACK: MouseButton = MouseButton::Navigate(NavigationDirection::Back);
    const FORWARD: MouseButton = MouseButton::Navigate(NavigationDirection::Forward);

    fn step_on(
        &self,
        button: MouseButton,
        cx: &mut Context<Self>,
    ) -> impl Fn(&gpui::MouseDownEvent, &mut Window, &mut App) + 'static {
        cx.listener(move |view, _, _, cx| {
            if view.side_button(button, cx) {
                cx.stop_propagation();
            }
        })
    }

    fn whisper(&self, theme: &'static Theme) -> impl IntoElement + use<> {
        glass::pill_pane(theme, self.surface, radius::PILL)
            .h(px(WHISPER))
            .w(px(whisper_width(&self.page.host)))
            .px(px(WHISPER_PAD))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(text::CUE))
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgba(theme.ink2))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .child(SharedString::from(self.page.host.to_string())),
            )
    }

    fn notch(&self, theme: &'static Theme) -> impl IntoElement + use<> {
        div()
            .w(px(NOTCH_WIDTH))
            .h(px(NOTCH_HEIGHT))
            .rounded(px(NOTCH_HEIGHT / 2.))
            .bg(rgba(theme.ink4))
    }

    fn travel(
        &self,
        theme: &'static Theme,
        id: &'static str,
        back: bool,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        #[cfg(test)]
        crate::button::BUILT.with_borrow_mut(|built| built.push(id.into()));
        let (action, enabled) = match back {
            true => (CapsuleAction::Back, self.page.can_back),
            false => (CapsuleAction::Forward, self.page.can_forward),
        };
        let color = match enabled {
            true => theme.ink2,
            false => theme.ink4,
        };
        div()
            .id(id)
            .flex_none()
            .size(px(size::BUTTON - 4.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px((size::BUTTON - 4.) / 2.))
            .when(enabled, |button| {
                button
                    .hover(|button| button.bg(rgba(theme.fill)))
                    .on_click(self.on(action, cx))
            })
            .child(chevron(back, color))
            .into_any_element()
    }

    fn page_row(&self, theme: &'static Theme, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        let title = (!self.title.is_empty()).then(|| {
            div()
                .min_w_0()
                .truncate()
                .text_color(rgba(theme.ink3))
                .child(SharedString::from(format!("· {}", self.title)))
        });
        let host = div()
            .id("woven-capsule-host")
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .gap(px(4.))
            .text_size(px(text::LABEL))
            .text_color(rgba(theme.ink2))
            .child(
                div()
                    .flex_none()
                    .font_weight(FontWeight::MEDIUM)
                    .child(SharedString::from(self.page.host.to_string())),
            )
            .children(title)
            .on_click(self.on(CapsuleAction::OpenField, cx));
        let site = match badge(self.page.security) {
            Some(words) => div()
                .id("woven-capsule-not-secure")
                .flex_none()
                .h(px(size::BADGE + 4.))
                .px(px(space::CELL_PAD))
                .flex()
                .items_center()
                .rounded(px(radius::PILL))
                .bg(rgba(theme.alert_wash))
                .text_size(px(text::CUE))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgba(theme.alert))
                .child(words)
                .on_click(cx.listener(|view, _, _, cx| view.toggle(Popover::SiteControls, cx)))
                .into_any_element(),
            None => icon_button("woven-capsule-tune", theme, Icon::Tune, "Site Controls")
                .on_click(cx.listener(|view, _, _, cx| view.toggle(Popover::SiteControls, cx)))
                .into_any_element(),
        };
        let extensions = (!self.page.extensions.is_empty()).then(|| {
            icon_button(
                "woven-capsule-extensions",
                theme,
                Icon::Puzzle,
                "Extensions",
            )
            .on_click(cx.listener(|view, _, _, cx| view.toggle(Popover::Extensions, cx)))
            .into_any_element()
        });
        let mut row = vec![
            self.travel(theme, "woven-capsule-back", true, cx),
            self.travel(theme, "woven-capsule-forward", false, cx),
            site,
            host.into_any_element(),
        ];
        row.extend(extensions);
        row.push(self.space_pill(theme, cx).into_any_element());
        row
    }

    fn find_row(&self, theme: &'static Theme, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        vec![
            icon(Icon::Search, size::ICON, theme.ink3).into_any_element(),
            div()
                .flex_1()
                .min_w_0()
                .text_size(px(text::LABEL))
                .text_color(rgba(theme.ink))
                .child(self.find_input.clone())
                .into_any_element(),
            div()
                .flex_none()
                .text_size(px(text::CUE))
                .text_color(rgba(theme.ink3))
                .child(count(self.page.matches))
                .into_any_element(),
            icon_button("woven-find-up", theme, Icon::ArrowUp, "Previous")
                .on_click(self.on(CapsuleAction::FindStep(FindStep::Previous), cx))
                .into_any_element(),
            icon_button("woven-find-down", theme, Icon::ArrowDown, "Next")
                .on_click(self.on(CapsuleAction::FindStep(FindStep::Next), cx))
                .into_any_element(),
            icon_button("woven-find-close", theme, Icon::Close, "Close Find")
                .on_click(self.on(CapsuleAction::FindStep(FindStep::Close), cx))
                .into_any_element(),
        ]
    }

    fn call_row(&self, theme: &'static Theme, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        let call = self.page.call.unwrap_or_default();
        let (shape, words) = match (call.camera, call.muted) {
            (true, _) => (Icon::Camera, "On a call"),
            (false, true) => (Icon::MicOff, "Muted"),
            (false, false) => (Icon::Mic, "Microphone on"),
        };
        let label = match call.muted {
            true => "Unmute",
            false => "Mute",
        };
        vec![
            icon(shape, size::ICON, theme.ink2).into_any_element(),
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(text::LABEL))
                .text_color(rgba(theme.ink2))
                .child(format!("{words} · {}", self.page.host))
                .into_any_element(),
            button("woven-call-mute", theme, label, Weight::Quiet)
                .on_click(self.on(CapsuleAction::Mute(!call.muted), cx))
                .into_any_element(),
        ]
    }

    fn zoom_row(&self, theme: &'static Theme, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        vec![
            icon(Icon::Zoom, size::ICON, theme.ink2).into_any_element(),
            div()
                .flex_1()
                .text_size(px(text::LABEL))
                .text_color(rgba(theme.ink))
                .child(format!("{}%", self.page.zoom))
                .into_any_element(),
            button("woven-zoom-out", theme, "−", Weight::Plain)
                .on_click(self.on(CapsuleAction::Zoom(ZoomStep::Out), cx))
                .into_any_element(),
            button("woven-zoom-in", theme, "+", Weight::Plain)
                .on_click(self.on(CapsuleAction::Zoom(ZoomStep::In), cx))
                .into_any_element(),
            button("woven-zoom-reset", theme, "Reset", Weight::Quiet)
                .on_click(self.on(CapsuleAction::Zoom(ZoomStep::Reset), cx))
                .into_any_element(),
        ]
    }

    fn popover_rows(
        &self,
        theme: &'static Theme,
        popover: Popover,
        cx: &mut Context<Self>,
    ) -> Vec<gpui::AnyElement> {
        let row = |id: &'static str| {
            div()
                .id(id)
                .h(px(size::CELL))
                .px(px(space::CELL_PAD))
                .flex()
                .items_center()
                .gap(px(space::CELL_GAP))
                .rounded(px(radius::CELL))
                .text_size(px(text::LABEL))
                .text_color(rgba(theme.ink))
        };
        match popover {
            Popover::SiteControls => {
                let blocked = self.page.agents_blocked;
                let mut rows = vec![
                    row("woven-site-host")
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(div().flex_1().truncate().child(self.page.host.to_string()))
                        .children(security_link(self.page.security).map(|words| {
                            let color = match self.page.security {
                                SecurityVerdict::NotSecure => theme.alert,
                                _ => theme.ink3,
                            };
                            div()
                                .id("woven-site-security")
                                .flex()
                                .items_center()
                                .text_size(px(text::CUE))
                                .font_weight(FontWeight::NORMAL)
                                .text_color(rgba(color))
                                .child(words)
                                .child(icon(Icon::ChevronRight, 12., color))
                                .on_click(self.on(CapsuleAction::ShowSecurity, cx))
                        }))
                        .into_any_element(),
                ];
                #[cfg(test)]
                crate::button::BUILT.with_borrow_mut(|built| built.push(AGENTS_ROW.into()));
                rows.push(
                    row("woven-site-agents")
                        .hover(|row| row.bg(rgba(theme.fill)))
                        .child(icon(Icon::Agent, size::ICON, theme.ink2))
                        .child(div().flex_1().child(AGENTS_ROW))
                        .child(
                            div()
                                .text_size(px(text::CUE))
                                .text_color(rgba(theme.ink3))
                                .child(agents_value(blocked)),
                        )
                        .child(crate::settings::switch(theme, !blocked))
                        .on_click(self.on(CapsuleAction::BlockAgents(!blocked), cx))
                        .into_any_element(),
                );
                rows
            }
            Popover::Extensions => (self.page.extensions.iter().enumerate())
                .map(|(at, name)| {
                    let name = name.clone();
                    div()
                        .id(("woven-extension", at))
                        .h(px(size::CELL))
                        .px(px(space::CELL_PAD))
                        .flex()
                        .items_center()
                        .gap(px(space::CELL_GAP))
                        .rounded(px(radius::CELL))
                        .hover(|row| row.bg(rgba(theme.fill)))
                        .text_size(px(text::LABEL))
                        .text_color(rgba(theme.ink))
                        .child(icon(Icon::Puzzle, size::ICON, theme.ink2))
                        .child(SharedString::from(name.to_string()))
                        .on_click(self.on(CapsuleAction::Extension(name), cx))
                        .into_any_element()
                })
                .collect(),
        }
    }
}

impl CapsuleView {
    pub fn space(&self) -> &str {
        &self.space
    }
}

impl Capsule {
    fn dismiss_zoom(&mut self) {
        self.zooming = false;
    }
}

impl Focusable for CapsuleView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for CapsuleView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = theme_of(window);
        let shape = self.shape();
        let target_open = matches!(shape, Shape::Pill { .. });
        let (t, moving) = match self.anim {
            Some(anim) => {
                let (value, active) = anim.value(Instant::now());
                self.open_at = value;
                if active {
                    window.request_animation_frame();
                } else {
                    self.anim = None;
                    let entity = cx.entity().downgrade();
                    cx.defer(move |cx| _ = entity.update(cx, |_, cx| cx.notify()));
                }
                (value, active)
            }
            None => {
                let resting = match target_open {
                    true => 1.,
                    false => 0.,
                };
                self.open_at = resting;
                (resting, false)
            }
        };
        let rest_shape = rest(self.probe, self.preference);
        let (rest_w, rest_h, rest_top) = match rest_shape {
            Shape::Notch => (NOTCH_WIDTH, NOTCH_HEIGHT, NOTCH_TOP),
            Shape::Whisper { top } => (whisper_width(&self.page.host), WHISPER, top),
            Shape::Pill { top } => (MAX_WIDTH, size::PILL, top),
        };
        let open_top = pill_top(self.probe.header_height_px);
        let top = match moving {
            true => rest_top + (open_top - rest_top) * t,
            false => match shape {
                Shape::Notch => NOTCH_TOP,
                Shape::Whisper { top } | Shape::Pill { top } => top,
            },
        };
        let pill = match (moving, shape) {
            (false, Shape::Notch) => self.notch(theme).into_any_element(),
            (false, Shape::Whisper { .. }) if self.page.host.is_empty() => div().into_any_element(),
            (false, Shape::Whisper { .. }) => self.whisper(theme).into_any_element(),
            (false, Shape::Pill { .. }) => glass::pill_pane(theme, self.surface, radius::PILL)
                .h(px(size::PILL))
                .w_full()
                .max_w(px(MAX_WIDTH))
                .px(px(space::PILL_PAD))
                .flex()
                .items_center()
                .gap(px(space::PILL_GAP))
                .children(match self.morph() {
                    Morph::Page => self.page_row(theme, cx),
                    Morph::Find => self.find_row(theme, cx),
                    Morph::Call => self.call_row(theme, cx),
                    Morph::Zoom => self.zoom_row(theme, cx),
                })
                .into_any_element(),
            (true, _) => {
                let width = rest_w + (MAX_WIDTH - rest_w) * t;
                let height = rest_h + (size::PILL - rest_h) * t;
                let controls = ((t - 0.25) / 0.75).clamp(0., 1.);
                let body = match target_open || t >= 0.4 {
                    true => div()
                        .size_full()
                        .flex()
                        .items_center()
                        .gap(px(space::PILL_GAP))
                        .opacity(controls)
                        .children(match self.morph() {
                            Morph::Page => self.page_row(theme, cx),
                            Morph::Find => self.find_row(theme, cx),
                            Morph::Call => self.call_row(theme, cx),
                            Morph::Zoom => self.zoom_row(theme, cx),
                        })
                        .into_any_element(),
                    false => div()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(px(text::CUE))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgba(theme.ink2))
                        .opacity(1. - controls)
                        .child(SharedString::from(self.page.host.to_string()))
                        .into_any_element(),
                };
                glass::pill_pane(theme, self.surface, radius::PILL)
                    .h(px(height))
                    .w(px(width))
                    .px(px(
                        space::PILL_PAD + (WHISPER_PAD - space::PILL_PAD) * (1. - t)
                    ))
                    .overflow_hidden()
                    .flex()
                    .items_center()
                    .child(body)
                    .into_any_element()
            }
        };
        let pill = div()
            .id("woven-capsule-pill")
            .flex()
            .justify_center()
            .when(matches!(shape, Shape::Pill { .. }) && !moving, |pill| {
                pill.w_full()
            })
            .on_hover(cx.listener(|view, hovered: &bool, _, cx| view.hover(*hovered, cx)))
            .child(pill);
        let popover = self.capsule.popover().map(|popover| {
            div()
                .mt(px(space::DETACHED))
                .w(px(POPOVER_WIDTH))
                .p(px(space::PILL_PAD))
                .flex()
                .flex_col()
                .gap(px(space::LIST_GAP))
                .rounded(px(radius::CARD))
                .bg(glass::fill(theme, self.surface))
                .shadow(glass::shadows(theme))
                .children(self.popover_rows(theme, popover, cx))
        });
        div()
            .id("woven-capsule")
            .track_focus(&self.focus_handle)
            .size_full()
            .pt(px(top))
            .flex()
            .flex_col()
            .items_center()
            .capture_key_down(cx.listener(Self::key_down))
            .child(pill)
            .children(popover)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{TestAppContext, VisualTestContext};

    use super::*;
    use crate::model::Call;

    fn secure() -> PageState {
        PageState {
            host: "nordicbank.example".into(),
            security: SecurityVerdict::Secure,
            ..PageState::default()
        }
    }

    #[test]
    fn only_the_engines_verdict_can_raise_the_red_badge() {
        assert_eq!(badge(SecurityVerdict::NotSecure), Some(NOT_SECURE));
        assert_eq!(badge(SecurityVerdict::Secure), None);
        assert_eq!(badge(SecurityVerdict::Internal), None);
        let plain_http = PageState {
            host: "http://old.example".into(),
            ..PageState::default()
        };
        assert_eq!(
            badge(plain_http.security),
            None,
            "a scheme in the host string is never a verdict"
        );
    }

    #[test]
    fn find_outranks_a_call_which_outranks_zoom() {
        let mut capsule = Capsule::default();
        let mut page = secure();
        assert_eq!(capsule.morph(&page), Morph::Page);
        page.zoom = 125;
        capsule.zoomed(&page);
        assert_eq!(capsule.morph(&page), Morph::Zoom);
        page.call = Some(Call {
            microphone: true,
            ..Call::default()
        });
        assert_eq!(capsule.morph(&page), Morph::Call);
        capsule.find();
        assert_eq!(capsule.morph(&page), Morph::Find);
        capsule.stop_find();
        assert_eq!(capsule.morph(&page), Morph::Call);
        page.call = None;
        assert_eq!(capsule.morph(&page), Morph::Zoom);
        assert!(capsule.dismiss());
        assert_eq!(capsule.morph(&page), Morph::Page);
    }

    #[test]
    fn a_new_site_closes_popovers_and_a_reset_zoom_ends_the_zoom_pill() {
        let mut capsule = Capsule::default();
        let mut page = secure();
        capsule.toggle(Popover::SiteControls);
        assert_eq!(capsule.popover(), Some(Popover::SiteControls));
        capsule.toggle(Popover::SiteControls);
        assert_eq!(capsule.popover(), None, "the same icon closes it");
        capsule.toggle(Popover::Extensions);
        let elsewhere = PageState {
            host: "meridian.example".into(),
            ..secure()
        };
        capsule.follow(&page, &elsewhere);
        assert_eq!(capsule.popover(), None);
        page.zoom = 90;
        capsule.zoomed(&page);
        let reset = PageState {
            zoom: 100,
            ..page.clone()
        };
        capsule.follow(&page, &reset);
        assert_eq!(capsule.morph(&reset), Morph::Page);
    }

    #[test]
    fn the_match_count_reads_naturally() {
        assert_eq!(count(None), "");
        assert_eq!(count(Some(Matches { at: 2, of: 3 })), "2 of 3");
        assert_eq!(count(Some(Matches { at: 0, of: 0 })), "No matches");
        assert_eq!(count(Some(Matches { at: 0, of: 4 })), "1 of 4");
    }

    #[test]
    fn the_pill_centres_over_the_page_and_never_outgrows_it() {
        let shape = Shape::Pill { top: pill_top(0.) };
        for left in [56., 20., 0.] {
            let rect = frame(1400., left, shape, "github.com");
            assert_eq!(rect.width, MAX_WIDTH);
            assert!(((rect.x - left) - (1400. - rect.right())).abs() < 0.01);
        }
        let narrow = frame(420., 56., shape, "github.com");
        assert!(narrow.width >= MIN_WIDTH && narrow.right() <= 420.);
    }

    #[test]
    fn the_whisper_sits_in_the_middle_of_the_sites_header_and_hover_grows_around_it() {
        assert_eq!(whisper_top(48.), 13.);
        assert_eq!(pill_top(48.), 6.);
        assert_eq!(whisper_top(60.), 19.);
        assert_eq!(pill_top(60.), 12.);
        assert_eq!(whisper_top(36.), 8.);
        assert_eq!(whisper_top(68.), 22.);
        assert_eq!(pill_top(68.), 14.);
        for hero in [69., 120., 400.] {
            assert_eq!(whisper_top(hero), REST_TOP, "a hero is not a header bar");
        }
        assert_eq!(whisper_top(0.), REST_TOP, "no header found");
        assert_eq!(whisper_top(30.), REST_TOP);
        let probe = TopBarProbe {
            top_center_occupied: false,
            header_height_px: 48.,
        };
        let whisper = frame(1400., 56., rest(probe, RestPreference::Smart), "github.com");
        let pill = frame(1400., 56., Shape::Pill { top: pill_top(48.) }, "github.com");
        assert_eq!((whisper.y, whisper.height), (13., WHISPER));
        assert_eq!((pill.y, pill.height), (6., size::PILL));
        let centre = |rect: Rect| (rect.x + rect.width / 2., rect.y + rect.height / 2.);
        assert_eq!(centre(whisper), centre(pill), "hover grows symmetrically");
    }

    #[test]
    fn a_crowded_header_or_the_minimal_preference_tucks_into_a_notch() {
        let crowded = TopBarProbe {
            top_center_occupied: true,
            header_height_px: 48.,
        };
        assert_eq!(rest(crowded, RestPreference::Smart), Shape::Notch);
        let open = TopBarProbe {
            top_center_occupied: false,
            ..crowded
        };
        assert_eq!(rest(open, RestPreference::Minimal), Shape::Notch);
        assert_eq!(
            rest(open, RestPreference::Smart),
            Shape::Whisper { top: 13. }
        );
        let notch = frame(1400., 56., Shape::Notch, "github.com");
        assert_eq!(
            (notch.y, notch.width, notch.height),
            (NOTCH_TOP, NOTCH_WIDTH, NOTCH_HEIGHT)
        );
        assert!(((notch.x - 56.) - (1400. - notch.right())).abs() < 0.01);
    }

    #[test]
    fn hover_find_and_popovers_open_the_full_pill_and_leaving_rests_it_again() {
        let page = secure();
        let probe = TopBarProbe {
            top_center_occupied: true,
            header_height_px: 48.,
        };
        let mut capsule = Capsule::default();
        assert_eq!(
            capsule.shape(&page, probe, RestPreference::Smart),
            Shape::Notch
        );
        assert!(capsule.hover(true));
        assert!(!capsule.hover(true), "no redraw for the same hover");
        assert_eq!(
            capsule.shape(&page, probe, RestPreference::Smart),
            Shape::Pill { top: 6. }
        );
        capsule.hover(false);
        capsule.find();
        assert_eq!(
            capsule.shape(&page, probe, RestPreference::Minimal),
            Shape::Pill { top: 6. },
            "find morphs the pill in place"
        );
        capsule.stop_find();
        capsule.toggle(Popover::SiteControls);
        assert!(matches!(
            capsule.shape(&page, probe, RestPreference::Smart),
            Shape::Pill { .. }
        ));
        capsule.dismiss();
        assert_eq!(
            capsule.shape(&page, probe, RestPreference::Smart),
            Shape::Notch
        );
    }

    #[test]
    fn mouse_side_buttons_step_spaces_and_other_buttons_do_not() {
        assert_eq!(
            space_step(MouseButton::Navigate(NavigationDirection::Back)),
            Some(SpaceStep::Previous)
        );
        assert_eq!(
            space_step(MouseButton::Navigate(NavigationDirection::Forward)),
            Some(SpaceStep::Next)
        );
        for other in [MouseButton::Left, MouseButton::Right, MouseButton::Middle] {
            assert_eq!(space_step(other), None);
        }
    }

    #[test]
    fn the_whisper_fits_its_domain_within_bounds() {
        assert_eq!(whisper_width(""), WHISPER_MIN);
        assert!(whisper_width("github.com") < whisper_width("accounts.nordicbank.example"));
        assert_eq!(whisper_width(&"a".repeat(200)), WHISPER_MAX);
    }

    #[derive(Default)]
    struct Recorder {
        actions: RefCell<Vec<CapsuleAction>>,
    }

    impl CapsuleHost for Recorder {
        fn capsule(&self, action: CapsuleAction, _: &mut App) {
            self.actions.borrow_mut().push(action);
        }
    }

    fn open(
        page: PageState,
        cx: &mut TestAppContext,
    ) -> (Entity<CapsuleView>, Rc<Recorder>, &mut VisualTestContext) {
        cx.update(woven_text_input::bind_keys);
        let host = Rc::new(Recorder::default());
        let capsule_host: Rc<dyn CapsuleHost> = host.clone();
        let (view, cx) = cx.add_window_view(|_, cx| {
            CapsuleView::new(capsule_host, "Nordic Bank".into(), page, cx)
        });
        cx.run_until_parked();
        (view, host, cx)
    }

    fn drawn(label: &str, view: &Entity<CapsuleView>, cx: &mut VisualTestContext) -> bool {
        crate::button::BUILT.take();
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        crate::button::BUILT
            .take()
            .iter()
            .any(|built| built == label)
    }

    #[gpui::test]
    fn find_morphs_in_place_types_steps_and_closes(cx: &mut TestAppContext) {
        let (view, host, cx) = open(secure(), cx);
        assert!(
            !drawn("Site Controls", &view, cx),
            "the whisper rests quiet"
        );
        view.update(cx, |view, cx| view.hover(true, cx));
        assert!(
            drawn("Site Controls", &view, cx),
            "a secure page shows the calm tune icon"
        );
        view.update_in(cx, |view, window, cx| view.start_find(window, cx));
        cx.run_until_parked();
        assert_eq!(view.read_with(cx, |view, _| view.morph()), Morph::Find);
        assert!(drawn("Next", &view, cx) && drawn("Close Find", &view, cx));
        cx.simulate_input("fee");
        cx.simulate_keystrokes("enter");
        cx.simulate_keystrokes("shift-enter");
        cx.simulate_keystrokes("escape");
        assert_eq!(view.read_with(cx, |view, _| view.morph()), Morph::Page);
        let actions = host.actions.borrow();
        assert_eq!(
            actions.last(),
            Some(&CapsuleAction::FindStep(FindStep::Close))
        );
        assert!(actions.contains(&CapsuleAction::Find("fee".into())));
        assert!(actions.contains(&CapsuleAction::FindStep(FindStep::Next)));
        assert!(actions.contains(&CapsuleAction::FindStep(FindStep::Previous)));
    }

    #[gpui::test]
    fn site_controls_offer_blocking_agents_and_the_not_secure_badge_replaces_the_tune_icon(
        cx: &mut TestAppContext,
    ) {
        let page = PageState {
            security: SecurityVerdict::NotSecure,
            ..secure()
        };
        let (view, host, cx) = open(page, cx);
        view.update(cx, |view, cx| view.hover(true, cx));
        assert!(!drawn("Site Controls", &view, cx));
        view.update_in(cx, |view, window, cx| {
            window.focus(&view.focus_handle.clone(), cx);
            view.toggle(Popover::SiteControls, cx)
        });
        assert!(drawn(AGENTS_ROW, &view, cx));
        view.update_in(cx, |view, window, cx| {
            view.act(CapsuleAction::BlockAgents(true), window, cx)
        });
        cx.simulate_keystrokes("escape");
        assert_eq!(view.read_with(cx, |view, _| view.capsule().popover()), None);
        assert_eq!(*host.actions.borrow(), [CapsuleAction::BlockAgents(true)]);
    }

    #[gpui::test]
    fn a_live_call_offers_mute_and_keeps_the_space(cx: &mut TestAppContext) {
        let page = PageState {
            call: Some(Call {
                microphone: true,
                camera: false,
                muted: false,
            }),
            ..secure()
        };
        let (view, _, cx) = open(page, cx);
        assert_eq!(view.read_with(cx, |view, _| view.morph()), Morph::Call);
        assert!(drawn("Mute", &view, cx));
        assert_eq!(
            view.read_with(cx, |view, _| view.space().to_string()),
            "Nordic Bank"
        );
    }

    #[gpui::test]
    fn the_hovered_pill_travels_tunes_and_switches_spaces_without_traffic_lights(
        cx: &mut TestAppContext,
    ) {
        let (view, host, cx) = open(secure(), cx);
        view.update(cx, |view, cx| {
            view.set_probe(
                TopBarProbe {
                    top_center_occupied: false,
                    header_height_px: 48.,
                },
                RestPreference::Smart,
                cx,
            );
            view.set_title("Pull requests".into(), cx);
        });
        assert_eq!(
            view.read_with(cx, |view, _| view.shape()),
            Shape::Whisper { top: 13. }
        );
        view.update(cx, |view, cx| view.hover(true, cx));
        assert_eq!(
            view.read_with(cx, |view, _| view.shape()),
            Shape::Pill { top: 6. }
        );
        crate::button::BUILT.take();
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        let built = crate::button::BUILT.take();
        for needed in [
            "woven-capsule-back",
            "woven-capsule-forward",
            "Site Controls",
        ] {
            assert!(built.iter().any(|b| b == needed), "{needed} in {built:?}");
        }
        for light in ["Close Window", "Minimize", "Zoom Window", "Full Screen"] {
            assert!(!built.iter().any(|b| b == light), "{light} on the pill");
        }
        view.update(cx, |view, cx| {
            assert!(view.side_button(MouseButton::Navigate(NavigationDirection::Back), cx));
            assert!(view.side_button(MouseButton::Navigate(NavigationDirection::Forward), cx));
            assert!(!view.side_button(MouseButton::Left, cx));
        });
        assert_eq!(
            *host.actions.borrow(),
            [
                CapsuleAction::StepSpace(SpaceStep::Previous),
                CapsuleAction::StepSpace(SpaceStep::Next)
            ]
        );
    }
}
