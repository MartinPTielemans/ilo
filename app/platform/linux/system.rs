use std::{
    ffi::{CStr, c_char, c_void},
    path::PathBuf,
};

use browser::{bc, clipboard::Done, log};
use gpui::{App, AppContext as _, ClipboardItem, Context, Image, ImageFormat, Window};

use crate::platform;

pub fn copy(text: &str, cx: &mut App) {
    cx.write_to_clipboard(ClipboardItem::new_string(text.to_owned()));
}

pub fn read_through_core(done: Done) {
    unsafe extern "C" fn read(context: *mut c_void, text: *const c_char) {
        let done = unsafe { Box::from_raw(context.cast::<Done>()) };
        let text = unsafe { CStr::from_ptr(text) }
            .to_string_lossy()
            .into_owned();
        crate::update_app(move |cx| done(Some(text).filter(|text| !text.is_empty()), cx));
    }
    let context = Box::into_raw(Box::new(done));
    unsafe { bc::bc_clipboard_read_text(Some(read), context.cast()) };
}

pub fn copy_png(png: &[u8]) {
    let image = Image::from_bytes(ImageFormat::Png, png.to_vec());
    crate::update_app_later(move |cx| {
        cx.write_to_clipboard(ClipboardItem::new_image(&image));
        log!("browser: clipboard png {} bytes", image.bytes.len());
    });
}

pub fn save_png(png: &[u8]) {
    let name = crate::capture_name();
    let png = png.to_vec();
    crate::update_app_later(move |cx| {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default();
        let chosen = cx.prompt_for_new_path(&home, Some(&name));
        let background = cx.background_executor().clone();
        cx.foreground_executor()
            .spawn(async move {
                if let Ok(Ok(Some(path))) = chosen.await {
                    _ = background
                        .spawn(async move { std::fs::write(path, png) })
                        .await;
                }
            })
            .detach();
        log!("browser: capture save panel shown");
    });
}

pub fn watch_activation<T: 'static>(
    window: &mut Window,
    ui_view: *mut c_void,
    whole_window: bool,
    cx: &mut Context<T>,
) {
    cx.observe_window_activation(window, move |_, window, _| {
        let active = window.is_window_active();
        if active {
            crate::link_preview_window::took_keyboard(ui_view);
        }
        if whole_window {
            crate::active_window::wayland_active(ui_view, active);
        }
        unsafe { platform::host_window_active(ui_view, active, whole_window) }
    })
    .detach();
}

pub fn watch_settings_activation<T: 'static>(
    window: &mut Window,
    view: *mut c_void,
    cx: &mut Context<T>,
) {
    cx.observe_window_activation(window, move |_, window, _| {
        let active = window.is_window_active();
        if active {
            crate::link_preview_window::took_keyboard(view);
        }
        if crate::frames::on_x11() == Some(false) {
            unsafe { platform::host_window_active(view, active, true) }
        }
    })
    .detach();
}

#[unsafe(no_mangle)]
pub extern "C" fn host_drag_file(path: *const c_char, ended: extern "C" fn(taken: bool)) -> bool {
    let path = PathBuf::from(
        unsafe { CStr::from_ptr(path) }
            .to_string_lossy()
            .into_owned(),
    );
    if !path.exists() {
        return false;
    }
    gpui_linux::start_file_drag(&path, move |taken| {
        if let Some(cx) = crate::CX.with_borrow(Clone::clone) {
            cx.foreground_executor()
                .spawn(async move { ended(taken) })
                .detach();
        }
    })
}

#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn host_drag_tab(
    ui_view: *mut c_void,
    tab: u64,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    grab_x: f64,
    grab_y: f64,
    ended: extern "C" fn(tab: u64, how: std::ffi::c_int, placed: bool, x: f64, y: f64),
) -> bool {
    let data = format!("{} {tab}", std::process::id()).into_bytes();
    let started = gpui_linux::start_drag("application/x-ilo-tab", data, move |end| {
        let (how, at) = match end {
            gpui_linux::DragEnd::Taken => (0, None),
            gpui_linux::DragEnd::LetGo(at) => (1, at),
            gpui_linux::DragEnd::Cancelled => (2, None),
        };
        if let Some(cx) = crate::CX.with_borrow(Clone::clone) {
            cx.foreground_executor()
                .spawn(async move {
                    let (x, y) = at.unwrap_or_default();
                    ended(tab, how, at.is_some(), x.into(), y.into())
                })
                .detach();
        }
    });
    if started {
        crate::browser_windows::update_app_later(move |cx| {
            picture_row(ui_view, tab, [x, y, width, height], [grab_x, grab_y], cx)
        });
    }
    started
}

fn picture_row(ui_view: *mut c_void, tab: u64, row: [f64; 4], grab: [f64; 2], cx: &mut App) {
    let handle = crate::WINDOWS.with_borrow(|windows| {
        let window = windows.iter().find(|window| window.ui_view == ui_view)?;
        Some(window.handle)
    });
    let Some(Ok((Ok(frame), scale))) = handle.map(|handle| {
        cx.update_window(handle, |_, window, _| {
            (window.render_to_image(), window.scale_factor())
        })
    }) else {
        return;
    };
    let device = |n: f64| (n * f64::from(scale)).round().max(0.) as u32;
    let [x, y, width, height] = row.map(device);
    let (x, y) = (x.min(frame.width()), y.min(frame.height()));
    let width = width.min(frame.width() - x);
    let height = height.min(frame.height() - y);
    let picture = image::imageops::crop_imm(&frame, x, y, width, height).to_image();
    let hold = (device(grab[0]) as i32, device(grab[1]) as i32);
    if gpui_linux::set_drag_icon(width, height, picture.as_raw(), hold, scale) {
        log!("browser: tab {tab} drag picture {width}x{height}");
    }
}

#[unsafe(no_mangle)]
pub extern "C" fn host_watch_control(released: extern "C" fn()) {
    gpui_linux::watch_control(move || crate::overlays::later(released));
}

#[unsafe(no_mangle)]
pub extern "C" fn host_watch_option_taps(tapped: extern "C" fn(ui_view: *mut c_void)) {
    gpui_linux::watch_alt_taps(move || {
        let Some(cx) = crate::CX.with_borrow(Clone::clone) else {
            return;
        };
        cx.spawn(async move |cx| {
            let active = cx.update(|cx| cx.active_window());
            let view = crate::WINDOWS.with_borrow(|windows| {
                let window = windows
                    .iter()
                    .find(|window| Some(window.handle) == active)?;
                Some(window.ui_view)
            });
            if let Some(view) = view {
                tapped(view);
            }
        })
        .detach();
    });
}

pub fn swiped(surface: *mut c_void, x: f32, y: f32, back: bool) {
    crate::swiped(surface, x.into(), y.into(), back);
}
