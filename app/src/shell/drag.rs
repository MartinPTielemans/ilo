use std::time::Instant;
use std::{collections::HashMap, path::PathBuf, time::Duration};

use gpui::{
    Bounds, Context, DispatchPhase, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    Pixels, Point, Window, canvas, point, prelude::*, px,
};

use super::{
    Closing, Curve, DRAG_START, Drag, Edit, FOLDER_INDENT, HeldRow, LIST_GLIDE, LIST_GLIDE_POWER,
    ListGlide, Opened, PLATE_HEIGHT, PLATE_INSET, PLATE_RADIUS, PRESS_SCALE, PRESS_TIME, Place,
    ROW_HEIGHT, ROW_PITCH, Shape, Shell, Slot, TILE_HEIGHT, TILE_RADIUS, What, files, slots,
    task_cards,
};

const INCOMING: u64 = 0;
const EDGE: f32 = 24.;
pub(super) const EDGE_WAIT: Duration = Duration::from_millis(500);
pub(super) const SPLIT_REST: Duration = Duration::from_millis(800);

impl Shell {
    pub(super) fn move_rows(&mut self, before: HashMap<Slot, f32>, curve: Curve, cx: &gpui::App) {
        let now = self.clock.now();
        let moved = crate::motion::start_at(now, cx);
        let after = self.layout();
        let mut slides: Vec<_> = after
            .iter()
            .filter_map(|(&slot, &top)| {
                let from = before.get(&slot)? + self.slide(slot) - top;
                (from != 0.).then_some((slot, (from, moved, curve)))
            })
            .collect();
        let mut opened = after
            .iter()
            .filter_map(|(&slot, &top)| match slot {
                Slot::Tab(tab) if self.shown_space().is_some_and(|space| space.listed(tab)) => None,
                Slot::Tab(tab) if !before.contains_key(&slot) => Some((top, tab)),
                _ => None,
            })
            .collect::<Vec<_>>();
        if !opened.is_empty() {
            opened.sort_by(|(a, _), (b, _)| a.total_cmp(b));
            let tabs: Vec<u64> = opened.into_iter().map(|(_, tab)| tab).collect();
            let whole = tabs.len() > 1 || tabs.iter().any(|&tab| self.depth(tab) > 0);
            if !whole {
                self.scroll_to_row(tabs[0]);
            }
            if let Curve::Peek = curve {
                let space = self.shown_space();
                for &tab in &tabs {
                    let folder = space.and_then(|space| space.outer_closed(tab));
                    let under = folder.and_then(|folder| after.get(&Slot::Tab(folder)));
                    if let (Some(&under), Some(&top)) = (under, after.get(&Slot::Tab(tab))) {
                        slides.push((Slot::Tab(tab), (under - top, moved, curve)));
                    }
                }
            }
            self.opened = Some(Opened {
                tabs,
                whole,
                start: now,
                curve: match curve {
                    Curve::Peek => Curve::Peek,
                    _ => Curve::Slide,
                },
            });
        }
        for (&slot, &top) in &before {
            let Slot::Tab(tab) = slot else { continue };
            if !after.contains_key(&slot) && !self.favorites.contains(&tab) {
                let space = self.shown_space();
                let folder = space.filter(|space| space.is_folder(tab));
                self.closing.push(Closing {
                    title: self.label(tab),
                    favicon: self.tabs.get(&tab).and_then(|tab| tab.favicon.clone()),
                    icon: self.page(tab).icon.clone(),
                    folder: folder.map(|space| space.is_open(tab)),
                    indent: self.listed_depth(tab) as f32 * FOLDER_INDENT,
                    top: top + self.slide(slot),
                    start: moved,
                });
            }
        }
        let clock = self.clock.clone();
        self.slides
            .retain(|_, (_, start, curve)| curve.at(Self::since_on(&clock, *start)).is_none());
        self.slides.extend(slides);
    }

    pub(super) fn slide(&self, slot: Slot) -> f32 {
        let drag = self.drag.as_ref().filter(|drag| drag.moving);
        if let Some(drag) = drag.filter(|drag| slot == Slot::Tab(drag.tab)) {
            return self.drag_at(drag) - drag.top;
        }
        self.slides.get(&slot).map_or(0., |&(from, start, curve)| {
            curve
                .at(self.since(start))
                .map_or(0., |done| from * (1. - done))
        })
    }

    pub(super) fn drag_at(&self, drag: &Drag) -> f32 {
        let (first, last) = drag.span;
        (self.list_y(drag.pointer.y) - drag.grab.0).clamp(first, last)
    }

    pub(super) fn turning_shape(&self) -> Option<(u64, [f32; 5], f32)> {
        let drag = self
            .drag
            .as_ref()
            .filter(|drag| drag.moving && drag.shape.start.is_some())?;
        if drag.incoming || drag.over_page.is_some() {
            return None;
        }
        let indent = drag.depth as f32 * FOLDER_INDENT;
        let scrolled = f32::from(self.list_scroll.offset().y);
        let row_top = self.drawn_list_top() + scrolled + self.drag_at(drag);
        let row = [
            PLATE_INSET + indent,
            row_top + (ROW_HEIGHT - PLATE_HEIGHT) / 2.,
            self.rows_width() - 2. * PLATE_INSET - indent,
            PLATE_HEIGHT,
            PLATE_RADIUS,
        ];
        let others = self
            .favorites
            .iter()
            .filter(|&&tab| tab != drag.tab)
            .count();
        let width = self.tile_places(others + 1)[0][2];
        let centre = drag.pointer - drag.grab.1;
        let tile = [
            centre.x - width / 2.,
            centre.y - TILE_HEIGHT / 2.,
            width,
            TILE_HEIGHT,
            TILE_RADIUS,
        ];
        let turned = drag.shape.at(self.clock.now());
        let blend = |row: f32, tile: f32| row + (tile - row) * turned;
        let (width, height) = (blend(row[2], tile[2]), blend(row[3], tile[3]));
        let pointer = drag.pointer;
        let held = point(
            blend(pointer.x - row[0], pointer.x - tile[0]),
            blend(pointer.y - row[1], pointer.y - tile[1]),
        );
        let radius = blend(row[4], tile[4]);
        Some((
            drag.tab,
            [
                pointer.x - held.x,
                pointer.y - held.y,
                width,
                height,
                radius,
            ],
            turned,
        ))
    }

    pub(super) fn scroll_to_row(&self, tab: u64) {
        self.scroll_to_slot(Slot::Tab(self.row_of(tab)), &tab.to_string());
    }

