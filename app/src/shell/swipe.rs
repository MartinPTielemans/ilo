use std::collections::VecDeque;
use std::time::Instant;

use gpui::{Context, Point, ScrollDelta, ScrollEvent, TouchPhase, Window, px};

use super::{
    Command, SWIPE_FLICK, SWIPE_HISTORY, SWIPE_TRACKING, Settle, Shell, Space, Swipe, WHEEL_BURST,
    WHEEL_LINE, WHEEL_REST, library::library_band, rubber_band,
};

impl Shell {
    pub(super) fn pages(&self) -> Vec<(u64, f32)> {
        let swipe = self.swipe.as_ref().filter(|swipe| {
            let paging = swipe.across == Some(true) && swipe.cards.is_none();
            paging && self.library_swiped(swipe).is_none()
        });
        let (space, x, beside) = match (swipe, &self.settle) {
            (Some(swipe), _) => (swipe.from, self.swiped_to(swipe), None),
            (None, Some(settle)) => (settle.space, settle.offset().unwrap_or(0.), settle.beside),
            (None, None) => return vec![(self.space, self.held_page().unwrap_or(0.))],
        };
        let beside = beside.or_else(|| self.beside(space, x));
        let mut pages = vec![(space, x)];
        if x != 0.
            && let Some(beside) = beside
        {
            pages.push((beside, x - x.signum() * self.width()));
        }
        pages
    }

    pub(super) fn swiped_to(&self, swipe: &Swipe) -> f32 {
        if swipe.library && swipe.way > 0. {
            return self.past_library(swipe.way);
        }
        if swipe.library {
            return rubber_band(swipe.way, -self.library_width(), 0.);
        }
        let index = self
            .spaces
            .iter()
            .position(|space| space.id == swipe.from)
            .unwrap_or(0);
        let width = self.width();
        let library = index == 0 && self.library_beside(swipe.from);
        if library && swipe.way > self.library_width() {
            return self.library_width() + self.past_library(swipe.way - self.library_width());
        }
        let high = match index {
            0 if library => self.library_width(),
            0 => 0.,
            _ => width,
        };
        if index + 1 < self.spaces.len() {
            return rubber_band(swipe.way, -width, high);
        }
        rubber_band(swipe.way, 0., high)
    }

    fn past_library(&self, way: f32) -> f32 {
        let push = (self.library_width() - self.card_left()).max(1.);
        self.library_width() * library_band(way) / push
    }

    fn show_first_space(&mut self, cx: &mut Context<Self>) {
        if let Some(first) = self.spaces.first() {
            self.show_space(first.id, cx);
        }
    }

    fn library_beside(&self, space: u64) -> bool {
        let first = self.spaces.first().is_some_and(|first| first.id == space);
        first && !self.sidebar_hidden && !self.page_fullscreen && !self.blank
    }

    pub(super) fn library_swiped(&self, swipe: &Swipe) -> Option<f32> {
        if swipe.across != Some(true) || swipe.cards.is_some() {
            return None;
        }
        let x = self.swiped_to(swipe);
        match swipe.library {
            true => Some((1. + x / self.library_width()).max(0.)),
            false if x > 0. && self.library_beside(swipe.from) => Some(x / self.library_width()),
            false => None,
        }
    }

    fn beside(&self, space: u64, x: f32) -> Option<u64> {
        beside(&self.spaces, space, x)
    }

    fn nearest(&self, from: u64, x: f32) -> Option<u64> {
        nearest(&self.spaces, from, x, self.width())
    }

    pub fn preview_fingers(
        &mut self,
        x: f32,
        phase: TouchPhase,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let event = ScrollEvent {
            position: gpui::point(px(self.column_x() + self.width() / 2.), px(300.)),
            delta: ScrollDelta::Pixels(gpui::point(px(x), px(0.))),
            touch_phase: phase,
            ..Default::default()
        };
        self.scroll(&event, window, cx);
        cx.notify();
    }

