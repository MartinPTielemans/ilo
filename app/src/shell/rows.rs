use std::time::Instant;
use std::{cell::Cell, f32::consts::FRAC_PI_2, time::Duration};

use gpui::{
    AnyElement, App, Bounds, ClickEvent, Context, Div, FontWeight, Global, MouseButton,
    MouseDownEvent, MouseMoveEvent, Pixels, Point, Radians, Role, SharedString, Transformation,
    Window, canvas, div, prelude::*, px, svg,
};

use super::noted::noted;
use super::{
    BREATH, BREATH_LOW, CHOSEN, CLEAR_HOVERED, CLOSE_GLYPH, CLOSE_HOVERED, CLOSE_RIGHT, CLOSE_SIZE,
    CancelName, Closing, Command, Curve, EMOJI_SIZE, FAVICON_DRAWN, FAVICON_SIZE, FAVICON_X,
    FOLDER_INDENT, FORM_TEXT, KeepName, LOADING_SIZE, NAME_HEIGHT, NAV, NAV_HOVERED, NAV_RADIUS,
    Naming, PINNED_CARET, PINNED_CARET_GAP, PINNED_CARET_PLATE, PINNED_TURN, PLATE_HEIGHT,
    PLATE_INSET, PLATE_RADIUS, Page, Pending, REMOVE_GLYPH, ROW_HEIGHT, ROW_PITCH, Row, SECONDARY,
    SEGMENT_END, SEGMENT_FAVICON_X, SEGMENT_LINE, SEGMENT_TITLE_GAP, SELECTED_UNHOVER,
    SLEEPING_FAVICON, SPACE_DONE_HEIGHT, SPACE_DONE_WIDTH, SPACE_ICON_PLATE, SPACE_MORE,
    SPACE_MORE_INSET, SPACE_NAME, SPEAKER_DRAWN, SPEAKER_GAP, SPEAKER_SIZE, STATUS_DOT,
    STATUS_LOADING, Shell, Slot, Swapped, TITLE_END_INSET, TODAY_GAP, URL_BUTTON_GLYPH,
    clear_label, cubic_bezier, developer_outline, favicon, favicon_source, folder_icon, host,
    icon_placeholder, icon_slot, name_box, new_tab_label, plate, row_box, row_spring,
    scaled::scaled_from_middle, selected_plate, space_icon, split_plate, swap::folder_glyph, title,
    today_line,
};
use super::{PaneList, Space};
use super::{
    access::{Accessible, NEW_TAB},
    broom::Broom,
    drag::in_sidebar,
    return_mark::Bitmap,
    sidebar_keys,
};
use crate::palette::Tone;
use crate::tokens::shell::{LIGHT_SEGMENT_RULE, SEGMENT_RULE};
use crate::{
    icon_picker::{self, Subject},
    palette::Palette,
    settings_rows::drawn_of,
    space_icon::{has_glyph, has_icon},
    tokens::shell::{
        BLOCK_GAP, DROP_SLOT_INSET, HOST_LINE, HOST_TITLE_LINE, SEGMENT_MARK_GAP,
        SPACE_PROFILE_GAP, live_folder::COUNT_END as LIVE_COUNT_END,
    },
    tokens::text,
    tooltip::{Anchor, Tip},
};

#[derive(Clone, Copy, Default)]
pub struct LoneSpaceHeader(pub bool);

impl Global for LoneSpaceHeader {}

pub(super) fn given_name(name: &str) -> bool {
    let number = name.strip_prefix("Space ").unwrap_or_default();
    !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())
}

pub(super) const CLEAR_TIP: &str = "Clear unpinned tabs in this space";
pub(super) const REMOVE_TIP: &str = "Remove Tab";
const REMOVE: &str = "icons/trash.svg";
const SEPARATE: &str = "icons/ungroup.svg";
pub(super) const CLOSE: &str = "close";
pub(super) const UNLOAD: &str = "unload";

impl Shell {
    pub(super) fn open_folder(&mut self, folder: u64, cx: &mut Context<Self>) {
        let Some(space) = self.shown_space() else {
            return;
        };
        let folders = std::iter::once(folder).chain(space.holders(folder));
        let shut: Vec<u64> = folders.filter(|&each| !space.is_open(each)).collect();
        for &each in &shut {
            self.browser.set_folder_open(each, true, cx);
        }
        self.revealing = (!shut.is_empty()).then_some(folder);
        self.scroll_to_row(folder);
    }

    pub(super) fn fold_folders(&mut self, open: bool, cx: &mut Context<Self>) {
        let Some(space) = self.shown_space() else {
            return;
        };
        let folders = space.folders.folders.keys().copied();
        let changed: Vec<u64> = folders
            .filter(|&folder| space.is_open(folder) != open)
            .collect();
        self.folding = (!changed.is_empty()).then_some(open);
        for folder in changed {
            self.browser.set_folder_open(folder, open, cx);
        }
    }

    pub(super) fn set_pinned_open(&mut self, open: bool, cx: &mut Context<Self>) {
        let command = if open {
            Command::ExpandPinned
        } else {
            Command::CollapsePinned
        };
        let shown = self.shown_space().filter(|_| self.offers(command));
        let Some(space) = shown.map(|space| space.id) else {
            return;
        };
        self.folding = Some(open);
        self.browser.set_pinned_open(space, open, cx);
    }

    pub(super) fn pinned_folds(&self) -> bool {
        self.offers(Command::CollapsePinned) || self.offers(Command::ExpandPinned)
    }

    pub(super) fn step_pinned_turn(&mut self, window: &mut Window) {
        let seen = self
            .shown_space()
            .map(|space| (space.id, space.folders.pinned_shut));
        match (self.pinned_seen, seen) {
            (Some((was_in, was)), Some((space, shut))) if was_in == space && was != shut => {
                self.pinned_turn = Some(self.clock.now());
            }
            (Some((was_in, _)), Some((space, _))) if was_in != space => self.pinned_turn = None,
            _ => {}
        }
        self.pinned_seen = seen;
        if let Some(start) = self.pinned_turn {
            if self.since(start) < PINNED_TURN {
                window.request_animation_frame();
            } else {
                self.pinned_turn = None;
            }
        }
    }

    fn pinned_caret(&self, in_slot: bool, shown: bool) -> Option<AnyElement> {
        let shut = self.shown_space()?.folders.pinned_shut;
        let drawn = self.caret_drawn.clone();
        if !self.pinned_folds() {
            if drawn.take().is_some() {
                log!("browser: pinned caret hidden");
            }
            return None;
        }
        let name = if shut {
            "Expand Pinned Tabs"
        } else {
            "Collapse Pinned Tabs"
        };
        let frame = crate::draws_logged().then(|| {
            canvas(
                move |bounds, _, _| {
                    if drawn.replace(Some((shut, bounds))) != Some((shut, bounds)) {
                        let (origin, size) = (bounds.origin, bounds.size);
                        log!(
                            "browser: pinned caret {} at {} {} {} {}",
                            if shut { "shut" } else { "open" },
                            f32::from(origin.x),
                            f32::from(origin.y),
                            f32::from(size.width),
                            f32::from(size.height),
                        );
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .size_full()
        });
        let t = (self.pinned_turn).map_or(1., |start| (self.since(start) / PINNED_TURN).min(1.));
        let turned = cubic_bezier(0.42, 0., 0.58, 1., t);
        let turned = if shut { turned } else { 1. - turned };
        let glyph = svg()
            .path("icons/chevron-down.svg")
            .size(px(PINNED_CARET))
            .text_color(self.palette.text(SPACE_NAME))
            .with_transformation(Transformation::rotate(Radians(-FRAC_PI_2 * turned)));
        let caret = div()
            .id("pinned-caret")
            .flex_none()
            .size(px(PINNED_CARET_PLATE))
            .flex()
            .items_center()
            .justify_center()
            .opacity(if shut || shown { 1. } else { 0. })
            .children(frame)
            .child(glyph)
            .when(self.a11y, |caret| {
                caret
                    .button_named(name)
                    .aria_expanded(!shut)
                    .pressed_by_mouse_down(true, false)
            });
        Some(match in_slot {
            true => icon_slot(caret).into_any_element(),
            false => caret.ml(px(PINNED_CARET_GAP)).into_any_element(),
        })
    }

    pub(super) fn press_folder(&mut self, folder: u64, cx: &mut Context<Self>) {
        let head = self.list_head();
        let Some(space) = self.spaces.iter_mut().find(|space| space.id == self.space) else {
            return;
        };
        let open = space.is_open(folder);
        let before = space.slots(head);
        let shown = space.panes(space.shown)[0];
        let holds_shown = space.holders(shown).any(|holder| holder == folder);
        if space.drop_peeks(folder) && !open && !holds_shown {
            log!("browser: folder {folder} closed for good");
            self.move_rows(before, Curve::Slide, cx);
            cx.notify();
            return;
        }
        log!("browser: command toggle-folder via sidebar");
        self.folding = Some(!open);
        self.browser.set_folder_open(folder, !open, cx);
    }

    fn row(
        &self,
        row: Row,
        content: gpui::Div,
        ghost: bool,
        shape: RowShape,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let folder = shape == RowShape::Folder;
        let selected = Some(row) == self.selected_row();
        let (id, slot) = match row {
            Row::NewTab => (("new-tab", 0), Slot::NewTab),
            Row::Tab(tab) => (("tab", tab), Slot::Tab(tab)),
        };
        let dragging = self.dragging();
        let onto = self.drag.as_ref().and_then(|drag| drag.onto);
        let onto = onto.is_some_and(|(tab, _)| row == Row::Tab(tab));
        let hover = match dragging {
            Some(_) => (ghost || onto).then_some(1.),
            None => self.hover_fill(row),
        };
        let opened = self
            .opened
            .as_ref()
            .filter(|opened| matches!(row, Row::Tab(tab) if opened.tabs.contains(&tab)));
        let (row_in, plate_in) = opened.map_or((1., 1.), |opened| {
            let done = opened
                .done(self.since(opened.start))
                .unwrap_or(1.)
                .clamp(0., 1.);
            if opened.whole { (done, 1.) } else { (1., done) }
        });
        let row_in = match row {
            Row::Tab(tab) if !ghost && self.landing(tab) => 0.,
            _ => row_in,
        };
        let depth = match (row, &self.drag) {
            (_, Some(drag)) if ghost => drag.depth,
            (Row::Tab(tab), _) => self.listed_depth(tab),
            (Row::NewTab, _) => 0,
        };
        let ring = match row {
            Row::Tab(tab) if !ghost => self.keyed_ring(tab, PLATE_RADIUS),
            Row::NewTab => self.keyed_ring(sidebar_keys::NEW_TAB, PLATE_RADIUS),
            _ => None,
        };
        let chosen = matches!(row, Row::Tab(tab) if self.chosen.contains(&tab)) && !selected;
        let developer = selected
            && matches!(row, Row::Tab(_))
            && !folder
            && self.page(self.selected).developer_mode;
        let open_pane = matches!(row, Row::Tab(_)) && selected && !developer && self.pane_shows();
        let plate = content
            .relative()
            .children(ring)
            .when(selected && !open_pane, |plate| {
                selected_plate(&self.palette, plate, plate_in, hover.unwrap_or(0.))
            })
            .when(developer && !ghost, |plate| {
                plate.child(self.logged_developer_outline(self.selected, PLATE_RADIUS))
            })
            .when(developer && ghost, |plate| {
                plate.child(developer_outline(&self.palette, PLATE_RADIUS))
            })
            .when(selected && !developer && !ghost, |plate| {
                self.developer_outline_gone();
                plate
            })
            .id("plate")
            .when(chosen, |plate| plate.bg(self.palette.plate(CHOSEN)))
            .when_some(hover.filter(|_| !selected), |plate, hover| {
                plate.bg(self.palette.hovered_row().opacity(hover))
            })
            .when(
                self.pressed(row) && !selected && dragging != Some(slot) && !folder,
                |plate| plate.bg(self.palette.shown(0.)),
            )
            .when(row == Row::NewTab && !selected, |plate| {
                plate
                    .on_mouse_down(MouseButton::Left, |_, _, _| {})
                    .group_active("row", |style| style.bg(self.palette.shown(0.)))
            })
            .when(ghost, |plate| {
                let fill = match selected {
                    true => self.palette.shown(0.),
                    false => self.palette.hovered_row(),
                };
                plate.bg(self.window_fill().blend(fill))
            });
        let scale = match row {
            Row::Tab(tab) => self.press_scale(tab),
            Row::NewTab => 1.,
        };
        row_box()
            .pl(px(PLATE_INSET + depth as f32 * FOLDER_INDENT))
            .id(id)
            .group("row")
            .opacity(row_in)
            .top(px(if dragging == Some(slot) {
                0.
            } else {
                self.slide(slot)
            }))
            .block_mouse_except_scroll()
            .on_hover(cx.listener(move |shell, hovered: &bool, _, cx| {
                shell.hover(row, *hovered, cx);
                shell.hover_tooltip(row, *hovered, cx);
                shell.hover_card(row, *hovered, cx);
                shell.folder_preview(row, *hovered, cx)
            }))
            .when(self.a11y && !ghost, |element| {
                self.row_access(element, row, selected, shape)
            })
            .children((open_pane && !ghost).then(|| {
                let Row::Tab(tab) = row else { unreachable!() };
                let pane = self.open_pane(tab, depth, plate_in, hover.unwrap_or(0.));
                scaled_from_middle(pane, scale)
            }))
            .child(scaled_from_middle(plate, scale))
    }

    fn row_access(
        &self,
        element: gpui::Stateful<gpui::Div>,
        row: Row,
        selected: bool,
        shape: RowShape,
    ) -> gpui::Stateful<gpui::Div> {
        match row {
            Row::NewTab => element
                .accessibility_id(NEW_TAB)
                .button_named("New Tab")
                .when(self.keyed == Some(sidebar_keys::NEW_TAB), |row| {
                    row.aria_active_descendant()
                }),
            Row::Tab(folder) if shape == RowShape::Folder => {
                let open = self.folder_open(folder);
                element
                    .role(Role::Button)
                    .accessibility_id(Self::folder_access_id(folder))
                    .aria_label(self.folder_name(folder))
                    .aria_expanded(open)
                    .when(self.keyed == Some(folder), |row| {
                        row.aria_active_descendant()
                    })
                    .a11y_synthetic_children(|builder| {
                        let node = builder.parent_node();
                        node.set_role_description("folder");
                        node.add_action(gpui::AccessibleAction::Click);
                        node.add_action(gpui::AccessibleAction::ShowContextMenu);
                    })
            }
            Row::Tab(_) if shape == RowShape::Split => element,
            Row::Tab(tab) => element
                .role(Role::Tab)
                .accessibility_id(Self::tab_access_id(tab))
                .aria_label(self.tab_label(tab))
                .aria_selected(selected)
                .when(self.keyed == Some(tab), |row| row.aria_active_descendant())
                .pressed_by_mouse_down(true, true),
        }
    }

    pub(super) fn pane_shows(&self) -> bool {
        self.shown_has_plate()
            && self.beside_page_area()
            && !self.page(self.selected).developer_mode
    }

    fn open_pane(&self, tab: u64, depth: usize, opacity: f32, hover: f32) -> Div {
        let inset = (ROW_HEIGHT - PLATE_HEIGHT) / 2.;
        let glow = (self.icon_colour(tab))
            .map(|colour| (colour, FAVICON_X - PLATE_INSET + FAVICON_SIZE / 2.));
        let look = super::pane::Pane {
            tone: self.palette.tone,
            glow,
            hovered: hover,
        };
        div()
            .absolute()
            .top(px(inset))
            .bottom(px(inset))
            .left(px(PLATE_INSET + depth as f32 * FOLDER_INDENT))
            .right(px(PLATE_INSET))
            .child(super::pane::pane(look, PLATE_RADIUS, opacity))
    }

    pub(super) fn beside_page_area(&self) -> bool {
        self.card_left() > 0. && self.card_left() == self.width()
    }

    pub(super) fn pressed(&self, row: Row) -> bool {
        let held = self.held_row.as_ref().filter(|held| held.let_go.is_none());
        held.is_some_and(|held| row == Row::Tab(held.tab))
    }

    pub(super) fn hover_fill(&self, row: Row) -> Option<f32> {
        let onto = self.drag.as_ref().and_then(|drag| drag.onto);
        if self.pointer_row() == Some(row)
            || self.menu_row.is_some_and(|tab| row == Row::Tab(tab))
            || onto.is_some_and(|(tab, _)| row == Row::Tab(tab))
        {
            return Some(1.);
        }
        let selected = Some(row) == self.selected_row();
        let left = self
            .unhovered
            .iter()
            .find(|&&(old, _)| old == row)
            .filter(|_| selected);
        left.map(|(_, start)| {
            let t = (self.since(*start) / SELECTED_UNHOVER).min(1.);
            1. - cubic_bezier(0., 0., 0.58, 1., t)
        })
    }

    pub(super) fn closing_row(&self, row: &Closing, room: f32) -> impl IntoElement + use<> {
        let done = row_spring(self.since(row.start)).unwrap_or(1.);
        div()
            .absolute()
            .top(px(room + row.top))
            .left_0()
            .w(px(self.rows_width()))
            .h(px(ROW_HEIGHT))
            .px(px(PLATE_INSET))
            .pl(px(PLATE_INSET + row.indent))
            .py(px((ROW_HEIGHT - PLATE_HEIGHT) / 2.))
            .opacity((1. - done).clamp(0., 1.))
            .child(plate(
                match row.folder {
                    Some(open) => folder_icon(&self.palette, open, false),
                    None if !row.icon.is_empty() => emoji(row.icon.clone()),
                    None => favicon(&self.palette, row.favicon.clone()),
                },
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .items_center()
                    .pr(px(TITLE_END_INSET))
                    .child(title(&self.palette, row.title.clone(), false)),
            ))
    }

    pub(super) fn logged_developer_outline(&self, tab: u64, radius: f32) -> gpui::Div {
        let drawn = self.developer_outline_drawn.clone();
        let logged = move |bounds: Bounds<Pixels>, _: &mut Window, _: &mut App| {
            if drawn.get() == Some((tab, bounds)) {
                return;
            }
            drawn.set(Some((tab, bounds)));
            log!(
                "browser: developer outline {tab} at {:.0} {:.0} {:.0} {:.0}",
                f32::from(bounds.origin.x),
                f32::from(bounds.origin.y),
                f32::from(bounds.size.width),
                f32::from(bounds.size.height)
            );
        };
        developer_outline(&self.palette, radius)
            .children(crate::draws_logged().then(|| canvas(logged, |_, _, _, _| {}).size_full()))
    }

    pub(super) fn developer_outline_gone(&self) {
        if self.developer_outline_drawn.take().is_some() {
            log!("browser: developer outline none");
        }
    }

    pub(super) fn tab_row(&self, tab: u64, ghost: bool, cx: &mut Context<Self>) -> AnyElement {
        if self.is_folder_anywhere(tab) {
            return self.folder_row(tab, ghost, cx).into_any_element();
        }
        let panes = self.panes(tab);
        let drop = self.drag.as_ref().filter(|_| !ghost).and_then(|drag| {
            drag.onto
                .filter(|&(row, _)| row == tab)
                .map(|(_, left)| (drag.tab, left))
        });
        match panes.len() > 1 || drop.is_some() {
            true => self.split_row(panes, drop, ghost, cx).into_any_element(),
            false => self.single_row(tab, ghost, cx).into_any_element(),
        }
    }

    fn folder_row(
        &self,
        folder: u64,
        ghost: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let open = self.folder_open(folder);
        let renaming = self
            .renaming
            .as_ref()
            .filter(|renaming| renaming.naming == Naming::Folder(folder));
        let label = match renaming {
            Some(renaming) => self.naming_field(renaming, cx),
            None => title(&self.palette, self.folder_name(folder), false).pr(px(TITLE_END_INSET)),
        };
        let renaming = renaming.is_some();
        let live = self.live_source(folder);
        let waiting = live
            .filter(|_| !open && !renaming)
            .map(|_| self.live_waiting(folder))
            .filter(|&waiting| waiting > 0);
        let label = match waiting {
            Some(waiting) => div()
                .flex_1()
                .min_w_0()
                .flex()
                .items_center()
                .child(label.flex_1().min_w_0())
                .child(
                    div()
                        .flex_none()
                        .mr(px(LIVE_COUNT_END - TITLE_END_INSET))
                        .text_size(px(text::SMALL))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(self.palette.gray(SECONDARY))
                        .child(waiting.to_string()),
                ),
            None => label,
        };
        let emoji_icon = self.folder_icon(folder);
        let icon = match (live, has_icon(&emoji_icon)) {
            (Some(source), _) => self.live_glyph(folder, source),
            (None, true) => emoji(emoji_icon),
            (None, false) => self
                .swaps
                .glyph(
                    Swapped::Folder(folder),
                    folder_glyph(open, self.elides(folder)),
                    FAVICON_DRAWN,
                    self.palette.text(SECONDARY).into(),
                    cx,
                )
                .into_any_element(),
        };
        let plate = plate(icon, label)
            .child(self.framed(folder, 0.))
            .children(self.drawn_for_picker(Subject::Folder(folder)));
        self.row(Row::Tab(folder), plate, ghost, RowShape::Folder, cx)
            .when(!renaming, |row| {
                row.on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |shell, event: &MouseDownEvent, _, cx| {
                        shell.end_hovers(cx);
                        if event.click_count == 2 {
                            return shell.rename_folder(folder, cx);
                        }
                        if shell.choose_by_press(folder, event, cx) {
                            return;
                        }
                        shell.press_folder(folder, cx);
                        shell.press_row(folder, event.position)
                    }),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |shell, event: &MouseDownEvent, _, cx| {
                        if shell.dragging().is_none() {
                            shell.tab_menu(folder, event.position, cx)
                        }
                    }),
                )
            })
    }

