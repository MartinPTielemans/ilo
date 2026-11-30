use std::collections::VecDeque;
use std::time::Instant;

use crate::dismissal::{By, Close, Why};

use gpui::{
    Context, DispatchPhase, Point, ScrollDelta, ScrollEvent, TouchPhase, Window, canvas, div,
    prelude::*, px,
};

use super::{
    Command, ROW_PITCH, SCROLL_EDGE, SCROLL_EDGE_FADE, SWIPE_FLICK, SWIPE_HISTORY, SWIPE_TRACKING,
    Settle, Shell, Space, Swipe, WHEEL_BURST, WHEEL_LINE, WHEEL_REST, fade_at,
    library::library_band, rubber_band,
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

    pub(super) fn paging_frame(&self, started: Instant) -> Option<impl IntoElement + use<>> {
        let frames = self.paging_frames.clone();
        let paint = move |_, _, _: &mut Window, _: &mut gpui::App| {
            frames
                .borrow_mut()
                .push(started.elapsed().as_secs_f32() * 1000.)
        };
        (self.pages().len() > 1).then(|| canvas(|_, _, _| {}, paint).absolute().size_0())
    }

    pub(super) fn log_paging_frames(&self) {
        let mut frames = std::mem::take(&mut *self.paging_frames.borrow_mut());
        frames.sort_by(f32::total_cmp);
        let median = frames.get(frames.len().saturating_sub(1) / 2);
        if let (Some(median), Some(max)) = (median, frames.last()) {
            log!(
                "browser: paged frames {}, median {median:.2} ms, max {max:.2} ms",
                frames.len()
            );
        }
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
        let form = self.form.as_ref().map(|form| (form.space, form.from));
        beside(&self.spaces, form, space, x)
    }

    fn nearest(&self, from: u64, x: f32) -> Option<u64> {
        let form = self.form.as_ref().map(|form| (form.space, form.from));
        nearest(&self.spaces, form, from, x, self.width())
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
        let form_hidden = self.form.is_some() && self.form().is_none();
        if form_hidden || self.renaming.is_some() || self.drag.is_some() {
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

    fn release(&mut self, now: Instant, window: &mut Window, cx: &mut Context<Self>) -> bool {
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
        let cancel = space != swipe.from && self.form().is_some();
        let beside = cancel.then_some(swipe.from);
        let start = crate::motion::start_at(cx.background_executor().now(), cx);
        self.settle = Some(Settle {
            space,
            beside,
            from,
            velocity,
            start,
            clock: cx.background_executor().clone(),
            next_door: false,
        });
        if cancel {
            let close = Close::new(Why::FocusLeft, By::Pointer);
            self.form_going = self.close_form(close, window, cx);
        } else if space != self.space {
            log!("browser: command select-space via swipe");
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

    fn page_step(&mut self, back: bool, via: &str, window: &mut Window, cx: &mut Context<Self>) {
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
            if self.form().is_some() {
                self.cancel_space(Close::new(Why::FocusLeft, By::Pointer), window, cx);
                return;
            }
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

    pub(super) fn scroll_listener(
        &self,
        in_window: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let shell = cx.weak_entity();
        canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
                    if phase != DispatchPhase::Capture {
                        return;
                    }
                    let took = shell.update(cx, |shell, cx| {
                        let over = match in_window {
                            true => {
                                let x = shell.from_side(f32::from(event.position.x));
                                x < shell.card_left() + shell.card_push()
                            }
                            false => bounds.contains(&event.position),
                        };
                        (over || shell.swipe.is_some()) && shell.scroll(event, window, cx)
                    });
                    if took.unwrap_or(false) {
                        cx.stop_propagation();
                    }
                });
            },
        )
        .absolute()
        .size_full()
    }

    pub(super) fn step_scroll_edge(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let glided = self.step_list_glide(window);
        let most = f32::from(self.list_scroll.max_offset().y).max(0.);
        let scrolled = (-f32::from(self.list_scroll.offset().y)).clamp(0., most);
        let height = f32::from(self.list_scroll.bounds().size.height);
        let rows_end = self.layout().into_values().fold(0., f32::max) + ROW_PITCH;
        let rows_end = rows_end + self.tiles_room() - self.fixed_head();
        let below = height > 0. && rows_end > scrolled + height + 0.5;
        let measured = (window.viewport_size(), self.pages_top(), self.list_bottom());
        if self.list_measured != measured {
            self.list_measured = measured;
            window.request_animation_frame();
        }
        for (edge, shown, name) in [
            (&mut self.top_edge, scrolled > 0.5, "edge"),
            (&mut self.foot_edge, below, "foot edge"),
        ] {
            match edge.step(shown) {
                Some(true) => window.request_animation_frame(),
                Some(false) => {
                    log!(
                        "browser: scroll {name} {}",
                        if shown { "shown" } else { "hidden" }
                    )
                }
                None => {}
            }
        }
        self.step_scroller(scrolled, glided, window, cx);
    }

    pub(super) fn scroll_edge_line(&self) -> Option<impl IntoElement + use<>> {
        let top = self.pages_top() + self.fixed_head() - 2.;
        Some(self.edge_line(self.top_edge.at())?.top(px(top)))
    }

    pub(super) fn foot_edge_line(&self) -> Option<impl IntoElement + use<>> {
        let line = self.edge_line(self.foot_edge.at())?;
        Some(line.bottom(px(self.list_bottom() - 2.)))
    }

    fn edge_line(&self, shown: f32) -> Option<gpui::Div> {
        (shown > 0.).then(|| {
            div()
                .absolute()
                .left_0()
                .w(px(self.width()))
                .h(px(1.))
                .bg(self.palette.faint(SCROLL_EDGE))
                .opacity(shown)
        })
    }
}

#[derive(Default)]
pub(super) struct EdgeLine {
    pub(super) shown: bool,
    fade: Option<(Instant, f32)>,
}

impl EdgeLine {
    fn at(&self) -> f32 {
        let to = if self.shown { 1. } else { 0. };
        self.fade.map_or(to, |(start, from)| {
            fade_at(from, to, start.elapsed().as_secs_f32(), SCROLL_EDGE_FADE)
        })
    }

    fn step(&mut self, shown: bool) -> Option<bool> {
        if shown != self.shown {
            self.fade = Some((Instant::now(), self.at()));
            self.shown = shown;
        }
        let (start, _) = self.fade?;
        let fading = start.elapsed().as_secs_f32() < SCROLL_EDGE_FADE;
        if !fading {
            self.fade = None;
        }
        Some(fading)
    }
}

fn beside(spaces: &[Space], form: Option<(u64, u64)>, space: u64, x: f32) -> Option<u64> {
    if let Some((_, from)) = form.filter(|&(form, _)| form == space) {
        let made_from = spaces.iter().any(|other| other.id == from);
        return (x > 0. && made_from).then_some(from);
    }
    let index = spaces.iter().position(|other| other.id == space)?;
    let index = if x > 0. {
        index.checked_sub(1)?
    } else {
        index + 1
    };
    spaces.get(index).map(|other| other.id)
}

fn nearest(
    spaces: &[Space],
    form: Option<(u64, u64)>,
    from: u64,
    x: f32,
    width: f32,
) -> Option<u64> {
    spaces.iter().find(|space| space.id == from)?;
    match (x / width).abs() >= 0.5 {
        true => beside(spaces, form, from, x).or(Some(from)),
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
        AppContext, Bounds, Context, Entity, Modifiers, Pixels, ScrollDelta, ScrollEvent,
        TestAppContext, TouchPhase, VisualTestContext, Window, point, px,
    };

    use super::{heading, nearest};
    use crate::shell::sidebar::mirrored;
    use crate::shell::{
        Folders, PLATE_INSET, SWIPE_TRACKING, Shell, SidebarRight, Space, SpaceForm,
        WindowButtonGeometry, recorder::Recorder,
    };
    use crate::text_input::TextInput;
    use crate::tokens::shell::library::COLUMN_WIDTH;

    fn spaces(ids: &[u64]) -> Vec<Space> {
        let space = |&id| Space {
            id,
            name: format!("Space {id}").into(),
            color: None,
            theme: None,
            transparency: None,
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
            placed: Vec::new(),
        };
        ids.iter().map(space).collect()
    }

    fn lands(from: u64, x: f32, velocity: f32) -> Option<u64> {
        let spaces = spaces(&[1, 2, 3, 4]);
        nearest(
            &spaces,
            Some((4, 1)),
            from,
            heading(x, velocity, 200.),
            200.,
        )
    }

    #[test]
    fn a_swipe_back_off_the_form_lands_where_it_was_made() {
        assert_eq!(lands(4, 120., 0.), Some(1));
        assert_eq!(lands(4, 20., 300.), Some(1));
        assert_eq!(lands(4, 60., 0.), Some(4));
        assert_eq!(lands(4, -30., -300.), Some(4));
        assert_eq!(lands(4, 120., -300.), Some(4));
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

    const OLDER_SDK: WindowButtonGeometry = WindowButtonGeometry {
        centres: [20., 40., 60.],
        y: 24.,
        diameter: 12.,
    };

    fn older_sdk_window(cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext) {
        let host = Rc::new(Recorder::default());
        host.window_buttons.set(Some(OLDER_SDK));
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
            shell.set_space(1, cx);
        });
        cx.run_until_parked();
        (shell, cx)
    }

    fn fingers_by_steps(
        shell: &mut Shell,
        way: f32,
        steps: usize,
        window: &mut Window,
        cx: &mut Context<Shell>,
        mut check: impl FnMut(&Shell),
    ) {
        let event = |touch_phase, x: f32| ScrollEvent {
            delta: ScrollDelta::Pixels(point(px(x), px(0.))),
            touch_phase,
            ..Default::default()
        };
        shell.scroll(&event(TouchPhase::Started, 0.), window, cx);
        for _ in 0..steps {
            let step = way / steps as f32 / SWIPE_TRACKING;
            shell.scroll(&event(TouchPhase::Moved, step), window, cx);
            check(shell);
        }
    }

    fn panel_copy(shell: &Shell) -> [Bounds<Pixels>; 3] {
        let left = px(shell.library_column_left());
        let moved = |frame: Bounds<Pixels>| Bounds {
            origin: frame.origin + point(left, px(0.)),
            ..frame
        };
        shell.window_button_frames().map(moved)
    }

    fn same(a: [Bounds<Pixels>; 3], b: [Bounds<Pixels>; 3], across: f32) -> bool {
        a.iter().zip(&b).all(|(a, b)| {
            let near = |a: Pixels, b: Pixels, by: f32| (f32::from(a) - f32::from(b)).abs() <= by;
            near(a.left(), b.left(), across) && a.top() == b.top() && a.size == b.size
        })
    }

    #[gpui::test]
    fn the_copies_of_the_windows_buttons_are_its_own_size_into_the_library(
        cx: &mut TestAppContext,
    ) {
        let (shell, cx) = older_sdk_window(cx);
        let own = OLDER_SDK.frames();
        shell.update_in(cx, |shell, window, cx| {
            assert!(
                shell.window_buttons_shown(),
                "the window's own aren't up at rest"
            );
            assert_eq!(
                shell.window_button_frames(),
                own,
                "the copies aren't the system's"
            );
            let (mut was_own, mut swapped, mut receded) = (true, false, false);
            let way = 1.2 * shell.library_width();
            fingers_by_steps(shell, way, 600, window, cx, |shell| {
                let own_up = shell.window_buttons_shown();
                let (panel, sidebar) = (shell.library_buttons(), shell.sidebar_buttons());
                assert!(own_up != panel, "drawn twice or not at all");
                if panel {
                    let copy = panel_copy(shell);
                    assert!(
                        copy.iter().all(|frame| frame.size == own[0].size),
                        "{copy:?}"
                    );
                }
                if sidebar && was_own {
                    assert!(
                        shell.sidebar_scale() > 0.999,
                        "at {}",
                        shell.sidebar_scale()
                    );
                    receded = true;
                }
                if own_up && !was_own {
                    assert!(
                        same(panel_copy(shell), own, 0.5),
                        "swapped off the window's own"
                    );
                    swapped = true;
                }
                was_own = own_up;
            });
            assert!(receded && swapped, "the swipe didn't swap both ways");
        });
    }

    #[gpui::test]
    fn on_the_right_the_library_follows_the_space_pages_in_from_the_page_side(
        cx: &mut TestAppContext,
    ) {
        let (shell, cx) = older_sdk_window(cx);
        cx.update(|_, cx| {
            cx.set_global(SidebarRight(true));
            cx.refresh_windows();
        });
        cx.run_until_parked();
        shell.update_in(cx, |shell, window, cx| {
            assert!(shell.right(), "the sidebar isn't on the right");
            let across = shell.viewport.width;
            let own = OLDER_SDK
                .frames()
                .map(|frame| mirrored(true, across, frame));
            let (mut went, mut swapped) = (0., false);
            let way = 1.2 * shell.library_width();
            fingers_by_steps(shell, way, 600, window, cx, |shell| {
                let shift = shell.sidebar_shift();
                assert!(
                    shift >= went,
                    "the sidebar went left as the fingers went right"
                );
                went = shift;
                let library_right = shell.library_x() + shell.library_width();
                let sidebar_left = shell.column_x() + shift;
                assert!(
                    (library_right - sidebar_left).abs() < 0.01,
                    "the Library's edge at {library_right}, the sidebar's at {sidebar_left}"
                );
                let (card, _) = shell.card_frames(shell.viewport);
                let card_right = f32::from(card.right());
                assert!(
                    (shell.library_shown_from() - card_right).abs() < 0.01,
                    "shown from {}, the card's edge at {card_right}",
                    shell.library_shown_from()
                );
                if shell.window_buttons_shown() && !swapped {
                    let copy = panel_copy_right(shell);
                    assert!(
                        same(copy, own, 0.5),
                        "swapped off the window's own: {copy:?}"
                    );
                    swapped = true;
                }
            });
            assert!(swapped, "the window's own never came up");
            let (library, card) = (shell.library_x(), shell.card_frames(shell.viewport).0);
            let rest = f32::from(across) - shell.library_width();
            assert_eq!(library, rest);
            assert_eq!(f32::from(card.right()), rest);
            assert_eq!(shell.sidebar_shift(), shell.card_left());
        });
    }

    fn panel_copy_right(shell: &Shell) -> [Bounds<Pixels>; 3] {
        let column = shell.library_x() + shell.library_width() - COLUMN_WIDTH;
        shell.window_button_frames().map(|frame| {
            let frame = mirrored(true, px(COLUMN_WIDTH), frame);
            Bounds {
                origin: frame.origin + point(px(column), px(0.)),
                ..frame
            }
        })
    }

    #[gpui::test]
    fn the_copies_of_the_windows_buttons_are_its_own_size_out_of_the_library(
        cx: &mut TestAppContext,
    ) {
        let (shell, cx) = older_sdk_window(cx);
        let own = OLDER_SDK.frames();
        shell.update(cx, |shell, cx| {
            shell.set_library(true, cx);
            shell.library_motion = None;
            shell.sidebar_fade = None;
        });
        cx.run_until_parked();
        shell.update_in(cx, |shell, window, cx| {
            assert!(
                shell.window_buttons_shown(),
                "the window's own aren't up over the Library"
            );
            let mut swapped = false;
            let (way, steps) = (-shell.library_width(), 600);
            let step = shell.library_width() / steps as f32;
            fingers_by_steps(shell, way, steps, window, cx, |shell| {
                if shell.library_buttons() {
                    let copy = panel_copy(shell);
                    assert!(
                        copy.iter().all(|frame| frame.size == own[0].size),
                        "{copy:?}"
                    );
                    if !swapped {
                        assert!(same(copy, own, step + 0.5), "swapped off the window's own");
                        swapped = true;
                    }
                }
            });
            assert!(swapped, "the window's own never went");
        });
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
    fn the_library_fades_in_over_the_sidebar_both_ways(cx: &mut TestAppContext) {
        let (shell, _, cx) = three_spaces(cx, 1);
        let crossing = |shell: &Shell, now: Instant| {
            let sidebar = shell.sidebar_opacity_at(now);
            let library = Shell::library_opacity(sidebar);
            sidebar > 0. && sidebar < 1. && (sidebar + library - 1.).abs() < 1e-6
        };
        shell.update_in(cx, |shell, window, cx| {
            fingers(shell, 0.2 * shell.library_width(), false, window, cx);
            assert!(
                crossing(shell, Instant::now()),
                "fingers: the sidebar {}",
                shell.sidebar_opacity()
            );
            fingers(shell, 0.9 * shell.library_width(), true, window, cx);
            assert!(shell.library_open, "the swipe left the Library closed");
            shell.library_motion = None;
            shell.sidebar_fade = None;
            shell.set_library(false, cx);
            let start = Instant::now();
            shell.sidebar_fade = shell.sidebar_fade.map(|(from, _)| (from, start));
            let halfway = start + Duration::from_millis(145);
            assert!(
                crossing(shell, halfway),
                "a click: the sidebar {}",
                shell.sidebar_opacity_at(halfway)
            );
        });
    }

    #[gpui::test]
    fn under_reduce_motion_the_library_comes_and_goes_at_once_and_the_sidebar_fades(
        cx: &mut TestAppContext,
    ) {
        let (shell, _, cx) = three_spaces(cx, 1);
        shell.update(cx, |shell, cx| {
            shell.set_library(true, cx);
            assert!(
                shell.library_out() < 0.5,
                "the Library pushed out at once with motion on"
            );
            shell.close_library_now();
            cx.set_reduce_motion(true);
            shell.set_library(true, cx);
            assert_eq!((shell.library_out(), shell.sidebar_scale()), (1., 1.));
            shell.sidebar_fade = shell
                .sidebar_fade
                .map(|(from, start)| (from, start - Duration::from_secs(1)));
            cx.notify();
        });
        cx.run_until_parked();
        shell.update(cx, |shell, cx| {
            shell.set_library(false, cx);
            assert_eq!((shell.library_out(), shell.sidebar_scale()), (0., 1.));
            assert!(
                shell.sidebar_opacity() < 1.,
                "the sidebar came back without its fade"
            );
            cx.notify();
        });
        cx.run_until_parked();
        shell.read_with(cx, |shell, _| {
            assert!(
                shell.sidebar_fade.is_some(),
                "the sidebar's fade ended with the card's motion"
            );
        });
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

    #[gpui::test]
    fn the_url_field_and_favorites_come_back_with_the_rows_off_the_form(cx: &mut TestAppContext) {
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
            shell.set_spaces((1..=4).map(space).collect(), cx);
            shell.set_space(4, cx);
            let name = cx.new(|cx| TextInput::new("Space name", cx));
            shell.form = Some(SpaceForm {
                space: 4,
                from: 3,
                name,
                tab: None,
            });
            shell.set_favorites(vec![(10, 1)], cx);
        });
        cx.run_until_parked();
        let rest = shell.read_with(cx, |shell, _| shell.drawn_tiles()[&10]);
        let tile = |shell: &Shell| shell.tip_frames.borrow().get(&10).copied();
        assert!(
            shell.read_with(cx, |shell, _| tile(shell).is_none()),
            "the form left a tile up"
        );

        shell.update_in(cx, |shell, window, cx| {
            let way = 0.7 * shell.width();
            fingers(shell, way, false, window, cx);
        });
        cx.run_until_parked();
        let (tile_at, page) = shell.read_with(cx, |shell, _| {
            let page = shell.pages().into_iter().find(|&(space, _)| space == 3);
            (tile(shell), page.expect("no page of the Space beside").1)
        });
        assert!(page < 0., "the Space's page isn't coming in from the left");
        let tile_at = tile_at.expect("no tile while the form pages back");
        let centre = rest[0] + rest[2] / 2. + page;
        let at = f32::from(tile_at.center().x);
        assert!((at - centre).abs() < 0.5, "the tile isn't with the rows");
        cx.simulate_click(point(px(100.), px(64.)), Modifiers::none());
        assert!(
            cx.update(|window, cx| shell.read(cx).field_asked(window, cx)),
            "the URL field wasn't drawn"
        );

        shell.update_in(cx, |shell, window, cx| {
            let way = 0.7 * shell.width();
            fingers(shell, way, true, window, cx);
            shell.tip_frames.borrow_mut().clear();
            assert!(
                shell.form_going.is_some(),
                "the swipe didn't cancel the form"
            );
            cx.notify();
        });
        cx.run_until_parked();
        let tile_at = shell.read_with(cx, |shell, _| tile(shell));
        let tile_at = tile_at.expect("no tile while the cancelled form goes out");
        let at = f32::from(tile_at.center().x);
        assert!(at < rest[0] + rest[2] / 2., "the tile isn't coming in");
    }

    #[gpui::test]
    fn the_url_field_and_favorites_page_with_their_space(cx: &mut TestAppContext) {
        let host = Rc::new(Recorder::default());
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(host.clone(), cx));
        shell.update(cx, |shell, cx| {
            let space = |id: u64| {
                (
                    id,
                    format!("Space {id}").into(),
                    None,
                    id,
                    "".into(),
                    "".into(),
                    "".into(),
                )
            };
            shell.set_spaces(vec![space(1), space(2)], cx);
            shell.set_space(1, cx);
            shell.set_favorites(vec![(10, 1), (20, 2)], cx);
        });
        cx.run_until_parked();
        let rest = shell.read_with(cx, |shell, _| shell.drawn_tiles()[&10][0]);
        let favorite = |space: u64| space * 10;
        type Drawn = Vec<((f32, f32), Option<f32>, Option<f32>)>;
        let frame = |shell: &Entity<Shell>, cx: &mut VisualTestContext| -> (usize, Drawn) {
            let before = shell.update(cx, |shell, cx| {
                shell.tip_frames.borrow_mut().clear();
                shell.beside_frames.borrow_mut().clear();
                cx.notify();
                shell.pages()
            });
            cx.run_until_parked();
            shell.read_with(cx, |shell, _| {
                let left = |frame: Option<&Bounds<Pixels>>| frame.map(|f| f32::from(f.left()));
                let drawn = before
                    .iter()
                    .zip(shell.pages())
                    .map(|(&(space, x), (_, after))| {
                        let xs = (x.min(after), x.max(after));
                        if space == shell.space {
                            (
                                xs,
                                left(shell.tip_frames.borrow().get(&favorite(space))),
                                None,
                            )
                        } else {
                            let frames = shell.beside_frames.borrow();
                            (xs, left(frames.get(&favorite(space))), left(frames.get(&0)))
                        }
                    });
                (before.len(), drawn.collect())
            })
        };
        let at_page = |drawn: Drawn| {
            let near = |at: f32, (low, high): (f32, f32)| at > low - 0.5 && at < high + 0.5;
            for (xs, tile, field) in drawn {
                let tile = tile.expect("a page drew no tile");
                assert!(
                    near(tile - rest, xs),
                    "a tile at {tile} isn't with its page at {xs:?}"
                );
                if let Some(field) = field {
                    assert!(
                        near(field - PLATE_INSET, xs),
                        "the field beside isn't at {xs:?}"
                    );
                }
            }
        };

        let width = shell.read_with(cx, |shell, _| shell.width());
        let move_by = |shell: &Entity<Shell>, cx: &mut VisualTestContext, phase, way: f32| {
            let event = ScrollEvent {
                delta: ScrollDelta::Pixels(point(px(way / SWIPE_TRACKING), px(0.))),
                touch_phase: phase,
                ..Default::default()
            };
            shell.update_in(cx, |shell, window, cx| shell.scroll(&event, window, cx));
        };
        move_by(&shell, cx, TouchPhase::Started, 0.);
        for _ in 0..8 {
            move_by(&shell, cx, TouchPhase::Moved, -0.1 * width);
            let (pages, drawn) = frame(&shell, cx);
            assert_eq!(pages, 2, "the second Space's page isn't coming in");
            at_page(drawn);
        }
        let x = shell.read_with(cx, |shell, _| shell.top_offset());
        cx.simulate_click(point(px((x + width) / 2.), px(64.)), Modifiers::none());
        assert!(
            cx.update(|window, cx| shell.read(cx).field_asked(window, cx)),
            "the URL field isn't with its page"
        );
        move_by(&shell, cx, TouchPhase::Ended, 0.);
        cx.run_until_parked();

        shell.update(cx, |shell, cx| {
            if let Some(settle) = &mut shell.settle {
                settle.start -= Duration::from_secs(1);
            }
            shell.set_space(2, cx);
            shell.set_space(1, cx);
        });
        let mut frames = 0;
        while shell.read_with(cx, |shell, _| shell.settle.is_some()) {
            let (pages, drawn) = frame(&shell, cx);
            if pages == 2 {
                frames += 1;
                at_page(drawn);
            }
            shell.update(cx, |shell, _| {
                if let Some(settle) = &mut shell.settle {
                    settle.start -= Duration::from_millis(16);
                }
            });
        }
        assert!(
            frames > 5,
            "the slide drew {frames} frames with a page beside"
        );

        shell.update(cx, |shell, cx| shell.set_space(2, cx));
        shell.update(cx, |shell, _| {
            if let Some(settle) = &mut shell.settle {
                settle.start -= Duration::from_secs(1);
            }
        });
        move_by(&shell, cx, TouchPhase::Started, 0.);
        move_by(&shell, cx, TouchPhase::Moved, -0.5 * width);
        let (pages, drawn) = frame(&shell, cx);
        assert_eq!(pages, 1, "a page came in past the last Space");
        assert!(
            drawn[0].0.1 < 0.,
            "the last Space's page didn't rubber-band"
        );
        let tile = drawn[0].1.expect("no tile past the last Space");
        assert!(
            (tile - rest).abs() < 0.5,
            "the favorites left their place past the last Space"
        );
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

    #[gpui::test]
    fn voiceover_hears_when_letting_go_makes_a_space(cx: &mut TestAppContext) {
        use gpui::accesskit::{Live, Role};
        let (shell, _, cx) = three_spaces(cx, 3);
        cx.simulate_a11y_activation();
        let circle = |cx: &mut VisualTestContext| {
            cx.run_until_parked();
            let tree = cx.a11y_tree().expect("GPUI built a tree");
            let found = tree
                .nodes
                .into_iter()
                .find(|(_, node)| node.role() == Role::Status && node.label() == Some("New Space"));
            found.map(|(_, node)| (node.value().map(str::to_owned), node.live()))
        };
        assert_eq!(circle(cx), None, "a circle before the fingers");
        shell.update_in(cx, |shell, window, cx| {
            fingers(shell, -8., false, window, cx)
        });
        let pulling = Some((
            Some("Pull further to make one".to_owned()),
            Some(Live::Polite),
        ));
        assert_eq!(circle(cx), pulling);
        shell.update_in(cx, |shell, window, cx| {
            let on = -2. * shell.width() / SWIPE_TRACKING;
            let moved = ScrollEvent {
                delta: ScrollDelta::Pixels(point(px(on), px(0.))),
                touch_phase: TouchPhase::Moved,
                ..Default::default()
            };
            shell.scroll(&moved, window, cx);
        });
        let ready = Some((Some("Let go to make it".to_owned()), Some(Live::Polite)));
        assert_eq!(circle(cx), ready);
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
