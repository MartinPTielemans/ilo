use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;
use std::time::Instant;

use gpui::{
    AnyElement, AnyView, Bounds, Context, Corners, MouseButton, Pixels, SharedString, Size, Task,
    Window, canvas, div, point, prelude::*, px, size,
};

use super::{
    Command, DialogKind, Folders, PagePicture, Shell, Space, SpaceEntry, Theme,
    agent_bar::Bar,
    card, card_outline, cubic_bezier,
    live_tiles::{LiveTiles, TILE_RADIUS, page_in},
    panes::{expanded_shares, pane_frames},
    picture::next_request,
    task_cards::PageWord,
};
use crate::agents::task::{Card, Dot};
use crate::motion::{LARGE, large};
use crate::tokens::shell::conversation::ilo::ARM;
use crate::tokens::shell::task_area::{BESIDE, BESIDE_GAP, BESIDE_LEAST, PAGE_LEAST};

pub(super) struct TaskArea {
    space: u64,
    view: AnyView,
    page: Option<Watched>,
    opens: Option<u64>,
    outlined: Cell<Option<Bounds<Pixels>>>,
}

pub(super) struct Closing {
    watched: Option<Watched>,
    aside: Option<TaskArea>,
}
pub(super) const PICTURE_WAIT: f32 = 0.1;

struct Watched {
    tab: u64,
    thumb: Bounds<Pixels>,
    picture: Option<PagePicture>,
    asked: bool,
    zoom: Zoom,
    tile: Option<WatchTile>,
    by_ilo: bool,
    guarded: bool,
    waiting: Option<Task<()>>,
}

struct WatchTile {
    tiles: Rc<LiveTiles>,
    shown: bool,
    placed: Option<(Bounds<Pixels>, f32)>,
    beside: Vec<(u64, Option<Bounds<Pixels>>)>,
    pressed: Option<Instant>,
    handed: Option<Instant>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Zoom {
    Out(Instant),
    Rest,
    Asked(u64),
    In(Instant),
}

impl Zoom {
    fn at(self, now: Instant) -> f32 {
        let seconds = |start: Instant| now.saturating_duration_since(start).as_secs_f32();
        match self {
            Zoom::Out(start) => large(seconds(start)),
            Zoom::Rest | Zoom::Asked(_) => 1.,
            Zoom::In(start) => 1. - large(seconds(start)),
        }
    }
}

fn watched(card: Bounds<Pixels>) -> Bounds<Pixels> {
    card
}

fn split(card: Bounds<Pixels>) -> (Bounds<Pixels>, Bounds<Pixels>) {
    let wide = px(panel_width(f32::from(card.size.width)));
    let panel = Bounds::new(card.origin, size(wide, card.size.height));
    let page = Bounds::new(
        point(panel.right() + px(BESIDE_GAP), card.top()),
        size(card.size.width - wide - px(BESIDE_GAP), card.size.height),
    );
    (page, panel)
}

pub(super) fn watch_size(card: Bounds<Pixels>) -> Size<Pixels> {
    watched(split(card).0).size
}

fn panel_width(card: f32) -> f32 {
    let room = (card - BESIDE_GAP).max(0.);
    if room >= BESIDE + PAGE_LEAST {
        BESIDE
    } else if room >= BESIDE_LEAST + PAGE_LEAST {
        room - PAGE_LEAST
    } else {
        room * BESIDE_LEAST / (BESIDE_LEAST + PAGE_LEAST)
    }
}

fn pushed(bounds: Bounds<Pixels>, by: Pixels) -> Bounds<Pixels> {
    Bounds::new(point(bounds.left() + by, bounds.top()), bounds.size)
}

fn between(from: Bounds<Pixels>, to: Bounds<Pixels>, way: f32) -> Bounds<Pixels> {
    let at = |from: Pixels, to: Pixels| from + (to - from) * way;
    Bounds::new(
        point(at(from.left(), to.left()), at(from.top(), to.top())),
        size(
            at(from.size.width, to.size.width),
            at(from.size.height, to.size.height),
        ),
    )
}

pub(in crate::shell) fn covering(bounds: Bounds<Pixels>, picture: (f32, f32)) -> Bounds<Pixels> {
    let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
    let zoom = (width / picture.0).max(height / picture.1);
    let (drawn_width, drawn_height) = (picture.0 * zoom, picture.1 * zoom);
    Bounds::new(
        point(bounds.left() + px((width - drawn_width) / 2.), bounds.top()),
        size(px(drawn_width), px(drawn_height)),
    )
}

impl Shell {
    pub(super) fn take_task_spaces(&mut self, spaces: Vec<SpaceEntry>) -> Vec<SpaceEntry> {
        let (tasks, spaces): (Vec<_>, Vec<_>) =
            spaces.into_iter().partition(|entry| !entry.5.is_empty());
        let mut old = std::mem::take(&mut self.task_spaces);
        self.task_spaces = tasks
            .into_iter()
            .map(|(id, name, color, profile, icon, agent, theme)| {
                match old.iter().position(|space| space.id == id) {
                    Some(at) => Space {
                        name,
                        agent,
                        ..old.swap_remove(at)
                    },
                    None => {
                        log!("browser: task space {id} {agent}");
                        Space {
                            id,
                            name,
                            color,
                            theme: Theme::parse(&theme),
                            transparency: crate::space_transparency::read(&theme),
                            icon,
                            profile,
                            agent,
                            pinned: Vec::new(),
                            today: Vec::new(),
                            splits: Vec::new(),
                            folders: Folders::default(),
                            shown: 0,
                            peeked: Vec::new(),
                            live_rooms: Default::default(),
                            placed: Vec::new(),
                        }
                    }
                }
            })
            .collect();
        spaces
    }

    pub(super) fn task_spaces_changed(&mut self, cx: &mut Context<Self>) {
        if self.area_takes_space() {
            self.reshape_cards(cx);
        }
        let area = self.task_area.as_ref();
        let gone = area.is_some_and(|area| self.space_went(area.space));
        if gone {
            self.leave_task_area(cx);
        }
        if self.task_core == 0 && self.task_space(self.space).is_some() {
            self.show_users_space(cx);
        }
        self.show_started_task(None, cx);
    }

    pub(super) fn task_space(&self, space: u64) -> Option<&Space> {
        self.task_spaces.iter().find(|each| each.id == space)
    }

    fn space_went(&self, space: u64) -> bool {
        space != 0 && self.task_space(space).is_none()
    }