    fn close_button(
        &self,
        tabs: PaneList<u64>,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let row = tabs[0];
        let unload = self.close_glyph(row) == UNLOAD;
        let angle = if unload { 0. } else { 45. };
        let split = tabs.len() > 1;
        let separate = self.on_split_close == Some((row, true));
        let glyph = match separate {
            true => SEPARATE.into(),
            false => super::assets::bars_path(angle),
        };
        let palette = self.palette;
        let name = match (separate, unload) {
            (true, _) => "Separate All Tabs",
            (false, true) => "Unload Tab",
            (false, false) => "Close Tab",
        };
        self.row_end_button(("close", row), name, glyph, &palette)
            .when(split, |button| {
                button
                    .on_mouse_move(cx.listener(|shell, event: &MouseMoveEvent, _, cx| {
                        shell.alt_on_close(event.modifiers.alt, cx)
                    }))
                    .on_hover(cx.listener(move |shell, hovered: &bool, window, cx| {
                        if *hovered || shell.on_split_close.is_some_and(|(on, _)| on == row) {
                            shell.on_split_close = hovered.then(|| (row, window.modifiers().alt));
                            cx.notify();
                        }
                    }))
            })
            .on_click(cx.listener(move |shell, event: &ClickEvent, _, cx| {
                cx.stop_propagation();
                if split && event.modifiers().alt {
                    log!("browser: command separate-split via sidebar");
                    shell.on_split_close = None;
                    return shell.separate_all(row, cx);
                }
                log!("browser: command close-tab via sidebar");
                shell.close_row(row, cx);
            }))
    }

    pub(super) fn row_end_button(
        &self,
        id: impl Into<gpui::ElementId>,
        name: &'static str,
        glyph: SharedString,
        palette: &crate::palette::Palette,
    ) -> gpui::Stateful<gpui::Div> {
        div()
            .id(id)
            .when(self.a11y, |button| button.button_named(name))
            .flex_none()
            .ml(px(4.))
            .mr(px(CLOSE_RIGHT))
            .size(px(CLOSE_SIZE))
            .rounded(px(NAV_RADIUS))
            .hover(|style| style.bg(palette.plate(CLOSE_HOVERED)))
            .flex()
            .items_center()
            .justify_center()
            .child(
                svg()
                    .path(glyph)
                    .flex_none()
                    .size(px(CLOSE_GLYPH))
                    .text_color(palette.text(SECONDARY)),
            )
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
    }

    pub(super) fn alt_on_close(&mut self, alt: bool, cx: &mut Context<Self>) {
        if let Some((_, held)) = self
            .on_split_close
            .as_mut()
            .filter(|(_, held)| *held != alt)
        {
            *held = alt;
            cx.notify();
        }
    }

    fn close_row(&mut self, row: u64, cx: &mut Context<Self>) {
        if self.pinned().contains(&row) {
            self.remove_held = Some(row);
        }
        self.close_tab(row, true, cx);
    }

    fn remove_button(
        &self,
        tabs: PaneList<u64>,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let row = tabs[0];
        let palette = self.palette;
        div()
            .id(("remove", row))
            .when(self.a11y, |button| button.button_named(REMOVE_TIP))
            .flex_none()
            .ml(px(4.))
            .mr(px(CLOSE_RIGHT))
            .size(px(CLOSE_SIZE))
            .rounded(px(NAV_RADIUS))
            .hover(|style| style.bg(palette.plate(CLOSE_HOVERED)))
            .flex()
            .items_center()
            .justify_center()
            .child(
                svg()
                    .path(REMOVE)
                    .size(px(REMOVE_GLYPH))
                    .text_color(palette.text(SECONDARY)),
            )
            .child(self.button_frame(REMOVE_TIP))
            .on_hover(cx.listener(move |shell, hovered: &bool, _, cx| {
                shell.hover_remove(row, *hovered, cx)
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|shell, _, _, cx| {
                    cx.stop_propagation();
                    shell.browser.tooltip(None, cx)
                }),
            )
            .on_click(cx.listener(move |shell, _, _, cx| {
                cx.stop_propagation();
                log!("browser: command remove-tab via sidebar");
                shell.remove_pinned(row, cx);
            }))
    }

    fn hover_remove(&mut self, row: u64, hovered: bool, cx: &mut Context<Self>) {
        let busy = self.dragging().is_some() || self.menu_row.is_some();
        let frame = self.button_frames.borrow().get(REMOVE_TIP).copied();
        let tip = frame.filter(|_| hovered && !busy).map(|frame| {
            (
                Tip::named(REMOVE_TIP.into()),
                Anchor::under(frame, self.viewport),
            )
        });
        self.hover_tip(tip, cx);
        if hovered || self.pointer_row() == Some(Row::Tab(row)) {
            self.hover_card(Row::Tab(row), !hovered, cx);
        }
    }

    fn row_button(
        &self,
        tabs: PaneList<u64>,
        closable: bool,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Stateful<gpui::Div>> {
        match (closable, self.removable(tabs[0])) {
            (true, _) => Some(self.close_button(tabs, cx)),
            (false, true) => Some(self.remove_button(tabs, cx)),
            (false, false) => None,
        }
    }

    fn speaker(&self, tab: u64, cx: &mut Context<Self>) -> Option<gpui::Stateful<gpui::Div>> {
        let page = self.page(tab);
        let icon = speaker_glyph(page.muted);
        let palette = self.palette;
        (page.audible || page.muted).then(|| {
            div()
                .id(("speaker", tab))
                .when(self.a11y, |button| {
                    button.button_named(if page.muted { "Unmute" } else { "Mute" })
                })
                .flex_none()
                .ml(px(SPEAKER_GAP))
                .mr(px(-(SPEAKER_SIZE - SPEAKER_DRAWN) / 2.))
                .size(px(SPEAKER_SIZE))
                .rounded(px(NAV_RADIUS))
                .hover(|style| style.bg(palette.plate(CLOSE_HOVERED)))
                .flex()
                .items_center()
                .justify_center()
                .when(crate::checked() || cfg!(test), |speaker| {
                    let logged = self.speakers_drawn.clone();
                    (speaker.relative()).child(drawn_of("speaker", tab.to_string(), logged))
                })
                .child(self.swaps.glyph(
                    Swapped::Speaker(tab),
                    icon,
                    SPEAKER_DRAWN,
                    palette.text(palette.secondary()).into(),
                    cx,
                ))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(move |shell, _, _, cx| {
                    cx.stop_propagation();
                    log!("browser: command toggle-mute via sidebar");
                    shell.toggle_mute(tab, cx);
                }))
        })
    }

    fn capture_mark(&self, tab: u64) -> Option<Div> {
        let glyph = capture_glyph(&self.page(tab))?;
        Some(
            div()
                .flex_none()
                .mr(px(SPEAKER_GAP))
                .size(px(SPEAKER_SIZE))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    svg()
                        .path(glyph)
                        .size(px(SPEAKER_DRAWN))
                        .text_color(self.palette.text(SECONDARY)),
                ),
        )
    }

    pub(super) fn toggle_mute(&mut self, tab: u64, cx: &mut Context<Self>) {
        if tab != 0 {
            let muted = self.page(tab).muted;
            self.browser.set_muted(tab, !muted, cx);
        }
    }

    pub(super) fn mute_all(&mut self, muted: bool, cx: &mut Context<Self>) {
        let tabs: Vec<u64> = (self.tabs.iter())
            .filter(|(_, tab)| tab.page.muted != muted)
            .map(|(&tab, _)| tab)
            .collect();
        for tab in tabs {
            self.browser.set_muted(tab, muted, cx);
        }
    }

    pub(super) fn tab_icon(&self, tab: u64) -> AnyElement {
        self.tab_icon_in(&self.palette, tab)
    }

    pub(super) fn tab_icon_in(&self, palette: &Palette, tab: u64) -> AnyElement {
        match self.tabs.get(&tab) {
            Some(each) if has_icon(&each.page.icon) => emoji(each.page.icon.clone()),
            Some(each)
                if each.favicon.is_none() && crate::boards::id_in(&each.page.url).is_some() =>
            {
                svg()
                    .path("icons/presentation.svg")
                    .size(px(FAVICON_DRAWN))
                    .text_color(palette.text(SECONDARY))
                    .into_any_element()
            }
            each => favicon(palette, each.and_then(|each| each.favicon.clone())),
        }
    }

    pub(super) fn tab_bitmap_in(&self, palette: &Palette, tab: u64) -> Option<Bitmap> {
        let each = self.tabs.get(&tab)?;
        if has_icon(&each.page.icon) {
            return None;
        }
        Some(Bitmap {
            source: favicon_source(palette, each.favicon.clone())?,
            drawn: FAVICON_DRAWN,
        })
    }

    pub(super) fn show_row(&mut self, tab: u64, cx: &mut Context<Self>) {
        log!("browser: command select via sidebar");
        self.select(tab, cx);
        self.browser.focus_page(cx)
    }

    pub(super) fn press_at_rest(&mut self, event: &MouseDownEvent, cx: &mut Context<Self>) -> bool {
        let busy = self.swipe.is_some() || self.form().is_some() || self.renaming.is_some();
        if busy || self.dragging().is_some() || (self.settle.is_some() && self.drag.is_some()) {
            return false;
        }
        let at = in_sidebar(event.position, self.sidebar_origin.get());
        let width = self.width();
        let rows = self.drawn_list_top()..f32::from(self.viewport.height) - self.list_bottom();
        if !(0. ..width).contains(&at.x) || !rows.contains(&at.y) {
            return false;
        }
        if self.on_fixed_head(at.y) && self.settle.is_none() {
            if event.button == MouseButton::Right {
                self.space_menu(self.space, event.position, cx);
                return true;
            }
            return false;
        }
        let y = self.list_y(at.y);
        if event.button == MouseButton::Left && self.moved_under_rest(y) {
            return true;
        }
        let row_at = |tops: &[(u64, f32)]| {
            tops.iter()
                .find_map(|&(tab, top)| (top..top + ROW_PITCH).contains(&y).then_some(tab))
        };
        let layout: Vec<_> = (self.layout().into_iter())
            .filter_map(|(slot, top)| match slot {
                Slot::Tab(tab) => Some((tab, top)),
                _ => None,
            })
            .collect();
        let tab = row_at(&layout);
        if self.settle.is_none() && row_at(&self.drawn_rows.borrow()) == tab {
            return false;
        }
        let new_tab = (self.layout().into_iter())
            .any(|(slot, top)| matches!(slot, Slot::NewTab) && (top..top + ROW_PITCH).contains(&y));
        if event.button == MouseButton::Right && tab.is_none() && !new_tab {
            let divider = (self.layout().get(&Slot::Divider))
                .is_some_and(|&top| (top..top + TODAY_GAP).contains(&y));
            match (divider, y < NAME_HEIGHT && !self.name_row_hidden()) {
                (true, _) => self.divider_menu(event.position, cx),
                (false, true) => self.space_menu(self.space, event.position, cx),
                (false, false) => self.empty_space_menu(self.space, event.position, cx),
            }
            return true;
        }
        let Some(tab) = tab.filter(|&tab| self.panes(tab).len() == 1) else {
            return false;
        };
        match event.button {
            MouseButton::Right => self.tab_menu(tab, event.position, cx),
            MouseButton::Left if event.click_count == 2 && self.is_folder(tab) => {
                self.rename_folder(tab, cx)
            }
            MouseButton::Left if event.click_count == 2 => self.rename_tab(tab, cx),
            MouseButton::Left if self.little_press_row(tab, event, cx) => {}
            MouseButton::Left if event.modifiers.alt && !self.is_folder(tab) => {
                self.alt_press_list_row(tab, event.position, cx)
            }
            MouseButton::Left if self.choose_by_press(tab, event, cx) => {}
            MouseButton::Left => {
                self.end_hovers(cx);
                if self.is_folder(tab) {
                    self.press_folder(tab, cx);
                } else {
                    self.show_row(tab, cx);
                }
                self.press_row(tab, event.position);
            }
            _ => return false,
        }
        true
    }

    pub(super) fn segment_width(&self, depth: usize, count: usize) -> f32 {
        let plate = self.rows_width() - 2. * PLATE_INSET - depth as f32 * FOLDER_INDENT;
        (plate - (FAVICON_X - PLATE_INSET - SEGMENT_FAVICON_X)) / count as f32
    }

    pub(super) fn segment(
        &self,
        palette: &Palette,
        tab: u64,
        (weight, room): (f32, f32),
        first: bool,
        focused: bool,
        speaker: Option<AnyElement>,
        cx: &App,
    ) -> gpui::Div {
        let page = self.page(tab);
        let icon = div()
            .flex_none()
            .size(px(FAVICON_SIZE))
            .flex()
            .items_center()
            .justify_center()
            .when(page.unloaded, |icon| icon.opacity(SLEEPING_FAVICON))
            .child(self.with_return_mark(
                palette,
                tab,
                FAVICON_SIZE,
                self.tab_bitmap_in(palette, tab),
                || self.tab_icon_in(palette, tab),
                cx,
            ));
        let line = div()
            .absolute()
            .left_0()
            .top(px((PLATE_HEIGHT - SEGMENT_LINE) / 2.))
            .w(px(1.))
            .h(px(SEGMENT_LINE))
            .bg(palette.faint(match palette.tone {
                Tone::Dark => SEGMENT_RULE,
                Tone::Light => LIGHT_SEGMENT_RULE,
            }));
        let title = (weight > 0.).then(|| {
            let title = title(palette, self.title(tab), focused || page.developer_mode)
                .ml(px(SEGMENT_TITLE_GAP));
            let title = match weight < 1. {
                true => title
                    .flex_none()
                    .w(px(room - SEGMENT_TITLE_GAP))
                    .opacity(weight),
                false => title,
            };
            div()
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .items_center()
                .overflow_hidden()
                .child(title)
        });
        div()
            .relative()
            .flex_basis(px(self.folded_width(tab)))
            .flex_grow(weight)
            .min_w_0()
            .h_full()
            .flex()
            .items_center()
            .pl(px(SEGMENT_FAVICON_X))
            .pr(px(SEGMENT_END))
            .when(!first, |segment| segment.child(line))
            .child(icon)
            .children(
                speaker.map(|speaker| div().flex_none().ml(px(SEGMENT_MARK_GAP)).child(speaker)),
            )
            .children(title)
            .children(self.status_dot(tab))
    }

