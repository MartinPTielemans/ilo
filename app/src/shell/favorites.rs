use std::collections::HashMap;

use gpui::{
    App, Context, Hsla, MouseButton, MouseDownEvent, Rgba, Role, SharedString, canvas, div, hsla,
    img, prelude::*, px, rgb, rgba, svg,
};

use super::return_mark::{Bitmap, Source};
use crate::elevation::Level;
use crate::icon_picker::Subject;
use crate::tooltip::{self, Anchor, Tip};

use super::{
    BLOCK_GAP, Curve, DEVELOPER_TILE, DIVIDER, FAVICON_DRAWN, FAVICON_SIZE, FAVICON_X,
    FOLDER_TITLE_X, FOOTER_HEIGHT, HAIRLINE, LIST_TOP, PLATE_INSET, Place, Row, SECONDARY,
    SEGMENT_LINE, SLEEPING_FAVICON, Shell, Slot, Space, TALL_FAVORITES, TILE, TILE_COLUMNS,
    TILE_GAP, TILE_HEIGHT, TILE_MARK, TILE_MARK_INSET, TILE_MIN, TILE_RADIUS, TITLE_END_INSET,
    TITLE_GAP, TURN_TITLE_FADE,
    access::Accessible,
    developer_outline,
    pane::{Pane, lift, pane},
    rows::capture_glyph,
    title,
};
use crate::palette::{PAPER, Palette, Tone, composite, luminance};
use crate::tokens::shell::{TILE_TINT, TILE_TINT_LEAST};

pub(super) const MOST_FAVORITES: usize = 12;

use crate::tokens::shell::{
    SPLIT_TILE_FAVICON, TILE_BADGE_HEIGHT, TILE_BADGE_RADIUS, TILE_BADGE_TEXT,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FavoritesScope {
    Every,
    #[default]
    Profile,
    Space,
}

impl FavoritesScope {
    pub const ALL: [Self; 3] = [Self::Every, Self::Profile, Self::Space];

    pub fn title(self) -> &'static str {
        match self {
            Self::Every => "In Every Space",
            Self::Profile => "In Each Profile's Spaces",
            Self::Space => "In Each Space",
        }
    }

    pub fn caption(self) -> &'static str {
        match self {
            Self::Every => "In every Space",
            Self::Profile => "In each profile's Spaces",
            Self::Space => "In each Space",
        }
    }

    pub fn to_core(self) -> i32 {
        match self {
            Self::Every => 0,
            Self::Profile => 1,
            Self::Space => 2,
        }
    }

    pub fn from_core(scope: i32) -> Self {
        Self::ALL
            .into_iter()
            .find(|each| each.to_core() == scope)
            .unwrap_or_default()
    }
}

impl Shell {
    pub(super) fn tiles(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let drawn = self.drawn_tiles();
        let dragged = self.tile_ghost().map(|(tab, _)| tab);
        let scrolled = self.tiles_scrolled();
        let tiles: Vec<_> = self
            .tile_tabs()
            .into_iter()
            .filter(|&tab| Some(tab) != dragged)
            .map(|tab| {
                let [left, top, width] = drawn[&tab];
                let tile = self.tile(tab, cx).absolute().left(px(left));
                tile.top(px(top - scrolled)).w(px(width))
            })
            .collect();
        (!tiles.is_empty()).then(|| {
            div()
                .id("favorites")
                .when(self.a11y, |tiles| {
                    tiles.role(Role::TabList).aria_label("Favorites")
                })
                .absolute()
                .top(px(LIST_TOP))
                .left_0()
                .w(px(self.width()))
                .when(self.tiles_scroll(), |tiles| {
                    tiles.bottom(px(FOOTER_HEIGHT)).overflow_hidden()
                })
                .children(tiles)
        })
    }

    pub(super) fn dragged_tile(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let (tab, [left, top, width]) = self.tile_ghost()?;
        if self.turning_shape().is_some() {
            return None;
        }
        let tile = self.tile(tab, cx).absolute().left(px(left));
        Some(tile.top(px(self.tiles_top() + top)).w(px(width)))
    }

