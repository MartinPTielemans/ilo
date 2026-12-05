use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use gpui::{
    Background, Bounds, BoxShadow, Div, IntoElement, ParentElement, Pixels, Size, Styled, Window,
    WindowId, canvas, div, linear_color_stop, linear_gradient, point, prelude::*, px, rgba,
};

use crate::cell::line;
use crate::tokens::{SurfaceStyle, Theme};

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

pub fn clear(window: &Window) {
    TOLD.with_borrow_mut(|told| told.remove(&window.window_handle().window_id()));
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

pub fn translucent(style: SurfaceStyle) -> bool {
    style.translucent(live())
}

pub fn fill(theme: &Theme, style: SurfaceStyle) -> Background {
    match translucent(style) {
        true => linear_gradient(
            155.,
            linear_color_stop(rgba(theme.glass_top), 0.),
            linear_color_stop(rgba(theme.glass_bottom), 1.),
        ),
        false => rgba(theme.glass_solid).into(),
    }
}

pub fn shadows(theme: &Theme) -> Vec<BoxShadow> {
    vec![
        BoxShadow {
            color: rgba(theme.glass_rim).into(),
            offset: point(px(0.), px(1.)),
            blur_radius: px(0.),
            spread_radius: px(0.),
            inset: true,
        },
        line(theme.glass_line),
        BoxShadow {
            color: rgba(theme.glass_shadow).into(),
            offset: point(px(0.), px(6.)),
            blur_radius: px(16.),
            spread_radius: px(0.),
            inset: false,
        },
    ]
}

pub fn pill_shadows(theme: &Theme) -> Vec<BoxShadow> {
    vec![
        BoxShadow {
            color: rgba(theme.glass_rim).into(),
            offset: point(px(0.), px(1.)),
            blur_radius: px(0.),
            spread_radius: px(0.),
            inset: true,
        },
        line(theme.glass_line),
        BoxShadow {
            color: rgba(theme.glass_shadow).into(),
            offset: point(px(0.), px(2.)),
            blur_radius: px(8.),
            spread_radius: px(0.),
            inset: false,
        },
    ]
}

pub fn dark(theme: &Theme) -> bool {
    std::ptr::eq(theme, Theme::of(true))
}

pub fn pane(theme: &'static Theme, style: SurfaceStyle, radius: f32) -> Div {
    div()
        .relative()
        .rounded(px(radius))
        .bg(fill(theme, style))
        .shadow(shadows(theme))
        .when(translucent(style), |pane| {
            pane.child(plate(radius, dark(theme)))
        })
}

pub fn pill_pane(theme: &'static Theme, style: SurfaceStyle, radius: f32) -> Div {
    div()
        .relative()
        .rounded(px(radius))
        .bg(fill(theme, style))
        .shadow(pill_shadows(theme))
        .when(translucent(style), |pane| {
            pane.child(plate(radius, dark(theme)))
        })
}