    pub(super) fn scroll_to_slot(&self, slot: Slot, what: &str) {
        let Some(&top) = self.layout().get(&slot) else {
            return;
        };
        let top = top + self.tiles_room() - self.fixed_head();
        let height = f32::from(self.list_scroll.bounds().size.height);
        let offset = -f32::from(self.list_scroll.offset().y);
        let scrolled = self.list_glide.get().map_or(offset, |glide| glide.to);
        let to = if top < scrolled {
            top
        } else if top + ROW_PITCH > scrolled + height {
            top + ROW_PITCH - height
        } else {
            return;
        };
        if height > 0. {
            log!("browser: list scrolled to {to} for {what}");
            let glide = ListGlide {
                start: self.clock.now(),
                from: offset,
                to,
                set: offset,
            };
            self.list_glide.set(Some(glide));
        }
    }

    pub(super) fn step_list_glide(&mut self, window: &mut Window) -> bool {
        let Some(glide) = self.list_glide.get() else {
            return false;
        };
        let offset = self.list_scroll.offset();
        if (-f32::from(offset.y) - glide.set).abs() > 0.5 {
            self.list_glide.set(None);
            return false;
        }
        let t = (self.since(glide.start) / LIST_GLIDE).min(1.);
        let at = glide.from + (glide.to - glide.from) * (1. - (1. - t).powi(LIST_GLIDE_POWER));
        self.list_scroll.set_offset(point(offset.x, px(-at)));
        if t < 1. {
            self.list_glide.set(Some(ListGlide { set: at, ..glide }));
            window.request_animation_frame();
        } else {
            self.list_glide.set(None);
        }
        true
    }

    #[cfg(test)]
    pub(super) fn land_list_glide(&self) {
        if let Some(glide) = self.list_glide.get() {
            let start = self.clock.now() - Duration::from_secs_f32(LIST_GLIDE);
            self.list_glide.set(Some(ListGlide { start, ..glide }));
        }
    }

    pub(super) fn list_y(&self, y: f32) -> f32 {
        y - self.drawn_list_top() - f32::from(self.list_scroll.offset().y)
    }

    pub(super) fn fixed_head(&self) -> f32 {
        if self.tiles_scroll() {
            0.
        } else {
            self.list_head()
        }
    }

    pub(super) fn on_fixed_head(&self, y: f32) -> bool {
        (0. ..self.fixed_head()).contains(&(y - self.drawn_list_top()))
    }

    pub(super) fn over_rows(&self, at: Point<f32>) -> bool {
        let rows = self.drawn_list_top()..f32::from(self.viewport.height) - self.list_bottom();
        (0. ..self.width()).contains(&at.x) && rows.contains(&at.y) && !self.on_fixed_head(at.y)
    }

    pub(super) fn dragging(&self) -> Option<Slot> {
        self.drag
            .as_ref()
            .filter(|drag| drag.moving)
            .map(|drag| Slot::Tab(drag.tab))
    }

    pub(super) fn press_row(&mut self, tab: u64, position: Point<Pixels>) {
        self.remove_held = None;
        let pinned = self.pinned().contains(&tab);
        let (pinned_rows, today_rows) = self.rows();
        let rows = if pinned { pinned_rows } else { today_rows };
        let Some(index) = rows.iter().position(|&other| other == tab) else {
            return;
        };
        let top = self.layout()[&Slot::Tab(tab)];
        let pointer = in_sidebar(position, self.sidebar_origin.get());
        let grab = (self.list_y(pointer.y) - top, point(0., 0.));
        self.press(tab, position, Place::List(pinned, index), top, grab);
        self.held_row = Some(HeldRow {
            tab,
            pressed: self.clock.now(),
            let_go: None,
        });
    }

    pub(super) fn press_scale(&self, tab: u64) -> f32 {
        let Some(held) = self.held_row.as_ref().filter(|held| held.tab == tab) else {
            return 1.;
        };
        if self.dragging().is_some() || self.sidebar_scale() != 1. {
            return 1.;
        }
        1. - (1. - PRESS_SCALE) * held.depth(self.clock.now())
    }

    pub(super) fn step_held_row(&mut self, window: &mut Window) {
        let Some(held) = &self.held_row else {
            return;
        };
        let depth = held.depth(self.clock.now());
        match held.let_go {
            _ if self.dragging().is_some() => self.held_row = None,
            Some(_) if depth == 0. => self.held_row = None,
            None if depth == 1. => {}
            _ => window.request_animation_frame(),
        }
    }

    pub(super) fn press_tile(&mut self, tab: u64, position: Point<Pixels>) {
        let Some(index) = self.favorites.iter().position(|&other| other == tab) else {
            return;
        };
        let Some(&[left, top, width]) = self.drawn_tiles().get(&tab) else {
            return;
        };
        let pointer = in_sidebar(position, self.sidebar_origin.get());
        let centre = point(left + width / 2., self.tiles_top() + top + TILE_HEIGHT / 2.);
        let grab = (ROW_HEIGHT / 2., pointer - centre);
        self.press(tab, position, Place::Favorite(index), 0., grab);
    }

    fn press(
        &mut self,
        tab: u64,
        position: Point<Pixels>,
        from: Place,
        top: f32,
        grab: (f32, Point<f32>),
    ) {
        if self
            .drag
            .as_ref()
            .is_some_and(|drag| drag.dropped || drag.held)
        {
            return;
        }
        log!("browser: pressed {tab}");
        let origin = self.sidebar_origin.get();
        self.dragged = false;
        self.drag = Some(Drag {
            tab,
            incoming: tab == INCOMING,
            press: position,
            origin,
            pointer: in_sidebar(position, origin),
            grab,
            top,
            moving: false,
            span: (top, top),
            from,
            to: from,
            from_depth: self.depth(tab),
            depth: self.depth(tab),
            line: None,
            resting: None,
            onto: None,
            onto_card: None,
            dropped: false,
            over_page: None,
            shape: Shape::new(matches!(from, Place::Favorite(_))),
            held: false,
            space: self.space,
            edge: None,
            paged: None,
            on_space_button: None,
            space_menu: false,
            alt_click: false,
        });
    }

    pub(super) fn alt_press_list_row(
        &mut self,
        tab: u64,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.end_hovers(cx);
        self.press_row(tab, position);
        if let Some(drag) = self
            .drag
            .as_mut()
            .filter(|drag| drag.tab == tab && !drag.moving)
        {
            drag.alt_click = true;
        } else if !self.alt_press_row(tab, cx) {
            self.show_row(tab, cx);
        }
    }

