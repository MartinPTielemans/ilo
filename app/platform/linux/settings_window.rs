use std::{cell::Cell, ffi::c_void};

thread_local! {
    static SETTINGS: Cell<*mut c_void> = const { Cell::new(std::ptr::null_mut()) };
    static SHOWN: Cell<bool> = const { Cell::new(false) };
    static PLACED: Cell<bool> = const { Cell::new(false) };
    static SHOWN_ANEW: Cell<bool> = const { Cell::new(false) };
}

#[unsafe(no_mangle)]
pub extern "C" fn host_add_settings(settings_view: *mut c_void) {
    SETTINGS.set(settings_view);
}

#[unsafe(no_mangle)]
pub extern "C" fn host_show_settings() {
    let view = SETTINGS.get();
    if view.is_null() {
        browser::log!("browser: settings has no window to show");
        return;
    }
    let over = match PLACED.replace(true) {
        true => std::ptr::null_mut(),
        false => crate::front().1,
    };
    browser::log!("browser: settings window showing");
    gpui_linux::show_window(view, over);
    SHOWN.set(true);
    SHOWN_ANEW.set(true);
    browser::log!("browser: settings shown {}", crate::settings::title());
}

pub(crate) fn shown() -> Option<*mut c_void> {
    let view = SETTINGS.get();
    (SHOWN.get() && !view.is_null()).then_some(view)
}

pub(crate) fn take_shown_anew() -> bool {
    SHOWN_ANEW.replace(false)
}

#[unsafe(no_mangle)]
pub extern "C" fn host_hide_settings() {
    if SHOWN.replace(false) {
        crate::menu_window::forget_window(SETTINGS.get());
        crate::menu_outside::forget_window();
        gpui_linux::hide_window(SETTINGS.get());
    }
}
