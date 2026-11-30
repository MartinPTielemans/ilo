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

    pub(super) fn scroll_cards_to(&mut self, at: f32) {
        self.card_strip.settle = None;
        self.card_strip.coasting = false;
        self.card_strip.at = at.clamp(0., self.cards_room());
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
        let now = Instant::now();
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
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    use gpui::{
        Entity, Modifiers, MouseButton, Point, ScrollDelta, ScrollEvent, TestAppContext,
        TouchPhase, VisualTestContext, point, px, size,
    };

    use super::card_band;
    use crate::shell::{Section, Shell, recorder::Recorder};

    const ROOM: f32 = 1284. + super::COLUMN_WIDTH - 112.;

    fn eight_spaces(
        cx: &mut TestAppContext,
    ) -> (Entity<Shell>, &mut VisualTestContext, Rc<Recorder>) {
        let host = Rc::new(Recorder::default());
        let browser = host.clone();
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
        cx.update(|window, _| window.activate_window());
        cx.simulate_resize(size(px(1100.), px(700.)));
        cx.run_until_parked();
        shell.update(cx, |shell, cx| {
            let space = |id: u64| {
                (
                    id,
                    format!("Space {id}").into(),
                    None,
                    1,
                    "".into(),
                    "".into(),
                    "".into(),
                )
            };
            shell.set_spaces((1..=8).map(space).collect(), cx);
            shell.set_space(1, cx);
            shell.section = Section::Spaces;
            shell.set_library(true, cx);
            shell.library_motion = None;
            shell.library_resize = None;
            shell.sidebar_fade = None;
        });
        cx.run_until_parked();
        host.shown.take();
        let widths = read(&shell, cx, |shell| {
            (shell.library_width(), shell.cards_room())
        });
        assert_eq!(widths, (1044., ROOM));
        (shell, cx, host)
    }

    fn read<T>(shell: &Entity<Shell>, cx: &mut VisualTestContext, f: impl Fn(&Shell) -> T) -> T {
        shell.read_with(cx, |shell, _| f(shell))
    }

    fn fingers(cx: &mut VisualTestContext, x: f32, moves: &[f32], lift: bool) {
        let event = |touch_phase, dx: f32| ScrollEvent {
            position: point(px(x), px(350.)),
            delta: ScrollDelta::Pixels(point(px(dx), px(0.))),
            touch_phase,
            ..Default::default()
        };
        cx.simulate_event(event(TouchPhase::Started, 0.));
        for &dx in moves {
            cx.simulate_event(event(TouchPhase::Moved, dx));
        }
        if lift {
            cx.simulate_event(event(TouchPhase::Ended, 0.));
        }
        cx.run_until_parked();
    }

    fn lift(cx: &mut VisualTestContext, x: f32) {
        cx.simulate_event(ScrollEvent {
            position: point(px(x), px(350.)),
            delta: ScrollDelta::Pixels(point(px(0.), px(0.))),
            touch_phase: TouchPhase::Ended,
            ..Default::default()
        });
        cx.run_until_parked();
    }

    fn wheel(cx: &mut VisualTestContext, x: f32, lines: f32) {
        cx.simulate_event(ScrollEvent {
            position: point(px(x), px(350.)),
            delta: ScrollDelta::Lines(point(lines, 0.)),
            touch_phase: TouchPhase::Moved,
            ..Default::default()
        });
        cx.run_until_parked();
    }

    fn click(cx: &mut VisualTestContext, at: Point<gpui::Pixels>) {
        cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
    }

    #[gpui::test]
    fn fingers_over_the_cards_scroll_them_one_to_one(cx: &mut TestAppContext) {
        let (shell, cx, host) = eight_spaces(cx);
        fingers(cx, 600., &[-100., -100., -100.], false);
        assert_eq!(
            read(&shell, cx, |shell| (shell.cards_at(), shell.library_out())),
            (300., 1.)
        );
        lift(cx, 600.);
        fingers(cx, 600., &[-100.], true);
        let coast = ScrollEvent {
            position: point(px(600.), px(350.)),
            delta: ScrollDelta::Pixels(point(px(-50.), px(0.))),
            touch_phase: TouchPhase::Moved,
            ..Default::default()
        };
        cx.simulate_event(coast.clone());
        cx.run_until_parked();
        assert_eq!(read(&shell, cx, |shell| shell.cards_at()), 450.);
        let along = ScrollEvent {
            delta: ScrollDelta::Pixels(point(px(0.), px(-80.))),
            touch_phase: TouchPhase::Started,
            ..coast
        };
        cx.simulate_event(along.clone());
        cx.simulate_event(ScrollEvent {
            touch_phase: TouchPhase::Moved,
            ..along.clone()
        });
        cx.simulate_event(ScrollEvent {
            touch_phase: TouchPhase::Ended,
            ..along
        });
        cx.run_until_parked();
        assert_eq!(read(&shell, cx, |shell| shell.cards_at()), 450.);
        click(cx, point(px(482. + 120.), px(350.)));
        assert_eq!(*host.shown.borrow(), [4]);
    }

    #[gpui::test]
    fn a_swipe_in_the_cards_never_leaves_the_library(cx: &mut TestAppContext) {
        let (shell, cx, _) = eight_spaces(cx);
        fingers(cx, 600., &[-100., 440.], false);
        let pulled = read(&shell, cx, |shell| shell.cards_at());
        assert!(
            (pulled + 17.).abs() < 0.5,
            "340 past the start, the cards are at {pulled}"
        );
        lift(cx, 600.);
        assert!(read(&shell, cx, |shell| shell.library_open
            && shell.library_out() == 1.));
        shell.update(cx, |shell, _| {
            let settle = shell
                .card_strip
                .settle
                .as_mut()
                .expect("the cards spring back");
            settle.1 -= Duration::from_secs(1);
        });
        shell.update(cx, |shell, _| assert!(!shell.step_cards()));
        assert_eq!(read(&shell, cx, |shell| shell.cards_at()), 0.);

        fingers(cx, 600., &[-100., -3000.], false);
        let (at, out) = read(&shell, cx, |shell| (shell.cards_at(), shell.library_out()));
        assert!(
            at > ROOM && at < ROOM + 80.,
            "pushed past the end, the cards are at {at}"
        );
        assert_eq!(out, 1., "the Library moved");
        lift(cx, 600.);
        assert!(read(&shell, cx, |shell| shell.library_open));
    }

    #[gpui::test]
    fn a_swipe_from_the_cards_end_is_the_librarys(cx: &mut TestAppContext) {
        let (shell, cx, _) = eight_spaces(cx);
        fingers(cx, 600., &[40.], false);
        let (at, out) = read(&shell, cx, |shell| (shell.cards_at(), shell.library_out()));
        assert_eq!(at, 0.);
        assert!(
            out > 1.,
            "fingers past the first card didn't take the Library on: {out}"
        );
        lift(cx, 600.);
        shell.update(cx, |shell, _| shell.library_motion = None);

        fingers(cx, 600., &[-ROOM], true);
        assert_eq!(read(&shell, cx, |shell| shell.cards_at()), ROOM);
        fingers(cx, 600., &[-200.], false);
        let out = read(&shell, cx, |shell| shell.library_out());
        assert!(
            out < 1.,
            "fingers past the last card didn't take the Library out: {out}"
        );
        assert_eq!(read(&shell, cx, |shell| shell.cards_at()), ROOM);
        fingers(cx, 600., &[-1200.], false);
        lift(cx, 600.);
        assert!(
            !read(&shell, cx, |shell| shell.library_open),
            "the Library stayed"
        );

        let (shell, cx, _) = eight_spaces(cx);
        fingers(cx, 600., &[-300.], true);
        fingers(cx, 50., &[-100.], false);
        let out = read(&shell, cx, |shell| shell.library_out());
        assert!(
            out < 1.,
            "fingers over the column didn't move the Library: {out}"
        );
        assert_eq!(read(&shell, cx, |shell| shell.cards_at()), 300.);
    }

    #[gpui::test]
    fn the_wheel_scrolls_the_cards_and_leaves_at_their_end(cx: &mut TestAppContext) {
        let (shell, cx, _) = eight_spaces(cx);
        wheel(cx, 600., -3.);
        assert_eq!(read(&shell, cx, |shell| shell.cards_at()), 30.);
        wheel(cx, 600., 1.);
        assert_eq!(read(&shell, cx, |shell| shell.cards_at()), 20.);
        for _ in 0..20 {
            wheel(cx, 600., -10.);
        }
        assert_eq!(read(&shell, cx, |shell| shell.cards_at()), ROOM);
        wheel(cx, 600., -1.);
        assert!(
            read(&shell, cx, |shell| shell.library_open),
            "ticks going on at the end left"
        );
        shell.update(cx, |shell, _| {
            shell.card_strip.wheeled = Some(Instant::now() - Duration::from_secs(1));
        });
        wheel(cx, 600., -1.);
        assert!(
            !read(&shell, cx, |shell| shell.library_open),
            "a tick after a rest stayed"
        );
    }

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
