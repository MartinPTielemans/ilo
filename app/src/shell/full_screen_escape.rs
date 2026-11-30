use std::time::Duration;
use std::time::Instant;

use gpui::Context;

use crate::shell::{Shell, browser::WindowButton};

const ESCAPE_TWICE: Duration = Duration::from_millis(500);
const ESCAPE_HELD: Duration = Duration::from_millis(600);

#[derive(Default)]
pub struct EscapeToLeave {
    pressed: Option<Instant>,
    left: bool,
}

impl EscapeToLeave {
    pub fn press(&mut self, repeat: bool, now: Instant) -> bool {
        if repeat {
            let held = (self.pressed).is_some_and(|at| now.duration_since(at) >= ESCAPE_HELD);
            if held && !self.left {
                self.left = true;
                return true;
            }
            return false;
        }
        let twice = (self.pressed).is_some_and(|at| now.duration_since(at) <= ESCAPE_TWICE);
        self.left = twice;
        self.pressed = (!twice).then_some(now);
        twice
    }
}

impl Shell {
    pub fn escape_leaves_full_screen(&self) -> bool {
        self.full_screen && !self.page_fullscreen
    }

    pub fn escape_in_full_screen(
        &mut self,
        repeat: bool,
        now: Instant,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.escape_leaves_full_screen() || !self.escapes.press(repeat, now) {
            return false;
        }
        let how = if repeat { "held" } else { "twice" };
        log!("browser: escape {how} leaves full screen");
        self.browser.press_window_button(WindowButton::Zoom, cx);
        true
    }
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use super::EscapeToLeave;

    fn ms(at: Instant, ms: u64) -> Instant {
        at + Duration::from_millis(ms)
    }

    #[test]
    fn twice_within_half_a_second_leaves() {
        let start = Instant::now();
        let mut escapes = EscapeToLeave::default();
        assert!(!escapes.press(false, start));
        assert!(
            escapes.press(false, ms(start, 400)),
            "a second Esc 400 ms on didn't leave"
        );
        let mut slow = EscapeToLeave::default();
        assert!(!slow.press(false, start));
        assert!(
            !slow.press(false, ms(start, 700)),
            "a second Esc 700 ms on left"
        );
        assert!(
            slow.press(false, ms(start, 1000)),
            "the third, 300 ms after the second, didn't"
        );
    }

    #[test]
    fn held_for_600_ms_leaves_once() {
        let start = Instant::now();
        let mut escapes = EscapeToLeave::default();
        assert!(!escapes.press(false, start));
        assert!(
            !escapes.press(true, ms(start, 300)),
            "a repeat at 300 ms left"
        );
        assert!(
            escapes.press(true, ms(start, 650)),
            "the repeat at 650 ms didn't leave"
        );
        assert!(
            !escapes.press(true, ms(start, 700)),
            "a later repeat left again"
        );
    }

    #[test]
    fn a_press_after_leaving_starts_again() {
        let start = Instant::now();
        let mut escapes = EscapeToLeave::default();
        escapes.press(false, start);
        assert!(escapes.press(false, ms(start, 200)));
        assert!(
            !escapes.press(false, ms(start, 400)),
            "the third Esc counted as a second"
        );
    }
}
