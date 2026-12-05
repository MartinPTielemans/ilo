use std::time::Instant;

use gpui::{
    Context, FontWeight, MouseButton, MouseDownEvent, MouseMoveEvent, NavigationDirection,
    SharedString, Stateful, div, prelude::*, px, relative, rgba,
};

use crate::agents_row;
use crate::button::icon_button;
use crate::capsule::SpaceStep;
use crate::cell::{Cell, LIST_WIDTH, Look, TILE_WIDTH, line, monogram};
use crate::glass;
use crate::icon::{Icon, icon};
use crate::layout::{Pt, Rect, Surface};
use crate::model::{self, Snapshot, SurfaceStyle, TabInfo};
use crate::tokens::{Theme, radius, size, space, text};
use crate::view::{SheetAction, WovenShell, frosted};

pub const SHEET_TOP_PAD: f32 = 12.;
pub const TOP_ROW: f32 = 28.;
pub const SPACE_ROW: f32 = 33.;
pub const DOCK: f32 = 24.;
pub const NEIGHBOUR: f32 = 72.;
pub const TILE: f32 = 36.;
pub const TILE_RADIUS: f32 = 11.;
pub const SEP: f32 = 6.;
pub const HAIR: f32 = 0.5;
pub const JUMP_TOP: f32 = 76.;
pub const JUMP_INSET: f32 = 10.;
pub const JUMP_ROW: f32 = 31.;
pub const JUMP_ROWS: usize = 8;
pub const MENU_WIDTH: f32 = 244.;
pub const MENU_ROW: f32 = 30.;
pub const MENU_PAD: f32 = 6.;
pub const SCRUBBER_WIDTH: f32 = 68.;
pub const FOOT_ROOM: f32 = 8.;
pub const FOOT_SIDE: f32 = 2.;
pub const FOOT_GAP: f32 = 2.;
pub const TRAY_PAD: f32 = 8.;
pub const TRAY_HEAD: f32 = 21.;
pub const TRAY_ROW: f32 = 30.;
pub const TRAY_GAP: f32 = 3.;
pub const TRAY_BELOW: f32 = 4.;
pub const AGENTS: &str = "AGENTS";
pub const PINNED: &str = "PINNED";
pub const NEEDS_YOU: &str = "Needs you";
pub const JUMP_KEYS: &str = "⌘⇧S";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tray {
    Downloads,
    History,
}

impl Tray {
    pub fn title(self) -> &'static str {
        match self {
            Tray::Downloads => "Recent Downloads",
            Tray::History => "Recently Archived",
        }
    }
}

pub fn foot_rect(sheet: Rect, tray: Tray) -> Rect {
    let slot = match tray {
        Tray::Downloads => 0.,
        Tray::History => 1.,
    };
    Rect {
        x: sheet.x + space::SHEET_PAD + FOOT_SIDE + slot * (size::FOOT_ICON + FOOT_GAP),
        y: sheet.bottom() - space::SHEET_PAD - size::FOOT_ICON,
        width: size::FOOT_ICON,
        height: size::FOOT_ICON,
    }
}

pub fn space_row_rect(sheet: Rect) -> Rect {
    Rect {
        x: sheet.x,
        y: sheet.y + SHEET_TOP_PAD + TOP_ROW,
        width: sheet.width,
        height: SPACE_ROW,
    }
}

pub fn tray_card(rows: usize) -> f32 {
    let rows = rows.clamp(1, size::TRAY_ROWS) as f32;
    2. * TRAY_PAD + TRAY_HEAD + rows * (TRAY_ROW + TRAY_GAP)
}

pub fn tray_rect(sheet: Rect, rows: usize) -> Rect {
    let below = TRAY_BELOW + HAIR + FOOT_ROOM;
    let height = tray_card(rows) + below;
    let foot = foot_rect(sheet, Tray::Downloads);
    Rect {
        x: sheet.x + space::SHEET_PAD,
        y: foot.y - height,
        width: LIST_WIDTH,
        height,
    }
}

pub fn tray_rows(snapshot: &Snapshot, tray: Tray) -> usize {
    let rows = match tray {
        Tray::Downloads => snapshot.downloads.len(),
        Tray::History => snapshot.archive.len(),
    };
    rows.min(size::TRAY_ROWS)
}

#[derive(Clone, Debug, PartialEq)]
pub struct HeaderPart {
    pub id: u64,
    pub name: String,
    pub current: bool,
}

pub fn header(snapshot: &Snapshot) -> Vec<HeaderPart> {
    let (before, after) = snapshot.neighbours();
    let part = |space: &model::SpaceSummary| HeaderPart {
        id: space.id,
        name: space.name.to_string(),
        current: false,
    };
    let mut parts: Vec<HeaderPart> = before.map(part).into_iter().collect();
    parts.push(HeaderPart {
        id: snapshot.space_id,
        name: snapshot.space.to_string(),
        current: true,
    });
    parts.extend(after.map(part));
    parts
}

pub fn pin_offer(snapshot: &Snapshot) -> Option<u64> {
    let tab = snapshot.selected_tab()?;
    (!tab.pinned && !tab.url.is_empty()).then_some(tab.id)
}

pub fn listed(snapshot: &Snapshot) -> impl Iterator<Item = &TabInfo> {
    snapshot.pinned().skip(model::PINNED_GRID)
}

pub fn agents_label(snapshot: &Snapshot) -> Option<(&'static str, Option<&'static str>)> {
    let row = agents_row::row(&snapshot.agents)?;
    Some((AGENTS, row.needs_you.then_some(NEEDS_YOU)))
}

pub fn scrubber(count: usize, current: Option<usize>) -> Option<(f32, f32)> {
    let at = current?;
    (count > 1 && at < count).then(|| {
        let width = 1. / count as f32;
        (at as f32 * width, width)
    })
}

pub fn host_of(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    host.strip_prefix("www.").unwrap_or(host)
}

pub fn bytes(count: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if count < 1000 {
        return format!("{count} B");
    }
    let mut value = count as f64 / 1000.;
    let mut unit = 0;
    while value >= 999.5 && unit < UNITS.len() - 1 {
        value /= 1000.;
        unit += 1;
    }
    match unit > 0 && value < 9.95 {
        true => format!("{value:.1} {}", UNITS[unit]),
        false => format!("{} {}", value.round() as u64, UNITS[unit]),
    }
}