    pub(super) fn drag_to(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(drag) = self
            .drag
            .as_ref()
            .filter(|drag| !drag.dropped && !drag.held)
        else {
            return;
        };
        let (moved, incoming) = (position - drag.press, drag.incoming);
        if !drag.moving && !incoming && moved.x.abs().max(moved.y.abs()) < px(DRAG_START) {
            return;
        }
        if !incoming && self.drag_out_of_window(position, cx) {
            return;
        }
        let Some(drag) = &self.drag else {
            return;
        };
        let pointer = in_sidebar(position, drag.origin);
        self.watch_edge(pointer.x, position, cx);
        if !incoming && self.drag_over_page(position, cx) {
            if let Some(drag) = &mut self.drag {
                drag.resting = None;
                drag.onto = None;
                drag.line = None;
            }
            return;
        }
        let Some(drag) = &self.drag else {
            return;
        };
        let (tab, to, grab, span, kept_depth) =
            (drag.tab, drag.to, drag.grab, drag.span, drag.depth);
        let (from, from_depth) = (drag.from, drag.from_depth);
        let moved_in = (pointer.x - in_sidebar(drag.press, drag.origin).x) / FOLDER_INDENT;
        let wants = match incoming {
            true => 0,
            false => (drag.from_depth as f32 + moved_in).round().max(0.) as usize,
        };
        let others = |rows: Vec<u64>| rows.into_iter().filter(|&other| other != tab).collect();
        let (pinned, today) = self.rows();
        let (pinned, today): (Vec<u64>, Vec<u64>) = (others(pinned), others(today));
        let favorites = self.favorites.iter().filter(|&&other| other != tab).count();
        let folder = self.is_folder_anywhere(tab);
        let away = drag.space != self.space;
        let over_favorites = !incoming
            && !away
            && !folder
            && self.has_room_for(tab)
            && pointer.y < self.list_top_with(favorites + 1) - self.tiles_scrolled();
        let mut depth = 0;
        let (place, span, line) = if over_favorites {
            let centre = pointer - grab.1;
            let places = self.tile_places(favorites + 1);
            let distance = |index: &usize| {
                let [left, top, width] = places[*index];
                let x = left + width / 2. - centre.x;
                let y = self.tiles_top() + top + TILE_HEIGHT / 2. - centre.y;
                x * x + y * y
            };
            let index = (0..places.len()).min_by(|a, b| distance(a).total_cmp(&distance(b)));
            depth = kept_depth;
            (Place::Favorite(index.unwrap_or(0)), span, None)
        } else {
            let today_folder = self.spaces.iter().any(|space| space.today_folder(tab));
            let fits = |&gap: &usize| {
                (!away || (gap == pinned.len() && !today_folder))
                    && self.gap_depths(&pinned, gap, tab).is_some()
            };
            let places = (0..=pinned.len()).filter(fits).map(|index| (true, index));
            let in_today = |&index: &usize| match (away, folder) {
                (true, _) => index == 0 && (!folder || today_folder),
                (false, false) => true,
                (false, true) => {
                    self.crosses_into_today(tab)
                        && self
                            .gap_depths(&today, index, tab)
                            .is_some_and(|(low, _)| low == 0)
                }
            };
            let today_places = (0..=today.len()).filter(in_today);
            let places = places.chain(today_places.map(|index| (false, index)));
            let layouts: Vec<_> = places
                .map(|(in_pinned, index)| {
                    let (mut pinned, mut today) = (pinned.clone(), today.clone());
                    let tabs = if in_pinned { &mut pinned } else { &mut today };
                    tabs.insert(index, tab);
                    let blocks = (self.shown_space())
                        .map(|space| space.live_blocks(&pinned))
                        .unwrap_or_default();
                    let cards = (self.shown_space())
                        .map(|space| task_cards::blocks(&space.placed, &today))
                        .unwrap_or_default();
                    let layout = slots(self.list_head(), &pinned, &blocks, &today, &cards);
                    ((in_pinned, index), layout[&Slot::Tab(tab)], layout)
                })
                .collect();
            let (first, last) = (layouts[0].1, layouts[layouts.len() - 1].1);
            let span = (first.min(last), first.max(last));
            let held = match incoming {
                true => -(ROW_PITCH - ROW_HEIGHT) / 2.,
                false => grab.0,
            };
            let at = (self.list_y(pointer.y) - held).clamp(span.0, span.1);
            let Some(((in_pinned, index), _, _)) = layouts
                .into_iter()
                .min_by(|a, b| (a.1 - at).abs().total_cmp(&(b.1 - at).abs()))
            else {
                return;
            };
            if in_pinned && let Some((low, high)) = self.gap_depths(&pinned, index, tab) {
                depth = wants.clamp(low, high);
            }
            if !in_pinned
                && !folder
                && !away
                && let Some((low, high)) = self.gap_depths(&today, index, tab)
            {
                depth = wants.clamp(low, high);
            }
            let place = Place::List(in_pinned, index);
            let line = self.line_at(&pinned, &today, place);
            let stays = place == from && depth == from_depth && !away;
            (place, span, line.filter(|_| !stays))
        };
        let paging = self.drag.as_ref().is_some_and(|drag| drag.edge.is_some());
        let space_menu = self.drag.as_ref().is_some_and(|drag| drag.space_menu);
        let rests = !incoming
            && !over_favorites
            && !paging
            && !away
            && !space_menu
            && self.over_rows(pointer);
        let middle = rests.then(|| self.split_onto(tab, pointer.y)).flatten();
        let resting = self
            .drag
            .as_ref()
            .and_then(|drag| drag.resting.as_ref().map(|rest| rest.0));
        if middle != resting {
            let rest = middle.map(|row| {
                let wait = cx.spawn(async move |shell, cx| {
                    cx.background_executor().timer(SPLIT_REST).await;
                    shell
                        .update(cx, |shell, cx| shell.rested_onto(row, cx))
                        .ok();
                });
                (row, wait)
            });
            if let Some(drag) = &mut self.drag {
                drag.resting = rest;
            }
        }
        let was_onto = self.drag.as_ref().and_then(|drag| drag.onto);
        let onto = was_onto.filter(|&(row, _)| middle == Some(row));
        let onto = onto.map(|(row, _)| (row, self.left_half(row, pointer.x)));
        let was_card = self.drag.as_ref().and_then(|drag| drag.onto_card);
        let card = (!incoming && !over_favorites && !away)
            .then(|| self.card_taking_back(tab, pointer.y))
            .flatten();
        let onto = onto.filter(|_| card.is_none());
        let (place, line) = if onto.is_some() || card.is_some() {
            (to, None)
        } else {
            (place, line)
        };
        if let Some(drag) = &mut self.drag {
            drag.moving = true;
            drag.pointer = pointer;
            drag.span = span;
            drag.depth = depth;
            drag.line = line;
            drag.onto = onto;
            drag.onto_card = card;
            drag.shape.turn(
                over_favorites,
                crate::motion::start_at(self.clock.now(), cx),
            );
        }
        match onto {
            Some((row, left)) if onto != was_onto => {
                log!("browser: drop onto {row} {}", side(left))
            }
            None if was_onto.is_some() => log!("browser: drop onto none"),
            _ => {}
        }
        if card != was_card {
            match card {
                Some(n) => log!("browser: drop onto task {n}"),
                None => log!("browser: drop onto task none"),
            }
            self.drag_detent(cx);
        }
        let entered = incoming && to == Place::List(false, usize::MAX);
        if (place != to || depth != kept_depth || onto != was_onto) && !entered {
            self.drag_detent(cx);
        }
        if place != to {
            match place {
                Place::List(true, index) if line.is_some() => {
                    log!("browser: drop line in pinned {index}")
                }
                Place::List(false, index) if line.is_some() => {
                    log!("browser: drop line in today {index}")
                }
                _ => {}
            }
            let tiles = self.drawn();
            if let Some(drag) = &mut self.drag {
                drag.to = place;
            }
            self.move_tiles(tiles, Curve::Room, cx);
        }
        cx.notify();
    }

