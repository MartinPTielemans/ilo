use std::{
    cell::{Cell, RefCell},
    ffi::c_void,
    os::fd::AsRawFd as _,
    rc::Rc,
};

use gpui::{
    App, AppContext as _, Bounds, Context, DispatchPhase, IntoElement, MouseButton, MouseDownEvent,
    MouseUpEvent, Pixels, PlatformInput, Point, Render, ScrollEvent, Styled as _, Window,
    WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind, WindowOptions, canvas,
    point, px, size,
};
use x11rb::{
    connection::Connection as _,
    protocol::{
        Event,
        xproto::{self, Allow, ButtonIndex, ConnectionExt as _, EventMask, GrabMode, ModMask},
    },
    rust_connection::RustConnection,
};

use crate::{bc, platform};

const PRESSED: i32 = 1;
const RIGHT_PRESSED: i32 = 2;
const RELEASED: i32 = 3;
const SCROLLED: i32 = 4;

type Pointer = extern "C" fn(i32, f64, f64) -> bool;

#[derive(Clone, Copy)]
struct Shown {
    ui_view: *mut c_void,
    over: Option<*mut c_void>,
    origin: Point<Pixels>,
}

struct Catcher;

thread_local! {
    static POINTER: Cell<Option<Pointer>> = const { Cell::new(None) };
    static SHOWN: Cell<Option<Shown>> = const { Cell::new(None) };
    static X: RefCell<Option<Rc<RustConnection>>> = const { RefCell::new(None) };
    static GRABBED: RefCell<Vec<xproto::Window>> = const { RefCell::new(Vec::new()) };
    static CATCHER: Cell<Option<(WindowHandle<Catcher>, *mut c_void)>> = const { Cell::new(None) };
    static HELD: Cell<Option<*mut c_void>> = const { Cell::new(None) };
    static CAUGHT: Cell<Option<(i32, Point<Pixels>)>> = const { Cell::new(None) };
    static HIDE_ON_RELEASE: Cell<bool> = const { Cell::new(false) };
}

pub(crate) fn added(menu_view: *mut c_void, pointer: Pointer) {
    POINTER.set(Some(pointer));
    if crate::WAYLAND.get() {
        crate::update_app_later(move |cx| open_catcher(menu_view, cx));
    }
}

pub(crate) fn show(ui_view: *mut c_void, over: Option<*mut c_void>, origin: Point<Pixels>) {
    let first = SHOWN
        .replace(Some(Shown {
            ui_view,
            over,
            origin,
        }))
        .is_none();
    if !first {
        return;
    }
    match crate::WAYLAND.get() {
        true => show_catcher(ui_view),
        false => grab([Some(ui_view), over].into_iter().flatten()),
    }
}

pub(crate) fn hide() {
    if SHOWN.take().is_none() {
        return;
    }
    match crate::WAYLAND.get() {
        true => hide_catcher(),
        false => ungrab(),
    }
}

pub(crate) fn holds_over(view: *mut c_void) -> bool {
    HELD.get().is_some_and(|over| over == view)
}

pub(crate) fn forward_caught() -> bool {
    let Some((kind, at)) = CAUGHT.take() else {
        return false;
    };
    forward(kind, at);
    true
}

fn forward(kind: i32, at: Point<Pixels>) {
    let (Some(pointer), Some(shown)) = (POINTER.get(), SHOWN.get()) else {
        return;
    };
    let in_menu = at - shown.origin;
    let taken = pointer(kind, f64::from(in_menu.x), f64::from(in_menu.y));
    browser::log!("browser: menu outside handed on {kind}, taken {taken}");
    if kind == RIGHT_PRESSED && !taken && shown.over.is_none() {
        press_under(shown.ui_view, at);
    }
}

fn press_under(ui_view: *mut c_void, at: Point<Pixels>) {
    crate::update_app(|cx| {
        let Some(handle) = crate::handle_with_view(ui_view) else {
            return;
        };
        handle
            .update(cx, |_, window, cx| {
                let press = MouseDownEvent {
                    button: MouseButton::Right,
                    position: at,
                    modifiers: window.modifiers(),
                    click_count: 1,
                    first_mouse: false,
                };
                window.dispatch_event(PlatformInput::MouseDown(press), cx);
            })
            .ok();
    });
}

fn soon(run: impl FnOnce() + 'static) {
    if let Some(cx) = crate::CX.with_borrow(Clone::clone) {
        cx.foreground_executor()
            .spawn(async move { run() })
            .detach();
    }
}

impl Render for Catcher {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        canvas(
            |_, _, _| {},
            |_, _, window, _| {
                window.on_mouse_event(|event: &MouseDownEvent, phase, _, _| {
                    if phase == DispatchPhase::Bubble {
                        caught(event.button, event.position);
                    }
                });
                window.on_mouse_event(|_: &MouseUpEvent, phase, _, _| {
                    if phase == DispatchPhase::Bubble {
                        let_go();
                    }
                });
                window.on_mouse_event(|event: &ScrollEvent, phase, _, _| {
                    if phase == DispatchPhase::Bubble {
                        let at = event.position;
                        soon(move || forward(SCROLLED, at));
                    }
                });
            },
        )
        .size_full()
    }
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
}

