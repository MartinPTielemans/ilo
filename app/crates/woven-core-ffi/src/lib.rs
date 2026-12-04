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

pub fn log_every_line() {
    _ = CHECKED.set(true);
}

#[allow(non_camel_case_types, dead_code)]
pub mod bc {
    include!(concat!(env!("OUT_DIR"), "/browser_core.rs"));
}

pub mod bc_api;