    fn scroll(&mut self, event: &ScrollEvent, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.scroll_at(event, Instant::now(), window, cx)
    }

    fn scroll_at(
        &mut self,
        event: &ScrollEvent,
        now: Instant,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.renaming.is_some() || self.drag.is_some() {
            return false;
        }
        let delta = match event.delta {
            ScrollDelta::Pixels(delta) => delta.map(f32::from),
            ScrollDelta::Lines(lines) => {
                return self.wheel(lines, f32::from(event.position.x), window, cx);
            }
        };
        match event.touch_phase {
            TouchPhase::Started => {
                self.swiped = false;
                let cards = self.fingers_down(f32::from(event.position.x));
                self.swipe = Some(Swipe {
                    from: self.space,
                    library: self.library_open || self.library_motion.is_some(),
                    across: None,
                    way: 0.,
                    samples: VecDeque::new(),
                    landing: None,
                    ready: false,
                    turned: None,
                    cards,
                });
            }
            TouchPhase::Ended | TouchPhase::Cancelled => return self.release(now, window, cx),
            TouchPhase::Moved => {}
        }
        let Some(mut swipe) = self.swipe.take() else {
            if self.coast_cards(delta.x, cx) {
                return true;
            }
            return self.swiped && delta.x.abs() > delta.y.abs();
        };
        if swipe.across.is_none() && (delta.x != 0. || delta.y != 0.) {
            let across = delta.x.abs() > delta.y.abs();
            swipe.across = Some(across);
            log!("browser: swipe {}", if across { "across" } else { "along" });
            if across {
                self.leave_popovers(cx);
            }
            swipe.cards = swipe
                .cards
                .filter(|_| across)
                .and_then(|_| self.catch_cards(delta.x));
            if swipe.cards.is_some() {
                log!("browser: swipe cards");
            }
            if across && swipe.library {
                swipe.way = (self.library_out() - 1.) * self.library_width();
                self.library_motion = None;
            } else if across
                && let Some(settle) = self.settle.take()
                && let Some(x) = settle.offset()
            {
                (swipe.from, swipe.way) = (settle.space, x);
            }
            if across {
                swipe.landing = self.letting_go(&swipe, 0.);
            }
        }
        let across = swipe.across == Some(true);
        if across && let Some(cards) = swipe.cards {
            swipe.cards = Some(self.move_cards(cards, delta.x, cx));
        } else if across {
            let past_end = |shell: &Self, swipe: &Swipe| {
                shell.library_swiped(swipe).is_some_and(|out| out > 1.)
            };
            let was_past = past_end(self, &swipe);
            swipe.way += SWIPE_TRACKING * delta.x;
            if !was_past && past_end(self, &swipe) {
                log!("browser: library past its end");
            }
            let x = self.swiped_to(&swipe);
            swipe.samples.push_back((now, x));
            while swipe
                .samples
                .front()
                .is_some_and(|&(at, _)| now - at > SWIPE_HISTORY)
            {
                swipe.samples.pop_front();
            }
            self.ready_new_space(&mut swipe, cx);
            if self.library_swiped(&swipe).is_some() && self.library.is_none() {
                self.section = self.opening_section();
                self.show_section(self.section, cx);
            }
            if let Some(velocity) = velocity(&swipe.samples, now) {
                let landing = self.letting_go(&swipe, velocity);
                if landing != swipe.landing {
                    swipe.landing = landing;
                    self.browser.detent(cx);
                }
            }
            cx.notify();
        }
        self.swipe = Some(swipe);
        across
    }

