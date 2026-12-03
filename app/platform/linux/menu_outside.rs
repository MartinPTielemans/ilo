use std::{
    cell::{Cell, RefCell},
    ffi::c_void,
    os::fd::AsRawFd as _,
    rc::Rc,
};

use gpui::{
    App, AppContext as _, Bounds, Context, DispatchPhase, IntoElement, MouseButton, MouseDownEvent,
    MouseExitEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Render, ScrollEvent, Styled as _,
    Window, WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind, WindowOptions,
    canvas, point, px, size,
};
use x11rb::{
    connection::Connection as _,
    protocol::{
        Event,
        xproto::{
            self, ConfigureWindowAux, ConnectionExt as _, CreateWindowAux, EventMask, StackMode,
            WindowClass,
        },
    },
    rust_connection::RustConnection,
};

use browser::menu::{self, Pointer};

use crate::{bc, overlays, platform};

const MOVED: i32 = 0;
const PRESSED: i32 = 1;
const RIGHT_PRESSED: i32 = 2;
const SCROLLED: i32 = 4;

type PointerFn = extern "C" fn(i32, f64, f64) -> bool;

#[derive(Clone, Copy)]
struct Shown {
    ui_view: *mut c_void,
    over: Option<*mut c_void>,
    origin: Point<Pixels>,
    placed: Point<Pixels>,
}

struct Catcher;

thread_local! {
    static POINTER: Cell<Option<PointerFn>> = const { Cell::new(None) };
    static MENU_VIEW: Cell<Option<*mut c_void>> = const { Cell::new(None) };
    static SHOWN: Cell<Option<Shown>> = const { Cell::new(None) };
    static HELD: Cell<Option<*mut c_void>> = const { Cell::new(None) };
    static CATCHER: Cell<Option<(WindowHandle<Catcher>, *mut c_void)>> = const { Cell::new(None) };
    static CATCHER_SHOWN: Cell<bool> = const { Cell::new(false) };
    static X: RefCell<Option<Rc<RustConnection>>> = const { RefCell::new(None) };
    static X_CATCHERS: RefCell<Vec<(xproto::Window, xproto::Window)>> = const { RefCell::new(Vec::new()) };
}

pub(crate) fn added(menu_view: *mut c_void, pointer: PointerFn) {
    POINTER.set(Some(pointer));
    MENU_VIEW.set(Some(menu_view));
    if crate::WAYLAND.get() {
        crate::update_app_later(move |cx| open_catcher(menu_view, cx));
    }
}

pub(crate) fn show(
    ui_view: *mut c_void,
    over: Option<*mut c_void>,
    origin: Point<Pixels>,
    placed: Point<Pixels>,
) {
    let shown = Shown {
        ui_view,
        over,
        origin,
        placed,
    };
    if SHOWN.replace(Some(shown)).is_some() {
        return;
    }
    match crate::WAYLAND.get() {
        true => show_catcher(ui_view),
        false => catch_on_x11([Some(ui_view), over].into_iter().flatten()),
    }
}

pub(crate) fn hide() {
    if SHOWN.take().is_none() {
        return;
    }
    let held = HELD.get().is_some() && (!crate::WAYLAND.get() || gpui_linux::pointer_pressed());
    if !held {
        let_go_of_catchers();
    }
}

pub(crate) fn holds_over(view: *mut c_void) -> bool {
    HELD.get().is_some_and(|over| over == view)
}

pub(crate) fn forget_window() {
    if SHOWN.get().is_none() {
        let_go_of_catchers();
    }
}

fn let_go_of_catchers() {
    HELD.set(None);
    if let Some((_, view)) = CATCHER.get()
        && CATCHER_SHOWN.replace(false)
    {
        gpui_linux::hide_overlay(view, || {});
    }
    let catchers = X_CATCHERS.take();
    if let (false, Some(x)) = (catchers.is_empty(), X.with_borrow(Clone::clone)) {
        for (_, catcher) in catchers {
            x.destroy_window(catcher).ok();
        }
        x.flush().ok();
    }
}

fn released() {
    HELD.set(None);
    if SHOWN.get().is_none() {
        let_go_of_catchers();
    }
}

