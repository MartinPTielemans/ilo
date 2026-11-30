use std::time::Instant;

use gpui::{App, Hsla, Styled as _, Svg, Window};

use crate::agents::task::Live;
use crate::palette::Palette;
use crate::tokens::mark::INK;
use crate::tokens::shell::FAVICON_DRAWN;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Knot {
    Working,
    Waiting,
}

impl Knot {
    pub fn of(stoppable: bool, live: &Live) -> Option<Self> {
        stoppable.then_some(match live.waits() {
            false => Self::Working,
            true => Self::Waiting,
        })
    }
}

#[derive(Default)]
pub(crate) struct Timed(Option<(Knot, Instant)>);

impl Timed {
    pub fn strength(&mut self, knot: Option<Knot>, now: Instant, moves: bool) -> Option<f32> {
        if self.0.map(|(was, _)| was) != knot {
            self.0 = knot.map(|knot| (knot, now));
        }
        let (_, since) = self.0.filter(|_| moves)?;
        Some(strength(now.duration_since(since).as_secs_f32()))
    }

    #[cfg(test)]
    pub fn rewind(&mut self, by: std::time::Duration) {
        if let Some((_, since)) = &mut self.0 {
            *since -= by;
        }
    }
}

pub(crate) fn moves(window: &Window, cx: &App) -> bool {
    window.is_visible() && !crate::motion::still(cx)
}

pub(crate) fn knot(size: f32, palette: &Palette, says: Option<Knot>, strength: Option<f32>) -> Svg {
    let ink = match says {
        Some(Knot::Waiting) => Hsla::from(palette.needs_you),
        _ => palette.text(INK),
    };
    inked(size, palette, ink, strength)
}

pub(crate) fn listed(palette: &Palette, ink: Hsla, strength: Option<f32>) -> Svg {
    inked(FAVICON_DRAWN, palette, ink, strength)
}

fn inked(size: f32, palette: &Palette, ink: Hsla, strength: Option<f32>) -> Svg {
    let strength = strength.unwrap_or(1.);
    #[cfg(test)]
    DRAWN.with_borrow_mut(|drawn| {
        drawn.push((crate::product::mark_path(size).to_owned(), strength));
    });
    crate::product::mark(size, palette).text_color(ink.opacity(strength))
}

#[cfg(test)]
thread_local! {
    pub(crate) static DRAWN: std::cell::RefCell<Vec<(String, f32)>> = std::cell::RefCell::default();
}

pub(crate) fn strength(gone: f32) -> f32 {
    let phase = gone / super::BREATH.as_secs_f32();
    super::rows::breath_strength((phase + 0.5).fract())
}