    fn watch_edge(&mut self, x: f32, position: Point<Pixels>, cx: &mut Context<Self>) {
        let width = self.width();
        let right = x > width - EDGE && x <= width && !self.on_space_button(position);
        let side = (x < EDGE).then_some(false).or(right.then_some(true));
        let Some(drag) = &self.drag else {
            return;
        };
        let movable = self.moving_to_spaces(drag);
        let side = side.filter(|_| movable && self.edge_space(side == Some(true)).is_some());
        if drag.edge.map(|(right, _)| right) == side {
            return;
        }
        let edge = side.map(|right| (right, Instant::now()));
        if let Some(drag) = &mut self.drag {
            drag.edge = edge;
        }
        if let Some((_, since)) = edge {
            self.page_drag_after(since, cx);
        }
    }

    pub(super) fn moving_to_spaces(&self, drag: &Drag) -> bool {
        let tab = drag.tab;
        !drag.incoming
            && !self.favorites.contains(&tab)
            && self.panes(tab).len() == 1
            && !self.one_space()
    }

    fn edge_space(&self, right: bool) -> Option<u64> {
        let index = self
            .spaces
            .iter()
            .position(|space| space.id == self.space)?;
        let index = if right {
            index + 1
        } else {
            index.checked_sub(1)?
        };
        self.spaces
            .get(index)
            .filter(|space| space.agent.is_empty())
            .map(|space| space.id)
    }

    fn page_drag_after(&self, since: Instant, cx: &mut Context<Self>) {
        cx.spawn(async move |shell, cx| {
            cx.background_executor().timer(EDGE_WAIT).await;
            shell
                .update(cx, |shell, cx| {
                    let held = shell.drag.as_ref().filter(|drag| drag.moving);
                    let edge = held.and_then(|drag| drag.edge);
                    let Some((right, _)) = edge.filter(|&(_, at)| at == since) else {
                        return;
                    };
                    let Some(space) = shell.edge_space(right) else {
                        return;
                    };
                    let now = Instant::now();
                    if let Some(drag) = &mut shell.drag {
                        drag.edge = Some((right, now));
                        drag.paged = Some(space);
                    }
                    log!("browser: drag paged to space {space}");
                    shell.drag_detent(cx);
                    shell.show_space(space, cx);
                    shell.page_drag_after(now, cx);
                })
                .ok();
        })
        .detach();
    }

    fn rested_onto(&mut self, row: u64, cx: &mut Context<Self>) {
        let resting = |drag: &&mut Drag| drag.resting.as_ref().is_some_and(|rest| rest.0 == row);
        let x = self.drag.as_ref().map_or(0., |drag| drag.pointer.x);
        let left = self.left_half(row, x);
        let Some(drag) = self
            .drag
            .as_mut()
            .filter(|drag| !drag.dropped && !drag.held && drag.over_page.is_none())
            .filter(resting)
        else {
            return;
        };
        drag.onto = Some((row, left));
        drag.line = None;
        log!("browser: drop onto {row} {}", side(left));
        self.drag_detent(cx);
        cx.notify();
    }

    fn left_half(&self, row: u64, x: f32) -> bool {
        let left = PLATE_INSET + self.listed_depth(row) as f32 * FOLDER_INDENT;
        x < (left + self.rows_width() - PLATE_INSET) / 2.
    }

    fn split_onto(&self, tab: u64, y: f32) -> Option<u64> {
        if self.is_folder_anywhere(tab) || self.panes(tab).len() > 1 {
            return None;
        }
        let y = self.list_y(y);
        self.layout().into_iter().find_map(|(slot, top)| {
            let Slot::Tab(row) = slot else {
                return None;
            };
            let middle = top + ROW_HEIGHT / 3. <= y && y <= top + ROW_HEIGHT * 2. / 3.;
            let room = !self.is_folder(row) && self.panes(row).len() < super::MAX_PANES;
            (row != tab && middle && room).then_some(row)
        })
    }

    fn card_taking_back(&self, tab: u64, y: f32) -> Option<u64> {
        let y = self.list_y(y);
        let layout = self.layout();
        let space = self.shown_space()?;
        space.placed.iter().find_map(|placed| {
            let top = *layout.get(&Slot::Task(placed.n))?;
            let over = top <= y && y <= top + placed.room;
            let kept = (self.task_cards.iter())
                .any(|card| card.agent == placed.agent && card.kept.contains(&tab));
            (over && kept).then_some(placed.n)
        })
    }

    fn give_back_to_card(&mut self, n: u64, tab: u64, cx: &mut Context<Self>) {
        let agent = (self.shown_space())
            .and_then(|space| space.placed.iter().find(|placed| placed.n == n))
            .map(|placed| placed.agent.clone());
        if let Some(agent) = agent {
            log!("browser: dragged {tab} onto task {agent}");
            let action = crate::agents::task::TaskAction::GiveBack(tab);
            self.browser.task(agent, action, cx);
        }
    }