    pub(super) fn still_speaker(&self, palette: &Palette, tab: u64) -> Option<AnyElement> {
        let page = self.page(tab);
        (page.audible || page.muted).then(|| {
            div()
                .size(px(SPEAKER_SIZE))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    svg()
                        .path(speaker_glyph(page.muted))
                        .size(px(SPEAKER_DRAWN))
                        .text_color(palette.text(palette.secondary())),
                )
                .into_any_element()
        })
    }

    fn fold_room(&self, depth: usize, panes: &[u64], dropped: Option<u64>, closes: bool) -> f32 {
        let folded: f32 = panes
            .iter()
            .chain(&dropped)
            .map(|&tab| self.folded_width(tab))
            .sum();
        let close = if closes {
            4. + CLOSE_SIZE + CLOSE_RIGHT
        } else {
            0.
        };
        (self.segment_width(depth, 1) - folded - close).max(0.)
    }

    #[cfg(test)]
    pub(super) fn segment_middle(&self, tab: u64) -> f32 {
        let panes = self.panes(tab);
        let first = panes[0];
        let depth = self.listed_depth(first);
        let closes = self.pointer_row() == Some(Row::Tab(first));
        let room = self.fold_room(depth, &panes, None, closes);
        let mut x = FAVICON_X - SEGMENT_FAVICON_X + depth as f32 * FOLDER_INDENT;
        for (&pane, weight) in panes.iter().zip(self.fold_weights(first, &panes)) {
            let width = self.folded_width(pane) + weight * room;
            if pane == tab {
                return x + width / 2.;
            }
            x += width;
        }
        x
    }

    fn split_segment(
        &self,
        tab: u64,
        fold: (f32, f32),
        first: bool,
        focused: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let speaker = self
            .speaker(tab, cx)
            .map(|speaker| speaker.ml_0().mr_0().into_any_element());
        self.segment(&self.palette, tab, fold, first, focused, speaker, cx)
            .id(("segment", tab))
            .when(self.a11y, |segment| {
                segment
                    .role(Role::Tab)
                    .accessibility_id(Self::tab_access_id(tab))
                    .aria_label(format!("{}, split view", self.tab_label(tab)))
                    .aria_selected(focused)
                    .pressed_by_mouse_down(true, true)
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |shell, event: &MouseDownEvent, _, cx| {
                    if event.click_count == 2 {
                        cx.stop_propagation();
                        return shell.rename_tab(tab, cx);
                    }
                    if (event.modifiers.alt && shell.alt_press_row(tab, cx))
                        || shell.choose_by_press(tab, event, cx)
                    {
                        return cx.stop_propagation();
                    }
                    shell.refold(tab, cx);
                    shell.show_row(tab, cx)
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
    }

    pub(super) fn drawn_for_picker(&self, subject: Subject) -> Option<impl IntoElement + use<>> {
        let pending = Some(Pending::Icon(subject));
        (self.picker_pending.map(|(picker, _)| picker) == pending).then(|| {
            let drawn = self.tab_row_drawn.clone();
            canvas(move |bounds, _, _| drawn.set(Some(bounds)), |_, _, _, _| {})
                .absolute()
                .top_0()
                .left_0()
                .size_full()
        })
    }

    fn split_row(
        &self,
        panes: PaneList<u64>,
        drop: Option<(u64, bool)>,
        ghost: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let first = panes[0];
        let shape = match panes.len() > 1 {
            true => RowShape::Split,
            false => RowShape::Single,
        };
        let row_selected = self.selected_row() == Some(Row::Tab(first));
        let hovered = self.pointer_row() == Some(Row::Tab(first)) && drop.is_none();
        let pinned = self.pinned().contains(&first);
        let closable = panes
            .iter()
            .any(|&tab| !(self.page(tab).unloaded && pinned));
        let renaming = self.renaming.as_ref().filter(|renaming| {
            renaming
                .naming
                .tab()
                .is_some_and(|tab| panes.contains(&tab))
        });
        let (name, icon): (SharedString, SharedString) =
            self.split(first).map_or_else(Default::default, |split| {
                (split.name.clone(), split.icon.clone())
            });
        let named = !name.is_empty() || has_icon(&icon);
        let content = match renaming {
            Some(renaming) => {
                let icon = match renaming.naming {
                    Naming::Split(_) => self.split_icon(&icon, first),
                    naming => self.tab_icon(naming.tab().unwrap_or(first)),
                };
                plate(icon, self.naming_field(renaming, cx))
            }
            None if named => {
                let close = hovered
                    .then(|| self.row_button(panes, closable, cx))
                    .flatten();
                let name = match name.is_empty() {
                    true => panes
                        .iter()
                        .map(|&tab| self.title(tab))
                        .collect::<Vec<_>>()
                        .join(", "),
                    false => name.to_string(),
                };
                self.named_split(first, &panes, name.into(), &icon, close, cx)
            }
            None => {
                let close = hovered
                    .then(|| self.row_button(panes, closable, cx))
                    .flatten();
                let dropped = drop.map(|(tab, _)| tab);
                let depth = self.listed_depth(first);
                let room = self.fold_room(depth, &panes, dropped, close.is_some());
                let weights = match drop {
                    Some(_) => vec![0.; panes.len()],
                    None => self.fold_weights(first, &panes),
                };
                let slot = drop.map(|(_, left)| if left { 0 } else { panes.len() });
                let mut segments: Vec<_> = panes
                    .iter()
                    .zip(weights)
                    .enumerate()
                    .map(|(index, (&tab, weight))| {
                        let focused = row_selected && tab == self.selected;
                        let leads = index == 0 && slot != Some(0);
                        self.split_segment(tab, (weight, room), leads, focused, cx)
                            .into_any_element()
                    })
                    .collect();
                if let Some(((tab, _), slot)) = drop.zip(slot) {
                    segments.insert(slot, self.drop_slot(tab, room, slot == 0, cx));
                }
                split_plate(segments).children(close)
            }
        };
        let renaming = renaming.is_some();
        let bounds = self.drawn_for_picker(Subject::Tab(first));
        let row = self
            .row(Row::Tab(first), content, ghost, shape, cx)
            .children(bounds);
        row.when(!renaming, |row| {
            row.on_mouse_down(
                MouseButton::Left,
                cx.listener(move |shell, event: &MouseDownEvent, _, _| {
                    shell.press_row(first, event.position)
                }),
            )
            .on_mouse_down(
                MouseButton::Middle,
                cx.listener(move |shell, _, _, cx| shell.middle_press(first, closable, cx)),
            )
        })
    }

    fn named_split(
        &self,
        first: u64,
        panes: &[u64],
        name: SharedString,
        icon: &SharedString,
        close: Option<impl IntoElement>,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let row_selected = self.selected_row() == Some(Row::Tab(first));
        let dot = panes.iter().find_map(|&tab| self.status_dot(tab));
        let label = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .items_center()
            .when(close.is_none(), |label| label.pr(px(TITLE_END_INSET)))
            .child(title(&self.palette, name.clone(), row_selected))
            .when(close.is_none(), |label| label.children(dot))
            .children(close);
        let content = div()
            .id(("named-split", first))
            .size_full()
            .when(self.a11y, |content| {
                content
                    .role(Role::Tab)
                    .accessibility_id(Self::tab_access_id(first))
                    .aria_label(format!("{name}, split view"))
                    .aria_selected(row_selected)
                    .pressed_by_mouse_down(true, true)
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |shell, event: &MouseDownEvent, _, cx| {
                    if event.click_count == 2 {
                        cx.stop_propagation();
                        return shell.rename_tab(first, cx);
                    }
                    if shell.choose_by_press(first, event, cx) {
                        return cx.stop_propagation();
                    }
                    shell.show_row(shell.row_tab(first), cx)
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |shell, event: &MouseDownEvent, _, cx| {
                    if shell.dragging().is_none() {
                        shell.tab_menu(shell.row_tab(first), event.position, cx)
                    }
                }),
            )
            .child(plate(self.split_icon(icon, first), label));
        div().size_full().child(content)
    }

    fn split_icon(&self, icon: &SharedString, tab: u64) -> AnyElement {
        if has_icon(icon) {
            return emoji(icon.clone());
        }
        let glyph = if self.stacked(tab) {
            "icons/rows-2.svg"
        } else {
            "icons/columns-2.svg"
        };
        svg()
            .path(glyph)
            .flex_none()
            .size(px(FAVICON_DRAWN))
            .text_color(self.palette.text(SECONDARY))
            .into_any_element()
    }

    fn drop_slot(&self, tab: u64, room: f32, first: bool, cx: &App) -> AnyElement {
        let padding = FAVICON_X - PLATE_INSET - SEGMENT_FAVICON_X;
        let left = if first {
            DROP_SLOT_INSET - padding
        } else {
            DROP_SLOT_INSET
        };
        let fill = div()
            .absolute()
            .top(px(DROP_SLOT_INSET))
            .bottom(px(DROP_SLOT_INSET))
            .left(px(left))
            .right(px(DROP_SLOT_INSET))
            .rounded(px(PLATE_RADIUS - DROP_SLOT_INSET))
            .bg(self.palette.hovered_row());
        let speaker = self.still_speaker(&self.palette, tab);
        let segment = self
            .segment(&self.palette, tab, (1., room), first, false, speaker, cx)
            .opacity(SECONDARY);
        let slot = div()
            .relative()
            .flex_basis(px(self.folded_width(tab)))
            .flex_grow(1.)
            .min_w_0()
            .h_full()
            .flex();
        slot.child(fill).child(segment).into_any_element()
    }

    fn middle_press(&mut self, row: u64, closable: bool, cx: &mut Context<Self>) {
        self.end_hovers(cx);
        if closable && self.dragging().is_none() {
            log!("browser: command close-tab via sidebar");
            self.close_row(row, cx);
        }
    }

    pub(super) fn closable(&self, tab: u64) -> bool {
        !(self.page(tab).unloaded && self.pinned().contains(&tab))
    }

    pub(super) fn removable(&self, row: u64) -> bool {
        self.pinned().contains(&row)
            && !self.is_folder(row)
            && self.remove_held != Some(row)
            && self.panes(row).iter().all(|&tab| self.page(tab).unloaded)
    }

    pub(super) fn close_glyph(&self, row: u64) -> &'static str {
        if self.pinned().contains(&row) {
            UNLOAD
        } else {
            CLOSE
        }
    }

    pub(super) fn host_line(&self, tab: u64) -> Option<SharedString> {
        let kept = self.tabs.get(&tab)?;
        let named = kept.left_pinned_host || kept.page.developer_mode;
        named.then(|| SharedString::from(host(&kept.page.url).to_owned()))
    }

    fn single_row(
        &self,
        tab: u64,
        ghost: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let page = self.page(tab);
        let closable = self.closable(tab);
        let hovered = self.pointer_row() == Some(Row::Tab(tab));
        let away = page.away_from_pinned_url;
        let back = away && self.pointer_favicon() == Some(tab);
        let label = if back {
            "Back to Pinned URL".into()
        } else {
            self.title(tab)
        };
        let open = Some(Row::Tab(tab)) == self.selected_row();
        let bright = open || page.developer_mode;
        let palette = self.palette;
        let item = self.live_item_of(tab).filter(|_| !back).cloned();
        let label = item.as_ref().map_or(label, |item| item.title.clone());
        let title = title(&palette, label, bright)
            .when(open, |title| title.font_weight(FontWeight::MEDIUM))
            .children(noted(move || format!("title {tab}")));
        let host = item
            .as_ref()
            .map(|item| item.place())
            .or_else(|| self.host_line(tab));
        let title = match host {
            Some(host) => with_host(&palette, title, host),
            None => title,
        };
        let button = hovered
            .then(|| self.row_button(PaneList::one(tab), closable, cx))
            .flatten();
        let renaming = self
            .renaming
            .as_ref()
            .filter(|renaming| renaming.naming.tab() == Some(tab));
        let trouble = self.trouble_mark(tab);
        let waiting = self.waiting_mark(tab);
        let speaker = match trouble {
            Some(_) => None,
            None => self.speaker(tab, cx),
        };
        let label = match renaming {
            Some(renaming) => self.naming_field(renaming, cx),
            None => div()
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .items_center()
                .when(button.is_none(), |label| label.pr(px(TITLE_END_INSET)))
                .children(match trouble.or(waiting) {
                    Some(mark) => Some(mark.into_any_element()),
                    None => self.capture_mark(tab).map(IntoElement::into_any_element),
                })
                .child(title)
                .children(speaker)
                .children(button)
                .when(!hovered, |label| label.children(self.status_dot(tab))),
        };
        let renaming = renaming.is_some();
        let icon = match (back, &item) {
            (true, _) => svg()
                .path("icons/arrow-left.svg")
                .size(px(FAVICON_DRAWN))
                .text_color(palette.glyph(NAV))
                .into_any_element(),
            (false, Some(item)) => svg()
                .path(item.state.glyph())
                .size(px(FAVICON_DRAWN))
                .text_color(palette.text(SECONDARY))
                .into_any_element(),
            (false, None) => {
                let bitmap = self.tab_bitmap_in(&palette, tab);
                self.with_return_mark(
                    &palette,
                    tab,
                    FAVICON_SIZE,
                    bitmap,
                    || self.tab_icon_in(&palette, tab),
                    cx,
                )
            }
        };
        let icon = div()
            .id(("favicon", tab))
            .children(noted(move || format!("favicon {tab}")))
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .when(page.unloaded && !back, |icon| {
                icon.opacity(SLEEPING_FAVICON)
            })
            .on_hover(cx.listener(move |shell, hovered: &bool, _, cx| {
                let was = shell.hovered_favicon;
                if *hovered {
                    shell.hovered_favicon = Some(tab);
                } else if was == Some(tab) {
                    shell.hovered_favicon = None;
                }
                let shown = shell.hovered_favicon;
                let leads_back =
                    |tab: Option<u64>| tab.is_some_and(|tab| shell.page(tab).away_from_pinned_url);
                if shown != was && (leads_back(was) || leads_back(shown)) {
                    cx.notify();
                }
            }))
            .when(away, |icon| {
                icon.on_click(cx.listener(move |shell, event: &ClickEvent, _, cx| {
                    if shell.dragged {
                        return;
                    }
                    if event.modifiers().secondary(cx) {
                        log!("browser: command back-to-pinned-url-keeping-page via sidebar");
                        shell.browser.duplicate(tab, cx);
                        return shell.back_to_pinned_url(vec![tab], cx);
                    }
                    log!("browser: command back-to-pinned-url via sidebar");
                    shell.back_to_pinned_url(vec![tab], cx);
                    shell.show_row(tab, cx)
                }))
            })
            .child(icon);
        let bounds = self.drawn_for_picker(Subject::Tab(tab));
        let plate = plate(icon.into_any_element(), label).child(self.framed(tab, 0.));
        let row = self.row(Row::Tab(tab), plate, ghost, RowShape::Single, cx);
        row.children(bounds).when(!renaming, |row| {
            row.on_mouse_down(
                MouseButton::Left,
                cx.listener(move |shell, event: &MouseDownEvent, _, cx| {
                    shell
                        .browser
                        .hover_card(crate::hover_card::Hover::Close, cx);
                    if event.click_count == 2 {
                        return shell.rename_tab(tab, cx);
                    }
                    if shell.little_press_row(tab, event, cx) {
                        return;
                    }
                    if event.modifiers.alt {
                        return shell.alt_press_list_row(tab, event.position, cx);
                    }
                    if shell.choose_by_press(tab, event, cx) {
                        return;
                    }
                    if !back {
                        shell.show_row(tab, cx);
                    }
                    shell.press_row(tab, event.position)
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
            .on_mouse_down(
                MouseButton::Middle,
                cx.listener(move |shell, _, _, cx| shell.middle_press(tab, closable, cx)),
            )
        })
    }

    pub(super) fn name_row(&self, cx: &mut Context<Self>) -> AnyElement {
        if !self.name_row_hidden() {
            return self.shown_name_row(cx).into_any_element();
        }
        let drawn = self.name_row_drawn.clone();
        let bounds = canvas(move |bounds, _, _| drawn.set(Some(bounds)), |_, _, _, _| {});
        let head = div().flex_none().h(px(self.list_head()));
        head.child(bounds.absolute().top_0().left_0().size_full())
            .into_any_element()
    }

    fn shown_name_row(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let space = self.space;
        let icon = (self.shown_space()).and_then(|each| space_icon(&self.palette, &each.icon));
        let placeholder = self.holds_icon_place().then(icon_placeholder);
        let room = icon.is_some() || placeholder.is_some();
        let renaming = (self.renaming.as_ref())
            .filter(|renaming| renaming.naming == Naming::Space(space) && !renaming.in_library)
            .map(|renaming| renaming.name.clone());
        let lit = renaming.is_some()
            || self.dragging().is_none() && self.name_hovered
            || self.name_menu && self.menu_open;
        let shown = renaming.is_none() && (lit || self.a11y);
        let in_slot = icon.is_some();
        let caret = self.pinned_caret(in_slot, shown);
        let shut = self
            .shown_space()
            .is_some_and(|space| space.folders.pinned_shut);
        let icon = icon.filter(|_| caret.is_none() || !in_slot || !(shut || shown));
        let icon_plate = (icon.is_some() && !self.pinned_folds()).then(|| {
            div()
                .id("space-icon")
                .absolute()
                .left(px(FAVICON_X + FAVICON_SIZE / 2. - SPACE_ICON_PLATE / 2.))
                .top(px((NAME_HEIGHT - SPACE_ICON_PLATE) / 2.))
                .size(px(SPACE_ICON_PLATE))
                .rounded(px(NAV_RADIUS))
                .hover(|style| style.bg(self.palette.plate(NAV_HOVERED)))
                .when(self.a11y, |plate| {
                    plate
                        .button_named("Change Icon")
                        .pressed_by_mouse_down(true, false)
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |shell, _: &MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        if !icon_picker::is_open(cx) {
                            shell.change_space_icon(space, cx);
                        }
                    }),
                )
        });
        let drawn = self.name_row_drawn.clone();
        let bounds = canvas(move |bounds, _, _| drawn.set(Some(bounds)), |_, _, _, _| {})
            .absolute()
            .top_0()
            .left_0()
            .size_full();
        let fill = lit.then(|| {
            div()
                .absolute()
                .left(px(PLATE_INSET))
                .right(px(PLATE_INSET))
                .top(px((NAME_HEIGHT - PLATE_HEIGHT) / 2.))
                .h(px(PLATE_HEIGHT))
                .rounded(px(PLATE_RADIUS))
                .bg(self.palette.hovered_row())
        });
        let name = self
            .shown_space()
            .map(|space| space.name.clone())
            .unwrap_or_default();
        let label: SharedString = match self.name_row_profile(&name) {
            Some(profile) => format!("{name}, {profile}").into(),
            None => name.clone(),
        };
        let row = name_box(&self.palette, room, self.blank)
            .id("space-name")
            .when(self.a11y, |row| {
                row.role(Role::Heading)
                    .accessibility_id("space-name")
                    .aria_label(label)
                    .aria_level(2)
                    .pressed_by_mouse_down(false, true)
            })
            .block_mouse_except_scroll()
            .on_hover(cx.listener(|shell, hovered: &bool, _, cx| {
                if shell.name_hovered != *hovered {
                    shell.name_hovered = *hovered;
                    log!(
                        "browser: space name {}",
                        if *hovered { "hovered" } else { "left" }
                    );
                    cx.notify();
                }
            }))
            .child(bounds)
            .children(fill)
            .children(icon_plate)
            .children(icon)
            .children(placeholder);
        let (caret_in_slot, caret_after) = match in_slot {
            true => (caret, None),
            false => (None, caret),
        };
        let end = PLATE_INSET + SPACE_MORE_INSET;
        if let Some(field) = renaming {
            let done = div()
                .id("space-done")
                .absolute()
                .right(px(end))
                .top(px((NAME_HEIGHT - SPACE_DONE_HEIGHT) / 2.))
                .w(px(SPACE_DONE_WIDTH))
                .h(px(SPACE_DONE_HEIGHT))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(NAV_RADIUS))
                .bg(self.palette.plate(CLOSE_HOVERED))
                .text_size(px(crate::tokens::text::SMALL))
                .font_weight(FontWeight::MEDIUM)
                .text_color(self.palette.text(SECONDARY))
                .child("Done")
                .when(self.a11y, |done| {
                    done.button_named("Done").pressed_by_mouse_down(true, false)
                })
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|shell, _: &MouseDownEvent, window, cx| {
                        cx.stop_propagation();
                        log!("browser: space name done");
                        shell.keep_name(window, cx);
                    }),
                );
            return row
                .key_context("Naming")
                .on_action(
                    cx.listener(|shell, _: &KeepName, window, cx| shell.return_name(window, cx)),
                )
                .on_action(
                    cx.listener(|shell, _: &CancelName, window, cx| shell.escape_name(window, cx)),
                )
                .text_color(self.palette.text(FORM_TEXT))
                .pr(px(end + SPACE_DONE_WIDTH + 4.))
                .children(caret_in_slot)
                .child(field)
                .child(done);
        }
        let more = div()
            .id("space-edit")
            .absolute()
            .right(px(end))
            .top(px((NAME_HEIGHT - SPACE_MORE) / 2.))
            .size(px(SPACE_MORE))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(NAV_RADIUS))
            .opacity(if shown { 1. } else { 0. })
            .hover(|style| style.bg(self.palette.plate(CLOSE_HOVERED)))
            .when(self.a11y, |edit| {
                edit.button_named("Edit Space")
                    .pressed_by_mouse_down(true, false)
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |shell, event: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    shell.name_row_menu(space, event.position, cx)
                }),
            )
            .child(
                svg()
                    .path("icons/ellipsis.svg")
                    .size(px(URL_BUTTON_GLYPH))
                    .text_color(self.palette.text(SECONDARY)),
            );
        row.on_mouse_down(
            MouseButton::Left,
            cx.listener(move |shell, _: &MouseDownEvent, _, cx| {
                if !shell.pinned_folds() {
                    return;
                }
                cx.stop_propagation();
                let shut = shell
                    .shown_space()
                    .is_some_and(|space| space.folders.pinned_shut);
                let command = if shut {
                    Command::ExpandPinned
                } else {
                    Command::CollapsePinned
                };
                shell.run(command, "sidebar", cx);
            }),
        )
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |shell, event: &MouseDownEvent, _, cx| {
                shell.name_row_menu(space, event.position, cx)
            }),
        )
        .when(shown, |row| row.pr(px(end + SPACE_MORE + 4.)))
        .children(caret_in_slot)
        .child(self.name_and_profile(name))
        .children(caret_after)
        .child(more)
    }

    fn name_and_profile(&self, name: SharedString) -> Div {
        let profile = self.name_row_profile(&name);
        div()
            .flex()
            .min_w_0()
            .child(div().flex_shrink_0().max_w_full().truncate().child(name))
            .children(profile.map(|profile| {
                div()
                    .ml(px(SPACE_PROFILE_GAP))
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::NORMAL)
                    .text_color(self.palette.gray(SECONDARY))
                    .child(profile)
            }))
    }

    fn name_row_profile(&self, name: &str) -> Option<SharedString> {
        (self.shown_space())
            .filter(|_| self.profiles.len() > 1 && !self.private)
            .and_then(|space| self.profiles.iter().find(|(id, _)| *id == space.profile))
            .map(|(_, profile)| profile.clone())
            .filter(|profile| profile != name)
    }

    fn name_row_menu(&mut self, space: u64, position: Point<Pixels>, cx: &mut Context<Self>) {
        self.space_menu(space, position, cx);
        self.name_menu = self.menu_open;
        cx.notify();
    }

    pub(super) fn lone_unnamed(&self) -> bool {
        let unnamed = |space: &Space| !has_glyph(&space.icon) && given_name(&space.name);
        !self.private && self.spaces.len() == 1 && self.shown_space().is_some_and(unnamed)
    }

    pub(super) fn name_row_hidden(&self) -> bool {
        let space = self.space;
        let naming = (self.renaming.as_ref())
            .is_some_and(|naming| naming.naming == Naming::Space(space) && !naming.in_library);
        let asked = Some(Pending::Icon(Subject::Space(space)));
        let picking =
            self.picker_pending.map(|(picker, _)| picker) == asked || self.holds_icon_place();
        !self.lone_header && self.lone_unnamed() && !naming && !picking
    }

    pub(super) fn list_head(&self) -> f32 {
        match self.name_row_hidden() {
            false => NAME_HEIGHT,
            true => BLOCK_GAP,
        }
    }

    pub(super) fn keep_lone_header(&mut self, kept: bool, cx: &mut Context<Self>) {
        log!(
            "browser: space header {}",
            if kept { "kept" } else { "hidden" }
        );
        cx.set_global(LoneSpaceHeader(kept));
        self.lone_header = kept;
        self.browser.keep_lone_header(kept, cx);
        self.outline_changed = true;
        cx.refresh_windows();
    }

    pub(super) fn today_gap(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        div()
            .flex_none()
            .h(px(TODAY_GAP))
            .top(px(self.slide(Slot::Divider)))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|shell, event: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    if shell.drag.is_none() && shell.renaming.is_none() {
                        shell.divider_menu(event.position, cx);
                    }
                }),
            )
    }

    fn clear_button(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let color = if self.clear_hovered {
            CLEAR_HOVERED
        } else {
            self.palette.tertiary()
        };
        let shown = self.clear_opacity(cx);
        #[cfg(test)]
        super::broom::CLEAR_DRAWN.set(Some(shown));
        clear_label(&self.palette, color)
            .opacity(shown)
            .id("clear")
            .when(self.a11y, |clear| {
                clear.accessibility_id("clear").button_named("Clear Today")
            })
            .child(self.button_frame(Command::Clear.name()))
            .block_mouse_except_scroll()
            .on_hover(cx.listener(|shell, hovered: &bool, _, cx| shell.hover_clear(*hovered, cx)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|shell, _, _, cx| {
                    cx.stop_propagation();
                    shell.browser.tooltip(None, cx)
                }),
            )
            .on_click(cx.listener(|shell, _, _, cx| {
                cx.stop_propagation();
                shell.run(Command::Clear, "sidebar", cx)
            }))
    }

    fn hover_clear(&mut self, hovered: bool, cx: &mut Context<Self>) {
        self.clear_hovered = hovered;
        log!("browser: clear hovered {}", hovered as u8);
        let busy = self.dragging().is_some() || self.menu_row.is_some();
        let frame = self
            .button_frames
            .borrow()
            .get(Command::Clear.name())
            .copied();
        let tip = frame.filter(|_| hovered && !busy).map(|frame| {
            (
                Tip::named(CLEAR_TIP.into()),
                Anchor::under(frame, self.viewport),
            )
        });
        self.hover_tip(tip, cx);
        cx.notify();
    }

    pub(super) fn clears_last(&self) -> bool {
        self.shown_space()
            .is_some_and(|space| space.clears_last(self.selected))
    }

    pub(super) fn new_tab_row(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (plus, label) = new_tab_label(&self.palette);
        let line = (self.shown_space().is_some_and(Space::has_today)).then(|| {
            let broom = self.browser.broom();
            let clear = match broom {
                Some(Broom::Failed) => self.sort_failed(cx).into_any_element(),
                _ => self.clear_button(cx).into_any_element(),
            };
            let broom = broom.and_then(|state| {
                let shown = self.broom_shown(state, cx);
                (shown > 0.).then_some((state, shown))
            });
            #[cfg(test)]
            super::broom::DRAWN.set((super::broom::DRAWN.get().0 + 1, broom));
            let broom = broom.map(|(state, shown)| self.broom_button(state, shown, cx));
            today_line(&self.palette, self.hairline(), broom, clear).on_mouse_down(
                MouseButton::Right,
                cx.listener(|shell, event: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    if shell.drag.is_none() && shell.renaming.is_none() {
                        shell.divider_menu(event.position, cx);
                    }
                }),
            )
        });
        self.row(
            Row::NewTab,
            plate(plus, label).children(line),
            false,
            RowShape::Single,
            cx,
        )
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|shell, _, _, cx| shell.pressed_bar_target(cx)),
        )
        .on_click(cx.listener(|shell, event: &ClickEvent, _, cx| {
            let command = if event.modifiers().alt {
                Command::AddSplit
            } else {
                Command::NewTab
            };
            shell.clicked_bar_target(command, "sidebar", cx)
        }))
    }
}

