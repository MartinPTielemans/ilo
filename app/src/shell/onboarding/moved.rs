use gpui::{
    AnyElement, App, Context, IntoElement, ParentElement, SharedString, Styled, div, px, svg,
};

use super::super::SECONDARY;
use super::super::favorites::{tile_fill, tile_places_in};
use super::super::sidebar_piece::{piece_field, piece_name, piece_row};
use super::card::{self, Inks};
use super::{Shell, Step, cubic_bezier};
use crate::elevation::Level;
use crate::tokens::shell::onboarding::card as t;
use crate::tokens::shell::{
    BLOCK_GAP, BLOCK_TOP, FAVICON_DRAWN, FOLDER_INDENT, HAIRLINE, PLATE_INSET, SIDEBAR_WIDTH,
    TILE_HEIGHT, TILE_RADIUS,
};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(super) struct Kept {
    pub spaces: usize,
    pub pinned: usize,
    pub extensions: usize,
    pub history: bool,
    pub sync: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Chip {
    Spaces,
    Pinned,
    Extensions,
    History,
    Sync,
}

pub(super) fn kinds(kept: Kept) -> Vec<(Chip, String)> {
    let count = |chip: Chip, count: usize, one: &str, many: &str| match count {
        0 => None,
        1 => Some((chip, format!("1 {one}"))),
        count => Some((chip, format!("{count} {many}"))),
    };
    [
        count(Chip::Spaces, kept.spaces, "Space", "Spaces"),
        count(Chip::Pinned, kept.pinned, "pinned tab", "pinned tabs"),
        count(Chip::Extensions, kept.extensions, "extension", "extensions"),
        kept.history.then(|| (Chip::History, "History".to_string())),
        kept.sync.then(|| (Chip::Sync, "Sync".to_string())),
    ]
    .into_iter()
    .flatten()
    .collect()
}

pub(super) fn chips(kept: Kept) -> Vec<String> {
    kinds(kept).into_iter().map(|(_, words)| words).collect()
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Part {
    Space(u64),
    Favorite(u64),
    Pinned(u64),
    Today(u64),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub(super) struct Picture {
    pub front: u64,
    pub behind: Vec<u64>,
    pub parts: Vec<Part>,
}

#[derive(Clone, PartialEq, Debug)]
pub(super) struct Frame {
    pub parts: Vec<f32>,
    pub knot: f32,
}

fn ease(x: f32) -> f32 {
    let [x1, y1, x2, y2] = t::MOVED_EASE;
    along([x1, y1, x2, y2], x)
}

fn draw(x: f32) -> f32 {
    along(t::DRAW, x)
}

fn along([x1, y1, x2, y2]: [f32; 4], x: f32) -> f32 {
    match x {
        x if x <= 0. => 0.,
        x if x >= 1. => 1.,
        x => cubic_bezier(x1, y1, x2, y2, x),
    }
}

impl Picture {
    fn start(index: usize) -> f32 {
        let [_, stagger, _] = t::MOVED_ARRIVE;
        index as f32 * stagger
    }

    fn tie_at(&self) -> f32 {
        let [arrive, _, _] = t::MOVED_ARRIVE;
        Self::start(self.parts.len().saturating_sub(1)) + arrive
    }

    pub(super) fn finished_at(&self) -> f32 {
        self.tie_at() + t::MOVED_TIE
    }

    pub(super) fn frame(&self, at: Option<f32>) -> Frame {
        let Some(at) = at else {
            return Frame {
                parts: vec![1.; self.parts.len()],
                knot: 1.,
            };
        };
        let [arrive, _, _] = t::MOVED_ARRIVE;
        let at = at.max(0.);
        Frame {
            parts: (0..self.parts.len())
                .map(|index| ease((at - Self::start(index)) / arrive))
                .collect(),
            knot: draw((at - self.tie_at()) / t::MOVED_TIE),
        }
    }

    pub(super) fn lit(&self, chip: Chip, at: Option<f32>) -> f32 {
        let Some(at) = at.filter(|&at| at < self.finished_at()) else {
            return 1.;
        };
        let first = |of: fn(&Part) -> bool| self.parts.iter().position(of).map(Self::start);
        let start = match chip {
            Chip::Spaces => first(|part| matches!(part, Part::Space(_))),
            Chip::Pinned => first(|part| matches!(part, Part::Pinned(_))),
            _ => None,
        };
        let [arrive, _, _] = t::MOVED_ARRIVE;
        ease((at - start.unwrap_or(self.tie_at())) / arrive)
    }
}

#[cfg_attr(not(test), allow(dead_code))]
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Drawn {
    pub spaces: Vec<(u64, f32)>,
    pub sheets: Vec<(u64, [f32; 3])>,
    pub tiles: Vec<(u64, f32)>,
    pub folders: Vec<SharedString>,
    pub rows: Vec<(SharedString, f32)>,
    pub pinned: usize,
    pub knot: f32,
    pub name: Option<SharedString>,
    pub chips: Vec<(String, f32)>,
}

#[cfg(test)]
thread_local! {
    pub(super) static DRAWN: std::cell::RefCell<Drawn> = std::cell::RefCell::default();
}

#[cfg(test)]
fn drawn(write: impl FnOnce(&mut Drawn)) {
    DRAWN.with_borrow_mut(write)
}

#[cfg(not(test))]
fn drawn(_: impl FnOnce(&mut Drawn)) {}

impl Shell {
    pub(super) fn kept(&self, cx: &App) -> Kept {
        let extensions: std::collections::HashSet<&str> = (self.extensions.values().flatten())
            .filter(|extension| extension.removable)
            .map(|extension| extension.id.as_ref())
            .collect();
        Kept {
            spaces: self.own_spaces().count(),
            pinned: self
                .own_spaces()
                .map(|space| own_pinned(space).count())
                .sum(),
            extensions: extensions.len(),
            history: true,
            sync: cx
                .try_global::<crate::account::Synced>()
                .is_some_and(|synced| synced.0.status == crate::account::Status::On),
        }
    }

    fn own_spaces(&self) -> impl Iterator<Item = &super::super::Space> {
        (self.spaces.iter()).filter(|space| space.agent.is_empty())
    }

    pub(super) fn moved_picture_parts(&self) -> Option<Picture> {
        let [sheets, _, _] = t::MOVED_SHEETS;
        let [favorites, pinned, today] = t::MOVED_ROWS;
        let front = (self
            .own_spaces()
            .find(|space| own_pinned(space).next().is_some()))
        .or_else(|| self.own_spaces().next())?;
        let behind: Vec<u64> = (self.own_spaces())
            .filter(|space| space.id != front.id)
            .map(|space| space.id)
            .take((sheets as usize).saturating_sub(1))
            .collect();
        let (rows, todays) = front.rows();
        let parts = (behind.iter().rev().map(|&space| Part::Space(space)))
            .chain([Part::Space(front.id)])
            .chain(
                (self.favorites.iter().copied())
                    .take(favorites as usize)
                    .map(Part::Favorite),
            )
            .chain(rows.into_iter().take(pinned as usize).map(Part::Pinned))
            .chain(todays.into_iter().take(today as usize).map(Part::Today))
            .collect();
        Some(Picture {
            front: front.id,
            behind,
            parts,
        })
    }

    pub(super) fn moved_playing(&self, cx: &App) -> bool {
        let (Some(picture), Some(at)) = (self.moved_picture_parts(), self.moved_at(cx)) else {
            return false;
        };
        at < picture.finished_at()
    }

    fn moved_at(&self, cx: &App) -> Option<f32> {
        let onboarding = self.onboarding.as_ref()?;
        (!crate::motion::still(cx))
            .then(|| (onboarding.secs_since(onboarding.since) - t::STEP_FADE).max(0.))
    }

    pub(super) fn moved_column(
        &self,
        (title, line): (SharedString, SharedString),
        inks: Inks,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let [_, heading_top, size, height] = t::HEADING;
        let [gap, line_size, line_height] = t::LINE;
        let chips_gap = t::BODY_TOP - (heading_top + height + gap + line_height);
        let [chip_height, radius, inset, chip_size] = t::SMALL_BUTTON;
        let picture = self.moved_picture_parts();
        let at = self.moved_at(cx);
        let chips: Vec<(String, f32)> = (kinds(self.kept(cx)).into_iter())
            .map(|(chip, words)| {
                let lit = picture.as_ref().map_or(1., |picture| picture.lit(chip, at));
                (words, lit)
            })
            .collect();
        #[cfg(test)]
        DRAWN.with_borrow_mut(|drawn| drawn.chips = chips.clone());
        let words = div()
            .relative()
            .flex()
            .flex_col()
            .children(self.place(Step::Moved, "words"))
            .child(card::heading_text(title, size, height, cx).text_color(inks.text(1.)))
            .child(
                div()
                    .mt(px(gap))
                    .text_size(px(line_size))
                    .line_height(px(line_height))
                    .text_color(inks.text_2())
                    .child(line),
            )
            .child(
                div()
                    .mt(px(chips_gap))
                    .flex()
                    .flex_wrap()
                    .gap(px(t::FOOT_GAP / 2.))
                    .children(chips.into_iter().map(|(words, lit)| {
                        div()
                            .h(px(chip_height))
                            .px(px(inset))
                            .flex()
                            .items_center()
                            .rounded(px(radius))
                            .bg(inks.group())
                            .text_size(px(chip_size))
                            .text_color(inks.text_2())
                            .opacity(t::BRING_OFF + (1. - t::BRING_OFF) * lit)
                            .child(words)
                    })),
            );
        div()
            .size_full()
            .flex()
            .flex_col()
            .justify_center()
            .child(words)
            .into_any_element()
    }

    pub(super) fn moved_picture(&self, cx: &App) -> Option<gpui::Div> {
        let picture = self.moved_picture_parts()?;
        let frame = picture.frame(self.moved_at(cx));
        #[cfg(test)]
        DRAWN.with_borrow_mut(|drawn| {
            *drawn = Drawn {
                chips: std::mem::take(&mut drawn.chips),
                knot: frame.knot,
                ..Drawn::default()
            }
        });
        Some(
            div()
                .absolute()
                .inset_0()
                .overflow_hidden()
                .rounded(px(t::PLANE_RADIUS))
                .child(self.moved_layer(&picture, &frame.parts, frame.knot)),
        )
    }

    fn moved_layer(&self, picture: &Picture, arrived: &[f32], knot: f32) -> gpui::Div {
        let [_, _, rise] = t::MOVED_ARRIVE;
        let [inset, _, _] = t::SPACE_PIECE;
        let arrived = |part: Part| {
            (picture.parts.iter().position(|&each| each == part)).map_or(1., |at| arrived[at])
        };
        let risen = |shown: f32| rise * (1. - shown);
        let Some(front) = self.spaces.iter().find(|space| space.id == picture.front) else {
            return div();
        };
        let palette = self.palette_of(front.id);
        let row = |part: Part| {
            let (Part::Pinned(row) | Part::Today(row)) = part else {
                return None;
            };
            let shown = arrived(part);
            let drawn_row = match front.folders.folders.get(&row) {
                Some((name, open)) => {
                    drawn(|drawn| drawn.folders.push(name.clone()));
                    let glyph = svg()
                        .path(super::super::swap::folder_glyph(*open, false))
                        .size(px(FAVICON_DRAWN))
                        .flex_none()
                        .text_color(palette.text(SECONDARY));
                    piece_row(&palette, glyph, name.clone(), false, None::<gpui::Div>)
                }
                None => {
                    let label = self.title(row);
                    drawn(|drawn| {
                        drawn.rows.push((label.clone(), shown));
                        drawn.pinned += usize::from(matches!(part, Part::Pinned(_)));
                    });
                    piece_row(
                        &palette,
                        self.tab_icon_in(&palette, row),
                        label,
                        row == front.shown,
                        None::<gpui::Div>,
                    )
                }
            };
            Some(
                drawn_row
                    .pl(px(PLATE_INSET + front.depth(row) as f32 * FOLDER_INDENT))
                    .relative()
                    .top(px(risen(shown)))
                    .opacity(shown)
                    .into_any_element(),
            )
        };
        let host: Option<SharedString> = (self.tabs.get(&front.shown))
            .and_then(|tab| url::Url::parse(&tab.page.url).ok())
            .and_then(|url| {
                url.host_str()
                    .map(|host| host.trim_start_matches("www.").to_string().into())
            });
        let mut list = vec![piece_field(&palette, host).into_any_element()];
        let favorites: Vec<u64> = (picture.parts.iter())
            .filter_map(|part| match part {
                Part::Favorite(tab) => Some(*tab),
                _ => None,
            })
            .collect();
        if !favorites.is_empty() {
            let places = tile_places_in(SIDEBAR_WIDTH, favorites.len());
            let height = places.last().map_or(0., |place| place[1] + TILE_HEIGHT);
            let tiles = favorites
                .iter()
                .zip(places)
                .map(|(&tab, [left, top, width])| {
                    let shown = arrived(Part::Favorite(tab));
                    drawn(|drawn| drawn.tiles.push((tab, shown)));
                    div()
                        .absolute()
                        .left(px(left))
                        .top(px(top + risen(shown)))
                        .w(px(width))
                        .h(px(TILE_HEIGHT))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(TILE_RADIUS))
                        .border(px(HAIRLINE))
                        .border_color(Level::Resting.rim_in(&palette))
                        .bg(tile_fill(&palette, false, 0.))
                        .opacity(shown)
                        .child(self.tab_icon_in(&palette, tab))
                });
            list.push(
                div()
                    .relative()
                    .flex_none()
                    .mt(px(BLOCK_TOP))
                    .h(px(height))
                    .children(tiles)
                    .into_any_element(),
            );
        }
        match self.name_row_hidden() {
            true => list.push(div().h(px(BLOCK_GAP)).into_any_element()),
            false => {
                drawn(|drawn| drawn.name = Some(front.name.clone()));
                list.push(piece_name(&palette, front.name.clone()).into_any_element());
            }
        }
        let parts = || picture.parts.iter().copied();
        list.extend(
            parts()
                .filter(|part| matches!(part, Part::Pinned(_)))
                .filter_map(&row),
        );
        list.push(self.piece_divider(&palette).into_any_element());
        list.extend(
            parts()
                .filter(|part| matches!(part, Part::Today(_)))
                .filter_map(&row),
        );
        let [plane_width, plane_height] = [t::PLANE[2], t::PLANE[3]];
        let page = plane_width - inset - SIDEBAR_WIDTH;
        let size = t::MOVED_KNOT;
        let knot = card::at(
            SIDEBAR_WIDTH + (page - size) / 2.,
            (plane_height - inset - size) / 2.,
        )
        .child(card::knot(
            size,
            knot,
            palette.text(super::super::SECONDARY).into(),
        ));
        let shown = arrived(Part::Space(front.id));
        let window = (self.piece_window(front.id, front.name.clone(), list, inset))
            .top(px(inset + risen(shown)))
            .opacity(shown)
            .child(knot);
        let sheets: Vec<gpui::Div> = (picture.behind.iter().rev())
            .map(|&space| {
                let shown = arrived(Part::Space(space));
                drawn(|drawn| {
                    drawn.spaces.push((space, shown));
                    drawn.sheets.push((space, sheet_frame(inset)));
                });
                let [left, top, right] = sheet_frame(inset);
                (self.piece_sheet(space, [left, top + risen(shown), right])).opacity(shown)
            })
            .collect();
        drawn(|drawn| drawn.spaces.push((front.id, shown)));
        let backing = (self.piece_backing(front.id, inset))
            .top(px(inset + risen(shown)))
            .opacity(shown)
            .shadow(Level::Resting.shadow());
        (div().absolute().inset_0())
            .children(sheets)
            .child(backing)
            .child(window)
    }
}

impl Shell {
    pub fn onboarding_sparse(&mut self, cx: &mut Context<Self>) {
        self.spaces.truncate(1);
        if let Some(space) = self.spaces.first_mut() {
            space.pinned.clear();
        }
        cx.notify();
    }
}

fn sheet_frame(inset: f32) -> [f32; 3] {
    let [_, side, rise] = t::MOVED_SHEETS;
    [inset + side, inset - rise, side]
}

fn own_pinned(space: &super::super::Space) -> impl Iterator<Item = u64> + '_ {
    (space.pinned.iter().copied()).filter(|&row| !space.is_folder(row))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_chip_counts_what_was_kept_and_one_at_nothing_is_left_out() {
        let kept = Kept {
            spaces: 1,
            pinned: 3,
            extensions: 0,
            history: true,
            sync: false,
        };
        assert_eq!(chips(kept), ["1 Space", "3 pinned tabs", "History"]);
        let kept = Kept {
            spaces: 2,
            pinned: 1,
            extensions: 1,
            history: true,
            sync: true,
        };
        assert_eq!(
            chips(kept),
            ["2 Spaces", "1 pinned tab", "1 extension", "History", "Sync"]
        );
        assert!(chips(Kept::default()).is_empty());
    }

    fn picture() -> Picture {
        Picture {
            front: 1,
            behind: vec![2],
            parts: vec![
                Part::Space(2),
                Part::Space(1),
                Part::Pinned(10),
                Part::Today(11),
            ],
        }
    }

    #[test]
    fn the_parts_arrive_in_turn_then_the_knot_ties() {
        let [arrive, stagger, _] = t::MOVED_ARRIVE;
        let picture = picture();
        let at = |seconds: f32| picture.frame(Some(seconds));
        assert_eq!(at(0.).parts, [0., 0., 0., 0.]);
        let first_in = at(arrive);
        assert_eq!(first_in.parts[0], 1., "the first is in after its arrival");
        assert!(
            first_in.parts[1] > 0. && first_in.parts[1] < 1.,
            "the next is on its way"
        );
        let all_in = stagger * 3. + arrive;
        assert_eq!(at(all_in).parts, [1.; 4], "all in");
        assert_eq!(at(all_in).knot, 0., "the knot ties after the last");
        assert_eq!(at(all_in + t::MOVED_TIE).knot, 1.);
        assert_eq!(picture.finished_at(), all_in + t::MOVED_TIE);
        let still = picture.frame(None);
        assert_eq!(
            (still.parts, still.knot),
            (vec![1.; 4], 1.),
            "still, it's the finished picture"
        );
    }

    #[test]
    fn the_picture_plays_once_and_never_restarts() {
        let picture = picture();
        let finished = picture.frame(None);
        let mut last = picture.frame(Some(0.));
        for index in 1..=6000 {
            let at = index as f32 / 100.;
            let frame = picture.frame(Some(at));
            for (now, before) in frame.parts.iter().zip(&last.parts) {
                assert!(now >= before, "a part went back at {at}: {frame:?}");
            }
            assert!(frame.knot >= last.knot, "the knot went back at {at}");
            if at >= picture.finished_at() {
                assert_eq!(frame, finished, "it holds at {at}");
            }
            last = frame;
        }
    }
}
