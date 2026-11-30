use gpui::{BoxShadow, Rgba, StyleRefinement, point, prelude::*, px};

use crate::tokens::shell::{KEYED, KEYED_RING};

pub fn ring(ink: Rgba) -> impl FnOnce(StyleRefinement) -> StyleRefinement {
    drawn(ink, true)
}

pub fn ring_round(ink: Rgba) -> impl FnOnce(StyleRefinement) -> StyleRefinement {
    drawn(ink, false)
}

fn drawn(ink: Rgba, inset: bool) -> impl FnOnce(StyleRefinement) -> StyleRefinement {
    let color = Rgba { a: KEYED, ..ink };
    move |style| {
        style.shadow(vec![BoxShadow {
            color: color.into(),
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(KEYED_RING),
            inset,
        }])
    }
}