    pub(super) fn turning_drag(&self) -> Option<impl IntoElement + use<>> {
        let (tab, [left, top, width, height, radius], turned) = self.turning_shape()?;
        let selected = tab == self.selected && self.shown_has_plate();
        let row_fill = match selected {
            true => self.palette.shown(0.),
            false => self.palette.hovered_row(),
        };
        let row_fill = self.window_fill().blend(row_fill);
        let (tile_fill, ring_width, ring) = self.tile_look(tab, selected, 1.);
        let row_icon = FAVICON_X - PLATE_INSET;
        let icon_left = row_icon + ((width - FAVICON_SIZE) / 2. - row_icon) * turned;
        let row_width = self.width() - 2. * PLATE_INSET;
        let title_left = icon_left + FAVICON_SIZE + TITLE_GAP;
        let icon = div()
            .absolute()
            .left(px(icon_left))
            .top(px((height - FAVICON_SIZE) / 2.))
            .size(px(FAVICON_SIZE))
            .when(self.page(tab).unloaded, |icon| {
                icon.opacity(SLEEPING_FAVICON)
            })
            .child(centred().child(self.tab_icon(tab)));
        Some(
            div()
                .absolute()
                .left(px(left))
                .top(px(top))
                .w(px(width))
                .h(px(height))
                .rounded(px(radius))
                .overflow_hidden()
                .bg(self.window_fill().blend(tile_fill))
                .child(
                    div()
                        .absolute()
                        .size_full()
                        .bg(row_fill)
                        .opacity(1. - turned),
                )
                .child(
                    div()
                        .absolute()
                        .left(px(title_left))
                        .w(px((row_width - title_left - TITLE_END_INSET).max(0.)))
                        .h_full()
                        .flex()
                        .items_center()
                        .opacity((1. - turned / TURN_TITLE_FADE).max(0.))
                        .child(title(&self.palette, self.title(tab), selected)),
                )
                .child(icon)
                .child(
                    div()
                        .absolute()
                        .size_full()
                        .rounded(px(radius))
                        .border(px(ring_width))
                        .border_color(ring.opacity(turned)),
                ),
        )
    }

    pub(super) fn tile_tabs(&self) -> Vec<u64> {
        let mut tabs = self.favorites.clone();
        if let Some(drag) = self.drag.as_ref().filter(|drag| drag.moving) {
            tabs.retain(|&tab| tab != drag.tab);
            if let Place::Favorite(index) = drag.to {
                tabs.insert(index.min(tabs.len()), drag.tab);
            }
        }
        tabs
    }

    pub(super) fn tile_places(&self, count: usize) -> Vec<[f32; 3]> {
        tile_places_in(self.width(), count)
    }

    pub(super) fn drawn_tiles(&self) -> HashMap<u64, [f32; 3]> {
        let tabs = self.tile_tabs();
        let places = self.tile_places(tabs.len());
        let mut drawn: HashMap<u64, [f32; 3]> = tabs
            .into_iter()
            .zip(places)
            .map(|(tab, place)| {
                let way = self.tile_slides.get(&tab).map_or(0., |&(_, start, curve)| {
                    curve.at(self.since(start)).map_or(0., |done| 1. - done)
                });
                let from = self
                    .tile_slides
                    .get(&tab)
                    .map_or([0.; 3], |&(from, ..)| from);
                (tab, std::array::from_fn(|i| place[i] + from[i] * way))
            })
            .collect();
        drawn.extend(self.tile_ghost());
        drawn
    }

    fn tile_ghost(&self) -> Option<(u64, [f32; 3])> {
        let drag = self.drag.as_ref().filter(|drag| drag.moving)?;
        if !matches!(drag.to, Place::Favorite(_)) {
            return None;
        }
        let width = self.tile_places(self.tile_tabs().len()).first()?[2];
        let centre = drag.pointer - drag.grab.1;
        let top = centre.y - self.tiles_top() - TILE_HEIGHT / 2.;
        Some((drag.tab, [centre.x - width / 2., top, width]))
    }

