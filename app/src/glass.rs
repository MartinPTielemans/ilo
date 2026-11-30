use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use gpui::{Bounds, IntoElement, Pixels, Point, Styled, Window, WindowId, canvas, point, size};

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Plate {
    pub bounds: Bounds<Pixels>,
    pub radius: f32,
    pub opacity: f32,
    pub light: bool,
}

pub type Tell = fn(&Window, Plate) -> bool;

thread_local! {
    static HOST: Cell<Option<Tell>> = const { Cell::new(None) };
    static SCALE: Cell<Option<(f32, Point<Pixels>)>> = const { Cell::new(None) };
    static TOLD: RefCell<HashMap<WindowId, Plate>> = RefCell::default();
}

pub fn set_host(tell: Tell) {
    HOST.set(Some(tell));
}

pub(crate) fn scaled<R>(factor: f32, origin: Point<Pixels>, paint: impl FnOnce() -> R) -> R {
    let was = SCALE.replace(Some((factor, origin)));
    let painted = paint();
    SCALE.set(was);
    painted
}

pub fn under(radius: f32, opacity: f32, light: bool) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let Some(tell) = HOST.get() else {
                return;
            };
            let plate = match SCALE.get() {
                Some((factor, origin)) => Plate {
                    bounds: scaled_about(bounds, factor, origin),
                    radius: radius * factor,
                    opacity,
                    light,
                },
                None => Plate {
                    bounds,
                    radius,
                    opacity,
                    light,
                },
            };
            let window_id = window.window_handle().window_id();
            let moved = TOLD.with_borrow(|told| told.get(&window_id) != Some(&plate));
            if moved && tell(window, plate) {
                TOLD.with_borrow_mut(|told| told.insert(window_id, plate));
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

fn scaled_about(bounds: Bounds<Pixels>, factor: f32, origin: Point<Pixels>) -> Bounds<Pixels> {
    let at = |edge: Pixels, about: Pixels| about + (edge - about) * factor;
    Bounds::new(
        point(at(bounds.origin.x, origin.x), at(bounds.origin.y, origin.y)),
        size(bounds.size.width * factor, bounds.size.height * factor),
    )
}

#[cfg(test)]
mod tests;
