use std::time::Instant;

use gpui::Context;

use super::{
    Section, Shell, WHEEL_LINE, WHEEL_REST, band,
    library::{LIBRARY_DAMPING, LIBRARY_RESPONSE, spaces_content},
    spring_to,
};
use crate::tokens::shell::library::COLUMN_WIDTH;

const CARD_BAND: f32 = 80.;
const CARD_BAND_STIFFNESS: f32 = 0.0635;

#[derive(Default)]
pub(super) struct CardStrip {
    at: f32,
    settle: Option<(f32, Instant)>,
    coasting: bool,
    wheeled: Option<Instant>,
}

pub(super) fn card_band(raw: f32, room: f32) -> f32 {
    match raw {
        raw if raw < 0. => -band(-raw, CARD_BAND, CARD_BAND_STIFFNESS),
        raw if raw > room => room + band(raw - room, CARD_BAND, CARD_BAND_STIFFNESS),
        raw => raw,
    }
}

impl Shell {
    pub(super) fn cards_room(&self) -> f32 {
        if self.library.is_none() || self.section != Section::Spaces {
            return 0.;
        }
        (spaces_content(self.spaces.len()) - self.library_width()).max(0.)
    }

    pub(super) fn cards_at(&self) -> f32 {
        let room = self.cards_room();
        if let Some(raw) = self.swipe.as_ref().and_then(|swipe| swipe.cards) {
            return card_band(raw, room);
        }
        match self.card_settle(room) {
            Some((at, _)) => at,
            None => self.card_strip.at.clamp(0., room),
        }
    }

    fn card_settle(&self, room: f32) -> Option<(f32, f32)> {
        let (from, start) = self.card_strip.settle?;
        let to = if from < 0. { 0. } else { room };
        let t = start.elapsed().as_secs_f32();
        spring_to(t, from, to, 0., LIBRARY_RESPONSE, LIBRARY_DAMPING)
    }

    pub(super) fn over_cards(&self, x: f32) -> bool {
        let (panel, width) = (self.library_x(), self.library_width());
        let (left, right) = match self.right {
            true => (panel, panel + width - COLUMN_WIDTH),
            false => (panel + COLUMN_WIDTH, panel + width),
        };
        let open = self.library_open && self.library_motion.is_none();
        open && self.cards_room() > 0. && x >= left && x < right
    }

    pub(super) fn fingers_down(&mut self, x: f32) -> Option<f32> {
        self.card_strip.coasting = false;
        self.over_cards(x).then_some(0.)
    }

    pub(super) fn catch_cards(&mut self, across: f32) -> Option<f32> {
        let (room, at) = (self.cards_room(), self.cards_at());
        let at_end = match across {
            across if across > 0. => at <= 0.,
            _ => at >= room,
        };
        self.card_strip.coasting = false;
        if at_end && self.card_strip.settle.is_none() {
            return None;
        }
        self.card_strip.settle = None;
        Some(at)
    }

    pub(super) fn move_cards(&mut self, raw: f32, across: f32, cx: &mut Context<Self>) -> f32 {
        let (raw, room) = (raw - across, self.cards_room());
        self.card_strip.at = card_band(raw, room).clamp(0., room);
        cx.notify();
        raw
    }

    pub(super) fn release_cards(&mut self, raw: f32, cx: &mut Context<Self>) {
        let room = self.cards_room();
        let at = card_band(raw, room);
        self.card_strip.at = at.clamp(0., room);
        self.card_strip.coasting = (0. ..=room).contains(&at);
        if !self.card_strip.coasting {
            self.card_strip.settle = Some((at, Instant::now()));
        }
        cx.notify();
    }

    pub(super) fn coast_cards(&mut self, across: f32, cx: &mut Context<Self>) -> bool {
        if !self.card_strip.coasting {
            return false;
        }
        self.card_strip.at = (self.card_strip.at - across).clamp(0., self.cards_room());
        cx.notify();
        true
    }

    pub(super) fn wheel_cards(&mut self, lines: f32, x: f32, cx: &mut Context<Self>) -> bool {
        if !self.over_cards(x) {
            return false;
        }
        let now = self.clock.now();
        let (room, at) = (self.cards_room(), self.cards_at());
        let to = (at - lines * WHEEL_LINE).clamp(0., room);
        let rested = self
            .card_strip
            .wheeled
            .is_none_or(|wheeled| now - wheeled >= WHEEL_REST);
        if to == at && rested {
            return false;
        }
        self.card_strip = CardStrip {
            at: to,
            settle: None,
            coasting: false,
            wheeled: Some(now),
        };
        cx.notify();
        true
    }

    pub(super) fn step_cards(&mut self) -> bool {
        if self.card_strip.settle.is_none() {
            return false;
        }
        if self.card_settle(self.cards_room()).is_some() {
            return true;
        }
        self.card_strip.settle = None;
        log!("browser: library cards at {:.0}", self.cards_at());
        false
    }

    pub(super) fn reset_cards(&mut self) {
        self.card_strip = CardStrip::default();
    }
}

#[cfg(test)]
mod tests {

    use super::card_band;

    #[test]
    fn the_cards_follow_the_fingers_and_give_past_their_ends() {
        assert_eq!(card_band(0., 500.), 0.);
        assert_eq!(card_band(240., 500.), 240.);
        assert_eq!(card_band(500., 500.), 500.);
        let pulled = -card_band(-340., 500.);
        assert!(
            (pulled - 17.).abs() < 0.5,
            "340 past the start gives {pulled}"
        );
        let pushed = card_band(840., 500.) - 500.;
        assert!(
            (pushed - pulled).abs() < 0.01,
            "both ends give alike: {pushed} and {pulled}"
        );
        assert!(card_band(-2000., 500.) > -80., "the band never gives 80");
        let (pulled, pushed) = (card_band(-100., 0.), card_band(100., 0.));
        assert!(pulled < 0. && pushed > 0., "with no room both ends give");
    }
}
