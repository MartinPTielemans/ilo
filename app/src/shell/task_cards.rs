mod card;
mod glyph;
mod motion;
#[cfg(test)]
pub(super) mod tests;

pub(in crate::shell) use card::from_mark;
#[cfg(test)]
pub(in crate::shell) use card::{KNOTS, LINES};
use std::cell::{Cell, RefCell};
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Duration;
use std::time::Instant;

use gpui::{
    AnyElement, Bounds, Context, Hsla, Pixels, Role, SharedString, Window, accesskit::Live, canvas,
    div, point, prelude::*, px,
};

use super::page_ends::StripStop;
use super::{
    Curve as RowCurve, Edit, FAVICON_X, HOVERED, PLATE_HEIGHT, PLATE_INSET, PLATE_RADIUS,
    ROW_HEIGHT, Shell, Slot, TITLE, TITLE_END_INSET, TITLE_GAP, What, title,
};
use crate::agents::runner::Cli;
use crate::agents::sign_in::Offer;
use crate::agents::task::{Card, Dot, NEEDS_YOU, TaskAction, Word};
use crate::needs_you::Told;
use crate::palette::FIELD_PLATE as URL_FIELD;
use crate::tokens::shell::task::motion::{
    CONTENT, CROSSFADE, FADE, FOLD, GHOST, GHOST_CONTENT, GHOST_DELAY, GHOST_LAND, GHOST_STAGGER,
};
use crate::tokens::shell::task::{GHOST_RADIUS, GLYPH, STOPPED};
use crate::tokens::shell::task_card::{LINE, NEEDS_LINE};
use glyph::{Look, State};
use motion::{Curve, Ease};

#[cfg(not(test))]
fn clock() -> Instant {
    Instant::now()
}

#[cfg(test)]
thread_local! {
    static CLOCK: Cell<Option<Instant>> = const { Cell::new(None) };
}

#[cfg(test)]
fn clock() -> Instant {
    CLOCK.with(Cell::get).unwrap_or_else(Instant::now)
}

#[cfg(test)]
fn set_clock(at: Instant) {
    CLOCK.with(|clock| clock.set(Some(at)));
}

pub(super) fn number(agent: &str) -> u64 {
    (agent.strip_prefix("task-"))
        .or_else(|| agent.strip_prefix("session-"))
        .and_then(|n| n.parse().ok())
        .unwrap_or(0)
}

fn seconds(seconds: f32) -> Duration {
    Duration::from_secs_f32(seconds.max(0.))
}

const SLOT: u64 = u64::MAX - 1;

const OPENING_WAIT: Duration = Duration::from_secs(3);

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Chip {
    Retry,
    Assistant(Cli, Offer),
}

impl Chip {
    pub(super) fn label(self) -> SharedString {
        match self {
            Chip::Retry => "Retry".into(),
            Chip::Assistant(cli, offer) => offer.label(cli).unwrap_or_default().into(),
        }
    }
}