    fn release(&mut self, now: Instant, _window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(swipe) = self.swipe.take().filter(|swipe| swipe.across == Some(true)) else {
            return false;
        };
        self.swiped = true;
        if let Some(cards) = swipe.cards {
            self.release_cards(cards, cx);
            return true;
        }
        let x = self.swiped_to(&swipe);
        let velocity = velocity(&swipe.samples, now).unwrap_or(0.);
        if let Some(out) = self.library_swiped(&swipe) {
            let open = library_opens(out, velocity);
            if open != self.library_open {
                log!("browser: command view-library via swipe");
            }
            if !open {
                self.show_first_space(cx);
            }
            self.move_library(open, out, velocity / self.library_width(), None, cx);
            return true;
        }
        if swipe.ready {
            self.make_pulled_space(x, cx);
            return true;
        }
        let toward = heading(x, velocity, self.width());
        let Some(space) = self.nearest(swipe.from, toward) else {
            return true;
        };
        let from = if space == swipe.from {
            x
        } else {
            x - toward.signum() * self.width()
        };
        let velocity = if velocity * from < 0. { velocity } else { 0. };
        let start = crate::motion::start_at(cx.background_executor().now(), cx);
        self.settle = Some(Settle {
            space,
            beside: None,
            from,
            velocity,
            start,
            clock: cx.background_executor().clone(),
            next_door: false,
        });
        if space != self.space {
            log!("browser: command select-space via swipe");
            self.swept_to = Some(space);
            self.show_space(space, cx);
        }
        cx.notify();
        true
    }

    fn letting_go(&self, swipe: &Swipe, velocity: f32) -> Option<Landing> {
        if let Some(out) = self.library_swiped(swipe) {
            if library_opens(out, velocity) {
                return Some(Landing::Library);
            }
            return self.spaces.first().map(|first| Landing::Space(first.id));
        }
        let toward = heading(self.swiped_to(swipe), velocity, self.width());
        self.nearest(swipe.from, toward).map(Landing::Space)
    }

    fn wheel(
        &mut self,
        lines: Point<f32>,
        x: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if lines.x.abs() <= lines.y.abs() {
            return false;
        }
        if self.wheel_cards(lines.x, x, cx) {
            self.wheel = None;
            return true;
        }
        let now = Instant::now();
        if self
            .wheel_paged
            .is_some_and(|paged| now - paged < WHEEL_REST)
        {
            return true;
        }
        let sum = match self.wheel {
            Some((sum, last)) if now - last < WHEEL_BURST => sum + lines.x,
            _ => lines.x,
        };
        self.wheel = Some((sum, now));
        if (sum * WHEEL_LINE).abs() > 1. {
            self.wheel = None;
            self.wheel_paged = Some(now);
            self.page_step(sum > 0., "wheel", window, cx);
        }
        true
    }

    fn page_step(&mut self, back: bool, via: &str, _window: &mut Window, cx: &mut Context<Self>) {
        self.leave_popovers(cx);
        let library = back && (self.library_open || self.library_beside(self.space));
        if library != self.library_open {
            log!("browser: command view-library via {via}");
            if !library {
                self.show_first_space(cx);
            }
            self.set_library(library, cx);
        } else if !self.library_open
            && let Some(space) =
                self.nearest(self.space, if back { 1. } else { -1. } * self.width())
            && space != self.space
        {
            log!("browser: command select-space via {via}");
            self.show_space(space, cx);
        }
    }

    pub(super) fn navigate(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.private || self.little.is_some() {
            return;
        }
        if !back && !self.library_open && self.new_space_beside(self.space) {
            self.leave_popovers(cx);
            self.run(Command::NewSpace, "mouse", cx);
            return;
        }
        self.page_step(back, "mouse", window, cx);
    }
}

fn beside(spaces: &[Space], space: u64, x: f32) -> Option<u64> {
    let index = spaces.iter().position(|other| other.id == space)?;
    let index = if x > 0. {
        index.checked_sub(1)?
    } else {
        index + 1
    };
    spaces.get(index).map(|other| other.id)
}

