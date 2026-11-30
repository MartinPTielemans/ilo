use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    Idle,
    Waiting(Instant),
    Open,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Next {
    Open,
    Wait(Duration),
}

#[derive(Clone, Debug)]
pub struct Intent {
    delay: Duration,
    grace: Duration,
    phase: Phase,
    closed: Option<Instant>,
}

impl Intent {
    pub const fn new(delay: Duration) -> Self {
        Self {
            delay,
            grace: Duration::ZERO,
            phase: Phase::Idle,
            closed: None,
        }
    }

    pub const fn with_grace(self, grace: Duration) -> Self {
        Self { grace, ..self }
    }

    pub fn enter(&mut self, now: Instant) -> Next {
        let soon = self
            .closed
            .is_some_and(|closed| now.duration_since(closed) < self.grace);
        if self.phase == Phase::Open || soon {
            self.phase = Phase::Open;
            return Next::Open;
        }
        self.phase = Phase::Waiting(now);
        Next::Wait(self.delay)
    }

    pub fn restart(&mut self, now: Instant) -> Option<Duration> {
        matches!(self.phase, Phase::Waiting(_)).then(|| {
            self.phase = Phase::Waiting(now);
            self.delay
        })
    }

    pub fn due(&mut self, now: Instant) -> bool {
        let due =
            matches!(self.phase, Phase::Waiting(since) if now.duration_since(since) >= self.delay);
        if due {
            self.phase = Phase::Open;
        }
        due
    }

    pub fn early(&self, now: Instant) -> Option<Duration> {
        self.wake().map(|at| at.saturating_duration_since(now))
    }

    pub fn leave(&mut self) {
        self.phase = Phase::Idle;
    }

    pub fn close(&mut self, now: Instant) {
        if self.phase == Phase::Open {
            self.closed = Some(now);
        }
        self.phase = Phase::Idle;
    }

    pub fn is_open(&self) -> bool {
        self.phase == Phase::Open
    }

    pub fn is_waiting(&self) -> bool {
        matches!(self.phase, Phase::Waiting(_))
    }

    pub fn wake(&self) -> Option<Instant> {
        match self.phase {
            Phase::Waiting(since) => Some(since + self.delay),
            Phase::Idle | Phase::Open => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DELAY: Duration = Duration::from_millis(500);
    const GRACE: Duration = Duration::from_millis(400);
    const MS: Duration = Duration::from_millis(1);

    fn intent() -> (Intent, Instant) {
        (Intent::new(DELAY).with_grace(GRACE), Instant::now())
    }

    #[test]
    fn an_early_wake_waits_out_what_is_left() {
        let (mut intent, at) = intent();
        intent.enter(at);
        assert!(!intent.due(at + DELAY - 3 * MS));
        assert_eq!(intent.early(at + DELAY - 3 * MS), Some(3 * MS));
        assert!(intent.due(at + DELAY));
        assert_eq!(intent.early(at + DELAY), None, "an open one waits on");
        intent.close(at + DELAY);
        intent.enter(at + DELAY + GRACE);
        intent.leave();
        assert_eq!(
            intent.early(at + DELAY + GRACE),
            None,
            "a left one waits on"
        );
    }

    #[test]
    fn it_opens_after_its_delay_and_not_before() {
        let (mut intent, at) = intent();
        assert_eq!(intent.enter(at), Next::Wait(DELAY));
        assert_eq!(intent.wake(), Some(at + DELAY));
        assert!(!intent.due(at + DELAY - MS), "it opened before its delay");
        assert!(intent.due(at + DELAY));
        assert!(intent.is_open());
    }

    #[test]
    fn a_move_waits_the_delay_again() {
        let (mut intent, at) = intent();
        intent.enter(at);
        assert_eq!(intent.restart(at + DELAY / 2), Some(DELAY));
        assert!(
            !intent.due(at + DELAY),
            "it opened a delay after the pointer came, not rested"
        );
        assert!(intent.due(at + DELAY / 2 + DELAY));
        assert_eq!(
            intent.restart(at + 2 * DELAY),
            None,
            "an open one waited again"
        );
    }

    #[test]
    fn right_after_another_closed_it_opens_at_once_within_its_grace_and_not_after() {
        let (mut intent, at) = intent();
        intent.enter(at);
        intent.due(at + DELAY);
        let closed = at + 2 * DELAY;
        intent.close(closed);
        assert_eq!(intent.enter(closed + GRACE - MS), Next::Open);
        intent.close(closed + GRACE);
        let later = closed + GRACE + GRACE;
        assert_eq!(
            intent.enter(later),
            Next::Wait(DELAY),
            "it opened at once past its grace"
        );
    }

    #[test]
    fn without_a_grace_only_an_open_one_opens_the_next_at_once() {
        let at = Instant::now();
        let mut intent = Intent::new(DELAY);
        intent.enter(at);
        intent.due(at + DELAY);
        intent.close(at + DELAY);
        assert_eq!(intent.enter(at + DELAY), Next::Wait(DELAY));
    }

    #[test]
    fn a_second_thing_takes_the_firsts_place() {
        let (mut intent, at) = intent();
        intent.enter(at);
        intent.due(at + DELAY);
        assert_eq!(intent.enter(at + DELAY + MS), Next::Open);
        assert!(intent.is_open());
        assert_eq!(intent.wake(), None);
    }

    #[test]
    fn leaving_before_the_delay_opens_nothing() {
        let (mut intent, at) = intent();
        intent.enter(at);
        intent.leave();
        assert!(!intent.due(at + DELAY), "it opened after the pointer left");
        assert!(!intent.is_open());
        assert_eq!(
            intent.enter(at + DELAY),
            Next::Wait(DELAY),
            "a leave counted as a close for the grace"
        );
    }

    #[test]
    fn no_wake_up_while_nothing_is_hovered() {
        let (mut intent, at) = intent();
        assert_eq!(intent.wake(), None);
        intent.enter(at);
        intent.leave();
        assert_eq!(intent.wake(), None);
        intent.enter(at);
        intent.close(at);
        assert_eq!(intent.wake(), None);
        intent.enter(at);
        intent.due(at + DELAY);
        assert_eq!(intent.wake(), None);
        intent.close(at + DELAY);
        assert_eq!(intent.wake(), None);
        assert_eq!(intent.restart(at + DELAY), None);
    }
}