    fn line_at(&self, pinned: &[u64], today: &[u64], place: Place) -> Option<f32> {
        let Place::List(in_pinned, index) = place else {
            return None;
        };
        let above = match (in_pinned, index.checked_sub(1)) {
            (true, at) => at.map(|at| Slot::Tab(pinned[at])),
            (false, at) => Some(at.map_or(Slot::NewTab, |at| Slot::Tab(today[at]))),
        };
        let layout = self.layout();
        let head = self.list_head();
        let below = above.map_or(Some(head), |slot| Some(layout.get(&slot)? + ROW_PITCH))?;
        Some(below - (ROW_PITCH - ROW_HEIGHT) / 2.)
    }

    fn drag_detent(&self, cx: &mut Context<Self>) {
        log!("browser: detent");
        self.browser.detent(cx);
    }

    pub(super) fn drop_row(&mut self, cx: &mut Context<Self>) {
        self.drop_row_with(false, cx);
    }

    pub(super) fn drop_row_with(&mut self, alt: bool, cx: &mut Context<Self>) {
        if let Some(held) = self.held_row.as_mut().filter(|held| held.let_go.is_none()) {
            held.let_go = Some(self.clock.now());
            cx.notify();
        }
        if self.drop_on_space_menu(cx) || self.drop_over_page(cx) {
            return;
        }
        let Some(drag) = self.drag.as_mut().filter(|drag| !drag.dropped) else {
            return;
        };
        if !drag.moving {
            let alt_click = drag.alt_click.then_some(drag.tab);
            self.drag = None;
            self.unchoose(cx);
            if let Some(tab) = alt_click
                && !self.alt_press_row(tab, cx)
            {
                self.show_row(tab, cx);
            }
            return;
        }
        self.dragged = true;
        if drag.shape.start.is_some() {
            drag.held = true;
            drag.resting = None;
            return;
        }
        let (tab, to, drag_depth) = (drag.tab, drag.to, drag.depth);
        if drag.space != self.space {
            let space = self.space;
            self.drag = None;
            self.retip = true;
            if let Place::List(pin, _) = to {
                let list = if pin { "pinned" } else { "today" };
                log!("browser: dragged {tab} to space {space} {list}");
                self.move_to_space(tab, space, pin, cx);
            }
            cx.notify();
            return;
        }
        if let Some(n) = drag.onto_card {
            self.settle_drag(cx);
            self.give_back_to_card(n, tab, cx);
            cx.notify();
            return;
        }
        if let Some((with, left)) = drag.onto {
            log!("browser: dragged {tab} onto {with}");
            self.settle_drag(cx);
            self.join_split(tab, with, left, false, cx);
            cx.notify();
            return;
        }
        let listed = matches!((drag.from, to), (Place::List(..), Place::List(..)));
        if alt && listed && self.panes(tab).len() == 1 && !self.is_folder(tab) {
            self.settle_drag(cx);
            self.putting_back = true;
            self.drop_copy(tab, to, drag_depth, cx);
            cx.notify();
            return;
        }
        let kept = match to {
            Place::List(true, gap) => {
                let (rows, _) = self.rows();
                let rows: Vec<u64> = rows.into_iter().filter(|&row| row != tab).collect();
                let (folder, _) = self.pinned_place(&rows, gap, drag_depth, tab, false);
                let space = self.shown_space();
                space.is_some_and(|space| space.listed(tab) && space.folder_of(tab) == folder)
            }
            _ => false,
        };
        let carried = self.chosen_with(tab);
        let Some(drag) = self.drag.as_mut() else {
            return;
        };
        let favorite = matches!(to, Place::Favorite(_));
        let stayed = drag.to == drag.from && (favorite || drag.depth == drag.from_depth);
        if kept || stayed && carried.is_empty() {
            self.settle_drag(cx);
            self.putting_back = true;
        } else {
            drag.dropped = true;
            match to {
                Place::List(pinned, gap) if !carried.is_empty() => {
                    self.move_chosen_to(carried, tab, pinned, gap, drag_depth, cx);
                }
                Place::Favorite(index) => {
                    log!("browser: dragged {tab} to favorites {index}");
                    self.favorite_tab(tab, index, cx);
                }
                Place::List(true, gap) => {
                    let (rows, _) = self.rows();
                    let rows: Vec<u64> = rows.into_iter().filter(|&row| row != tab).collect();
                    let (folder, index) = self.pinned_place(&rows, gap, drag_depth, tab, false);
                    match folder {
                        0 => log!("browser: dragged {tab} to pinned {gap}"),
                        _ => log!("browser: dragged {tab} to folder {folder} {index}"),
                    }
                    self.move_tab_to(tab, true, folder, index, cx);
                }
                Place::List(false, gap) => {
                    let (_, rows) = self.rows();
                    let rows: Vec<u64> = rows.into_iter().filter(|&row| row != tab).collect();
                    let (folder, index) = self.today_place(&rows, gap, drag_depth, tab, false);
                    match folder {
                        0 => log!("browser: dragged {tab} to today {gap}"),
                        _ => log!("browser: dragged {tab} to today folder {folder} {index}"),
                    }
                    self.move_tab_to(tab, false, folder, index, cx);
                }
            }
        }
        cx.notify();
    }

    pub fn drag_in(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) -> bool {
        let busy = self.sidebar_hidden || self.library_open || self.swipe.is_some();
        let other = self
            .drag
            .as_ref()
            .is_some_and(|drag| !drag.incoming || drag.dropped);
        if busy || other || !self.list_scroll.bounds().contains(&position) {
            self.drag_away(cx);
            return false;
        }
        if self.drag.is_none() {
            let grab = (ROW_HEIGHT / 2., point(0., 0.));
            self.press(INCOMING, position, Place::List(false, usize::MAX), 0., grab);
            if let Some(drag) = &mut self.drag {
                drag.origin = Point::default();
                drag.moving = true;
            }
        }
        self.drag_to(position, cx);
        true
    }

    fn drag_out_of_window(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) -> bool {
        let size = self.viewport;
        let outside = size.width > px(0.)
            && size.height > px(0.)
            && (position.x < px(0.)
                || position.y < px(0.)
                || position.x >= size.width
                || position.y >= size.height);
        let Some(drag) = self.drag.as_ref().filter(|_| outside) else {
            return false;
        };
        let tab = drag.tab;
        let listed = matches!(drag.from, Place::List(..)) && !self.sidebar_hidden;
        let own = self.private || self.little.is_some();
        if !listed || own || self.is_folder(tab) || self.panes(tab).len() != 1 {
            return false;
        }
        let top = f32::from(drag.press.y) - drag.grab.0;
        let left = f32::from(drag.origin.x);
        let row = Bounds {
            origin: point(px(left), px(top)),
            size: gpui::size(px(self.width()), px(ROW_HEIGHT)),
        };
        let grab = point(f32::from(drag.press.x) - left, drag.grab.0);
        let press = point(f32::from(drag.press.x), f32::from(drag.press.y));
        if !self.browser.drag_tab(tab, row, grab, cx) {
            return false;
        }
        log!("browser: tab {tab} window drag");
        self.window_drag = Some(WindowDrag { tab, press });
        if let Some(drag) = &mut self.drag {
            drag.moving = true;
        }
        self.cancel_drag(cx);
        true
    }

