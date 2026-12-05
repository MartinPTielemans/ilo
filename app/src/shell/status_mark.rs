use gpui::{
    AnyElement, BorderStyle, Bounds, Hsla, Pixels, Point, Window, canvas, fill, point, prelude::*,
    px, quad, transparent_black,
};

use super::{Shell, TITLE};
use crate::agents::task::Dot;
use crate::tokens::shell::task::{
    DOT, DOT_ASKS, DOT_DONE, GLYPH, RING, RING_DONE, RING_STOPPED, RING_STROKE, RING_WORKING,
    RING_WORKING_SELECTED, STOPPED,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Working,
    Asks,
    Done,
    Stopped,
}

impl From<Dot> for State {
    fn from(dot: Dot) -> Self {
        match dot {
            Dot::Working => State::Working,
            Dot::Waiting => State::Asks,
            Dot::Done => State::Done,
            Dot::Ended => State::Stopped,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Look {
    ring: f32,
    scale: f32,
    grey: f32,
    inward: f32,
    dot_scale: f32,
    dot: f32,
}

impl Look {
    fn of(state: State) -> Self {
        let rest = Look {
            ring: RING_WORKING,
            scale: 1.,
            grey: 0.,
            inward: 0.,
            dot_scale: 1.,
            dot: 1.,
        };
        match state {
            State::Working => rest,
            State::Asks => Look {
                ring: 1.,
                inward: 1.,
                dot_scale: DOT_ASKS,
                ..rest
            },
            State::Done => Look {
                ring: 0.,
                scale: RING_DONE,
                grey: 1.,
                inward: 1.,
                dot_scale: DOT_DONE,
                dot: 0.,
                ..rest
            },
            State::Stopped => Look {
                ring: 1.,
                scale: RING_STOPPED,
                grey: 1.,
                dot: 0.,
                ..rest
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Inks {
    title: Hsla,
    stopped: Hsla,
}

impl Inks {
    fn of(&self, look: Look) -> Hsla {
        mix(self.title, self.stopped, look.grey)
    }
}

fn paint(look: Look, bounds: Bounds<Pixels>, inks: Inks, selected: bool, window: &mut Window) {
    let lift = if selected {
        RING_WORKING_SELECTED / RING_WORKING
    } else {
        1.
    };
    let centre = bounds.center();
    let ring = RING * look.scale;
    let colour = inks.of(look);
    if look.ring > 0. && ring > 0. {
        let outer = ring + RING_STROKE / 2.;
        let square = Bounds::new(
            point(centre.x - px(outer), centre.y - px(outer)),
            gpui::size(px(2. * outer), px(2. * outer)),
        );
        let colour = colour.opacity((look.ring * lift).min(1.));
        window.paint_quad(quad(
            square,
            px(outer),
            transparent_black(),
            px(RING_STROKE),
            colour,
            BorderStyle::Solid,
        ));
    }
    if look.dot > 0. {
        let middle = point(centre.x, centre.y - px(RING * (1. - look.inward)));
        dot(
            middle,
            DOT * look.dot_scale,
            colour.opacity(look.dot),
            window,
        );
    }
}

fn dot(middle: Point<Pixels>, radius: f32, colour: Hsla, window: &mut Window) {
    let square = Bounds::new(
        point(middle.x - px(radius), middle.y - px(radius)),
        gpui::size(px(2. * radius), px(2. * radius)),
    );
    window.paint_quad(fill(square, colour).corner_radii(px(radius)));
}

fn mix(from: Hsla, to: Hsla, way: f32) -> Hsla {
    if way <= 0. {
        return from;
    }
    if way >= 1. {
        return to;
    }
    let (a, b) = (gpui::Rgba::from(from), gpui::Rgba::from(to));
    let lerp = |a: f32, b: f32| a + (b - a) * way;
    gpui::Rgba {
        r: lerp(a.r, b.r),
        g: lerp(a.g, b.g),
        b: lerp(a.b, b.b),
        a: lerp(a.a, b.a),
    }
    .into()
}

impl Shell {
    pub(super) fn status_mark(&self, dot: Dot) -> AnyElement {
        let look = Look::of(State::from(dot));
        let inks = Inks {
            title: self.palette.text(TITLE),
            stopped: Hsla::from(self.palette.ink).opacity(STOPPED),
        };
        canvas(
            |_, _, _| {},
            move |bounds, _, window, _| paint(look, bounds, inks, false, window),
        )
        .size(px(GLYPH))
        .into_any_element()
    }
}
