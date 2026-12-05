// Adapted from Zed's crates/ui/src/components/context_menu.rs
// (https://github.com/zed-industries/zed) at commit b36b283021c48f1712714b8a0e2ad6ffb578920b:
// the keyboard's walk over the selectable rows and the submenu's open and close. Copyright Zed
// Industries, Inc. Licensed under the GNU General Public License, version 3 or later.

use std::time::Instant;
use std::{rc::Rc, time::Duration};

use gpui::{
    AnyWindowHandle, App, Bounds, Context, Entity, FocusHandle, Focusable, Global, Hsla,
    KeyDownEvent, ModifiersChangedEvent, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    Pixels, Point, Radians, Rgba, Role, ScrollEvent, SharedString, Subscription, Task,
    TitlebarOptions, Transformation, Window, WindowBackgroundAppearance, WindowBounds,
    WindowHandle, WindowKind, WindowOptions, div, img, point, prelude::*, px, rgb, rgba, size, svg,
};

use crate::{
    elevation::Reach,
    list_keys::TypeAhead,
    shell::{MenuEntry, Shell, keystroke_label, row_spring},
    sortable::{self, Sent},
    text_input::{self, FieldMenu, TextInput},
};

pub use crate::tokens::menu::*;

pub const DARK_FILL: u32 = crate::tokens::floating::FILL | 0xff;
pub const LIGHT_FILL: u32 = crate::tokens::floating::LIGHT_FILL | 0xff;

const DRAG_SLOP: f32 = 4.;

pub struct Palette {
    pub fill: u32,
    pub rim: u32,
    pub label: u32,
    pub secondary: u32,
    pub line: u32,
    pub disabled: u32,
    pub destructive: u32,
}

const DARK: Palette = Palette {
    fill: DARK_FILL,
    rim: crate::tokens::floating::RIM,
    label: DARK_LABEL,
    secondary: DARK_SECONDARY,
    line: DARK_LINE,
    disabled: DARK_DISABLED,
    destructive: DARK_DESTRUCTIVE,
};

