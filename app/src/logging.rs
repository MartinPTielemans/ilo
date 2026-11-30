use std::sync::OnceLock;

pub const AREAS: &[&str] = &["keys", "focus", "drag"];

static ON: OnceLock<Vec<&'static str>> = OnceLock::new();

pub fn on(area: &str) -> bool {
    debug_assert!(AREAS.contains(&area), "{area} isn't one of logging::AREAS");
    ON.get_or_init(|| {
        let (on, unknown) = parse(&std::env::var("BROWSER_LOG").unwrap_or_default());
        if !unknown.is_empty() {
            crate::log_always!(
                "browser: BROWSER_LOG names no area {}; the areas are {}",
                unknown.join(", "),
                AREAS.join(", ")
            );
        }
        on
    })
    .contains(&area)
}

fn parse(value: &str) -> (Vec<&'static str>, Vec<String>) {
    let mut on = Vec::new();
    let mut unknown = Vec::new();
    for name in value
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty())
    {
        match AREAS.iter().find(|area| area.eq_ignore_ascii_case(name)) {
            Some(area) => on.push(*area),
            None => unknown.push(name.to_string()),
        }
    }
    (on, unknown)
}

#[macro_export]
macro_rules! log_in {
    ($area:literal, $($arg:tt)*) => {
        if $crate::logging::on($area) {
            $crate::log_always!("browser: [{}] {}", $area, format_args!($($arg)*));
        }
    };
}

pub fn chord(key: &str, modifiers: u32) -> String {
    use crate::bc;
    let has = |flag| modifiers & flag != 0;
    let mut chord = String::new();
    for (flag, name) in [
        (bc::BC_MODIFIER_CONTROL, "ctrl-"),
        (bc::BC_MODIFIER_ALT, "alt-"),
        (bc::BC_MODIFIER_SHIFT, "shift-"),
        (bc::BC_MODIFIER_META, "cmd-"),
    ] {
        if has(flag) {
            chord.push_str(name);
        }
    }
    let shortcut =
        has(bc::BC_MODIFIER_META) || (has(bc::BC_MODIFIER_CONTROL) && !has(bc::BC_MODIFIER_ALT));
    if key.chars().count() == 1 && !shortcut {
        return "a character".to_string();
    }
    chord + key
}

#[cfg(target_os = "windows")]
#[unsafe(no_mangle)]
pub extern "C" fn browser_log_on(area: *const std::ffi::c_char) -> bool {
    if area.is_null() {
        return false;
    }
    let area = unsafe { std::ffi::CStr::from_ptr(area) }.to_string_lossy();
    AREAS.contains(&area.as_ref()) && on(&area)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bc;

    struct Counted<'a>(&'a std::sync::atomic::AtomicUsize);

    impl std::fmt::Display for Counted<'_> {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            f.write_str("https://example.com/")
        }
    }

    #[test]
    fn a_launch_the_checks_dont_run_formats_no_line() {
        let formatted = std::sync::atomic::AtomicUsize::new(0);
        crate::log!("browser: command bar go {}", Counted(&formatted));
        let lines = usize::from(crate::checked());
        assert_eq!(formatted.load(std::sync::atomic::Ordering::Relaxed), lines);
        if std::env::var_os("BROWSER_DRIVE").is_none()
            && std::env::var_os("BROWSER_CHECK").is_none()
        {
            assert_eq!(lines, 0, "log! writes with neither flag set");
        }
    }

    #[test]
    fn names_the_areas_it_knows_and_the_rest_apart() {
        assert_eq!(parse(""), (vec![], vec![]));
        assert_eq!(parse("keys, Drag,,"), (vec!["keys", "drag"], vec![]));
        assert_eq!(parse("keys,urls"), (vec!["keys"], vec!["urls".to_string()]));
    }

    #[test]
    fn a_chord_shows_shortcuts_and_named_keys_but_never_what_is_typed() {
        let ctrl = bc::BC_MODIFIER_CONTROL;
        let alt = bc::BC_MODIFIER_ALT;
        let shift = bc::BC_MODIFIER_SHIFT;
        let cmd = bc::BC_MODIFIER_META;
        assert_eq!(chord("t", ctrl), "ctrl-t");
        assert_eq!(chord("T", ctrl | shift), "ctrl-shift-T");
        assert_eq!(chord("t", cmd), "cmd-t");
        assert_eq!(chord("Escape", 0), "Escape");
        assert_eq!(chord("ArrowLeft", alt), "alt-ArrowLeft");
        assert_eq!(chord("a", 0), "a character");
        assert_eq!(chord("A", shift), "a character");
        assert_eq!(chord(" ", 0), "a character");
        assert_eq!(chord("é", 0), "a character");
        assert_eq!(chord("ø", alt), "a character");
        assert_eq!(chord("@", ctrl | alt), "a character");
    }
}
