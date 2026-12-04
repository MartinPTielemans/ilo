use chrono::Datelike;
pub use chrono::NaiveDate;

pub const LAST: &str = "daily-count";
pub const YES: &str = "daily-count-yes";
pub const OLD_OFF: &str = "no-daily-count";
pub const SWITCH: &str = "--daily-count-url";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Flags {
    pub first: bool,
    pub weekly: bool,
    pub monthly: bool,
}

pub fn due(last: Option<NaiveDate>, today: NaiveDate) -> Option<Flags> {
    if last.is_some_and(|last| last >= today) {
        return None;
    }
    Some(Flags {
        first: last.is_none(),
        weekly: last.is_none_or(|last| last.iso_week() != today.iso_week()),
        monthly: last
            .is_none_or(|last| (last.year(), last.month()) != (today.year(), today.month())),
    })
}

pub fn today() -> NaiveDate {
    chrono::Utc::now().date_naive()
}

pub fn parse(text: &str) -> Option<NaiveDate> {
    let mut parts = text.trim().splitn(3, '-').map(str::parse::<u32>);
    let (Some(Ok(year)), Some(Ok(month)), Some(Ok(day))) =
        (parts.next(), parts.next(), parts.next())
    else {
        return None;
    };
    NaiveDate::from_ymd_opt(year as i32, month, day)
}

pub fn on(dir: &std::path::Path) -> bool {
    dir.join(YES).exists()
}

pub fn answer(dir: &std::path::Path, yes: bool) -> std::io::Result<()> {
    if !yes {
        return match std::fs::remove_file(dir.join(YES)) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            done => done,
        };
    }
    std::fs::write(dir.join(YES), "")?;
    _ = std::fs::remove_file(dir.join(OLD_OFF));
    Ok(())
}

pub fn date(day: NaiveDate) -> String {
    format!("{:04}-{:02}-{:02}", day.year(), day.month(), day.day())
}

pub fn endpoint(given: &[String], named: Option<&str>) -> Option<String> {
    let prefix = format!("{SWITCH}=");
    let given = given.iter().rev().find_map(|arg| arg.strip_prefix(&prefix));
    given
        .or(named)
        .map(str::trim)
        .filter(|url| !url.is_empty())
        .map(str::to_owned)
}

pub fn words(app: &str) -> String {
    format!(
        "Once a day, with no ID: {app}'s version and channel, your system and its version, your \
         chip, and whether it's this copy's first count, or its first this week or month."
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(text: &str) -> NaiveDate {
        parse(text).unwrap()
    }

    fn copy(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("ilo-count-{name}-{}", std::process::id()));
        _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_new_copy_sends_nothing_until_its_user_says_yes() {
        let dir = copy("new");
        assert!(!on(&dir));
        answer(&dir, false).unwrap();
        assert!(!on(&dir), "a no turned the count on");
        answer(&dir, true).unwrap();
        assert!(on(&dir), "a yes left the count off");
        answer(&dir, false).unwrap();
        assert!(!on(&dir), "a no after a yes left the count on");
        _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_copy_from_before_the_ask_sends_nothing_until_its_user_says_yes() {
        let sent = copy("sent");
        std::fs::write(sent.join(LAST), "2026-11-14").unwrap();
        assert!(
            !on(&sent),
            "a copy that sent counts by default went on sending them"
        );
        let off = copy("off");
        std::fs::write(off.join(OLD_OFF), "").unwrap();
        assert!(!on(&off));
        answer(&off, true).unwrap();
        assert!(on(&off));
        assert!(
            !off.join(OLD_OFF).exists(),
            "a yes left the old default's off file"
        );
        _ = std::fs::remove_dir_all(&sent);
        _ = std::fs::remove_dir_all(&off);
    }

    #[test]
    fn a_new_copy_counts_as_first_this_week_and_this_month() {
        let today = day("2026-11-06");
        let flags = Flags {
            first: true,
            weekly: true,
            monthly: true,
        };
        assert_eq!(due(None, today), Some(flags));
    }

    #[test]
    fn only_the_copys_first_count_is_first() {
        let today = day("2026-11-06");
        let flags = due(Some(day("2026-11-05")), today).unwrap();
        assert!(!flags.first);
        assert!(due(None, today).unwrap().first);
    }

    #[test]
    fn a_copy_counts_once_a_day() {
        let today = day("2026-11-06");
        assert_eq!(due(Some(today), today), None);
        assert_eq!(due(Some(day("2026-11-07")), today), None);
    }

    #[test]
    fn a_new_day_says_whether_the_week_and_month_are_new() {
        let flags = |last, today| due(Some(day(last)), day(today)).unwrap();
        let same = Flags {
            first: false,
            weekly: false,
            monthly: false,
        };
        assert_eq!(flags("2026-11-05", "2026-11-06"), same);
        assert_eq!(
            flags("2026-11-08", "2026-11-09"),
            Flags {
                weekly: true,
                ..same
            }
        );
        assert_eq!(
            flags("2026-10-31", "2026-11-01"),
            Flags {
                monthly: true,
                ..same
            }
        );
        let both = Flags {
            weekly: true,
            monthly: true,
            ..same
        };
        assert_eq!(flags("2025-11-06", "2026-11-06"), both);
        assert_eq!(flags("2026-11-02", "2026-11-06"), same);
    }

    #[test]
    fn the_kept_date_reads_back() {
        let today = day("2026-11-06");
        assert_eq!(parse(&date(today)), Some(today));
        assert_eq!(parse("2026-11-06\n"), Some(today));
        for text in ["", "new", "2026-13-01", "2026-11", "06-11-2026x"] {
            assert_eq!(parse(text), None, "{text}");
        }
    }

    #[test]
    fn only_a_build_or_a_check_names_the_endpoint() {
        let args = |list: &[&str]| list.iter().map(|arg| arg.to_string()).collect::<Vec<_>>();
        assert_eq!(endpoint(&args(&["chrome"]), None), None);
        assert_eq!(
            endpoint(
                &args(&["chrome"]),
                Some("https://sync.example.org/v1/daily\n")
            ),
            Some("https://sync.example.org/v1/daily".into())
        );
        let given = args(&["chrome", "--daily-count-url=http://127.0.0.1:9/v1/daily"]);
        assert_eq!(
            endpoint(&given, Some("https://sync.example.org/v1/daily")),
            Some("http://127.0.0.1:9/v1/daily".into())
        );
        assert_eq!(endpoint(&args(&["chrome"]), Some("")), None);
    }
}