fn ignore_left(_: *mut c_void) {}

fn show_catcher(ui_view: *mut c_void) {
    HIDE_ON_RELEASE.set(false);
    let Some((_, view)) = CATCHER.get() else {
        return;
    };
    let content = gpui_linux::embedder_size(ui_view).unwrap_or_default();
    let bounds = Bounds::new(point(px(0.), px(0.)), content);
    crate::overlays::show_over(view, ui_view, bounds, px(0.), false, ignore_left);
}

fn hide_catcher() {
    if HELD.get().is_some() && gpui_linux::pointer_pressed() {
        HIDE_ON_RELEASE.set(true);
        return;
    }
    HELD.set(None);
    CAUGHT.set(None);
    if let Some((_, view)) = CATCHER.get() {
        gpui_linux::hide_overlay(view, || {});
    }
}

fn caught(button: MouseButton, at: Point<Pixels>) {
    let Some(shown) = SHOWN.get() else {
        return;
    };
    HELD.set(Some(shown.over.unwrap_or(shown.ui_view)));
    let kind = match button {
        MouseButton::Right => RIGHT_PRESSED,
        _ => PRESSED,
    };
    CAUGHT.set(Some((kind, at)));
    browser::log!(
        "browser: menu outside caught a press at {:.0},{:.0}",
        f32::from(at.x),
        f32::from(at.y)
    );
}

fn let_go() {
    browser::log!("browser: menu outside let go");
    if let Some((kind, at)) = CAUGHT.take() {
        soon(move || forward(kind, at));
    }
    soon(|| {
        HELD.set(None);
        if HIDE_ON_RELEASE.take() && SHOWN.get().is_none() {
            hide_catcher();
        }
    });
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

fn grab(views: impl Iterator<Item = *mut c_void>) {
    let Some(x) = connection() else {
        return;
    };
    let mut grabbed = Vec::new();
    for view in views {
        let view = view as usize as xproto::Window;
        let Some(tree) = (x.query_tree(view).ok()).and_then(|cookie| cookie.reply().ok()) else {
            continue;
        };
        let window = match tree.parent == tree.root || tree.parent == x11rb::NONE {
            true => view,
            false => tree.parent,
        };
        let asked = x.grab_button(
            false,
            window,
            EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE,
            GrabMode::SYNC,
            GrabMode::ASYNC,
            x11rb::NONE,
            x11rb::NONE,
            ButtonIndex::ANY,
            ModMask::ANY,
        );
        if asked.is_ok() {
            grabbed.push(window);
        }
    }
    x.flush().ok();
    GRABBED.set(grabbed);
}

fn ungrab() {
    let Some(x) = X.with_borrow(Clone::clone) else {
        return;
    };
    for window in GRABBED.take() {
        x.ungrab_button(ButtonIndex::ANY, window, ModMask::ANY).ok();
    }
    x.flush().ok();
}

fn pump() {
    let Some(x) = X.with_borrow(Clone::clone) else {
        return;
    };
    while let Ok(Some(event)) = x.poll_for_event() {
        match event {
            Event::ButtonPress(press) => {
                let kind = match press.detail {
                    3 => RIGHT_PRESSED,
                    4..=7 => SCROLLED,
                    _ => PRESSED,
                };
                let taken = pressed_on_x11(&x, kind, press.root, press.root_x, press.root_y);
                let allow = match taken {
                    true => Allow::ASYNC_POINTER,
                    false => Allow::REPLAY_POINTER,
                };
                x.allow_events(allow, press.time).ok();
                x.flush().ok();
            }
            Event::ButtonRelease(release) => {
                pressed_on_x11(&x, RELEASED, release.root, release.root_x, release.root_y);
            }
            Event::Error(error) => {
                browser::log!(
                    "browser: the grab of presses outside a menu failed: {:?}",
                    error.error_kind
                );
            }
            _ => {}
        }
    }
}

fn pressed_on_x11(
    x: &RustConnection,
    kind: i32,
    root: xproto::Window,
    root_x: i16,
    root_y: i16,
) -> bool {
    let (Some(pointer), Some(shown)) = (POINTER.get(), SHOWN.get()) else {
        return false;
    };
    let Some(at) = (x.translate_coordinates(root, shown.ui_view as usize as u32, root_x, root_y))
        .ok()
        .and_then(|cookie| cookie.reply().ok())
    else {
        return false;
    };
    let scale = unsafe { bc::bc_display_scale() };
    let x = f64::from(at.dst_x) / scale - f64::from(shown.origin.x);
    let y = f64::from(at.dst_y) / scale - f64::from(shown.origin.y);
    pointer(kind, x, y)
}