    pub(super) fn area_takes_space(&mut self) -> bool {
        let Some(space) = self.talk_takes_space() else {
            return false;
        };
        let aside = (self.task_closing.as_mut()).and_then(|closing| closing.aside.as_mut());
        for area in self.task_area.iter_mut().chain(aside) {
            if area.space == 0 {
                area.space = space;
            }
        }
        true
    }

    pub fn task_tabs(&self, space: u64) -> Vec<u64> {
        self.task_space(space)
            .map(|space| space.pinned.iter().chain(&space.today).copied().collect())
            .unwrap_or_default()
    }

    pub(super) fn set_task_tabs(
        &mut self,
        space: u64,
        pinned: Vec<u64>,
        today: Vec<u64>,
        splits: Vec<super::Split>,
        cx: &mut Context<Self>,
    ) {
        let Some(entry) = self.task_spaces.iter_mut().find(|each| each.id == space) else {
            return;
        };
        entry.pinned = pinned;
        entry.today = today;
        entry.splits = splits;
        let watched = self.watched_task_page().filter(|&(at, _)| at == space);
        if let Some((_, tab)) = watched
            && !self.task_tabs(space).contains(&tab)
        {
            log!("browser: task page {tab} gone");
            if let Some(area) = &mut self.task_area {
                area.page = None;
            }
            self.take_keyboard(cx);
            self.show_users_page(cx);
        }
        self.forget_closed(cx);
        cx.notify();
    }

    pub(super) fn task_space_shown(&mut self, space: u64, cx: &mut Context<Self>) -> bool {
        if self.task_space(space).is_some() {
            self.task_core = space;
            log!("browser: task space {space} shown");
            if !self.watched_task_page().is_some_and(|(at, _)| at == space)
                || self.watch_tile_shown().is_some()
            {
                self.show_users_space(cx);
            }
            cx.notify();
            return true;
        }
        if self.task_core == 0 {
            if self.task_area.is_some() && space != self.space {
                self.drop_task_area(cx);
            }
            return false;
        }
        self.task_core = 0;
        if space == self.space {
            log!("browser: task space left");
            cx.notify();
            return true;
        }
        self.drop_task_area(cx);
        false
    }

    fn show_users_space(&mut self, cx: &mut Context<Self>) {
        let listed = self.spaces.iter().any(|each| each.id == self.space);
        let space = if listed {
            self.space
        } else {
            self.spaces.first().map_or(0, |each| each.id)
        };
        if space != 0 {
            self.browser.show_space(space, cx);
        }
    }

    pub(super) fn task_tab_shown(&mut self, tab: u64, cx: &mut Context<Self>) -> bool {
        if self.task_core != 0 {
            log!("browser: task page {tab} shown");
            let space = self.task_core;
            let theirs = tab != 0 && self.task_tabs(space).contains(&tab);
            if let Some(page) = self.task_area.as_mut().and_then(|area| area.page.as_mut())
                && theirs
            {
                page.tab = tab;
            }
            cx.notify();
            return true;
        }
        if self.task_area.is_some() && tab != self.selected {
            self.drop_task_area(cx);
        }
        false
    }

    pub(super) fn task_select(&mut self, tab: u64, cx: &mut Context<Self>) -> bool {
        let Some(area) = &self.task_area else {
            return false;
        };
        if !self.task_tabs(area.space).contains(&tab) {
            self.drop_task_area(cx);
            return false;
        }
        let tiled = self.watch_tile_shown();
        match self.task_area.as_mut().and_then(|area| area.page.as_mut()) {
            Some(page) if page.tab == tab && tiled == Some(tab) => {}
            Some(page) if page.tab == tab => self.browser.focus_page(cx),
            Some(page) => {
                let old = page.tab;
                page.tab = tab;
                if let Some(tile) = page.tile.take() {
                    self.give_back_tile(old, tile, true);
                }
                self.browser.select(tab, cx);
            }
            None => {}
        }
        cx.notify();
        true
    }

    pub fn open_task(&mut self, space: u64, view: AnyView, cx: &mut Context<Self>) {
        if self.space_went(space) {
            log!("browser: no task space {space}");
            return;
        }
        let replacing = (self.task_area.as_ref())
            .is_some_and(|area| area.space != space || area.view.entity_id() != view.entity_id());
        if replacing
            && self
                .task_area
                .as_ref()
                .is_some_and(|area| area.page.is_some())
        {
            self.leave_task_page_now(cx);
        }
        match &mut self.task_area {
            Some(area) => {
                area.space = space;
                area.view = view;
            }
            None => {
                self.task_area = Some(TaskArea {
                    space,
                    view,
                    page: None,
                    opens: None,
                    outlined: Cell::default(),
                })
            }
        }
        log!("browser: task area {space} opens");
        log!("browser: task area {space} open");
        self.take_keyboard(cx);
        self.reshape_cards(cx);
        cx.notify();
    }

    pub fn close_task(&mut self, cx: &mut Context<Self>) {
        if self.task_area.is_none() {
            return;
        }
        self.leave_task_area(cx);
        if self.selected != 0 {
            self.browser.focus_page(cx);
        }
        cx.notify();
    }

    pub fn watch_task_page(
        &mut self,
        tab: u64,
        from: Bounds<Pixels>,
        picture: Option<PagePicture>,
        by_ilo: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        let space = self.task_area.as_ref().map(|area| area.space);
        let tiles = (space.and_then(|space| self.talk_in(space)))
            .and(self.talk.as_ref())
            .map(|talk| talk.tiles(cx));
        self.watch_task_page_from(tab, from, picture, by_ilo, tiles, cx)
    }

    pub(super) fn watch_task_page_from(
        &mut self,
        tab: u64,
        from: Bounds<Pixels>,
        picture: Option<PagePicture>,
        by_ilo: bool,
        tiles: Option<Rc<LiveTiles>>,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(area) = &self.task_area else {
            return false;
        };
        if !self.task_tabs(area.space).contains(&tab) {
            return false;
        }
        let zoom = if crate::motion::still(cx) {
            Zoom::Rest
        } else {
            Zoom::Out(Instant::now())
        };
        if let Some(old) = self.task_area.as_mut().and_then(|area| area.page.take()) {
            self.let_go_of_watch(old, true);
        }
        let tile = self.watch_tile(tab, from, tiles);
        let guarded = by_ilo && !tile.as_ref().is_some_and(|tile| tile.shown);
        self.show_watched(
            Watched {
                tab,
                thumb: from,
                picture,
                asked: false,
                zoom,
                tile,
                by_ilo,
                guarded,
                waiting: None,
            },
            cx,
        );
        true
    }