    pub(super) fn drawn(&self) -> (HashMap<u64, [f32; 3]>, f32) {
        (self.drawn_tiles(), self.drawn_list_top())
    }

    pub(super) fn move_tiles(
        &mut self,
        before: (HashMap<u64, [f32; 3]>, f32),
        curve: Curve,
        cx: &gpui::App,
    ) {
        let now = crate::motion::start_at(self.clock.now(), cx);
        let tabs = self.tile_tabs();
        let places = self.tile_places(tabs.len());
        let slides: Vec<_> = tabs
            .into_iter()
            .zip(places)
            .filter_map(|(tab, place)| {
                let was = before.0.get(&tab)?;
                let from: [f32; 3] = std::array::from_fn(|i| was[i] - place[i]);
                (from != [0.; 3]).then_some((tab, (from, now, curve)))
            })
            .collect();
        let clock = self.clock.clone();
        let over = |(_, start, curve): &([f32; 3], std::time::Instant, Curve)| {
            curve.at(Self::since_on(&clock, *start)).is_none()
        };
        self.tile_slides.retain(|_, slide| over(slide));
        self.tile_slides.extend(slides);
        let from = before.1 - self.list_top();
        self.list_slide = (from != 0.).then_some((from, now, curve));
    }

    pub(super) fn list_top_with(&self, count: usize) -> f32 {
        let rows = self
            .tile_places(count)
            .last()
            .map_or(-BLOCK_GAP, |&[_, top, _]| top + TILE_HEIGHT);
        LIST_TOP + rows
    }

    pub(super) fn list_top(&self) -> f32 {
        self.list_top_with(self.tile_tabs().len())
    }

    pub(super) fn drawn_list_top(&self) -> f32 {
        self.list_top()
            + self.list_slide.map_or(0., |(from, start, curve)| {
                curve
                    .at(self.since(start))
                    .map_or(0., |done| from * (1. - done))
            })
    }

    pub(super) fn tiles_scroll(&self) -> bool {
        self.list_top() - LIST_TOP > TALL_FAVORITES * f32::from(self.viewport.height)
    }

    pub(super) fn tiles_scrolled(&self) -> f32 {
        match self.tiles_scroll() {
            true => -f32::from(self.list_scroll.offset().y),
            false => 0.,
        }
    }

    pub(super) fn tiles_top(&self) -> f32 {
        LIST_TOP - self.tiles_scrolled()
    }

    pub(super) fn pages_top(&self) -> f32 {
        if self.tiles_scroll() {
            LIST_TOP
        } else {
            self.drawn_list_top()
        }
    }

    pub(super) fn under_tiles(&self) -> f32 {
        (self.list_top() - self.tiles_scrolled()).max(LIST_TOP)
    }

    pub(super) fn tiles_room(&self) -> f32 {
        self.drawn_list_top() - self.pages_top()
    }

    pub(super) fn hover_tooltip(&self, row: Row, hovered: bool, cx: &mut Context<Self>) {
        let Row::Tab(tab) = row else {
            return;
        };
        let live = self.live_source(tab).is_some();
        if !self.is_folder(tab) || (!live && !self.previewed(tab).is_empty()) {
            return;
        }
        let (name, title) = (self.folder_name(tab), FOLDER_TITLE_X);
        let age = self.live_age(tab);
        let busy = self.dragging().is_some() || self.menu_row.is_some();
        let frame = self.tip_frames.borrow().get(&tab).copied();
        let tip = (hovered && !busy)
            .then(|| {
                tooltip::text_for(&name).map(|name| match age {
                    Some(age) => Tip::detailed(name, age.into()),
                    None => Tip::named(name),
                })
            })
            .flatten()
            .zip(frame)
            .map(|(text, frame)| (text, Anchor::titled(frame, title, self.viewport)));
        self.hover_tip(tip, cx);
    }

    pub(super) fn hover_tip(&self, tip: Option<(Tip, Anchor)>, cx: &mut Context<Self>) {
        match tip {
            Some(tip) => {
                let browser = self.browser.clone();
                cx.defer(move |cx| browser.tooltip(Some(tip), cx));
            }
            None => self.browser.tooltip(None, cx),
        }
    }

