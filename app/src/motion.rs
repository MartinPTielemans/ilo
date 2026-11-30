use std::time::Duration;
use std::time::Instant;

use gpui::App;

pub use crate::tokens::motion::{LARGE, LARGE_OPAQUE, LOOP, SMALL, SMALL_EASE};

pub fn small(seconds: f32) -> f32 {
    let [x1, y1, x2, y2] = SMALL_EASE;
    crate::shell::cubic_bezier(x1, y1, x2, y2, (seconds / SMALL).clamp(0., 1.))
}

pub fn large(seconds: f32) -> f32 {
    let [x1, y1, x2, y2] = crate::tokens::motion::LARGE_EASE;
    crate::shell::cubic_bezier(x1, y1, x2, y2, (seconds / LARGE).clamp(0., 1.))
}

pub fn large_opacity(seconds: f32) -> f32 {
    (seconds / LARGE_OPAQUE).clamp(0., 1.)
}

pub const LOOP_PERIOD: Duration = ms(LOOP);

const LONG_AGO: Duration = Duration::from_secs(10);

pub const fn ms(seconds: f32) -> Duration {
    Duration::from_millis((seconds * 1000. + 0.5) as u64)
}

pub fn still(cx: &App) -> bool {
    cx.reduce_motion()
}

pub fn start(cx: &App) -> Instant {
    start_at(Instant::now(), cx)
}

pub fn start_at(now: Instant, cx: &App) -> Instant {
    match still(cx) {
        true => now.checked_sub(LONG_AGO).unwrap_or(now),
        false => now,
    }
}

pub fn scale(scale: f32, cx: &App) -> f32 {
    if still(cx) { 1. } else { scale }
}

pub fn offset(offset: f32, cx: &App) -> f32 {
    if still(cx) { 0. } else { offset }
}

#[cfg(test)]
pub(crate) mod tests {
    use gpui::TestAppContext;

    use super::*;

    #[test]
    fn a_tokens_seconds_are_whole_milliseconds() {
        assert_eq!(ms(0.27), Duration::from_millis(270));
        assert_eq!(ms(1.6), Duration::from_millis(1600));
        assert_eq!(ms(0.04), Duration::from_millis(40));
        assert_eq!(ms(0.), Duration::ZERO);
    }

    pub(crate) fn ease_out_cubic(t: f32) -> f32 {
        1. - (1. - t.clamp(0., 1.)).powi(3)
    }

    #[test]
    fn a_small_surface_moves_on_ease_out_cubic_over_110_ms() {
        assert_eq!(ms(SMALL), Duration::from_millis(110));
        for step in 0..=11 {
            let seconds = step as f32 * 0.01;
            let (got, want) = (small(seconds), ease_out_cubic(seconds / 0.11));
            assert!(
                (got - want).abs() < 0.01,
                "{seconds} s in: {got}, not {want}"
            );
        }
        assert_eq!(small(0.2), 1.);
    }

    #[gpui::test]
    fn under_reduce_motion_a_change_starts_at_its_end_and_what_comes_rests(
        cx: &mut TestAppContext,
    ) {
        cx.update(|cx| {
            assert!(start(cx).elapsed() < LONG_AGO / 2);
            assert_eq!((scale(0.7, cx), offset(32., cx)), (0.7, 32.));
            cx.set_reduce_motion(true);
            assert!(start(cx).elapsed() >= LONG_AGO);
            assert_eq!((scale(0.7, cx), offset(32., cx)), (1., 0.));
        });
    }
}