pub fn extension(name: &str) -> String {
    let found = (name.rsplit_once('.'))
        .map(|(_, extension)| extension)
        .filter(|extension| {
            (1..=4).contains(&extension.len())
                && extension.chars().all(|c| c.is_ascii_alphanumeric())
        });
    found.map_or_else(|| "FILE".to_string(), str::to_ascii_uppercase)
}

pub fn download_cue(download: &model::Download) -> String {
    match (download.progress, download.total) {
        (Some(progress), _) => format!("{}%", (progress * 100.).round() as u32),
        (None, 0) => "Finder".to_string(),
        (None, total) => bytes(total),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MenuItem {
    Pin,
    Favorite,
    MoveTo,
    Split,
    Duplicate,
    Close,
}

pub fn menu_items(snapshot: &Snapshot, tab: u64) -> Vec<Option<MenuItem>> {
    let elsewhere = (snapshot.spaces.iter()).any(|space| space.id != snapshot.space_id);
    let beside = snapshot.selected != 0 && snapshot.selected != tab;
    [
        Some(Some(MenuItem::Pin)),
        Some(Some(MenuItem::Favorite)),
        elsewhere.then_some(Some(MenuItem::MoveTo)),
        Some(None),
        beside.then_some(Some(MenuItem::Split)),
        Some(Some(MenuItem::Duplicate)),
        Some(None),
        Some(Some(MenuItem::Close)),
    ]
    .into_iter()
    .flatten()
    .collect()
}

pub fn menu_label(item: MenuItem, pinned: bool) -> (&'static str, Option<&'static str>) {
    match item {
        MenuItem::Pin if pinned => ("Unpin Tab", Some("⌘D")),
        MenuItem::Pin => ("Pin Tab", Some("⌘D")),
        MenuItem::Favorite => ("Add to Favorites", None),
        MenuItem::MoveTo => ("Move to Space ›", None),
        MenuItem::Split => ("Open in Split View", None),
        MenuItem::Duplicate => ("Duplicate Tab", None),
        MenuItem::Close => ("Close Tab", Some("⌘W")),
    }
}

pub fn menu_action(item: MenuItem, tab: u64) -> Option<SheetAction> {
    match item {
        MenuItem::Pin => Some(SheetAction::PinTab(tab)),
        MenuItem::Favorite => Some(SheetAction::FavoriteTab(tab)),
        MenuItem::MoveTo => None,
        MenuItem::Split => Some(SheetAction::SplitTab(tab)),
        MenuItem::Duplicate => Some(SheetAction::DuplicateTab(tab)),
        MenuItem::Close => Some(SheetAction::CloseTab(tab)),
    }
}

pub fn menu_height(rows: usize, seps: usize) -> f32 {
    let rows = rows as f32;
    2. * MENU_PAD + rows * MENU_ROW + (rows - 1.).max(0.) * 2. + seps as f32 * (HAIR + 8.)
}

pub fn menu_origin(sheet: Rect, at: Pt, height: f32) -> Pt {
    let x = (at.x - sheet.x)
        .min(sheet.width - MENU_WIDTH - SEP)
        .max(SEP);
    let y = (at.y - sheet.y).min(sheet.height - height - SEP).max(SEP);
    Pt::new(x, y)
}

const BACK: MouseButton = MouseButton::Navigate(NavigationDirection::Back);
const FORWARD: MouseButton = MouseButton::Navigate(NavigationDirection::Forward);

fn solid(theme: &'static Theme, corner: f32) -> gpui::Div {
    div()
        .rounded(px(corner))
        .bg(glass::fill(theme, SurfaceStyle::Solid))
        .shadow(glass::shadows(theme))
}

fn lifted(theme: &'static Theme) -> Vec<gpui::BoxShadow> {
    vec![line(theme.lift_line)]
}

impl WovenShell {
    pub fn step_space(&mut self, step: SpaceStep, cx: &mut Context<Self>) {
        let (before, after) = self.snapshot().neighbours();
        let to = match step {
            SpaceStep::Previous => before,
            SpaceStep::Next => after,
        };
        if let Some(id) = to.map(|space| space.id) {
            self.act(SheetAction::SwitchSpace(id), cx);
        }
    }

    fn top_row(&self, theme: &'static Theme, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let label = match self.pinned() {
            true => "Unpin Sidebar",
            false => "Pin Sidebar",
        };
        noted(label);
        let ink = match self.pinned() {
            true => theme.ink,
            false => theme.ink3,
        };
        let dock = div()
            .id("woven-sheet-pin")
            .flex_none()
            .size(px(DOCK))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(7.))
            .hover(|button| button.bg(rgba(theme.fill)))
            .when(self.pinned(), |button| button.bg(rgba(theme.fill)))
            .child(
                div()
                    .relative()
                    .w(px(14.))
                    .h(px(12.))
                    .rounded(px(3.))
                    .border(px(1.2))
                    .border_color(rgba(ink))
                    .child(
                        div()
                            .absolute()
                            .left(px(3.6))
                            .top_0()
                            .bottom_0()
                            .w(px(1.2))
                            .bg(rgba(ink)),
                    ),
            )
            .on_click(cx.listener(|shell, _, _, cx| shell.toggle_pinned(cx)));
        div()
            .flex_none()
            .h(px(TOP_ROW))
            .pr(px(FOOT_SIDE))
            .flex()
            .items_center()
            .justify_between()
            .child(div().flex_none().w(px(size::TRAFFIC_LIGHTS)))
            .child(dock)
    }

    fn space_row(&self, theme: &'static Theme, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let parts = header(self.snapshot());
        let last = parts.len().saturating_sub(1);
        let open = self.jump().is_some();
        div()
            .id("woven-space-chip")
            .flex_none()
            .h(px(SPACE_ROW))
            .pt(px(4.))
            .pb(px(8.))
            .px(px(SEP))
            .flex()
            .items_center()
            .justify_center()
            .gap(px(6.))
            .text_size(px(12.))
            .text_color(rgba(theme.ink3))
            .whitespace_nowrap()
            .on_mouse_down(
                BACK,
                cx.listener(|shell, _, _, cx| shell.step_space(SpaceStep::Previous, cx)),
            )
            .on_mouse_down(
                FORWARD,
                cx.listener(|shell, _, _, cx| shell.step_space(SpaceStep::Next, cx)),
            )
            .children(parts.into_iter().enumerate().map(move |(at, part)| {
                let id = part.id;
                let entry = div().id(("woven-space-header", at)).min_w_0();
                let entry = match part.current {
                    true => entry
                        .flex_none()
                        .px(px(8.))
                        .py(px(3.))
                        .rounded(px(8.))
                        .bg(rgba(match open {
                            true => theme.fill2,
                            false => theme.fill,
                        }))
                        .flex()
                        .items_center()
                        .gap(px(4.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgba(theme.ink))
                        .child(part.name)
                        .child(icon(Icon::ChevronDown, 10., theme.ink3))
                        .on_click(cx.listener(|shell, _, _, cx| shell.find_space(cx))),
                    false => entry
                        .flex_shrink(1.)
                        .max_w(px(NEIGHBOUR))
                        .truncate()
                        .hover(|entry| entry.text_color(rgba(theme.ink2)))
                        .child(part.name)
                        .on_click(cx.listener(move |shell, _, _, cx| {
                            shell.act(SheetAction::SwitchSpace(id), cx)
                        })),
                };
                div()
                    .flex()
                    .items_center()
                    .gap(px(6.))
                    .min_w_0()
                    .child(entry)
                    .when(at < last, |entry| entry.child("·"))
            }))
    }

    fn menu_opener(
        &self,
        tab: u64,
        cx: &mut Context<Self>,
    ) -> impl Fn(&MouseDownEvent, &mut gpui::Window, &mut gpui::App) + 'static {
        cx.listener(move |shell, event: &MouseDownEvent, _, cx| {
            cx.stop_propagation();
            let at = Pt::new(event.position.x.into(), event.position.y.into());
            shell.open_menu(tab, at, cx)
        })
    }

    fn tab_cell(
        &self,
        theme: &'static Theme,
        tab: &TabInfo,
        width: f32,
        rest: Look,
        cx: &mut Context<Self>,
    ) -> Stateful<gpui::Div> {
        let id = tab.id;
        let look = match tab.id == self.snapshot().selected {
            true => Look::Lifted,
            false => rest,
        };
        let cell = Cell::new(
            ("woven-sheet-tab", tab.id),
            theme,
            width,
            model::monogram(&tab.title),
            SharedString::from(tab.title.to_string()),
        )
        .look(look)
        .on_press(
            cx.listener(move |shell, event: &gpui::MouseDownEvent, _, _| {
                shell.press(
                    id,
                    Pt::new(event.position.x.into(), event.position.y.into()),
                )
            }),
        )
        .on_close(cx.listener(move |shell, _, _, cx| shell.act(SheetAction::CloseTab(id), cx)))
        .on_click(self.select(tab.id));
        div()
            .id(("woven-sheet-row", tab.id))
            .flex_none()
            .child(cell)
            .on_mouse_down(MouseButton::Right, self.menu_opener(id, cx))
    }

    fn tile(
        &self,
        theme: &'static Theme,
        tab: &TabInfo,
        cx: &mut Context<Self>,
    ) -> Stateful<gpui::Div> {
        let id = tab.id;
        let selected = tab.id == self.snapshot().selected;
        div()
            .id(("woven-favorite", tab.id))
            .flex_none()
            .w(px(TILE_WIDTH))
            .h(px(TILE))
            .px(px(10.))
            .flex()
            .items_center()
            .gap(px(8.))
            .rounded(px(TILE_RADIUS))
            .text_size(px(12.5))
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgba(theme.ink))
            .map(|tile| match selected {
                true => tile.bg(rgba(theme.lift)).shadow(lifted(theme)),
                false => tile
                    .bg(rgba(theme.well))
                    .shadow(vec![line(theme.well_line)])
                    .hover(|tile| tile.bg(rgba(theme.fill2))),
            })
            .child(monogram(theme, size::ICON, model::monogram(&tab.title)))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(tab.title.to_string()),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |shell, event: &MouseDownEvent, _, _| {
                    shell.press(
                        id,
                        Pt::new(event.position.x.into(), event.position.y.into()),
                    )
                }),
            )
            .on_mouse_down(MouseButton::Right, self.menu_opener(id, cx))
            .on_click(self.select(tab.id))
    }

    fn favorites(&self, theme: &'static Theme, cx: &mut Context<Self>) -> Option<gpui::Div> {
        let anchors: Vec<TabInfo> = self.snapshot().anchors().cloned().collect();
        if anchors.is_empty() {
            return None;
        }
        let mut tiles: Vec<gpui::AnyElement> = (anchors.iter())
            .map(|tab| self.tile(theme, tab, cx).into_any_element())
            .collect();
        if let Some(tab) = pin_offer(self.snapshot())
            && tiles.len() < model::PINNED_GRID
        {
            noted("Pin Tab");
            tiles.push(
                div()
                    .id("woven-pin-tab")
                    .flex_none()
                    .w(px(TILE_WIDTH))
                    .h(px(TILE))
                    .px(px(10.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .rounded(px(TILE_RADIUS))
                    .text_size(px(12.5))
                    .text_color(rgba(theme.ink3))
                    .hover(|tile| tile.bg(rgba(theme.fill)))
                    .child(icon(Icon::Pin, size::ICON, theme.ink3))
                    .child("Pin Tab")
                    .on_click(
                        cx.listener(move |shell, _, _, cx| shell.act(SheetAction::PinTab(tab), cx)),
                    )
                    .into_any_element(),
            );
        }
        Some(
            div()
                .flex_none()
                .mb(px(4.))
                .flex()
                .flex_wrap()
                .gap(px(space::GRID_GAP))
                .children(tiles),
        )
    }

    fn label(theme: &'static Theme, words: &'static str) -> gpui::Div {
        noted(words);
        div()
            .flex_none()
            .pt(px(4.))
            .pb(px(3.))
            .px(px(8.))
            .flex()
            .items_center()
            .justify_between()
            .text_size(px(10.5))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgba(theme.ink3))
            .child(words)
    }

    fn agents(&self, theme: &'static Theme, cx: &mut Context<Self>) -> Option<gpui::Div> {
        let (words, needs) = agents_label(self.snapshot())?;
        let rows = self.agents_foot(theme, cx)?;
        let needs = needs.filter(|_| self.handoff().is_none());
        noted("New Agent");
        let add = div()
            .id("woven-new-agent")
            .flex_none()
            .size(px(18.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(5.))
            .hover(|button| button.bg(rgba(theme.fill)))
            .child(icon(Icon::Plus, 12., theme.ink2))
            .on_click(cx.listener(|shell, _, _, cx| shell.act(SheetAction::NewAgent, cx)));
        let label = Self::label(theme, words).child(
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .when_some(needs, |label, needs| {
                    noted(needs);
                    label.child(
                        div()
                            .text_size(px(text::CUE))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgba(theme.signal))
                            .child(needs),
                    )
                })
                .child(add),
        );
        Some(
            div()
                .flex_none()
                .flex()
                .flex_col()
                .child(hairline(theme).my(px(SEP)))
                .child(label)
                .child(rows.mt_0()),
        )
    }

    fn tabs(&self, theme: &'static Theme, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let snapshot = self.snapshot().clone();
        let folders = snapshot
            .folders
            .iter()
            .map(|folder| {
                let id = folder.id;
                let children: Vec<Stateful<gpui::Div>> = match folder.open {
                    true => (snapshot.in_folder(folder))
                        .map(|tab| {
                            self.tab_cell(theme, tab, LIST_WIDTH - space::CELL_PAD, Look::Plain, cx)
                        })
                        .collect(),
                    false => Vec::new(),
                };
                div()
                    .flex()
                    .flex_col()
                    .gap(px(space::LIST_GAP))
                    .child(
                        Cell::new(
                            ("woven-folder", id),
                            theme,
                            LIST_WIDTH,
                            Icon::Folder,
                            folder.name.to_string(),
                        )
                        .cue(folder.tabs.len().to_string(), theme.ink3)
                        .on_click(cx.listener(move |shell, _, _, cx| {
                            shell.act(SheetAction::ToggleFolder(id), cx)
                        })),
                    )
                    .child(
                        div()
                            .pl(px(space::CELL_PAD))
                            .flex()
                            .flex_col()
                            .gap(px(space::LIST_GAP))
                            .children(children),
                    )
            })
            .collect::<Vec<_>>();
        let open: Vec<Stateful<gpui::Div>> = (snapshot.today())
            .map(|tab| self.tab_cell(theme, tab, LIST_WIDTH, Look::Plain, cx))
            .collect();
        let pinned: Vec<Stateful<gpui::Div>> = listed(&snapshot)
            .map(|tab| self.tab_cell(theme, tab, LIST_WIDTH, Look::Plain, cx))
            .collect();
        noted("New Tab");
        let new_tab = Cell::new("woven-new-tab", theme, LIST_WIDTH, Icon::Plus, "New Tab")
            .look(Look::Quiet)
            .cue("⌘T", theme.ink3)
            .on_click(cx.listener(|shell, _, _, cx| shell.act(SheetAction::NewTab, cx)));
        let above = !pinned.is_empty() || snapshot.anchors().next().is_some();
        let empty_space = pinned.is_empty()
            && folders.is_empty()
            && open.is_empty()
            && snapshot.anchors().next().is_none();
        div()
            .id("woven-open-tabs")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(space::LIST_GAP))
            .when(!pinned.is_empty(), |list| {
                list.child(Self::label(theme, PINNED))
            })
            .children(pinned)
            .when(above, |list| list.child(hairline(theme).my(px(SEP))))
            .child(new_tab)
            .children(folders)
            .children(open)
            .when(empty_space, |list| {
                list.child(
                    div()
                        .flex_1()
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .gap(px(4.))
                        .px(px(space::CARD_PAD))
                        .pb(px(32.))
                        .child(
                            div()
                                .text_size(px(text::LABEL))
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(rgba(theme.ink3))
                                .child("No open tabs"),
                        )
                        .child(
                            div()
                                .text_size(px(text::CUE))
                                .text_color(rgba(theme.ink4))
                                .child("Press ⌘T to search or open a page"),
                        ),
                )
            })
    }

    fn now_card(&self, theme: &'static Theme, cx: &mut Context<Self>) -> Option<gpui::Div> {
        let download = self.snapshot().active_download().cloned();
        let media = self.snapshot().media.clone();
        if download.is_none() && media.is_none() {
            return None;
        }
        let line_row = |id: &'static str| {
            div()
                .id(id)
                .h(px(size::CELL - 4.))
                .px(px(space::PILL_PAD))
                .flex()
                .items_center()
                .gap(px(space::CELL_GAP))
                .rounded(px(radius::CELL))
                .text_size(px(text::LABEL))
                .text_color(rgba(theme.ink))
        };
        let download =
            download.map(|download| {
                let id = download.id;
                line_row("woven-now-download")
                    .hover(|row| row.bg(rgba(theme.fill)))
                    .child(file_badge(theme, &download.name, 24., 18., 8.5))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(download.name.to_string()),
                    )
                    .child(
                        div()
                            .text_size(px(text::CUE))
                            .text_color(rgba(theme.ink3))
                            .child(download_cue(&download)),
                    )
                    .on_click(cx.listener(move |shell, _, _, cx| {
                        shell.act(SheetAction::OpenDownload(id), cx)
                    }))
            });
        let media = media.map(|media| {
            let tab = media.tab;
            let (shape, label) = match media.playing {
                true => (Icon::Pause, "Pause"),
                false => (Icon::Play, "Play"),
            };
            line_row("woven-now-media")
                .child(icon_button("woven-now-play", theme, shape, label).on_click(
                    cx.listener(move |shell, _, _, cx| shell.act(SheetAction::PlayPause(tab), cx)),
                ))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(media.title.to_string()),
                )
        });
        Some(
            div()
                .flex_none()
                .mt(px(space::FOOT))
                .p(px(4.))
                .flex()
                .flex_col()
                .gap(px(space::LIST_GAP))
                .rounded(px(radius::CARD))
                .bg(rgba(theme.well))
                .shadow(vec![line(theme.well_line)])
                .children(download)
                .children(media),
        )
    }

    fn foot_icon(
        &self,
        theme: &'static Theme,
        tray: Tray,
        cx: &mut Context<Self>,
    ) -> Stateful<gpui::Div> {
        let (shape, label) = match tray {
            Tray::Downloads => (Icon::Download, "Downloads"),
            Tray::History => (Icon::History, "History"),
        };
        foot_button(
            ("woven-foot", tray as usize),
            theme,
            shape,
            label,
            self.tray() == Some(tray),
        )
        .on_mouse_move(cx.listener(move |shell, event: &MouseMoveEvent, _, cx| {
            let at = Pt::new(event.position.x.into(), event.position.y.into());
            shell.foot_hovered(tray, at, Instant::now(), cx)
        }))
        .on_click(cx.listener(move |shell, event: &gpui::ClickEvent, _, cx| {
            let at = Pt::new(event.position().x.into(), event.position().y.into());
            shell.toggle_tray(tray, at, Instant::now(), cx)
        }))
    }

    fn scrubber_bar(
        &self,
        theme: &'static Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let snapshot = self.snapshot();
        let current = (snapshot.spaces.iter()).position(|space| space.id == snapshot.space_id);
        let spaces: Vec<u64> = snapshot.spaces.iter().map(|space| space.id).collect();
        let thumb = scrubber(spaces.len(), current);
        div()
            .id("woven-scrubber")
            .flex_none()
            .relative()
            .w(px(SCRUBBER_WIDTH))
            .h(px(size::FOOT_ICON))
            .flex()
            .items_center()
            .when_some(thumb, |bar, (start, width)| {
                bar.child(
                    div()
                        .relative()
                        .w_full()
                        .h(px(size::SCRUBBER))
                        .rounded_full()
                        .bg(rgba(theme.fill2))
                        .child(
                            div()
                                .absolute()
                                .top_0()
                                .bottom_0()
                                .left(relative(start))
                                .w(relative(width))
                                .rounded_full()
                                .bg(rgba(theme.ink)),
                        ),
                )
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .flex()
                        .children(spaces.into_iter().enumerate().map(|(at, id)| {
                            div()
                                .id(("woven-scrub", at))
                                .flex_1()
                                .h_full()
                                .on_click(cx.listener(move |shell, _, _, cx| {
                                    shell.act(SheetAction::SwitchSpace(id), cx)
                                }))
                        })),
                )
            })
    }

    fn footer(&self, theme: &'static Theme, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        div()
            .flex_none()
            .h(px(size::FOOT_ICON))
            .px(px(FOOT_SIDE))
            .flex()
            .items_center()
            .justify_between()
            .child(
                div()
                    .flex()
                    .gap(px(FOOT_GAP))
                    .child(self.foot_icon(theme, Tray::Downloads, cx))
                    .child(self.foot_icon(theme, Tray::History, cx)),
            )
            .child(self.scrubber_bar(theme, cx))
            .child(
                div()
                    .flex()
                    .gap(px(FOOT_GAP))
                    .child(
                        foot_button(
                            "woven-foot-stage",
                            theme,
                            Icon::Spaces,
                            "Stage Overview",
                            false,
                        )
                        .on_click(
                            cx.listener(|shell, _, _, cx| {
                                shell.act(SheetAction::StageOverview, cx)
                            }),
                        ),
                    )
                    .child(
                        foot_button(
                            "woven-foot-settings",
                            theme,
                            Icon::Settings,
                            "Settings",
                            false,
                        )
                        .on_click(
                            cx.listener(|shell, _, _, cx| shell.act(SheetAction::Settings, cx)),
                        ),
                    ),
            )
    }

    fn tray_panel(
        &self,
        theme: &'static Theme,
        tray: Tray,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let snapshot = self.snapshot();
        let rows: Vec<gpui::AnyElement> = match tray {
            Tray::Downloads => (snapshot.downloads.iter().take(size::TRAY_ROWS))
                .map(|download| {
                    let id = download.id;
                    tray_row(
                        theme,
                        ("woven-tray-download", id),
                        download.name.to_string(),
                    )
                    .child(file_badge(theme, &download.name, 24., 18., 8.5))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(download.name.to_string()),
                    )
                    .child(cue(theme, download_cue(download)))
                    .on_click(cx.listener(move |shell, _, _, cx| {
                        shell.act(SheetAction::OpenDownload(id), cx)
                    }))
                    .into_any_element()
                })
                .collect(),
            Tray::History => (snapshot.archive.iter().take(size::TRAY_ROWS))
                .map(|entry| {
                    let tab = entry.tab;
                    tray_row(theme, ("woven-tray-closed", tab), entry.title.clone())
                        .child(monogram(theme, size::ICON, model::monogram(&entry.title)))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .child(entry.title.clone()),
                        )
                        .child(cue(theme, host_of(&entry.url).to_string()))
                        .on_click(cx.listener(move |shell, _, _, cx| {
                            shell.act(SheetAction::Reopen(tab), cx)
                        }))
                        .into_any_element()
                })
                .collect(),
        };
        let empty = rows.is_empty();
        let (empty_icon, empty_text, all_action) = match tray {
            Tray::Downloads => (Icon::Download, "No downloads yet", SheetAction::Downloads),
            Tray::History => (
                Icon::History,
                "No recently closed tabs",
                SheetAction::History,
            ),
        };
        noted(tray.title());
        div()
            .id("woven-tray")
            .flex_none()
            .mb(px(TRAY_BELOW))
            .p(px(TRAY_PAD))
            .flex()
            .flex_col()
            .gap(px(TRAY_GAP))
            .rounded(px(15.))
            .bg(rgba(theme.lift))
            .shadow(lifted(theme))
            .child(
                div()
                    .id("woven-tray-all")
                    .h(px(TRAY_HEAD))
                    .px(px(6.))
                    .pb(px(2.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(px(11.))
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .text_color(rgba(theme.ink))
                            .child(tray.title()),
                    )
                    .child(
                        div()
                            .text_color(rgba(theme.ink3))
                            .hover(|all| all.text_color(rgba(theme.ink2)))
                            .child("Click for all ›"),
                    )
                    .on_click(
                        cx.listener(move |shell, _, _, cx| shell.act(all_action.clone(), cx)),
                    ),
            )
            .when(empty, |panel| {
                panel.child(
                    div()
                        .h(px(TRAY_ROW))
                        .px(px(6.))
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .text_size(px(12.))
                        .text_color(rgba(theme.ink3))
                        .child(icon(empty_icon, 14., theme.ink4))
                        .child(empty_text),
                )
            })
            .children(rows)
    }

    fn jump_popover(
        &self,
        theme: &'static Theme,
        sheet: Rect,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let jump = self.jump()?;
        let pill = space_row_rect(sheet);
        let total = self.snapshot().spaces.len();
        let current = self.snapshot().space_id;
        let (words, ink): (SharedString, u32) = match jump.query.is_empty() {
            true => (format!("Jump to Space ({total})…").into(), theme.ink3),
            false => (format!("{}|", jump.query).into(), theme.ink),
        };
        let at = jump.at;
        let rows: Vec<Stateful<gpui::Div>> = (jump.matches(self.snapshot()).into_iter())
            .enumerate()
            .skip((at + 1).saturating_sub(JUMP_ROWS))
            .take(JUMP_ROWS)
            .map(|(row, space)| {
                let id = space.id;
                noted(&space.name);
                let tabs = match space.tabs.len() {
                    1 => "1 tab".to_string(),
                    tabs => format!("{tabs} tabs"),
                };
                let on = row == at;
                div()
                    .id(("woven-jump", row))
                    .flex_none()
                    .h(px(JUMP_ROW))
                    .px(px(9.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .rounded(px(radius::CELL))
                    .text_size(px(12.5))
                    .map(|cell| match on {
                        true => cell
                            .bg(rgba(theme.lift))
                            .shadow(lifted(theme))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(rgba(theme.ink)),
                        false => cell
                            .text_color(rgba(theme.ink2))
                            .hover(|cell| cell.bg(rgba(theme.fill))),
                    })
                    .when(id == current, |cell| cell.font_weight(FontWeight::SEMIBOLD))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(space.name.to_string()),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(11.))
                            .text_color(rgba(theme.ink3))
                            .child(tabs),
                    )
                    .on_click(cx.listener(move |shell, _, _, cx| {
                        shell.close_jump(true, cx);
                        shell.act(SheetAction::SwitchSpace(id), cx);
                    }))
            })
            .collect();
        let empty = rows.is_empty().then(|| {
            div()
                .h(px(JUMP_ROW))
                .px(px(9.))
                .flex()
                .items_center()
                .text_size(px(12.))
                .text_color(rgba(theme.ink3))
                .child("No Spaces match")
        });
        noted("Jump to Space");
        Some(
            solid(theme, 16.)
                .id("woven-jump")
                .absolute()
                .left(px(JUMP_INSET))
                .right(px(JUMP_INSET))
                .top(px(JUMP_TOP))
                .p(px(8.))
                .flex()
                .flex_col()
                .gap(px(3.))
                .on_mouse_down_out(cx.listener(move |shell, event: &MouseDownEvent, _, cx| {
                    let at = Pt::new(event.position.x.into(), event.position.y.into());
                    if !pill.contains(at) {
                        shell.close_jump(true, cx);
                    }
                }))
                .child(
                    div()
                        .flex_none()
                        .h(px(32.))
                        .px(px(10.))
                        .rounded(px(9.))
                        .bg(rgba(theme.fill))
                        .flex()
                        .items_center()
                        .gap(px(7.))
                        .text_size(px(12.))
                        .text_color(rgba(ink))
                        .child(icon(Icon::Search, 12., theme.ink3))
                        .child(div().flex_1().min_w_0().truncate().child(words))
                        .child(
                            div()
                                .flex_none()
                                .font_family("Menlo")
                                .text_size(px(10.5))
                                .text_color(rgba(theme.ink3))
                                .child(JUMP_KEYS),
                        ),
                )
                .child(
                    div()
                        .id("woven-jump-list")
                        .flex()
                        .flex_col()
                        .gap(px(3.))
                        .children(rows)
                        .children(empty),
                )
                .child({
                    noted("+ New Space");
                    div()
                        .id("woven-jump-new")
                        .flex_none()
                        .mt(px(3.))
                        .pt(px(4.))
                        .pb(px(2.))
                        .px(px(8.))
                        .border_t(px(HAIR))
                        .border_color(rgba(theme.hair))
                        .text_size(px(11.))
                        .text_color(rgba(theme.ink3))
                        .hover(|new| new.text_color(rgba(theme.ink2)))
                        .child("+ New Space")
                        .on_click(cx.listener(|shell, _, _, cx| {
                            shell.close_jump(true, cx);
                            shell.act(SheetAction::NewSpace, cx);
                        }))
                }),
        )
    }

    fn tab_menu(
        &self,
        theme: &'static Theme,
        sheet: Rect,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let menu = self.menu()?;
        let snapshot = self.snapshot();
        let tab = menu.tab;
        let pinned = (snapshot.tabs.iter()).any(|each| each.id == tab && each.pinned);
        let row = |id: gpui::ElementId, label: String, keys: Option<&'static str>| {
            noted(&label);
            div()
                .id(id)
                .flex_none()
                .h(px(MENU_ROW))
                .px(px(10.))
                .flex()
                .items_center()
                .justify_between()
                .rounded(px(8.))
                .text_size(px(12.5))
                .text_color(rgba(theme.ink2))
                .hover(|row| {
                    row.bg(rgba(theme.lift))
                        .shadow(lifted(theme))
                        .text_color(rgba(theme.ink))
                        .font_weight(FontWeight::MEDIUM)
                })
                .child(label)
                .when_some(keys, |row, keys| {
                    row.child(
                        div()
                            .font_family("Menlo")
                            .text_size(px(11.))
                            .text_color(rgba(theme.ink3))
                            .child(keys),
                    )
                })
        };
        let (rows, seps): (Vec<gpui::AnyElement>, usize) = match menu.spaces {
            true => {
                let mut rows = vec![
                    row("woven-menu-back".into(), "‹ Move to Space".into(), None)
                        .on_click(cx.listener(|shell, _, _, cx| shell.menu_spaces(false, cx)))
                        .into_any_element(),
                    menu_sep(theme).into_any_element(),
                ];
                rows.extend(
                    (snapshot.spaces.iter())
                        .filter(|space| space.id != snapshot.space_id)
                        .map(|space| {
                            let id = space.id;
                            row(
                                ("woven-menu-space", id).into(),
                                space.name.to_string(),
                                None,
                            )
                            .on_click(cx.listener(move |shell, _, _, cx| {
                                shell.act(SheetAction::MoveTab(tab, id), cx)
                            }))
                            .into_any_element()
                        }),
                );
                (rows, 1)
            }
            false => {
                let items = menu_items(snapshot, tab);
                let seps = items.iter().filter(|item| item.is_none()).count();
                let rows = (items.into_iter().enumerate())
                    .map(|(at, item)| match item {
                        None => menu_sep(theme).into_any_element(),
                        Some(item) => {
                            let (label, keys) = menu_label(item, pinned);
                            let shown = row(("woven-menu", at).into(), label.into(), keys);
                            match menu_action(item, tab) {
                                Some(action) => shown
                                    .on_click(cx.listener(move |shell, _, _, cx| {
                                        shell.act(action.clone(), cx)
                                    }))
                                    .into_any_element(),
                                None => shown
                                    .on_click(
                                        cx.listener(|shell, _, _, cx| shell.menu_spaces(true, cx)),
                                    )
                                    .into_any_element(),
                            }
                        }
                    })
                    .collect();
                (rows, seps)
            }
        };
        let height = menu_height(rows.len() - seps, seps);
        let origin = menu_origin(sheet, menu.at, height);
        Some(
            solid(theme, 14.)
                .id("woven-tab-menu")
                .absolute()
                .left(px(origin.x))
                .top(px(origin.y))
                .w(px(MENU_WIDTH))
                .p(px(MENU_PAD))
                .flex()
                .flex_col()
                .gap(px(2.))
                .on_mouse_down_out(cx.listener(|shell, _, _, cx| shell.close_menu(cx)))
                .children(rows),
        )
    }

    pub(crate) fn sheet(
        &self,
        theme: &'static Theme,
        shown: &Surface,
        cx: &mut Context<Self>,
    ) -> Stateful<gpui::Div> {
        let favorites = self.favorites(theme, cx);
        let tabs = self.tabs(theme, cx);
        let now = self.now_card(theme, cx);
        let agents = self.agents(theme, cx);
        let tray = self.tray().map(|tray| self.tray_panel(theme, tray, cx));
        let jump = self.jump_popover(theme, shown.rect, cx);
        let menu = self.tab_menu(theme, shown.rect, cx);
        frosted("woven-sheet", theme, shown, self.snapshot())
            .flex()
            .flex_col()
            .pt(px(SHEET_TOP_PAD))
            .px(px(space::SHEET_PAD))
            .pb(px(space::SHEET_PAD))
            .on_hover(cx.listener(|shell, hovered: &bool, _, cx| shell.sheet_hovered(*hovered, cx)))
            .child(self.top_row(theme, cx))
            .child(self.space_row(theme, cx))
            .children(favorites)
            .child(tabs)
            .children(now)
            .children(agents)
            .children(tray)
            .child(hairline(theme).mx(px(0.)))
            .child(
                div()
                    .flex_none()
                    .pt(px(FOOT_ROOM))
                    .child(self.footer(theme, cx)),
            )
            .children(jump)
            .children(menu)
    }
}

