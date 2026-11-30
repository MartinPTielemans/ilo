use std::time::{Duration, Instant};

use gpui::{
    AnyElement, BoxShadow, Context, MouseButton, MouseDownEvent, Rgba, Window, div, point,
    prelude::*, px, rgba,
};

use super::Shell;
use super::access::Accessible as _;
use super::knot::{self, Knot};
use crate::agents::task::Dot;
use crate::palette::{Palette, Tone, over};
use crate::tokens::floating::{FILL, RIM};
use crate::tokens::palette::INK_HOVER_MIX;
use crate::tokens::shell::edge_knot::{
    HEIGHT, MARGIN, MARK, MARK_NUDGE, RADIUS, SHADOW, SHADOW_BLUR, SHADOW_Y, TOP, WIDTH,
};

pub const EDGE_KNOT_NAME: &str = "A thread needs you";

pub const PRESS_GUARD: Duration = Duration::from_millis(500);

impl Shell {
    pub(super) fn note_waiting(&mut self) {
        let homes: Vec<u64> = self.spaces.iter().map(|space| space.id).collect();
        self.thread_waits = (self.task_cards.iter())
            .any(|card| card.dot == Dot::Waiting && homes.contains(&card.home));
    }

    pub(super) fn edge_knot_top(&self) -> Option<f32> {
        let shows = self.sidebar_hidden
            && self.library.is_none()
            && self.rim_shown() == 0.
            && !self.reveal_shown()
            && !self.page_fullscreen
            && !self.private
            && self.thread_waits;
        shows.then_some(TOP)
    }

    pub(super) fn place_edge_knot(&mut self, cx: &mut Context<Self>) {
        let at =
            (self.edge_knot_top()).map(|top| (top, f32::from(self.viewport.width), self.right));
        if at == self.edge_knot_at {
            return;
        }
        self.edge_knot_since = match (at, self.edge_knot_at) {
            (None, _) => None,
            (Some(_), None) => Some(self.clock.now()),
            (Some(_), Some(_)) => self.edge_knot_since,
        };
        self.edge_knot_at = at;
        if at.is_none() {
            self.edge_knot_sign = knot::Timed::default();
            self.edge_knot_moving = false;
        }
        match at {
            Some((top, ..)) => self.browser.show_edge_knot(top, WIDTH, HEIGHT, cx),
            None => self.browser.hide_edge_knot(cx),
        }
    }

    pub fn edge_knot_shown(&self) -> bool {
        self.edge_knot_at.is_some()
    }

    pub fn edge_knot_moving(&self) -> bool {
        self.edge_knot_moving
    }

    pub fn edge_knot_look(&self) -> (bool, bool, crate::palette::Palette) {
        (self.right, self.a11y, self.palette)
    }

    pub fn render_edge_knot(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let fill = rgba(FILL);
        let rim = rgba(RIM);
        let palette = Palette {
            ink: Tone::Dark.ink(),
            ..self.palette
        };
        let ink = Rgba::from(palette.text(1.));
        let hovered = Rgba {
            a: fill.a,
            ..over(fill, ink, INK_HOVER_MIX)
        };
        let shadow = BoxShadow {
            color: rgba(SHADOW).into(),
            offset: point(px(0.), px(SHADOW_Y)),
            blur_radius: px(crate::elevation::sigma(SHADOW_BLUR)),
            spread_radius: px(0.),
            inset: false,
        };
        let now = self.clock.now();
        let strength =
            (self.edge_knot_sign).strength(Some(Knot::Waiting), now, knot::moves(window, cx));
        self.edge_knot_moving = strength.is_some();
        if strength.is_some() {
            self.breath.keep();
            let shell = cx.entity();
            cx.defer(move |cx| shell.update(cx, |shell, cx| shell.breath.arm(cx)));
        }
        let tab = div()
            .id("edge-knot")
            .when(self.a11y, |tab| tab.button_named(EDGE_KNOT_NAME))
            .absolute()
            .top(px(MARGIN))
            .w(px(WIDTH))
            .h(px(HEIGHT))
            .flex()
            .items_center()
            .justify_center()
            .bg(fill)
            .hover(move |tab| tab.bg(hovered))
            .border(px(1.))
            .border_color(rim)
            .shadow(vec![shadow])
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|shell, _: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    shell.edge_knot_pressed(cx);
                }),
            )
            .child(knot::knot(MARK, &palette, Some(Knot::Waiting), strength));
        let tab = match self.right {
            true => (tab.right_0().border_r(px(0.)).rounded_l(px(RADIUS))).pr(px(2. * MARK_NUDGE)),
            false => (tab.left_0().border_l(px(0.)).rounded_r(px(RADIUS))).pl(px(2. * MARK_NUDGE)),
        };
        div().size_full().child(tab).into_any_element()
    }

    pub(super) fn edge_knot_pressed(&mut self, cx: &mut Context<Self>) {
        let now: Instant = self.clock.now();
        let Some(since) = self.edge_knot_since else {
            return;
        };
        if now.duration_since(since) < PRESS_GUARD {
            return;
        }
        self.set_revealed(true, cx);
    }
}