    fn watch_tile(
        &mut self,
        tab: u64,
        from: Bounds<Pixels>,
        tiles: Option<Rc<LiveTiles>>,
    ) -> Option<WatchTile> {
        let tiles = tiles?;
        let panes = self.watch_panes(tab);
        let was: Vec<_> = (panes.iter())
            .map(|&pane| (pane, tiles.lend(pane)))
            .collect();
        let beside = |at: Option<Bounds<Pixels>>| {
            (panes.iter().filter(|&&pane| pane != tab))
                .map(|&pane| (pane, at))
                .collect::<Vec<_>>()
        };
        if panes.iter().any(|&pane| self.task_page_held(pane)) {
            for (pane, _) in was.iter().filter(|(_, at)| at.is_some()) {
                self.browser.end_tile(*pane);
            }
            let lent = was.iter().any(|(_, at)| at.is_some());
            return (lent || tiles.shown_any()).then(|| WatchTile {
                tiles,
                shown: false,
                placed: None,
                beside: beside(None),
                pressed: None,
                handed: None,
            });
        }
        let at = page_in(from);
        let mut shown = Vec::new();
        for &pane in panes.iter() {
            if !self.browser.show_tile(pane, at, TILE_RADIUS, true) {
                break;
            }
            shown.push(pane);
        }
        if shown.len() == panes.len() {
            return Some(WatchTile {
                tiles,
                shown: true,
                placed: Some((at, TILE_RADIUS)),
                beside: beside(Some(at)),
                pressed: None,
                handed: None,
            });
        }
        for pane in shown {
            self.browser.end_tile(pane);
        }
        for (pane, at) in was {
            tiles.take_back(pane, at);
        }
        None
    }

    fn watch_panes(&self, tab: u64) -> Vec<u64> {
        let space = (self.task_area.as_ref()).and_then(|area| self.task_space(area.space));
        space.map_or_else(|| vec![tab], |space| space.panes(tab).to_vec())
    }

    pub fn stand_on_task_page(
        &mut self,
        tab: u64,
        picture: Option<PagePicture>,
        tiles: Option<Rc<LiveTiles>>,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(area) = &self.task_area else {
            return false;
        };
        let Some(thumb) = area.page.as_ref().map(|page| page.thumb) else {
            return false;
        };
        if !self.task_standing() || !self.task_tabs(area.space).contains(&tab) {
            return false;
        }
        if area.page.as_ref().is_some_and(|page| page.tab == tab) {
            return true;
        }
        let tiles = tiles.or_else(|| self.talk.as_ref().map(|talk| talk.tiles(cx)));
        let tile = self.watch_tile(tab, thumb, tiles);
        self.show_watched(
            Watched {
                tab,
                thumb,
                picture,
                asked: false,
                zoom: Zoom::Rest,
                tile,
                by_ilo: false,
                guarded: false,
                waiting: None,
            },
            cx,
        );
        true
    }

    fn show_watched(&mut self, page: Watched, cx: &mut Context<Self>) {
        let (tab, by_ilo) = (page.tab, page.by_ilo);
        let tiled = page.tile.as_ref().is_some_and(|tile| tile.shown);
        if let Some(area) = &mut self.task_area
            && let Some(old) = area.page.replace(page)
        {
            self.let_go_of_watch(old, false);
        }
        log!("browser: task page {tab} watched");
        if tiled {
            if !by_ilo {
                self.take_keyboard(cx);
            }
            cx.notify();
            return;
        }
        self.browser.select(tab, cx);
        self.lay_out_page(cx);
        match self.agent_bar() {
            _ if by_ilo => {
                cx.spawn(async move |shell, cx| {
                    cx.background_executor()
                        .timer(std::time::Duration::from_secs_f32(ARM))
                        .await;
                    shell
                        .update(cx, |shell, cx| {
                            let page = (shell.task_area.as_mut())
                                .and_then(|area| area.page.as_mut())
                                .filter(|page| page.tab == tab && page.guarded);
                            if let Some(page) = page {
                                page.guarded = false;
                                shell.lay_out_page(cx);
                                cx.notify();
                            }
                        })
                        .ok();
                })
                .detach();
            }
            Some(Bar::Held { tab: held, .. }) if held == tab => self.browser.focus_page(cx),
            _ => self.take_keyboard(cx),
        }
        cx.notify();
    }

    fn let_go_of(&mut self, page: Option<Watched>) {
        if let Some(page) = page {
            self.let_go_of_watch(page, true);
        }
    }

    fn task_page_held(&self, tab: u64) -> bool {
        (self.agent_status.iter()).any(|status| status.held.iter().any(|(held, _)| *held == tab))
    }

    fn let_go_of_watch(&mut self, page: Watched, to_conversation: bool) {
        if let Watched {
            picture: Some(picture),
            asked: true,
            ..
        } = &page
        {
            self.stale_pictures.push(picture.image());
        }
        if let Some(tile) = page.tile {
            self.give_back_tile(page.tab, tile, to_conversation);
        }
    }

    fn give_back_tile(&mut self, tab: u64, tile: WatchTile, to_conversation: bool) {
        let at = (tile.placed.filter(|_| tile.shown)).map(|(at, _)| at);
        let beside = (tile.beside.iter()).map(|&(pane, at)| (pane, at.filter(|_| tile.shown)));
        for (pane, at) in [(tab, at)].into_iter().chain(beside) {
            if at.is_some() && !to_conversation {
                self.browser.end_tile(pane);
                log!("browser: task tile {pane} ended");
                tile.tiles.take_back(pane, None);
            } else {
                tile.tiles.take_back(pane, at);
            }
        }
    }

    fn end_watch_tiles(&mut self) {
        let Some(page) = self.task_area.as_mut().and_then(|area| area.page.as_mut()) else {
            return;
        };
        let tab = page.tab;
        let Some(tile) = page.tile.as_mut() else {
            return;
        };
        let shown = tile.shown;
        (tile.shown, tile.placed, tile.pressed, tile.handed) = (false, None, None, None);
        let beside: Vec<u64> = (tile.beside.iter_mut())
            .map(|(pane, at)| {
                *at = None;
                *pane
            })
            .collect();
        if shown {
            for pane in [tab].into_iter().chain(beside) {
                self.browser.end_tile(pane);
            }
        }
    }

