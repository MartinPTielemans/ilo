use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    App, Context, FocusHandle, Focusable, FontWeight, KeyDownEvent, Render, SharedString, Window,
    div, prelude::*, px, rgba,
};

use crate::button::icon_button;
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
    Expand,
    Split,
    Copy,
    Close,
}

impl PeekAction {
    pub fn icon(self) -> Icon {
        match self {
            PeekAction::Expand => Icon::Expand,
            PeekAction::Split => Icon::Split,
            PeekAction::Copy => Icon::Copy,
            PeekAction::Close => Icon::Close,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            PeekAction::Expand => "Expand",
            PeekAction::Split => "Split",
            PeekAction::Copy => "Copy Link",
            PeekAction::Close => "Close Peek",
        }
    }
}

pub fn actions(kind: PeekKind) -> &'static [PeekAction] {
    match kind {
        PeekKind::Link => &[
            PeekAction::Expand,
            PeekAction::Split,
            PeekAction::Copy,
            PeekAction::Close,
        ],
        PeekKind::OAuth => &[PeekAction::Close],
    }
}

pub fn host_label(peek: &Peek) -> String {
    match peek.kind {
        PeekKind::Link => peek.host.to_string(),
        PeekKind::OAuth => format!("{} · OAuth", peek.host),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PeekFrame {
    pub card: Rect,
    pub host_pill: Rect,
    pub actions_pill: Rect,
}

pub fn pill_width(kind: PeekKind) -> f32 {
    let buttons = actions(kind).len() as f32;
    buttons * (size::BUTTON - 4.) + (buttons - 1.) * space::LIST_GAP + 2. * space::PILL_PAD
}

pub fn frame(
    kind: PeekKind,
    viewport_width: f32,
    viewport_height: f32,
    host_width: f32,
) -> PeekFrame {
    let bar = space::PEEK_INSET;
    let top = bar + size::PILL + space::PEEK_BAR;
    let card = Rect {
        x: bar,
        y: top,
        width: (viewport_width - 2. * bar).max(0.),
        height: (viewport_height - top - bar).max(0.),
    };
    let pill = |x: f32, width: f32| Rect {
        x,
        y: bar,
        width,
        height: size::PILL,
    };
    let actions = pill_width(kind);
    PeekFrame {
        card,
        host_pill: pill(
            card.x,
            host_width.min(card.width - actions - space::PILL_GAP),
        ),
        actions_pill: pill(card.right() - actions, actions),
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

    fn host_pill(&self, theme: &'static Theme) -> impl IntoElement {
        let shape = match self.peek.kind {
            PeekKind::Link => Icon::Globe,
            PeekKind::OAuth => Icon::Shield,
        };
        glass::pane(theme, self.surface, radius::PILL)
            .h(px(size::PILL))
            .max_w_full()
            .min_w_0()
            .px(px(space::CELL_PAD + 2.))
            .flex()
            .items_center()
            .gap(px(space::CELL_GAP))
            .text_size(px(text::LABEL))
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgba(theme.ink))
            .child(icon(shape, size::ICON, theme.ink2))
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .child(SharedString::from(host_label(&self.peek))),
            )
    }

    fn actions_pill(
        &self,
        theme: &'static Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .flex_none()
            .h(px(size::PILL))
            .px(px(space::PILL_PAD))
            .flex()
            .items_center()
            .gap(px(space::LIST_GAP))
            .rounded(px(radius::PILL))
            .bg(glass::fill(theme, self.surface))
            .shadow(glass::shadows(theme))
            .children(actions(self.peek.kind).iter().map(|&action| {
                icon_button(
                    ("woven-peek", action as usize),
                    theme,
                    action.icon(),
                    action.label(),
                )
                .on_click(cx.listener(move |view, _, _, cx| view.act(action, cx)))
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
        let shown = frame(
            self.peek.kind,
            viewport.width.into(),
            viewport.height.into(),
            f32::MAX,
        );
        let placed = |rect: Rect| {
            div()
                .absolute()
                .left(px(rect.x))
                .top(px(rect.y))
                .w(px(rect.width))
                .h(px(rect.height))
        };
        let bar = Rect {
            x: shown.card.x,
            y: shown.host_pill.y,
            width: shown.card.width,
            height: size::PILL,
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
                placed(bar)
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(space::PILL_GAP))
                    .child(self.host_pill(theme))
                    .child(self.actions_pill(theme, cx)),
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
    fn every_control_rides_one_top_edge_above_a_full_bleed_card() {
        for kind in [PeekKind::Link, PeekKind::OAuth] {
            let shown = frame(kind, 1200., 800., 220.);
            assert_eq!(shown.host_pill.y, shown.actions_pill.y, "{kind:?}");
            assert!(shown.host_pill.bottom() < shown.card.y);
            assert_eq!(shown.card.y - shown.host_pill.bottom(), space::PEEK_BAR);
            assert_eq!(shown.host_pill.x, shown.card.x, "host pill hugs the left");
            assert_eq!(shown.actions_pill.right(), shown.card.right());
            assert_eq!(
                shown.card.x,
                1200. - shown.card.right(),
                "full bleed, evenly inset"
            );
            assert!(shown.host_pill.right() < shown.actions_pill.x);
        }
    }

    #[test]
    fn a_link_peek_expands_splits_copies_and_closes_and_oauth_only_closes() {
        assert_eq!(
            actions(PeekKind::Link),
            [
                PeekAction::Expand,
                PeekAction::Split,
                PeekAction::Copy,
                PeekAction::Close
            ]
        );
        assert_eq!(actions(PeekKind::OAuth), [PeekAction::Close]);
        assert_eq!(
            host_label(&peek(PeekKind::OAuth)),
            "accounts.example · OAuth"
        );
        assert_eq!(host_label(&peek(PeekKind::Link)), "accounts.example");
        assert!(pill_width(PeekKind::OAuth) < pill_width(PeekKind::Link));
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
}
