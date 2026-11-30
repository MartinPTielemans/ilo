pub const NEW_LITTLE_WINDOW: &str = concat!("New Little ", env!("APP_NAME"), " Window");

pub const NEW_LITTLE_SWITCH: &str = "--new-little-window";

pub fn asks_for_little(arguments: impl IntoIterator<Item = String>) -> bool {
    arguments
        .into_iter()
        .any(|argument| argument == NEW_LITTLE_SWITCH)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Os {
    Mac,
    Windows,
    Linux,
}

pub const fn os() -> Os {
    if cfg!(target_os = "macos") {
        Os::Mac
    } else if cfg!(target_os = "windows") {
        Os::Windows
    } else {
        Os::Linux
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Button {
    pub row: &'static str,
    pub line: &'static str,
    pub place: &'static str,
}

pub fn button(os: Os) -> Option<Button> {
    match os {
        Os::Mac => Some(Button {
            row: "Show in the menu bar",
            line: "A button there opens a new one.",
            place: "menu bar",
        }),
        Os::Windows => Some(Button {
            row: "Show in the notification area",
            line: "An icon there opens a new one.",
            place: "notification area",
        }),
        Os::Linux => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_task_is_the_docks_item_and_runs_its_switch() {
        assert_eq!(
            NEW_LITTLE_WINDOW,
            concat!("New Little ", env!("APP_NAME"), " Window")
        );
        let launch = |arguments: &[&str]| asks_for_little(arguments.iter().map(|a| a.to_string()));
        assert!(launch(&["chrome.exe", "--new-little-window"]));
        assert!(!launch(&[
            "chrome.exe",
            "--single-argument",
            "https://example.com/"
        ]));
        assert!(!launch(&["chrome.exe", "--new-little-window=no"]));
    }

    #[test]
    fn the_buttons_row_names_its_place() {
        assert_eq!(button(Os::Mac).map(|b| b.row), Some("Show in the menu bar"));
        let windows = button(Os::Windows).expect("Windows has a notification area");
        assert_eq!(windows.row, "Show in the notification area");
        assert_eq!(windows.line, "An icon there opens a new one.");
        assert_eq!(button(Os::Linux), None);
    }
}