    fn watch_tile_mut(&mut self) -> Option<&mut WatchTile> {
        (self.task_area.as_mut())
            .and_then(|area| area.page.as_mut())
            .and_then(|page| page.tile.as_mut())
    }

    pub(super) fn watch_tile_shown(&self) -> Option<u64> {
        let page = self.task_area.as_ref()?.page.as_ref()?;
        page.tile.as_ref().filter(|tile| tile.shown)?;
        Some(page.tab)
    }

    fn watch_tile_frame(&self, page: &Watched, now: Instant) -> (Bounds<Pixels>, f32) {
        let (frames, radius) = self.watch_tile_frames(page, now);
        let at = (frames.iter()).find(|(pane, _)| *pane == page.tab);
        (
            at.or(frames.first())
                .map_or_else(Bounds::default, |(_, at)| *at),
            radius,
        )
    }

    fn watch_tile_frames(&self, page: &Watched, now: Instant) -> (Vec<(u64, Bounds<Pixels>)>, f32) {
        let way = page.zoom.at(now);
        let radius = TILE_RADIUS + (self.card_radius() - TILE_RADIUS) * way;
        let from = page_in(page.thumb);
        let frames = self.watch_pane_places(page.tab);
        let frames = (frames.into_iter()).map(|(pane, place)| (pane, between(from, place, way)));
        (frames.collect(), radius)
    }

    fn watch_pane_places(&self, tab: u64) -> Vec<(u64, Bounds<Pixels>)> {
        let (card, _) = self.page_frame(self.viewport);
        let place = watched(self.page_part(card));
        let space = (self.task_area.as_ref()).and_then(|area| self.task_space(area.space));
        let Some(space) = space.filter(|space| space.panes(tab).len() > 1) else {
            return vec![(tab, place)];
        };
        let (panes, stacked) = (space.panes(tab), space.stacked(tab));
        let length = match stacked {
            true => place.size.height,
            false => place.size.width,
        };
        let expanded = space.expanded(tab);
        let shares = match panes.iter().position(|&pane| pane == expanded) {
            Some(at) => expanded_shares(panes.len(), at, f32::from(length)),
            None => space.shares(tab),
        };
        let frames = pane_frames(place, panes.len(), stacked, &shares);
        panes.iter().copied().zip(frames).collect()
    }

    fn settle_watch_tile(&mut self, now: Instant, cx: &mut Context<Self>) {
        let Some(page) = self.task_area.as_ref().and_then(|area| area.page.as_ref()) else {
            return;
        };
        let Some(tile) = &page.tile else {
            return;
        };
        let (tab, zoom, shown, pressed, handed) =
            (page.tab, page.zoom, tile.shown, tile.pressed, tile.handed);
        let within = |at: Option<Instant>| {
            at.is_some_and(|at| now.saturating_duration_since(at).as_secs_f32() < ARM)
        };
        let mut panes = [tab]
            .into_iter()
            .chain(tile.beside.iter().map(|(pane, _)| *pane));
        let held = panes.find(|&pane| self.task_page_held(pane));
        let (held, held_tab) = (held.is_some(), held.unwrap_or(tab));
        let users = pressed.is_some();
        if shown && held && !users && handed.is_none() {
            if let Some(tile) = self.watch_tile_mut() {
                tile.handed = Some(now);
            }
            cx.spawn(async move |shell, cx| {
                cx.background_executor()
                    .timer(Duration::from_secs_f32(ARM))
                    .await;
                shell.update(cx, |_, cx| cx.notify()).ok();
            })
            .detach();
            return self.place_watch_tile(now, cx);
        }
        if shown && held && !within(pressed) && (users || !within(handed)) {
            self.end_watch_tiles();
            log!("browser: task page {tab} out of its tile");
            self.browser.select(held_tab, cx);
            self.lay_out_page(cx);
            if users {
                self.browser.focus_page(cx);
            }
            return;
        }
        if !shown && !held && zoom == Zoom::Rest {
            if let Some(tile) = self.watch_tile_mut() {
                tile.shown = true;
            }
            self.show_users_page(cx);
        }
        if !held
            && !within(pressed)
            && let Some(tile) = self.watch_tile_mut()
        {
            (tile.pressed, tile.handed) = (None, None);
        }
        self.place_watch_tile(now, cx);
    }

    fn place_watch_tile(&mut self, now: Instant, cx: &mut Context<Self>) {
        let Some(page) = self.task_area.as_ref().and_then(|area| area.page.as_ref()) else {
            return;
        };
        let Some(tile) = page.tile.as_ref().filter(|tile| tile.shown) else {
            return;
        };
        let tab = page.tab;
        let (frames, radius) = self.watch_tile_frames(page, now);
        let was = |pane: u64| match pane == tab {
            true => tile.placed.map(|(at, _)| at),
            false => (tile.beside.iter())
                .find(|(each, _)| *each == pane)
                .and_then(|(_, at)| *at),
        };
        let same = tile.placed.is_some_and(|(_, was)| was == radius)
            && tile.beside.len() + 1 == frames.len()
            && frames.iter().all(|&(pane, at)| was(pane) == Some(at));
        if same {
            return;
        }
        let tiles = tile.tiles.clone();
        let gone: Vec<u64> = (tile.beside.iter())
            .map(|(pane, _)| *pane)
            .filter(|pane| !frames.iter().any(|(each, _)| each == pane))
            .collect();
        let came: Vec<u64> = (frames.iter())
            .map(|(pane, _)| *pane)
            .filter(|&pane| pane != tab && !tile.beside.iter().any(|(each, _)| *each == pane))
            .collect();
        for pane in gone {
            self.browser.end_tile(pane);
            tiles.take_back(pane, None);
        }
        for &pane in &came {
            tiles.lend(pane);
        }
        let mut placed = Vec::new();
        for &(pane, at) in &frames {
            if !self.browser.show_tile(pane, at, radius, true) {
                break;
            }
            placed.push((pane, at));
        }
        if placed.len() == frames.len() {
            if let Some(tile) = self.watch_tile_mut() {
                tile.placed = (placed.iter())
                    .find(|(pane, _)| *pane == tab)
                    .map(|&(_, at)| (at, radius));
                tile.beside = (placed.into_iter())
                    .filter(|(pane, _)| *pane != tab)
                    .map(|(pane, at)| (pane, Some(at)))
                    .collect();
            }
            return;
        }
        if let Some(tile) = (self.task_area.as_mut())
            .and_then(|area| area.page.as_mut())
            .and_then(|page| page.tile.take())
        {
            let before = (tile.beside.iter()).filter_map(|&(pane, at)| at.map(|_| pane));
            let mut shown: Vec<u64> = before.chain(placed.iter().map(|(pane, _)| *pane)).collect();
            shown.sort_unstable();
            shown.dedup();
            for pane in shown {
                self.browser.end_tile(pane);
            }
            for &(pane, _) in &frames {
                tiles.take_back(pane, None);
            }
        }
        self.browser.select(tab, cx);
        self.lay_out_page(cx);
    }

