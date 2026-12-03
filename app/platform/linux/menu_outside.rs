use std::{
    cell::{Cell, RefCell},
    ffi::c_void,
    os::fd::AsRawFd as _,
    rc::Rc,
    time::Duration,
};

use gpui::{
    App, AppContext as _, Bounds, Context, DispatchPhase, IntoElement, MouseButton, MouseDownEvent,
    Pixels, PlatformInput, Point, Render, ScrollEvent, Styled as _, Window,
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

use browser::menu::{self, Pointer};

use crate::{bc, platform};

const PRESSED: i32 = 1;
const RIGHT_PRESSED: i32 = 2;
const RELEASED: i32 = 3;
const SCROLLED: i32 = 4;

type PointerFn = extern "C" fn(i32, f64, f64) -> bool;

#[derive(Clone, Copy)]
struct Shown {
    ui_view: *mut c_void,
    over: Option<*mut c_void>,
    origin: Point<Pixels>,
}

struct Catcher;

thread_local! {
    static POINTER: Cell<Option<PointerFn>> = const { Cell::new(None) };
    static SHOWN: Cell<Option<Shown>> = const { Cell::new(None) };
    static X: RefCell<Option<Rc<RustConnection>>> = const { RefCell::new(None) };
    static GRABBED: Cell<Option<xproto::Window>> = const { Cell::new(None) };
    static OURS: RefCell<Vec<xproto::Window>> = const { RefCell::new(Vec::new()) };
    static MENU_VIEW: Cell<Option<*mut c_void>> = const { Cell::new(None) };
    static CATCHER: Cell<Option<(WindowHandle<Catcher>, *mut c_void)>> = const { Cell::new(None) };
    static HELD: Cell<Option<*mut c_void>> = const { Cell::new(None) };
}

pub(crate) fn added(menu_view: *mut c_void, pointer: PointerFn) {
    POINTER.set(Some(pointer));
    MENU_VIEW.set(Some(menu_view));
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
        false => grab([Some(ui_view), over, MENU_VIEW.get()].into_iter().flatten()),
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

fn press_under(ui_view: *mut c_void, at: Point<Pixels>, cx: &mut App) {
    let Some(handle) = crate::handle_with_view(ui_view) else {
        return;
    };
    cx.defer(move |cx| {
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
                window.on_mouse_event(|event: &ScrollEvent, phase, _, cx| {
                    if phase == DispatchPhase::Bubble
                        && let Some(shown) = SHOWN.get()
                    {
                        menu::pointer(Pointer::Scrolled, event.position - shown.origin, cx);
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
    let Some((_, view)) = CATCHER.get() else {
        return;
    };
    let content = gpui_linux::embedder_size(ui_view).unwrap_or_default();
    let bounds = Bounds::new(point(px(0.), px(0.)), content);
    crate::overlays::show_over(view, ui_view, bounds, px(0.), false, ignore_left);
}

fn hide_catcher() {
    if HELD.get().is_some() && gpui_linux::pointer_pressed() {
        hide_once_let_go();
        return;
    }
    HELD.set(None);
    if let Some((_, view)) = CATCHER.get() {
        gpui_linux::hide_overlay(view, || {});
    }
}

fn hide_once_let_go() {
    let Some(cx) = crate::CX.with_borrow(Clone::clone) else {
        return;
    };
    let timers = cx.background_executor().clone();
    cx.foreground_executor()
        .spawn(async move {
            while gpui_linux::pointer_pressed() {
                timers.timer(Duration::from_millis(16)).await;
            }
            HELD.set(None);
            if SHOWN.get().is_none() {
                hide_catcher();
            }
        })
        .detach();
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
    let taken = menu::pointer(event, at - shown.origin, cx);
    browser::log!("browser: menu outside took a press: {taken}");
    if event == Pointer::RightPressed && !taken && shown.over.is_none() {
        press_under(shown.ui_view, at, cx);
    }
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
    let mut root = x11rb::NONE;
    let mut ours = Vec::new();
    for view in views {
        let mut window = view as usize as xproto::Window;
        while let Some(tree) = (x.query_tree(window).ok()).and_then(|cookie| cookie.reply().ok()) {
            root = tree.root;
            if tree.parent == tree.root || tree.parent == x11rb::NONE {
                ours.push(window);
                break;
            }
            window = tree.parent;
        }
    }
    if root == x11rb::NONE {
        return;
    }
    let asked = x.grab_button(
        false,
        root,
        EventMask::BUTTON_PRESS | EventMask::BUTTON_RELEASE,
        GrabMode::SYNC,
        GrabMode::ASYNC,
        x11rb::NONE,
        x11rb::NONE,
        ButtonIndex::ANY,
        ModMask::ANY,
    );
    x.flush().ok();
    if asked.is_ok() {
        GRABBED.set(Some(root));
        OURS.set(ours);
    }
}

fn ungrab() {
    let Some(x) = X.with_borrow(Clone::clone) else {
        return;
    };
    if let Some(root) = GRABBED.take() {
        x.ungrab_button(ButtonIndex::ANY, root, ModMask::ANY).ok();
    }
    OURS.take();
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
                let ours = OURS.with_borrow(|ours| ours.contains(&press.child));
                let taken =
                    ours && pressed_on_x11(&x, kind, press.root, press.root_x, press.root_y);
                let allow = match taken {
                    true => Allow::ASYNC_POINTER,
                    false => Allow::REPLAY_POINTER,
                };
                x.allow_events(allow, press.time).ok();
                x.flush().ok();
            }
            Event::ButtonRelease(release) if !(4..=7).contains(&release.detail) => {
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