fn hairline(theme: &'static Theme) -> gpui::Div {
    div()
        .flex_none()
        .h(px(HAIR))
        .mx(px(SEP))
        .bg(rgba(theme.hair))
}

fn menu_sep(theme: &'static Theme) -> gpui::Div {
    div()
        .flex_none()
        .h(px(HAIR))
        .mx(px(SEP))
        .my(px(4.))
        .bg(rgba(theme.hair))
}

fn cue(theme: &'static Theme, words: String) -> gpui::Div {
    div()
        .flex_none()
        .text_size(px(11.))
        .text_color(rgba(theme.ink3))
        .child(words)
}

fn foot_button(
    id: impl Into<gpui::ElementId>,
    theme: &'static Theme,
    shape: Icon,
    label: &'static str,
    on: bool,
) -> Stateful<gpui::Div> {
    noted(label);
    div()
        .id(id)
        .flex_none()
        .size(px(size::FOOT_ICON))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(8.))
        .map(|button| match on {
            true => button
                .bg(rgba(theme.lift))
                .shadow(lifted(theme))
                .child(icon(shape, 14., theme.ink)),
            false => button
                .hover(|button| button.bg(rgba(theme.fill)))
                .child(icon(shape, 14., theme.ink3)),
        })
}

pub(crate) fn noted(label: &str) {
    #[cfg(test)]
    crate::button::BUILT.with_borrow_mut(|built| built.push(label.to_string()));
    #[cfg(not(test))]
    let _ = label;
}

