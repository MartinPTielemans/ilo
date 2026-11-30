use gpui::accesskit::Role;
use gpui::{Bounds, Div, ElementId, Hsla, Pixels, SharedString, Stateful, div, prelude::*, px};

use crate::palette::{Float, Palette, STATE_HOVERED, STATE_PRESSED};
use crate::tokens::site_controls::{
    HAIRLINE, LABEL_LINE, LABEL_SIZE, PLATE, SECONDARY, SWITCH_HEIGHT, SWITCH_KNOB, SWITCH_OFF,
    SWITCH_ON, SWITCH_WIDTH, TILE_RADIUS,
};

pub(super) const RADIUS: f32 = TILE_RADIUS;

fn on_panel(palette: &Palette, plate: Hsla) -> Hsla {
    palette.on_float(Float::SiteControls, plate)
}

fn framed(div: Stateful<Div>, frame: Bounds<Pixels>) -> Stateful<Div> {
    div.absolute()
        .left(frame.origin.x)
        .top(frame.origin.y)
        .w(frame.size.width)
        .h(frame.size.height)
}

pub(super) fn pressable(
    palette: &Palette,
    id: impl Into<ElementId>,
    frame: Bounds<Pixels>,
    rest: f32,
) -> Stateful<Div> {
    let palette = *palette;
    framed(div().id(id), frame)
        .rounded(px(RADIUS))
        .when(rest > 0., |plate| {
            plate.bg(on_panel(&palette, palette.plate(rest)))
        })
        .hover(move |style| style.bg(on_panel(&palette, palette.state(rest, STATE_HOVERED))))
        .active(move |style| style.bg(on_panel(&palette, palette.state(rest, STATE_PRESSED))))
}

pub(super) fn tile(
    palette: &Palette,
    id: impl Into<ElementId>,
    frame: Bounds<Pixels>,
) -> Stateful<Div> {
    pressable(palette, id, frame, PLATE)
}

pub(super) fn group(palette: &Palette, frame: Bounds<Pixels>) -> Div {
    div()
        .absolute()
        .left(frame.origin.x)
        .top(frame.origin.y)
        .w(frame.size.width)
        .h(frame.size.height)
        .rounded(px(RADIUS))
        .bg(on_panel(palette, palette.plate(PLATE)))
}

pub(super) fn row(
    palette: &Palette,
    id: impl Into<ElementId>,
    frame: Bounds<Pixels>,
    (first, last): (bool, bool),
) -> Stateful<Div> {
    let palette = *palette;
    framed(div().id(id), frame)
        .when(first, |row| row.rounded_t(px(RADIUS)))
        .when(last, |row| row.rounded_b(px(RADIUS)))
        .hover(move |style| style.bg(on_panel(&palette, palette.state(PLATE, STATE_HOVERED))))
        .active(move |style| style.bg(on_panel(&palette, palette.state(PLATE, STATE_PRESSED))))
}

pub(super) fn hairline(palette: &Palette, frame: Bounds<Pixels>, scale: f32) -> Div {
    div()
        .absolute()
        .left(frame.origin.x)
        .top(frame.origin.y)
        .w(frame.size.width)
        .h(px(1. / scale.max(1.)))
        .bg(palette.plate(HAIRLINE))
}

pub(super) fn label(
    palette: &Palette,
    text: &'static str,
    (x, y): (f32, f32),
    a11y: bool,
) -> Stateful<Div> {
    div()
        .id(text)
        .when(a11y, |label| label.role(Role::Heading).aria_label(text))
        .absolute()
        .left(px(x))
        .top(px(y))
        .h(px(LABEL_LINE))
        .line_height(px(LABEL_LINE))
        .text_size(px(LABEL_SIZE))
        .font_weight(gpui::FontWeight::MEDIUM)
        .text_color(palette.on_overlay(SECONDARY))
        .child(SharedString::from(text))
}

pub(super) fn switch(palette: &Palette, on: bool) -> Div {
    let track = palette.plate(if on { SWITCH_ON } else { SWITCH_OFF });
    let inset = (SWITCH_HEIGHT - SWITCH_KNOB) / 2.;
    let knob = match on {
        true => SWITCH_WIDTH - inset - SWITCH_KNOB,
        false => inset,
    };
    div()
        .relative()
        .flex_none()
        .w(px(SWITCH_WIDTH))
        .h(px(SWITCH_HEIGHT))
        .rounded_full()
        .bg(track)
        .child(
            div()
                .absolute()
                .top(px(inset))
                .left(px(knob))
                .size(px(SWITCH_KNOB))
                .rounded_full()
                .bg(Float::SiteControls.fill(palette.tone)),
        )
}