    pub(super) fn press_watch_tile(&mut self, cx: &mut Context<Self>) {
        let now = Instant::now();
        let Some(page) = self.task_area.as_mut().and_then(|area| area.page.as_mut()) else {
            return;
        };
        if matches!(page.zoom, Zoom::Out(_)) {
            page.zoom = Zoom::Rest;
        }
        let tab = page.tab;
        let Some(tile) = page.tile.as_mut().filter(|tile| tile.shown) else {
            return;
        };
        cx.notify();
        if tile.pressed.is_some() {
            return;
        }
        tile.pressed = Some(now);
        self.page_pressed(tab, cx);
        cx.spawn(async move |shell, cx| {
            cx.background_executor()
                .timer(Duration::from_secs_f32(ARM))
                .await;
            shell.update(cx, |_, cx| cx.notify()).ok();
        })
        .detach();
    }

    #[cfg(test)]
    pub(super) fn age_watch_press(&mut self) {
        if let Some(tile) = self.watch_tile_mut() {
            let aged = |at: Option<Instant>| at.map(|at| at - Duration::from_secs_f32(ARM + 1.));
            (tile.pressed, tile.handed) = (aged(tile.pressed), aged(tile.handed));
        }
    }

    pub fn task_page_back(&mut self, cx: &mut Context<Self>) {
        let still = crate::motion::still(cx);
        let Some(page) = self.task_area.as_mut().and_then(|area| area.page.as_mut()) else {
            return;
        };
        let tab = page.tab;
        match page.zoom {
            Zoom::Asked(_) | Zoom::In(_) => return,
            Zoom::Out(_) if !still => {
                let now = Instant::now();
                let back = Duration::from_secs_f32((1. - page.zoom.at(now)) * LARGE);
                page.zoom = Zoom::In(now.checked_sub(back).unwrap_or(now));
                self.show_task_page_away(cx);
            }
            _ if still => {
                self.leave_task_page_now(cx);
            }
            _ if page.tile.as_ref().is_some_and(|tile| tile.shown) => {
                page.zoom = Zoom::In(Instant::now());
            }
            _ => {
                let request = next_request();
                page.zoom = Zoom::Asked(request);
                page.waiting = Some(cx.spawn(async move |shell, cx| {
                    let wait = Duration::from_secs_f32(PICTURE_WAIT);
                    cx.background_executor().timer(wait).await;
                    (shell.update(cx, |shell, cx| shell.task_page_unpictured(request, cx))).ok();
                }));
                self.browser.page_picture(tab, request, cx);
            }
        }
        log!("browser: task page {tab} back");
        self.take_keyboard(cx);
        self.focus_talk = true;
        cx.notify();
    }

    pub(super) fn task_open(&self) -> Option<u64> {
        self.task_area.as_ref().map(|area| area.space)
    }

    pub fn task_shown(&self) -> Option<(u64, Option<u64>)> {
        let area = self.task_area.as_ref()?;
        Some((area.space, self.watched_task_page().map(|(_, tab)| tab)))
    }

    pub(super) fn watched_task_page(&self) -> Option<(u64, u64)> {
        let area = self.task_area.as_ref()?;
        let page = area
            .page
            .as_ref()
            .filter(|page| !matches!(page.zoom, Zoom::In(_)))?;
        Some((area.space, page.tab))
    }

    pub(super) fn open_needing_page(&mut self, tab: u64, cx: &mut Context<Self>) {
        let Some(area) = &mut self.task_area else {
            return;
        };
        match area.page.as_ref().map(|page| page.zoom) {
            Some(Zoom::Asked(_) | Zoom::In(_)) => area.opens = Some(tab),
            Some(Zoom::Out(_) | Zoom::Rest) => {}
            None => {
                self.watch_row(tab, true, cx);
            }
        }
    }

    fn task_page_needs_user(&self, tab: u64) -> bool {
        self.task_card_shown()
            .is_some_and(|card| self.page_mark(card, tab).word == PageWord::NeedsYou)
    }

    pub(super) fn task_page_going_back(&self) -> bool {
        (self.task_area.as_ref())
            .and_then(|area| area.page.as_ref())
            .is_some_and(|page| matches!(page.zoom, Zoom::In(_)))
    }

    #[cfg(test)]
    pub(super) fn hold_task_page_going_back(&mut self) {
        if let Some(page) = self.task_area.as_mut().and_then(|area| area.page.as_mut()) {
            page.zoom = Zoom::In(Instant::now() + Duration::from_secs(60));
        }
    }

    pub(super) fn task_page_live(&self) -> Option<u64> {
        let area = self.task_area.as_ref()?;
        let page = area.page.as_ref()?;
        let tiled = page.tile.as_ref().is_some_and(|tile| tile.shown);
        let live = matches!(page.zoom, Zoom::Rest | Zoom::Asked(_))
            && (tiled || self.task_core == area.space)
            && !page.guarded;
        live.then_some(page.tab)
    }

    fn task_page_in_window(&self) -> Option<u64> {
        let tab = self.task_page_live()?;
        (self.watch_tile_shown() != Some(tab)).then_some(tab)
    }

    pub(super) fn task_page_place(&self) -> Option<(u64, Bounds<Pixels>)> {
        let tab = self.task_page_live()?;
        if self.watch_tile_shown() == Some(tab) {
            let page = self.task_area.as_ref()?.page.as_ref()?;
            return Some((tab, self.watch_tile_frame(page, Instant::now()).0));
        }
        let (card, _) = self.page_frame(self.viewport);
        Some((
            tab,
            if self.page_fullscreen {
                card
            } else {
                watched(self.page_part(card))
            },
        ))
    }

    pub(super) fn task_standing(&self) -> bool {
        !self.page_fullscreen
            && (self.task_area.as_ref())
                .and_then(|area| area.page.as_ref())
                .is_some_and(|page| !matches!(page.zoom, Zoom::In(_)))
    }

    pub(super) fn agent_page_size(&self) -> Size<Pixels> {
        let (card, _) = self.page_frame(self.viewport);
        match self.page_fullscreen {
            true => watched(card).size,
            false => watch_size(card),
        }
    }

