use std::sync::atomic::{AtomicBool, Ordering};

static TWELVE_HOUR: AtomicBool = AtomicBool::new(false);

pub fn set_twelve_hour(twelve: bool) {
    TWELVE_HOUR.store(twelve, Ordering::Relaxed);
}

pub fn twelve_hour() -> bool {
    TWELVE_HOUR.load(Ordering::Relaxed)
}

pub fn hour_minute(twelve: bool) -> &'static str {
    match twelve {
        true => "%-I:%M %p",
        false => "%H:%M",
    }
}

pub fn twelve_hour_format(format: &str) -> bool {
    ["%I", "%l", "%r"].iter().any(|hour| format.contains(hour))
}

#[cfg(test)]
mod tests {
    use super::twelve_hour_format;

    #[test]
    fn a_locales_time_format_says_its_clock() {
        assert!(twelve_hour_format("%r"));
        assert!(!twelve_hour_format("%T"));
        assert!(!twelve_hour_format("%H:%M:%S"));
        assert!(twelve_hour_format("%l:%M:%S %p"));
    }
}
