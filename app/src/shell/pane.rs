use gpui::{
    Div, Hsla, Rgba, Styled, div, linear_color_stop, linear_gradient, prelude::*, px, rgba,
};

use crate::elevation::Level;
use crate::palette::Tone;
use crate::tokens::selected::pane::{
    DARK_BOTTOM, DARK_EDGE, DARK_TOP, GLOW_DARK, GLOW_LIGHT, GLOW_REACH, HOVERED, LIGHT_FILL,
};

#[cfg(test)]
thread_local! {
    pub(super) static PANES: std::cell::RefCell<Vec<Drawn>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Drawn {
    pub look: Pane,
    pub shape: gpui::Bounds<gpui::Pixels>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Pane {
    pub tone: Tone,
    pub glow: Option<([f32; 3], f32)>,
    pub hovered: f32,
}

pub(super) fn pane(look: Pane, corner: f32, opacity: f32) -> Div {
    let step = HOVERED * look.hovered;
    let stronger = |color: u32| stronger(color, look.hovered, opacity);
    let mut shadow = Level::Resting.drop_shadow();
    shadow.color = shadow.color.opacity(opacity);
    let base = div()
        .absolute()
        .inset_0()
        .rounded(px(corner))
        .shadow(vec![shadow]);
    let (base, glow_at) = match look.tone {
        Tone::Dark => (
            base.bg(linear_gradient(
                180.,
                linear_color_stop(stronger(DARK_TOP), 0.),
                linear_color_stop(stronger(DARK_BOTTOM), 1.),
            ))
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left(px(corner))
                    .right(px(corner))
                    .h(px(1.))
                    .bg(Hsla::from(rgba(DARK_EDGE)).opacity(opacity)),
            ),
            GLOW_DARK,
        ),
        Tone::Light => (base.bg(stronger(LIGHT_FILL)), GLOW_LIGHT),
    };
    #[cfg(test)]
    let base = base.child(
        gpui::canvas(
            move |shape, _, _| PANES.with_borrow_mut(|panes| panes.push(Drawn { look, shape })),
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0(),
    );
    base.children(look.glow.map(|([r, g, b], middle)| {
        let width = middle + GLOW_REACH;
        let color = |a: f32| {
            Hsla::from(Rgba {
                r,
                g,
                b,
                a: a * opacity,
            })
        };
        let strength = glow_at + step;
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .left_0()
            .w(px(width))
            .rounded_l(px(corner))
            .bg(linear_gradient(
                90.,
                linear_color_stop(color(strength), middle / width),
                linear_color_stop(color(0.), 1.),
            ))
    }))
}

pub(super) fn lift(tone: Tone, hovered: f32) -> Rgba {
    let fill = match tone {
        Tone::Dark => Rgba {
            a: (rgba(DARK_TOP).a + rgba(DARK_BOTTOM).a) / 2.,
            ..rgba(DARK_TOP)
        },
        Tone::Light => rgba(LIGHT_FILL),
    };
    Rgba {
        a: fill.a + HOVERED * hovered,
        ..fill
    }
}

pub(super) fn stronger(color: u32, hovered: f32, opacity: f32) -> Hsla {
    let color = rgba(color);
    Hsla::from(Rgba {
        a: (color.a + HOVERED * hovered) * opacity,
        ..color
    })
}

#[cfg(test)]
mod tests;