    fn page_part(&self, card: Bounds<Pixels>) -> Bounds<Pixels> {
        match self.task_standing() {
            true => split(card).0,
            false => card,
        }
    }

    pub(super) fn agent_page_shows(&self, tab: u64) -> bool {
        self.task_area.is_some() && self.task_page_live() == Some(tab)
    }

    pub(super) fn task_page_drawn(&self) -> Option<(u64, u64)> {
        let area = self.task_area.as_ref()?;
        Some((area.space, area.page.as_ref()?.tab))
    }

    pub(super) fn agent_page(&self) -> Option<(&Space, u64)> {
        let (space, tab) = self.task_page_drawn()?;
        Some((self.task_space(space)?, tab))
    }

    pub(super) fn task_page_frame(
        &self,
        card: Bounds<Pixels>,
        viewport: Size<Pixels>,
    ) -> Bounds<Pixels> {
        let Some(area) = &self.task_area else {
            return card;
        };
        let away = viewport.width - card.left();
        let Some(page) = &area.page else {
            return pushed(card, away);
        };
        if page.tile.as_ref().is_some_and(|tile| tile.shown) {
            return pushed(card, away);
        }
        let live = self.task_core == area.space;
        let part = self.page_part(card);
        let live = live && !page.guarded;
        match page.zoom {
            Zoom::Rest | Zoom::Asked(_) if live && self.page_fullscreen => card,
            Zoom::Rest | Zoom::Asked(_) if live => watched(part),
            Zoom::Out(_) | Zoom::Rest | Zoom::Asked(_) => pushed(watched(part), away),
            Zoom::In(_) => pushed(card, away),
        }
    }

    pub(super) fn leave_task_area(&mut self, cx: &mut Context<Self>) {
        let showed = self.task_core != 0;
        self.drop_task_area(cx);
        if showed {
            self.browser.show_space(self.space, cx);
        }
    }

    pub(super) fn drop_task_area(&mut self, cx: &mut Context<Self>) {
        let Some(mut area) = self.task_area.take() else {
            return;
        };
        if let Some(page) = area.page.take() {
            self.let_go_of_watch(page, false);
        }
        log!("browser: task area {} closed", area.space);
        let left = self.talk_in(area.space);
        self.talk_closed(cx);
        self.lay_out_page(cx);
        self.reshape_cards(cx);
        if let Some(agent) = left {
            self.talk_left(agent, cx);
        }
        cx.notify();
    }

    fn leave_task_page_now(&mut self, cx: &mut Context<Self>) {
        let Some(area) = self.task_area.as_mut() else {
            return;
        };
        area.opens = None;
        let Some(page) = area.page.take() else {
            return;
        };
        self.let_go_of_watch(page, true);
        log!("browser: task page in its thumbnail");
        self.show_users_page(cx);
        self.retake_talk_pictures(cx);
        cx.notify();
    }

    pub(super) fn about_to_close(&mut self, cx: &mut Context<Self>) {
        let kept = self.task_closing.take();
        if kept.as_ref().is_some_and(|kept| kept.aside.is_some()) {
            self.task_closing = kept;
            return;
        }
        let kept = kept.and_then(|kept| kept.watched);
        if self.task_area.is_none() {
            return self.let_go_of(kept);
        }
        let watched = match self.back_to_close(cx) {
            Some(page) => {
                self.let_go_of(kept);
                Some(page)
            }
            None => kept,
        };
        self.task_closing = Some(Closing {
            watched,
            aside: None,
        });
        self.step_aside_to_ask(cx);
        cx.notify();
    }

    fn back_to_close(&mut self, cx: &mut Context<Self>) -> Option<Watched> {
        let page = self.task_area.as_ref()?.page.as_ref()?;
        if matches!(page.zoom, Zoom::In(_)) {
            self.leave_task_page_now(cx);
        }
        let mut watched = (self.task_area.as_mut()).and_then(|area| area.page.take());
        if let Some(page) = &mut watched
            && let Some(tile) = page.tile.take()
        {
            self.give_back_tile(page.tab, tile, true);
        }
        if watched.is_some() {
            log!("browser: task page in its thumbnail");
            self.show_users_page(cx);
            self.retake_talk_pictures(cx);
        }
        self.take_keyboard(cx);
        watched
    }

    pub(super) fn step_aside_to_ask(&mut self, cx: &mut Context<Self>) {
        let waits = (self.task_closing.as_ref()).is_some_and(|closing| closing.aside.is_none());
        if !waits || self.task_area.is_none() {
            return;
        }
        let tasks = |tab: &u64| {
            (self.task_spaces.iter())
                .any(|space| space.pinned.contains(tab) || space.today.contains(tab))
        };
        let asks = (self.page_dialogs.iter())
            .any(|(tab, dialog)| dialog.kind == DialogKind::Leave && !tasks(tab));
        if !asks {
            return;
        }
        if let Some(page) = self.back_to_close(cx) {
            let kept =
                (self.task_closing.as_mut()).and_then(|closing| closing.watched.replace(page));
            self.let_go_of(kept);
        }
        let area = self.task_area.take();
        if let Some(area) = &area {
            log!(
                "browser: task area {} aside for a page's question",
                area.space
            );
        }
        if let Some(closing) = &mut self.task_closing {
            closing.aside = area;
        }
        self.lay_out_page(cx);
        self.reshape_cards(cx);
        cx.notify();
    }

    pub(super) fn close_refused(&mut self, cx: &mut Context<Self>) {
        let Some(Closing { watched, aside }) = self.task_closing.take() else {
            return;
        };
        if let Some(area) = aside {
            self.stand_again(area, cx);
        }
        let space = self.task_open();
        match (watched, space) {
            (Some(page), Some(space)) if self.task_tabs(space).contains(&page.tab) => {
                self.task_core = space;
                let tiles = self.talk.as_ref().map(|talk| talk.tiles(cx));
                let tile = self.watch_tile(page.tab, page.thumb, tiles);
                let page = Watched {
                    zoom: Zoom::Rest,
                    tile,
                    by_ilo: false,
                    guarded: false,
                    waiting: None,
                    ..page
                };
                self.show_watched(page, cx);
            }
            (gone, _) => {
                self.let_go_of(gone);
                if space.is_some() {
                    self.take_keyboard(cx);
                    self.focus_talk = true;
                }
            }
        }
        cx.notify();
    }

