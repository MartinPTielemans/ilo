use std::time::Duration;

pub const MARK: &str = "Last launch";
pub const SWITCH: &str = "--safe-start";
pub const AT_LAUNCH: Duration = Duration::from_secs(60);
const CRASHES: u32 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Launching(u32),
    Running,
    Quit,
}

impl Mark {
    pub fn read(text: &str) -> Option<Mark> {
        let mut words = text.split_whitespace();
        let mark = match (words.next()?, words.next()) {
            ("launching", Some(crashes)) => Mark::Launching(crashes.parse().ok()?),
            ("running", None) => Mark::Running,
            ("quit", None) => Mark::Quit,
            _ => return None,
        };
        words.next().is_none().then_some(mark)
    }

    pub fn line(self) -> String {
        match self {
            Mark::Launching(crashes) => format!("launching {crashes}\n"),
            Mark::Running => "running\n".into(),
            Mark::Quit => "quit\n".into(),
        }
    }

    pub fn after(last: Option<Mark>) -> Mark {
        match last {
            Some(Mark::Launching(crashes)) => Mark::Launching(crashes.saturating_add(1)),
            _ => Mark::Launching(0),
        }
    }

    pub fn is_safe(self) -> bool {
        matches!(self, Mark::Launching(crashes) if crashes >= CRASHES)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn launches(last: Option<Mark>, ends: &[bool]) -> Vec<bool> {
        let mut mark = last;
        ends.iter()
            .map(|crashed| {
                let launch = Mark::after(mark);
                mark = Some(if *crashed { launch } else { Mark::Quit });
                launch.is_safe()
            })
            .collect()
    }

    #[test]
    fn two_crashes_at_launch_in_a_row_start_the_third_safe() {
        assert_eq!(launches(None, &[true, true, false]), [false, false, true]);
    }

    #[test]
    fn one_crash_changes_nothing() {
        assert_eq!(
            launches(Some(Mark::Quit), &[true, false, true, false]),
            [false; 4]
        );
    }

    #[test]
    fn a_safe_launch_that_crashes_at_launch_starts_the_next_safe_too() {
        assert_eq!(
            launches(None, &[true, true, true, false]),
            [false, false, true, true]
        );
    }

    #[test]
    fn a_crash_past_the_first_minute_counts_nothing() {
        let after_minute = Mark::after(Some(Mark::Running));
        assert_eq!(after_minute, Mark::Launching(0));
        assert!(!Mark::after(Some(after_minute)).is_safe());
    }

    #[test]
    fn a_quit_ends_it() {
        assert_eq!(Mark::after(Some(Mark::Quit)), Mark::Launching(0));
    }

    #[test]
    fn the_file_reads_back_what_it_wrote_and_nothing_else() {
        for mark in [
            Mark::Launching(0),
            Mark::Launching(2),
            Mark::Running,
            Mark::Quit,
        ] {
            assert_eq!(Mark::read(&mark.line()), Some(mark));
        }
        for text in [
            "",
            "launching",
            "launching x",
            "running 1",
            "quit now",
            "crashed",
        ] {
            assert_eq!(Mark::read(text), None, "{text:?}");
        }
    }
}