pub(super) fn speaker_glyph(muted: bool) -> &'static str {
    if muted {
        "icons/volume-x.svg"
    } else {
        "icons/volume-2.svg"
    }
}

const LOADING_FRAME: Duration = Duration::from_millis(30);
const LOADING_GAP: Duration = Duration::from_millis(200);

#[derive(Clone, Copy, PartialEq)]
enum RowShape {
    Single,
    Folder,
    Split,
}

#[derive(Default)]
pub(super) struct Breath {
    since: Cell<Option<Instant>>,
    last: Cell<Option<Instant>>,
    drawn: Cell<bool>,
    breathing: Cell<bool>,
    pending: Cell<bool>,
    still: Cell<bool>,
}

impl Breath {
    pub(super) fn strength(&self, now: Instant) -> f32 {
        self.breathing.set(true);
        let phase = self.through(BREATH, now);
        match self.still.get() {
            true => breath_strength((phase + 0.5).fract()),
            false => breath_strength(phase),
        }
    }

    pub(super) fn turned(&self, turn: Duration, now: Instant) -> f32 {
        let turned = self.through(turn, now);
        if self.still.get() { 0. } else { turned }
    }

    fn through(&self, period: Duration, now: Instant) -> f32 {
        self.drawn.set(true);
        if self
            .last
            .replace(Some(now))
            .is_none_or(|last| now.duration_since(last) > LOADING_GAP)
        {
            self.since.set(Some(now));
        }
        let since = self.since.get().unwrap_or(now);
        (now.duration_since(since).as_secs_f32() / period.as_secs_f32()).fract()
    }

    pub(super) fn keep(&self) {
        self.drawn.set(true);
    }

    #[cfg(test)]
    pub(super) fn pending(&self) -> bool {
        self.pending.get()
    }

    pub(super) fn arm(&self, cx: &mut Context<Shell>) {
        self.still.set(crate::motion::still(cx));
        let (drawn, breathing) = (self.drawn.take(), self.breathing.take());
        let moves = if self.still.get() { breathing } else { drawn };
        if !moves || self.pending.replace(true) {
            return;
        }
        cx.spawn(async move |shell, cx| {
            cx.background_executor().timer(LOADING_FRAME).await;
            shell
                .update(cx, |shell, cx| {
                    shell.breath.pending.set(false);
                    cx.notify();
                })
                .ok();
        })
        .detach();
    }
}

pub(super) fn breath_strength(phase: f32) -> f32 {
    BREATH_LOW + (1. - BREATH_LOW) * (1. - (std::f32::consts::TAU * phase).cos()) / 2.
}

impl Shell {
    fn status_dot(&self, tab: u64) -> Option<impl IntoElement + use<>> {
        if !self.page(tab).loading {
            return None;
        }
        let dot = div()
            .size(px(STATUS_DOT))
            .rounded_full()
            .bg(self.palette.text(STATUS_LOADING));
        let strength = self.breath.strength(self.clock.now());
        Some(
            div()
                .flex_none()
                .ml(px(4.))
                .size(px(LOADING_SIZE))
                .flex()
                .items_center()
                .justify_center()
                .child(dot.opacity(strength)),
        )
    }
}

pub(super) fn emoji(icon: SharedString) -> AnyElement {
    div()
        .text_size(px(EMOJI_SIZE))
        .line_height(px(FAVICON_SIZE))
        .child(icon)
        .into_any_element()
}

pub(super) fn capture_glyph(page: &Page) -> Option<&'static str> {
    if page.sharing || page.shared {
        Some("icons/screen-share.svg")
    } else if page.camera {
        Some("icons/video.svg")
    } else if page.microphone {
        Some("icons/mic.svg")
    } else {
        None
    }
}

pub(super) fn with_host(palette: &Palette, title: gpui::Div, host: SharedString) -> gpui::Div {
    let host = div()
        .truncate()
        .text_size(px(text::SMALL))
        .line_height(px(HOST_LINE))
        .text_color(palette.gray(SECONDARY))
        .child(host);
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .justify_center()
        .child(title.flex_none().line_height(px(HOST_TITLE_LINE)))
        .child(host)
}

#[cfg(test)]
mod tests {
    use std::{
        collections::HashMap,
        rc::Rc,
        time::{Duration, Instant},
    };

    use gpui::{
        Entity, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, TestAppContext,
        VisualTestContext,
        accesskit::{Action, Role},
        point, px,
    };

    use super::{
        super::{
            CLOSE_RIGHT, CLOSE_SIZE, FAVICON_SIZE, FAVICON_X, Folders, NAME_HEIGHT, PINNED_TURN,
            PLATE_INSET, PRESS_SCALE, PRESS_TIME, Page, ROW_HEIGHT, ROW_PITCH, Row,
            SELECTED_UNHOVER, SPACE_ICON_PLATE, SPACE_MORE, SPACE_MORE_INSET, Shell, Slot,
            commands::{Command, bind_keys},
            drag::detents::shell_with,
            recorder::Recorder,
        },
        BREATH, BREATH_LOW, Breath, CLOSE, LOADING_FRAME, LOADING_GAP, Pending, Subject,
        breath_strength,
    };
    use crate::icon_picker::{self, Picked, Recents};

    #[test]
    fn the_loading_dots_breathe_together() {
        let now = Instant::now();
        let breath = Breath::default();
        assert!((breath.strength(now) - BREATH_LOW).abs() < 0.01);
        assert!((breath_strength(0.25) - (1. + BREATH_LOW) / 2.).abs() < 0.001);
        assert!((breath_strength(1.) - BREATH_LOW).abs() < 0.001);
        breath.since.set(Some(now - BREATH / 2));
        let (first, second) = (breath.strength(now), breath.strength(now));
        assert!(first > 0.99, "half a breath in, {first}");
        assert_eq!(second, first);

        breath
            .last
            .set(Some(now - LOADING_GAP - Duration::from_millis(1)));
        assert!(
            breath.strength(now) < BREATH_LOW + 0.01,
            "undrawn for a while, it starts over"
        );
    }

    #[test]
    fn under_reduce_motion_a_loading_dot_pulses_in_opacity_once_a_loop() {
        let now = Instant::now();
        let breath = Breath::default();
        breath.still.set(true);
        assert!(
            (breath.strength(now) - 1.).abs() < 0.001,
            "it starts at full"
        );
        let at = |ms: u64| {
            breath.since.set(Some(now - Duration::from_millis(ms)));
            breath.strength(now)
        };
        assert!((at(350) - (1. + BREATH_LOW) / 2.).abs() < 0.001);
        assert!((at(700) - BREATH_LOW).abs() < 0.001, "half a loop in");
        assert!((at(1050) - (1. + BREATH_LOW) / 2.).abs() < 0.001);
        assert!((at(1399) - 1.).abs() < 0.001, "a loop in");
        assert!(
            (at(2100) - BREATH_LOW).abs() < 0.001,
            "a loop and a half in"
        );
        assert_eq!(breath.turned(BREATH, now), 0., "a ring turns");
    }

    #[gpui::test]
    fn under_reduce_motion_a_loading_dot_wakes_only_while_it_shows(cx: &mut TestAppContext) {
        let host = Rc::new(Recorder::default());
        let browser = host.clone();
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
        cx.update(|_, cx| cx.set_reduce_motion(true));
        let page = |loading| Page {
            url: "https://example.com/".into(),
            loading,
            ..Page::default()
        };
        shell.update(cx, |shell, cx| {
            let space = (1, "Work".into(), None, 0, "".into(), "".into(), "".into());
            shell.set_spaces(vec![space], cx);
            shell.set_space(1, cx);
            shell.set_tabs(1, Vec::new(), vec![7], Vec::new(), Folders::default(), cx);
            shell.set_page(7, page(true), cx);
        });
        cx.run_until_parked();
        let pending =
            |cx: &mut VisualTestContext| shell.read_with(cx, |shell, _| shell.breath.pending());
        for frame in 0..(BREATH.as_millis() / LOADING_FRAME.as_millis()) {
            assert!(pending(cx), "frame {frame} asked for no next");
            cx.executor().advance_clock(LOADING_FRAME);
            cx.run_until_parked();
        }
        shell.update(cx, |shell, cx| shell.set_page(7, page(false), cx));
        cx.run_until_parked();
        cx.executor().advance_clock(LOADING_FRAME);
        cx.run_until_parked();
        assert!(!pending(cx), "a timer is out with no dot");
    }

    #[gpui::test]
    fn only_the_selected_rows_hover_eases_away(cx: &mut TestAppContext) {
        let (shell, _) = shell_with(cx, &[], &[1, 2], Folders::default());
        let fill = |shell: &Entity<Shell>, cx: &mut TestAppContext, tab| {
            shell.update(cx, |shell, _| shell.hover_fill(Row::Tab(tab)))
        };
        shell.update(cx, |shell, cx| shell.set_selected(1, cx));
        shell.update(cx, |shell, cx| shell.hover(Row::Tab(2), true, cx));
        assert_eq!(fill(&shell, cx, 2), Some(1.));
        shell.update(cx, |shell, cx| shell.hover(Row::Tab(2), false, cx));
        assert_eq!(fill(&shell, cx, 2), None);

        shell.update(cx, |shell, cx| shell.hover(Row::Tab(1), true, cx));
        assert_eq!(fill(&shell, cx, 1), Some(1.));
        shell.update(cx, |shell, cx| shell.hover(Row::Tab(1), false, cx));
        let easing = fill(&shell, cx, 1).unwrap_or(0.);
        assert!(
            easing > 0.9,
            "just left, the selected row's fill is {easing}"
        );
        shell.update(cx, |shell, _| {
            for (_, start) in &mut shell.unhovered {
                *start -= Duration::from_secs_f32(SELECTED_UNHOVER);
            }
        });
        assert_eq!(fill(&shell, cx, 1), Some(0.));
    }

    #[gpui::test]
    fn the_space_icon_opens_the_picker_from_its_plate(cx: &mut TestAppContext) {
        let host = Rc::new(Recorder::default());
        let browser = host.clone();
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
        shell.update(cx, |shell, cx| {
            let space = (
                1,
                "Space".into(),
                None,
                1,
                "glyph:star".into(),
                "".into(),
                "".into(),
            );
            shell.set_spaces(vec![space], cx);
            shell.set_space(1, cx);
        });
        cx.run_until_parked();
        let row = shell
            .read_with(cx, |shell, _| shell.name_row_drawn.get())
            .expect("a name row");
        let middle = point(
            row.left() + px(FAVICON_X + FAVICON_SIZE / 2.),
            row.center().y,
        );
        let press = |cx: &mut VisualTestContext, at| {
            cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
            let asked = shell.update(cx, |shell, _| shell.picker_pending.take().is_some());
            cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
            cx.run_until_parked();
            asked
        };
        let edge = SPACE_ICON_PLATE / 2. - 1.5;
        assert!(
            press(cx, middle + point(px(edge), px(0.))),
            "on the plate, past the glyph"
        );
        let above = (SPACE_ICON_PLATE / 2. + NAME_HEIGHT / 2.) / 2.;
        assert!(
            !press(cx, middle - point(px(0.), px(above))),
            "above the plate"
        );
    }

    #[gpui::test]
    fn the_name_rows_edit_button_shows_the_spaces_menu(cx: &mut TestAppContext) {
        for (pinned, a11y) in [(&[][..], false), (&[5][..], false), (&[5][..], true)] {
            let host = Rc::new(Recorder::default());
            let browser = host.clone();
            let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
            if a11y {
                cx.simulate_a11y_activation();
            }
            shell.update(cx, |shell, cx| {
                let space = (1, "Space".into(), None, 1, "".into(), "".into(), "".into());
                shell.set_spaces(vec![space], cx);
                shell.set_space(1, cx);
                shell.set_tabs(
                    1,
                    pinned.to_vec(),
                    vec![2],
                    Vec::new(),
                    Folders::default(),
                    cx,
                );
                shell.set_selected(2, cx);
            });
            cx.run_until_parked();
            let row = shell
                .read_with(cx, |shell, _| shell.name_row_drawn.get())
                .expect("a row");
            let at = point(row.right() - px(MORE_END), row.center().y);
            cx.simulate_mouse_move(at, None, Modifiers::none());
            cx.run_until_parked();
            host.menus.take();
            host.take();
            cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
            cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
            cx.run_until_parked();
            let menus = host.menus.take();
            let titles: Vec<_> = (menus.last().into_iter().flatten())
                .filter(|(_, on)| *on)
                .map(|(title, _)| title.as_str())
                .collect();
            assert_eq!(
                titles.first().copied(),
                Some("Change Space Icon…"),
                "pinned {pinned:?}, a11y {a11y}"
            );
            assert_eq!(
                host.menu_at.get(),
                Some(at),
                "pinned {pinned:?}, a11y {a11y}"
            );
            let calls = host.take();
            assert!(
                !calls.iter().any(|call| call.starts_with("pinned open")),
                "{calls:?}"
            );
        }
    }

    #[gpui::test]
    fn the_click_that_activates_the_window_reaches_the_edit_button_as_a_row(
        cx: &mut TestAppContext,
    ) {
        let (shell, cx, host) = window(cx, vec![2, 3], vec![4], 4);
        let first_click = |cx: &mut VisualTestContext, position| {
            cx.simulate_mouse_move(position, None, Modifiers::none());
            cx.deactivate_window();
            let (button, modifiers) = (MouseButton::Left, Modifiers::none());
            cx.simulate_event(MouseDownEvent {
                position,
                button,
                modifiers,
                click_count: 1,
                first_mouse: true,
            });
            cx.simulate_event(MouseUpEvent {
                position,
                button,
                modifiers,
                click_count: 1,
            });
            cx.run_until_parked();
        };
        let (x, y) = close_button(&shell, cx, 2);
        host.take();
        first_click(cx, point(px(x - 100.), px(y)));
        assert!(
            host.take().contains(&"select 2".into()),
            "the first click on a row"
        );

        let row = shell
            .read_with(cx, |shell, _| shell.name_row_drawn.get())
            .expect("a name row");
        let at = point(row.right() - px(MORE_END), row.center().y);
        host.menus.take();
        first_click(cx, at);
        let menus = host.menus.take();
        let first = menus
            .last()
            .and_then(|menu| menu.first())
            .map(|(title, _)| title.clone());
        assert_eq!(
            first.as_deref(),
            Some("Change Space Icon…"),
            "the first click on the …"
        );
    }

    const MORE_END: f32 = PLATE_INSET + SPACE_MORE_INSET + SPACE_MORE / 2.;