const LIGHT: Palette = Palette {
    fill: LIGHT_FILL,
    rim: crate::tokens::floating::LIGHT_RIM,
    label: LIGHT_LABEL,
    secondary: LIGHT_SECONDARY,
    line: LIGHT_LINE,
    disabled: LIGHT_DISABLED,
    destructive: LIGHT_DESTRUCTIVE,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Highlight {
    pub fill: Rgba,
    pub pressed: Rgba,
    pub label: Rgba,
}

impl Highlight {
    pub fn of(palette: &crate::palette::Palette) -> Self {
        Highlight {
            fill: palette.accent,
            pressed: palette.accent_pressed().into(),
            label: palette.accent_label,
        }
    }

    pub fn plate(light: bool) -> Self {
        let ink = rgba(if light { LIGHT_LABEL } else { DARK_LABEL });
        let plate = if light {
            crate::tokens::selected::plate::LIGHT
        } else {
            crate::tokens::selected::plate::DARK
        };
        Highlight {
            fill: rgba(if light { LIGHT_LIFT } else { DARK_LIFT }),
            pressed: Rgba {
                a: plate + PRESSED_STEP,
                ..ink
            },
            label: Rgba { a: 1., ..ink },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Swatch {
    pub from: u32,
    pub to: u32,
}

impl Swatch {
    pub fn dot(self, panel: Rgba) -> gpui::Div {
        crate::palette::Swatch::of_two(rgb(self.from), rgb(self.to)).draw(SWATCH, &[panel])
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub light: bool,
    pub accent: Highlight,
}

impl Default for Look {
    fn default() -> Self {
        Look::dark()
    }
}

impl Look {
    pub fn dark() -> Self {
        Look::plain(false)
    }

    pub fn of(palette: &crate::palette::Palette) -> Self {
        Look {
            light: palette.tone == crate::palette::Tone::Light,
            accent: Highlight::of(palette),
        }
    }

    pub fn plain(light: bool) -> Self {
        Look {
            light,
            accent: Highlight::of(&crate::palette::Palette::default()),
        }
    }

    pub fn palette(self) -> &'static Palette {
        if self.light { &LIGHT } else { &DARK }
    }

    pub fn plate(self) -> Highlight {
        Highlight::plate(self.light)
    }

    pub fn secondary(self) -> Rgba {
        let ink = rgba(self.palette().secondary);
        Rgba {
            a: crate::palette::Float::Menu.word(self.tone(), ink.a),
            ..ink
        }
    }

    pub fn disabled(self) -> Rgba {
        rgba(self.palette().disabled)
    }

    pub fn fill(self) -> Rgba {
        crate::palette::Float::Menu.fill(self.tone())
    }

    fn tone(self) -> crate::palette::Tone {
        match self.light {
            true => crate::palette::Tone::Light,
            false => crate::palette::Tone::Dark,
        }
    }
}

pub fn glass<E: Styled + ParentElement + gpui::prelude::FluentBuilder>(
    panel: E,
    light: bool,
    radius: f32,
    shadowed: bool,
) -> E {
    let look = Look::plain(light);
    let (top, end) = match light {
        true => (LIGHT_TOP_LIGHT, LIGHT_TOP_LIGHT_END),
        false => (DARK_TOP_LIGHT, DARK_TOP_LIGHT_END),
    };
    let inner = |color: u32, y: f32, spread: f32| gpui::BoxShadow {
        color: rgba(color).into(),
        offset: point(px(0.), px(y)),
        blur_radius: px(0.),
        spread_radius: px(spread),
        inset: true,
    };
    let mut shadows = match shadowed {
        true => crate::elevation::menu_shadow(),
        false => Vec::new(),
    };
    shadows.push(match light {
        true => inner(LIGHT_INNER_RIM, 0., 2.),
        false => inner(DARK_TOP_LINE, 2., 0.),
    });
    panel
        .when(shadowed, |panel| panel.rounded(px(radius)))
        .bg(look.fill())
        .border_1()
        .border_color(rgba(look.palette().rim))
        .shadow(shadows)
        .child(
            div()
                .absolute()
                .inset_0()
                .when(shadowed, |light| light.rounded(px(radius)))
                .bg(gpui::linear_gradient(
                    180.,
                    gpui::linear_color_stop(rgba(top), 0.),
                    gpui::linear_color_stop(rgba(end), TOP_LIGHT_STOP),
                )),
        )
}

pub fn lift(light: bool) -> Vec<gpui::BoxShadow> {
    let shadow = |color: u32, y: f32, blur: f32, spread: f32, inset: bool| gpui::BoxShadow {
        color: rgba(color).into(),
        offset: point(px(0.), px(y)),
        blur_radius: px(blur),
        spread_radius: px(spread),
        inset,
    };
    let (top, ring) = match light {
        true => (LIGHT_LIFT_TOP, LIGHT_LIFT_RING),
        false => (DARK_LIFT_TOP, DARK_LIFT_RING),
    };
    let mut shadows = vec![
        shadow(top, LIFT_TOP_Y, 0., 0., true),
        shadow(ring, 0., 0., HAIRLINE, false),
    ];
    if light {
        shadows.push(shadow(
            LIGHT_LIFT_DROP,
            LIFT_DROP_Y,
            LIFT_DROP_BLUR,
            0.,
            false,
        ));
    }
    shadows
}

fn shortcut_label(keys: &str) -> String {
    let label = keystroke_label(keys);
    match keys.ends_with("-click") {
        true => label.replace("CLICK", "Click"),
        false => label,
    }
}

fn mono_face(cx: &App) -> &'static str {
    let text = cx.text_system();
    (crate::face::MONO.iter())
        .find(|name| {
            let id = text.resolve_font(&gpui::font(**name));
            (text.get_font_for_id(id)).is_some_and(|font| font.family == **name)
        })
        .map_or(crate::face::UI, |name| name)
}

pub trait Host {
    fn show(&self, frame: Bounds<Pixels>, panels: &[Bounds<Pixels>]);
    fn glass(&self, _panels: &[(Bounds<Pixels>, f32)], _light: bool) {}
    fn hide(&self);
    fn press_under(&self, _at: Point<Pixels>, _cx: &mut App) -> bool {
        false
    }
    fn blends(&self) -> bool {
        true
    }
}

pub struct Request {
    pub items: Vec<MenuEntry>,
    pub at: Point<Pixels>,
    pub area: Bounds<Pixels>,
    pub look: Look,
    pub chosen: Chosen,
    pub reorder: Option<Reorder>,
}

#[derive(Clone)]
pub struct Reorder {
    pub moved: Rc<dyn Fn(usize, Option<usize>, &mut App)>,
    pub undo: Rc<dyn Fn(&mut App)>,
}

struct ReorderNext(Reorder);

impl Global for ReorderNext {}

pub fn reorder_next(reorder: Reorder, cx: &mut App) {
    cx.set_global(ReorderNext(reorder));
}

fn take_reorder(cx: &mut App) -> Option<Reorder> {
    let next = cx.try_global::<ReorderNext>().map(|next| next.0.clone());
    if next.is_some() {
        cx.remove_global::<ReorderNext>();
    }
    next
}

pub type Chosen = Box<dyn FnOnce(Closed, &mut App)>;

pub use woven_text_input::menu::Closed;

pub type Stays = Rc<dyn Fn(&mut App) -> bool>;

const STAYED: &str = "browser: menu picked a row that stays";

#[derive(Clone, Copy, Debug, PartialEq)]
enum Closing {
    Chose(usize),
    PressedOutside,
    Left,
    Escape,
    Shortcut,
    ReleasedOutside,
    Replaced,
}

impl Closing {
    fn closed(self) -> Closed {
        match self {
            Closing::Chose(item) => Closed::Chose(item),
            Closing::Left => Closed::Left,
            _ => Closed::Otherwise,
        }
    }

    fn line(self, at: Point<Pixels>) -> String {
        let how = match self {
            Closing::Chose(_) => "picked",
            Closing::PressedOutside => "pressed outside",
            Closing::Left => "left",
            Closing::Escape => "escape",
            Closing::Shortcut => "shortcut",
            Closing::ReleasedOutside => "released outside",
            Closing::Replaced => "another menu",
        };
        format!(
            "browser: menu at {} {} closed by {how}",
            f32::from(at.x),
            f32::from(at.y)
        )
    }
}

pub fn picked(chosen: impl FnOnce(Option<usize>, &mut App) + 'static) -> Chosen {
    Box::new(move |closed: Closed, cx: &mut App| chosen(closed.chosen(), cx))
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Level {
    parent: Option<usize>,
    items: Vec<usize>,
    bounds: Bounds<Pixels>,
    tops: Vec<f32>,
    checks: bool,
    icons: bool,
    scroll: Option<Scroll>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Scroll {
    first: usize,
    last: usize,
    top: f32,
    shown: f32,
    whole: f32,
    by: f32,
}

impl Scroll {
    fn holds(&self, row: usize) -> bool {
        (self.first..=self.last).contains(&row)
    }

    fn to(mut self, by: f32) -> Scroll {
        self.by = by.clamp(0., self.whole - self.shown);
        self
    }
}

fn scroll_run(heights: &[(bool, f32)]) -> Option<(usize, usize, f32, f32)> {
    let first = heights.iter().position(|&(scrolls, _)| scrolls)?;
    let last = first
        + heights[first..]
            .iter()
            .take_while(|&&(scrolls, _)| scrolls)
            .count()
        - 1;
    let run = &heights[first..=last];
    (run.len() > SCROLL_ROWS as usize).then(|| {
        let shown = run.iter().take(SCROLL_ROWS as usize).map(|&(_, h)| h).sum();
        (first, last, shown, run.iter().map(|&(_, h)| h).sum())
    })
}

fn row_height(entry: &MenuEntry, choices: bool) -> f32 {
    if entry.field {
        return FIELD_ROW;
    }
    match (entry.title.is_empty(), choices) {
        (true, _) => LINE,
        (false, true) => QUIET_ROW,
        (false, false) => ROW,
    }
}

impl Level {
    fn takes(&self, at: usize, point: Point<Pixels>, entries: &[MenuEntry]) -> bool {
        let shows = self
            .scroll
            .filter(|scroll| scroll.holds(at))
            .is_none_or(|scroll| {
                let y = f32::from(point.y - self.bounds.origin.y);
                (scroll.top..scroll.top + scroll.shown).contains(&y)
            });
        shows && self.row_bounds(at, entries).contains(&point)
    }

    fn revealing(&self, at: usize, entries: &[MenuEntry]) -> Option<Scroll> {
        let scroll = self.scroll.filter(|scroll| scroll.holds(at))?;
        let top = self.tops[at] - scroll.top;
        let bottom = top + row_height(&entries[self.items[at]], self.checks);
        let by = scroll.by.min(top).max(bottom - scroll.shown);
        Some(scroll.to(by))
    }

    fn radii(&self) -> (f32, f32) {
        match self.checks {
            true => (QUIET_RADIUS, QUIET_ROW_RADIUS),
            false => (RADIUS, ROW_RADIUS),
        }
    }

    fn row_bounds(&self, at: usize, entries: &[MenuEntry]) -> Bounds<Pixels> {
        let height = row_height(&entries[self.items[at]], self.checks);
        let by = (self.scroll.filter(|scroll| scroll.holds(at))).map_or(0., |scroll| scroll.by);
        let origin = self.bounds.origin + point(px(PADDING), px(self.tops[at] - by));
        Bounds::new(
            origin,
            size(self.bounds.size.width - px(2. * PADDING), px(height)),
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Layout {
    levels: Vec<Level>,
    pub(crate) frame: Bounds<Pixels>,
}

impl Layout {
    fn level_of(&self, entry: usize) -> Option<usize> {
        self.levels
            .iter()
            .position(|level| level.parent == Some(entry))
    }

    pub(crate) fn opaque(mut self) -> Layout {
        for level in &mut self.levels {
            let (origin, end) = (level.bounds.origin, level.bounds.bottom_right());
            level.bounds =
                Bounds::from_corners(origin.map(|at| at.floor()), end.map(|at| at.ceil()));
        }
        self.frame = framed(
            &self.levels,
            Reach {
                above: 0.,
                below: 0.,
                sides: 0.,
            },
        );
        self
    }
}

fn framed(levels: &[Level], reach: Reach) -> Bounds<Pixels> {
    let union =
        (levels.iter().skip(1)).fold(levels[0].bounds, |all, level| all.union(&level.bounds));
    Bounds::from_corners(
        (union.origin - point(px(reach.sides), px(reach.above))).map(|at| at.floor()),
        (union.bottom_right() + point(px(reach.sides), px(reach.below))).map(|at| at.ceil()),
    )
}

fn panel_width(
    entries: &[MenuEntry],
    items: &[usize],
    checks: bool,
    icons: bool,
    width_of: &dyn Fn(&str) -> f32,
) -> f32 {
    let widest = (items
        .iter()
        .flat_map(|&at| std::iter::once(at).chain(alternate_of(entries, at))))
    .map(|at| &entries[at])
    .filter(|entry| !entry.title.is_empty())
    .map(|entry| {
        let trailing = match &entry.shortcut {
            Some(keys) => GAP + width_of(&shortcut_label(keys)),
            None => 0.,
        };
        let detail = (entry.detail.as_ref()).map_or(0., |detail| DETAIL_GAP + width_of(detail));
        width_of(&entry.title) + detail + trailing
    })
    .fold(0., f32::max);
    let submenus = items
        .iter()
        .any(|&at| entries.iter().any(|each| each.parent == Some(at)));
    let lead = if checks { CHECK + GAP } else { 0. };
    let swatches = !icons && items.iter().any(|&at| entries[at].swatch.is_some());
    let lead = lead + if swatches { SWATCH + GAP } else { 0. };
    let pages = items.iter().any(|&at| entries[at].page);
    let lead = lead + if pages { FAVICON + GAP } else { 0. };
    let lead = lead + if icons { ICON + GAP } else { 0. };
    let chevron = if submenus { GAP + CHEVRON } else { 0. };
    let out = items.iter().any(|&at| entries[at].out);
    let chevron = chevron + if out { GAP + OUT_ARROW } else { 0. };
    (2. * (PADDING + ROW_X) + lead + widest + chevron).clamp(MIN_WIDTH, MAX_WIDTH)
}

fn has_icons(entries: &[MenuEntry], items: &[usize]) -> bool {
    (items.iter()).any(|&at| {
        entries[at].icon.is_some() || entries[at].mark.is_some() || entries[at].maker_mark.is_some()
    })
}

fn alternate_of(entries: &[MenuEntry], item: usize) -> Option<usize> {
    entries
        .get(item + 1)
        .is_some_and(|next| next.alternate)
        .then_some(item + 1)
}

pub(crate) fn as_held(entries: &[MenuEntry], item: usize, alt: bool) -> usize {
    alternate_of(entries, item).filter(|_| alt).unwrap_or(item)
}

fn clamped(origin: Point<Pixels>, size: (f32, f32), area: Bounds<Pixels>) -> Point<Pixels> {
    let (left, top) = (f32::from(area.left()) + EDGE, f32::from(area.top()) + EDGE);
    let (right, bottom) = (
        f32::from(area.right()) - EDGE,
        f32::from(area.bottom()) - EDGE,
    );
    let x = f32::from(origin.x).min(right - size.0).max(left);
    let y = f32::from(origin.y).min(bottom - size.1).max(top);
    point(px(x), px(y))
}

fn marked(entry: &MenuEntry) -> bool {
    entry.checked || entry.stays.is_some()
}

#[cfg(test)]
pub(crate) fn height(entries: &[MenuEntry]) -> f32 {
    let top = (entries.iter()).filter(|entry| entry.parent.is_none() && !entry.alternate);
    let choices = top.clone().any(marked);
    let heights: Vec<(bool, f32)> =
        (top.map(|entry| (entry.scrolls, row_height(entry, choices) + ROW_GAP))).collect();
    let rows: f32 = heights.iter().map(|&(_, height)| height).sum();
    let hidden = scroll_run(&heights).map_or(0., |(_, _, shown, whole)| whole - shown);
    let last = if heights.is_empty() { 0. } else { ROW_GAP };
    PADDING + rows - last - hidden + PADDING
}

pub(crate) fn lay_out(
    entries: &[MenuEntry],
    at: Point<Pixels>,
    area: Bounds<Pixels>,
    width_of: &dyn Fn(&str) -> f32,
) -> Layout {
    lay_out_wide(entries, at, area, width_of, 0., false)
}

fn lay_out_wide(
    entries: &[MenuEntry],
    at: Point<Pixels>,
    area: Bounds<Pixels>,
    width_of: &dyn Fn(&str) -> f32,
    least: f32,
    choices: bool,
) -> Layout {
    let parents: Vec<Option<usize>> = std::iter::once(None)
        .chain(
            (0..entries.len())
                .filter(|&at| entries.iter().any(|e| e.parent == Some(at)))
                .map(Some),
        )
        .collect();
    let mut levels: Vec<Level> = Vec::new();
    for parent in parents {
        let items: Vec<usize> = (0..entries.len())
            .filter(|&at| entries[at].parent == parent && !entries[at].alternate)
            .collect();
        let checks =
            items.iter().any(|&item| marked(&entries[item])) || (choices && parent.is_none());
        let heights: Vec<(bool, f32)> = (items.iter())
            .map(|&item| {
                let height = row_height(&entries[item], checks) + ROW_GAP;
                (entries[item].scrolls, height)
            })
            .collect();
        let run = scroll_run(&heights);
        let mut tops = Vec::with_capacity(items.len());
        let mut y = PADDING;
        let mut scroll = None;
        for (row, &(_, height)) in heights.iter().enumerate() {
            if let Some((first, _, shown, whole)) = run
                && row == first
            {
                scroll = Some(Scroll {
                    first,
                    last: run.map_or(first, |run| run.1),
                    top: y,
                    shown,
                    whole,
                    by: 0.,
                });
            }
            tops.push(y);
            y += height;
            if let Some((_, last, shown, whole)) = run
                && row == last
            {
                y -= whole - shown;
            }
        }
        if !items.is_empty() {
            y -= ROW_GAP;
        }
        let icons = has_icons(entries, &items);
        let width = panel_width(entries, &items, checks, icons, width_of);
        let width = if parent.is_none() {
            width.max(least)
        } else {
            width
        };
        let size = (width, y + PADDING);
        let origin = match parent {
            None => {
                let (x, y) = (f32::from(at.x), f32::from(at.y));
                let x = if x + size.0 > f32::from(area.right()) - EDGE {
                    x - size.0
                } else {
                    x
                };
                let y = if y + size.1 > f32::from(area.bottom()) - EDGE {
                    y - size.1
                } else {
                    y
                };
                clamped(point(px(x), px(y)), size, area)
            }
            Some(parent) => {
                let Some(above) = levels.iter().find(|level| level.items.contains(&parent)) else {
                    continue;
                };
                let row = above.row_bounds(
                    above.items.iter().position(|&i| i == parent).unwrap_or(0),
                    entries,
                );
                let right = f32::from(above.bounds.right()) - OVERLAP;
                let x = if right + size.0 > f32::from(area.right()) - EDGE {
                    f32::from(above.bounds.left()) + OVERLAP - size.0
                } else {
                    right
                };
                clamped(point(px(x), row.origin.y - px(PADDING)), size, area)
            }
        };
        let bounds = Bounds::new(origin, gpui::size(px(size.0), px(size.1)));
        levels.push(Level {
            parent,
            items,
            bounds,
            tops,
            checks,
            icons,
            scroll,
        });
    }
    let frame = framed(&levels, crate::elevation::menu_reach());
    Layout { levels, frame }
}

pub(crate) fn lay_out_over(
    entries: &[MenuEntry],
    at: Point<Pixels>,
    area: Bounds<Pixels>,
    width_of: &dyn Fn(&str) -> f32,
) -> Layout {
    let layout = lay_out(entries, at, area, width_of);
    let root = &layout.levels[0];
    let Some(row) = root.items.iter().position(|&item| entries[item].over) else {
        return layout;
    };
    let lead = if root.checks { CHECK + GAP } else { 0. };
    let bounds = root.row_bounds(row, entries);
    let lower = (f32::from(bounds.size.height) - ROW) / 2.;
    let title = bounds.origin + point(px(ROW_X + lead), px(lower));
    lay_out(entries, at - (title - root.bounds.origin), area, width_of)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hit {
    Row(usize, usize),
    Panel(usize),
    Outside,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Key {
    Up,
    Down,
    First,
    Last,
    Right,
    Left,
    Choose,
    Escape,
    Char(char),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Outcome {
    Stay,
    Pick(usize),
    Escape,
    ReleasedOutside,
    Moved(usize, Option<usize>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Open {
    level: usize,
    highlight: Option<usize>,
}

pub(crate) struct Tracking {
    entries: Vec<MenuEntry>,
    layout: Layout,
    open: Vec<Open>,
    press: Option<Option<Point<Pixels>>>,
    pressed: bool,
    pointer: Option<Point<Pixels>>,
    resting: Option<Instant>,
    typed: TypeAhead,
    sorting: Sorting,
}

#[derive(Default)]
pub(crate) struct Sorting {
    pub(crate) on: bool,
    pub(crate) start: Option<Instant>,
    grab: Option<Grab>,
    held: Option<Held>,
    sent: Sent<usize>,
    moves: Vec<(usize, Option<usize>)>,
    last: Option<Instant>,
}

#[derive(Clone, Copy)]
struct Grab {
    item: usize,
    press: Point<Pixels>,
    offset: f32,
}

#[derive(Clone, Copy)]
struct Held {
    item: usize,
    y: Pixels,
    offset: f32,
    slot: usize,
}

pub(crate) fn in_triangle(
    at: Point<Pixels>,
    a: Point<Pixels>,
    b: Point<Pixels>,
    c: Point<Pixels>,
) -> bool {
    let cross = |p: Point<Pixels>, q: Point<Pixels>, r: Point<Pixels>| {
        f32::from(q.x - p.x) * f32::from(r.y - p.y) - f32::from(q.y - p.y) * f32::from(r.x - p.x)
    };
    let (d1, d2, d3) = (cross(a, b, at), cross(b, c, at), cross(c, a, at));
    let negative = d1 < 0. || d2 < 0. || d3 < 0.;
    let positive = d1 > 0. || d2 > 0. || d3 > 0.;
    !(negative && positive)
}

impl Tracking {
    pub(crate) fn new(entries: Vec<MenuEntry>, mut layout: Layout, at: Point<Pixels>) -> Self {
        let over = (layout.levels[0].items.iter().copied()).find(|&item| {
            entries[item].over && entries[item].enabled && !entries[item].title.is_empty()
        });
        let root = &layout.levels[0];
        let checked = (root.items.iter()).position(|&item| entries[item].checked);
        if let Some(scroll) = checked.and_then(|row| root.revealing(row, &entries)) {
            layout.levels[0].scroll = Some(scroll);
        }
        Tracking {
            entries,
            layout,
            open: vec![Open {
                level: 0,
                highlight: over,
            }],
            press: Some(over.is_none().then_some(at)),
            pressed: false,
            pointer: Some(at),
            resting: None,
            typed: TypeAhead::default(),
            sorting: Sorting::default(),
        }
    }

    fn open_submenus(&self) -> Vec<usize> {
        self.open[1..]
            .iter()
            .filter_map(|open| self.layout.levels[open.level].parent)
            .collect()
    }

    fn selectable(&self, entry: usize) -> bool {
        let entry = &self.entries[entry];
        entry.enabled && !entry.title.is_empty()
    }

    #[cfg(test)]
    pub(crate) fn highlights(&self) -> Vec<Option<usize>> {
        self.open.iter().map(|open| open.highlight).collect()
    }

    #[cfg(test)]
    fn highlighted(&self) -> Vec<&str> {
        (self.open.iter().filter_map(|open| open.highlight))
            .map(|at| self.entries[at].title.as_ref())
            .collect()
    }

    fn hit(&self, at: Point<Pixels>) -> Hit {
        for open in self.open.iter().rev() {
            let level = &self.layout.levels[open.level];
            if !level.bounds.contains(&at) {
                continue;
            }
            let row = (0..level.items.len()).find(|&row| level.takes(row, at, &self.entries));
            return match row {
                Some(row)
                    if !self.entries[level.items[row]].title.is_empty()
                        && !self.entries[level.items[row]].field =>
                {
                    Hit::Row(open.level, level.items[row])
                }
                _ => Hit::Panel(open.level),
            };
        }
        Hit::Outside
    }

    fn point_at(&mut self, at: Point<Pixels>) {
        let depth = |open: &[Open], level| open.iter().position(|each| each.level == level);
        match self.hit(at) {
            Hit::Row(level, item) => {
                let Some(k) = depth(&self.open, level) else {
                    return;
                };
                let sub = self.layout.level_of(item);
                if sub.is_some() && self.open.get(k + 1).map(|next| next.level) == sub {
                    self.open.truncate(k + 2);
                    self.open[k + 1].highlight = None;
                    self.open[k].highlight = Some(item);
                    return;
                }
                self.open.truncate(k + 1);
                let selectable = self.selectable(item);
                self.open[k].highlight = selectable.then_some(item);
                if let Some(level) = sub.filter(|_| selectable) {
                    self.open.push(Open {
                        level,
                        highlight: None,
                    });
                }
            }
            Hit::Panel(level) => {
                if let Some(k) = depth(&self.open, level) {
                    self.open.truncate(k + 1);
                    self.open[k].highlight = None;
                }
            }
            Hit::Outside => {
                if let Some(last) = self.open.last_mut() {
                    last.highlight = None;
                }
            }
        }
    }

    fn safe(&self, from: Point<Pixels>, to: Point<Pixels>) -> bool {
        let [.., parent, sub] = self.open[..] else {
            return false;
        };
        let level = &self.layout.levels[sub.level];
        if from == to || level.bounds.contains(&to) || parent.highlight != level.parent {
            return false;
        }
        if matches!(self.hit(to), Hit::Row(_, item) if Some(item) == level.parent) {
            return false;
        }
        let beside = &self.layout.levels[parent.level].bounds;
        let x = if level.bounds.left() >= beside.center().x {
            level.bounds.left()
        } else {
            level.bounds.right()
        };
        in_triangle(
            to,
            from,
            point(x, level.bounds.top()),
            point(x, level.bounds.bottom()),
        )
    }

    pub(crate) fn moved(&mut self, at: Point<Pixels>, now: Instant) -> bool {
        if let Some(press) = self.press.as_mut() {
            press.get_or_insert(at);
        }
        if self.hold(at) {
            self.pointer = Some(at);
            self.resting = None;
            return false;
        }
        if self.pointer == Some(at) {
            return false;
        }
        let from = self.pointer.replace(at);
        if from.is_some_and(|from| self.safe(from, at)) {
            self.resting = Some(now);
            return true;
        }
        self.resting = None;
        self.point_at(at);
        false
    }

    pub(crate) fn rested(&mut self, now: Instant) -> Option<Duration> {
        let rested = now.duration_since(self.resting?);
        let rest = Duration::from_secs_f32(SUBMENU_REST);
        if rested < rest {
            return Some(rest - rested);
        }
        self.resting = None;
        if let Some(at) = self.pointer {
            self.point_at(at);
        }
        None
    }

    pub(crate) fn pressed(&mut self, at: Point<Pixels>) -> bool {
        self.press = None;
        if self.hit(at) == Hit::Outside {
            return false;
        }
        self.pressed = true;
        self.pointer = Some(at);
        self.resting = None;
        self.point_at(at);
        self.sorting.grab = self.grab_at(at);
        true
    }

    pub(crate) fn released(&mut self, at: Point<Pixels>) -> Outcome {
        self.sorting.grab = None;
        if let Some(held) = self.sorting.held.take() {
            self.press = None;
            self.pressed = false;
            return self.drop_held(Held { y: at.y, ..held }, at);
        }
        let opening = self.press.take();
        let pressed = std::mem::replace(&mut self.pressed, false);
        match opening {
            Some(None) => return Outcome::Stay,
            Some(Some(press)) => {
                let (dx, dy) = (f32::from(at.x - press.x), f32::from(at.y - press.y));
                if dx.hypot(dy) <= DRAG_SLOP {
                    return Outcome::Stay;
                }
            }
            None if !pressed => return Outcome::Stay,
            None => {}
        }
        match self.hit(at) {
            Hit::Row(_, item) if opening.is_some() && self.entries[item].over => Outcome::Stay,
            Hit::Row(_, item) if self.selectable(item) && self.layout.level_of(item).is_none() => {
                Outcome::Pick(item)
            }
            Hit::Outside if opening.is_some() => Outcome::ReleasedOutside,
            _ => Outcome::Stay,
        }
    }

    fn deepest(&mut self) -> (usize, Vec<usize>) {
        if self.open.len() > 1
            && self
                .open
                .last()
                .is_some_and(|last| last.highlight.is_none())
        {
            self.open.pop();
        }
        let k = self.open.len() - 1;
        let items = self.layout.levels[self.open[k].level].items.clone();
        (
            k,
            items
                .into_iter()
                .filter(|&item| self.selectable(item))
                .collect(),
        )
    }

    fn open_submenu(&mut self) -> bool {
        let Some(item) = self.open.last().and_then(|last| last.highlight) else {
            return false;
        };
        let Some(level) = self.layout.level_of(item) else {
            return false;
        };
        let first = (self.layout.levels[level].items.iter())
            .copied()
            .find(|&each| self.selectable(each));
        self.open.push(Open {
            level,
            highlight: first,
        });
        true
    }

    pub(crate) fn key(&mut self, key: Key, now: Instant) -> Outcome {
        if let Key::Char(c) = key {
            self.type_select(c, now);
            return Outcome::Stay;
        }
        if key == Key::Escape && self.sorting.held.is_some() {
            self.put_back();
            return Outcome::Stay;
        }
        let (k, items) = self.deepest();
        let current = self.open[k]
            .highlight
            .and_then(|item| items.iter().position(|&each| each == item));
        let to = |at: Option<usize>| at.and_then(|at| items.get(at).copied());
        match key {
            Key::Down => {
                let next = current.map_or(0, |at| (at + 1).min(items.len().saturating_sub(1)));
                if let Some(item) = to(Some(next)) {
                    self.open[k].highlight = Some(item);
                }
            }
            Key::Up => {
                let previous =
                    current.map_or(items.len().checked_sub(1), |at| Some(at.saturating_sub(1)));
                if let Some(item) = to(previous) {
                    self.open[k].highlight = Some(item);
                }
            }
            Key::First => {
                self.open[k].highlight = items.first().copied().or(self.open[k].highlight)
            }
            Key::Last => self.open[k].highlight = items.last().copied().or(self.open[k].highlight),
            Key::Right => {
                self.open_submenu();
            }
            Key::Left => {
                if self.open.len() > 1 {
                    self.open.pop();
                }
            }
            Key::Choose => {
                if let Some(item) = self.open[k].highlight
                    && !self.open_submenu()
                {
                    return Outcome::Pick(item);
                }
            }
            Key::Escape => {
                if self.open.len() == 1 {
                    return Outcome::Escape;
                }
                self.open.pop();
            }
            Key::Char(_) => {}
        }
        self.reveal();
        Outcome::Stay
    }

    fn sortable_run(&self) -> Option<(usize, usize)> {
        let items = &self.layout.levels[0].items;
        let first = items.iter().position(|&item| self.entries[item].reorders)?;
        let count = (items[first..].iter())
            .take_while(|&&item| self.entries[item].reorders)
            .count();
        Some((first, first + count - 1))
    }

    fn run_cells(&self, first: usize) -> (f32, f32) {
        let level = &self.layout.levels[0];
        let pitch = row_height(&self.entries[level.items[first]], level.checks) + ROW_GAP;
        (pitch, level.tops[first])
    }

    fn along_run(&self, y: Pixels) -> f32 {
        let level = &self.layout.levels[0];
        f32::from(y - level.bounds.origin.y) + level.scroll.map_or(0., |scroll| scroll.by)
    }

    fn grab_at(&self, at: Point<Pixels>) -> Option<Grab> {
        let Hit::Row(0, item) = self.hit(at) else {
            return None;
        };
        self.sortable_run()?;
        let at_row = self.layout.levels[0]
            .items
            .iter()
            .position(|&each| each == item)?;
        (self.sorting.on && self.entries[item].reorders).then(|| Grab {
            item,
            press: at,
            offset: self.along_run(at.y) - self.layout.levels[0].tops[at_row],
        })
    }

    fn held_offset(&self, held: Held) -> f32 {
        let Some((first, last)) = self.sortable_run() else {
            return 0.;
        };
        let Some(at) = (self.layout.levels[0].items.iter()).position(|&item| item == held.item)
        else {
            return 0.;
        };
        let (pitch, top) = self.run_cells(first);
        let middle = sortable::held_middle(self.along_run(held.y), held.offset, pitch);
        let (from, count) = (at - first, last - first + 1);
        sortable::held_offset(middle, top, pitch, from)
            .clamp(-(from as f32) * pitch, (count - 1 - from) as f32 * pitch)
    }

    pub(crate) fn row_offset(&self, item: usize) -> f32 {
        match self.sorting.held.filter(|held| held.item == item) {
            Some(held) => self.held_offset(held),
            None => self.sorting.sent.drawn(item, row_spring),
        }
    }

    pub(crate) fn is_held(&self, item: usize) -> bool {
        self.sorting.held.is_some_and(|held| held.item == item)
    }

    fn hold(&mut self, at: Point<Pixels>) -> bool {
        let Some(grab) = self.sorting.grab else {
            return false;
        };
        if self.sorting.held.is_none() {
            let (dx, dy) = (
                f32::from(at.x - grab.press.x),
                f32::from(at.y - grab.press.y),
            );
            if dx.hypot(dy) <= DRAG_SLOP {
                return false;
            }
            let (Some((first, _)), Some(from)) = (
                self.sortable_run(),
                (self.layout.levels[0].items.iter()).position(|&item| item == grab.item),
            ) else {
                return false;
            };
            self.sorting.held = Some(Held {
                item: grab.item,
                y: at.y,
                offset: grab.offset,
                slot: from - first,
            });
        }
        if let Some(held) = self.sorting.held.as_mut() {
            held.y = at.y;
        }
        self.aim();
        true
    }

    fn aim(&mut self) {
        let (Some(held), Some((first, last))) = (self.sorting.held, self.sortable_run()) else {
            return;
        };
        let Some(at) = (self.layout.levels[0].items.iter()).position(|&item| item == held.item)
        else {
            return;
        };
        let (pitch, top) = self.run_cells(first);
        let count = last - first + 1;
        let middle = sortable::held_middle(self.along_run(held.y), held.offset, pitch);
        let from = at - first;
        let gap = sortable::gap_at(&vec![pitch; count], top, from, middle);
        if gap == held.slot {
            return;
        }
        let items: Vec<usize> = self.layout.levels[0].items[first..=last].to_vec();
        let shifts = (sortable::shifts_for(count, from, gap, pitch).into_iter())
            .map(|(at, by)| (items[at], by))
            .collect();
        let start = self.sorting.start.unwrap_or_else(Instant::now);
        self.sorting
            .sent
            .send(items, shifts, None, start, row_spring);
        if let Some(held) = self.sorting.held.as_mut() {
            held.slot = gap;
        }
    }

    fn drop_held(&mut self, held: Held, at: Point<Pixels>) -> Outcome {
        let Some((first, _)) = self.sortable_run() else {
            return Outcome::Stay;
        };
        let from = (self.layout.levels[0].items.iter())
            .position(|&item| item == held.item)
            .map(|at| at - first);
        self.sorting.held = Some(held);
        self.aim();
        let slot = self.sorting.held.map_or(held.slot, |held| held.slot);
        self.sorting.held = None;
        let on_menu = self.layout.levels[0].bounds.contains(&at);
        let drawn = self.held_offset(Held { slot, ..held });
        if !on_menu || from == Some(slot) || from.is_none() {
            self.send_home(held.item, drawn);
            return Outcome::Stay;
        }
        let before = from
            .and_then(|from| from.checked_sub(1))
            .map(|before| self.layout.levels[0].items[first + before]);
        match self.permute(held.item, slot, Some(drawn)) {
            Some(after) => {
                self.sorting.moves.push((held.item, before));
                Outcome::Moved(held.item, after)
            }
            None => Outcome::Stay,
        }
    }

    fn put_back(&mut self) {
        let Some(held) = self.sorting.held.take() else {
            return;
        };
        let drawn = self.held_offset(held);
        self.send_home(held.item, drawn);
        self.press = None;
        self.pressed = false;
        self.sorting.grab = None;
    }

    fn send_home(&mut self, item: usize, drawn: f32) {
        let Some((first, last)) = self.sortable_run() else {
            return;
        };
        let items: Vec<usize> = self.layout.levels[0].items[first..=last].to_vec();
        let start = self.sorting.start.unwrap_or_else(Instant::now);
        self.sorting.sent.send(
            items,
            Default::default(),
            Some((item, drawn)),
            start,
            row_spring,
        );
    }

    fn permute(&mut self, item: usize, gap: usize, held: Option<f32>) -> Option<Option<usize>> {
        let (first, last) = self.sortable_run()?;
        let (pitch, _) = self.run_cells(first);
        let old: Vec<usize> = self.layout.levels[0].items[first..=last].to_vec();
        let from = old.iter().position(|&each| each == item)?;
        let mut new = old.clone();
        new.remove(from);
        let after = gap
            .checked_sub(1)
            .and_then(|before| new.get(before).copied());
        new.insert(gap.min(new.len()), item);
        let totals: Vec<f32> = (old.iter())
            .map(|&each| match (each == item, held) {
                (true, Some(held)) => held,
                _ => self.sorting.sent.drawn(each, row_spring),
            })
            .collect();
        let start = self.sorting.start.unwrap_or_else(Instant::now);
        self.sorting.sent.to.clear();
        for &each in &old {
            self.sorting.sent.slides.remove(&each);
        }
        for (now, &each) in new.iter().enumerate() {
            let was = old.iter().position(|&other| other == each)?;
            let total = totals[was] + (was as f32 - now as f32) * pitch;
            if total != 0. {
                self.sorting.sent.slides.insert(each, (total, start));
            }
        }
        self.layout.levels[0].items.splice(first..=last, new);
        Some(after)
    }

    pub(crate) fn can_undo(&self) -> bool {
        self.sorting.held.is_none() && !self.sorting.moves.is_empty()
    }

    pub(crate) fn undo_move(&mut self) -> bool {
        let Some((item, before)) = self.sorting.moves.pop() else {
            return false;
        };
        let Some((first, last)) = self.sortable_run() else {
            return false;
        };
        let others: Vec<usize> = self.layout.levels[0].items[first..=last]
            .iter()
            .copied()
            .filter(|&each| each != item)
            .collect();
        let gap = before
            .and_then(|before| others.iter().position(|&each| each == before))
            .map_or(0, |at| at + 1);
        self.permute(item, gap, None).is_some()
    }

    pub(crate) fn step_sorting(&mut self, now: Instant) -> bool {
        let mut again = false;
        if let Some(held) = self.sorting.held {
            again = true;
            let dt = self
                .sorting
                .last
                .map_or(0., |last| now.duration_since(last).as_secs_f32().min(0.05));
            self.sorting.last = Some(now);
            let level = &self.layout.levels[0];
            if let (Some(scroll), Some((first, _))) = (level.scroll, self.sortable_run()) {
                let (pitch, _) = self.run_cells(first);
                let panel = f32::from(held.y - level.bounds.origin.y);
                let middle = panel - held.offset + pitch / 2.;
                let step = crate::sortable::edge_scroll(
                    middle,
                    scroll.top,
                    scroll.shown,
                    REORDER_SCROLL_EDGE,
                    REORDER_SCROLL_SPEED,
                    dt,
                );
                if step != 0. {
                    let by = scroll.by + step;
                    self.layout.levels[0].scroll = Some(scroll.to(by));
                    self.aim();
                }
            }
        } else {
            self.sorting.last = None;
        }
        let (moving, _) = self.sorting.sent.step(row_spring);
        again || moving
    }

    fn reveal(&mut self) {
        for open in &self.open {
            let level = &self.layout.levels[open.level];
            let row = (open.highlight).and_then(|item| level.items.iter().position(|&i| i == item));
            if let Some(scroll) = row.and_then(|row| level.revealing(row, &self.entries)) {
                self.layout.levels[open.level].scroll = Some(scroll);
            }
        }
    }

    pub(crate) fn over_scroll(&self, at: Point<Pixels>) -> bool {
        (self.open.iter()).any(|open| {
            let level = &self.layout.levels[open.level];
            level.scroll.is_some_and(|scroll| {
                let y = f32::from(at.y - level.bounds.origin.y);
                level.bounds.contains(&at) && (scroll.top..scroll.top + scroll.shown).contains(&y)
            })
        })
    }

    pub(crate) fn scrolled(&mut self, at: Point<Pixels>, down: f32) {
        for open in self.open.clone() {
            let level = &mut self.layout.levels[open.level];
            if let Some(scroll) = level.scroll.filter(|_| level.bounds.contains(&at)) {
                level.scroll = Some(scroll.to(scroll.by + down));
            }
        }
        self.point_at(at);
    }

    fn type_select(&mut self, c: char, now: Instant) {
        let (k, items) = self.deepest();
        let at =
            (self.open[k].highlight).and_then(|item| items.iter().position(|&each| each == item));
        let titles: Vec<&str> = (items.iter())
            .map(|&item| self.entries[item].title.as_ref())
            .collect();
        if let Some(found) = self.typed.find(c, now, at, &titles) {
            self.open[k].highlight = Some(items[found]);
        }
    }

    pub(crate) fn find(&self, title: &str) -> Option<usize> {
        let (parent, title) = match title.split_once(" › ") {
            Some((parent, title)) => (Some(parent), title),
            None => (None, title),
        };
        (0..self.entries.len()).find(|&at| {
            let entry = &self.entries[at];
            entry.enabled
                && entry.title == title
                && self.layout.level_of(at).is_none()
                && parent.is_none_or(|parent| {
                    entry
                        .parent
                        .is_some_and(|up| self.entries[up].title == parent)
                })
        })
    }

    fn narrow(&mut self, entries: Vec<MenuEntry>, layout: Layout, typed: bool) {
        self.entries = entries;
        self.layout = layout;
        let first = (self.layout.levels[0].items.iter().copied())
            .find(|&item| self.selectable(item) && !self.entries[item].kept);
        self.open = vec![Open {
            level: 0,
            highlight: first.filter(|_| typed),
        }];
        self.resting = None;
    }
}

pub(crate) fn title_ink(entry: &MenuEntry, lit: bool, look: Look, on_fill: Rgba) -> Hsla {
    let palette = look.palette();
    match (lit, entry.enabled, entry.destructive) {
        _ if entry.header => look.secondary().into(),
        (true, ..) => on_fill.into(),
        (false, false, _) => look.disabled().into(),
        (false, true, true) => rgba(palette.destructive).into(),
        (false, true, false) if entry.offer => look.secondary().into(),
        (false, true, false) => rgba(palette.label).into(),
    }
}

pub(crate) fn narrowed(entries: &[MenuEntry], typed: &str) -> Vec<usize> {
    let typed = typed.trim().to_lowercase();
    if typed.is_empty() {
        return (0..entries.len())
            .filter(|&at| !entries[at].unmatched)
            .collect();
    }
    let root: Vec<usize> = (0..entries.len())
        .filter(|&at| entries[at].parent.is_none() && !entries[at].alternate)
        .collect();
    let row = |entry: &MenuEntry| {
        !entry.header && !entry.title.is_empty() && !entry.field && !entry.unmatched
    };
    let holds = |words: &str| words.to_lowercase().contains(&typed);
    let found = |entry: &MenuEntry| {
        row(entry)
            && !entry.offer
            && (holds(&entry.title) || (entry.page && entry.detail.as_deref().is_some_and(holds)))
    };
    let matches = |entry: &MenuEntry| {
        entry.field || (row(entry) && !entry.offer && entry.kept) || found(entry)
    };
    let none_found = !root
        .iter()
        .any(|&at| !entries[at].kept && found(&entries[at]));
    let mut left: Vec<usize> = Vec::new();
    for (k, &at) in root.iter().enumerate() {
        let entry = &entries[at];
        let stays = if entry.unmatched {
            none_found
        } else if entry.header {
            (root[k + 1..].iter())
                .map(|&next| &entries[next])
                .take_while(|next| !next.header && !next.title.is_empty())
                .any(|next| matches(next))
        } else {
            entry.title.is_empty() || matches(entry)
        };
        if stays {
            left.push(at);
        }
    }
    let mut root_left: Vec<usize> = Vec::new();
    for at in left {
        let line = entries[at].title.is_empty();
        let after_line_or_field = root_left
            .last()
            .is_none_or(|&last| entries[last].title.is_empty() || entries[last].field);
        if line && after_line_or_field {
            continue;
        }
        root_left.push(at);
    }
    if root_left
        .last()
        .is_some_and(|&last| entries[last].title.is_empty())
    {
        root_left.pop();
    }
    let mut kept = vec![false; entries.len()];
    for &at in &root_left {
        kept[at] = true;
    }
    for at in 0..entries.len() {
        let entry = &entries[at];
        if entry.alternate && at > 0 && entry.parent.is_none() {
            kept[at] = kept[at - 1];
        } else if let Some(parent) = entry.parent {
            kept[at] = kept[parent];
        }
    }
    (0..entries.len()).filter(|&at| kept[at]).collect()
}

pub(crate) fn searched_for(entries: Vec<MenuEntry>, typed: &str) -> Vec<MenuEntry> {
    (entries.into_iter())
        .map(|entry| match entry.unmatched {
            true => MenuEntry {
                title: entry.title.replace("{query}", typed.trim()).into(),
                ..entry
            },
            false => entry,
        })
        .collect()
}

pub(crate) fn kept_entries(entries: &[MenuEntry], left: &[usize]) -> Vec<MenuEntry> {
    (left.iter())
        .map(|&at| MenuEntry {
            parent: (entries[at].parent)
                .and_then(|parent| left.iter().position(|&each| each == parent)),
            ..entries[at].clone()
        })
        .collect()
}

pub(crate) fn described(entries: &[MenuEntry]) -> String {
    described_held(entries, false)
}

pub(crate) fn described_held(entries: &[MenuEntry], alt: bool) -> String {
    let mark = |entry: &MenuEntry, title: String| {
        let title = match &entry.detail {
            Some(detail) => format!("{title} [{detail}]"),
            None => title,
        };
        let title = match (entry.page, entry.favicon.is_some()) {
            (false, _) => title,
            (true, true) => format!("{title} (favicon)"),
            (true, false) => format!("{title} (globe)"),
        };
        match (entry.enabled, entry.checked) {
            _ if entry.header => format!("{title} (header)"),
            (false, _) => format!("{title} (disabled)"),
            (true, true) => format!("{title} (checked)"),
            (true, false) => title,
        }
    };
    fn walk(
        entries: &[MenuEntry],
        parent: Option<usize>,
        path: &str,
        alt: bool,
        mark: &dyn Fn(&MenuEntry, String) -> String,
        titles: &mut Vec<String>,
    ) {
        for (at, entry) in entries.iter().enumerate() {
            if entry.parent != parent || entry.title.is_empty() || entry.alternate || entry.field {
                continue;
            }
            let title = format!("{path}{}", entry.title);
            if entries
                .iter()
                .any(|each| each.parent == Some(at) && !each.title.is_empty())
            {
                walk(entries, Some(at), &format!("{title} › "), alt, mark, titles);
            } else {
                let held = &entries[as_held(entries, at, alt)];
                titles.push(mark(held, format!("{path}{}", held.title)));
            }
        }
    }
    let mut titles = Vec::new();
    walk(entries, None, "", alt, &mark, &mut titles);
    titles.join(", ")
}

pub(crate) fn key_of(event: &KeyDownEvent) -> Option<Key> {
    let keystroke = &event.keystroke;
    let alt = keystroke.modifiers.alt;
    Some(match keystroke.key.as_str() {
        "up" if alt => Key::First,
        "down" if alt => Key::Last,
        "up" => Key::Up,
        "down" => Key::Down,
        "home" | "pageup" => Key::First,
        "end" | "pagedown" => Key::Last,
        "right" => Key::Right,
        "left" => Key::Left,
        "enter" | "space" => Key::Choose,
        "escape" => Key::Escape,
        key => {
            let typed = keystroke.key_char.as_deref().unwrap_or(key);
            let mut chars = typed.chars();
            let c = chars
                .next()
                .filter(|c| !c.is_control() && chars.next().is_none())?;
            Key::Char(c)
        }
    })
}

struct Shown {
    tracking: Tracking,
    at: Point<Pixels>,
    look: Look,
    origin: Point<Pixels>,
    chosen: Option<Chosen>,
    logged: Option<usize>,
    logged_open: Vec<usize>,
    alt: bool,
    drawn: Option<bool>,
    asked: Instant,
    drawn_open: Vec<usize>,
    blends: bool,
    search: Option<Search>,
    led: Option<LetGo>,
    reorder: Option<Reorder>,
}

type LetGo = Rc<dyn Fn(&mut App)>;

struct LedByDrag(LetGo);

impl Global for LedByDrag {}

fn take_led(cx: &mut App) -> Option<LetGo> {
    let led = cx.try_global::<LedByDrag>().map(|led| led.0.clone());
    if led.is_some() {
        cx.remove_global::<LedByDrag>();
    }
    led
}

struct Search {
    field: Entity<TextInput>,
    all: Vec<MenuEntry>,
    left: Vec<usize>,
    typed: String,
    root: Bounds<Pixels>,
    area: Bounds<Pixels>,
    choices: bool,
    _typing: Subscription,
}

impl Shown {
    fn panels(&self) -> Vec<Bounds<Pixels>> {
        let layout = &self.tracking.layout;
        let at = |level: usize| {
            let bounds = layout.levels[level].bounds;
            Bounds::new(bounds.origin - layout.frame.origin, bounds.size)
        };
        match self.blends {
            true => (0..layout.levels.len()).map(at).collect(),
            false => self
                .tracking
                .open
                .iter()
                .map(|open| at(open.level))
                .collect(),
        }
    }

    fn glass(&self) -> Vec<(Bounds<Pixels>, f32)> {
        let layout = &self.tracking.layout;
        (self.tracking.open.iter())
            .map(|open| {
                let level = &layout.levels[open.level];
                let at = Bounds::new(level.bounds.origin - layout.frame.origin, level.bounds.size);
                (at, if self.blends { level.radii().0 } else { 0. })
            })
            .collect()
    }
}

pub struct ContextMenu {
    host: Rc<dyn Host>,
    focus: FocusHandle,
    shown: Option<Shown>,
    fixed: Option<Point<Pixels>>,
    _rest: Option<Task<()>>,
    a11y: bool,
    mono: &'static str,
}

struct MenuWindow(WindowHandle<ContextMenu>);

impl gpui::Global for MenuWindow {}

fn options(bounds: Bounds<Pixels>, show: bool) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: (!show).then_some(TitlebarOptions {
            title: None,
            appears_transparent: true,
            traffic_light_position: None,
        }),
        kind: if show {
            WindowKind::Normal
        } else {
            WindowKind::Floating
        },
        show,
        focus: show,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    }
}

fn open_window(
    host: Rc<dyn Host>,
    bounds: Bounds<Pixels>,
    fixed: Option<Point<Pixels>>,
    cx: &mut App,
) -> Option<WindowHandle<ContextMenu>> {
    let window = cx.open_window(options(bounds, fixed.is_some()), |_, cx| {
        cx.new(|cx| ContextMenu {
            host,
            focus: cx.focus_handle(),
            shown: None,
            fixed,
            _rest: None,
            a11y: false,
            mono: mono_face(cx),
        })
    });
    match window {
        Ok(window) => {
            cx.set_global(MenuWindow(window));
            Some(window)
        }
        Err(error) => {
            log!("couldn't open the menu's window: {error}");
            None
        }
    }
}

pub fn open(host: Rc<dyn Host>, cx: &mut App) -> Option<WindowHandle<ContextMenu>> {
    let bounds = Bounds::new(point(px(0.), px(0.)), size(px(MIN_WIDTH), px(MIN_WIDTH)));
    open_window(host, bounds, None, cx)
}

pub fn open_at(
    host: Rc<dyn Host>,
    bounds: Bounds<Pixels>,
    cx: &mut App,
) -> Option<WindowHandle<ContextMenu>> {
    open_window(host, bounds, Some(point(px(0.), px(0.))), cx)
}

fn update(
    cx: &mut App,
    change: impl FnOnce(&mut ContextMenu, &mut Window, &mut Context<ContextMenu>),
) {
    if let Some(window) = cx.try_global::<MenuWindow>().map(|menu| menu.0) {
        window.update(cx, change).ok();
    }
}

fn measure(window: &Window) -> impl Fn(&str) -> f32 + use<> {
    let system = window.text_system().clone();
    move |text: &str| {
        let text = SharedString::from(text.to_string());
        crate::tooltip::text_width(&text, TEXT, gpui::FontWeight::NORMAL, &system)
    }
}

pub fn show(request: Request, cx: &mut App) {
    let asked = Instant::now();
    crate::lazy_window::ready::<ContextMenu>(cx);
    let mut request = Some(request);
    let alt = (cx.active_window())
        .and_then(|window| {
            window
                .update(cx, |_, window, _| window.modifiers().alt)
                .ok()
        })
        .unwrap_or(false);
    update(cx, |menu, window, cx| {
        let Some(mut request) = request.take() else {
            return;
        };
        let unsearched = (request.items.iter().any(|item| item.unmatched)).then(|| {
            let all = request.items.clone();
            let left = narrowed(&all, "");
            request.items = kept_entries(&all, &left);
            (all, left)
        });
        menu.close(Closing::Replaced, cx);
        let width_of = measure(window);
        let layout = lay_out_over(&request.items, request.at, request.area, &width_of);
        let blends = menu.host.blends();
        let layout = if blends { layout } else { layout.opaque() };
        log!("browser: menu shown {}", described(&request.items));
        let reorder = request.reorder.clone().or_else(|| take_reorder(cx));
        if reorder.is_some() {
            let level = &layout.levels[0];
            for (at, &item) in level.items.iter().enumerate() {
                let row = level.row_bounds(at, &request.items);
                log!(
                    "browser: menu row {} at {} {}",
                    request.items[item].title,
                    f32::from(row.center().x).round(),
                    f32::from(row.center().y).round()
                );
            }
        }
        let frame = layout.frame;
        let origin = menu.fixed.unwrap_or(frame.origin);
        let search = (request.items.iter().any(|item| item.field)).then(|| {
            let palette = request.look.palette();
            let colors = text_input::Colors {
                caret: Some(rgba(palette.label).into()),
                ..text_input::Colors::placeholder(rgba(palette.secondary))
            };
            let placeholder = (request.items.iter().find(|item| item.field))
                .map(|item| item.title.clone())
                .unwrap_or_default();
            let field = cx.new(|cx| TextInput::new(placeholder, cx).follows(move |_| colors));
            Search {
                _typing: cx.observe_in(&field, window, |menu, _, window, cx| {
                    menu.narrow(window, cx)
                }),
                field,
                all: unsearched
                    .as_ref()
                    .map_or_else(|| request.items.clone(), |(all, _)| all.clone()),
                left: (unsearched.as_ref()).map_or_else(
                    || (0..request.items.len()).collect(),
                    |(_, left)| left.clone(),
                ),
                typed: String::new(),
                root: layout.levels[0].bounds,
                area: request.area,
                choices: layout.levels[0].checks,
            }
        });
        let led = take_led(cx);
        let mut tracking = Tracking::new(request.items, layout, request.at);
        tracking.sorting.on = reorder.is_some() && led.is_none() && search.is_none();
        let shown = Shown {
            tracking,
            at: request.at,
            look: request.look,
            origin,
            chosen: Some(request.chosen),
            logged: None,
            logged_open: Vec::new(),
            alt,
            drawn: None,
            asked,
            drawn_open: Vec::new(),
            blends,
            search,
            led,
            reorder,
        };
        let (panels, glass, light) = (shown.panels(), shown.glass(), shown.look.light);
        let focus = (shown.search.as_ref()).map_or_else(
            || menu.focus.clone(),
            |search| search.field.focus_handle(cx),
        );
        menu.shown = Some(shown);
        window.focus(&focus, cx);
        let host = menu.host.clone();
        cx.defer(move |_| {
            host.show(frame, &panels);
            host.glass(&glass, light);
        });
        cx.notify();
    });
}

pub fn lead_by_drag(let_go: impl Fn(&mut App) + 'static, cx: &mut App) {
    cx.set_global(LedByDrag(Rc::new(let_go)));
}

pub fn dragged_over(at: Point<Pixels>, cx: &mut App) {
    update(cx, |menu, _, cx| {
        if let Some(shown) = menu.shown.as_mut().filter(|shown| shown.led.is_some()) {
            shown.tracking.point_at(at);
            menu.changed(cx);
            cx.notify();
        }
    });
}

pub fn drag_target(cx: &mut App) -> Option<usize> {
    let mut target = None;
    update(cx, |menu, _, _| {
        let shown = menu.shown.as_ref().filter(|shown| shown.led.is_some());
        target = shown.and_then(|shown| shown.tracking.open[0].highlight);
    });
    target
}

pub fn drag_ended(cx: &mut App) {
    take_led(cx);
    update(cx, |menu, _, cx| {
        if menu.shown.as_ref().is_some_and(|shown| shown.led.is_some()) {
            menu.close(Closing::Left, cx);
        }
    });
}

pub fn highlight_first(cx: &mut App) {
    update(cx, |menu, _, cx| {
        let Some(shown) = menu.shown.as_mut() else {
            return;
        };
        if shown.tracking.open[0].highlight.is_none() {
            let outcome = shown.tracking.key(Key::First, Instant::now());
            menu.outcome(outcome, cx);
            menu.changed(cx);
        }
    });
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pointer {
    Moved,
    Pressed,
    RightPressed,
    Released,
    Scrolled,
}

pub fn pointer(event: Pointer, at: Point<Pixels>, cx: &mut App) -> bool {
    let mut taken = false;
    update(cx, |menu, _, cx| {
        taken = menu.pointer(event, at, cx);
        menu.changed(cx);
    });
    taken
}

pub fn dismissed(cx: &mut App) {
    update(cx, |menu, _, cx| menu.close(Closing::Left, cx));
}

pub fn undo_reorder(cx: &mut App) -> bool {
    let mut undone = false;
    update(cx, |menu, _, cx| undone = menu.undo_reorder(cx));
    undone
}

pub fn choose(title: &str, cx: &mut App) -> bool {
    let mut chosen = false;
    update(cx, |menu, _, cx| {
        let found = menu
            .shown
            .as_ref()
            .and_then(|shown| shown.tracking.find(title));
        if let Some(item) = found {
            chosen = true;
            menu.pick(item, cx);
        }
    });
    chosen
}

pub type ShowOver = dyn Fn(AnyWindowHandle, Request, &mut App);

pub fn field_menu(show: Rc<ShowOver>) -> FieldMenu {
    let entries = entries_menu(show).0;
    FieldMenu(Rc::new(move |items, at, from_keys, window, chosen, cx| {
        let items = (items.into_iter())
            .map(|(title, enabled)| MenuEntry::named(title, enabled))
            .collect();
        entries(items, at, from_keys, window, chosen, cx)
    }))
}

pub struct EntriesMenu(pub Rc<ShowEntries>);

pub type ShowEntries =
    dyn Fn(Vec<MenuEntry>, Point<Pixels>, bool, &Window, text_input::Chosen, &mut App);

impl Global for EntriesMenu {}

pub fn entries_menu(show: Rc<ShowOver>) -> EntriesMenu {
    EntriesMenu(Rc::new(move |items, at, from_keys, window, chosen, cx| {
        let handle = window.window_handle();
        let show = show.clone();
        cx.defer(move |cx| {
            let Ok(look) = cx.update_window(handle, |root, _, cx| match root.downcast::<Shell>() {
                Ok(shell) => shell.read(cx).menu_look(),
                Err(_) => Look::of(&crate::palette::current(cx)),
            }) else {
                return;
            };
            let chosen = Box::new(move |closed: Closed, cx: &mut App| {
                cx.update_window(handle, |_, window, cx| chosen(closed, window, cx))
                    .ok();
            });
            show(
                handle,
                Request {
                    items,
                    at,
                    area: Bounds::default(),
                    look,
                    chosen,
                    reorder: None,
                },
                cx,
            );
            if from_keys {
                highlight_first(cx);
            }
        });
    }))
}

impl ContextMenu {
    fn close(&mut self, closing: Closing, cx: &mut Context<Self>) {
        let Some(mut shown) = self.shown.take() else {
            return;
        };
        let closed = match closing.closed() {
            Closed::Chose(item) => Closed::Chose(as_held(&shown.tracking.entries, item, shown.alt)),
            closed => closed,
        };
        self._rest = None;
        let host = self.host.clone();
        cx.defer(move |_| host.hide());
        match closed {
            Closed::Chose(item) => {
                log!("browser: menu chose {}", shown.tracking.entries[item].title)
            }
            _ => log!("browser: menu closed"),
        }
        log!("{}", closing.line(shown.at));
        let closed = match (closed, &shown.search) {
            (Closed::Chose(item), Some(search)) => Closed::Chose(search.left[item]),
            (closed, _) => closed,
        };
        if let Some(answer) = shown.chosen.take() {
            cx.defer(move |cx| answer(closed, cx));
        }
        cx.notify();
    }

    fn pick(&mut self, item: usize, cx: &mut Context<Self>) {
        let stays = self.shown.as_ref().and_then(|shown| {
            let held = as_held(&shown.tracking.entries, item, shown.alt);
            Some((held, shown.tracking.entries[held].stays.clone()?))
        });
        let Some((held, stays)) = stays else {
            return self.close(Closing::Chose(item), cx);
        };
        log!("{STAYED}");
        let menu = cx.weak_entity();
        cx.defer(move |cx| {
            let checked = stays(cx);
            menu.update(cx, |menu, cx| menu.stayed(held, &stays, checked, cx))
                .ok();
        });
        cx.notify();
    }

    fn stayed(&mut self, item: usize, stays: &Stays, checked: bool, cx: &mut Context<Self>) {
        let Some(shown) = self.shown.as_mut() else {
            return;
        };
        let same = |entry: &&mut MenuEntry| {
            (entry.stays.as_ref()).is_some_and(|each| Rc::ptr_eq(each, stays))
        };
        let Some(entry) = shown.tracking.entries.get_mut(item).filter(same) else {
            return;
        };
        entry.checked = checked;
        let asked =
            (shown.search.as_mut()).and_then(|search| search.all.get_mut(*search.left.get(item)?));
        if let Some(asked) = asked {
            asked.checked = checked;
        }
        cx.notify();
    }

    fn outcome(&mut self, outcome: Outcome, cx: &mut Context<Self>) {
        match outcome {
            Outcome::Stay => cx.notify(),
            Outcome::Pick(item) => self.pick(item, cx),
            Outcome::Escape => self.close(Closing::Escape, cx),
            Outcome::ReleasedOutside => self.close(Closing::ReleasedOutside, cx),
            Outcome::Moved(item, after) => {
                let moved = self.shown.as_ref().and_then(|shown| shown.reorder.clone());
                if let Some(reorder) = moved {
                    log!("browser: menu reordered a row");
                    cx.defer(move |cx| (reorder.moved)(item, after, cx));
                }
                cx.notify()
            }
        }
    }

    fn in_content(&self, at: Point<Pixels>) -> Point<Pixels> {
        self.shown.as_ref().map_or(at, |shown| shown.origin + at)
    }

    fn wheel(&mut self, event: &ScrollEvent, window: &Window, cx: &mut Context<Self>) {
        let at = self.in_content(event.position);
        let Some(shown) = self.shown.as_mut() else {
            return;
        };
        let down = -f32::from(event.delta.pixel_delta(window.line_height()).y);
        shown.tracking.scrolled(at, down);
        self.changed(cx);
        cx.notify();
    }

    fn pointer(&mut self, event: Pointer, at: Point<Pixels>, cx: &mut Context<Self>) -> bool {
        let at = self.in_content(at);
        let Some(shown) = self.shown.as_mut() else {
            return false;
        };
        if shown.led.is_some() && event != Pointer::Scrolled {
            return false;
        }
        let tracking = &mut shown.tracking;
        tracking.sorting.start = Some(crate::motion::start(cx));
        match event {
            Pointer::Moved => {
                if tracking.moved(at, Instant::now()) {
                    self.wait_for_rest(cx);
                }
                cx.notify();
                true
            }
            Pointer::Pressed | Pointer::RightPressed => {
                if tracking.pressed(at) {
                    cx.notify();
                    return true;
                }
                let room = Bounds::new(shown.origin, tracking.layout.frame.size);
                self.close(Closing::PressedOutside, cx);
                event == Pointer::Pressed
                    || (room.contains(&at) && self.host.clone().press_under(at, cx))
            }
            Pointer::Released => {
                let outcome = tracking.released(at);
                self.outcome(outcome, cx);
                true
            }
            Pointer::Scrolled => !tracking.over_scroll(at),
        }
    }

    fn pointer_in_window(&mut self, event: Pointer, at: Point<Pixels>, cx: &mut Context<Self>) {
        let led = self.shown.as_ref().and_then(|shown| shown.led.clone());
        match (led, event) {
            (Some(_), Pointer::Moved) => {
                let at = self.in_content(at);
                if let Some(shown) = self.shown.as_mut() {
                    shown.tracking.point_at(at);
                }
                cx.notify();
            }
            (Some(let_go), Pointer::Released) => cx.defer(move |cx| let_go(cx)),
            _ => {
                self.pointer(event, at, cx);
            }
        }
    }

    fn wait_for_rest(&mut self, cx: &mut Context<Self>) {
        self._rest = Some(cx.spawn(async move |menu, cx| {
            let mut wait = Duration::from_secs_f32(SUBMENU_REST);
            loop {
                cx.background_executor().timer(wait).await;
                let more = menu.update(cx, |menu, cx| {
                    let more = menu.shown.as_mut()?.tracking.rested(Instant::now());
                    if more.is_none() {
                        menu.changed(cx);
                        cx.notify();
                    }
                    more
                });
                match more {
                    Ok(Some(more)) => wait = more,
                    _ => break,
                }
            }
        }));
    }

    fn narrow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(shown) = self.shown.as_mut() else {
            return;
        };
        let Some(search) = shown.search.as_mut() else {
            return;
        };
        let typed = search.field.read(cx).committed();
        if typed == search.typed {
            return;
        }
        search.left = narrowed(&search.all, &typed);
        let entries = searched_for(kept_entries(&search.all, &search.left), &typed);
        let width = f32::from(search.root.size.width);
        let layout = lay_out_wide(
            &entries,
            search.root.origin,
            search.area,
            &measure(window),
            width,
            search.choices,
        );
        let layout = if shown.blends {
            layout
        } else {
            layout.opaque()
        };
        let frame = layout.frame;
        shown
            .tracking
            .narrow(entries, layout, !typed.trim().is_empty());
        search.typed = typed;
        shown.origin = self.fixed.unwrap_or(frame.origin);
        let (host, panels) = (self.host.clone(), shown.panels());
        let (glass, light) = (shown.glass(), shown.look.light);
        cx.defer(move |_| {
            host.show(frame, &panels);
            host.glass(&glass, light);
        });
        self.changed(cx);
        cx.notify();
    }

    fn undo_reorder(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(shown) = self
            .shown
            .as_mut()
            .filter(|shown| shown.tracking.can_undo())
        else {
            return false;
        };
        shown.tracking.sorting.start = Some(crate::motion::start(cx));
        shown.tracking.undo_move();
        if let Some(reorder) = shown.reorder.clone() {
            log!("browser: menu undid a reorder");
            cx.defer(move |cx| (reorder.undo)(cx));
        }
        cx.notify();
        true
    }

    fn key_down(&mut self, event: &KeyDownEvent, cx: &mut Context<Self>) {
        let Some(shown) = self.shown.as_ref() else {
            return;
        };
        let search = (shown.search.as_ref()).map(|search| search.field.read(cx).composing());
        if search == Some(true) {
            if matches!(event.keystroke.key.as_str(), "enter" | "escape") {
                cx.stop_propagation();
            }
            return;
        }
        let modifiers = event.keystroke.modifiers;
        if (modifiers.platform || modifiers.control)
            && !modifiers.shift
            && !modifiers.alt
            && event.keystroke.key == "z"
            && self.undo_reorder(cx)
        {
            cx.stop_propagation();
            return;
        }
        if modifiers.platform || modifiers.control {
            return self.close(Closing::Shortcut, cx);
        }
        if let Some(key) = key_of(event) {
            let typed = matches!(key, Key::Char(_)) || event.keystroke.key == "space";
            if search.is_some() && typed {
                return;
            }
            if search.is_some() {
                cx.stop_propagation();
            }
            let Some(shown) = self.shown.as_mut() else {
                return;
            };
            let outcome = shown.tracking.key(key, Instant::now());
            self.outcome(outcome, cx);
            self.changed(cx);
        }
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        let Some(shown) = self.shown.as_mut() else {
            return;
        };
        let tracking = &shown.tracking;
        let open = tracking.open_submenus();
        if open != shown.logged_open {
            let (host, frame, panels) = (self.host.clone(), tracking.layout.frame, shown.panels());
            let (blends, glass, light) = (shown.blends, shown.glass(), shown.look.light);
            cx.defer(move |_| {
                if !blends {
                    host.show(frame, &panels);
                }
                host.glass(&glass, light);
            });
        }
        let kept = open
            .iter()
            .zip(&shown.logged_open)
            .take_while(|(a, b)| a == b)
            .count();
        for &closed in shown.logged_open[kept..].iter().rev() {
            log!(
                "browser: menu submenu {} hidden",
                tracking.entries[closed].title
            );
        }
        for &opened in &open[kept..] {
            let Some(level) = tracking.layout.level_of(opened) else {
                continue;
            };
            let at = tracking.layout.levels[level].bounds;
            log!(
                "browser: menu submenu {} shown at {:.0} {:.0} {:.0} {:.0}",
                tracking.entries[opened].title,
                f32::from(at.origin.x),
                f32::from(at.origin.y),
                f32::from(at.size.width),
                f32::from(at.size.height)
            );
        }
        shown.logged_open = open;
        let lit = tracking
            .open
            .iter()
            .rev()
            .find_map(|open| open.highlight.map(|item| (open.level, item)));
        if lit.map(|(_, item)| item) == shown.logged {
            return;
        }
        shown.logged = lit.map(|(_, item)| item);
        let Some((level, item)) = lit else {
            return log!("browser: menu highlights nothing");
        };
        let entry = &tracking.entries[item];
        let title = match entry.parent {
            Some(parent) => format!("{} › {}", tracking.entries[parent].title, entry.title),
            None => entry.title.to_string(),
        };
        let lay = &tracking.layout.levels[level];
        let row = lay
            .items
            .iter()
            .position(|&each| each == item)
            .unwrap_or_default();
        let at = lay.row_bounds(row, &tracking.entries);
        log!(
            "browser: menu highlights {title} at {:.0} {:.0} {:.0} {:.0}",
            f32::from(at.origin.x),
            f32::from(at.origin.y),
            f32::from(at.size.width),
            f32::from(at.size.height)
        );
    }

    fn row(
        &self,
        shown: &Shown,
        level: usize,
        row: usize,
        lit: Option<usize>,
        open: bool,
    ) -> gpui::AnyElement {
        let tracking = &shown.tracking;
        let palette = shown.look.palette();
        let lay = &tracking.layout.levels[level];
        let item = lay.items[row];
        let entry = &tracking.entries[as_held(&tracking.entries, item, shown.alt)];
        let bounds = lay.row_bounds(row, &tracking.entries);
        let run = (lay.scroll.filter(|scroll| scroll.holds(row))).map_or(0., |scroll| scroll.top);
        let top = bounds.origin.y - lay.bounds.origin.y - px(run) + px(tracking.row_offset(item));
        let (_, row_radius) = lay.radii();
        let placed = div()
            .absolute()
            .left(px(PADDING))
            .top(top)
            .w(bounds.size.width)
            .h(bounds.size.height);
        if let Some(search) = shown.search.as_ref().filter(|_| entry.field) {
            let line = div().mx(px(ROW_X)).h(px(1.)).bg(rgba(palette.line));
            let glyph = svg()
                .path("icons/search.svg")
                .size(px(SEARCH_GLYPH))
                .flex_none()
                .text_color(rgba(palette.secondary));
            let column = div()
                .debug_selector(|| "menu-search-glyph".into())
                .w(px(CHECK))
                .flex_none()
                .flex()
                .justify_center()
                .child(glyph);
            return (placed.id(("menu-field", item)).flex().flex_col())
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .gap(px(GAP))
                        .pl(px(ROW_X))
                        .pr(px(ROW_X))
                        .text_color(rgba(palette.label))
                        .child(column)
                        .child(search.field.clone()),
                )
                .child(line)
                .into_any_element();
        }
        if entry.title.is_empty() {
            let line = div().mx(px(LINE_X)).h(px(HAIRLINE)).bg(rgba(palette.line));
            return (placed.id(("menu-line", item)).flex().items_center())
                .when(self.a11y, |row| row.role(Role::Splitter))
                .child(div().flex_1().child(line))
                .into_any_element();
        }
        let lit = lit == Some(item);
        let highlight = shown.look.plate();
        let (fill, on_fill): (Rgba, Rgba) = match entry.destructive {
            true => (rgba(DESTRUCTIVE_FILL), rgba(DESTRUCTIVE_LABEL)),
            false => (highlight.fill, highlight.label),
        };
        let label = title_ink(entry, lit, shown.look, on_fill);
        let secondary: Hsla = match (lit, entry.enabled) {
            (true, _) => on_fill.into(),
            (false, false) => shown.look.disabled().into(),
            (false, true) => shown.look.secondary().into(),
        };
        let submenu = tracking.layout.level_of(item).is_some();
        let shortcut = entry.shortcut.as_deref().map(shortcut_label);
        let lifted = lit && !entry.destructive;
        let pressed = lit && tracking.pressed;
        let check = lay.checks.then(|| {
            (div()
                .debug_selector(move || format!("menu-check {item}"))
                .w(px(CHECK))
                .flex_none())
            .when(entry.checked, |slot| {
                slot.child(
                    svg()
                        .path("icons/check.svg")
                        .size(px(CHECK))
                        .text_color(label),
                )
            })
        });
        let swatch = entry.swatch.map(|swatch| {
            let dot = (swatch.dot(rgb(palette.fill >> 8)))
                .debug_selector(move || format!("menu-dot {item}"));
            match lay.icons {
                true => (div().w(px(ICON)).flex_none().flex().justify_center())
                    .debug_selector(move || format!("menu-swatch {item}"))
                    .child(dot),
                false => dot,
            }
        });
        let favicon = entry.page.then(|| match entry.favicon.clone() {
            Some(favicon) => img(favicon)
                .size(px(FAVICON))
                .flex_none()
                .into_any_element(),
            None => svg()
                .path("icons/globe.svg")
                .size(px(FAVICON))
                .flex_none()
                .text_color(secondary)
                .into_any_element(),
        });
        let icon = match (entry.icon, &entry.mark) {
            (Some(icon), _) => Some(
                svg()
                    .debug_selector(move || format!("menu-icon {item}"))
                    .path(icon)
                    .size(px(ICON))
                    .flex_none()
                    .text_color(secondary)
                    .into_any_element(),
            ),
            (None, Some(mark)) => Some(
                div()
                    .size(px(ICON))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(ICON * crate::tokens::shell::SPACE_LETTER))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(secondary)
                    .child(mark.clone())
                    .into_any_element(),
            ),
            (None, None) => None,
        };
        let maker = entry.maker_mark.map(|mark| {
            svg()
                .path(mark.path)
                .size(px(mark.size))
                .m(px((ICON - mark.size) / 2.))
                .flex_none()
                .text_color(mark.ink(shown.look.light))
        });
        let trailing = match (&shortcut, submenu) {
            (_, true) => Some(
                svg()
                    .path("icons/chevron-down.svg")
                    .size(px(CHEVRON))
                    .flex_none()
                    .text_color(secondary)
                    .with_transformation(Transformation::rotate(Radians(
                        -std::f32::consts::FRAC_PI_2,
                    )))
                    .into_any_element(),
            ),
            (Some(keys), false) => Some(
                div()
                    .flex_none()
                    .font_family(self.mono)
                    .text_size(px(SHORTCUT_TEXT))
                    .text_color(match lifted {
                        true => shown.look.secondary().into(),
                        false => secondary,
                    })
                    .child(keys.clone())
                    .into_any_element(),
            ),
            (None, false) if entry.out => Some(
                svg()
                    .debug_selector(move || format!("menu-out {item}"))
                    .path("icons/arrow-up-right.svg")
                    .size(px(OUT_ARROW))
                    .flex_none()
                    .text_color(secondary)
                    .into_any_element(),
            ),
            (None, false) => None,
        };
        let a11y = self.a11y;
        let title = entry.spoken.as_ref().unwrap_or(&entry.title);
        let name = match &entry.detail {
            Some(detail) if !title.contains(detail.as_ref()) => format!("{title}, {detail}").into(),
            _ => title.clone(),
        };
        let enabled = entry.enabled || entry.header;
        let (checked, keys) = (entry.checked, shortcut.clone());
        let header = entry.header;
        let radio = checked && level != 0;
        let titled = |items: &[usize]| {
            items
                .iter()
                .filter(|&&i| !tracking.entries[i].title.is_empty())
                .count()
        };
        let (position, of) = (titled(&lay.items[..row]) + 1, titled(&lay.items));
        placed
            .id(("menu-item", item))
            .rounded(px(row_radius))
            .px(px(ROW_X))
            .flex()
            .items_center()
            .gap(px(GAP))
            .when(lit, |row| row.bg(fill))
            .when(lifted, |row| {
                row.shadow(lift(shown.look.light))
                    .font_weight(gpui::FontWeight::MEDIUM)
            })
            .when(pressed && !entry.destructive, |row| {
                row.bg(highlight.pressed)
            })
            .when(pressed && entry.destructive, |row| {
                row.child(
                    div()
                        .absolute()
                        .inset_0()
                        .rounded(px(row_radius))
                        .bg(rgba(PRESSED)),
                )
            })
            .children(check)
            .children(swatch)
            .children(favicon)
            .children(icon)
            .children(maker)
            .child(
                div()
                    .debug_selector(move || format!("menu-title {item}"))
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(label)
                    .when(entry.header, |title| {
                        title
                            .text_size(px(HEADER_TEXT))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                    })
                    .child(entry.title.clone())
                    .when_some(entry.detail.clone(), |title, detail| {
                        title
                            .flex()
                            .gap(px(DETAIL_GAP))
                            .child(div().flex_none().text_color(secondary).child(detail))
                    }),
            )
            .children(trailing)
            .when(a11y, |row| {
                let role = match (checked, radio) {
                    _ if header => Role::Heading,
                    (true, true) => Role::MenuItemRadio,
                    (true, false) => Role::MenuItemCheckBox,
                    _ => Role::MenuItem,
                };
                row.role(role)
                    .aria_label(name)
                    .aria_position_in_set(position)
                    .aria_size_of_set(of)
                    .when(checked, |row| {
                        row.aria_toggled(gpui::accesskit::Toggled::True)
                    })
                    .when_some(keys, |row, keys| row.aria_keyshortcuts(keys))
                    .when(submenu, |row| row.aria_expanded(open))
                    .when(lit, |row| row.aria_active_descendant())
                    .a11y_synthetic_children(move |builder| {
                        let node = builder.parent_node();
                        if !enabled {
                            node.set_disabled();
                        }
                        if submenu {
                            node.set_has_popup(gpui::accesskit::HasPopup::Menu);
                        }
                    })
            })
            .into_any_element()
    }

    fn panel(&self, shown: &Shown, depth: usize) -> gpui::AnyElement {
        let tracking = &shown.tracking;
        let open = tracking.open[depth];
        let level = &tracking.layout.levels[open.level];
        let at = level.bounds.origin - shown.origin;
        let next = tracking.open.get(depth + 1).map(|next| next.level);
        let row = |row: usize| {
            let opens = next
                .is_some_and(|next| tracking.layout.levels[next].parent == Some(level.items[row]));
            self.row(shown, open.level, row, open.highlight, opens)
        };
        let held_last = |mut at: Vec<usize>| {
            at.sort_by_key(|&at| tracking.is_held(level.items[at]));
            at
        };
        let scrolls = |at: &usize| level.scroll.is_some_and(|scroll| scroll.holds(*at));
        let rows: Vec<gpui::AnyElement> = held_last((0..level.items.len()).collect())
            .into_iter()
            .filter(|at| !scrolls(at))
            .map(row)
            .collect();
        let run = level.scroll.map(|scroll| {
            div()
                .id(("menu-scroll", open.level))
                .absolute()
                .left_0()
                .top(px(scroll.top))
                .w_full()
                .h(px(scroll.shown))
                .overflow_hidden()
                .children(
                    held_last((scroll.first..=scroll.last).collect())
                        .into_iter()
                        .map(row),
                )
        });
        let name = level.parent.map_or(SharedString::from("Menu"), |parent| {
            tracking.entries[parent].title.clone()
        });
        let panel = div()
            .id(("menu", open.level))
            .absolute()
            .left(at.x)
            .top(at.y)
            .w(level.bounds.size.width)
            .h(level.bounds.size.height);
        glass(panel, shown.look.light, level.radii().0, shown.blends)
            .text_size(px(TEXT))
            .children(rows)
            .children(run)
            .when(self.a11y && level.parent.is_some(), |panel| {
                panel.role(Role::Menu).aria_label(name)
            })
            .into_any_element()
    }
}

impl Render for ContextMenu {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.a11y = window.is_a11y_active();
        let shows = self.shown.is_some();
        let root = div()
            .id("menu-window")
            .when(self.a11y && shows, |root| {
                root.role(Role::Menu).aria_label("Menu")
            })
            .size_full()
            .font_family(crate::face::UI)
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|menu, event: &KeyDownEvent, _, cx| menu.key_down(event, cx)))
            .on_modifiers_changed(cx.listener(|menu, event: &ModifiersChangedEvent, _, cx| {
                if let Some(shown) = menu
                    .shown
                    .as_mut()
                    .filter(|shown| shown.alt != event.modifiers.alt)
                {
                    shown.alt = event.modifiers.alt;
                    cx.notify();
                }
            }));
        if let Some(shown) = self.shown.as_mut()
            && shown.drawn != Some(shown.alt)
        {
            match window.is_visible() {
                true => match shown.drawn.replace(shown.alt) {
                    None => {
                        let took = shown.asked.elapsed().as_secs_f64() * 1000.;
                        log!("browser: menu on screen {took:.1} ms after it was asked for");
                        log!(
                            "browser: menu drawn {}",
                            described_held(&shown.tracking.entries, shown.alt)
                        )
                    }
                    Some(_) => log!(
                        "browser: menu drawn with ⌥ {} {}",
                        if shown.alt { "held" } else { "up" },
                        described_held(&shown.tracking.entries, shown.alt)
                    ),
                },
                false => window.request_animation_frame(),
            }
        }
        if let Some(shown) = self.shown.as_mut()
            && window.is_visible()
        {
            let open = shown.tracking.open_submenus();
            for &opened in open
                .iter()
                .filter(|opened| !shown.drawn_open.contains(opened))
            {
                log!(
                    "browser: menu submenu {} drawn",
                    shown.tracking.entries[opened].title
                );
            }
            shown.drawn_open = open;
        }
        if let Some(shown) = self.shown.as_mut()
            && shown.tracking.step_sorting(Instant::now())
        {
            window.request_animation_frame();
        }
        let Some(shown) = self.shown.as_ref() else {
            return root;
        };
        let panels: Vec<_> = (0..shown.tracking.open.len())
            .map(|depth| self.panel(shown, depth))
            .collect();
        let on = |event: Pointer| {
            cx.listener(
                move |menu: &mut Self,
                      at: &Point<Pixels>,
                      _: &mut Window,
                      cx: &mut Context<Self>| {
                    menu.pointer_in_window(event, *at, cx);
                    menu.changed(cx);
                },
            )
        };
        let (moved, pressed, right) = (
            on(Pointer::Moved),
            on(Pointer::Pressed),
            on(Pointer::RightPressed),
        );
        let released = on(Pointer::Released);
        let right_released = cx.listener(
            |menu: &mut Self, at: &Point<Pixels>, _: &mut Window, cx: &mut Context<Self>| {
                menu.pointer(Pointer::Released, *at, cx);
                menu.changed(cx);
            },
        );
        root.on_mouse_move(move |event: &MouseMoveEvent, window, cx| {
            moved(&event.position, window, cx)
        })
        .on_mouse_down(
            MouseButton::Left,
            move |event: &MouseDownEvent, window, cx| pressed(&event.position, window, cx),
        )
        .on_mouse_down(
            MouseButton::Right,
            move |event: &MouseDownEvent, window, cx| right(&event.position, window, cx),
        )
        .on_mouse_up(
            MouseButton::Left,
            move |event: &MouseUpEvent, window, cx| released(&event.position, window, cx),
        )
        .on_mouse_up(
            MouseButton::Right,
            move |event: &MouseUpEvent, window, cx| right_released(&event.position, window, cx),
        )
        .on_scroll(
            cx.listener(|menu, event: &ScrollEvent, window, cx| menu.wheel(event, window, cx)),
        )
        .children(panels)
    }
}

#[cfg(test)]
mod tests;
