use std::cell::{Cell, RefCell};

use gpui::App;
use x11rb::{
    connection::{Connection as _, RequestConnection as _},
    protocol::{
        Event,
        xinput::{self, ConnectionExt as _},
        xkb,
        xkb::ConnectionExt as _,
        xproto::{self, ChangeWindowAttributesAux, ConnectionExt as _, EventMask},
    },
    rust_connection::RustConnection,
};

use crate::{WINDOWS, bc};

const ESCAPE: xproto::Keysym = 0xff1b;

thread_local! {
    static WAYLAND: Cell<bool> = const { Cell::new(false) };
    static WAYLAND_PRESS: Cell<Option<u64>> = const { Cell::new(None) };
    static PAGE_LAST: RefCell<Option<String>> = const { RefCell::new(None) };
    static X: RefCell<Option<X>> = const { RefCell::new(None) };
    static HELD: RefCell<Option<Vec<xproto::Window>>> = const { RefCell::new(None) };
}

struct X {
    connection: RustConnection,
    root: xproto::Window,
    escape: xproto::Keycode,
}

pub(crate) fn watch(wayland: bool, cx: &mut App) {
    WAYLAND.set(wayland);
    cx.intercept_keystrokes(move |event, _, _| {
        let keystroke = &event.keystroke;
        let escape = keystroke.key == "escape" && !keystroke.modifiers.modified();
        if wayland {
            WAYLAND_PRESS.set(escape.then(repeating_escape).flatten());
            return;
        }
        let_go();
        if escape {
            pressed();
        }
    })
    .detach();
}

fn repeating_escape() -> Option<u64> {
    gpui_linux::held_key().and_then(|(keysym, press)| (keysym == ESCAPE).then_some(press))
}

pub(crate) fn page_key_repeated(keystroke: &str) -> bool {
    let held = gpui_linux::held_key().is_some();
    let last = PAGE_LAST.replace(Some(keystroke.to_string()));
    held && last.as_deref() == Some(keystroke)
}

pub(crate) fn keeps_from_page(key: &bc::bc_key) -> bool {
    let escape = unsafe { std::ffi::CStr::from_ptr(key.key) }.to_bytes() == b"Escape";
    if WAYLAND.get() {
        let press = WAYLAND_PRESS.take();
        let held = escape && key.modifiers == 0 && press.is_some() && press == repeating_escape();
        WAYLAND_PRESS.set(press.filter(|_| held));
        return held;
    }
    if !escape || key.modifiers != 0 || HELD.with_borrow(Option::is_none) || released() {
        let_go();
        return false;
    }
    true
}

fn pressed() {
    let held = X.with_borrow_mut(|x| {
        if x.is_none() {
            *x = connect();
        }
        let X {
            connection, root, ..
        } = x.as_ref()?;
        raw_releases(connection, *root, true);
        let focus = connection.get_input_focus().ok()?.reply().ok()?.focus;
        let mut windows = vec![focus];
        let views: Vec<u32> =
            WINDOWS.with_borrow(|all| all.iter().map(|w| w.ui_view as usize as u32).collect());
        for view in views {
            let tree = connection
                .query_tree(view)
                .ok()
                .and_then(|c| c.reply().ok());
            if let Some(tree) = tree {
                windows.push(tree.parent);
                within(connection, tree.parent, &mut windows);
            }
        }
        select(connection, &windows, EventMask::KEY_RELEASE);
        Some(windows)
    });
    HELD.set(held);
}

fn within(connection: &RustConnection, window: xproto::Window, windows: &mut Vec<xproto::Window>) {
    let Some(tree) = connection
        .query_tree(window)
        .ok()
        .and_then(|c| c.reply().ok())
    else {
        return;
    };
    for child in tree.children {
        windows.push(child);
        within(connection, child, windows);
    }
}

fn released() -> bool {
    X.with_borrow(|x| {
        let Some(X {
            connection, escape, ..
        }) = x
        else {
            return true;
        };
        let mut released = false;
        while let Ok(Some(event)) = connection.poll_for_event() {
            released |= match event {
                Event::KeyRelease(release) => release.detail == *escape,
                Event::XinputRawKeyRelease(release) => release.detail == u32::from(*escape),
                _ => false,
            };
        }
        released
    })
}

fn let_go() {
    let Some(windows) = HELD.take() else { return };
    X.with_borrow(|x| {
        if let Some(X {
            connection, root, ..
        }) = x
        {
            raw_releases(connection, *root, false);
            select(connection, &windows, EventMask::NO_EVENT);
            while let Ok(Some(_)) = connection.poll_for_event() {}
        }
    });
}

fn select(connection: &RustConnection, windows: &[xproto::Window], mask: EventMask) {
    let aux = ChangeWindowAttributesAux::new().event_mask(mask);
    for &window in windows {
        if let Ok(cookie) = connection.change_window_attributes(window, &aux) {
            cookie.ignore_error();
        }
    }
    connection.flush().ok();
}

fn raw_releases(connection: &RustConnection, root: xproto::Window, on: bool) {
    let mask = xinput::EventMask {
        deviceid: xinput::Device::ALL_MASTER.into(),
        mask: vec![match on {
            true => xinput::XIEventMask::RAW_KEY_RELEASE,
            false => 0u32.into(),
        }],
    };
    if let Ok(cookie) = connection.xinput_xi_select_events(root, &[mask]) {
        cookie.ignore_error();
    }
}

fn connect() -> Option<X> {
    let (connection, screen) = x11rb::connect(None).ok()?;
    let root = connection.setup().roots.get(screen)?.root;
    connection
        .xinput_xi_query_version(2, 2)
        .ok()?
        .reply()
        .ok()?;
    connection
        .extension_information(xkb::X11_EXTENSION_NAME)
        .ok()??;
    connection.xkb_use_extension(1, 0).ok()?.reply().ok()?;
    let detectable = xkb::PerClientFlag::DETECTABLE_AUTO_REPEAT;
    let flags = connection.xkb_per_client_flags(
        xkb::ID::USE_CORE_KBD.into(),
        detectable,
        detectable,
        Default::default(),
        Default::default(),
        Default::default(),
    );
    flags.ok()?.reply().ok()?;
    let setup = connection.setup();
    let (first, count) = (setup.min_keycode, setup.max_keycode - setup.min_keycode + 1);
    let map = connection
        .get_keyboard_mapping(first, count)
        .ok()?
        .reply()
        .ok()?;
    let per = usize::from(map.keysyms_per_keycode);
    let index = map.keysyms.iter().position(|&keysym| keysym == ESCAPE)?;
    let escape = first + u8::try_from(index / per).ok()?;
    Some(X {
        connection,
        root,
        escape,
    })
}
