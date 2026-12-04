use std::time::Instant;

use gpui::{
    Context, FontWeight, MouseMoveEvent, SharedString, Stateful, div, prelude::*, px, rgba,
};

use crate::button::icon_button;
use crate::cell::{Cell, LIST_WIDTH, Look, TILE_WIDTH};
use crate::icon::{Icon, icon};
use crate::layout::{Pt, Rect, Surface};
use crate::model::{self, Snapshot, TabInfo};
use crate::tokens::{Theme, radius, size, space, text};
use crate::view::{SheetAction, WovenShell, frosted};

pub const TRAY_HEAD: f32 = 30.;
pub const NEIGHBOUR: f32 = 72.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tray {
    Downloads,
    History,
}

impl Tray {
    pub fn title(self) -> &'static str {
        match self {
            Tray::Downloads => "Downloads",
            Tray::History => "Recently closed",
        }
    }
}

pub fn foot_rect(sheet: Rect, tray: Tray) -> Rect {
    let slot = match tray {
        Tray::Downloads => 0.,
        Tray::History => 1.,
    };
    Rect {
        x: sheet.x + space::SHEET_PAD + slot * (size::FOOT_ICON + space::GRID_GAP),
        y: sheet.bottom() - space::SHEET_PAD - size::FOOT_ICON,
        width: size::FOOT_ICON,
        height: size::FOOT_ICON,
    }
}

