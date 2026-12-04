use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    App, BoxShadow, Context, FocusHandle, Focusable, FontWeight, KeyDownEvent, Render,
    SharedString, Window, div, prelude::*, px, rgba,
};

use crate::button::{Weight, button, icon_button};
use crate::glass;
use crate::icon::{Icon, icon};
use crate::layout::Rect;
use crate::model::SurfaceStyle;
use crate::tokens::{Theme, radius, size, space, text};
use crate::view::theme_of;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PeekKind {
    Link,
    OAuth,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Peek {
    pub kind: PeekKind,
    pub host: Arc<str>,
    pub url: Arc<str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PeekAction {
    Split,
    OpenTab,
    Close,
}

impl PeekAction {
    pub fn label(self) -> &'static str {
        match self {
            PeekAction::Split => "Open in Split",
            PeekAction::OpenTab => "Open Tab",
            PeekAction::Close => "Close Peek",
        }
    }
}

pub fn actions(kind: PeekKind) -> &'static [PeekAction] {
    match kind {
        PeekKind::Link => &[PeekAction::Split, PeekAction::OpenTab, PeekAction::Close],
        PeekKind::OAuth => &[PeekAction::Close],
    }
}

pub fn chip_icon(kind: PeekKind) -> Icon {
    match kind {
        PeekKind::Link => Icon::Globe,
        PeekKind::OAuth => Icon::Lock,
    }
}

pub fn floating_shadows(theme: &Theme) -> Vec<BoxShadow> {
    (glass::shadows(theme).into_iter())
        .filter(|shadow| shadow.inset || shadow.blur_radius == px(0.))
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PeekFrame {
    pub card: Rect,
    pub controls: Rect,
}

pub fn frame(viewport_width: f32, viewport_height: f32) -> PeekFrame {
    let inset = space::PEEK_INSET;
    let top = inset + size::PILL + space::PEEK_BAR;
    let card = Rect {
        x: inset,
        y: top,
        width: (viewport_width - 2. * inset).max(0.),
        height: (viewport_height - top - inset).max(0.),
    };
    PeekFrame {
        card,
        controls: Rect {
            x: card.x,
            y: inset,
            width: card.width,
            height: size::PILL,
        },
    }
}

pub trait PeekHost {
    fn peek(&self, action: PeekAction, peek: &Peek, cx: &mut App);
}

pub struct PeekView {
    host: Rc<dyn PeekHost>,
    peek: Peek,
    surface: SurfaceStyle,
    focus_handle: FocusHandle,
}

impl PeekView {
    pub fn new(host: Rc<dyn PeekHost>, peek: Peek, cx: &mut Context<Self>) -> Self {
        Self {
            host,
            peek,
            surface: SurfaceStyle::default(),
            focus_handle: cx.focus_handle(),
        }
    }

    pub fn peek(&self) -> &Peek {
        &self.peek
    }

    pub fn set_peek(&mut self, peek: Peek, surface: SurfaceStyle, cx: &mut Context<Self>) {
        self.peek = peek;
        self.surface = surface;
        cx.notify();
    }

    pub fn act(&mut self, action: PeekAction, cx: &mut Context<Self>) {
        if actions(self.peek.kind).contains(&action) {
            self.host.peek(action, &self.peek, cx);
        }
    }

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key == "escape" {
            self.act(PeekAction::Close, cx);
            cx.stop_propagation();
        }
    }

    fn floating(&self, theme: &'static Theme) -> gpui::Div {
        div()
            .relative()
            .flex_none()
            .h(px(size::PILL))
            .flex()
            .items_center()
            .rounded(px(radius::PILL))
            .bg(glass::fill(theme, self.surface))
            .shadow(floating_shadows(theme))
            .when(glass::translucent(self.surface), |chip| {
                chip.child(glass::plate(radius::PILL, glass::dark(theme)))
            })
    }

    fn domain_chip(&self, theme: &'static Theme) -> impl IntoElement + use<> {
        self.floating(theme)
            .flex_shrink(1.)
            .min_w_0()
            .px(px(space::CELL_PAD + 2.))
            .gap(px(space::CELL_GAP))
            .text_size(px(text::LABEL))
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgba(theme.ink))
            .child(icon(chip_icon(self.peek.kind), size::ICON, theme.ink2))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .child(SharedString::from(self.peek.host.to_string())),
            )
    }

    fn controls(&self, theme: &'static Theme, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        self.floating(theme)
            .px(px(space::PILL_PAD))
            .gap(px(space::LIST_GAP))
            .children(actions(self.peek.kind).iter().map(|&action| {
                let control = match action {
                    PeekAction::Close => icon_button(
                        ("woven-peek", action as usize),
                        theme,
                        Icon::Close,
                        action.label(),
                    ),
                    _ => button(
                        ("woven-peek", action as usize),
                        theme,
                        action.label(),
                        Weight::Plain,
                    ),
                };
                control.on_click(cx.listener(move |view, _, _, cx| view.act(action, cx)))
            }))
    }
}