fn tray_row(
    theme: &'static Theme,
    id: impl Into<gpui::ElementId>,
    label: String,
) -> Stateful<gpui::Div> {
    noted(&label);
    div()
        .id(id)
        .h(px(TRAY_ROW))
        .px(px(6.))
        .flex()
        .items_center()
        .gap(px(8.))
        .rounded(px(radius::CELL))
        .hover(|row| row.bg(rgba(theme.fill)))
        .text_size(px(12.))
        .text_color(rgba(theme.ink2))
}

pub fn progress(theme: &'static Theme, progress: Option<f32>, top: f32) -> gpui::Div {
    let done = progress.unwrap_or(1.).clamp(0., 1.);
    div()
        .mt(px(top))
        .h(px(3.))
        .rounded_full()
        .overflow_hidden()
        .bg(rgba(theme.fill2))
        .child(div().h_full().w(relative(done)).bg(rgba(theme.ink)))
}

pub fn file_badge(
    theme: &'static Theme,
    name: &str,
    width: f32,
    height: f32,
    words: f32,
) -> gpui::Div {
    div()
        .flex_none()
        .w(px(width))
        .h(px(height))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(5.))
        .bg(rgba(theme.fill2))
        .text_size(px(words))
        .font_weight(FontWeight::BOLD)
        .text_color(rgba(theme.ink2))
        .child(extension(name))
}

