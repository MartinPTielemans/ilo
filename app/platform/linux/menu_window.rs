use std::{
    cell::Cell,
    ffi::{c_char, c_void},
};

use gpui::{Bounds, Pixels, Size, point, px, size};

use crate::{bc, menu_outside, overlays};

struct Menu {
    view: *mut c_void,
    dismissed: extern "C" fn(),
    choose: extern "C" fn(*const c_char) -> bool,
}

thread_local! {
    static MENU: Cell<Option<&'static Menu>> = const { Cell::new(None) };
    static SHOWN: Cell<Option<(*mut c_void, bc::bc_id, Size<Pixels>)>> = const { Cell::new(None) };
    static OVER: Cell<Option<*mut c_void>> = const { Cell::new(None) };
    static PAGE_HAD_KEYBOARD: Cell<Option<bc::bc_id>> = const { Cell::new(None) };
}

pub(crate) fn ui_pressed(window: bc::bc_id) {
    let mut page = bc::bc_rect {
        x: 0.,
        y: 0.,
        width: 0.,
        height: 0.,
    };
    if unsafe { bc::bc_window_keyboard_page(window, &mut page) } {
        PAGE_HAD_KEYBOARD.set(Some(window));
        extern "C" fn pressed_handled() {
            PAGE_HAD_KEYBOARD.set(None);
        }
        overlays::later(pressed_handled);
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn host_add_menu_window(
    view: *mut c_void,
    pointer: extern "C" fn(kind: i32, x: f64, y: f64) -> bool,
    dismissed: extern "C" fn(),
    choose: extern "C" fn(*const c_char) -> bool,
) {
    gpui_linux::set_overlay_menu(view);
    menu_outside::added(view, pointer);
    MENU.set(Some(Box::leak(Box::new(Menu {
        view,
        dismissed,
        choose,
    }))));
}

pub(crate) fn set_panels(panels: &[Bounds<Pixels>]) {
    let Some(menu) = MENU.get() else { return };
    gpui_linux::set_overlay_pointer(menu.view, Some(panels));
    if !gpui_linux::overlays_blend() {
        let square = |panel: &Bounds<Pixels>| {
            let (left, top) = (f32::from(panel.left()), f32::from(panel.top()));
            let (right, bottom) = (f32::from(panel.right()), f32::from(panel.bottom()));
            vec![
                (left, top, 0.),
                (right, top, 0.),
                (right, bottom, 0.),
                (left, bottom, 0.),
            ]
        };
        gpui_linux::set_overlay_outlines(menu.view, &panels.iter().map(square).collect::<Vec<_>>());
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn host_show_menu_window(
    ui_view: *mut c_void,
    _in_reveal: bool,
    left: f64,
    top: f64,
    width: f64,
    height: f64,
) {
    let Some(menu) = MENU.get() else { return };
    let (over, (ui_view, origin)) = match overlays::placed(ui_view) {
        Some((browser, bounds)) => (Some(ui_view), (browser, bounds.origin)),
        None => (None, (ui_view, point(px(0.), px(0.)))),
    };
    let window = crate::window_with_view(ui_view);
    if window == 0 && crate::settings_window::shown() != Some(ui_view) {
        return;
    }
    if SHOWN.get().is_some_and(|(shown, _, _)| shown != ui_view) {
        host_hide_menu_window();
    }
    if SHOWN.get().is_none() {
        let content = gpui_linux::embedder_size(ui_view).unwrap_or_default();
        SHOWN.set(Some((ui_view, window, content)));
        OVER.set(over);
        if window != 0 {
            if PAGE_HAD_KEYBOARD.take() == Some(window) {
                unsafe { bc::bc_window_focus_page(window) };
            }
            overlays::lend_keyboard(window, menu.view, true);
        }
    }
    let bounds = Bounds::new(
        origin + point(px(left as f32), px(top as f32)),
        size(px(width as f32), px(height as f32)),
    );
    menu_outside::show(ui_view, over, bounds.origin);
    crate::overlays::show_over(menu.view, ui_view, bounds, px(0.), true, left_menu);
    browser::log!("browser: menu window at {left:.0},{top:.0} {width:.0}x{height:.0}");
}

#[unsafe(no_mangle)]
pub extern "C" fn host_hide_menu_window() {
    let (Some(menu), Some((_, window, _))) = (MENU.get(), SHOWN.take()) else {
        return;
    };
    OVER.take();
    menu_outside::hide();
    let view = menu.view;
    if window != 0 && crate::WAYLAND.get() {
        overlays::lend_keyboard(window, view, false);
        gpui_linux::hide_overlay(view, overlays::menu_hidden);
    } else {
        gpui_linux::hide_overlay(view, move || {
            let again = SHOWN.get().is_some_and(|(_, shown, _)| shown == window);
            if window != 0 && again {
                return;
            }
            if window != 0 {
                overlays::lend_keyboard(window, view, false);
            }
            overlays::menu_hidden();
        });
    }
    browser::log!("browser: menu window hidden");
}

#[unsafe(no_mangle)]
pub extern "C" fn host_menu_area(ui_view: *mut c_void, _in_reveal: bool, area: *mut f64) {
    let (ui_view, origin) = overlays::placed(ui_view)
        .map_or((ui_view, point(px(0.), px(0.))), |(browser, bounds)| {
            (browser, bounds.origin)
        });
    let content = gpui_linux::embedder_size(ui_view).unwrap_or_default();
    let (x, y) = (f64::from(origin.x), f64::from(origin.y));
    let edges = [
        -x,
        -y,
        f64::from(content.width) - x,
        f64::from(content.height) - y,
    ];
    // SAFETY: the caller passes four.
    unsafe { std::slice::from_raw_parts_mut(area, 4) }.copy_from_slice(&edges);
}

pub(crate) fn forget_window(ui_view: *mut c_void) {
    if SHOWN.get().is_some_and(|(over, _, _)| over == ui_view)
        && let Some(menu) = MENU.get()
    {
        host_hide_menu_window();
        overlays::later(menu.dismissed);
    }
}

pub(crate) fn resized(ui_view: *mut c_void) {
    if let Some((over, _, content)) = SHOWN.get()
        && over == ui_view
        && gpui_linux::embedder_size(ui_view).unwrap_or_default() != content
        && let Some(menu) = MENU.get()
    {
        gpui_linux::leave_overlay(menu.view);
    }
}

pub(crate) fn over(view: *mut c_void) -> bool {
    (SHOWN.get().is_some() && OVER.get() == Some(view)) || menu_outside::holds_over(view)
}

pub(crate) fn shown() -> Option<*mut c_void> {
    SHOWN.get().and(MENU.get()).map(|menu| menu.view)
}

pub(crate) fn choose(title: *const c_char) -> bool {
    shown().is_some() && MENU.get().is_some_and(|menu| (menu.choose)(title))
}

pub(crate) fn dismiss() -> bool {
    let Some(view) = shown() else { return false };
    gpui_linux::leave_overlay(view);
    true
}

fn left_menu(_: *mut c_void) {
    menu_outside::forward_caught();
    if SHOWN.get().is_some()
        && let Some(menu) = MENU.get()
    {
        (menu.dismissed)();
    }
}
