use std::collections::HashMap;

use gpui::Context;

use crate::tooltip::{Anchor, Tip};

use super::{
    BLOCK_GAP, Curve, LIST_TOP, PLATE_INSET, Place, Shell, Space, TALL_FAVORITES, TILE_COLUMNS,
    TILE_GAP, TILE_HEIGHT, TILE_MIN,
};

pub(super) const MOST_FAVORITES: usize = 12;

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

    pub(super) fn hover_tip(&self, tip: Option<(Tip, Anchor)>, cx: &mut Context<Self>) {
        match tip {
            Some(tip) => {
                let browser = self.browser.clone();
                cx.defer(move |cx| browser.tooltip(Some(tip), cx));
            }
            None => self.browser.tooltip(None, cx),
        }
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