pub fn tray_rect(sheet: Rect, rows: usize) -> Rect {
    let rows = rows.clamp(1, size::TRAY_ROWS);
    let height = TRAY_HEAD + rows as f32 * size::CELL + 2. * space::PILL_PAD;
    let foot = foot_rect(sheet, Tray::Downloads);
    Rect {
        x: sheet.x + space::SHEET_PAD,
        y: foot.y - space::FOOT - height,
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

pub fn scrubber(count: usize, current: Option<usize>) -> Option<(f32, f32)> {
    let at = current?;
    (count > 1 && at < count).then(|| {
        let width = 1. / count as f32;
        (at as f32 * width, width)
    })
}

impl WovenShell {
    fn header_row(
        &self,
        theme: &'static Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let parts = header(self.snapshot());
        let last = parts.len().saturating_sub(1);
        div()
            .flex_none()
            .h(px(size::SPACE_HEADER))
            .px(px(space::CELL_PAD))
            .flex()
            .items_center()
            .justify_center()
            .gap(px(6.))
            .children(parts.into_iter().enumerate().map(move |(at, part)| {
                let id = part.id;
                let entry = div()
                    .id(("woven-space-header", at))
                    .flex()
                    .items_center()
                    .gap(px(3.))
                    .truncate()
                    .whitespace_nowrap();
                let entry = match part.current {
                    true => entry
                        .flex_none()
                        .text_size(px(text::SPACE))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgba(theme.ink))
                        .child(part.name)
                        .child(icon(Icon::ChevronDown, 12., theme.ink3))
                        .on_click(
                            cx.listener(|shell, _, _, cx| shell.act(SheetAction::FindSpace, cx)),
                        ),
                    false => entry
                        .flex_shrink(1.)
                        .max_w(px(NEIGHBOUR))
                        .text_size(px(text::CUE))
                        .text_color(rgba(theme.ink3))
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
                    .when(at < last, |entry| {
                        entry.child(div().text_color(rgba(theme.ink4)).child("·"))
                    })
            }))
    }

    fn tab_cell(
        &self,
        theme: &'static Theme,
        tab: &TabInfo,
        width: f32,
        rest: Look,
        cx: &mut Context<Self>,
    ) -> Cell {
        let id = tab.id;
        let look = match tab.id == self.snapshot().selected {
            true => Look::Lifted,
            false => rest,
        };
        Cell::new(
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
        .on_click(self.select(tab.id))
    }

    fn pinned(&self, theme: &'static Theme, cx: &mut Context<Self>) -> Option<gpui::Div> {
        let mut tiles: Vec<Cell> = (self.snapshot().anchors().cloned().collect::<Vec<_>>())
            .iter()
            .map(|tab| self.tab_cell(theme, tab, TILE_WIDTH, Look::Well, cx))
            .collect();
        if let Some(tab) = pin_offer(self.snapshot())
            && tiles.len() < model::PINNED_GRID
        {
            tiles.push(
                Cell::new("woven-pin-tab", theme, TILE_WIDTH, Icon::Pin, "Pin Tab")
                    .look(Look::Quiet)
                    .on_click(
                        cx.listener(move |shell, _, _, cx| shell.act(SheetAction::PinTab(tab), cx)),
                    ),
            );
        }
        (!tiles.is_empty()).then(|| {
            div()
                .flex_none()
                .mt(px(space::SHEET_PAD))
                .flex()
                .flex_wrap()
                .gap(px(space::GRID_GAP))
                .children(tiles)
        })
    }

    fn label(theme: &'static Theme, words: &'static str) -> impl IntoElement {
        div()
            .h(px(24.))
            .px(px(space::CELL_PAD))
            .flex()
            .items_end()
            .pb(px(4.))
            .text_size(px(text::CUE))
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgba(theme.ink3))
            .child(words)
    }

    fn tabs(&self, theme: &'static Theme, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let snapshot = self.snapshot().clone();
        let folders = snapshot
            .folders
            .iter()
            .map(|folder| {
                let id = folder.id;
                let children: Vec<Cell> = match folder.open {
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
        let today: Vec<Cell> = (snapshot.today())
            .map(|tab| self.tab_cell(theme, tab, LIST_WIDTH, Look::Plain, cx))
            .collect();
        div()
            .id("woven-open-tabs")
            .flex_1()
            .min_h_0()
            .mt(px(space::SHEET_SECTION))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(space::LIST_GAP))
            .children(folders)
            .when(!today.is_empty(), |list| {
                list.child(Self::label(theme, "Today"))
            })
            .children(today)
    }

    fn now_card(&self, theme: &'static Theme, cx: &mut Context<Self>) -> Option<gpui::Div> {
        let download = self.snapshot().active_download().cloned();
        let media = self.snapshot().media.clone();
        if download.is_none() && media.is_none() {
            return None;
        }
        let line = |id: &'static str| {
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
                let percent = (download.progress.unwrap_or(1.) * 100.).round() as u32;
                line("woven-now-download")
                    .hover(|line| line.bg(rgba(theme.fill)))
                    .child(badge(theme, download.kind().badge()))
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
                            .child(format!("{percent}%")),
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
            line("woven-now-media")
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
                .shadow(vec![crate::cell::line(theme.well_line)])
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
        let (shape, label, action) = match tray {
            Tray::Downloads => (Icon::Download, "Downloads", SheetAction::Downloads),
            Tray::History => (Icon::History, "History", SheetAction::History),
        };
        icon_button(("woven-foot", tray as usize), theme, shape, label)
            .size(px(size::FOOT_ICON))
            .when(self.tray() == Some(tray), |button| {
                button.bg(rgba(theme.fill))
            })
            .on_mouse_move(cx.listener(move |shell, event: &MouseMoveEvent, _, cx| {
                let at = Pt::new(event.position.x.into(), event.position.y.into());
                shell.foot_hovered(tray, at, Instant::now(), cx)
            }))
            .on_click(cx.listener(move |shell, _, _, cx| shell.act(action.clone(), cx)))
    }

    fn footer(&self, theme: &'static Theme, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let snapshot = self.snapshot();
        let current = (snapshot.spaces.iter()).position(|space| space.id == snapshot.space_id);
        let spaces: Vec<u64> = snapshot.spaces.iter().map(|space| space.id).collect();
        let bar = scrubber(spaces.len(), current).map(|(_, _)| {
            div()
                .id("woven-scrubber")
                .flex_1()
                .h(px(size::FOOT_ICON))
                .flex()
                .items_center()
                .gap(px(2.))
                .children(spaces.into_iter().enumerate().map(|(at, id)| {
                    div()
                        .id(("woven-scrub", at))
                        .flex_1()
                        .h(px(size::FOOT_ICON))
                        .flex()
                        .items_center()
                        .child(
                            div()
                                .w_full()
                                .h(px(size::SCRUBBER))
                                .rounded(px(size::SCRUBBER / 2.))
                                .bg(rgba(match Some(at) == current {
                                    true => theme.ink2,
                                    false => theme.fill2,
                                })),
                        )
                        .on_click(cx.listener(move |shell, _, _, cx| {
                            shell.act(SheetAction::SwitchSpace(id), cx)
                        }))
                }))
        });
        div()
            .flex_none()
            .mt(px(space::FOOT))
            .h(px(size::FOOT_ICON))
            .flex()
            .items_center()
            .gap(px(space::GRID_GAP))
            .child(self.foot_icon(theme, Tray::Downloads, cx))
            .child(self.foot_icon(theme, Tray::History, cx))
            .child(div().flex_1().px(px(space::CELL_PAD)).flex().children(bar))
            .child(
                icon_button("woven-foot-stage", theme, Icon::Stage, "Stage Overview")
                    .size(px(size::FOOT_ICON))
                    .on_click(
                        cx.listener(|shell, _, _, cx| shell.act(SheetAction::StageOverview, cx)),
                    ),
            )
            .child(
                icon_button("woven-foot-settings", theme, Icon::Settings, "Settings")
                    .size(px(size::FOOT_ICON))
                    .on_click(cx.listener(|shell, _, _, cx| shell.act(SheetAction::Settings, cx))),
            )
    }

    fn tray_panel(
        &self,
        theme: &'static Theme,
        tray: Tray,
        sheet: Rect,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let snapshot = self.snapshot();
        let rect = tray_rect(sheet, tray_rows(snapshot, tray));
        let rows: Vec<gpui::AnyElement> = match tray {
            Tray::Downloads => (snapshot.downloads.iter().take(size::TRAY_ROWS))
                .map(|download| {
                    let id = download.id;
                    tray_row(
                        theme,
                        ("woven-tray-download", id),
                        download.name.to_string(),
                    )
                    .child(badge(theme, download.kind().badge()))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(download.name.to_string()),
                    )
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
                        .child(crate::cell::monogram(
                            theme,
                            size::ICON,
                            model::monogram(&entry.title),
                        ))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .child(entry.title.clone()),
                        )
                        .on_click(cx.listener(move |shell, _, _, cx| {
                            shell.act(SheetAction::Reopen(tab), cx)
                        }))
                        .into_any_element()
                })
                .collect(),
        };
        let empty = rows.is_empty();
        div()
            .id("woven-tray")
            .absolute()
            .left(px(rect.x - sheet.x))
            .top(px(rect.y - sheet.y))
            .w(px(rect.width))
            .h(px(rect.height))
            .p(px(space::PILL_PAD))
            .flex()
            .flex_col()
            .rounded(px(radius::CARD))
            .bg(rgba(theme.glass_solid))
            .shadow(crate::glass::shadows(theme))
            .child(
                div()
                    .h(px(TRAY_HEAD))
                    .px(px(space::CELL_PAD))
                    .flex()
                    .items_center()
                    .text_size(px(text::CUE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgba(theme.ink2))
                    .child(tray.title()),
            )
            .when(empty, |panel| {
                panel.child(
                    div()
                        .h(px(size::CELL))
                        .px(px(space::CELL_PAD))
                        .flex()
                        .items_center()
                        .text_size(px(text::LABEL))
                        .text_color(rgba(theme.ink3))
                        .child("Nothing yet"),
                )
            })
            .children(rows)
    }

    pub(crate) fn sheet(
        &self,
        theme: &'static Theme,
        shown: &Surface,
        cx: &mut Context<Self>,
    ) -> Stateful<gpui::Div> {
        let pinned = self.pinned(theme, cx);
        let tabs = self.tabs(theme, cx);
        let now = self.now_card(theme, cx);
        let agents = self.agents_foot(theme, cx);
        let tray = self
            .tray()
            .map(|tray| self.tray_panel(theme, tray, shown.rect, cx));
        frosted("woven-sheet", theme, shown, self.snapshot())
            .flex()
            .flex_col()
            .p(px(space::SHEET_PAD))
            .on_hover(cx.listener(|shell, hovered: &bool, _, cx| shell.sheet_hovered(*hovered, cx)))
            .child(self.header_row(theme, cx))
            .children(pinned)
            .child(tabs)
            .children(now)
            .children(agents)
            .child(
                div()
                    .flex_none()
                    .mt(px(space::FOOT))
                    .h(px(0.5))
                    .mx(px(space::CELL_PAD))
                    .bg(rgba(theme.hair)),
            )
            .child(self.footer(theme, cx))
            .children(tray)
    }
}

fn tray_row(
    theme: &'static Theme,
    id: impl Into<gpui::ElementId>,
    label: String,
) -> Stateful<gpui::Div> {
    #[cfg(test)]
    crate::button::BUILT.with_borrow_mut(|built| built.push(label));
    #[cfg(not(test))]
    let _ = label;
    div()
        .id(id)
        .h(px(size::CELL))
        .px(px(space::CELL_PAD))
        .flex()
        .items_center()
        .gap(px(space::CELL_GAP))
        .rounded(px(radius::CELL))
        .hover(|row| row.bg(rgba(theme.fill)))
        .text_size(px(text::LABEL))
        .text_color(rgba(theme.ink))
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
            x: 8.,
            y: 8.,
            width: 284.,
            height: 784.,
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
    fn the_tray_rises_from_the_footer_inside_the_sheet() {
        let sheet = sheet();
        for rows in [0, 1, 3, 40] {
            let tray = tray_rect(sheet, rows);
            let foot = foot_rect(sheet, Tray::History);
            assert!(tray.bottom() < foot.y, "{rows}");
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
}