    pub(super) fn forget_closing(&mut self, cx: &mut Context<Self>) {
        let Some(Closing { watched, aside }) = self.task_closing.take() else {
            return;
        };
        self.let_go_of(watched);
        if let Some(area) = aside
            && self.task_area.is_none()
        {
            self.task_area = Some(area);
            self.drop_task_area(cx);
        }
    }

    fn stand_again(&mut self, area: TaskArea, cx: &mut Context<Self>) {
        if self.task_area.is_some() {
            return;
        }
        self.task_area = Some(area);
        if self.task_open().is_some_and(|space| self.space_went(space)) {
            return self.drop_task_area(cx);
        }
        if let Some(space) = self.task_open() {
            log!("browser: task area {space} back");
        }
        self.lay_out_page(cx);
        self.restore_cards(cx);
        if let Some(agent) = self.talk_agent() {
            self.browser.show_task(agent, cx);
        }
    }

    fn show_users_page(&mut self, cx: &mut Context<Self>) {
        self.lay_out_page(cx);
        if self.task_core != 0 {
            self.browser.show_space(self.space, cx);
        }
    }

    fn show_task_page_away(&mut self, cx: &mut Context<Self>) {
        self.show_users_page(cx);
    }

    pub(super) fn task_pictured(
        &mut self,
        request: u64,
        picture: Option<PagePicture>,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(page) = self.task_area.as_mut().and_then(|area| area.page.as_mut()) else {
            return false;
        };
        if page.zoom != Zoom::Asked(request) {
            return false;
        }
        page.waiting = None;
        if let Some(picture) = picture {
            if let Some(old) = page.picture.replace(picture).filter(|_| page.asked) {
                self.stale_pictures.push(old.image());
            }
            page.asked = true;
        }
        page.zoom = Zoom::In(Instant::now());
        self.show_task_page_away(cx);
        cx.notify();
        true
    }

    fn task_page_unpictured(&mut self, request: u64, cx: &mut Context<Self>) {
        let Some(page) = self.task_area.as_mut().and_then(|area| area.page.as_mut()) else {
            return;
        };
        if page.zoom != Zoom::Asked(request) {
            return;
        }
        page.waiting = None;
        page.zoom = Zoom::In(Instant::now());
        log!("browser: task page {} back unpictured", page.tab);
        self.show_task_page_away(cx);
        cx.notify();
    }

    fn press_task_page(&mut self, cx: &mut Context<Self>) {
        let Some(page) = self.task_area.as_mut().and_then(|area| area.page.as_mut()) else {
            return;
        };
        if matches!(page.zoom, Zoom::Out(_)) && !page.guarded {
            page.zoom = Zoom::Rest;
            cx.notify();
        }
    }

    pub(super) fn run_in_task_area(
        &mut self,
        command: Command,
        from: &str,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.task_area.is_none() {
            return false;
        }
        let live = self.task_page_live();
        let in_window = self.task_page_in_window();
        match command {
            Command::Find
            | Command::Print
            | Command::ActualSize
            | Command::ZoomIn
            | Command::ZoomOut
                if live.is_some() && in_window.is_none() => {}
            Command::Stop if matches!(from, "ui" | "page") => self.task_step_back(cx),
            Command::CloseTab if self.watched_task_page().is_none() && self.leave_talk(cx) => {}
            Command::CloseTab => self.task_step_back(cx),
            Command::Stop => {}
            Command::Back
            | Command::Forward
            | Command::Reload
            | Command::ForceReload
            | Command::ActualSize
            | Command::ZoomIn
            | Command::ZoomOut => {
                let Some(tab) = live else {
                    return true;
                };
                match command {
                    Command::Back => self.browser.go_back(tab, cx),
                    Command::Forward => self.browser.go_forward(tab, cx),
                    Command::Reload => self.browser.reload(tab, false, cx),
                    Command::ForceReload => self.browser.reload(tab, true, cx),
                    Command::ActualSize => self.browser.zoom(tab, 0, cx),
                    Command::ZoomIn => self.browser.zoom(tab, 1, cx),
                    _ => self.browser.zoom(tab, -1, cx),
                }
            }
            Command::CopyUrl
            | Command::CopyMarkdownLink
            | Command::SiteControls
            | Command::EditUrl
                if live.is_some() =>
            {
                return false;
            }
            Command::CopyUrl if !self.chosen.is_empty() => return false,
            Command::CopyUrl | Command::CopyMarkdownLink | Command::SiteControls => {}
            Command::NewTab | Command::SearchTabs | Command::EditUrl => {
                if self
                    .task_area
                    .as_ref()
                    .is_some_and(|area| area.page.is_some())
                {
                    self.leave_task_page_now(cx);
                    self.take_keyboard(cx);
                }
                return false;
            }
            Command::NewWindow
            | Command::NewPrivateWindow
            | Command::NewBlankWindow
            | Command::NewLittleWindow
            | Command::ToggleSidebar
            | Command::RecordTrace
            | Command::StayOnTop
            | Command::MoveSidebar
            | Command::TaskManager
            | Command::Settings
            | Command::KeyboardShortcuts
            | Command::About
            | Command::CheckForUpdates
            | Command::Appearance(_)
            | Command::CopyBuildInfo
            | Command::Quit
            | Command::ClearArchive
            | Command::ClearHistory
            | Command::CloseWindow
            | Command::FocusAgentQuestion
            | Command::FocusSidebar => return false,
            _ => {
                self.leave_task_area(cx);
                return false;
            }
        }
        true
    }

    pub(super) fn task_step_back(&mut self, cx: &mut Context<Self>) {
        if self.watched_task_page().is_some() {
            return self.task_page_back(cx);
        }
        self.close_task(cx);
    }

    pub(super) fn step_task_area(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let still = crate::motion::still(cx);
        let now = Instant::now();
        let Some(area) = &mut self.task_area else {
            return;
        };
        let mut ended = None;
        if let Some(page) = &mut area.page {
            match page.zoom {
                Zoom::Out(start) if still || now.duration_since(start).as_secs_f32() >= LARGE => {
                    page.zoom = Zoom::Rest;
                }
                Zoom::In(start) if still || now.duration_since(start).as_secs_f32() >= LARGE => {
                    ended = area.page.take();
                }
                Zoom::Out(_) | Zoom::In(_) => window.request_animation_frame(),
                Zoom::Rest | Zoom::Asked(_) => {}
            }
        }
        if let Some(page) = ended {
            self.let_go_of_watch(page, true);
            log!("browser: task page in its thumbnail");
            self.retake_talk_pictures(cx);
            let opens = self.task_area.as_mut().and_then(|area| area.opens.take());
            if let Some(tab) = opens.filter(|&tab| self.task_page_needs_user(tab)) {
                self.watch_row(tab, true, cx);
            }
        }
        self.settle_watch_tile(now, cx);
        let live = self.task_page_live();
        if live != self.task_live_logged {
            self.task_live_logged = live;
            if let Some(tab) = live {
                log!("browser: task page {tab} in place");
            }
        }
    }