fn chip(card: &Card) -> Option<Chip> {
    (card.fix.map(|(cli, offer)| Chip::Assistant(cli, offer))).or(card.retry.then_some(Chip::Retry))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PageMark {
    pub word: PageWord,
    pub outline: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum PageWord {
    Working,
    Done,
    NeedsYou,
    Paused,
    Stopped,
}

impl PageWord {
    pub(super) fn label(self) -> &'static str {
        match self {
            PageWord::Working => "Working",
            PageWord::Done => "",
            PageWord::NeedsYou => NEEDS_YOU,
            PageWord::Paused => crate::agents::task::PAUSED,
            PageWord::Stopped => "Stopped",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Form {
    Working,
    Waits,
    Unseen,
    Rest,
}

impl Form {
    fn of(card: &Card, unseen: bool) -> Self {
        match (card.dot, unseen) {
            (Dot::Working, _) => Form::Working,
            (Dot::Waiting, _) => Form::Waits,
            (Dot::Done | Dot::Ended, true) => Form::Unseen,
            (Dot::Done | Dot::Ended, false) => Form::Rest,
        }
    }
}

fn room(form: Form) -> f32 {
    match form {
        Form::Waits => LINE + NEEDS_LINE,
        _ => LINE,
    }
}

fn slot_room() -> f32 {
    LINE
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Placed {
    pub(super) agent: SharedString,
    pub(super) n: u64,
    pub(super) above: Option<u64>,
    pub(super) lead: Option<u8>,
    pub(super) form: Form,
    pub(super) room: f32,
}

pub(super) fn blocks(placed: &[Placed], today: &[u64]) -> Vec<(usize, u64, f32)> {
    let at = |card: &Placed| match card.lead {
        Some(_) => 0,
        None => (card.above)
            .and_then(|tab| today.iter().position(|&each| each == tab))
            .unwrap_or(today.len()),
    };
    let mut blocks: Vec<_> = placed
        .iter()
        .map(|card| {
            let at = at(card);
            (
                (at, card.lead.map_or(1, |_| 0), card.lead, Reverse(card.n)),
                (at, card.n, card.room),
            )
        })
        .collect();
    blocks.sort_by_key(|(key, _)| *key);
    blocks.into_iter().map(|(_, block)| block).collect()
}

pub(super) fn stand_again(placed: &mut [Placed], was: &[u64], today: &[u64]) {
    let stayed = kept_order(was, today);
    for card in placed.iter_mut() {
        let Some(tab) = card.above.filter(|tab| !stayed.contains(tab)) else {
            continue;
        };
        let after = was.iter().skip_while(|&&each| each != tab).skip(1);
        card.above = after.copied().find(|each| stayed.contains(each));
    }
}

fn kept_order(was: &[u64], today: &[u64]) -> Vec<u64> {
    let at: Vec<(u64, usize)> = (was.iter())
        .filter_map(|tab| Some((*tab, today.iter().position(|each| each == tab)?)))
        .collect();
    let mut ends: Vec<usize> = Vec::new();
    let mut back: Vec<Option<usize>> = vec![None; at.len()];
    for (index, &(_, place)) in at.iter().enumerate() {
        let k = ends.partition_point(|&end| at[end].1 < place);
        back[index] = k.checked_sub(1).map(|before| ends[before]);
        match ends.get_mut(k) {
            Some(end) => *end = index,
            None => ends.push(index),
        }
    }
    let mut run = Vec::with_capacity(ends.len());
    let mut next = ends.last().copied();
    while let Some(index) = next {
        run.push(at[index].0);
        next = back[index];
    }
    run.reverse();
    run
}

pub(super) fn lists_in(card: &Card, space: u64, homes: &[u64]) -> bool {
    homes.contains(&card.home) && (card.home == space || card.dot == Dot::Waiting)
}

struct Ghost {
    tab: u64,
    from: Bounds<Pixels>,
    start: Instant,
}

struct Opening {
    tabs: Vec<u64>,
    from: Bounds<Pixels>,
    at: Instant,
}

pub(super) struct TaskList {
    slot: bool,
    fill: Ease,
    content: Ease,
    unseen: HashSet<SharedString>,
    seen_at: HashMap<SharedString, Instant>,
    ageing: Option<gpui::Task<()>>,
    going: Option<(SharedString, bool)>,
    moved: Option<(Instant, f32)>,
    coming: HashMap<SharedString, Ease>,
    primed: bool,
    still: bool,
    ghosts: Vec<Ghost>,
    opening: Option<Opening>,
    plates_drawn: Rc<RefCell<HashMap<u64, Bounds<Pixels>>>>,
    rested: Rc<RefCell<HashMap<String, Bounds<Pixels>>>>,
    pub(super) strip_open: Rc<Cell<Option<Bounds<Pixels>>>>,
    epoch: Instant,
    knots: RefCell<HashMap<SharedString, super::knot::Timed>>,
    hovered: Option<u64>,
    stood: HashMap<SharedString, Vec<(u64, Option<u64>)>>,
}

impl Default for TaskList {
    fn default() -> Self {
        Self {
            slot: false,
            fill: Ease::rest(0.),
            content: Ease::rest(0.),
            unseen: HashSet::new(),
            seen_at: HashMap::new(),
            ageing: None,
            going: None,
            moved: None,
            coming: HashMap::new(),
            primed: false,
            still: false,
            ghosts: Vec::new(),
            opening: None,
            plates_drawn: Rc::default(),
            rested: Rc::default(),
            strip_open: Rc::default(),
            epoch: clock(),
            knots: RefCell::default(),
            hovered: None,
            stood: HashMap::new(),
        }
    }
}

impl Shell {
    pub(super) fn task_announcer(&self) -> Option<impl IntoElement + use<>> {
        let (telling, said) = self.task_told.clone().filter(|_| self.a11y)?;
        Some(
            div()
                .id(("task-told", telling))
                .absolute()
                .size_0()
                .role(Role::Status)
                .aria_label(said.clone())
                .aria_value(said)
                .a11y_synthetic_children(|builder| builder.parent_node().set_live(Live::Polite)),
        )
    }

    pub fn set_task_cards(&mut self, mut cards: Vec<Card>, cx: &mut Context<Self>) {
        if self.one_space() {
            cards.clear();
        }
        if cards == self.task_cards {
            return;
        }
        let (mut told, mut answered) = (None, false);
        let read = self.a11y && self.window_main;
        let drawn = (read.then(|| self.talk_agent()).flatten())
            .filter(|_| self.watched_task_page().is_none());
        let now = self.clock.now();
        let shown = self.talk_agent();
        let list = &mut self.task_list;
        for card in &cards {
            let was = self.task_cards.iter().find(|old| old.agent == card.agent);
            if was.is_none_or(|was| was.dot != card.dot)
                && let Some((came, false)) = crate::needs_you::came(&card.agent, cx)
            {
                let how = match (read, drawn.as_ref() == Some(&card.agent)) {
                    (false, _) if !self.a11y => "not told, no screen reader",
                    (false, _) => "not told, the user isn't in the window",
                    (true, true) => {
                        answered |= came == Told::Done && card.replies;
                        "told by its conversation"
                    }
                    (true, false) => {
                        told = Some(crate::needs_you::said(card, came));
                        "told"
                    }
                };
                log!("browser: task {} {:?} {how}", card.agent, came);
            }
            if was.is_none_or(|was| (&was.status, was.dot) != (&card.status, card.dot)) {
                log!(
                    "browser: task card {} {:?} {}",
                    card.agent,
                    card.dot,
                    card.status
                );
            }
            if was.is_none_or(|was| (&was.title, was.unnamed) != (&card.title, card.unnamed)) {
                let title = if card.unnamed { "" } else { &*card.title };
                log!("browser: task card {} titled {}", card.agent, title);
            }
            let ended = |dot: Dot| matches!(dot, Dot::Done | Dot::Ended);
            match (was.map(|was| ended(was.dot)), ended(card.dot)) {
                (Some(false), true) if shown.as_ref() != Some(&card.agent) => {
                    list.unseen.insert(card.agent.clone());
                }
                (Some(false) | None, true) => {
                    list.seen_at.insert(card.agent.clone(), now);
                }
                (_, false) => {
                    list.unseen.remove(&card.agent);
                    list.seen_at.remove(&card.agent);
                }
                (Some(true), true) => {}
            }
        }
        let kept = |agent: &SharedString| cards.iter().any(|card| &card.agent == agent);
        list.unseen.retain(|agent| kept(agent));
        list.seen_at.retain(|agent, _| kept(agent));
        list.coming.retain(|agent, _| kept(agent));
        self.drafts.retain(|agent, _| kept(agent));
        let was: Vec<SharedString> = (self.task_cards.iter())
            .map(|card| card.agent.clone())
            .collect();
        let fresh = |card: &&Card| !was.contains(&card.agent);
        let ran = list.slot && list.fill.end() > 0.;
        let took = ran
            .then(|| {
                cards
                    .iter()
                    .filter(fresh)
                    .max_by_key(|card| number(&card.agent))
            })
            .flatten()
            .map(|card| card.agent.clone());
        if took.is_some() {
            list.slot = false;
        }
        if list.primed {
            let still = crate::motion::still(cx);
            let (length, curve) = match still {
                true => (CROSSFADE, Curve::Linear),
                false => (FADE, Curve::Ease),
            };
            let at = clock();
            for card in cards.iter().filter(fresh) {
                if Some(&card.agent) != took.as_ref() {
                    let mut ease = Ease::rest(0.);
                    ease.go(1., at, length, 0., curve);
                    list.coming.insert(card.agent.clone(), ease);
                }
            }
        }
        let before = std::mem::replace(&mut self.task_cards, cards);
        self.note_waiting();
        self.keep_plates(&before);
        self.area_takes_space();
        if let Some(said) = told {
            let telling = self
                .task_told
                .as_ref()
                .map_or(0, |(telling, _)| telling + 1);
            self.task_told = Some((telling, said.into()));
        }
        if answered {
            self.talk_answered(cx);
        }
        if let Some(agent) = self.talk_agent()
            && !self.task_cards.iter().any(|card| card.agent == agent)
        {
            self.close_task(cx);
        }
        self.place_cards(cx);
        self.age_cards(cx);
        if let Some(agent) = self.show_restored.take()
            && self.task_cards.iter().any(|card| card.agent == agent)
        {
            self.show_task(agent, cx);
        }
        self.show_started_task(Some(was.as_slice()), cx);
        cx.notify();
    }

    pub fn set_ask_slot(&mut self, shown: bool, cx: &mut Context<Self>) {
        if shown == self.task_list.slot {
            return;
        }
        log!("browser: ask slot {}", shown as u8);
        self.task_list.slot = shown;
        if shown {
            self.task_list.fill = Ease::rest(0.);
            self.task_list.content = Ease::rest(0.);
        }
        self.place_cards(cx);
        cx.notify();
    }

    pub(super) fn reshape_cards(&mut self, cx: &mut Context<Self>) {
        self.place_cards(cx);
    }

    pub(super) fn restore_cards(&mut self, cx: &mut Context<Self>) {
        let primed = std::mem::replace(&mut self.task_list.primed, false);
        self.place_cards(cx);
        self.task_list.primed = primed;
    }

    pub(super) fn place_cards(&mut self, cx: &mut Context<Self>) {
        if let Some(agent) = self.talk_agent() {
            self.task_list.unseen.remove(&agent);
        }
        let before = self.layout();
        let waited: HashMap<SharedString, bool> = (self.shown_space().into_iter())
            .flat_map(|space| &space.placed)
            .map(|placed| (placed.agent.clone(), placed.form == Form::Waits))
            .collect();
        let homes: Vec<u64> = self.spaces.iter().map(|space| space.id).collect();
        let regular = !self.one_space();
        let shown = self.space;
        let list = &self.task_list;
        for space in &mut self.spaces {
            let listed: Vec<&Card> = (self.task_cards.iter())
                .filter(|card| regular && lists_in(card, space.id, &homes))
                .collect();
            let top = space.today.first().copied();
            let mut placed: Vec<Placed> = listed
                .into_iter()
                .map(|card| {
                    let form = Form::of(card, list.unseen.contains(&card.agent));
                    let away = card.home != space.id;
                    let stood = (space.placed.iter()).find(|was| was.agent == card.agent);
                    let back = (list.stood.get(&card.agent).into_iter().flatten())
                        .find(|(id, _)| *id == space.id)
                        .map(|(_, above)| *above)
                        .filter(|above| above.is_none_or(|tab| space.today.contains(&tab)));
                    Placed {
                        agent: card.agent.clone(),
                        n: number(&card.agent),
                        above: stood.map_or(back.unwrap_or(top), |was| was.above),
                        lead: away.then_some(0),
                        form,
                        room: room(form),
                    }
                })
                .collect();
            if list.slot && space.id == shown {
                placed.push(Placed {
                    agent: SharedString::default(),
                    n: SLOT,
                    above: None,
                    lead: Some(1),
                    form: Form::Working,
                    room: slot_room(),
                });
            }
            space.placed = placed;
        }
        if self.task_list.primed && self.layout() != before {
            let resized = (self.shown_space().into_iter())
                .flat_map(|space| &space.placed)
                .filter(|placed| {
                    let waits = placed.form == Form::Waits;
                    waited.get(&placed.agent).is_some_and(|&was| was != waits)
                })
                .filter_map(|placed| before.get(&Slot::Task(placed.n)))
                .map(|top| top + LINE)
                .reduce(f32::min);
            if let Some(from) = resized {
                self.task_list.moved = Some((clock(), from));
            }
            self.move_rows(before, RowCurve::Slide, cx);
        }
    }

    pub(super) fn moved_under_rest(&self, y: f32) -> bool {
        self.task_list.moved.is_some_and(|(at, from)| {
            y >= from && clock().saturating_duration_since(at) < crate::agents::tier::PROTECT
        })
    }

    pub(super) fn forget_moved(&mut self) {
        self.task_list.moved = None;
    }

    fn age_cards(&mut self, cx: &mut Context<Self>) {
        let now = self.clock.now();
        let shown = self.talk_agent();
        let mut due = Vec::new();
        let mut next: Option<Instant> = None;
        for card in &self.task_cards {
            let list = &self.task_list;
            if !card.finished()
                || list.unseen.contains(&card.agent)
                || shown.as_ref() == Some(&card.agent)
            {
                continue;
            }
            let Some(&seen) = list.seen_at.get(&card.agent) else {
                continue;
            };
            let home = (self.spaces.iter()).find(|space| space.id == card.home);
            let Some(after) = (home.and_then(|space| self.browser.archive_after(space.id)))
                .map(|(after, _)| after)
                .filter(|after| *after >= 0.)
            else {
                continue;
            };
            let at = seen + Duration::from_secs_f64(after);
            match at <= now {
                true => due.push(card.agent.clone()),
                false => next = Some(next.map_or(at, |next| next.min(at))),
            }
        }
        for agent in due {
            log!("browser: task {agent} aged into the archive");
            self.task_list.seen_at.remove(&agent);
            self.browser.task(agent, TaskAction::Dismiss, cx);
        }
        self.task_list.ageing = next.map(|at| {
            let wait = at.saturating_duration_since(now);
            cx.spawn(async move |shell, cx| {
                cx.background_executor().timer(wait).await;
                shell.update(cx, |shell, cx| shell.age_cards(cx)).ok();
            })
        });
    }

    pub(super) fn card_space_shown(&mut self, cx: &mut Context<Self>) {
        if self.task_list.slot {
            self.place_cards(cx);
        }
        let Some((agent, page)) = self.task_list.going.take() else {
            return;
        };
        let Some(card) = (self.task_cards.iter()).find(|card| card.agent == agent) else {
            return;
        };
        if card.home != self.space {
            return;
        }
        if page {
            if card.dot == Dot::Waiting {
                self.show_waiting_page(agent, cx);
            }
        } else if self.talk_agent() != Some(agent.clone()) {
            self.show_task(agent, cx);
        }
    }

    fn glyph_inks(&self) -> glyph::Inks {
        glyph::Inks {
            title: self.palette.text(TITLE),
            stopped: Hsla::from(self.palette.ink).opacity(STOPPED),
        }
    }

    pub(super) fn status_mark(&self, dot: Dot) -> AnyElement {
        if let Some(mark) = glyph::at_rest(State::from(dot)) {
            return div()
                .flex_none()
                .size(px(GLYPH))
                .flex()
                .items_center()
                .justify_center()
                .child(self.mark_canvas(mark))
                .into_any_element();
        }
        let look = Look::of(State::from(dot));
        let inks = self.glyph_inks();
        canvas(
            |_, _, _| {},
            move |bounds, _, window, _| glyph::paint(look, bounds, inks, false, window),
        )
        .size(px(GLYPH))
        .into_any_element()
    }

    pub(super) fn task_glyph(&self, dot: Dot) -> AnyElement {
        div()
            .flex_none()
            .size(px(GLYPH))
            .flex()
            .items_center()
            .justify_center()
            .child(self.card_mark(dot))
            .into_any_element()
    }

    fn card_agent(&self, n: u64) -> Option<SharedString> {
        (self.task_cards.iter())
            .find(|card| number(&card.agent) == n)
            .map(|card| card.agent.clone())
    }

    fn shown_placed(&self) -> Vec<&Placed> {
        let Some(space) = self.shown_space() else {
            return Vec::new();
        };
        let (_, today) = space.rows();
        let order = blocks(&space.placed, &today);
        let by_n = |n: u64| space.placed.iter().find(|card| card.n == n);
        order.into_iter().filter_map(|(_, n, _)| by_n(n)).collect()
    }

    pub(super) fn card_listed(&self, agent: &SharedString) -> bool {
        self.list_drawn() && self.shown_placed().iter().any(|card| &card.agent == agent)
    }

    fn list_drawn(&self) -> bool {
        !self.page_fullscreen
            && !self.sidebar_hidden
            && self.sidebar_motion.is_none()
            && self.library.is_none()
    }

    pub(super) fn shown_card(&self) -> Option<StripStop> {
        let agent = self.talk_agent()?;
        self.card_listed(&agent)
            .then(|| StripStop::Header(number(&agent)))
    }

    pub(super) fn card_stops(&self) -> Vec<(StripStop, f32)> {
        if !self.list_drawn() {
            return Vec::new();
        }
        let layout = self.layout();
        let mut stops = Vec::new();
        for placed in self.shown_placed() {
            if !(self.task_cards.iter()).any(|card| card.agent == placed.agent) {
                continue;
            }
            let top = layout
                .get(&Slot::Task(placed.n))
                .copied()
                .unwrap_or_default();
            stops.push((StripStop::Header(placed.n), top));
        }
        stops
    }

    pub(super) fn key_card_show(&mut self, stop: StripStop, cx: &mut Context<Self>) {
        match stop {
            StripStop::Header(n) => {
                if let Some(agent) = self.card_agent(n) {
                    self.leave_strip("header", cx);
                    log!("browser: command show-task via strip keys");
                    self.show_line(agent, cx);
                }
            }
            _ => {}
        }
    }

    fn show_group(&mut self, agent: SharedString, cx: &mut Context<Self>) {
        let home = (self.task_cards.iter())
            .find(|card| card.agent == agent)
            .map(|card| card.home);
        if let Some(home) = home.filter(|&home| home != self.space) {
            log!("browser: task {agent} shown in its home space {home}");
            self.task_list.going = Some((agent, false));
            return self.show_space(home, cx);
        }
        if self.talk_agent().as_ref() == Some(&agent) && self.watched_task_page().is_some() {
            return self.task_page_back(cx);
        }
        self.show_task(agent, cx);
    }

    fn show_line(&mut self, agent: SharedString, cx: &mut Context<Self>) {
        let waits = (self.task_cards.iter())
            .find(|card| card.agent == agent)
            .filter(|card| card.dot == Dot::Waiting && !card.asks && self.offers_page(card));
        match waits {
            Some(_) => self.show_waiting_page(agent, cx),
            None => self.show_group(agent, cx),
        }
    }

    fn show_waiting_page(&mut self, agent: SharedString, cx: &mut Context<Self>) {
        let Some(card) = self.task_cards.iter().find(|card| card.agent == agent) else {
            return;
        };
        if card.home != self.space {
            let home = card.home;
            log!("browser: task {agent} page shown in its home space {home}");
            self.task_list.going = Some((agent, true));
            return self.show_space(home, cx);
        }
        if let Some(tab) = self.waiting_page(card) {
            log!("browser: command show-page via task card");
            if self.talk_agent().as_ref() != Some(&agent) {
                self.show_task(agent, cx);
            }
            self.watch_row(tab, false, cx);
        }
    }

    pub(super) fn ended_chip(&self, agent: &str) -> Option<Chip> {
        let card = self.task_cards.iter().find(|card| card.agent == agent)?;
        (card.dot == Dot::Ended).then(|| chip(card)).flatten()
    }

    fn waiting_page(&self, card: &Card) -> Option<u64> {
        let waits = |tab: &&u64| self.page_word(card, **tab) == PageWord::NeedsYou;
        (card.pages.iter().find(waits))
            .or(card.pages.first())
            .copied()
    }

    pub(super) fn offers_page(&self, card: &Card) -> bool {
        let shown = self.watched_task_page().map(|(_, tab)| tab);
        (self.waiting_page(card)).is_some_and(|tab| shown != Some(tab))
    }

    pub(super) fn watch_row(&mut self, tab: u64, by_ilo: bool, cx: &mut Context<Self>) -> bool {
        if self
            .watched_task_page()
            .is_some_and(|(_, shown)| shown == tab)
        {
            return false;
        }
        let card = (self.task_cards.iter())
            .find(|card| card.pages.contains(&tab))
            .map(|card| number(&card.agent));
        let drawn = card.and_then(|n| self.task_list.plates_drawn.borrow().get(&n).copied());
        let (from, picture) =
            (self.talk_thumb(tab, cx)).unwrap_or_else(|| (drawn.unwrap_or_default(), None));
        self.watch_task_page(tab, from, picture, by_ilo, cx)
    }

    pub(super) fn run_chip(&mut self, agent: SharedString, chip: Chip, cx: &mut Context<Self>) {
        match chip {
            Chip::Retry => self.browser.task(agent, TaskAction::Retry, cx),
            Chip::Assistant(cli, Offer::Get | Offer::Update) => {
                log!("browser: assistant install page {} via sidebar", cli.id());
                self.browser.open_page(cli.install_page(), cx);
            }
            Chip::Assistant(_, Offer::Cancel) => {
                self.browser.task(agent, TaskAction::CancelSignIn, cx)
            }
            Chip::Assistant(..) => self.browser.task(agent, TaskAction::SignIn, cx),
        }
    }

    pub(super) fn page_mark(&self, card: &Card, tab: u64) -> PageMark {
        let mark = |word, outline| PageMark { word, outline };
        match self.held_why(tab) {
            Some(_) if card.word == Word::NeedsYou => return mark(PageWord::NeedsYou, true),
            Some(_) => return mark(PageWord::Paused, false),
            None => {}
        }
        match card.word {
            Word::Working => {
                let in_it = match card.page_steps.is_empty() {
                    false => card.page_steps.iter().any(|(each, _)| *each == tab),
                    true => card.pages.len() == 1 || self.agents_at.get(&card.agent) == Some(&tab),
                };
                mark(PageWord::Working, in_it)
            }
            Word::Done => mark(PageWord::Done, false),
            Word::Stopped => mark(PageWord::Stopped, false),
            Word::NeedsYou | Word::Interrupted | Word::AtLimit => mark(PageWord::Paused, false),
        }
    }

    pub(super) fn page_word(&self, card: &Card, tab: u64) -> PageWord {
        self.page_mark(card, tab).word
    }

    pub fn fold_target(&self) -> Option<(Bounds<Pixels>, f32, Hsla)> {
        if !self.list_drawn() || !self.task_list.slot {
            return None;
        }
        let top = *self.layout().get(&Slot::Task(SLOT))?;
        let scrolled = f32::from(self.list_scroll.offset().y);
        let origin = self.sidebar_origin.get();
        let bounds = Bounds::new(
            point(
                origin.x + px(PLATE_INSET),
                origin.y + px(self.drawn_list_top() + top + scrolled),
            ),
            gpui::size(px(self.width() - 2. * PLATE_INSET), px(slot_room())),
        );
        let radius = crate::tokens::shell::task_card::RADIUS;
        Some((bounds, radius, self.palette.plate(super::TILE)))
    }

    pub fn fold_started(&mut self, folded: bool, cx: &mut Context<Self>) {
        if !self.task_list.slot {
            return;
        }
        let now = clock();
        let still = crate::motion::still(cx);
        let list = &mut self.task_list;
        match (folded, still) {
            (true, false) => {
                list.fill.go(1., now, 0., FOLD, Curve::Ease);
                list.content.go(1., now, CONTENT, FOLD, Curve::Ease);
            }
            (_, true) => {
                list.fill.go(1., now, CROSSFADE, 0., Curve::Linear);
                list.content.go(1., now, CROSSFADE, 0., Curve::Linear);
            }
            (false, false) => {
                list.fill.go(1., now, CONTENT, 0., Curve::Ease);
                list.content.go(1., now, CONTENT, 0., Curve::Ease);
            }
        }
        cx.notify();
    }

    fn landing_slot(&self, now: Instant) -> (f32, f32) {
        let fill = self.task_list.fill.at(now);
        (fill * (1. - self.task_list.content.at(now)), 1. - fill)
    }

    pub(super) fn step_task_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let now = clock();
        self.task_list.still = !super::knot::moves(window, cx);
        self.task_list.primed = true;
        if let Some(opening) = &self.task_list.opening {
            let layout = self.layout();
            if (opening.tabs.iter()).all(|&tab| layout.contains_key(&Slot::Tab(tab))) {
                let opening = self.task_list.opening.take().expect("an opening");
                let ghosts = opening.tabs.iter().enumerate().map(|(index, &tab)| Ghost {
                    tab,
                    from: opening.from,
                    start: now + seconds(GHOST_DELAY + index as f32 * GHOST_STAGGER),
                });
                self.task_list.ghosts.extend(ghosts);
            } else if now.saturating_duration_since(opening.at) > OPENING_WAIT {
                self.task_list.opening = None;
            }
        }
        let flight = seconds(GHOST + GHOST_LAND);
        self.task_list
            .ghosts
            .retain(|ghost| now < ghost.start + flight);
        self.task_list.coming.retain(|_, ease| ease.moving(now));
        for ease in [&mut self.task_list.fill, &mut self.task_list.content] {
            ease.settle(now);
        }
        if self.cards_moving(now) {
            window.request_animation_frame();
        }
        let cards = &self.task_cards;
        (self.task_list.knots.borrow_mut())
            .retain(|agent, _| cards.iter().any(|card| &card.agent == agent));
        if self.cards_live() {
            self.breath.keep();
        }
    }

    pub(super) fn cards_moving(&self, now: Instant) -> bool {
        let list = &self.task_list;
        list.opening.is_some()
            || !list.ghosts.is_empty()
            || list.coming.values().any(|ease| ease.moving(now))
            || list.fill.moving(now)
            || list.content.moving(now)
    }

    pub(super) fn cards_live(&self) -> bool {
        let moves = |placed: &Placed| match placed.form {
            Form::Working => true,
            Form::Waits => (self.task_cards.iter())
                .any(|card| card.agent == placed.agent && !card::outside(card)),
            Form::Unseen | Form::Rest => false,
        };
        !self.task_list.still
            && self.list_drawn()
            && (self.shown_placed().iter()).any(|placed| placed.n != SLOT && moves(placed))
    }

    pub(super) fn landing(&self, tab: u64) -> bool {
        let now = clock();
        let flight = seconds(GHOST + GHOST_LAND);
        let list = &self.task_list;
        (list.opening.as_ref()).is_some_and(|opening| opening.tabs.contains(&tab))
            || (list.ghosts.iter()).any(|ghost| ghost.tab == tab && now < ghost.start + flight)
    }

    pub(super) fn open_task_pages(
        &mut self,
        agent: SharedString,
        tab: Option<u64>,
        from: Option<Bounds<Pixels>>,
        cx: &mut Context<Self>,
    ) {
        let Some(card) = self.task_cards.iter().find(|card| card.agent == agent) else {
            return;
        };
        let tabs = match tab {
            Some(tab) => vec![tab],
            None => card.open.iter().map(|(tab, _)| *tab).collect(),
        };
        if let Some(from) = from
            && !crate::motion::still(cx)
            && !tabs.is_empty()
        {
            let origin = self.sidebar_origin.get();
            let from = Bounds::new(from.origin - origin, from.size);
            self.task_list.opening = Some(Opening {
                tabs,
                from,
                at: clock(),
            });
        }
        let action = tab.map_or(TaskAction::Open, TaskAction::OpenTab);
        self.browser.task(agent, action, cx);
        cx.notify();
    }

    pub(super) fn keep_stood(&mut self, agent: &SharedString) {
        let stood = (self.spaces.iter())
            .filter_map(|space| {
                let card = space.placed.iter().find(|card| card.agent == *agent)?;
                Some((space.id, card.above))
            })
            .collect();
        self.task_list.stood.insert(agent.clone(), stood);
    }

    pub(super) fn dismiss_task(&mut self, agent: SharedString, cx: &mut Context<Self>) {
        self.keep_stood(&agent);
        if self.talk_agent().as_ref() == Some(&agent) {
            self.close_task(cx);
        }
        self.browser.task(agent.clone(), TaskAction::Dismiss, cx);
        self.keep(
            What::DISMISS_TASK,
            Some(Edit::RestoreTask(agent.clone())),
            cx,
        );
        self.closed_preview = None;
        self.closed_pinned = None;
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
        self.closed_task = Some((agent, now.unwrap_or_default().as_secs_f64() * 1000.));
        self.update_menus(cx);
    }

    pub(super) fn talk_left(&mut self, agent: SharedString, cx: &mut Context<Self>) {
        let ended = (self.task_cards.iter())
            .any(|card| card.agent == agent && matches!(card.dot, Dot::Done | Dot::Ended));
        if ended {
            let now = self.clock.now();
            self.task_list.seen_at.insert(agent, now);
            self.age_cards(cx);
        }
    }

    pub(super) fn task_ghosts(&self) -> Vec<AnyElement> {
        let now = clock();
        let layout = self.layout();
        let scrolled = f32::from(self.list_scroll.offset().y);
        let width = self.width() - 2. * PLATE_INSET;
        let list = &self.task_list;
        let waiting: Vec<(u64, Bounds<Pixels>)> = match &list.opening {
            Some(opening) => (opening.tabs.iter())
                .map(|&tab| (tab, opening.from))
                .collect(),
            None => Vec::new(),
        };
        let flying = list.ghosts.iter().filter_map(|ghost| {
            let row = layout.get(&Slot::Tab(ghost.tab))?;
            let top = self.drawn_list_top()
                + row
                + scrolled
                + self.slide(Slot::Tab(ghost.tab))
                + (ROW_HEIGHT - PLATE_HEIGHT) / 2.;
            let t =
                (now.saturating_duration_since(ghost.start).as_secs_f32() / GHOST).clamp(0., 1.);
            let to = Bounds::new(
                point(px(PLATE_INSET), px(top)),
                gpui::size(px(width), px(PLATE_HEIGHT)),
            );
            let from = ghost.from;
            let way = motion::eased(t);
            let lerp = |a: Pixels, b: Pixels| a + (b - a) * way;
            let at = Bounds::new(
                point(
                    lerp(from.origin.x, to.origin.x),
                    lerp(from.origin.y, to.origin.y),
                ),
                gpui::size(
                    lerp(from.size.width, to.size.width),
                    lerp(from.size.height, to.size.height),
                ),
            );
            let content = (now.saturating_duration_since(ghost.start).as_secs_f32()
                / GHOST_CONTENT)
                .clamp(0., 1.);
            Some((ghost.tab, at, content, way))
        });
        let mut ghosts: Vec<AnyElement> = waiting
            .into_iter()
            .map(|(tab, at)| self.ghost(tab, at, 0., 0.))
            .collect();
        ghosts.extend(flying.map(|(tab, at, content, way)| self.ghost(tab, at, way, content)));
        ghosts
    }

    fn ghost(&self, tab: u64, at: Bounds<Pixels>, way: f32, content: f32) -> AnyElement {
        let radius = GHOST_RADIUS + (PLATE_RADIUS - GHOST_RADIUS) * way;
        let fill = URL_FIELD + (HOVERED - URL_FIELD) * way;
        div()
            .absolute()
            .left(at.origin.x)
            .top(at.origin.y)
            .w(at.size.width)
            .h(at.size.height)
            .rounded(px(radius))
            .overflow_hidden()
            .bg(self.palette.plate(fill))
            .child(
                div()
                    .size_full()
                    .flex()
                    .items_center()
                    .gap(px(TITLE_GAP))
                    .pl(px(FAVICON_X - PLATE_INSET))
                    .pr(px(TITLE_END_INSET))
                    .opacity(content)
                    .child(self.tab_icon(tab))
                    .child(title(&self.palette, self.title(tab), false)),
            )
            .into_any_element()
    }
}

impl Shell {
    #[cfg(test)]
    pub(super) fn task_plate_drawn(&self, agent: &str) -> Option<Bounds<Pixels>> {
        (self.task_list.plates_drawn.borrow())
            .get(&number(agent))
            .copied()
    }

    pub(super) fn strip_open_listener(&self) -> impl IntoElement + use<> {
        let drawn = self.task_list.strip_open.clone();
        canvas(move |bounds, _, _| drawn.set(Some(bounds)), |_, _, _, _| {})
            .absolute()
            .inset_0()
    }
}

fn drawn_listener(
    drawn: &Rc<RefCell<HashMap<u64, Bounds<Pixels>>>>,
    rested: &Rc<RefCell<HashMap<String, Bounds<Pixels>>>>,
    key: u64,
    rest: bool,
) -> impl IntoElement + use<> {
    let (drawn, rested) = (drawn.clone(), rested.clone());
    canvas(
        move |bounds, _, _| {
            drawn.borrow_mut().insert(key, bounds);
            let name = match key {
                SLOT => "slot".to_string(),
                key => format!("task-{key}"),
            };
            if rest && rested.borrow_mut().insert(format!("plate {name}"), bounds) != Some(bounds) {
                log!("browser: task plate {name} at {}", logged(bounds));
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .inset_0()
}

fn logged(bounds: Bounds<Pixels>) -> String {
    format!(
        "{:.0} {:.0} {:.0} {:.0}",
        f32::from(bounds.origin.x),
        f32::from(bounds.origin.y),
        f32::from(bounds.size.width),
        f32::from(bounds.size.height)
    )
}

pub(super) fn act(
    agent: SharedString,
    action: TaskAction,
    cx: &mut Context<Shell>,
) -> impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static + use<> {
    let shell = cx.weak_entity();
    move |_, _, cx| {
        cx.stop_propagation();
        let act = |shell: &mut Shell, cx: &mut Context<Shell>| {
            shell.browser.task(agent.clone(), action.clone(), cx);
        };
        shell.update(cx, act).ok();
    }
}
