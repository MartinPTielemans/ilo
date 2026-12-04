use crate::chrome::Mode;
use crate::tokens::{radius, size, space};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub fn right(&self) -> f32 {
        self.x + self.width
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.height
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    pub rect: Rect,
    pub radius: f32,
    pub tabs: usize,
}

pub const ANCHOR_COLUMNS: usize = 2;

pub fn panel_width(mode: Mode) -> f32 {
    let right = match mode {
        Mode::Rail => space::RAIL_LEFT + size::RAIL,
        Mode::Bezel => space::BEZEL_LEFT + size::BEZEL,
        Mode::Sheet => space::SHEET_INSET + size::SHEET,
    };
    right + size::SHADOW_ROOM
}

fn stack(count: usize, item: f32, gap: f32) -> f32 {
    match count {
        0 => 0.,
        count => count as f32 * item + (count - 1) as f32 * gap,
    }
}

fn rail_height(anchors: usize, tabs: usize) -> f32 {
    let rows = anchors.div_ceil(ANCHOR_COLUMNS);
    let anchors = stack(rows, size::RAIL_ICON, space::GRID_GAP);
    let tabs = stack(tabs, size::RAIL_TAB_HEIGHT, space::LIST_GAP);
    let between = match anchors > 0. && tabs > 0. {
        true => space::RAIL_SECTION,
        false => 0.,
    };
    (2. * space::RAIL_PAD + anchors + between + tabs).max(size::RAIL)
}

pub fn bezel_tick(selected: bool) -> f32 {
    match selected {
        true => 3. * size::BEZEL_TICK,
        false => size::BEZEL_TICK,
    }
}

fn bezel_height(tabs: usize, selected_shown: bool) -> f32 {
    let ticks = stack(tabs, size::BEZEL_TICK, space::LIST_GAP);
    let selected = match selected_shown {
        true => bezel_tick(true) - bezel_tick(false),
        false => 0.,
    };
    (2. * size::BEZEL + ticks + selected).max(size::RAIL)
}

fn centred(x: f32, width: f32, height: f32, viewport: f32) -> Rect {
    Rect {
        x,
        y: ((viewport - height) / 2.).max(space::SHEET_INSET),
        width,
        height,
    }
}

pub fn surface(
    mode: Mode,
    viewport_height: f32,
    anchors: usize,
    tabs: usize,
    selected_open: Option<usize>,
) -> Surface {
    let room = viewport_height - 2. * space::SHEET_INSET;
    let fits = |tabs: usize| rail_height(anchors, tabs) <= room;
    let tabs = (0..=tabs).rev().find(|&shown| fits(shown)).unwrap_or(0);
    match mode {
        Mode::Rail => Surface {
            rect: centred(
                space::RAIL_LEFT,
                size::RAIL,
                rail_height(anchors, tabs).min(room),
                viewport_height,
            ),
            radius: radius::RAIL,
            tabs,
        },
        Mode::Bezel => Surface {
            rect: centred(
                space::BEZEL_LEFT,
                size::BEZEL,
                bezel_height(tabs, selected_open.is_some_and(|at| at < tabs)).min(room),
                viewport_height,
            ),
            radius: radius::BEZEL,
            tabs,
        },
        Mode::Sheet => Surface {
            rect: Rect {
                x: space::SHEET_INSET,
                y: space::SHEET_INSET,
                width: size::SHEET,
                height: room.max(0.),
            },
            radius: radius::SHEET,
            tabs,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MODES: [Mode; 3] = [Mode::Rail, Mode::Bezel, Mode::Sheet];

    #[test]
    fn the_panel_holds_its_surface_and_room_for_the_shadow() {
        for mode in MODES {
            let shown = surface(mode, 800., 4, 6, Some(0));
            assert!(shown.rect.x >= 0.);
            assert_eq!(
                panel_width(mode) - shown.rect.right(),
                size::SHADOW_ROOM,
                "{mode:?}"
            );
        }
    }

    #[test]
    fn the_bezel_is_narrower_than_the_rail_and_the_rail_than_the_sheet() {
        assert!(panel_width(Mode::Bezel) < panel_width(Mode::Rail));
        assert!(panel_width(Mode::Rail) < panel_width(Mode::Sheet));
        let rail = surface(Mode::Rail, 800., 2, 5, Some(0)).rect;
        let bezel = surface(Mode::Bezel, 800., 2, 5, Some(0)).rect;
        assert_eq!((rail.width, bezel.width), (44., 6.));
        assert!(bezel.height <= rail.height);
    }

    #[test]
    fn the_rail_and_bezel_float_centred_on_the_left_edge() {
        for mode in [Mode::Rail, Mode::Bezel] {
            let rect = surface(mode, 900., 3, 4, Some(0)).rect;
            assert!(
                (rect.y - (900. - rect.bottom())).abs() < 0.01,
                "{mode:?} {rect:?}"
            );
            assert!(rect.x < space::RAIL_LEFT + 1.);
        }
    }

    #[test]
    fn the_rail_grows_by_its_anchor_rows_and_tab_items() {
        let empty = surface(Mode::Rail, 900., 0, 0, None).rect.height;
        assert_eq!(empty, size::RAIL, "an empty rail is a round pill");
        let one_tab = surface(Mode::Rail, 900., 0, 1, Some(0)).rect.height;
        assert_eq!(one_tab, 2. * space::RAIL_PAD + size::RAIL_TAB_HEIGHT);
        let anchors = surface(Mode::Rail, 900., 6, 0, None).rect.height;
        let rows = 3. * size::RAIL_ICON + 2. * space::GRID_GAP;
        assert_eq!(anchors, 2. * space::RAIL_PAD + rows);
        let both = surface(Mode::Rail, 900., 6, 1, Some(0)).rect.height;
        assert_eq!(
            both,
            2. * space::RAIL_PAD + rows + space::RAIL_SECTION + size::RAIL_TAB_HEIGHT
        );
        let five = surface(Mode::Rail, 900., 5, 0, None).rect.height;
        assert_eq!(five, anchors, "five anchors still take three rows");
    }

    #[test]
    fn a_short_window_shows_only_the_tabs_that_fit() {
        let tall = surface(Mode::Rail, 2000., 6, 40, Some(0));
        assert_eq!(tall.tabs, 40);
        let short = surface(Mode::Rail, 400., 6, 40, Some(0));
        assert!(short.tabs < 40 && short.tabs > 0);
        assert!(short.rect.bottom() <= 400. - space::SHEET_INSET);
        assert!(short.rect.y >= space::SHEET_INSET);
        let bezel = surface(Mode::Bezel, 400., 6, 40, Some(0));
        assert_eq!(bezel.tabs, short.tabs);
    }

    #[test]
    fn the_sheet_fills_the_height_inside_its_inset() {
        let sheet = surface(Mode::Sheet, 700., 2, 3, Some(0)).rect;
        assert_eq!(
            sheet,
            Rect {
                x: 8.,
                y: 8.,
                width: 284.,
                height: 684.
            }
        );
    }

    #[test]
    fn the_selected_tick_is_longer_on_the_bezel() {
        let plain = surface(Mode::Bezel, 900., 0, 10, None).rect.height;
        let picked = surface(Mode::Bezel, 900., 0, 10, Some(0)).rect.height;
        assert_eq!(picked - plain, bezel_tick(true) - bezel_tick(false));
        let hidden = surface(Mode::Bezel, 400., 6, 40, Some(39)).rect.height;
        let unpicked = surface(Mode::Bezel, 400., 6, 40, None).rect.height;
        assert_eq!(
            hidden, unpicked,
            "a selected tab past the fold draws no long tick"
        );
    }
}