    pub fn window_drag_ended(&mut self, tab: u64, ended: WindowDragEnd, cx: &mut Context<Self>) {
        let Some(drag) = self.window_drag.take_if(|drag| drag.tab == tab) else {
            return;
        };
        match ended {
            WindowDragEnd::Taken => log!("browser: tab {tab} window drag taken"),
            WindowDragEnd::LetGo(at) => {
                log!("browser: tab {tab} window drag to a new window");
                self.browser.tab_to_new_window(tab, at, drag.press, cx);
            }
            WindowDragEnd::Cancelled => {
                log!("browser: tab {tab} window drag cancelled");
                return;
            }
        }
        if self.selected == tab
            && let Some(before) = self.tab_used_before(tab)
        {
            self.browser.select(before, cx);
        }
        cx.notify();
    }

    fn tab_used_before(&self, tab: u64) -> Option<u64> {
        let (pinned, today) = self.rows();
        let listed = |other: &u64| pinned.contains(other) || today.contains(other);
        self.recent
            .iter()
            .copied()
            .find(|&other| other != tab && listed(&other))
    }

    pub fn drag_tab_in(
        &mut self,
        position: Point<Pixels>,
        tab: u64,
        cx: &mut Context<Self>,
    ) -> bool {
        let _ = tab;
        !self.private && self.little.is_none() && self.drag_in(position, cx)
    }

    pub fn drop_tab_in(
        &mut self,
        position: Point<Pixels>,
        tab: u64,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.drag_tab_in(position, tab, cx) {
            return false;
        }
        let Some(drag) = &self.drag else {
            return false;
        };
        let (to, depth) = (drag.to, drag.depth);
        let (pinned, today) = self.rows();
        let here = pinned.contains(&tab) || today.contains(&tab);
        let (in_pinned, folder, index) = match to {
            Place::List(true, gap) => {
                let (folder, index) = self.pinned_place(&pinned, gap, depth, INCOMING, false);
                let above = folder == 0 && pinned.iter().take(gap).any(|&row| row == tab);
                (true, folder, index - usize::from(above))
            }
            Place::List(false, gap) => {
                let (_, index) = self.today_place(&today, gap, 0, tab, false);
                (false, 0, index)
            }
            Place::Favorite(_) => return false,
        };
        let from = self.browser.tab_window(tab);
        let profile_of = |space: u64| {
            (self.spaces.iter())
                .find(|each| each.id == space)
                .map(|each| each.profile)
        };
        let its_space = (self.spaces.iter())
            .find(|each| each.pinned.contains(&tab) || each.today.contains(&tab))
            .map(|each| each.id);
        if !here && its_space.is_some_and(|its| profile_of(its) != profile_of(self.space)) {
            log!("browser: tab {tab} dropped from window {from} into another profile's space");
            self.window_drag.take_if(|drag| drag.tab == tab);
            self.settle_drag(cx);
            let space = self.space;
            self.move_to_space(tab, space, in_pinned, cx);
            cx.notify();
            return true;
        }
        let from_here = self.window_drag.take_if(|drag| drag.tab == tab).is_some();
        let back = self.put_back(tab);
        let returned = (!from_here && from != 0).then_some(Edit::Return {
            tab,
            window: from,
            close: false,
        });
        if !here {
            (self.browser).move_to_space(tab, self.space, &|tab| self.url(tab), cx);
        }
        self.browser.move_tab(tab, in_pinned, folder, index, cx);
        self.browser.select(tab, cx);
        let list = if in_pinned { "pinned" } else { "today" };
        log!("browser: tab {tab} dropped from window {from} in {list} {index}");
        let edits: Vec<Edit> = back.into_iter().chain(returned).collect();
        let edit = match edits.len() {
            0 => None,
            1 => edits.into_iter().next(),
            _ => Some(Edit::Many(edits)),
        };
        self.keep(What::MOVE_TO_WINDOW, edit, cx);
        if let Some(drag) = self.drag.as_mut() {
            drag.tab = tab;
            drag.dropped = true;
        }
        cx.notify();
        true
    }

    pub fn came_by_window_drag(&mut self, tab: u64, from: u64, cx: &mut Context<Self>) {
        let edit = Edit::Return {
            tab,
            window: from,
            close: true,
        };
        self.keep(What::MOVE_TO_WINDOW, Some(edit), cx);
    }

    pub fn drag_away(&mut self, cx: &mut Context<Self>) {
        if self
            .drag
            .as_ref()
            .is_some_and(|drag| drag.incoming && !drag.dropped)
        {
            self.settle_drag(cx);
            cx.notify();
        }
    }

    pub fn drop_in(
        &mut self,
        position: Point<Pixels>,
        urls: &[String],
        cx: &mut Context<Self>,
    ) -> bool {
        if urls.is_empty() || !self.drag_in(position, cx) {
            return false;
        }
        let Some(drag) = &self.drag else {
            return false;
        };
        let (pinned, today) = self.rows();
        let (in_pinned, folder, index) = match drag.to {
            Place::List(true, gap) => {
                let (folder, index) = self.pinned_place(&pinned, gap, drag.depth, INCOMING, false);
                (true, folder, index)
            }
            Place::List(false, gap) => {
                let (_, index) = self.today_place(&today, gap, 0, INCOMING, true);
                (false, 0, index)
            }
            Place::Favorite(_) => return false,
        };
        let count = urls.len();
        match (in_pinned, folder) {
            (false, _) => log!("browser: dropped {count} in today {index}"),
            (true, 0) => log!("browser: dropped {count} in pinned {index}"),
            (true, _) => log!("browser: dropped {count} in folder {folder} {index}"),
        }
        let (folders, urls): (Vec<&String>, Vec<&String>) = urls
            .iter()
            .partition(|url| files::folder_path(url).is_some());
        let urls: Vec<String> = urls.into_iter().cloned().collect();
        let folders: Vec<PathBuf> = folders
            .into_iter()
            .filter_map(|url| files::file_path(url))
            .collect();
        let tab = match urls.is_empty() {
            true => 0,
            false => self.browser.open_at(&urls, in_pinned, folder, index, cx),
        };
        let made = !folders.is_empty();
        match in_pinned {
            true => self.add_folders(folders, folder, index + urls.len(), cx),
            false => self.add_folders(folders, 0, usize::MAX, cx),
        }
        match self.drag.as_mut().filter(|_| tab != 0) {
            Some(drag) => {
                drag.tab = tab;
                drag.dropped = true;
            }
            None => self.settle_drag(cx),
        }
        cx.notify();
        tab != 0 || made
    }

