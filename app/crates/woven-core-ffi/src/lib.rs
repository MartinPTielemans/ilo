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

#[cfg(not(feature = "test-support"))]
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

#[cfg(feature = "test-support")]
#[doc(hidden)]
#[macro_export]
macro_rules! log_heard {
    ($($arg:tt)*) => {{
        if $crate::heard::on() {
            $crate::heard::line(format!($($arg)*));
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

pub fn log_every_line() {
    _ = CHECKED.set(true);
}

pub const CARRIED_FROM: &str = "ilo";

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

#[allow(non_camel_case_types, dead_code)]
pub mod bc {
    include!(concat!(env!("OUT_DIR"), "/browser_core.rs"));
}
