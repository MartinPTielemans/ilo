use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Pointer,
    Focus,
    AppAway,
}

impl Reason {
    const fn bit(self) -> u8 {
        1 << self as u8
    }
}

#[derive(Clone, Debug, Default)]
pub struct Hold {
    time: Option<Duration>,
    counted: Duration,
    since: Option<Instant>,
    reasons: u8,
}

impl Hold {
    pub fn start(&mut self, time: Option<Duration>, now: Instant) {
        self.time = time;
        self.counted = Duration::ZERO;
        self.since = (!self.is_held()).then_some(now);
    }

    pub fn set(&mut self, reason: Reason, held: bool, now: Instant) {
        let was = self.is_held();
        match held {
            true => self.reasons |= reason.bit(),
            false => self.reasons &= !reason.bit(),
        }
        match (was, self.is_held()) {
            (false, true) => {
                if let Some(since) = self.since.take() {
                    self.counted += now.saturating_duration_since(since);
                }
            }
            (true, false) => self.since = Some(now),
            _ => {}
        }
    }

    pub fn is_held(&self) -> bool {
        self.reasons != 0
    }

    pub fn wake(&self) -> Option<Instant> {
        Some(self.since? + self.time?.saturating_sub(self.counted))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TIME: Duration = Duration::from_secs(5);
    const S: Duration = Duration::from_secs(1);

    fn started(at: Instant) -> Hold {
        let mut hold = Hold::default();
        hold.start(Some(TIME), at);
        hold
    }

    #[test]
    fn it_wakes_after_its_time() {
        let at = Instant::now();
        let hold = started(at);
        assert_eq!(hold.wake(), Some(at + TIME));
    }

    #[test]
    fn without_a_time_it_never_wakes() {
        let at = Instant::now();
        let mut hold = Hold::default();
        hold.start(None, at);
        hold.set(Reason::Pointer, true, at);
        hold.set(Reason::Pointer, false, at + S);
        assert_eq!(hold.wake(), None);
    }

    #[test]
    fn a_hold_stops_its_time_and_letting_go_keeps_what_was_counted() {
        let at = Instant::now();
        let mut hold = started(at);
        hold.set(Reason::Pointer, true, at + 2 * S);
        assert_eq!(hold.wake(), None, "a held one asked to wake");
        hold.set(Reason::Pointer, false, at + 12 * S);
        assert_eq!(hold.wake(), Some(at + 15 * S));
    }

    #[test]
    fn two_reasons_hold_until_both_go() {
        let at = Instant::now();
        let mut hold = started(at);
        hold.set(Reason::Pointer, true, at + S);
        hold.set(Reason::AppAway, true, at + 2 * S);
        hold.set(Reason::Pointer, false, at + 3 * S);
        assert!(hold.is_held(), "one reason going let the other's hold go");
        assert_eq!(hold.wake(), None);
        hold.set(Reason::AppAway, false, at + 9 * S);
        assert_eq!(hold.wake(), Some(at + 13 * S));
    }

    #[test]
    fn a_reason_is_set_and_cleared_by_itself() {
        let at = Instant::now();
        let mut hold = started(at);
        hold.set(Reason::Focus, false, at + S);
        assert_eq!(
            hold.wake(),
            Some(at + TIME),
            "clearing an unset reason restarted the time"
        );
        hold.set(Reason::Focus, true, at + S);
        hold.set(Reason::Focus, true, at + 3 * S);
        hold.set(Reason::Focus, false, at + 4 * S);
        assert_eq!(
            hold.wake(),
            Some(at + 8 * S),
            "setting it again counted the time between"
        );
    }

    #[test]
    fn started_while_held_it_counts_from_the_hold_going() {
        let at = Instant::now();
        let mut hold = started(at);
        hold.set(Reason::Pointer, true, at + S);
        hold.start(Some(TIME), at + 2 * S);
        assert_eq!(hold.wake(), None);
        hold.set(Reason::Pointer, false, at + 7 * S);
        assert_eq!(hold.wake(), Some(at + 12 * S));
    }
}