    pub(super) fn framed(&self, tab: u64, border: f32) -> impl IntoElement + use<> {
        let frames = self.tip_frames.clone();
        canvas(
            move |bounds, window, _| {
                let scale = window.scale_factor();
                let drawn = match border > 0. {
                    true => ((border * scale - 0.5).ceil().max(1.)) / scale,
                    false => 0.,
                };
                frames.borrow_mut().insert(tab, bounds.dilate(px(drawn)));
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
    }

    fn tile(&self, tab: u64, cx: &mut Context<Self>) -> gpui::Stateful<gpui::Div> {
        let selected = self.tile_shown(tab);
        let dragging = self.dragging();
        let hover = match dragging {
            Some(dragged) => (dragged == Slot::Tab(tab)).then_some(1.),
            None => self.hover_fill(Row::Tab(tab)),
        };
        let developer = self.page(tab).developer_mode;
        let (fill, ring_width, ring) = self.tile_look(tab, selected, hover.unwrap_or(0.));
        if selected && !developer {
            self.developer_outline_gone();
        }
        let fill = match (selected, dragging == Some(Slot::Tab(tab))) {
            (true, true) => self.window_fill(),
            (true, false) => gpui::transparent_black(),
            (false, true) => self.window_fill().blend(fill),
            (false, false) => fill,
        };
        let shown = selected.then(|| self.shown_tile_pane(tab, hover.unwrap_or(0.)));
        let icon = self.tile_middle(tab, cx);
        div()
            .id(("tile", tab))
            .when(self.a11y, |tile| {
                tile.role(Role::Tab)
                    .accessibility_id(format!("tile-{tab}"))
                    .aria_label(self.tab_label(tab))
                    .aria_selected(selected)
                    .when(self.keyed == Some(tab), |tile| {
                        tile.aria_active_descendant()
                    })
                    .pressed_by_mouse_down(false, true)
            })
            .h(px(TILE_HEIGHT))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(TILE_RADIUS))
            .border(px(ring_width))
            .border_color(ring)
            .bg(fill)
            .block_mouse_except_scroll()
            .on_hover(cx.listener(move |shell, hovered: &bool, _, cx| {
                shell.hover(Row::Tab(tab), *hovered, cx);
                shell.hover_card(Row::Tab(tab), *hovered, cx)
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |shell, event: &MouseDownEvent, _, cx| {
                    shell.pressed_tile(tab, event, cx)
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |shell, event: &MouseDownEvent, _, cx| {
                    if shell.dragging().is_none() {
                        shell.tab_menu(tab, event.position, cx)
                    }
                }),
            )
            .relative()
            .on_click(cx.listener(move |shell, _, _, cx| shell.clicked_tile(tab, cx)))
            .children(shown)
            .children(self.drawn_for_picker(Subject::Tab(tab)))
            .child(icon)
            .when(selected && developer, |tile| {
                tile.child(self.logged_developer_outline(tab, TILE_RADIUS))
            })
            .child(self.framed(tab, ring_width))
            .children(self.tile_mark(tab))
            .children(self.tile_badge(tab))
            .children(self.keyed_ring(tab, TILE_RADIUS))
            .children(self.icon_drawn(tab))
            .child(self.badge_drawn(tab))
    }

    fn tile_mark(&self, tab: u64) -> Option<impl IntoElement + use<>> {
        let page = self.page(tab);
        let playing = (page.audible && !page.muted).then_some("icons/eighth-note.svg");
        let glyph = capture_glyph(&page).or(playing)?;
        Some(
            svg()
                .path(glyph)
                .absolute()
                .top(px(TILE_MARK_INSET))
                .right(px(TILE_MARK_INSET))
                .size(px(TILE_MARK))
                .text_color(self.palette.text(SECONDARY)),
        )
    }

    fn tile_badge(&self, tab: u64) -> Option<impl IntoElement + use<>> {
        let count = self.page(tab).notifications;
        if count == 0 {
            return None;
        }
        Some(
            div()
                .absolute()
                .top(px(TILE_MARK_INSET))
                .left(px(TILE_MARK_INSET))
                .h(px(TILE_BADGE_HEIGHT))
                .min_w(px(TILE_BADGE_HEIGHT))
                .px(px(TILE_BADGE_TEXT / 2.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(TILE_BADGE_RADIUS))
                .bg(self.palette.accent)
                .text_size(px(TILE_BADGE_TEXT))
                .text_color(rgb(PAPER))
                .child(badge_words(count)),
        )
    }

    fn icon_drawn(&self, tab: u64) -> Option<impl IntoElement + use<>> {
        crate::draws_logged().then(|| {
            let (drawn, icon) = (self.tile_icons_drawn.clone(), self.page(tab).icon.clone());
            canvas(
                move |_, _, _| {
                    let before = drawn.borrow_mut().insert(tab, icon.clone());
                    if before.map_or(!icon.is_empty(), |before| before != icon) {
                        let icon = if icon.is_empty() { "none" } else { &icon };
                        log!("browser: tile {tab} drawn with icon {icon}");
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .inset_0()
        })
    }

    fn badge_drawn(&self, tab: u64) -> impl IntoElement + use<> {
        let (drawn, count) = (self.tile_badges_drawn.clone(), self.page(tab).notifications);
        canvas(
            move |_, _, _| {
                let before = drawn.borrow_mut().insert(tab, count);
                if before.map_or(count > 0, |before| before != count) {
                    // check.sh reads this line.
                    let words: SharedString = if count == 0 {
                        "none".into()
                    } else {
                        badge_words(count)
                    };
                    log!("browser: tile {tab} drawn with badge {words}");
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0()
    }

    pub(super) fn pressed_tile(
        &mut self,
        tab: u64,
        event: &MouseDownEvent,
        cx: &mut Context<Self>,
    ) {
        self.end_hovers(cx);
        if event.click_count == 2 {
            log!("browser: command back-to-pinned-url via favorite");
            return self.back_to_pinned_url(vec![self.favorite_focused(tab)], cx);
        }
        self.press_tile(tab, event.position)
    }

    pub(super) fn clicked_tile(&mut self, tab: u64, cx: &mut Context<Self>) {
        if self.dragged || self.dragging().is_some() {
            return;
        }
        log!("browser: command select via favorite");
        self.select(self.favorite_focused(tab), cx);
        self.browser.focus_page(cx)
    }

    pub(super) fn resting_tiles(&self) -> HashMap<u64, [f32; 3]> {
        let tabs = self.tile_tabs();
        let places = self.tile_places(tabs.len());
        tabs.into_iter().zip(places).collect()
    }

    fn tile_icon(&self, tab: u64, cx: &App) -> gpui::Div {
        let palette = self.palette;
        div()
            .size(px(FAVICON_SIZE))
            .flex()
            .items_center()
            .justify_center()
            .when(self.page(tab).unloaded, |icon| {
                icon.opacity(SLEEPING_FAVICON)
            })
            .child(self.with_return_mark(
                &palette,
                tab,
                FAVICON_SIZE,
                self.tab_bitmap_in(&palette, tab),
                || self.tab_icon_in(&palette, tab),
                cx,
            ))
    }

    pub(super) fn tile_look(&self, tab: u64, selected: bool, hover: f32) -> (Hsla, f32, Hsla) {
        if !selected {
            let developer = self.page(tab).developer_mode;
            let rim = Level::Resting.rim_in(&self.palette).into();
            return (tile_fill(&self.palette, developer, hover), HAIRLINE, rim);
        }
        let shown = lift(self.palette.tone, hover);
        let fill = match self.tile_tint(tab) {
            Some(tint) => composite(shown, tint),
            None => shown,
        };
        (fill.into(), HAIRLINE, gpui::transparent_black())
    }

    fn tile_tint(&self, tab: u64) -> Option<Rgba> {
        let colour = (self.site_colour(tab)).filter(|_| !self.page(tab).developer_mode)?;
        let backdrops = self.palette.over_backdrops(self.space_color());
        let amount = favorite_tint(colour, &self.palette, backdrops)?;
        let [r, g, b] = colour;
        Some(Rgba { r, g, b, a: amount })
    }

    fn shown_tile_pane(&self, tab: u64, hover: f32) -> gpui::Div {
        let look = Pane {
            tone: self.palette.tone,
            glow: None,
            hovered: hover,
        };
        let tint = self
            .tile_tint(tab)
            .map(|tint| div().absolute().inset_0().rounded(px(TILE_RADIUS)).bg(tint));
        pane(look, TILE_RADIUS, 1.).children(tint)
    }

    #[cfg(test)]
    pub(super) fn resting_tile(&self, tab: u64) -> (Hsla, f32, Hsla) {
        self.tile_look(tab, self.tile_shown(tab), 0.)
    }

    pub(super) fn has_room_for(&self, tab: u64) -> bool {
        self.favorites.contains(&tab) || self.favorites.len() < MOST_FAVORITES
    }

    pub(super) fn favorites_of(&self, space: &Space) -> Vec<u64> {
        let held_by = [space.id, space.profile];
        let holders = &self.favorite_holders;
        (self.all_favorites.iter().copied())
            .filter(|tab| {
                holders
                    .get(tab)
                    .is_some_and(|holder| held_by.contains(holder))
            })
            .filter(|&tab| {
                self.favorite_split(tab)
                    .is_none_or(|split| split.tabs[0] == tab)
            })
            .collect()
    }

    pub(super) fn tile_shown(&self, tab: u64) -> bool {
        self.shown_has_plate()
            && match self.favorite_split(tab) {
                Some(split) => split.tabs.contains(&self.selected),
                None => tab == self.selected,
            }
    }

    fn split_icons(&self, tabs: &[u64], width: f32, cx: &App) -> gpui::Div {
        let segment = width / tabs.len() as f32;
        let size = match segment < FAVICON_SIZE + 6. {
            true => SPLIT_TILE_FAVICON,
            false => FAVICON_SIZE,
        };
        div()
            .absolute()
            .inset_0()
            .flex()
            .children(tabs.iter().enumerate().map(|(index, &tab)| {
                let icon = div()
                    .size(px(size))
                    .flex()
                    .items_center()
                    .justify_center()
                    .when(self.page(tab).unloaded, |icon| {
                        icon.opacity(SLEEPING_FAVICON)
                    })
                    .child(self.with_return_mark(
                        &self.palette,
                        tab,
                        size,
                        self.tab_bitmap_sized(tab, size),
                        || self.tab_icon_sized(tab, size),
                        cx,
                    ));
                div()
                    .relative()
                    .flex_1()
                    .h_full()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon)
                    .when(index > 0, |segment| {
                        segment.child(
                            div()
                                .absolute()
                                .left_0()
                                .top(px((TILE_HEIGHT - SEGMENT_LINE) / 2.))
                                .w(px(1.))
                                .h(px(SEGMENT_LINE))
                                .bg(self.palette.faint(DIVIDER)),
                        )
                    })
            }))
    }

    pub(super) fn tab_icon_sized(&self, tab: u64, size: f32) -> gpui::AnyElement {
        let page = self.page(tab);
        if size >= FAVICON_SIZE || !page.icon.is_empty() {
            return self.tab_icon(tab);
        }
        let drawn = px(FAVICON_DRAWN * size / FAVICON_SIZE);
        match self.tabs.get(&tab).and_then(|each| each.favicon.clone()) {
            Some(favicon) => img(favicon).size(drawn).into_any_element(),
            None => svg()
                .path("icons/globe.svg")
                .size(drawn)
                .text_color(self.palette.text(SECONDARY))
                .into_any_element(),
        }
    }

    fn tab_bitmap_sized(&self, tab: u64, size: f32) -> Option<Bitmap> {
        if size >= FAVICON_SIZE || !self.page(tab).icon.is_empty() {
            return self.tab_bitmap_in(&self.palette, tab);
        }
        Some(Bitmap {
            source: Source::Encoded(self.tabs.get(&tab)?.favicon.clone()?),
            drawn: FAVICON_DRAWN * size / FAVICON_SIZE,
        })
    }

    fn tile_middle(&self, tab: u64, cx: &App) -> gpui::AnyElement {
        let panes = self.panes(tab);
        match panes.len() > 1 && self.page(tab).icon.is_empty() {
            true => {
                let width = self.tile_places(self.tile_tabs().len().max(1))[0][2];
                self.split_icons(&panes, width, cx).into_any_element()
            }
            false => self.tile_icon(tab, cx).into_any_element(),
        }
    }

    pub(super) fn still_tiles(
        &self,
        favorites: &[u64],
        selected: u64,
        cx: &App,
    ) -> Option<gpui::Div> {
        let places = self.tile_places(favorites.len());
        let tiles = places
            .into_iter()
            .zip(favorites)
            .map(|([left, top, width], &tab)| {
                let selected = self.panes(tab).contains(&selected);
                let developer = self.page(tab).developer_mode;
                let (fill, ring_width, ring) = self.tile_look(tab, selected, 0.);
                let tile = div()
                    .absolute()
                    .left(px(left))
                    .top(px(top))
                    .w(px(width))
                    .h(px(TILE_HEIGHT))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(TILE_RADIUS))
                    .border(px(ring_width))
                    .border_color(ring)
                    .when(!selected, |tile| tile.bg(fill))
                    .children(selected.then(|| self.shown_tile_pane(tab, 0.)))
                    .child(self.tile_middle(tab, cx))
                    .when(selected && developer, |tile| {
                        tile.child(developer_outline(&self.palette, TILE_RADIUS))
                    });
                #[cfg(test)]
                let tile = tile.child(self.beside_framed(tab, ring_width));
                tile
            });
        (!favorites.is_empty()).then(|| {
            div()
                .absolute()
                .top(px(LIST_TOP))
                .left_0()
                .w(px(self.width()))
                .children(tiles)
        })
    }
}

fn badge_words(count: u32) -> SharedString {
    match count {
        1..=99 => count.to_string().into(),
        _ => "99".into(),
    }
}

pub(super) fn tile_fill(palette: &Palette, developer: bool, hover: f32) -> Hsla {
    let rest = if developer { DEVELOPER_TILE } else { TILE };
    let under = rest + crate::palette::STATE_HOVERED * (1. - rest);
    palette.plate(rest + (under - rest) * hover)
}

pub(super) fn favorite_tint(
    [r, g, b]: [f32; 3],
    palette: &Palette,
    backdrops: [Rgba; 2],
) -> Option<f32> {
    let colour = Rgba { r, g, b, a: 1. };
    let (shown, idle) = (
        lift(palette.tone, 0.),
        tile_fill(palette, false, 0.).to_rgb(),
    );
    let grounds = backdrops.map(|backdrop| {
        let floor = luminance(composite(backdrop, idle));
        (composite(backdrop, shown), floor)
    });
    crate::palette::tint(&grounds, colour, TILE_TINT, TILE_TINT_LEAST)
}

fn centred() -> gpui::Div {
    div()
        .absolute()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
}

pub(super) fn tile_places_in(width: f32, count: usize) -> Vec<[f32; 3]> {
    let room = width - 2. * PLATE_INSET + TILE_GAP;
    let fit = ((room / (TILE_MIN + TILE_GAP)).floor() as usize).clamp(1, TILE_COLUMNS as usize);
    let widest = fit.min(count).max(1);
    let columns = count.max(1).div_ceil(count.max(1).div_ceil(widest));
    let width = room / columns as f32 - TILE_GAP;
    (0..count)
        .map(|index| {
            let (column, row) = ((index % columns) as f32, (index / columns) as f32);
            let left = ((PLATE_INSET + column * (width + TILE_GAP)) * 2.).round() / 2.;
            [left, row * (TILE_HEIGHT + TILE_GAP), width]
        })
        .collect()
}

#[cfg(test)]
mod tests;