    fn gap_depths(&self, rows: &[u64], gap: usize, dragged: u64) -> Option<(usize, usize)> {
        let space = self.shown_space()?;
        let above = gap.checked_sub(1).map(|at| rows[at]);
        let below = rows.get(gap).copied();
        let inside = |row: u64| space.holders(row).any(|folder| folder == dragged);
        if below.is_some_and(inside) {
            return None;
        }
        let low = below.map_or(0, |row| space.depth(row));
        let high = match above {
            None => 0,
            Some(row) if inside(row) => space.depth(dragged),
            Some(row) => space.depth(row) + space.is_folder(row) as usize,
        };
        Some((low, high.max(low)))
    }

    fn today_place(
        &self,
        rows: &[u64],
        gap: usize,
        depth: usize,
        dragged: u64,
        copy: bool,
    ) -> (u64, usize) {
        let Some(space) = self.shown_space() else {
            return (0, gap);
        };
        let folder = match gap.checked_sub(1).map(|at| rows[at]) {
            Some(row) if depth > 0 && space.is_folder(row) => row,
            Some(row) if depth > 0 => space.folder_of(row),
            _ => 0,
        };
        let below = rows.get(gap).and_then(|&row| match space.is_folder(row) {
            true => space
                .today
                .iter()
                .copied()
                .find(|&tab| space.folder_of(tab) == row),
            false => Some(space.panes(row)[0]),
        });
        let moved = |tab: &u64| {
            !copy && (space.panes(dragged).contains(tab) || space.folder_of(*tab) == dragged)
        };
        let above: Vec<u64> = (space.today.iter().copied())
            .take_while(|&tab| Some(tab) != below)
            .filter(|tab| !moved(tab))
            .collect();
        match (space.is_folder(dragged), folder) {
            (true, _) => (0, space.today_rows_in(&above)),
            (false, 0) => (0, above.len()),
            (false, folder) => {
                let index = above
                    .iter()
                    .filter(|&&tab| space.folder_of(tab) == folder)
                    .count();
                (folder, index)
            }
        }
    }

    fn crosses_into_today(&self, folder: u64) -> bool {
        let Some(space) = self.shown_space() else {
            return false;
        };
        space.today_folder(folder)
            || (!space.folders.live.contains_key(&folder)
                && (space.pinned.iter()).any(|&row| {
                    !space.is_folder(row) && space.holders(row).any(|each| each == folder)
                }))
    }

    fn drop_copy(&mut self, tab: u64, to: Place, depth: usize, cx: &mut Context<Self>) {
        let (pinned_rows, today_rows) = self.rows();
        let (pinned, folder, index) = match to {
            Place::List(true, gap) => {
                let rows: Vec<u64> = pinned_rows.into_iter().filter(|&row| row != tab).collect();
                let (folder, index) = self.pinned_place(&rows, gap, depth, tab, true);
                (true, folder, index)
            }
            Place::List(false, gap) => {
                let rows: Vec<u64> = today_rows.into_iter().filter(|&row| row != tab).collect();
                let (folder, index) = self.today_place(&rows, gap, depth, tab, true);
                (false, folder, index)
            }
            Place::Favorite(_) => return,
        };
        let copy = self.browser.duplicate(tab, cx);
        if copy == 0 {
            return;
        }
        let list = if pinned { "pinned" } else { "today" };
        log!("browser: dragged {tab} copy {copy} to {list} {folder} {index}");
        self.browser.move_tab(copy, pinned, folder, index, cx);
        self.keep(What::DUPLICATE, Some(Edit::Close(vec![copy])), cx);
    }

    fn pinned_place(
        &self,
        rows: &[u64],
        gap: usize,
        depth: usize,
        dragged: u64,
        copy: bool,
    ) -> (u64, usize) {
        let panes = match (copy, self.shown_space()) {
            (false, Some(space)) => space.panes(dragged),
            _ => super::PaneList::default(),
        };
        self.pinned_place_without(rows, gap, depth, &panes)
    }

    pub(super) fn pinned_place_without(
        &self,
        rows: &[u64],
        gap: usize,
        depth: usize,
        leaving: &[u64],
    ) -> (u64, usize) {
        let Some(space) = self.shown_space() else {
            return (0, gap);
        };
        let above = gap.checked_sub(1).map(|at| rows[at]);
        let folder = match above {
            _ if depth == 0 => 0,
            Some(row) if space.is_folder(row) && depth == space.depth(row) + 1 => row,
            Some(row) => space
                .holders(row)
                .nth(space.depth(row) - depth)
                .unwrap_or(0),
            None => 0,
        };
        let before = rows
            .get(gap)
            .copied()
            .filter(|&row| space.folder_of(row) == folder && !space.listed(row));
        let index = space
            .pinned
            .iter()
            .take_while(|&&row| Some(row) != before)
            .filter(|&&row| space.folder_of(row) == folder && !leaving.contains(&row))
            .count();
        (folder, index)
    }

    pub(super) fn cancel_drag(&mut self, cx: &mut Context<Self>) -> bool {
        if !self
            .drag
            .as_ref()
            .is_some_and(|drag| drag.moving && !drag.dropped && !drag.held)
        {
            return false;
        }
        self.dragged = true;
        let back = self
            .drag
            .as_ref()
            .and_then(|drag| drag.over_page.as_ref()?.back());
        self.settle_drag(cx);
        self.show_back(back, cx);
        self.putting_back = true;
        cx.notify();
        true
    }

    pub(super) fn settle_drag(&mut self, cx: &gpui::App) {
        let tiles = self.drawn();
        self.move_rows(self.layout(), Curve::Slide, cx);
        self.drag = None;
        self.retip = true;
        self.move_tiles(tiles, Curve::Slide, cx);
    }

