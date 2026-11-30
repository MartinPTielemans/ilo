use gpui::{
    BorderStyle, Bounds, Hsla, PathBuilder, Pixels, Point, Window, fill, point, px, quad,
    transparent_black,
};

use crate::agents::task::Dot;
use crate::tokens::shell::task::{
    DOT, DOT_ASKS, DOT_DONE, RING, RING_DONE, RING_STOPPED, RING_STROKE, RING_WORKING,
    RING_WORKING_SELECTED,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum State {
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
pub(super) struct Look {
    ring: f32,
    scale: f32,
    grey: f32,
    inward: f32,
    dot_scale: f32,
    dot: f32,
}

impl Look {
    pub(super) fn of(state: State) -> Self {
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
pub(super) struct Inks {
    pub(super) title: Hsla,
    pub(super) stopped: Hsla,
}

impl Inks {
    fn of(&self, look: Look) -> Hsla {
        mix(self.title, self.stopped, look.grey)
    }
}

pub(super) fn at_rest(state: State) -> Option<Mark> {
    (state == State::Working).then_some(Mark::Ring { turns: 0. })
}

pub(super) fn paint(
    look: Look,
    bounds: Bounds<Pixels>,
    inks: Inks,
    selected: bool,
    window: &mut Window,
) {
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

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Mark {
    Ring { turns: f32 },
    Pause,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct MarkInks {
    pub(super) ink: Hsla,
    pub(super) on_primary: Hsla,
    pub(super) needs_you: Hsla,
}

pub(super) fn paint_mark(mark: Mark, bounds: Bounds<Pixels>, inks: MarkInks, window: &mut Window) {
    use crate::tokens::shell::task_card::{
        PAUSE, PAUSE_BOTTOM, PAUSE_LEFT, PAUSE_RIGHT, PAUSE_STROKE, PAUSE_TOP, RING as CARD_RING,
        RING_STROKE as CARD_STROKE, TRACK,
    };
    let centre = bounds.center();
    let at = |x: f32, y: f32| point(bounds.origin.x + px(x), bounds.origin.y + px(y));
    let circle = |radius: f32, stroke: f32, colour: Hsla, window: &mut Window| {
        let outer = radius + stroke / 2.;
        let square = Bounds::new(
            point(centre.x - px(outer), centre.y - px(outer)),
            gpui::size(px(2. * outer), px(2. * outer)),
        );
        let ring = quad(
            square,
            px(outer),
            transparent_black(),
            px(stroke),
            colour,
            BorderStyle::Solid,
        );
        window.paint_quad(ring);
    };
    let stroke = |points: &[Point<Pixels>], width: f32, colour: Hsla, window: &mut Window| {
        let mut path = PathBuilder::stroke(px(width));
        path.move_to(points[0]);
        for &each in &points[1..] {
            path.line_to(each);
        }
        if let Ok(path) = path.build() {
            window.paint_path(path, colour);
        }
        for &end in points {
            dot(end, width / 2., colour, window);
        }
    };
    match mark {
        Mark::Ring { turns } => {
            circle(CARD_RING, CARD_STROKE, inks.ink.opacity(TRACK), window);
            let on = |turn: f32| {
                let angle = turn * std::f32::consts::TAU;
                point(
                    centre.x + px(CARD_RING * angle.sin()),
                    centre.y - px(CARD_RING * angle.cos()),
                )
            };
            let (from, to) = (on(turns), on(turns + 0.25));
            let mut path = PathBuilder::stroke(px(CARD_STROKE));
            path.move_to(from);
            let radii = point(px(CARD_RING), px(CARD_RING));
            path.arc_to(radii, px(0.), false, true, to);
            if let Ok(path) = path.build() {
                window.paint_path(path, inks.ink);
            }
            for end in [from, to] {
                dot(end, CARD_STROKE / 2., inks.ink, window);
            }
        }
        Mark::Pause => {
            dot(centre, PAUSE, inks.needs_you, window);
            for x in [PAUSE_LEFT, PAUSE_RIGHT] {
                let bar = [at(x, PAUSE_TOP), at(x, PAUSE_BOTTOM)];
                stroke(&bar, PAUSE_STROKE, inks.on_primary, window);
            }
        }
    }
}

const FROM_SQUARE: (f32, f32, f32, f32, f32) = (1.1, 1.6, 9.8, 8.8, 2.4);
const FROM_CHEVRON: [(f32, f32); 3] = [(3.7, 4.6), (5.3, 6.), (3.7, 7.4)];
const FROM_LINE: [(f32, f32); 2] = [(6.6, 7.5), (8.4, 7.5)];

pub(super) fn paint_from_mark(bounds: Bounds<Pixels>, colour: Hsla, window: &mut Window) {
    use crate::tokens::shell::task_card::FROM_STROKE as STROKE;
    let at = |(x, y): (f32, f32)| point(bounds.origin.x + px(x), bounds.origin.y + px(y));
    let (x, y, width, height, radius) = FROM_SQUARE;
    let square = Bounds::new(
        at((x - STROKE / 2., y - STROKE / 2.)),
        gpui::size(px(width + STROKE), px(height + STROKE)),
    );
    window.paint_quad(quad(
        square,
        px(radius + STROKE / 2.),
        transparent_black(),
        px(STROKE),
        colour,
        BorderStyle::Solid,
    ));
    for points in [&FROM_CHEVRON[..], &FROM_LINE[..]] {
        let mut path = PathBuilder::stroke(px(STROKE));
        path.move_to(at(points[0]));
        for &each in &points[1..] {
            path.line_to(at(each));
        }
        if let Ok(path) = path.build() {
            window.paint_path(path, colour);
        }
        for &end in points {
            dot(at(end), STROKE / 2., colour, window);
        }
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

#[cfg(test)]
mod tests {
    use gpui::{Hsla, hsla};

    use super::{Inks, Look, Mark, State, at_rest};

    #[test]
    fn no_glyph_is_green_and_work_is_the_cards_ring() {
        let ink = |h: f32| -> Hsla { hsla(h, 0.5, 0.5, 1.) };
        let inks = Inks {
            title: ink(0.),
            stopped: ink(0.8),
        };
        assert_eq!(at_rest(State::Working), Some(Mark::Ring { turns: 0. }));
        for state in [State::Asks, State::Done, State::Stopped] {
            assert_eq!(at_rest(state), None, "{state:?} keeps today's glyph");
        }
        assert_eq!(inks.of(Look::of(State::Asks)), inks.title);
        assert_eq!(inks.of(Look::of(State::Stopped)), inks.stopped);
        let done = Look::of(State::Done);
        assert_eq!((done.ring, done.dot), (0., 0.));
    }
}