    pub(super) fn task_area_element(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let Some(area) = self.task_area.as_ref() else {
            self.task_page_at.set(None);
            return None;
        };
        let (card_frame, _) = self.page_frame(self.viewport);
        let now = Instant::now();
        let zoom = area.page.as_ref().map_or(0., |page| page.zoom.at(now));
        let back = self.task_page_going_back();
        let standing = self.task_standing();
        let mut layer = div().absolute().size_full();
        if standing || zoom < 1. || back {
            let (at, shown) = match standing {
                true => (split(card_frame).1, 1.),
                false => (card_frame, 1. - zoom),
            };
            layer = layer.child(self.own_plane(at).opacity(shown));
            let view = div()
                .absolute()
                .left_0()
                .top_0()
                .size_full()
                .rounded(px(self.card_radius()))
                .overflow_hidden()
                .child(area.view.clone());
            layer = layer.child(
                div()
                    .id("task-conversation")
                    .absolute()
                    .left(at.left())
                    .top(at.top())
                    .w(at.size.width)
                    .h(at.size.height)
                    .overflow_hidden()
                    .opacity(shown)
                    .block_mouse_except_scroll()
                    .child(view),
            );
        } else {
            if let Some(talk) = &self.talk {
                talk.end_tiles(cx);
            }
        }
        area.outlined.take();
        let Some(page) = &area.page else {
            self.task_page_at.set(None);
            return Some(layer.into_any_element());
        };
        let part = self.page_part(card_frame);
        let place = watched(part);
        if let Some(tile) = page.tile.as_ref().filter(|tile| tile.shown) {
            let at = (tile.placed).map_or_else(|| self.watch_tile_frame(page, now).0, |(at, _)| at);
            if self.task_page_live() == Some(page.tab) {
                super::permission::logged_at("task page", &self.task_page_at, page.tab, at);
            }
            let beside = (tile.beside.iter()).filter_map(|(_, at)| *at);
            let tiles: Vec<_> = [at].into_iter().chain(beside).collect();
            let places = self.watch_pane_places(page.tab);
            let places = places.into_iter().map(|(_, place)| place);
            return Some(
                layer
                    .child(self.watch_tile_ground(place, places, &tiles, zoom, cx))
                    .children(self.crash_cards(at, cx))
                    .into_any_element(),
            );
        }
        super::permission::logged_at("task page", &self.task_page_at, page.tab, place);
        let in_place = self.task_page_live() == Some(page.tab);
        if in_place && self.page_fullscreen {
            return Some(layer.into_any_element());
        }
        if in_place {
            let outline = (self.card_left() > 0.).then(|| self.watched_outline(place));
            layer = layer
                .children(outline)
                .child(card(place, self.card_radius(), self.palette.page))
                .children(self.crash_cards(place, cx));
        } else {
            layer = layer.child(self.task_page_picture(page, between(page.thumb, place, zoom), cx));
        }
        Some(layer.into_any_element())
    }

    fn watched_outline(&self, place: Bounds<Pixels>) -> gpui::Div {
        if let Some(area) = &self.task_area {
            area.outlined.set(Some(place));
        }
        let open =
            (!self.task_standing() && self.card_left() == self.width()).then_some(self.right);
        card_outline(place, self.card_radius(), open, self.page_outline_ink())
    }

    fn watch_tile_ground(
        &self,
        place: Bounds<Pixels>,
        panes: impl Iterator<Item = Bounds<Pixels>>,
        tiles: &[Bounds<Pixels>],
        zoom: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let radius = self.card_radius();
        let outline = (!self.page_fullscreen).then(|| self.watched_outline(place).opacity(zoom));
        let cards = panes.map(|pane| card(pane, radius, self.palette.page).opacity(zoom));
        let going_back = self.task_page_going_back();
        let presses = (tiles.iter().filter(|_| !going_back).enumerate()).map(|(index, at)| {
            div()
                .id(("task-page-tile", index))
                .absolute()
                .left(at.left())
                .top(at.top())
                .w(at.size.width)
                .h(at.size.height)
                .occlude()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|shell, _, _, cx| {
                        cx.stop_propagation();
                        shell.press_watch_tile(cx);
                    }),
                )
        });
        div()
            .absolute()
            .size_full()
            .children(outline)
            .children(cards)
            .children(presses)
            .into_any_element()
    }

    fn task_page_picture(
        &self,
        page: &Watched,
        bounds: Bounds<Pixels>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let radius = px(self.card_radius());
        let picture = page.picture.clone().map(|picture| {
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    let drawn = covering(bounds, picture.size());
                    let corners = Corners::all(radius);
                    window
                        .paint_image(bounds, drawn, corners, picture.image(), 0, false)
                        .ok();
                },
            )
            .absolute()
            .size_full()
        });
        div()
            .id("task-page-picture")
            .absolute()
            .left(bounds.left())
            .top(bounds.top())
            .w(bounds.size.width)
            .h(bounds.size.height)
            .rounded(radius)
            .bg(self.palette.page)
            .when(!matches!(page.zoom, Zoom::In(_)), |zooming| {
                zooming.on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|shell, _, _, cx| {
                        cx.stop_propagation();
                        shell.press_task_page(cx);
                    }),
                )
            })
            .children(picture)
            .into_any_element()
    }

    pub(super) fn task_strip_agent(&self) -> Option<SharedString> {
        self.task_card_shown().map(|card| card.agent.clone())
    }

    pub(super) fn task_card_shown(&self) -> Option<&Card> {
        let agent = self.talk_in(self.task_open()?)?;
        self.task_cards.iter().find(|card| card.agent == agent)
    }

    pub(super) fn task_strip_open(&self, tab: u64) -> Option<String> {
        let card = self
            .task_card_shown()
            .filter(|card| card.dot == Dot::Done)?;
        (card.open.iter())
            .find(|(each, _)| *each == tab)
            .map(|(_, site)| format!("Open {site}"))
    }
}

#[cfg(test)]
mod tests;
