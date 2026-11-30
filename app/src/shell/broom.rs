use std::f32::consts::TAU;

use gpui::{
    AnyElement, App, Context, Div, Hsla, MouseButton, Radians, Role, Transformation,
    accesskit::Live, div, prelude::*, px, svg,
};

use super::{
    CLEAR_HIT_OUT, CLEAR_HOVERED, Shell, access::Accessible, cast::TURN, sidebar_keys::NEW_TAB,
};
use crate::palette::{Palette, TEXT_PRIMARY};
use crate::product::PRODUCT;
use crate::tokens::shell::{BROOM_SIZE, DIVIDER_GAP};
use crate::tokens::text;
use crate::tooltip::{Anchor, Tip};

#[cfg(test)]
mod tests;

#[cfg(test)]
thread_local! {
    pub(super) static DRAWN: std::cell::Cell<(u32, Option<(Broom, f32)>)> =
        const { std::cell::Cell::new((0, None)) };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Broom {
    Idle,
    Sorting,
    Failed,
    NothingToSort,
}

impl Broom {
    pub fn sorts(self) -> bool {
        matches!(self, Broom::Idle | Broom::Failed)
    }
}

pub(super) const NAME: &str = "Sort Tabs into Folders";
const SORTING: &str = "Sorting tabs";
const FAILED: &str = "Couldn't sort";

fn failed_said() -> String {
    format!("{PRODUCT} couldn't sort today's tabs")
}

pub(super) const FRAME: &str = "broom";

impl Shell {
    pub(super) fn broom_shown(&self, state: Broom, cx: &App) -> f32 {
        match state {
            Broom::Sorting | Broom::Failed => 1.,
            Broom::NothingToSort => 0.,
            Broom::Idle if self.keyed == Some(NEW_TAB) => 1.,
            Broom::Idle if crate::motion::still(cx) => f32::from(u8::from(self.tools_live())),
            Broom::Idle => self.tools_opacity(),
        }
    }

    pub(super) fn broom_button(
        &self,
        state: Broom,
        shown: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let glyph = match state {
            Broom::Sorting => {
                let turned = self.breath.turned(TURN, self.clock.now());
                working_ring(&self.palette, BROOM_SIZE, turned).into_any_element()
            }
            _ => glyph(glyph_ink(&self.palette, self.broom_hovered)),
        };
        let name = match state {
            Broom::Sorting => SORTING,
            _ => NAME,
        };
        broom_box(glyph, self.button_frame(FRAME).into_any_element())
            .opacity(shown)
            .id("broom")
            .when(self.a11y, |broom| {
                broom
                    .accessibility_id("broom")
                    .button_named(name)
                    .when(!state.sorts(), |broom| {
                        broom
                            .a11y_synthetic_children(|builder| builder.parent_node().set_disabled())
                    })
            })
            .block_mouse_except_scroll()
            .on_hover(cx.listener(|shell, hovered: &bool, _, cx| shell.hover_broom(*hovered, cx)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|shell, _, _, cx| {
                    cx.stop_propagation();
                    shell.browser.tooltip(None, cx)
                }),
            )
            .on_click(cx.listener(|shell, _, _, cx| {
                cx.stop_propagation();
                if shell.browser.broom().is_some_and(Broom::sorts) {
                    shell.start_broom(cx)
                }
            }))
    }

    pub(super) fn start_broom(&self, cx: &mut Context<Self>) {
        let browser = self.browser.clone();
        cx.defer(move |cx| browser.start_broom(cx));
    }

    fn hover_broom(&mut self, hovered: bool, cx: &mut Context<Self>) {
        self.broom_hovered = hovered;
        let busy = self.dragging().is_some() || self.menu_row.is_some();
        let frame = self.button_frames.borrow().get(FRAME).copied();
        let tip = frame
            .filter(|_| hovered && !busy)
            .map(|frame| (Tip::named(NAME.into()), Anchor::under(frame, self.viewport)));
        self.hover_tip(tip, cx);
        cx.notify();
    }

    pub(super) fn sort_failed(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let said = failed_said();
        div()
            .id("sort-failed")
            .when(self.a11y, |word| {
                word.role(Role::Status)
                    .aria_label(said.clone())
                    .aria_value(said)
                    .a11y_synthetic_children(|builder| builder.parent_node().set_live(Live::Polite))
            })
            .min_w_0()
            .ml(px(DIVIDER_GAP))
            .h_full()
            .flex()
            .items_center()
            .text_size(px(text::SMALL))
            .text_color(self.palette.text(self.palette.tertiary()))
            .child(div().truncate().child(FAILED))
            .block_mouse_except_scroll()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|_, _, _, cx| cx.stop_propagation()),
            )
    }
}

fn broom_box(glyph: AnyElement, frame: AnyElement) -> Div {
    let out = DIVIDER_GAP - CLEAR_HIT_OUT;
    div()
        .flex_none()
        .ml(px(CLEAR_HIT_OUT))
        .mr(px(-out))
        .px(px(out))
        .h_full()
        .flex()
        .items_center()
        .child(
            div()
                .relative()
                .flex_none()
                .size(px(BROOM_SIZE))
                .child(glyph)
                .child(div().absolute().inset_0().child(frame)),
        )
}

fn glyph(ink: Hsla) -> AnyElement {
    svg()
        .path("icons/broom.svg")
        .size(px(BROOM_SIZE))
        .text_color(ink)
        .into_any_element()
}

fn glyph_ink(palette: &Palette, lit: bool) -> Hsla {
    match lit {
        true => palette.glyph(CLEAR_HOVERED),
        false => palette.glyph(palette.secondary()),
    }
}

pub(super) fn working_ring(palette: &Palette, size: f32, turned: f32) -> gpui::Svg {
    svg()
        .path("icons/working.svg")
        .flex_none()
        .size(px(size))
        .text_color(palette.text(TEXT_PRIMARY))
        .with_transformation(Transformation::rotate(Radians(TAU * turned)))
}