    fn header_shell(
        cx: &mut TestAppContext,
    ) -> (Entity<Shell>, &mut VisualTestContext, Rc<Recorder>) {
        let host = Rc::new(Recorder::default());
        let browser = host.clone();
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
        shell.update(cx, |shell, cx| {
            let space = (
                1,
                "Space".into(),
                None,
                1,
                "glyph:star".into(),
                "".into(),
                "".into(),
            );
            shell.set_spaces(vec![space], cx);
            shell.set_space(1, cx);
            shell.set_tabs(1, vec![5, 6], vec![2], Vec::new(), Folders::default(), cx);
            shell.set_selected(2, cx);
        });
        cx.run_until_parked();
        (shell, cx, host)
    }

    #[gpui::test]
    fn a_press_on_the_name_row_folds_the_pinned_rows(cx: &mut TestAppContext) {
        let (shell, cx, host) = header_shell(cx);
        let row = shell
            .read_with(cx, |shell, _| shell.name_row_drawn.get())
            .expect("a name row");
        let slot = point(
            row.left() + px(FAVICON_X + FAVICON_SIZE / 2.),
            row.center().y,
        );
        let name = point(row.left() + px(80.), row.center().y);
        for (at, open) in [(slot, false), (name, true)] {
            cx.simulate_mouse_move(at, None, Modifiers::none());
            host.take();
            cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
            cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
            cx.run_until_parked();
            assert!(
                host.take().contains(&format!("pinned open 1 {open}")),
                "at {at:?}"
            );
            shell.update(cx, |shell, cx| {
                shell.set_tabs(1, vec![5, 6], vec![2], Vec::new(), folded(!open), cx)
            });
            cx.run_until_parked();
            let turning = |cx: &mut VisualTestContext| {
                shell.read_with(cx, |shell, _| {
                    shell.pinned_turn.map(|start| shell.since(start))
                })
            };
            assert!(turning(cx).is_some_and(|t| t < PINNED_TURN), "at {at:?}");
            cx.executor()
                .advance_clock(Duration::from_secs_f32(PINNED_TURN));
            shell.update(cx, |_, cx| cx.notify());
            cx.run_until_parked();
            assert_eq!(turning(cx), None, "at {at:?}");
        }
        assert!(
            shell.read_with(cx, |shell, _| shell.renaming.is_none()),
            "a press renamed"
        );
    }

    fn folded(shut: bool) -> Folders {
        Folders {
            pinned_shut: shut,
            ..Folders::default()
        }
    }

