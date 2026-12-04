#![recursion_limit = "256"]

#[macro_export]
macro_rules! log {
    ($($arg:tt)*) => {{
        if $crate::checked() {
            $crate::log_always!($($arg)*);
        } else {
            $crate::log_heard!($($arg)*);
        }
    }};
}

#[doc(hidden)]
#[macro_export]
macro_rules! log_heard {
    ($($arg:tt)*) => {{
        #[cfg(test)]
        {
            if $crate::heard::on() {
                $crate::heard::line(format!($($arg)*));
            }
        }
    }};
}

#[doc(hidden)]
pub mod heard {
    use std::cell::RefCell;

    thread_local! {
        static LINES: RefCell<Option<Vec<String>>> = const { RefCell::new(None) };
    }

    pub fn on() -> bool {
        LINES.with(|lines| lines.borrow().is_some())
    }

    pub fn line(line: String) {
        LINES.with(|lines| {
            if let Some(lines) = lines.borrow_mut().as_mut() {
                lines.push(line);
            }
        });
    }

    pub fn listen() {
        LINES.with(|lines| *lines.borrow_mut() = Some(Vec::new()));
    }

    pub fn take() -> Vec<String> {
        LINES.with(|lines| lines.borrow_mut().take().unwrap_or_default())
    }
}

#[macro_export]
macro_rules! log_always {
    ($($arg:tt)*) => {{
        use std::io::Write as _;
        _ = std::io::stderr().write_all(format!("{}\n", format_args!($($arg)*)).as_bytes());
    }};
}

static CHECKED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();

pub fn checked() -> bool {
    *CHECKED.get_or_init(|| {
        std::env::var_os("BROWSER_DRIVE").is_some() || std::env::var_os("BROWSER_CHECK").is_some()
    })
}

pub fn draws_logged() -> bool {
    checked() || cfg!(test)
}

pub fn logging() -> bool {
    checked() || (cfg!(test) && heard::on())
}

pub fn log_every_line() {
    _ = CHECKED.set(true);
}

#[cfg(target_os = "macos")]
pub fn uptime_ms() -> f64 {
    unsafe extern "C" {
        fn clock_gettime_nsec_np(clock_id: u32) -> u64;
    }
    const CLOCK_UPTIME_RAW: u32 = 8;
    unsafe { clock_gettime_nsec_np(CLOCK_UPTIME_RAW) as f64 / 1e6 }
}

#[cfg(target_os = "windows")]
pub fn uptime_ms() -> f64 {
    unsafe extern "system" {
        fn QueryPerformanceCounter(count: *mut i64) -> i32;
        fn QueryPerformanceFrequency(frequency: *mut i64) -> i32;
    }
    let (mut count, mut frequency) = (0, 0);
    unsafe {
        QueryPerformanceCounter(&mut count);
        QueryPerformanceFrequency(&mut frequency);
    }
    count as f64 * 1e3 / frequency as f64
}

#[cfg(target_os = "linux")]
pub fn uptime_ms() -> f64 {
    use std::ffi::{c_int, c_long};
    #[repr(C)]
    struct Timespec {
        tv_sec: c_long,
        tv_nsec: c_long,
    }
    unsafe extern "C" {
        fn clock_gettime(clock_id: c_int, tp: *mut Timespec) -> c_int;
    }
    const CLOCK_MONOTONIC: c_int = 1;
    let mut now = Timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    unsafe { clock_gettime(CLOCK_MONOTONIC, &mut now) };
    now.tv_sec as f64 * 1e3 + now.tv_nsec as f64 / 1e6
}

#[allow(non_camel_case_types, dead_code)]
pub mod bc {
    include!(concat!(env!("OUT_DIR"), "/browser_core.rs"));
}

thread_local! {
    static HANDOVER_CLICK: std::cell::Cell<Option<f64>> = const { std::cell::Cell::new(None) };
}

pub fn handover_clicked() {
    HANDOVER_CLICK.set(Some(uptime_ms()));
}

pub fn log_handover(stage: &str, detail: &str) {
    let Some(click) = HANDOVER_CLICK.get() else {
        return;
    };
    let since = uptime_ms() - click;
    if since <= 3000. {
        log!("browser: handover {stage} +{since:.1} ms ({detail})");
    }
}

pub fn profile_dir() -> String {
    std::env::var("BROWSER_PROFILE_DIR").unwrap_or_else(|_| profile_dir_named(env!("APP_NAME")))
}

pub fn profile_dir_named(name: &str) -> String {
    let home = std::env::var("HOME").unwrap_or_default();
    if cfg!(target_os = "windows") {
        let local = std::env::var("LOCALAPPDATA").unwrap_or_default();
        if cfg!(feature = "prod") {
            format!(r"{local}\{name}\User Data")
        } else {
            format!(r"{local}\browser-app")
        }
    } else if cfg!(target_os = "linux") {
        if cfg!(feature = "prod") {
            let config = std::env::var("XDG_CONFIG_HOME")
                .ok()
                .filter(|dir| !dir.is_empty())
                .unwrap_or_else(|| format!("{home}/.config"));
            format!("{config}/{name}")
        } else {
            format!("{home}/.cache/browser-app")
        }
    } else if cfg!(feature = "prod") {
        format!("{home}/Library/Application Support/{name}")
    } else {
        format!("{home}/Library/Caches/browser-app")
    }
}

pub mod account;
pub mod ad_block;
pub mod address_wrap;
pub mod agent_history;
pub mod agents;
pub mod awake;
pub mod boards;
pub mod boost_editor;
pub mod boost_style;
pub mod boosts;
pub mod broom;
pub mod build_info;
pub mod capture;
pub mod carry_over;
pub mod child;
pub mod clipboard;
pub mod clock;
pub mod command_bar;
pub mod daily_count;
pub mod default_browser;
pub mod developer_sites;
pub mod dialog;
pub mod dismissal;
pub mod elevation;
pub mod face;
pub mod find_status;
#[cfg(target_os = "linux")]
pub mod flatpak;
pub mod folder_preview;
pub mod foot_bar;
pub mod glass;
pub mod hold;
pub mod hover_card;
pub mod hover_intent;
pub mod icon_picker;
pub mod import;
pub mod keyboard_ring;
pub mod launch;
pub mod launch_picture;
pub mod lazy_window;
pub mod link_card;
pub mod link_preview;
pub mod link_rules;
pub mod link_target;
pub mod list_keys;
pub mod little_launch;
pub mod little_sites;
pub mod logging;
pub mod menu;
pub mod menu_bar_items;
pub mod mini_bar;
pub mod model_menu;
pub mod motion;
pub mod needs_you;
pub mod notes;
pub mod offer;
pub mod overlay_life;
pub mod palette;
pub mod passwords;
pub mod pastes;
pub mod plus;
pub mod product;
#[cfg(test)]
mod properties;
pub mod recent;
pub mod safe_start;
pub mod saved_reads;
pub mod selectable;
pub mod settings_card;
pub mod settings_column;
pub mod settings_overview;
pub mod settings_pictures;
pub mod settings_rows;
pub mod settings_search;
pub mod settings_shortcuts;
pub mod settling;
pub mod shell;
pub mod site_controls;
pub mod sort_by_site;
pub mod sortable;
pub mod space_icon;
pub mod space_transparency;
pub mod tab_picks;
pub mod tab_switcher;
pub mod text_input;
pub mod theme;
pub mod theme_picker;
pub mod title_log;
pub mod toast;
pub mod tokens;
pub mod tooltip;
pub mod transparency;
pub mod updates;
pub mod usage;
pub mod widevine;
pub mod window_frames;
pub mod zoom_hud;