    pub(super) fn end_drag(&mut self, favorites: bool) -> bool {
        let Some(drag) = &self.drag else {
            return false;
        };
        if !drag.dropped && drag.space != self.space {
            return false;
        }
        if !drag.dropped {
            let moving = drag.moving;
            if !favorites && self.carry_drag() {
                return false;
            }
            self.dragged |= moving;
            self.putting_back |= moving;
            self.drag = None;
            self.retip = true;
            return true;
        }
        let tab = drag.tab;
        let in_favorites = self.favorites.contains(&tab);
        let in_space = self
            .shown_space()
            .is_some_and(|space| space.pinned.contains(&tab) || space.today.contains(&tab));
        let landed = match (drag.from, drag.to) {
            (Place::Favorite(_), Place::Favorite(_)) => favorites,
            (Place::List(..), Place::List(..)) => !favorites,
            (_, Place::Favorite(_)) => in_favorites && !in_space,
            (_, Place::List(..)) => in_space && !in_favorites,
        };
        if !landed {
            return false;
        }
        self.drag = None;
        self.retip = true;
        true
    }

    fn carry_drag(&mut self) -> bool {
        let Some((tab, Place::List(in_pinned, _))) =
            self.drag.as_ref().map(|drag| (drag.tab, drag.from))
        else {
            return false;
        };
        let (pinned, today) = self.rows();
        let rows = if in_pinned { pinned } else { today };
        let (Some(index), Some(&top)) = (
            rows.iter().position(|&row| row == tab),
            self.layout().get(&Slot::Tab(tab)),
        ) else {
            return false;
        };
        let depth = self.depth(tab);
        let Some(drag) = &mut self.drag else {
            return false;
        };
        drag.from = Place::List(in_pinned, index);
        drag.from_depth = depth;
        drag.top = top;
        if !drag.moving {
            (drag.to, drag.depth) = (drag.from, depth);
        }
        true
    }

    pub(super) fn drag_position(&self) -> Option<Point<Pixels>> {
        let held = |drag: &&Drag| drag.moving && !drag.dropped && drag.space == self.space;
        let drag = self.drag.as_ref().filter(held)?;
        Some(drag.origin + point(px(drag.pointer.x), px(drag.pointer.y)))
    }

    pub(super) fn press_listener(&self) -> impl IntoElement + use<> {
        let origin = self.sidebar_origin.clone();
        canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                window.on_mouse_event(move |_: &MouseDownEvent, phase, _, _| {
                    if phase == DispatchPhase::Capture {
                        origin.set(bounds.origin);
                    }
                });
            },
        )
        .absolute()
        .size_full()
    }

    pub(super) fn drag_listeners(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let shell = cx.weak_entity();
        canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                let moved = shell.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture {
                        moved
                            .update(cx, |shell, cx| {
                                shell.forget_moved();
                                shell.drag_to(event.position, cx);
                                shell.drag_over_space_button(event.position, window, cx);
                            })
                            .ok();
                    }
                });
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                        let alt = event.modifiers.alt;
                        shell
                            .update(cx, |shell, cx| shell.drop_row_with(alt, cx))
                            .ok();
                    }
                });
            },
        )
        .absolute()
        .size_0()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WindowDragEnd {
    Taken,
    LetGo(Option<Point<f32>>),
    Cancelled,
}

pub(super) struct WindowDrag {
    tab: u64,
    press: Point<f32>,
}

pub fn dropped_urls<'a>(
    items: impl IntoIterator<Item = (&'a str, bool)>,
    search: impl Fn(&str) -> Option<String>,
) -> Vec<String> {
    fn scheme(url: &str) -> Option<&str> {
        let (scheme, _) = url.split_once(':')?;
        let mut letters = scheme.chars();
        let named = letters.next().is_some_and(|c| c.is_ascii_alphabetic())
            && letters.all(|c| c.is_ascii_alphanumeric() || "+-.".contains(c));
        named.then_some(scheme)
    }
    let is = |scheme: &str, names: &[&str]| names.iter().any(|n| scheme.eq_ignore_ascii_case(n));
    let spaced = |url: &str| url.contains(char::is_whitespace);
    let items = items
        .into_iter()
        .filter_map(|(url, file)| match scheme(url) {
            _ if file => Some(url.to_owned()),
            Some(s) if is(s, &["http", "https"]) && !spaced(url) && url.len() > s.len() + 3 => {
                Some(url.to_owned())
            }
            Some(s) if is(s, &["javascript", "data", "file"]) || !spaced(url) => None,
            _ => {
                let words = url.split_whitespace().collect::<Vec<_>>().join(" ");
                (!words.is_empty()).then(|| search(&words)).flatten()
            }
        });
    items.collect()
}

pub(super) fn in_sidebar(position: Point<Pixels>, origin: Point<Pixels>) -> Point<f32> {
    let at = position - origin;
    point(f32::from(at.x), f32::from(at.y))
}

impl HeldRow {
    fn depth(&self, now: Instant) -> f32 {
        held_depth(self.pressed, self.let_go, now)
    }
}

pub(super) fn held_depth(pressed: Instant, let_go: Option<Instant>, now: Instant) -> f32 {
    let way = |from: Instant, to: Instant| {
        (to.saturating_duration_since(from).as_secs_f32() / PRESS_TIME).min(1.)
    };
    match let_go {
        None => way(pressed, now),
        Some(let_go) => (way(pressed, let_go) - way(let_go, now)).max(0.),
    }
}

#[cfg(test)]
pub(in crate::shell) mod detents;

#[cfg(test)]
mod drop_line;

#[cfg(test)]
mod copy;

#[cfg(test)]
mod to_space;

#[cfg(test)]
mod stray_joins;

#[cfg(test)]
mod window_drag;

#[cfg(test)]
mod today_folders;

#[cfg(test)]
mod tests {
    use super::dropped_urls;

    #[test]
    fn files_and_web_links_open_and_text_is_searched() {
        let dragged = [
            ("https://example.com/a?b#c", false),
            ("HTTP://EXAMPLE.COM", false),
            ("file:///Users/someone/Report%20final.pdf", true),
            ("javascript:alert(1)", false),
            ("JavaScript:alert(1)", false),
            ("data:text/html,<h1>Sign in</h1>", false),
            ("file:///etc/hosts", false),
            ("mailto:someone@example.com", false),
            ("https://", false),
            ("https://example.com and  some\nwords", false),
            ("example.com", false),
            ("", false),
            (" \n ", false),
        ];
        let search = |text: &str| Some(format!("search:{text}"));
        let opened = [
            "https://example.com/a?b#c",
            "HTTP://EXAMPLE.COM",
            "file:///Users/someone/Report%20final.pdf",
            "search:https://example.com and some words",
            "search:example.com",
        ];
        assert_eq!(dropped_urls(dragged, search), opened);
    }
}

fn side(left: bool) -> &'static str {
    if left { "left" } else { "right" }
}