    #[gpui::test]
    fn the_name_row_lights_under_the_pointer_and_keeps_it_for_its_menu(cx: &mut TestAppContext) {
        let (shell, cx, host) = header_shell(cx);
        let row = shell
            .read_with(cx, |shell, _| shell.name_row_drawn.get())
            .expect("a name row");
        let lit = |cx: &mut VisualTestContext| {
            shell.read_with(cx, |shell, _| {
                shell.name_hovered || shell.name_menu && shell.menu_open
            })
        };
        assert!(!lit(cx), "lit before the pointer came");
        let more = point(row.right() - px(MORE_END), row.center().y);
        cx.simulate_mouse_move(more, None, Modifiers::none());
        cx.run_until_parked();
        assert!(lit(cx), "the pointer over the row didn't light it");
        cx.simulate_mouse_down(more, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_up(more, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        cx.simulate_mouse_move(point(px(600.), px(400.)), None, Modifiers::none());
        cx.run_until_parked();
        assert!(lit(cx), "the row went dark under its menu");
        let top: Vec<String> = (host.entries.borrow().iter())
            .filter(|entry| entry.parent.is_none())
            .map(|entry| {
                if entry.title.is_empty() {
                    "—".into()
                } else {
                    entry.title.to_string()
                }
            })
            .collect();
        let order = [
            "Change Space Icon…",
            "Remove Icon",
            "Rename Space…",
            "Edit Theme Color…",
            "Set Profile",
            "—",
            "New Folder…",
            "Live Folders",
            "—",
            "Export as Markdown…",
            "—",
            "Manage Spaces…",
            "—",
            "Delete Space",
        ];
        assert_eq!(top, order);
        cx.update(|_, cx| host.choose("Manage Spaces…", cx));
        cx.run_until_parked();
        assert!(!lit(cx), "the row stayed lit after its menu closed");
        let library = shell.read_with(cx, |shell, _| shell.library_open);
        assert!(library, "Manage Spaces… didn't open the Library");
    }

    #[gpui::test]
    fn the_chevron_stays_for_collapsed_rows_with_the_pointer_gone(cx: &mut TestAppContext) {
        let (shell, cx, _) = header_shell(cx);
        let row = shell
            .read_with(cx, |shell, _| shell.name_row_drawn.get())
            .expect("a name row");
        cx.simulate_mouse_move(row.center(), None, Modifiers::none());
        cx.run_until_parked();
        cx.simulate_mouse_move(point(px(600.), px(400.)), None, Modifiers::none());
        cx.run_until_parked();
        assert!(!shell.read_with(cx, |shell, _| shell.name_hovered));
        shell.update(cx, |shell, cx| {
            shell.set_tabs(1, vec![5, 6], vec![2], Vec::new(), folded(true), cx)
        });
        cx.run_until_parked();
        let caret = shell.read_with(cx, |shell, _| shell.caret_drawn.get());
        assert!(
            caret.is_some_and(|(shut, _)| shut),
            "no chevron for the collapsed rows"
        );
    }

    #[gpui::test]
    fn done_keeps_the_spaces_new_name(cx: &mut TestAppContext) {
        let (shell, cx, host) = header_shell(cx);
        shell.update(cx, |shell, cx| shell.rename_space(1, cx));
        cx.run_until_parked();
        cx.simulate_input("Work");
        let row = shell
            .read_with(cx, |shell, _| shell.name_row_drawn.get())
            .expect("a name row");
        let done = point(
            row.right() - px(PLATE_INSET + SPACE_MORE_INSET + 16.),
            row.center().y,
        );
        host.take_edits();
        cx.simulate_mouse_down(done, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_up(done, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        let edits = host.take_edits();
        assert!(
            edits.contains(&"rename space 1 Work".into()),
            "Done kept {edits:?}"
        );
        assert!(
            shell.read_with(cx, |shell, _| shell.renaming.is_none()),
            "the field stayed"
        );
    }

    #[gpui::test]
    fn change_icon_has_the_tabs_row_say_where_it_is(cx: &mut TestAppContext) {
        let host = Rc::new(Recorder::default());
        let browser = host.clone();
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
        shell.update(cx, |shell, cx| {
            let space = (1, "Space".into(), None, 1, "".into(), "".into(), "".into());
            shell.set_spaces(vec![space], cx);
            shell.set_space(1, cx);
        });
        report(&shell, cx, vec![2, 3], 2);
        assert_eq!(
            shell.read_with(cx, |shell, _| shell.tab_row_drawn.get()),
            None
        );

        shell.update(cx, |shell, cx| shell.change_icon(3, cx));
        cx.run_until_parked();
        let (pending, row) = shell.read_with(cx, |shell, _| {
            (
                shell.picker_pending.map(|(picker, _)| picker),
                shell.tab_row_drawn.get(),
            )
        });
        assert_eq!(pending, Some(Pending::Icon(Subject::Tab(3))));
        let row = row.expect("the tab's row didn't say where it is");
        shell.update(cx, |shell, cx| shell.change_icon(2, cx));
        cx.run_until_parked();
        let first = shell
            .read_with(cx, |shell, _| shell.tab_row_drawn.get())
            .unwrap();
        assert_eq!(
            f32::from(row.center().y - first.center().y).abs(),
            ROW_PITCH
        );
    }

    #[gpui::test]
    fn change_icon_on_a_favorite_has_its_tile_say_where_it_is(cx: &mut TestAppContext) {
        let host = Rc::new(Recorder::default());
        let browser = host.clone();
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
        shell.update(cx, |shell, cx| {
            let space = (1, "Space".into(), None, 1, "".into(), "".into(), "".into());
            shell.set_spaces(vec![space], cx);
            shell.set_space(1, cx);
            shell.set_favorites(vec![(20, 1), (21, 1)], cx);
        });
        report(&shell, cx, vec![2], 2);
        shell.update(cx, |shell, cx| shell.change_icon(21, cx));
        cx.run_until_parked();
        let tile = shell.read_with(cx, |shell, _| shell.tab_row_drawn.get());
        let tile = tile.expect("the favorite's tile didn't say where it is");
        let height = f32::from(tile.size.height);
        assert!(
            (height - crate::tokens::shell::TILE_HEIGHT).abs() <= 1.,
            "{height} tall"
        );
        shell.update(cx, |shell, cx| shell.change_icon(20, cx));
        cx.run_until_parked();
        let first = shell
            .read_with(cx, |shell, _| shell.tab_row_drawn.get())
            .unwrap();
        let places = shell.read_with(cx, |shell, _| shell.tile_places(2));
        let pitch = f32::from(tile.center().x - first.center().x);
        assert!(
            (pitch - (places[1][0] - places[0][0])).abs() < 0.5,
            "{pitch} apart"
        );
    }

    struct NoWhere;

    impl icon_picker::Host for NoWhere {
        fn show(&self, _: u64, _: f32, _: f32) {}

        fn hide(&self) {}

        fn keep_recents(&self, _: &str) {}
    }

    #[gpui::test]
    fn the_name_row_holds_the_icons_place_while_the_picker_shows_for_a_space_with_none(
        cx: &mut TestAppContext,
    ) {
        let host = Rc::new(Recorder::default());
        let browser = host.clone();
        cx.update(|cx| icon_picker::open(Rc::new(NoWhere), Recents::default(), cx));
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
        let spaces = |icon: &str| {
            vec![(
                1,
                "Space".into(),
                None,
                1,
                icon.to_string().into(),
                "".into(),
                "".into(),
            )]
        };
        shell.update(cx, |shell, cx| {
            shell.set_spaces(spaces(""), cx);
            shell.set_space(1, cx);
        });
        let holds =
            |cx: &mut VisualTestContext| shell.read_with(cx, |shell, _| shell.holds_icon_place());
        let show = |cx: &mut VisualTestContext| {
            shell.update(cx, |shell, cx| {
                let picked: Picked = Rc::new(|_, _| {});
                icon_picker::show(1, Subject::Space(1), "".into(), point(0., 0.), picked, cx);
                shell.hold_icon_place(1, cx);
            });
            cx.run_until_parked();
        };
        assert!(!holds(cx));
        show(cx);
        assert!(holds(cx));
        cx.update(|_, cx| icon_picker::dismissed(cx));
        cx.run_until_parked();
        assert!(!holds(cx), "the picker closed");

        show(cx);
        shell.update(cx, |shell, cx| shell.set_spaces(spaces("glyph:moon"), cx));
        assert!(!holds(cx), "the icon took its place");
    }

    fn report(shell: &Entity<Shell>, cx: &mut VisualTestContext, today: Vec<u64>, shown: u64) {
        shell.update(cx, |shell, cx| {
            shell.set_tabs(1, Vec::new(), today, Vec::new(), Folders::default(), cx);
            shell.set_selected(shown, cx);
        });
        cx.run_until_parked();
    }

    #[gpui::test]
    fn clear_closes_the_shown_tab_when_it_is_todays_last_and_undo_brings_it_back(
        cx: &mut TestAppContext,
    ) {
        let host = Rc::new(Recorder::default());
        let browser = host.clone();
        cx.update(bind_keys);
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
        shell.update(cx, |shell, cx| {
            let space = (1, "Space".into(), None, 1, "".into(), "".into(), "".into());
            shell.set_spaces(vec![space], cx);
            shell.set_space(1, cx);
        });
        cx.update(|window, cx| window.focus(&shell.read(cx).focus_handle.clone(), cx));
        report(&shell, cx, vec![2, 3], 2);

        cx.simulate_keystrokes("shift-cmd-k");
        assert!(host.take().contains(&"clear".to_string()));
        assert_eq!(
            shell.read_with(cx, |shell, _| shell.clearing.clone()),
            vec![3]
        );
        report(&shell, cx, vec![2], 2);

        cx.simulate_keystrokes("shift-cmd-k");
        assert!(host.take().contains(&"clear".to_string()));
        assert_eq!(
            shell.read_with(cx, |shell, _| shell.clearing.clone()),
            vec![2]
        );
        report(&shell, cx, Vec::new(), 0);

        cx.simulate_keystrokes("cmd-z");
        assert!(host.take().contains(&"undo clear".to_string()));
    }

    #[gpui::test]
    fn under_reduce_motion_rows_moved_before_a_frame_still_settle(cx: &mut TestAppContext) {
        let (shell, cx, _) = window(cx, vec![10, 11], vec![20, 21], 20);
        shell.update(cx, |shell, cx| {
            cx.set_reduce_motion(true);
            for _ in 0..2 {
                shell.set_tabs(
                    1,
                    vec![10],
                    vec![11, 20, 21],
                    Vec::new(),
                    Folders::default(),
                    cx,
                );
            }
            assert_eq!(
                shell.slide(Slot::Tab(11)),
                0.,
                "the row slid under Reduce Motion"
            );
            assert!(
                !shell.slides.is_empty(),
                "the second answer took the move from its frame"
            );
            cx.notify();
        });
        cx.run_until_parked();
        shell.read_with(cx, |shell, _| {
            assert!(shell.slides.is_empty(), "the rows didn't settle")
        });
    }

    fn window(
        cx: &mut TestAppContext,
        pinned: Vec<u64>,
        today: Vec<u64>,
        shown: u64,
    ) -> (Entity<Shell>, &mut VisualTestContext, Rc<Recorder>) {
        window_with(cx, pinned, today, shown, Folders::default())
    }

    fn window_with(
        cx: &mut TestAppContext,
        pinned: Vec<u64>,
        today: Vec<u64>,
        shown: u64,
        folders: Folders,
    ) -> (Entity<Shell>, &mut VisualTestContext, Rc<Recorder>) {
        let host = Rc::new(Recorder::default());
        let browser = host.clone();
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
        shell.update(cx, |shell, cx| {
            let space = (1, "Space".into(), None, 1, "".into(), "".into(), "".into());
            shell.set_spaces(vec![space], cx);
            shell.set_space(1, cx);
            shell.set_tabs(1, pinned, today, Vec::new(), folders, cx);
            shell.set_selected(shown, cx);
        });
        cx.run_until_parked();
        (shell, cx, host)
    }

    fn close_button(shell: &Entity<Shell>, cx: &mut VisualTestContext, tab: u64) -> (f32, f32) {
        shell.read_with(cx, |shell, _| {
            let top = shell.drawn_list_top() + shell.layout()[&Slot::Tab(tab)];
            let x = shell.width() - PLATE_INSET - CLOSE_RIGHT - CLOSE_SIZE / 2.;
            (x, top + ROW_HEIGHT / 2.)
        })
    }

    fn move_to(cx: &mut VisualTestContext, (x, y): (f32, f32)) {
        cx.simulate_mouse_move(point(px(x), px(y)), None, Modifiers::none());
        cx.run_until_parked();
    }

    fn hovered_glyph(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Option<&'static str> {
        shell.read_with(cx, |shell, _| match shell.hovered {
            Some(Row::Tab(row)) => Some(shell.close_glyph(row)),
            _ => None,
        })
    }

    #[gpui::test]
    fn a_loaded_pinned_row_shows_minus_and_a_today_row_x(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx, vec![2, 3], vec![4, 5], 2);
        let minus = close_button(&shell, cx, 3);
        move_to(cx, minus);
        assert!(shell.read_with(cx, |shell, _| shell.hovered == Some(Row::Tab(3))));
        assert_eq!(drawn_button(&shell, cx), "−", "a pinned row not selected");

        host.take();
        cx.simulate_click(point(px(minus.0), px(minus.1)), Modifiers::none());
        cx.run_until_parked();
        assert_eq!(host.take(), ["close 3"]);

        let selected = close_button(&shell, cx, 2);
        move_to(cx, selected);
        assert_eq!(drawn_button(&shell, cx), "−", "the selected pinned row");
        let today = close_button(&shell, cx, 5);
        move_to(cx, today);
        assert_eq!(drawn_button(&shell, cx), "1", "a Today row");
        shell.update(cx, |shell, cx| shell.set_selected(5, cx));
        assert_eq!(
            hovered_glyph(&shell, cx),
            Some(CLOSE),
            "a selected Today row"
        );
    }

    #[gpui::test]
    fn pinned_rows_in_a_folder_or_a_split_show_minus(cx: &mut TestAppContext) {
        let folders = Folders {
            folders: HashMap::from([(5, ("Reading".into(), true))]),
            parents: HashMap::from([(6, 5)]),
            ..Default::default()
        };
        let (shell, cx, _) = window_with(cx, vec![2, 5, 6, 7, 8], vec![4], 4, folders.clone());
        let in_folder = close_button(&shell, cx, 6);
        move_to(cx, in_folder);
        assert_eq!(drawn_button(&shell, cx), "−", "a pinned row in a folder");

        shell.update(cx, |shell, cx| {
            let split = crate::shell::Split {
                tabs: vec![7, 8],
                ..Default::default()
            };
            shell.set_tabs(1, vec![2, 5, 6, 7, 8], vec![4], vec![split], folders, cx)
        });
        cx.run_until_parked();
        let split = close_button(&shell, cx, 7);
        move_to(cx, split);
        assert_eq!(drawn_button(&shell, cx), "−", "a pinned split's row");
    }

    #[gpui::test]
    fn a_pressed_row_shrinks_a_little_until_it_is_let_go(cx: &mut TestAppContext) {
        let (shell, cx, _) = window(cx, Vec::new(), vec![2, 3], 2);
        let (x, y) = close_button(&shell, cx, 3);
        let middle = point(px(x - 100.), px(y));
        let scale = |shell: &Entity<Shell>, cx: &mut VisualTestContext| {
            shell.read_with(cx, |shell, _| shell.press_scale(3))
        };
        let back = |shell: &Entity<Shell>, cx: &mut VisualTestContext, ago: f32, let_go: f32| {
            shell.update(cx, |shell, _| {
                let now = shell.clock.now();
                let held = shell.held_row.as_mut().unwrap();
                held.pressed = now - Duration::from_secs_f32(ago);
                held.let_go = held.let_go.map(|_| now - Duration::from_secs_f32(let_go));
            })
        };
        assert_eq!(scale(&shell, cx), 1.);
        cx.simulate_mouse_down(middle, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        back(&shell, cx, PRESS_TIME / 2., 0.);
        let half = scale(&shell, cx);
        assert!(half < 1. && half > PRESS_SCALE, "half way in, {half}");
        back(&shell, cx, PRESS_TIME * 2., 0.);
        assert_eq!(scale(&shell, cx), PRESS_SCALE);

        cx.simulate_mouse_up(middle, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        back(&shell, cx, PRESS_TIME * 3., PRESS_TIME / 2.);
        let out = scale(&shell, cx);
        assert!(out < 1. && out > PRESS_SCALE, "half way out, {out}");
        back(&shell, cx, PRESS_TIME * 3., PRESS_TIME);
        assert_eq!(scale(&shell, cx), 1.);

        cx.simulate_mouse_down(middle, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        back(&shell, cx, PRESS_TIME * 2., 0.);
        assert_eq!(scale(&shell, cx), PRESS_SCALE);
        let away = point(middle.x, middle.y + px(30.));
        cx.simulate_mouse_move(away, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        assert!(shell.read_with(cx, |shell, _| shell.dragging().is_some()));
        assert_eq!(scale(&shell, cx), 1.);
    }

    #[gpui::test]
    fn a_press_shows_its_tab_before_it_is_let_go(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx, vec![2], vec![3, 4], 3);
        let (x, y) = close_button(&shell, cx, 4);
        let middle = point(px(x - 100.), px(y));
        host.take();
        cx.simulate_mouse_down(middle, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        assert_eq!(host.take(), ["card close", "select 4", "focus page"]);
        cx.simulate_mouse_up(middle, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        assert!(host.take().is_empty(), "letting go");
        shell.update(cx, |shell, cx| shell.set_selected(4, cx));
        cx.run_until_parked();
        cx.simulate_click(middle, Modifiers::none());
        cx.run_until_parked();
        assert_eq!(host.take(), ["card close", "focus page"], "the row shown");

        let close = close_button(&shell, cx, 2);
        move_to(cx, close);
        cx.simulate_click(point(px(close.0), px(close.1)), Modifiers::none());
        cx.run_until_parked();
        assert_eq!(
            host.take(),
            ["card left 4", "close 2"],
            "the − of a pinned row not shown"
        );

        let middle = point(px(close.0 - 100.), px(close.1));
        cx.simulate_mouse_down(middle, MouseButton::Right, Modifiers::none());
        cx.run_until_parked();
        let calls = host.take();
        assert!(
            !calls
                .iter()
                .any(|call| ["select 2", "focus page"].contains(&call.as_str()))
        );
    }

    #[gpui::test]
    fn a_click_on_settling_rows_selects_the_row_resting_there(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx, vec![2], vec![3, 4, 5], 3);
        shell.update(cx, |shell, cx| {
            let today = vec![3, 6, 4, 5];
            shell.set_tabs(1, vec![2], today, Vec::new(), Folders::default(), cx);
            shell.set_selected(6, cx);
        });
        cx.run_until_parked();
        let moving = shell.read_with(cx, |shell, _| shell.slide(Slot::Tab(4)));
        assert!(moving < 0., "4 is still on its way down: {moving}");
        let (x, y) = close_button(&shell, cx, 4);
        let at = point(px(x - 100.), px(y));
        host.take();
        cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        let calls = host.take();
        assert!(calls.iter().any(|call| call == "select 4"), "{calls:?}");
    }

    fn pressed(position: gpui::Point<gpui::Pixels>) -> gpui::PlatformInput {
        gpui::PlatformInput::MouseDown(gpui::MouseDownEvent {
            button: MouseButton::Left,
            position,
            modifiers: Modifiers::none(),
            click_count: 1,
            first_mouse: false,
        })
    }

    fn released(position: gpui::Point<gpui::Pixels>) -> gpui::PlatformInput {
        gpui::PlatformInput::MouseUp(gpui::MouseUpEvent {
            button: MouseButton::Left,
            position,
            modifiers: Modifiers::none(),
            click_count: 1,
        })
    }

    fn moved(
        position: gpui::Point<gpui::Pixels>,
        button: Option<MouseButton>,
    ) -> gpui::PlatformInput {
        gpui::PlatformInput::MouseMove(gpui::MouseMoveEvent {
            position,
            pressed_button: button,
            modifiers: Modifiers::none(),
        })
    }

    fn row_four(
        cx: &mut TestAppContext,
    ) -> (
        Entity<Shell>,
        &mut VisualTestContext,
        Rc<Recorder>,
        gpui::Point<gpui::Pixels>,
    ) {
        let (shell, cx, host) = window(cx, Vec::new(), vec![2, 3, 4], 2);
        let (x, y) = close_button(&shell, cx, 4);
        host.take();
        (shell, cx, host, point(px(x - 100.), px(y)))
    }

    #[gpui::test]
    fn a_click_that_comes_mid_update_still_selects_its_row(cx: &mut TestAppContext) {
        let (shell, cx, host, at) = row_four(cx);
        let mut input = cx.test_window(gpui::VisualContext::window_handle(cx));
        shell.update(cx, |_, _| {
            input.simulate_input(pressed(at));
            input.simulate_input(released(at));
        });
        cx.run_until_parked();
        assert_eq!(host.take(), ["card close", "select 4", "focus page"]);
    }

    #[gpui::test]
    fn a_press_held_mid_update_lands_before_the_release_after_it(cx: &mut TestAppContext) {
        let (shell, cx, host, at) = row_four(cx);
        let mut input = cx.test_window(gpui::VisualContext::window_handle(cx));
        shell.update(cx, |_, _| {
            input.simulate_input(pressed(at));
        });
        input.simulate_input(released(at));
        input.simulate_input(moved(point(at.x, at.y - px(2. * ROW_PITCH)), None));
        cx.run_until_parked();
        assert_eq!(
            host.take(),
            ["card close", "select 4", "focus page", "card left 4"]
        );
        assert!(shell.read_with(cx, |shell, _| shell.dragging().is_none()));
        assert_eq!(host.moves.get(), 0);
    }

    #[gpui::test]
    fn a_drag_begun_mid_update_still_drags(cx: &mut TestAppContext) {
        for release_after in [false, true] {
            let (shell, cx, host, at) = row_four(cx);
            let mut input = cx.test_window(gpui::VisualContext::window_handle(cx));
            let to = point(at.x, at.y - px(2. * ROW_PITCH));
            shell.update(cx, |_, _| {
                input.simulate_input(pressed(at));
                input.simulate_input(moved(
                    point(at.x, at.y - px(ROW_PITCH)),
                    Some(MouseButton::Left),
                ));
                input.simulate_input(moved(to, Some(MouseButton::Left)));
                if !release_after {
                    input.simulate_input(released(to));
                }
            });
            if release_after {
                input.simulate_input(released(to));
            }
            cx.run_until_parked();
            assert_eq!(host.moves.get(), 1, "release after: {release_after}");
            let calls = host.take();
            assert_eq!(
                calls
                    .iter()
                    .filter(|call| call.starts_with("select"))
                    .count(),
                1,
                "{calls:?}"
            );
        }
    }

    #[test]
    fn held_input_waits_for_a_press_or_a_key_and_what_follows_it() {
        let at = point(px(10.), px(10.));
        let key = gpui::PlatformInput::KeyDown(gpui::KeyDownEvent {
            keystroke: gpui::Keystroke::parse("a").unwrap(),
            is_held: false,
            prefer_character_input: false,
        });
        let mut held = gpui::HeldInput::default();
        assert!(held.hold(moved(at, None)).is_some());
        assert!(held.is_empty());
        assert!(held.hold(key).is_none());
        assert!(held.hold(moved(at, None)).is_none());
        let mut held = gpui::HeldInput::default();
        assert!(held.hold(pressed(at)).is_none());
        assert!(held.hold(moved(at, Some(MouseButton::Left))).is_none());
        assert!(held.hold(released(at)).is_none());
        assert!(!held.is_empty());
    }

    #[gpui::test]
    fn a_press_that_becomes_a_drag_still_drags(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx, Vec::new(), vec![2, 3, 4], 2);
        let (x, y) = close_button(&shell, cx, 4);
        let from = point(px(x - 100.), px(y));
        host.take();
        cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        assert_eq!(host.take(), ["card close", "select 4", "focus page"]);
        let to = point(from.x, from.y - px(2. * ROW_PITCH));
        cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        assert!(shell.read_with(cx, |shell, _| shell.dragging() == Some(Slot::Tab(4))));
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        assert_eq!(host.moves.get(), 1);
        assert!(!host.take().iter().any(|call| call.starts_with("select")));
    }

    #[gpui::test]
    fn expand_and_collapse_all_fold_only_the_folders_that_change(cx: &mut TestAppContext) {
        let docs = [(20, ("Docs".into(), true)), (22, ("Work".into(), false))];
        let folders = Folders {
            folders: docs.into(),
            ..Default::default()
        };
        let (shell, cx, host) = window_with(cx, vec![20, 21, 22, 23], vec![4], 4, folders);
        let folds = |command, cx: &mut VisualTestContext| {
            host.take();
            shell.update(cx, |shell, cx| shell.run(command, "ui", cx));
            let calls = host.take();
            let folds = calls
                .into_iter()
                .filter(|call| call.starts_with("folder open"));
            (
                folds.collect::<Vec<_>>(),
                shell.read_with(cx, |shell, _| shell.folding),
            )
        };
        assert_eq!(
            folds(Command::ExpandFolders, cx),
            (vec!["folder open 22 true".into()], Some(true))
        );
        assert_eq!(
            folds(Command::CollapseFolders, cx),
            (vec!["folder open 20 false".into()], Some(false))
        );
    }

    #[gpui::test]
    fn a_peeked_tab_stays_listed_until_its_folder_is_clicked(cx: &mut TestAppContext) {
        let (shell, cx, host) = window_with(cx, vec![10, 11, 3, 6], vec![4], 3, work_and_plans());
        let listed = |cx: &mut VisualTestContext| {
            shell.read_with(cx, |shell, _| {
                let space = shell.shown_space().unwrap();
                (
                    space.pinned_rows(false).collect::<Vec<_>>(),
                    space.dotted().collect::<Vec<_>>(),
                )
            })
        };
        assert_eq!(listed(cx), (vec![10, 3], vec![(10, 3)]));
        shell.update(cx, |shell, cx| shell.set_selected(4, cx));
        cx.run_until_parked();
        assert_eq!(
            listed(cx),
            (vec![10, 3], vec![(10, 3)]),
            "kept after 4 shows"
        );
        shell.update(cx, |shell, cx| shell.set_selected(6, cx));
        shell.update(cx, |shell, cx| shell.set_selected(4, cx));
        cx.run_until_parked();
        assert_eq!(listed(cx), (vec![10, 3, 6], vec![(10, 3)]));

        host.take();
        shell.update(cx, |shell, cx| shell.press_folder(10, cx));
        cx.run_until_parked();
        assert_eq!(
            host.take(),
            Vec::<String>::new(),
            "closed for good, not opened"
        );
        assert_eq!(listed(cx), (vec![10], vec![]));
        shell.update(cx, |shell, cx| shell.press_folder(10, cx));
        assert_eq!(host.take(), ["folder open 10 true"]);
    }

    #[gpui::test]
    fn a_tab_shown_in_closed_folders_slides_in_under_them(cx: &mut TestAppContext) {
        let (shell, cx, _host) =
            window_with(cx, vec![10, 11, 3, 6, 7], vec![4], 4, work_and_plans());
        let before = shell.read_with(cx, |shell, _| shell.layout());
        shell.update(cx, |shell, cx| {
            shell.set_selected(3, cx);
            std::thread::sleep(Duration::from_secs_f32(crate::shell::PEEK_IN + 0.05));
        });
        shell.read_with(cx, |shell, _| {
            let after = shell.layout();
            let (folder, tab) = (after[&Slot::Tab(10)], after[&Slot::Tab(3)]);
            let (from, _, curve) = shell.slides[&Slot::Tab(3)];
            assert_eq!(from, folder - tab, "it starts under the folder's row");
            assert!(matches!(curve, crate::shell::Curve::Peek));
            let (from, _, curve) = shell.slides[&Slot::Tab(7)];
            assert_eq!(from, before[&Slot::Tab(7)] - after[&Slot::Tab(7)]);
            assert!(
                from < 0. && matches!(curve, crate::shell::Curve::Peek),
                "7 makes room"
            );
            let opened = shell.opened.as_ref().expect("the row fades in");
            assert!(
                opened.tabs == [3]
                    && opened.whole
                    && matches!(opened.curve, crate::shell::Curve::Peek)
            );
        });
    }

    #[gpui::test]
    fn a_click_with_the_tab_shown_in_the_folder_opens_it(cx: &mut TestAppContext) {
        let (shell, cx, host) = window_with(cx, vec![10, 11, 3, 6], vec![4], 3, work_and_plans());
        shell.update(cx, |shell, cx| shell.set_selected(6, cx));
        cx.run_until_parked();
        host.take();
        shell.update(cx, |shell, cx| shell.press_folder(10, cx));
        assert_eq!(host.take(), ["folder open 10 true"]);
        let peeked = shell.read_with(cx, |shell, _| shell.shown_space().unwrap().peeked.clone());
        assert_eq!(peeked, Vec::<u64>::new());
    }

    #[gpui::test]
    fn a_folder_opened_elsewhere_lets_go_of_its_kept_tabs(cx: &mut TestAppContext) {
        let (shell, cx, _) = window_with(cx, vec![10, 11, 3, 6], vec![4], 3, work_and_plans());
        shell.update(cx, |shell, cx| shell.set_selected(4, cx));
        let fold = |open, cx: &mut VisualTestContext| {
            let mut folders = work_and_plans();
            folders.folders.insert(10, ("Work".into(), open));
            shell.update(cx, |shell, cx| {
                shell.set_tabs(1, vec![10, 11, 3, 6], vec![4], Vec::new(), folders, cx)
            });
            cx.run_until_parked();
        };
        fold(true, cx);
        fold(false, cx);
        let listed = shell.read_with(cx, |shell, _| {
            let space = shell.shown_space().unwrap();
            space.pinned_rows(false).collect::<Vec<_>>()
        });
        assert_eq!(listed, [10]);
    }

    fn work_and_plans() -> Folders {
        Folders {
            folders: [(10, ("Work".into(), false)), (11, ("Plans".into(), false))].into(),
            parents: [(11, 10), (3, 11), (6, 10)].into(),
            ..Default::default()
        }
    }

    #[gpui::test]
    fn a_rest_on_a_rows_middle_splits_and_a_short_one_reorders(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx, Vec::new(), vec![2, 3, 4], 2);
        let (x, y) = close_button(&shell, cx, 4);
        let from = point(px(x - 100.), px(y));
        let to = point(from.x, from.y - px(2. * ROW_PITCH));
        let drag_and_rest = |cx: &mut VisualTestContext, rest: u64| {
            cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
            cx.run_until_parked();
            cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
            cx.run_until_parked();
            cx.executor().advance_clock(Duration::from_millis(rest));
            cx.run_until_parked();
        };
        let onto = |shell: &Entity<Shell>, cx: &mut VisualTestContext| {
            shell.read_with(cx, |shell, _| {
                shell.drag.as_ref().map(|drag| (drag.onto, drag.line))
            })
        };

        drag_and_rest(cx, 600);
        assert!(
            matches!(onto(&shell, cx), Some((None, Some(_)))),
            "a short rest keeps the line"
        );
        let off_middle = point(to.x, to.y - px(ROW_HEIGHT / 5.));
        cx.simulate_mouse_move(off_middle, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        cx.executor().advance_clock(Duration::from_millis(1000));
        cx.run_until_parked();
        assert!(
            matches!(onto(&shell, cx), Some((None, Some(_)))),
            "a rest off the row's middle third keeps the line"
        );
        cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        assert_eq!(host.moves.get(), 1, "a short rest reorders");
        assert!(
            !host
                .take_edits()
                .iter()
                .any(|edit| edit.starts_with("split"))
        );

        shell.update(cx, |shell, cx| {
            shell.set_tabs(
                1,
                Vec::new(),
                vec![2, 3, 4],
                Vec::new(),
                Folders::default(),
                cx,
            )
        });
        cx.run_until_parked();
        drag_and_rest(cx, 900);
        assert_eq!(onto(&shell, cx), Some((Some((2, true)), None)));
        assert_eq!(
            shell.read_with(cx, |shell, _| shell.hover_fill(Row::Tab(2))),
            Some(1.)
        );
        let right = point(px(x - 40.), to.y);
        cx.simulate_mouse_move(right, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        assert_eq!(onto(&shell, cx), Some((Some((2, false)), None)));
        cx.simulate_mouse_up(right, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        assert_eq!(host.moves.get(), 1, "a rest doesn't reorder");
        assert_eq!(host.take_edits(), ["split 4 2 false"]);
    }

    #[gpui::test]
    fn an_option_click_on_a_row_splits_duplicates_or_separates(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx, Vec::new(), vec![2, 3, 4], 2);
        let option = Modifiers {
            alt: true,
            ..Default::default()
        };
        let option_click = |cx: &mut VisualTestContext, tab: u64, inset: f32| {
            let (x, y) = close_button(&shell, cx, tab);
            let at = point(px(x - inset), px(y));
            host.take();
            host.take_edits();
            cx.simulate_mouse_down(at, MouseButton::Left, option);
            cx.simulate_mouse_up(at, MouseButton::Left, option);
            cx.run_until_parked();
            (host.take(), host.take_edits())
        };

        let (_, edits) = option_click(cx, 3, 100.);
        assert_eq!(edits, ["split 3 2 false"]);

        let (calls, edits) = option_click(cx, 2, 100.);
        assert!(calls.contains(&"duplicate 2".to_string()), "{calls:?}");
        assert_eq!(edits.len(), 1, "{edits:?}");
        assert!(
            edits[0].starts_with("split ") && edits[0].ends_with(" 2 false"),
            "{edits:?}"
        );

        shell.update(cx, |shell, cx| {
            let split = crate::shell::Split {
                tabs: vec![2, 3],
                ..Default::default()
            };
            shell.set_tabs(
                1,
                Vec::new(),
                vec![2, 3, 4],
                vec![split],
                Folders::default(),
                cx,
            )
        });
        cx.run_until_parked();
        let (_, edits) = option_click(cx, 2, 40.);
        assert_eq!(
            edits,
            ["separate 3"],
            "the press on the second segment takes its tab out"
        );
    }

    #[gpui::test]
    fn a_shift_alt_click_on_a_row_splits_as_an_option_click_does(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx, Vec::new(), vec![2, 3, 4], 2);
        let held = Modifiers {
            alt: true,
            shift: true,
            ..Default::default()
        };
        let click = |cx: &mut VisualTestContext, tab: u64| {
            let (x, y) = close_button(&shell, cx, tab);
            let at = point(px(x - 100.), px(y));
            host.take();
            host.take_edits();
            cx.simulate_mouse_down(at, MouseButton::Left, held);
            cx.simulate_mouse_up(at, MouseButton::Left, held);
            cx.run_until_parked();
            (host.take(), host.take_edits())
        };

        let (_, edits) = click(cx, 3);
        assert_eq!(edits, ["split 3 2 false"]);

        let (calls, edits) = click(cx, 2);
        assert!(calls.contains(&"duplicate 2".to_string()), "{calls:?}");
        assert_eq!(edits.len(), 1, "{edits:?}");
    }

    #[gpui::test]
    fn option_on_a_split_rows_close_separates_it(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx, Vec::new(), vec![2, 3, 4, 5], 5);
        shell.update(cx, |shell, cx| {
            let split = crate::shell::Split {
                tabs: vec![2, 3, 4],
                ..Default::default()
            };
            shell.set_tabs(
                1,
                Vec::new(),
                vec![2, 3, 4, 5],
                vec![split],
                Folders::default(),
                cx,
            )
        });
        cx.run_until_parked();
        let option = Modifiers {
            alt: true,
            ..Default::default()
        };
        let (x, y) = close_button(&shell, cx, 2);
        let at = point(px(x), px(y));
        let shown =
            |cx: &mut VisualTestContext| shell.read_with(cx, |shell, _| shell.on_split_close);
        cx.simulate_mouse_move(at, None, Modifiers::none());
        cx.run_until_parked();
        assert_eq!(shown(cx), Some((2, false)));
        cx.simulate_mouse_move(at + point(px(1.), px(0.)), None, option);
        cx.run_until_parked();
        assert_eq!(shown(cx), Some((2, true)), "⌥ held as the pointer moves");
        cx.update(|window, cx| window.focus(&shell.read(cx).focus_handle.clone(), cx));
        cx.simulate_modifiers_change(Modifiers::none());
        cx.run_until_parked();
        assert_eq!(shown(cx), Some((2, false)), "⌥ let go, heard by GPUI");
        cx.simulate_modifiers_change(option);
        cx.run_until_parked();
        assert_eq!(shown(cx), Some((2, true)));

        host.take();
        host.take_edits();
        cx.simulate_mouse_down(at, MouseButton::Left, option);
        cx.simulate_mouse_up(at, MouseButton::Left, option);
        cx.run_until_parked();
        assert_eq!(host.take_edits(), ["separate 4", "separate 3"]);
        assert!(!host.take().iter().any(|call| call.starts_with("close")));

        let own = close_button(&shell, cx, 5);
        move_to(cx, own);
        assert_eq!(shown(cx), None, "a tab's own ✕ never turns");
        cx.simulate_mouse_move(point(px(x), px(y + 300.)), None, Modifiers::none());
        cx.run_until_parked();
        assert_eq!(shown(cx), None);
    }

    #[gpui::test]
    fn a_row_let_go_on_the_top_target_stacks_its_split(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx, Vec::new(), vec![2, 3], 2);
        let (x, y) = close_button(&shell, cx, 3);
        let from = point(px(x - 100.), px(y));
        cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        let card = shell.read_with(cx, |shell, _| shell.page_frame(shell.viewport).0);
        let top = point(card.center().x, card.top() + px(60.));
        for to in [point(from.x, from.y - px(ROW_PITCH)), top] {
            cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
            cx.run_until_parked();
        }
        host.take();
        host.take_edits();
        cx.simulate_mouse_up(top, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        assert_eq!(host.take_edits(), ["split 3 2 true"]);
        assert!(host.take().contains(&"split stacked 2 true".to_string()));
    }

    #[gpui::test]
    fn a_press_opens_or_closes_a_folder(cx: &mut TestAppContext) {
        let docs = [(20, ("Docs".into(), true))];
        let folders = Folders {
            folders: docs.into(),
            ..Default::default()
        };
        let (shell, cx, host) = window_with(cx, vec![20, 21], vec![4], 4, folders);
        let (x, y) = close_button(&shell, cx, 20);
        let middle = point(px(x - 100.), px(y));
        host.take();
        cx.simulate_mouse_down(middle, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        assert_eq!(shell.read_with(cx, |shell, _| shell.folding), Some(false));
        let calls = host.take();
        assert!(
            !calls.iter().any(|call| call.starts_with("select")),
            "{calls:?}"
        );
    }

    #[gpui::test]
    fn the_caret_collapses_and_expands_the_pinned_rows(cx: &mut TestAppContext) {
        let (shell, cx, host) = window_with(cx, vec![1, 2], vec![4], 4, Folders::default());
        let caret =
            |cx: &mut VisualTestContext| shell.read_with(cx, |shell, _| shell.caret_drawn.get());
        let (shut, frame) = caret(cx).expect("no caret with pinned rows");
        assert!(!shut);
        cx.simulate_mouse_move(frame.center(), None, Modifiers::none());
        cx.simulate_mouse_down(frame.center(), MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        assert!(host.take().contains(&"pinned open 1 false".to_owned()));
        assert_eq!(shell.read_with(cx, |shell, _| shell.folding), Some(false));

        let shut = Folders {
            pinned_shut: true,
            ..Folders::default()
        };
        shell.update(cx, |shell, cx| {
            shell.set_tabs(1, vec![1, 2], vec![4], Vec::new(), shut, cx)
        });
        cx.run_until_parked();
        assert_eq!(shell.read_with(cx, |shell, _| shell.sidebar_rows()), [4]);
        let stays = caret(cx).is_some_and(|(shut, _)| shut);
        assert!(stays, "the caret didn't stay for the way back");
        shell.update(cx, |shell, cx| shell.set_selected(2, cx));
        assert_eq!(shell.read_with(cx, |shell, _| shell.rows().0), [2]);
        let offered = shell.read_with(cx, |shell, _| {
            (
                shell.offers(Command::CollapsePinned),
                shell.offers(Command::ExpandPinned),
            )
        });
        assert_eq!(offered, (false, true));

        shell.update(cx, |shell, cx| shell.run(Command::ExpandPinned, "ui", cx));
        assert!(host.take().contains(&"pinned open 1 true".to_owned()));
        assert_eq!(shell.read_with(cx, |shell, _| shell.folding), Some(true));
    }

    #[gpui::test]
    fn the_pinned_rows_collapse_only_when_that_hides_one(cx: &mut TestAppContext) {
        use crate::shell::commands::{ShellHandle, bar_commands};
        let (shell, cx, host) = window_with(cx, vec![1], vec![4], 1, Folders::default());
        cx.update(|_, cx| cx.set_global(ShellHandle(shell.downgrade())));
        let caret = |cx: &mut VisualTestContext| {
            cx.run_until_parked();
            shell.read_with(cx, |shell, _| shell.caret_drawn.get().map(|(shut, _)| shut))
        };
        let bar = |cx: &mut VisualTestContext| {
            let rows = cx.update(|_, cx| bar_commands("pinned", cx));
            let pinned = [Command::CollapsePinned, Command::ExpandPinned];
            let commands = rows.into_iter().map(|row| row.command);
            commands
                .filter(|command| pinned.contains(command))
                .collect::<Vec<_>>()
        };
        let menu = || {
            let bar = host.menu_bar.borrow();
            bar.pinned_offered.then(|| bar.pinned_item().1)
        };
        assert_eq!(caret(cx), None, "a caret with only the tab shown pinned");
        assert_eq!(bar(cx), []);
        assert_eq!(menu(), None);
        host.take();
        shell.update(cx, |shell, cx| shell.run(Command::CollapsePinned, "ui", cx));
        assert!(
            !host
                .take()
                .iter()
                .any(|call| call.starts_with("pinned open"))
        );

        shell.update(cx, |shell, cx| shell.set_selected(4, cx));
        assert_eq!(
            caret(cx),
            Some(false),
            "no caret with the pinned row to hide"
        );
        assert_eq!(bar(cx), [Command::CollapsePinned]);
        assert_eq!(menu(), Some(Command::CollapsePinned));
        shell.update(cx, |shell, cx| shell.run(Command::CollapsePinned, "ui", cx));
        assert!(host.take().contains(&"pinned open 1 false".to_owned()));
        let shut = Folders {
            pinned_shut: true,
            ..Folders::default()
        };
        shell.update(cx, |shell, cx| {
            shell.set_tabs(1, vec![1], vec![4], Vec::new(), shut, cx)
        });
        assert_eq!(
            shell.read_with(cx, |shell, _| shell.rows().0),
            Vec::<u64>::new()
        );
        assert_eq!(caret(cx), Some(true), "no caret for the way back");
        assert_eq!(bar(cx), [Command::ExpandPinned]);
        assert_eq!(menu(), Some(Command::ExpandPinned));

        shell.update(cx, |shell, cx| shell.set_selected(1, cx));
        assert_eq!(shell.read_with(cx, |shell, _| shell.rows().0), [1]);
        assert_eq!(caret(cx), None, "a caret with nothing hidden");
        assert_eq!(bar(cx), []);

        let docs = Folders {
            folders: [(20, ("Docs".into(), true))].into(),
            parents: [(21, 20), (22, 20)].into(),
            ..Folders::default()
        };
        shell.update(cx, |shell, cx| {
            shell.set_tabs(1, vec![20, 21, 22], vec![4], Vec::new(), docs, cx);
            shell.set_selected(21, cx);
        });
        assert_eq!(
            caret(cx),
            Some(false),
            "no caret with the folder's other tab to hide"
        );
        assert_eq!(bar(cx), [Command::CollapsePinned]);
    }

    #[gpui::test]
    fn a_press_while_a_space_slides_in_acts_on_its_row(cx: &mut TestAppContext) {
        let host = Rc::new(Recorder::default());
        let browser = host.clone();
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
        shell.update(cx, |shell, cx| {
            let space = |id: u64| {
                (
                    id,
                    format!("Space {id}").into(),
                    None,
                    1,
                    "".into(),
                    "".into(),
                    "".into(),
                )
            };
            shell.set_spaces(vec![space(1), space(2)], cx);
            shell.set_space(1, cx);
            shell.set_tabs(
                1,
                Vec::new(),
                vec![2, 3],
                Vec::new(),
                Folders::default(),
                cx,
            );
            shell.set_tabs(
                2,
                Vec::new(),
                vec![4, 5],
                Vec::new(),
                Folders::default(),
                cx,
            );
            shell.set_selected(2, cx);
        });
        cx.run_until_parked();
        shell.update(cx, |shell, cx| {
            shell.set_space(2, cx);
            shell.set_selected(4, cx);
        });
        cx.run_until_parked();
        assert!(
            shell.read_with(cx, |shell, _| shell.settle.is_some()),
            "the Space didn't slide"
        );

        let (x, y) = close_button(&shell, cx, 5);
        let at = point(px(x - 100.), px(y));
        host.take();
        host.menus.borrow_mut().clear();
        cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
        cx.run_until_parked();
        assert_eq!(
            host.menus.borrow().len(),
            1,
            "a right-click mid-slide showed no menu"
        );
        cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        let calls = host.take();
        assert_eq!(
            calls
                .iter()
                .filter(|call| call.starts_with("select"))
                .count(),
            1,
            "{calls:?}"
        );
        assert!(
            calls.contains(&"select 5".to_string()),
            "a left-click mid-slide: {calls:?}"
        );

        shell.update(cx, |shell, cx| {
            if let Some(settle) = shell.settle.as_mut() {
                settle.start -= Duration::from_millis(60);
            }
            cx.notify();
        });
        cx.run_until_parked();
        let page = shell.read_with(cx, |shell, _| shell.pages()[0].1);
        assert!(
            page > 0. && page < 100.,
            "the page is {page} from its place"
        );
        host.menus.borrow_mut().clear();
        let drawn = point(px(x + page - 100.), px(y));
        cx.simulate_mouse_down(drawn, MouseButton::Right, Modifiers::none());
        cx.run_until_parked();
        assert_eq!(
            host.menus.borrow().len(),
            1,
            "a right-click on the drawn row"
        );
    }

    #[gpui::test]
    fn a_click_while_a_space_slides_back_in_shows_the_row_at_rest(cx: &mut TestAppContext) {
        let host = Rc::new(Recorder::default());
        let browser = host.clone();
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
        shell.update(cx, |shell, cx| {
            let space = |id: u64| {
                (
                    id,
                    format!("Space {id}").into(),
                    None,
                    1,
                    "".into(),
                    "".into(),
                    "".into(),
                )
            };
            shell.set_spaces(vec![space(1), space(2)], cx);
            shell.set_space(1, cx);
            shell.set_tabs(
                1,
                Vec::new(),
                vec![10, 4],
                Vec::new(),
                Folders::default(),
                cx,
            );
            shell.set_tabs(2, Vec::new(), vec![7], Vec::new(), Folders::default(), cx);
            shell.set_selected(4, cx);
        });
        cx.run_until_parked();
        let (close, y) = close_button(&shell, cx, 10);
        let at = point(px(100.), px(y));
        let width = shell.read_with(cx, |shell, _| shell.width());
        let back = |cx: &mut VisualTestContext| {
            shell.update(cx, |shell, cx| {
                shell.set_space(2, cx);
                shell.set_selected(7, cx);
                shell.settle = None;
                cx.notify();
            });
            cx.run_until_parked();
        };
        let slide_in = |cx: &mut VisualTestContext, ago: u64| {
            shell.update(cx, |shell, cx| {
                shell.set_space(1, cx);
                shell.set_selected(4, cx);
                if let Some(settle) = shell.settle.as_mut() {
                    settle.start -= Duration::from_millis(ago);
                }
                cx.notify();
            });
            cx.run_until_parked();
            shell.read_with(cx, |shell, _| shell.pages()[0])
        };
        let click = |cx: &mut VisualTestContext, at: gpui::Point<gpui::Pixels>| {
            host.take();
            cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
            cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
            cx.run_until_parked();
            host.take()
        };

        back(cx);
        cx.simulate_mouse_move(point(px(97.), px(y + 400.)), None, Modifiers::none());
        let (space, drawn) = slide_in(cx, 0);
        assert!(
            space == 1 && drawn < 100. - width,
            "the page was drawn at {drawn}"
        );
        shell.update(cx, |shell, _| {
            if let Some(settle) = shell.settle.as_mut() {
                settle.start -= Duration::from_millis(100);
            }
        });
        let now = shell.read_with(cx, |shell, _| shell.pages()[0].1);
        assert!(now > 100. - width && now < 0., "the page is at {now}");
        let calls = click(cx, at);
        assert_eq!(
            calls
                .iter()
                .filter(|call| call.starts_with("select"))
                .count(),
            1,
            "{calls:?}"
        );
        assert!(
            calls.contains(&"select 10".to_string()),
            "behind the slide: {calls:?}"
        );

        back(cx);
        cx.simulate_mouse_move(at, None, Modifiers::none());
        let (_, drawn) = slide_in(cx, 60);
        let over_close = point(px(close + drawn), px(y));
        assert!(
            close + drawn > 0. && close + drawn < close - CLOSE_SIZE,
            "the ✕ is drawn at {}, where it rests at {close}",
            close + drawn
        );
        cx.simulate_mouse_move(over_close, None, Modifiers::none());
        let calls = click(cx, over_close);
        assert!(
            calls.contains(&"select 10".to_string()),
            "over the ✕: {calls:?}"
        );
        assert!(
            !calls.iter().any(|call| call.starts_with("close")),
            "over the ✕: {calls:?}"
        );
    }

    #[gpui::test]
    fn the_way_back_shows_the_tab_once_it_is_back(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx, vec![2], vec![3], 3);
        shell.update(cx, |shell, cx| {
            let page = Page {
                away_from_pinned_url: true,
                ..shell.page(2).clone()
            };
            shell.set_page(2, page, cx)
        });
        let (_, y) = close_button(&shell, cx, 2);
        let favicon = (FAVICON_X + FAVICON_SIZE / 2., y);
        move_to(cx, favicon);
        assert_eq!(
            shell.read_with(cx, |shell, _| shell.hovered_favicon),
            Some(2)
        );
        host.take();
        let at = point(px(favicon.0), px(favicon.1));
        cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        assert_eq!(host.take(), ["card close"], "the press");
        cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        assert_eq!(
            host.take(),
            ["back to pinned url 2", "select 2", "focus page"]
        );
    }

    #[gpui::test]
    fn a_command_click_on_the_way_back_keeps_the_page_in_a_new_tab(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx, vec![2], vec![3], 3);
        shell.update(cx, |shell, cx| {
            let page = Page {
                away_from_pinned_url: true,
                ..shell.page(2).clone()
            };
            shell.set_page(2, page, cx)
        });
        let (_, y) = close_button(&shell, cx, 2);
        let favicon = (FAVICON_X + FAVICON_SIZE / 2., y);
        move_to(cx, favicon);
        host.take();
        let at = point(px(favicon.0), px(favicon.1));
        let command = cx.update(|_, cx| Modifiers::secondary_key(cx));
        cx.simulate_mouse_down(at, MouseButton::Left, command);
        cx.simulate_mouse_up(at, MouseButton::Left, command);
        cx.run_until_parked();
        assert_eq!(
            host.take(),
            ["card close", "duplicate 2", "back to pinned url 2"]
        );
    }

    #[gpui::test]
    fn the_brace_keys_show_the_next_and_previous_tab(cx: &mut TestAppContext) {
        cx.update(bind_keys);
        let (shell, cx, host) = window(cx, vec![2, 3], vec![4], 3);
        cx.update(|window, cx| window.focus(&shell.read(cx).focus_handle.clone(), cx));
        for (key, tab) in [
            ("shift-cmd-}", 4),
            ("shift-cmd-]", 4),
            ("shift-cmd-{", 2),
            ("shift-cmd-[", 2),
        ] {
            shell.update(cx, |shell, cx| shell.set_selected(3, cx));
            host.take();
            cx.simulate_keystrokes(key);
            cx.run_until_parked();
            assert!(host.take().contains(&format!("select {tab}")), "{key}");
        }
    }

    #[derive(Clone, Copy, Debug)]
    enum Back {
        Click,
        Key,
        PageKey,
    }

    fn switch_back(
        cx: &mut TestAppContext,
        back: Back,
        note: bool,
    ) -> (Vec<u64>, Entity<Shell>, &mut VisualTestContext) {
        cx.update(bind_keys);
        let (shell, cx, host) = window(cx, vec![5, 6, 7, 8, 2, 3], vec![4], 2);
        cx.update(|window, cx| window.focus(&shell.read(cx).focus_handle.clone(), cx));
        let middle = |cx: &mut VisualTestContext, tab| {
            let (x, y) = close_button(&shell, cx, tab);
            point(px(x - 100.), px(y))
        };
        let click = |cx: &mut VisualTestContext, tab| {
            let at = middle(cx, tab);
            cx.simulate_mouse_move(at, None, Modifiers::none());
            cx.simulate_click(at, Modifiers::none());
        };
        let at = middle(cx, 2);
        cx.simulate_mouse_move(at, None, Modifiers::none());
        cx.run_until_parked();
        for tab in [3, 2] {
            host.take();
            match (tab, back) {
                (3, _) | (_, Back::Click) => click(cx, tab),
                (_, Back::Key) => cx.simulate_keystrokes("alt-cmd-up"),
                (_, Back::PageKey) => {
                    shell.update(cx, |shell, cx| shell.run_for_page(Command::PreviousTab, cx));
                }
            }
            cx.run_until_parked();
            assert!(host.take().contains(&format!("select {tab}")), "{back:?}");
            shell.update(cx, |shell, cx| {
                shell.set_selected(tab, cx);
                let system = if tab == 3 && note {
                    "com.widevine.alpha"
                } else {
                    ""
                };
                shell.set_media_unsupported(3, system, cx);
            });
            cx.run_until_parked();
        }
        (filled(&shell, cx), shell, cx)
    }

    fn filled(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<u64> {
        shell.read_with(cx, |shell, _| {
            let rows = [2, 3, 4, 5, 6, 7, 8]
                .into_iter()
                .filter(|&tab| tab != shell.selected);
            rows.filter(|&tab| {
                shell
                    .hover_fill(Row::Tab(tab))
                    .is_some_and(|fill| fill > 0.)
            })
            .collect()
        })
    }

    #[gpui::test]
    fn a_row_let_go_is_not_drawn_pressed_once_another_is_shown(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx, vec![2], vec![3, 4], 3);
        let (x, y) = close_button(&shell, cx, 4);
        let middle = point(px(x - 100.), px(y));
        let pressed = |shell: &Entity<Shell>, cx: &mut VisualTestContext| {
            shell.read_with(cx, |shell, _| shell.pressed(Row::Tab(4)))
        };
        host.take();
        cx.simulate_mouse_down(middle, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        assert!(pressed(&shell, cx), "held");
        shell.update(cx, |shell, cx| shell.set_selected(4, cx));
        cx.run_until_parked();
        cx.simulate_mouse_up(middle, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        assert!(!pressed(&shell, cx), "let go");
        cx.simulate_mouse_move(point(px(900.), px(y)), None, Modifiers::none());
        shell.update(cx, |shell, cx| shell.set_selected(3, cx));
        cx.run_until_parked();
        assert!(!pressed(&shell, cx), "another tab shown");
        assert_eq!(filled(&shell, cx), Vec::<u64>::new());
    }

    #[gpui::test]
    fn switching_back_leaves_one_row_selected(cx: &mut TestAppContext) {
        for back in [Back::Click, Back::Key, Back::PageKey] {
            for note in [false, true] {
                let (filled, ..) = switch_back(cx, back, note);
                assert_eq!(filled, Vec::<u64>::new(), "{back:?}, note {note}");
            }
        }
        let (_, shell, cx) = switch_back(cx, Back::PageKey, false);
        let (x, y) = close_button(&shell, cx, 3);
        move_to(cx, (x - 101., y));
        assert_eq!(
            filled(&shell, cx),
            [3],
            "the pointer moved on the row it rests on"
        );
    }

    #[gpui::test]
    fn a_row_names_its_host_off_its_pinned_host_and_in_developer_mode(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx, vec![2, 3], vec![4, 5], 4);
        host.pinned_urls
            .borrow_mut()
            .insert(2, "https://p.example/".into());
        host.pinned_urls
            .borrow_mut()
            .insert(3, "https://p.example/".into());
        let report = |cx: &mut VisualTestContext, tab, url: &str, away, developer_mode| {
            shell.update(cx, |shell, cx| {
                let page = Page {
                    url: gpui::SharedString::from(url.to_owned()),
                    away_from_pinned_url: away,
                    developer_mode,
                    ..shell.page(tab).clone()
                };
                shell.set_page(tab, page, cx);
            });
        };
        report(cx, 2, "https://www.other.example/a", true, false);
        report(cx, 3, "https://p.example/signin", true, false);
        report(cx, 4, "http://localhost:3000/", false, true);
        report(cx, 5, "https://q.example/", false, false);
        let lines = shell.read_with(cx, |shell, _| [2, 3, 4, 5].map(|tab| shell.host_line(tab)));
        assert_eq!(
            lines,
            [
                Some("other.example".into()),
                None,
                Some("localhost".into()),
                None
            ]
        );
        report(cx, 2, "https://p.example/", false, false);
        assert_eq!(shell.read_with(cx, |shell, _| shell.host_line(2)), None);
    }

    #[gpui::test]
    fn a_middle_press_on_a_row_closes_its_tab(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx, vec![2, 3], vec![4, 5], 4);
        shell.update(cx, |shell, cx| {
            let page = Page {
                unloaded: true,
                ..shell.page(2).clone()
            };
            shell.set_page(2, page, cx);
        });
        let middle = |cx: &mut VisualTestContext, tab| {
            let (_, y) = close_button(&shell, cx, tab);
            cx.simulate_mouse_down(
                point(px(60.), px(y)),
                MouseButton::Middle,
                Modifiers::none(),
            );
            cx.simulate_mouse_up(
                point(px(60.), px(y)),
                MouseButton::Middle,
                Modifiers::none(),
            );
            cx.run_until_parked();
        };
        host.take();
        middle(cx, 5);
        middle(cx, 3);
        middle(cx, 2);
        let asked = host.take();
        let closes: Vec<_> = asked
            .iter()
            .filter(|call| call.starts_with("close "))
            .collect();
        assert_eq!(closes, ["close 5", "close 3"]);
        assert_eq!(shell.read_with(cx, |shell, _| shell.selected), 4);
    }

    #[gpui::test]
    fn a_today_tab_without_its_page_still_closes(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx, vec![2], vec![4, 5], 4);
        shell.update(cx, |shell, cx| {
            let page = Page {
                unloaded: true,
                ..shell.page(5).clone()
            };
            shell.set_page(5, page, cx);
        });
        let today = close_button(&shell, cx, 5);
        move_to(cx, today);
        assert!(shell.read_with(cx, |shell, _| shell.closable(5)));
        assert_eq!(hovered_glyph(&shell, cx), Some(CLOSE));
        host.take();
        cx.simulate_click(point(px(today.0), px(today.1)), Modifiers::none());
        cx.run_until_parked();
        assert_eq!(host.take(), ["close 5"]);
    }

    #[gpui::test]
    fn a_speaker_logs_its_place_once_and_again_where_the_rows_button_moves_it(
        cx: &mut TestAppContext,
    ) {
        let (shell, cx, _host) = window(cx, vec![2], vec![4, 5], 4);
        let heard = || {
            let lines = crate::heard::take();
            crate::heard::listen();
            (lines.into_iter())
                .filter(|line| line.starts_with("browser: speaker "))
                .collect::<Vec<_>>()
        };
        let place = |line: &str| {
            let at = line.strip_prefix("browser: speaker 5 at ");
            let at = at.unwrap_or_else(|| panic!("not the playing tab's line alone: {line}"));
            let (x, y) = at.split_once(' ').expect("x and y");
            let number = |text: &str| text.parse::<f32>().expect("a number and nothing else");
            (number(x), number(y))
        };
        let draw_again = |shell: &Entity<Shell>, cx: &mut VisualTestContext| {
            shell.update(cx, |_, cx| cx.notify());
            cx.run_until_parked();
        };
        crate::heard::listen();
        shell.update(cx, |shell, cx| {
            let page = Page {
                audible: true,
                ..Page::default()
            };
            shell.set_page(5, page, cx);
        });
        cx.run_until_parked();
        let lines = heard();
        assert_eq!(lines.len(), 1, "one line where it's first drawn: {lines:?}");
        let rest = place(&lines[0]);
        draw_again(&shell, cx);
        assert_eq!(heard(), [""; 0], "drawn again where it was");

        let button = close_button(&shell, cx, 5);
        move_to(cx, button);
        let lines = heard();
        assert_eq!(lines.len(), 1, "one line where it moved: {lines:?}");
        let moved = place(&lines[0]);
        assert!(moved.0 < rest.0, "before the button: {moved:?}, {rest:?}");
        assert_eq!(moved.1, rest.1, "on its row's line still");
        draw_again(&shell, cx);
        assert_eq!(heard(), [""; 0], "drawn again where it moved to");

        let silent = close_button(&shell, cx, 4);
        move_to(cx, silent);
        let lines = heard();
        assert_eq!(lines.len(), 1, "one line back at its place: {lines:?}");
        assert_eq!(place(&lines[0]), rest);
        crate::heard::take();
    }

    #[gpui::test]
    fn the_row_buttons_say_what_they_do(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx, vec![2, 3], vec![4, 5], 4);
        shell.update(cx, |shell, cx| {
            shell.set_page(
                5,
                Page {
                    audible: true,
                    ..Page::default()
                },
                cx,
            );
            shell.set_page(
                3,
                Page {
                    unloaded: true,
                    ..Page::default()
                },
                cx,
            );
        });
        cx.simulate_a11y_activation();
        cx.run_until_parked();
        let button = |cx: &mut VisualTestContext, name: &str| {
            let tree = cx.a11y_tree().expect("GPUI built a tree");
            let found = tree
                .nodes
                .into_iter()
                .find(|(_, node)| node.role() == Role::Button && node.label() == Some(name));
            found.map(|(id, _)| id)
        };
        assert!(button(cx, "Mute").is_some());
        assert!(button(cx, "Close Tab").is_none(), "only under the pointer");
        for (tab, name) in [(2, "Unload Tab"), (3, "Remove Tab"), (5, "Close Tab")] {
            let at = close_button(&shell, cx, tab);
            move_to(cx, at);
            assert!(button(cx, name).is_some(), "{name}");
        }

        host.take();
        let close = button(cx, "Close Tab").expect("Video's ✕");
        cx.simulate_a11y_action(close, Action::Click);
        cx.run_until_parked();
        assert!(host.take().contains(&"close 5".to_owned()));
        shell.update(cx, |shell, cx| {
            shell.set_page(
                5,
                Page {
                    audible: true,
                    muted: true,
                    ..Page::default()
                },
                cx,
            )
        });
        cx.run_until_parked();
        assert!(button(cx, "Unmute").is_some());
    }

    fn drawn_button(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> &'static str {
        shell.read_with(cx, |shell, _| shell.drawn_hover.2)
    }

    fn report_lists(
        shell: &Entity<Shell>,
        cx: &mut VisualTestContext,
        pinned: Vec<u64>,
        today: Vec<u64>,
    ) {
        shell.update(cx, |shell, cx| {
            shell.set_tabs(1, pinned, today, Vec::new(), Folders::default(), cx)
        });
        cx.run_until_parked();
    }

    #[gpui::test]
    fn an_unloaded_pinned_rows_button_removes_it_and_undo_pins_it_again(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx, vec![2, 3], vec![4, 5], 4);
        host.pinned_urls
            .borrow_mut()
            .insert(3, "https://p.example/".into());
        shell.update(cx, |shell, cx| {
            let page = Page {
                unloaded: true,
                ..shell.page(3).clone()
            };
            shell.set_page(3, page, cx);
        });
        let remove = close_button(&shell, cx, 3);
        move_to(cx, remove);
        assert_eq!(drawn_button(&shell, cx), "remove");
        host.take();
        host.take_edits();
        cx.simulate_click(point(px(remove.0), px(remove.1)), Modifiers::none());
        cx.run_until_parked();
        assert_eq!(host.take_edits(), ["pinned 3 false", "close 3"]);
        assert!(!host.take().iter().any(|call| call.starts_with("select")));
        assert_eq!(
            shell.read_with(cx, |shell, _| shell.history.titles().0),
            Some("Remove Tab")
        );
        assert_eq!(host.undo_toasts.borrow().as_slice(), ["Tab Removed"]);
        report_lists(&shell, cx, vec![2], vec![4, 5]);
        assert_eq!(
            shell.read_with(cx, |shell, _| shell.today().to_vec()),
            [4, 5]
        );

        host.pinned_urls.borrow_mut().clear();
        shell.update(cx, |shell, cx| shell.run(Command::Undo, "ui", cx));
        assert_eq!(
            host.take_edits(),
            [
                "reopen 3 as 1001",
                "move 1001 true 0 1",
                "pinned url 1001 https://p.example/"
            ]
        );
        assert!(!host.take().iter().any(|call| call.starts_with("select")));
        report_lists(&shell, cx, vec![2, 1001], vec![4, 5]);
        assert_eq!(
            shell.read_with(cx, |shell, _| shell.pinned().to_vec()),
            [2, 1001]
        );
        assert_eq!(
            shell.read_with(cx, |shell, _| shell.today().to_vec()),
            [4, 5]
        );
    }

    #[gpui::test]
    fn the_remove_button_waits_for_the_pointer_to_leave_the_row_it_unloaded(
        cx: &mut TestAppContext,
    ) {
        let (shell, cx, host) = window(cx, vec![2, 3], vec![4], 4);
        let button = close_button(&shell, cx, 2);
        move_to(cx, button);
        assert_eq!(drawn_button(&shell, cx), "−");
        host.take_edits();
        cx.simulate_click(point(px(button.0), px(button.1)), Modifiers::none());
        cx.run_until_parked();
        assert_eq!(host.take_edits(), ["close 2"]);
        shell.update(cx, |shell, cx| {
            let page = Page {
                unloaded: true,
                ..shell.page(2).clone()
            };
            shell.set_page(2, page, cx);
        });
        cx.run_until_parked();
        assert_eq!(drawn_button(&shell, cx), "0");
        cx.simulate_click(point(px(button.0), px(button.1)), Modifiers::none());
        cx.run_until_parked();
        assert!(
            !host
                .take_edits()
                .iter()
                .any(|edit| edit.starts_with("pinned"))
        );
        cx.simulate_mouse_down(
            point(px(60.), px(button.1)),
            MouseButton::Middle,
            Modifiers::none(),
        );
        cx.simulate_mouse_up(
            point(px(60.), px(button.1)),
            MouseButton::Middle,
            Modifiers::none(),
        );
        cx.run_until_parked();
        assert!(host.take_edits().is_empty(), "a middle press");
        cx.simulate_click(point(px(60.), px(button.1)), Modifiers::none());
        cx.run_until_parked();
        assert_eq!(drawn_button(&shell, cx), "remove", "pressed");

        let below = close_button(&shell, cx, 3);
        move_to(cx, below);
        cx.simulate_click(point(px(below.0), px(below.1)), Modifiers::none());
        cx.run_until_parked();
        shell.update(cx, |shell, cx| {
            let page = Page {
                unloaded: true,
                ..shell.page(3).clone()
            };
            shell.set_page(3, page, cx);
        });
        cx.run_until_parked();
        assert_eq!(drawn_button(&shell, cx), "0");
        move_to(cx, button);
        move_to(cx, below);
        assert_eq!(drawn_button(&shell, cx), "remove", "left and back");
    }

    #[gpui::test]
    fn a_pinned_tab_in_a_folder_is_removed_and_comes_back_in_it(cx: &mut TestAppContext) {
        let folders = Folders {
            folders: HashMap::from([(5, ("Reading".into(), true))]),
            parents: HashMap::from([(6, 5), (7, 5)]),
            ..Default::default()
        };
        let (shell, cx, host) = window_with(cx, vec![2, 5, 6, 7], vec![4], 4, folders.clone());
        shell.update(cx, |shell, cx| {
            let page = Page {
                unloaded: true,
                ..shell.page(7).clone()
            };
            shell.set_page(7, page, cx);
        });
        let remove = close_button(&shell, cx, 7);
        move_to(cx, remove);
        assert_eq!(drawn_button(&shell, cx), "remove");
        host.take_edits();
        cx.simulate_click(point(px(remove.0), px(remove.1)), Modifiers::none());
        cx.run_until_parked();
        assert_eq!(host.take_edits(), ["pinned 7 false", "close 7"]);
        let folders_after = Folders {
            parents: HashMap::from([(6, 5)]),
            ..folders
        };
        shell.update(cx, |shell, cx| {
            shell.set_tabs(1, vec![2, 5, 6], vec![4], Vec::new(), folders_after, cx)
        });
        shell.update(cx, |shell, cx| shell.run(Command::Undo, "ui", cx));
        assert_eq!(
            host.take_edits(),
            ["reopen 7 as 1001", "move 1001 true 5 1"]
        );
    }

    #[gpui::test]
    fn a_click_after_a_key_acts_on_the_row_under_the_pointer(cx: &mut TestAppContext) {
        cx.update(bind_keys);
        for (page, drawn) in [(false, false), (false, true), (true, false), (true, true)] {
            let (shell, cx, host) = window(cx, vec![2, 3], vec![4], 4);
            cx.update(|window, cx| window.focus(&shell.read(cx).focus_handle.clone(), cx));
            let (x, y) = close_button(&shell, cx, 2);
            let at = point(px(x - 100.), px(y));
            cx.simulate_mouse_move(at, None, Modifiers::none());
            cx.simulate_click(at, Modifiers::none());
            cx.run_until_parked();
            assert!(host.take().contains(&"select 2".into()));
            shell.update(cx, |shell, cx| shell.set_selected(2, cx));
            cx.run_until_parked();
            if page {
                shell.update(cx, |shell, cx| shell.run_for_page(Command::TogglePin, cx));
            } else {
                cx.simulate_keystrokes("cmd-d");
            }
            shell.update(cx, |shell, cx| {
                shell.set_tabs(1, vec![3], vec![2, 4], Vec::new(), Folders::default(), cx)
            });
            if drawn {
                cx.run_until_parked();
                assert_eq!(filled(&shell, cx), Vec::<u64>::new(), "page {page}");
            }
            cx.simulate_click(at, Modifiers::none());
            assert!(
                host.take().contains(&"select 3".into()),
                "page {page}, drawn {drawn}"
            );
        }
    }

    #[gpui::test]
    fn command_and_shift_clicks_choose_rows_to_close_or_copy_together(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx, vec![2], vec![3, 4, 5, 6], 3);
        shell.update(cx, |shell, cx| {
            for tab in 2..=6 {
                let url = format!("https://{tab}.example/").into();
                shell.set_page(
                    tab,
                    Page {
                        url,
                        ..shell.page(tab).clone()
                    },
                    cx,
                );
            }
        });
        let at = |cx: &mut VisualTestContext, tab| {
            let (x, y) = close_button(&shell, cx, tab);
            point(px(x - 100.), px(y))
        };
        let chosen =
            |cx: &mut VisualTestContext| shell.read_with(cx, |shell, _| shell.chosen_in_order());
        let command = cx.update(|_, cx| Modifiers::secondary_key(cx));
        host.take();
        let five = at(cx, 5);
        cx.simulate_click(five, command);
        assert_eq!(chosen(cx), [3, 5]);
        let six = at(cx, 6);
        cx.simulate_click(six, Modifiers::shift());
        assert_eq!(chosen(cx), [3, 5, 6]);
        assert!(!host.take().iter().any(|call| call.starts_with("select")));

        shell.update(cx, |shell, cx| shell.run(Command::CopyUrl, "keys", cx));
        let links = "copy https://3.example/\nhttps://5.example/\nhttps://6.example/";
        assert!(host.take().contains(&links.to_string()));
        shell.update(cx, |shell, cx| shell.run(Command::Stop, "keys", cx));
        assert!(chosen(cx).is_empty());

        cx.simulate_click(five, command);
        cx.simulate_click(six, command);
        let two = at(cx, 2);
        cx.simulate_click(two, Modifiers::shift());
        assert_eq!(chosen(cx), [2, 3, 4, 5, 6]);
        cx.simulate_click(two, command);
        host.take_edits();
        shell.update(cx, |shell, cx| shell.run(Command::CloseTab, "keys", cx));
        assert_eq!(
            host.take_edits(),
            ["close 6", "close 5", "close 4", "close 3"]
        );
        assert!(chosen(cx).is_empty());
        shell.update(cx, |shell, cx| shell.undo(cx));
        let reopened = host.take_edits();
        assert!(reopened.len() == 4 && reopened.iter().all(|edit| edit.starts_with("reopen")));

        cx.simulate_click(five, command);
        assert_eq!(chosen(cx), [3, 5]);
        cx.simulate_click(six, Modifiers::none());
        assert!(chosen(cx).is_empty());
    }

    #[gpui::test]
    fn a_press_on_a_chosen_row_lets_the_rows_go_only_once_it_is_a_click(cx: &mut TestAppContext) {
        let (shell, cx, _host) = window(cx, Vec::new(), vec![2, 3, 4, 5, 6], 2);
        let at = |cx: &mut VisualTestContext, tab| {
            let (x, y) = close_button(&shell, cx, tab);
            point(px(x - 100.), px(y))
        };
        let chosen =
            |cx: &mut VisualTestContext| shell.read_with(cx, |shell, _| shell.chosen_in_order());
        let command = cx.update(|_, cx| Modifiers::secondary_key(cx));
        let (four, six) = (at(cx, 4), at(cx, 6));
        cx.simulate_click(four, command);
        cx.simulate_click(six, command);
        assert_eq!(chosen(cx), [2, 4, 6]);

        cx.simulate_mouse_down(six, MouseButton::Left, Modifiers::none());
        assert_eq!(chosen(cx), [2, 4, 6]);
        cx.simulate_mouse_up(six, MouseButton::Left, Modifiers::none());
        assert!(chosen(cx).is_empty());

        cx.simulate_click(four, command);
        assert_eq!(chosen(cx), [2, 4]);
        let three = at(cx, 3);
        cx.simulate_mouse_down(three, MouseButton::Left, Modifiers::none());
        assert!(chosen(cx).is_empty());
    }

    #[gpui::test]
    fn new_tab_s_plate_has_no_developer_outline(cx: &mut TestAppContext) {
        let host = Rc::new(Recorder::default());
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(host, cx));
        shell.update(cx, |shell, cx| {
            let space = (1, "Space".into(), None, 1, "".into(), "".into(), "".into());
            shell.set_spaces(vec![space], cx);
            shell.set_space(1, cx);
            shell.set_tabs(1, Vec::new(), vec![1], Vec::new(), Folders::default(), cx);
            let page = Page {
                url: "http://localhost:3000/".into(),
                developer_mode: true,
                ..Page::default()
            };
            shell.set_page(1, page, cx);
            shell.set_selected(1, cx);
        });
        let outlined = |shell: &Entity<Shell>, cx: &mut VisualTestContext| {
            shell.update(cx, |_, cx| cx.notify());
            cx.run_until_parked();
            shell.read_with(cx, |shell, _| shell.developer_outline_drawn.get())
        };
        let on_its_row = outlined(&shell, cx);
        assert_eq!(on_its_row.map(|(tab, _)| tab), Some(1));
        shell.update(cx, |shell, cx| shell.set_new_tab(true, cx));
        assert_eq!(outlined(&shell, cx), None);
        shell.update(cx, |shell, cx| shell.set_new_tab(false, cx));
        assert_eq!(outlined(&shell, cx), on_its_row);
    }
}