pub fn badge(theme: &'static Theme, words: &'static str) -> impl IntoElement {
    div()
        .flex_none()
        .h(px(size::BADGE - 4.))
        .min_w(px(size::ICON + 8.))
        .px(px(3.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(radius::KEYCAP))
        .bg(rgba(theme.fill2))
        .text_size(px(text::BADGE))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgba(theme.ink2))
        .child(words)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::SpaceSummary;

    fn sheet() -> Rect {
        Rect {
            x: 12.,
            y: 12.,
            width: 284.,
            height: 776.,
        }
    }

    fn tab(id: u64, url: &str, pinned: bool) -> TabInfo {
        TabInfo {
            id,
            title: "Tab".into(),
            url: url.into(),
            pinned,
        }
    }

    #[test]
    fn the_tray_sits_directly_on_the_footer_with_no_gap_to_cross() {
        let sheet = sheet();
        for rows in [0, 1, 3, 40] {
            let tray = tray_rect(sheet, rows);
            for foot in [Tray::Downloads, Tray::History] {
                let foot = foot_rect(sheet, foot);
                assert_eq!(tray.bottom(), foot.y, "{rows}");
                assert!(tray.x <= foot.x && foot.right() <= tray.right());
            }
            assert!(tray.x >= sheet.x && tray.right() <= sheet.right());
            assert!(tray.y > sheet.y);
        }
        assert_eq!(tray_rect(sheet, 40), tray_rect(sheet, size::TRAY_ROWS));
        let downloads = foot_rect(sheet, Tray::Downloads);
        let history = foot_rect(sheet, Tray::History);
        assert_eq!(downloads.y, history.y);
        assert!(downloads.right() < history.x);
        assert_eq!(history.bottom(), sheet.bottom() - space::SHEET_PAD);
    }

    #[test]
    fn the_download_pill_holds_the_downloads_icon_it_becomes() {
        for height in [500., 800., 1400.] {
            let sheet = crate::layout::sheet(height).rect;
            let icon = foot_rect(sheet, Tray::Downloads);
            let pill = crate::layout::download_pill(height, crate::layout::DOWNLOAD_PILL);
            assert!(pill.holds(icon), "{height}: {pill:?} {icon:?}");
            assert_eq!((pill.x, height - pill.bottom()), (16., 16.));
        }
    }

    #[test]
    fn the_agents_section_says_needs_you_only_when_one_does() {
        use crate::model::{AgentState, AgentSummary};
        let mut snapshot = Snapshot::default();
        assert_eq!(agents_label(&snapshot), None);
        snapshot.agents = vec![AgentSummary::new("a", "Claude", AgentState::Working)];
        assert_eq!(agents_label(&snapshot), Some(("AGENTS", None)));
        snapshot.agents[0].state = AgentState::Handoff;
        assert_eq!(agents_label(&snapshot), Some(("AGENTS", Some("Needs you"))));
    }

    #[test]
    fn favorites_take_the_first_four_pins_and_the_rest_are_listed() {
        let snapshot = Snapshot {
            tabs: (1..=6)
                .map(|id| tab(id, "https://p.example", true))
                .collect(),
            ..Default::default()
        };
        let ids: Vec<u64> = listed(&snapshot).map(|tab| tab.id).collect();
        assert_eq!(ids, [5, 6]);
    }

    #[test]
    fn the_header_names_the_neighbours_around_the_current_space() {
        let snapshot = Snapshot {
            space: "Nordic Bank".into(),
            space_id: 2,
            spaces: vec![
                SpaceSummary::named(1, "Acme"),
                SpaceSummary::named(2, "Nordic Bank"),
                SpaceSummary::named(3, "Meridian"),
            ],
            ..Default::default()
        };
        let parts = header(&snapshot);
        let words: Vec<&str> = parts.iter().map(|part| part.name.as_str()).collect();
        assert_eq!(words.join(" · "), "Acme · Nordic Bank · Meridian");
        assert_eq!(parts.iter().filter(|part| part.current).count(), 1);
        assert!(parts[1].current);
        let alone = Snapshot {
            space: "Solo".into(),
            ..Default::default()
        };
        assert_eq!(header(&alone).len(), 1, "one Space shows just its name");
    }

    #[test]
    fn pin_tab_is_offered_only_for_an_unpinned_page() {
        let mut snapshot = Snapshot {
            tabs: vec![
                tab(1, "https://a.example", false),
                tab(2, "https://b.example", true),
                tab(3, "", false),
            ],
            selected: 1,
            ..Default::default()
        };
        assert_eq!(pin_offer(&snapshot), Some(1));
        snapshot.selected = 2;
        assert_eq!(pin_offer(&snapshot), None);
        snapshot.selected = 3;
        assert_eq!(pin_offer(&snapshot), None);
    }

    #[test]
    fn the_scrubber_places_its_thumb_by_position_and_hides_for_one_space() {
        assert_eq!(scrubber(1, Some(0)), None);
        assert_eq!(scrubber(4, None), None);
        assert_eq!(scrubber(4, Some(2)), Some((0.5, 0.25)));
        let (start, width) = scrubber(25, Some(24)).unwrap();
        assert!(
            (start + width - 1.).abs() < 1e-5,
            "the last Space ends the bar"
        );
    }

    #[test]
    fn sizes_read_like_finder_and_badges_name_the_extension() {
        assert_eq!(bytes(512), "512 B");
        assert_eq!(bytes(142_000), "142 KB");
        assert_eq!(bytes(1_100_000), "1.1 MB");
        assert_eq!(bytes(12_000_000), "12 MB");
        assert_eq!(bytes(48_400_000), "48 MB");
        assert_eq!(bytes(2_300_000_000), "2.3 GB");
        assert_eq!(extension("Woven-2.0.0-arm64.dmg"), "DMG");
        assert_eq!(extension("benchmark-4789.csv"), "CSV");
        assert_eq!(extension("README"), "FILE");
        assert_eq!(extension("archive.backup-old"), "FILE");
        let done = model::Download {
            total: 142_000,
            ..Default::default()
        };
        assert_eq!(download_cue(&done), "142 KB");
        assert_eq!(download_cue(&model::Download::default()), "Finder");
        let running = model::Download {
            progress: Some(0.68),
            ..Default::default()
        };
        assert_eq!(download_cue(&running), "68%");
    }

    #[test]
    fn the_tab_menu_offers_split_and_move_only_where_they_mean_something() {
        let mut snapshot = Snapshot {
            tabs: vec![
                tab(1, "https://a.example", false),
                tab(2, "https://b.example", true),
            ],
            selected: 1,
            space_id: 1,
            spaces: vec![SpaceSummary::named(1, "Home")],
            ..Default::default()
        };
        let labels = |snapshot: &Snapshot, tab: u64, pinned: bool| -> Vec<&'static str> {
            (menu_items(snapshot, tab).into_iter())
                .map(|item| item.map_or("-", |item| menu_label(item, pinned).0))
                .collect()
        };
        assert_eq!(
            labels(&snapshot, 1, false),
            [
                "Pin Tab",
                "Add to Favorites",
                "-",
                "Duplicate Tab",
                "-",
                "Close Tab"
            ]
        );
        snapshot.spaces.push(SpaceSummary::named(2, "Work"));
        assert_eq!(
            labels(&snapshot, 2, true),
            [
                "Unpin Tab",
                "Add to Favorites",
                "Move to Space ›",
                "-",
                "Open in Split View",
                "Duplicate Tab",
                "-",
                "Close Tab"
            ]
        );
        assert_eq!(
            menu_action(MenuItem::Close, 2),
            Some(SheetAction::CloseTab(2))
        );
        assert_eq!(menu_action(MenuItem::MoveTo, 2), None);
    }

    #[test]
    fn the_tab_menu_stays_inside_the_sheet() {
        let sheet = sheet();
        let height = menu_height(6, 2);
        let at = menu_origin(sheet, Pt::new(250., 780.), height);
        assert!(at.x + MENU_WIDTH <= sheet.width - SEP);
        assert!(at.y + height <= sheet.height - SEP);
        let near = menu_origin(sheet, Pt::new(40., 200.), height);
        assert_eq!((near.x, near.y), (28., 188.));
    }

    #[test]
    fn the_tray_card_lifts_above_the_footer_hairline() {
        assert_eq!(tray_card(0), tray_card(1));
        assert_eq!(tray_card(3), 16. + 21. + 3. * 33.);
        let tray = tray_rect(sheet(), 3);
        assert_eq!(tray.height, tray_card(3) + TRAY_BELOW + HAIR + FOOT_ROOM);
    }
}
