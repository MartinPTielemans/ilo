use gpui::{PathBuilder, Pixels, Point, Rgba, Window, point, px};

use crate::elevation::Level;
use crate::tokens::theme_picker::{
    ARROW, ARROW_FOOT_RADIUS, ARROW_TIP_RADIUS, CARD_WIDTH, EDGE_INSET, GAP as FORM_GAP,
    MARGIN as FORM_MARGIN, RADIUS as FORM_RADIUS,
};

pub const FORM_WIDTH: f32 = ARROW + CARD_WIDTH;
const TIP_SHORT: f32 = ARROW_TIP_RADIUS * (std::f32::consts::SQRT_2 - 1.);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum At {
    Row(Point<f32>),
    Edge(f32),
    Beside { edge: f32, top: f32 },
}

pub fn card_x(left: bool) -> f32 {
    if left { 0. } else { ARROW }
}

pub fn corners_of(arrow_y: Option<f32>, left: bool, height: f32) -> Vec<(f32, f32, f32)> {
    let card = [
        (ARROW, 0., FORM_RADIUS),
        (FORM_WIDTH, 0., FORM_RADIUS),
        (FORM_WIDTH, height, FORM_RADIUS),
        (ARROW, height, FORM_RADIUS),
    ];
    let mut corners = match arrow_y {
        None => card.to_vec(),
        Some(arrow_y) => {
            let mut corners = vec![
                (0., arrow_y, ARROW_TIP_RADIUS),
                (ARROW, arrow_y - ARROW, ARROW_FOOT_RADIUS),
            ];
            corners.extend(card);
            corners.push((ARROW, arrow_y + ARROW, ARROW_FOOT_RADIUS));
            corners
        }
    };
    if left {
        for corner in &mut corners {
            corner.0 = FORM_WIDTH - corner.0;
        }
        corners[1..].reverse();
    }
    corners
}

pub fn placed_of(at: At, left: bool, height: f32, card: f32) -> (f32, f32, Option<f32>) {
    let anchor = match at {
        At::Edge(x) | At::Beside { edge: x, .. } if left => {
            return (x - EDGE_INSET - CARD_WIDTH, EDGE_INSET, None);
        }
        At::Edge(x) | At::Beside { edge: x, .. } => {
            return (x + EDGE_INSET - ARROW, EDGE_INSET, None);
        }
        At::Row(anchor) => anchor,
    };
    let top = (anchor.y - card / 2.)
        .min(height - FORM_MARGIN - card)
        .max(FORM_MARGIN);
    let reach = FORM_RADIUS + ARROW + ARROW_FOOT_RADIUS;
    let arrow_y = (anchor.y - top).clamp(reach, card - reach);
    let x = if left {
        anchor.x - FORM_GAP + TIP_SHORT - FORM_WIDTH
    } else {
        anchor.x + FORM_GAP - TIP_SHORT
    };
    (x, top, Some(arrow_y))
}

fn inset_corners(corners: &[(f32, f32, f32)], inset: f32) -> Vec<(Point<f32>, f32, bool)> {
    let count = corners.len();
    let at = |index: usize| {
        let (x, y, _) = corners[index % count];
        point(x, y)
    };
    let unit = |from: Point<f32>, to: Point<f32>| {
        let (dx, dy) = (to.x - from.x, to.y - from.y);
        let length = (dx * dx + dy * dy).sqrt();
        point(dx / length, dy / length)
    };
    (0..count)
        .map(|index| {
            let (before, here, after) = (at(index + count - 1), at(index), at(index + 1));
            let (along_in, along_out) = (unit(before, here), unit(here, after));
            let normal_in = point(-along_in.y, along_in.x);
            let normal_out = point(-along_out.y, along_out.x);
            let scale = inset / (1. + normal_in.x * normal_out.x + normal_in.y * normal_out.y);
            let moved = point(
                here.x + (normal_in.x + normal_out.x) * scale,
                here.y + (normal_in.y + normal_out.y) * scale,
            );
            let convex = along_in.x * along_out.y - along_in.y * along_out.x > 0.;
            let radius = corners[index].2;
            let radius = if radius == 0. {
                0.
            } else if convex {
                (radius - inset).max(0.)
            } else {
                radius + inset
            };
            (moved, radius, convex)
        })
        .collect()
}

pub(crate) fn outline(
    path: &mut PathBuilder,
    origin: Point<Pixels>,
    corners: &[(f32, f32, f32)],
    inset: f32,
) {
    let to = |at: Point<f32>| origin + point(px(at.x), px(at.y));
    trace(corners, inset, |step| match step {
        Step::Move(at) => path.move_to(to(at)),
        Step::Line(at) => path.line_to(to(at)),
        Step::Arc(radius, convex, at) => {
            path.arc_to(point(px(radius), px(radius)), px(0.), false, convex, to(at))
        }
        Step::Close => path.close(),
    });
}

pub fn outline_svg(corners: &[(f32, f32, f32)], x: f32, y: f32) -> String {
    let mut data = String::new();
    trace(corners, 0., |step| {
        data += &match step {
            Step::Move(at) => format!("M{} {}", at.x + x, at.y + y),
            Step::Line(at) => format!("L{} {}", at.x + x, at.y + y),
            Step::Arc(radius, convex, at) => {
                format!(
                    "A{radius} {radius} 0 0 {} {} {}",
                    u8::from(convex),
                    at.x + x,
                    at.y + y
                )
            }
            Step::Close => "Z".into(),
        }
    });
    data
}

enum Step {
    Move(Point<f32>),
    Line(Point<f32>),
    Arc(f32, bool, Point<f32>),
    Close,
}

fn trace(corners: &[(f32, f32, f32)], inset: f32, mut step: impl FnMut(Step)) {
    let corners = inset_corners(corners, inset);
    let count = corners.len();
    for index in 0..count {
        let (here, radius, convex) = corners[index];
        let before = corners[(index + count - 1) % count].0;
        let after = corners[(index + 1) % count].0;
        let toward = |other: Point<f32>, by: f32| {
            let (dx, dy) = (other.x - here.x, other.y - here.y);
            let length = (dx * dx + dy * dy).sqrt();
            point(here.x + dx / length * by, here.y + dy / length * by)
        };
        let (dx0, dy0) = (before.x - here.x, before.y - here.y);
        let (dx1, dy1) = (after.x - here.x, after.y - here.y);
        let lengths = ((dx0 * dx0 + dy0 * dy0) * (dx1 * dx1 + dy1 * dy1)).sqrt();
        let cos = (dx0 * dx1 + dy0 * dy1) / lengths;
        let half = cos.clamp(-1., 1.).acos() / 2.;
        let along = if radius > 0. { radius / half.tan() } else { 0. };
        let (start, end) = (toward(before, along), toward(after, along));
        step(if index == 0 {
            Step::Move(start)
        } else {
            Step::Line(start)
        });
        if radius > 0. {
            step(Step::Arc(radius, convex, end));
        }
    }
    step(Step::Close);
}

pub(crate) fn paint_card(
    origin: Point<Pixels>,
    corners: &[(f32, f32, f32)],
    color: Rgba,
    window: &mut Window,
) {
    let mut fill = PathBuilder::fill();
    outline(&mut fill, origin, corners, 0.);
    if let Ok(path) = fill.build() {
        window.paint_path(path, color);
    }
    let mut edge = PathBuilder::stroke(px(1.));
    outline(&mut edge, origin, corners, 0.5);
    if let Ok(path) = edge.build() {
        window.paint_path(path, Level::Modal.rim());
    }
}
