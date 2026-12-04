use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    App, Context, Entity, FocusHandle, Focusable, FontWeight, KeyDownEvent, Render, SharedString,
    Window, div, prelude::*, px, rgba,
};
use woven_text_input::TextInput;

use crate::button::{Weight, button, icon_button};
use crate::glass;
use crate::icon::{Icon, icon};
use crate::layout::Rect;
use crate::model::{Matches, PageState, SecurityVerdict, SurfaceStyle};
use crate::tokens::{Theme, radius, size, space, text};
use crate::view::theme_of;

pub const MAX_WIDTH: f32 = 560.;
pub const MIN_WIDTH: f32 = 300.;
pub const POPOVER_WIDTH: f32 = 300.;
pub const NOT_SECURE: &str = "Not Secure";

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
    Spaces,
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

pub fn frame(viewport_width: f32, page_left: f32) -> Rect {
    let page = (viewport_width - page_left).max(0.);
    let width = (page - 2. * space::TOP).clamp(MIN_WIDTH.min(page), MAX_WIDTH);
    Rect {
        x: page_left + (page - width) / 2.,
        y: space::TOP,
        width,
        height: size::PILL,
    }
}

pub struct CapsuleView {
    host: Rc<dyn CapsuleHost>,
    page: PageState,
    space: Arc<str>,
    surface: SurfaceStyle,
    capsule: Capsule,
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
            space,
            surface: SurfaceStyle::default(),
            capsule: Capsule::default(),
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

    pub fn set_page(
        &mut self,
        space: Arc<str>,
        page: PageState,
        surface: SurfaceStyle,
        cx: &mut Context<Self>,
    ) {
        self.capsule.follow(&self.page, &page);
        self.space = space;
        self.page = page;
        self.surface = surface;
        cx.notify();
    }

    pub fn start_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.capsule.find();
        let focus = self.find_input.focus_handle(cx);
        window.focus(&focus, cx);
        cx.notify();
    }

    pub fn zoomed(&mut self, cx: &mut Context<Self>) {
        self.capsule.zoomed(&self.page);
        cx.notify();
    }

    pub fn act(&mut self, action: CapsuleAction, window: &mut Window, cx: &mut Context<Self>) {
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
        self.host.capsule(action, cx);
        cx.notify();
    }

    pub fn toggle(&mut self, popover: Popover, cx: &mut Context<Self>) {
        self.capsule.toggle(popover);
        cx.notify();
    }

    fn key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let keys = &event.keystroke;
        let step = match (keys.key.as_str(), keys.modifiers.shift) {
            ("escape", _) if self.morph() == Morph::Find => FindStep::Close,
            ("enter", false) if self.morph() == Morph::Find => FindStep::Next,
            ("enter", true) if self.morph() == Morph::Find => FindStep::Previous,
            ("escape", _) => {
                if self.capsule.dismiss() {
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
    }

    fn page_row(&self, theme: &'static Theme, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        let host = div()
            .id("woven-capsule-host")
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .truncate()
            .text_size(px(text::LABEL))
            .text_color(rgba(theme.ink2))
            .child(SharedString::from(self.page.host.to_string()))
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
        let mut row = vec![host.into_any_element()];
        row.extend(extensions);
        row.push(site);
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
                crate::button::BUILT
                    .with_borrow_mut(|built| built.push("Block agents on this site".into()));
                rows.push(
                    row("woven-site-block-agents")
                        .hover(|row| row.bg(rgba(theme.fill)))
                        .child(icon(Icon::Agent, size::ICON, theme.ink2))
                        .child(div().flex_1().child("Block agents on this site"))
                        .child(crate::settings::switch(theme, blocked))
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
        let row = match self.morph() {
            Morph::Page => self.page_row(theme, cx),
            Morph::Find => self.find_row(theme, cx),
            Morph::Call => self.call_row(theme, cx),
            Morph::Zoom => self.zoom_row(theme, cx),
        };
        let pill = glass::pane(theme, self.surface, radius::PILL)
            .h(px(size::PILL))
            .w_full()
            .px(px(space::PILL_PAD))
            .flex()
            .items_center()
            .gap(px(space::PILL_GAP))
            .child(self.space_pill(theme, cx))
            .children(row);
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
            .flex()
            .flex_col()
            .items_end()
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
        for left in [56., 20., 0.] {
            let rect = frame(1400., left);
            assert_eq!(rect.width, MAX_WIDTH);
            assert!(((rect.x - left) - (1400. - rect.right())).abs() < 0.01);
            assert_eq!(rect.y, space::TOP);
        }
        let narrow = frame(420., 56.);
        assert!(narrow.width >= MIN_WIDTH && narrow.right() <= 420.);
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
        assert!(!drawn("Site Controls", &view, cx));
        view.update_in(cx, |view, window, cx| {
            window.focus(&view.focus_handle.clone(), cx);
            view.toggle(Popover::SiteControls, cx)
        });
        assert!(drawn("Block agents on this site", &view, cx));
        view.update_in(cx, |view, window, cx| {
            view.act(CapsuleAction::BlockAgents(true), window, cx)
        });
        cx.simulate_keystrokes("escape");
        assert_eq!(view.read_with(cx, |view, _| view.capsule().popover()), None);
        assert_eq!(*host.actions.borrow(), [CapsuleAction::BlockAgents(true)]);
    }

    #[gpui::test]
    fn a_live_call_offers_mute_and_the_space_name_always_shows(cx: &mut TestAppContext) {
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
}