impl Focusable for PeekView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for PeekView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = theme_of(window);
        let viewport = window.viewport_size();
        let shown = frame(viewport.width.into(), viewport.height.into());
        let placed = |rect: Rect| {
            div()
                .absolute()
                .left(px(rect.x))
                .top(px(rect.y))
                .w(px(rect.width))
                .h(px(rect.height))
        };
        div()
            .id("woven-peek")
            .track_focus(&self.focus_handle)
            .size_full()
            .relative()
            .on_key_down(cx.listener(Self::key_down))
            .child(
                placed(shown.card)
                    .rounded(px(radius::PEEK))
                    .shadow(glass::shadows(theme)),
            )
            .child(
                placed(shown.controls)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(space::PILL_GAP))
                    .child(self.domain_chip(theme))
                    .child(self.controls(theme, cx)),
            )
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{TestAppContext, VisualTestContext};

    use super::*;

    fn peek(kind: PeekKind) -> Peek {
        Peek {
            kind,
            host: "accounts.example".into(),
            url: "https://accounts.example/sign-in".into(),
        }
    }

    #[test]
    fn the_controls_float_above_a_full_bleed_card_with_no_bar_inside_it() {
        let shown = frame(1200., 800.);
        assert!(shown.controls.bottom() < shown.card.y);
        assert_eq!(shown.card.y - shown.controls.bottom(), space::PEEK_BAR);
        assert_eq!(shown.controls.x, shown.card.x);
        assert_eq!(shown.controls.right(), shown.card.right());
        assert_eq!(shown.card.x, 1200. - shown.card.right(), "evenly inset");
        assert_eq!(shown.card.bottom(), 800. - space::PEEK_INSET);
    }

    #[test]
    fn floating_controls_cast_no_shadow_onto_the_card() {
        for dark in [false, true] {
            let theme = Theme::of(dark);
            let shadows = floating_shadows(theme);
            assert!(!shadows.is_empty(), "the glass keeps its rim and hairline");
            for shadow in shadows.iter().filter(|shadow| !shadow.inset) {
                let reach = shadow.blur_radius + shadow.spread_radius + shadow.offset.y;
                assert!(reach < px(space::PEEK_BAR), "{shadow:?} smudges the card");
            }
        }
    }

    #[test]
    fn a_link_peek_opens_in_split_or_a_tab_and_oauth_only_closes() {
        assert_eq!(
            actions(PeekKind::Link),
            [PeekAction::Split, PeekAction::OpenTab, PeekAction::Close]
        );
        assert_eq!(actions(PeekKind::OAuth), [PeekAction::Close]);
        assert_eq!(chip_icon(PeekKind::OAuth), Icon::Lock);
        assert_eq!(chip_icon(PeekKind::Link), Icon::Globe);
    }

    #[derive(Default)]
    struct Recorder {
        actions: RefCell<Vec<(PeekAction, PeekKind)>>,
    }

    impl PeekHost for Recorder {
        fn peek(&self, action: PeekAction, peek: &Peek, _: &mut App) {
            self.actions.borrow_mut().push((action, peek.kind));
        }
    }

    #[gpui::test]
    fn escape_closes_and_an_oauth_peek_refuses_to_split(cx: &mut TestAppContext) {
        let host = Rc::new(Recorder::default());
        let peek_host: Rc<dyn PeekHost> = host.clone();
        let (view, cx): (_, &mut VisualTestContext) =
            cx.add_window_view(|_, cx| PeekView::new(peek_host, peek(PeekKind::OAuth), cx));
        cx.update(|window, cx| view.read(cx).focus_handle.clone().focus(window, cx));
        cx.run_until_parked();
        view.update(cx, |view, cx| view.act(PeekAction::Split, cx));
        cx.simulate_keystrokes("escape");
        assert_eq!(
            *host.actions.borrow(),
            [(PeekAction::Close, PeekKind::OAuth)]
        );
        crate::button::BUILT.take();
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        assert_eq!(crate::button::BUILT.take(), ["Close Peek"]);
    }

    #[gpui::test]
    fn a_link_peek_floats_open_in_split_open_tab_and_close(cx: &mut TestAppContext) {
        let host = Rc::new(Recorder::default());
        let peek_host: Rc<dyn PeekHost> = host.clone();
        let (view, cx): (_, &mut VisualTestContext) =
            cx.add_window_view(|_, cx| PeekView::new(peek_host, peek(PeekKind::Link), cx));
        crate::button::BUILT.take();
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        assert_eq!(
            crate::button::BUILT.take(),
            ["Open in Split", "Open Tab", "Close Peek"]
        );
        view.update(cx, |view, cx| view.act(PeekAction::Split, cx));
        assert_eq!(
            *host.actions.borrow(),
            [(PeekAction::Split, PeekKind::Link)]
        );
    }
}