fn nearest(spaces: &[Space], from: u64, x: f32, width: f32) -> Option<u64> {
    spaces.iter().find(|space| space.id == from)?;
    match (x / width).abs() >= 0.5 {
        true => beside(spaces, from, x).or(Some(from)),
        false => Some(from),
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Landing {
    Library,
    Space(u64),
}

fn velocity(samples: &VecDeque<(Instant, f32)>, now: Instant) -> Option<f32> {
    let mut recent = samples.iter().filter(|&&(at, _)| now - at <= SWIPE_HISTORY);
    let &(start, from) = recent.next()?;
    let &(end, to) = recent.last()?;
    (end > start).then(|| (to - from) / (end - start).as_secs_f32())
}

fn library_opens(out: f32, velocity: f32) -> bool {
    if velocity.abs() >= SWIPE_FLICK {
        velocity > 0.
    } else {
        out > 0.5
    }
}

fn heading(x: f32, velocity: f32, width: f32) -> f32 {
    if velocity.abs() >= SWIPE_FLICK {
        velocity.signum() * width
    } else {
        x
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;
    use std::time::{Duration, Instant};

    use gpui::{
        Context, Entity, ScrollDelta, ScrollEvent, TestAppContext, TouchPhase, VisualTestContext,
        Window, point, px,
    };

    use super::{heading, nearest};

    use crate::shell::{Folders, SWIPE_TRACKING, Shell, SidebarRight, Space, recorder::Recorder};

    fn spaces(ids: &[u64]) -> Vec<Space> {
        let space = |&id| Space {
            id,
            name: format!("Space {id}").into(),
            color: None,
            theme: None,
            icon: Default::default(),
            profile: 0,
            agent: Default::default(),
            pinned: Vec::new(),
            today: Vec::new(),
            splits: Vec::new(),
            folders: Folders::default(),
            shown: 0,
            peeked: Vec::new(),
            live_rooms: Default::default(),
        };
        ids.iter().map(space).collect()
    }

    fn lands(from: u64, x: f32, velocity: f32) -> Option<u64> {
        let spaces = spaces(&[1, 2, 3, 4]);
        nearest(&spaces, from, heading(x, velocity, 200.), 200.)
    }

    #[test]
    fn other_spaces_land_beside_them() {
        assert_eq!(lands(2, 120., 0.), Some(1));
        assert_eq!(lands(2, -120., 0.), Some(3));
        assert_eq!(lands(3, -20., -300.), Some(4));
        assert_eq!(lands(1, 120., 0.), Some(1));
    }

    fn three_spaces(
        cx: &mut TestAppContext,
        shown: u64,
    ) -> (Entity<Shell>, Rc<Recorder>, &mut VisualTestContext) {
        let host = Rc::new(Recorder::default());
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(host.clone(), cx));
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
            shell.set_spaces(vec![space(1), space(2), space(3)], cx);
            shell.set_space(shown, cx);
        });
        cx.run_until_parked();
        (shell, host, cx)
    }

    fn fingers(
        shell: &mut Shell,
        way: f32,
        lift: bool,
        window: &mut Window,
        cx: &mut Context<Shell>,
    ) {
        let fingers = |touch_phase, x| ScrollEvent {
            delta: ScrollDelta::Pixels(point(px(x), px(0.))),
            touch_phase,
            ..Default::default()
        };
        use TouchPhase::{Ended, Moved, Started};
        let phases = [(Started, 0.), (Moved, way / SWIPE_TRACKING), (Ended, 0.)];
        for (phase, x) in phases.into_iter().take(if lift { 3 } else { 2 }) {
            shell.scroll(&fingers(phase, x), window, cx);
        }
    }

    fn swipe(shell: &mut Shell, way: f32, window: &mut Window, cx: &mut Context<Shell>) {
        fingers(shell, way, true, window, cx);
    }

    #[gpui::test]
    fn a_swipe_back_from_the_library_lands_on_the_first_space(cx: &mut TestAppContext) {
        let (shell, host, cx) = three_spaces(cx, 2);
        shell.update(cx, |shell, cx| {
            shell.set_library(true, cx);
            shell.library_motion = None;
        });
        cx.run_until_parked();
        shell.update_in(cx, |shell, window, cx| {
            swipe(shell, -400., window, cx);
            assert!(!shell.library_open, "the swipe left the Library open");
        });
        assert_eq!(*host.shown.borrow(), [1]);
    }

    #[gpui::test]
    fn a_swipe_from_the_second_space_stops_on_the_first(cx: &mut TestAppContext) {
        let (shell, host, cx) = three_spaces(cx, 2);
        shell.update_in(cx, |shell, window, cx| {
            let way = shell.width() + 0.8 * shell.library_width();
            swipe(shell, way, window, cx);
            assert!(
                !shell.library_open,
                "the swipe went on past the first Space into the Library"
            );
            shell.set_space(1, cx);
            swipe(shell, 0.9 * shell.library_width(), window, cx);
            assert!(shell.library_open, "the next swipe left the Library closed");
        });
        assert_eq!(*host.shown.borrow(), [1]);
    }

    #[gpui::test]
    fn on_either_side_a_swipe_from_the_second_space_stops_on_the_first(cx: &mut TestAppContext) {
        for right in [false, true] {
            let (shell, host, cx) = three_spaces(cx, 2);
            cx.update(|_, cx| {
                cx.set_global(SidebarRight(right));
                cx.refresh_windows();
            });
            cx.run_until_parked();
            shell.update_in(cx, |shell, window, cx| {
                assert_eq!(shell.right(), right);
                let way = shell.width() + 2. * shell.library_width();
                fingers(shell, way, false, window, cx);
                assert_eq!(
                    shell.library_out(),
                    0.,
                    "the Library came out, right {right}"
                );
                let lift = ScrollEvent {
                    delta: ScrollDelta::Pixels(point(px(0.), px(0.))),
                    touch_phase: TouchPhase::Ended,
                    ..Default::default()
                };
                shell.scroll(&lift, window, cx);
                assert!(
                    !shell.library_open,
                    "the swipe opened the Library, right {right}"
                );
                shell.set_space(1, cx);
                shell.settle = None;
                swipe(shell, 0.9 * shell.library_width(), window, cx);
                assert!(
                    shell.library_open,
                    "the next swipe left it shut, right {right}"
                );
            });
            assert_eq!(*host.shown.borrow(), [1], "right {right}");
        }
    }

    #[gpui::test]
    fn a_flick_short_of_halfway_goes_on_to_the_next_space(cx: &mut TestAppContext) {
        let (shell, host, cx) = three_spaces(cx, 1);
        shell.update_in(cx, |shell, window, cx| {
            let fingers = |touch_phase, x| ScrollEvent {
                delta: ScrollDelta::Pixels(point(px(x), px(0.))),
                touch_phase,
                ..Default::default()
            };
            let flick =
                |shell: &mut Shell, step: f32, window: &mut Window, cx: &mut Context<Shell>| {
                    let step = step * 0.25 * shell.width() / SWIPE_TRACKING / 10.;
                    shell.scroll(&fingers(TouchPhase::Started, step), window, cx);
                    for _ in 0..9 {
                        shell.scroll(&fingers(TouchPhase::Moved, step), window, cx);
                    }
                    shell.scroll(&fingers(TouchPhase::Ended, 0.), window, cx);
                };
            flick(shell, -1., window, cx);
            shell.set_space(2, cx);
            flick(shell, 1., window, cx);
        });
        assert_eq!(*host.shown.borrow(), [2, 1]);
    }

    #[gpui::test]
    fn a_touchpads_inertia_stops_at_the_next_space(cx: &mut TestAppContext) {
        let (shell, host, cx) = three_spaces(cx, 1);
        shell.update_in(cx, |shell, window, cx| {
            let fingers = |touch_phase, x| ScrollEvent {
                delta: ScrollDelta::Pixels(point(px(x), px(0.))),
                touch_phase,
                ..Default::default()
            };
            let step = -0.15 * shell.width() / SWIPE_TRACKING;
            for space in [1, 2] {
                shell.set_space(space, cx);
                shell.scroll(&fingers(TouchPhase::Started, step), window, cx);
                for _ in 0..3 {
                    shell.scroll(&fingers(TouchPhase::Moved, step), window, cx);
                }
                shell.scroll(&fingers(TouchPhase::Ended, 0.), window, cx);
                for _ in 0..30 {
                    let took = shell.scroll(&fingers(TouchPhase::Moved, step), window, cx);
                    assert!(took, "the inertia from Space {space} scrolled the list");
                }
            }
        });
        assert_eq!(*host.shown.borrow(), [2, 3]);
    }

    #[gpui::test]
    fn under_reduce_motion_a_swipe_follows_the_fingers_and_lands_without_a_spring(
        cx: &mut TestAppContext,
    ) {
        let (shell, host, cx) = three_spaces(cx, 2);
        shell.update_in(cx, |shell, window, cx| {
            cx.set_reduce_motion(true);
            fingers(shell, 0.3 * shell.width(), false, window, cx);
            let pages = shell.pages();
            assert!(
                pages[0].1 > 0. && pages.len() == 2,
                "the pages didn't follow the fingers: {pages:?}"
            );
            fingers(shell, 0.6 * shell.width(), true, window, cx);
            assert!(shell.settle.is_some(), "the pages didn't settle");
            assert_eq!(shell.pages(), [(1, 0.)]);
        });
        assert_eq!(*host.shown.borrow(), [1]);
    }

    fn switched_back(
        cx: &mut TestAppContext,
        settled: bool,
    ) -> (Entity<Shell>, Rc<Recorder>, &mut VisualTestContext) {
        let host = Rc::new(Recorder::default());
        let browser = host.clone();
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
        shell.update(cx, |shell, cx| {
            let space = |id| {
                (
                    id,
                    format!("Space {id}").into(),
                    None,
                    0,
                    "".into(),
                    "".into(),
                    "".into(),
                )
            };
            shell.set_spaces(vec![space(1), space(2)], cx);
            shell.set_tabs(1, Vec::new(), vec![10], Vec::new(), Folders::default(), cx);
            shell.set_tabs(2, Vec::new(), vec![20], Vec::new(), Folders::default(), cx);
            shell.set_space(2, cx);
            shell.set_space(1, cx);
            if settled && let Some(settle) = &mut shell.settle {
                settle.start -= Duration::from_secs(1);
            }
        });
        (shell, host, cx)
    }

    fn held_swipe(shell: &Entity<Shell>, cx: &mut VisualTestContext, dx: f32, count: usize) {
        let event = |touch_phase, dx| ScrollEvent {
            position: point(px(110.), px(500.)),
            delta: ScrollDelta::Pixels(point(px(dx), px(0.))),
            touch_phase,
            ..Default::default()
        };
        shell.update_in(cx, |shell, window, cx| {
            for step in 0..count {
                let phase = if step == 0 {
                    TouchPhase::Started
                } else {
                    TouchPhase::Moved
                };
                shell.scroll(&event(phase, dx), window, cx);
            }
            let held = Instant::now() - Duration::from_millis(1500);
            for (at, _) in &mut shell.swipe.as_mut().expect("a swipe").samples {
                *at = (*at).min(held);
            }
            shell.scroll(&event(TouchPhase::Ended, 0.), window, cx);
        });
    }

    #[gpui::test]
    fn a_short_swipe_lands_from_where_it_caught_the_page(cx: &mut TestAppContext) {
        let (shell, host, window) = switched_back(cx, false);
        held_swipe(&shell, window, -10., 10);
        assert_eq!(*host.shown.borrow(), [2]);

        let (shell, host, window) = switched_back(cx, true);
        held_swipe(&shell, window, -10., 10);
        assert!(host.shown.borrow().is_empty());
    }

    fn finger(
        shell: &mut Shell,
        host: &Recorder,
        clock: &mut Instant,
        touch_phase: TouchPhase,
        dx: f32,
        window: &mut Window,
        cx: &mut Context<Shell>,
    ) -> usize {
        *clock += Duration::from_millis(2);
        let event = ScrollEvent {
            delta: ScrollDelta::Pixels(point(px(dx), px(0.))),
            touch_phase,
            ..Default::default()
        };
        shell.scroll_at(&event, *clock, window, cx);
        host.detents.get()
    }

    #[gpui::test]
    fn a_swipe_clicks_as_it_takes_the_next_space_with_the_fingers_down(cx: &mut TestAppContext) {
        use TouchPhase::{Ended, Moved, Started};
        let (shell, host, cx) = three_spaces(cx, 2);
        shell.update_in(cx, |shell, window, cx| {
            let mut clock = Instant::now();
            let step = -0.05 * shell.width() / SWIPE_TRACKING;
            let first = finger(shell, &host, &mut clock, Started, step, window, cx);
            assert_eq!(first, 0, "a click before the fingers had gone two moves");
            assert_eq!(
                finger(shell, &host, &mut clock, Moved, step, window, cx),
                1,
                "no click going"
            );
            for _ in 0..2 {
                assert_eq!(
                    finger(shell, &host, &mut clock, Moved, step, window, cx),
                    1,
                    "a click going on"
                );
            }
            assert_eq!(
                finger(shell, &host, &mut clock, Ended, 0., window, cx),
                1,
                "a click at the lift"
            );
            for _ in 0..10 {
                let momentum = finger(shell, &host, &mut clock, Moved, step, window, cx);
                assert_eq!(momentum, 1, "a click in the momentum");
            }
        });
        assert_eq!(*host.shown.borrow(), [3]);
    }

    #[gpui::test]
    fn a_swipe_clicks_as_it_takes_the_library_and_as_it_turns_back(cx: &mut TestAppContext) {
        use TouchPhase::{Ended, Moved, Started};
        let (shell, host, cx) = three_spaces(cx, 1);
        shell.update_in(cx, |shell, window, cx| {
            let mut clock = Instant::now();
            let step = 0.05 * shell.library_width() / SWIPE_TRACKING;
            assert_eq!(
                finger(shell, &host, &mut clock, Started, step, window, cx),
                0
            );
            assert_eq!(
                finger(shell, &host, &mut clock, Moved, step, window, cx),
                1,
                "no click to the Library"
            );
            assert_eq!(finger(shell, &host, &mut clock, Moved, step, window, cx), 1);
            let before = clock - Duration::from_millis(500);
            for (at, _) in &mut shell.swipe.as_mut().expect("a swipe").samples {
                *at = (*at).min(before);
            }
            assert_eq!(
                finger(shell, &host, &mut clock, Moved, -step / 2., window, cx),
                1
            );
            let back = finger(shell, &host, &mut clock, Moved, -step / 2., window, cx);
            assert_eq!(back, 2, "no click turning back");
            assert_eq!(
                finger(shell, &host, &mut clock, Ended, 0., window, cx),
                2,
                "a click at the lift"
            );
            assert!(!shell.library_open, "the Library came out turned back from");
        });
    }

    #[gpui::test]
    fn a_swipe_past_the_last_space_clicks_as_the_pull_readies(cx: &mut TestAppContext) {
        use TouchPhase::{Moved, Started};
        let (shell, host, cx) = three_spaces(cx, 3);
        shell.update_in(cx, |shell, window, cx| {
            let mut clock = Instant::now();
            assert_eq!(
                finger(shell, &host, &mut clock, Started, -20., window, cx),
                0
            );
            for _ in 0..30 {
                let detents = finger(shell, &host, &mut clock, Moved, -20., window, cx);
                let ready = shell.swipe.as_ref().expect("a swipe").ready;
                assert_eq!(
                    detents, ready as usize,
                    "a click short of the pull's or past it"
                );
            }
            let readied = shell.swipe.as_ref().is_some_and(|swipe| swipe.ready);
            assert!(readied, "the pull never readied");
        });
    }
}