impl Render for Catcher {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        canvas(
            |_, _, _| {},
            |_, _, window, _| {
                window.on_mouse_event(|event: &MouseDownEvent, phase, _, cx| {
                    if phase == DispatchPhase::Bubble {
                        caught(event.button, event.position, cx);
                    }
                });
                window.on_mouse_event(|_: &MouseUpEvent, phase, _, _| {
                    if phase == DispatchPhase::Bubble {
                        released();
                    }
                });
                window.on_mouse_event(|_: &MouseExitEvent, phase, _, _| {
                    if phase == DispatchPhase::Bubble {
                        released();
                    }
                });
                window.on_mouse_event(|event: &MouseMoveEvent, phase, _, cx| {
                    if phase == DispatchPhase::Bubble {
                        to_menu(Pointer::Moved, event.position, cx);
                    }
                });
                window.on_mouse_event(|event: &ScrollEvent, phase, _, cx| {
                    if phase == DispatchPhase::Bubble {
                        to_menu(Pointer::Scrolled, event.position, cx);
                    }
                });
            },
        )
        .size_full()
    }
}

fn to_menu(event: Pointer, at: Point<Pixels>, cx: &mut App) -> bool {
    SHOWN
        .get()
        .is_some_and(|shown| menu::pointer(event, at - shown.origin, cx))
}

fn caught(button: MouseButton, at: Point<Pixels>, cx: &mut App) {
    let Some(shown) = SHOWN.get() else {
        return;
    };
    HELD.set(Some(shown.over.unwrap_or(shown.ui_view)));
    let event = match button {
        MouseButton::Right => Pointer::RightPressed,
        _ => Pointer::Pressed,
    };
    if !to_menu(event, at, cx) && event == Pointer::RightPressed {
        press_right_under(shown, at, cx);
    }
}

fn press_right_under(shown: Shown, at: Point<Pixels>, cx: &mut App) {
    let view = shown.over.unwrap_or(shown.ui_view);
    crate::hosts::press_right_under(view, at - shown.placed, cx);
}

fn open_catcher(menu_view: *mut c_void, cx: &mut App) {
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            point(px(0.), px(0.)),
            size(px(1.), px(1.)),
        ))),
        kind: WindowKind::Floating,
        show: false,
        focus: false,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    };
    let Ok(window) = cx.open_window(options, |_, cx| cx.new(|_| Catcher)) else {
        browser::log!("browser: couldn't open the window that takes presses outside a menu");
        return;
    };
    let Ok(view) = window.update(cx, |_, window, _| crate::ns_view(window)) else {
        return;
    };
    gpui_linux::set_overlay_under(view, menu_view);
    CATCHER.set(Some((window, view)));
    if let Some(shown) = SHOWN.get() {
        show_catcher(shown.ui_view);
    }
}

fn ignore_left(_: *mut c_void) {}

fn show_catcher(ui_view: *mut c_void) {
    let Some((_, view)) = CATCHER.get() else {
        return;
    };
    CATCHER_SHOWN.set(true);
    let content = gpui_linux::embedder_size(ui_view).unwrap_or_default();
    let bounds = Bounds::new(point(px(0.), px(0.)), content);
    crate::overlays::show_over(view, ui_view, bounds, px(0.), false, ignore_left);
}

fn connection() -> Option<Rc<RustConnection>> {
    if X.with_borrow(Option::is_none) {
        let (connection, _) = x11rb::connect(None).ok()?;
        let fd = connection.stream().as_raw_fd();
        X.set(Some(Rc::new(connection)));
        extern "C" fn ready() {
            pump();
        }
        unsafe { platform::host_watch_fd(fd, ready) };
    }
    X.with_borrow(Clone::clone)
}

fn top_level(x: &RustConnection, view: *mut c_void) -> Option<xproto::Window> {
    let mut window = view as usize as xproto::Window;
    loop {
        let tree = x.query_tree(window).ok()?.reply().ok()?;
        if tree.parent == tree.root || tree.parent == x11rb::NONE {
            return Some(window);
        }
        window = tree.parent;
    }
}

fn catch_on_x11(views: impl Iterator<Item = *mut c_void>) {
    let Some(x) = connection() else {
        return;
    };
    let parents: Vec<_> = views.filter_map(|view| top_level(&x, view)).collect();
    let mut catchers = X_CATCHERS.take();
    catchers.retain(|&(parent, catcher)| {
        let kept = parents.contains(&parent);
        if !kept {
            x.destroy_window(catcher).ok();
        }
        kept
    });
    for parent in parents {
        if let Some(&(_, catcher)) = catchers.iter().find(|(each, _)| *each == parent) {
            let top = ConfigureWindowAux::new().stack_mode(StackMode::ABOVE);
            x.configure_window(catcher, &top).ok();
            continue;
        }
        let Ok(catcher) = x.generate_id() else {
            continue;
        };
        let hears = CreateWindowAux::new().event_mask(
            EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE | EventMask::POINTER_MOTION,
        );
        let made = x.create_window(
            0,
            catcher,
            parent,
            0,
            0,
            i16::MAX as u16,
            i16::MAX as u16,
            0,
            WindowClass::INPUT_ONLY,
            0,
            &hears,
        );
        if made.is_ok() {
            x.map_window(catcher).ok();
            catchers.push((parent, catcher));
        }
    }
    x.flush().ok();
    X_CATCHERS.set(catchers);
    extern "C" fn pump_queued() {
        pump();
    }
    overlays::later(pump_queued);
}

