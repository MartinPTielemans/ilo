use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use gpui::{Bounds, IntoElement, Pixels, Size, Styled, Window, WindowId, canvas};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plate {
    pub bounds: Bounds<Pixels>,
    pub radius: f32,
    pub dark: bool,
}

pub type Tell = fn(&Window, Plate) -> bool;

thread_local! {
    static HOST: Cell<Option<Tell>> = const { Cell::new(None) };
    static TOLD: RefCell<HashMap<WindowId, (Plate, Size<Pixels>)>> = RefCell::default();
}

pub fn set_host(tell: Tell) {
    HOST.set(Some(tell));
}

pub fn live() -> bool {
    HOST.get().is_some()
}

pub fn plate(radius: f32, dark: bool) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let Some(tell) = HOST.get() else {
                return;
            };
            let plate = Plate {
                bounds,
                radius,
                dark,
            };
            let window_id = window.window_handle().window_id();
            let shape = (plate, window.viewport_size());
            let moved = TOLD.with_borrow(|told| told.get(&window_id) != Some(&shape));
            if moved && tell(window, plate) {
                TOLD.with_borrow_mut(|told| told.insert(window_id, shape));
            }
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}