pub(crate) fn take_queued() {
    if !crate::WAYLAND.get() {
        pump();
    }
}

pub(crate) fn focus_moved_under() -> bool {
    let (Some(x), Some(shown)) = (X.with_borrow(Clone::clone), SHOWN.get()) else {
        return false;
    };
    if crate::WAYLAND.get() {
        return false;
    }
    let Some(focus) = (x.get_input_focus().ok()).and_then(|cookie| cookie.reply().ok()) else {
        return false;
    };
    let as_window = |view: *mut c_void| view as usize as xproto::Window;
    let ui_view = as_window(shown.ui_view);
    let browser = (x.query_tree(ui_view).ok())
        .and_then(|cookie| cookie.reply().ok())
        .map(|tree| tree.parent);
    let ours = [
        Some(ui_view),
        browser,
        shown.over.map(as_window),
        MENU_VIEW.get().map(as_window),
    ];
    let mut window = focus.focus;
    let mut kept = false;
    while window > 1 && !kept {
        kept = ours.contains(&Some(window));
        let Some(tree) = (x.query_tree(window).ok()).and_then(|cookie| cookie.reply().ok()) else {
            break;
        };
        window = match tree.parent == tree.root {
            true => x11rb::NONE,
            false => tree.parent,
        };
    }
    browser::log!(
        "browser: menu focus went to {:#x}, browser {:#x}, kept {kept}",
        focus.focus,
        browser.unwrap_or_default()
    );
    extern "C" fn pump_queued() {
        pump();
    }
    overlays::later(pump_queued);
    kept
}

fn x11_kind(button: u8) -> i32 {
    match button {
        3 => RIGHT_PRESSED,
        4..=7 => SCROLLED,
        _ => PRESSED,
    }
}

fn is_catcher(window: xproto::Window) -> bool {
    X_CATCHERS.with_borrow(|catchers| catchers.iter().any(|&(_, catcher)| catcher == window))
}

fn pump() {
    let Some(x) = X.with_borrow(Clone::clone) else {
        return;
    };
    while let Ok(Some(event)) = x.poll_for_event() {
        match event {
            Event::ButtonPress(press) if is_catcher(press.event) => {
                let kind = x11_kind(press.detail);
                if kind != SCROLLED
                    && let Some(shown) = SHOWN.get()
                {
                    HELD.set(Some(shown.over.unwrap_or(shown.ui_view)));
                }
                let shown = SHOWN.get();
                let taken = to_menu_on_x11(&x, kind, press.root, press.root_x, press.root_y);
                if let (false, RIGHT_PRESSED, Some(shown)) = (taken, kind, shown)
                    && let Some(at) = in_ui_view(&x, shown, press.root, press.root_x, press.root_y)
                {
                    crate::update_app(|cx| press_right_under(shown, at, cx));
                }
            }
            Event::ButtonRelease(release) if !(4..=7).contains(&release.detail) => {
                if HELD.get().is_some() {
                    released();
                }
            }
            Event::MotionNotify(motion) if is_catcher(motion.event) => {
                to_menu_on_x11(&x, MOVED, motion.root, motion.root_x, motion.root_y);
            }
            Event::Error(error) => {
                browser::log!(
                    "browser: the window that takes presses outside a menu failed: {:?}",
                    error.error_kind
                );
            }
            _ => {}
        }
    }
}

fn to_menu_on_x11(
    x: &RustConnection,
    kind: i32,
    root: xproto::Window,
    root_x: i16,
    root_y: i16,
) -> bool {
    let (Some(pointer), Some(shown)) = (POINTER.get(), SHOWN.get()) else {
        return false;
    };
    let Some(at) = in_ui_view(x, shown, root, root_x, root_y) else {
        return false;
    };
    let in_menu = at - shown.origin;
    pointer(kind, f64::from(in_menu.x), f64::from(in_menu.y))
}

fn in_ui_view(
    x: &RustConnection,
    shown: Shown,
    root: xproto::Window,
    root_x: i16,
    root_y: i16,
) -> Option<Point<Pixels>> {
    let at = (x.translate_coordinates(root, shown.ui_view as usize as u32, root_x, root_y))
        .ok()?
        .reply()
        .ok()?;
    let scale = unsafe { bc::bc_display_scale() } as f32;
    Some(point(
        px(f32::from(at.dst_x) / scale),
        px(f32::from(at.dst_y) / scale),
    ))
}
