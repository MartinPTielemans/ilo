use std::{cell::RefCell, collections::HashMap, ops::Range, rc::Rc};

use gpui::{
    AnyElement, App, Bounds, Context, Div, Entity, FocusHandle, Focusable, FontWeight, Global,
    KeyBinding, MouseButton, PathBuilder, Pixels, Point, Rgba, ScrollStrategy, SharedString,
    Stateful, Subscription, TitlebarOptions, UniformListScrollHandle, Window,
    WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind, WindowOptions,
    accesskit::Role, actions, canvas, div, point, prelude::*, px, rgb, rgba, size, svg,
    uniform_list,
};

use crate::{
    dismissal::{By, Close, Why},
    elevation::Level,
    palette::{Palette, STATE_HOVERED, STATE_PRESSED},
    shell::KEY_CONTEXT,
    space_icon::{self, GLYPHS, SpaceIcon, has_icon},
    text_input::{self, Colors, TextInput},
};

mod emoji;

pub use emoji::Recents;
use emoji::{Drawable, Grid, Row};
use emojis::SkinTone;

actions!(icon_picker, [Dismiss, Keep, Up, Down]);

use crate::tokens::icon_picker::ARROW;
use crate::tokens::icon_picker::ARROW_X;
use crate::tokens::icon_picker::CARD;
pub use crate::tokens::icon_picker::WIDTH;
pub const ARROW_TIP: (f32, f32) = (ARROW_X, 0.);
use crate::tokens::icon_picker::ARROW_FOOT_RADIUS;
use crate::tokens::icon_picker::ARROW_TIP_RADIUS;
use crate::tokens::icon_picker::RADIUS;
pub const HEIGHT: f32 = ARROW + CARD;
use crate::tokens::icon_picker::BELOW_ICON;
use crate::tokens::icon_picker::LABEL;
use crate::tokens::icon_picker::SEGMENT_WIDTH;
use crate::tokens::icon_picker::SEGMENTS_FILL;
use crate::tokens::icon_picker::SEGMENTS_HEIGHT;
use crate::tokens::icon_picker::SEGMENTS_RADIUS;
use crate::tokens::icon_picker::SEGMENTS_TOP;
use crate::tokens::icon_picker::TRASH_GAP;
use crate::tokens::icon_picker::TRASH_GLYPH;
const COLUMNS: usize = 8;
use crate::tokens::icon_picker::CARET;
use crate::tokens::icon_picker::CHOSEN;
use crate::tokens::icon_picker::GLYPH_SIZE;
use crate::tokens::icon_picker::GRID_TOP;
use crate::tokens::icon_picker::GRID_X;
use crate::tokens::icon_picker::HINT;
use crate::tokens::icon_picker::HOVERED;
use crate::tokens::icon_picker::PITCH;
use crate::tokens::icon_picker::PLATE;
use crate::tokens::icon_picker::PLATE_RADIUS;
use crate::tokens::text;

pub trait Host {
    fn show(&self, window: u64, left: f32, top: f32);
    fn hide(&self);
    fn keep_recents(&self, recents: &str);
    fn draws(&self, _emoji: &str) -> bool {
        true
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tab {
    Emoji,
    Icon,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Subject {
    Space(u64),
    Tab(u64),
    Folder(u64),
}

impl Subject {
    fn picker_name(self) -> &'static str {
        match self {
            Subject::Space(_) => "Space Icon",
            Subject::Tab(_) => "Tab Icon",
            Subject::Folder(_) => "Folder Icon",
        }
    }

    fn tabs(self) -> &'static [Tab] {
        match self {
            Subject::Space(_) => &[Tab::Icon],
            Subject::Tab(_) | Subject::Folder(_) => &[Tab::Emoji],
        }
    }
}

impl std::fmt::Display for Subject {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Subject::Space(space) => write!(f, "{space}"),
            Subject::Tab(tab) => write!(f, "tab {tab}"),
            Subject::Folder(folder) => write!(f, "folder {folder}"),
        }
    }
}

pub type Picked = Rc<dyn Fn(&str, &mut App)>;

struct Picking {
    subject: Subject,
    icon: SharedString,
    tab: Tab,
    picked: Picked,
    query: String,
    grid: Grid,
    selected: Option<usize>,
    tones: bool,
    drawn: bool,
    placed: Placed,
    _edit: Option<Subscription>,
}

type Placed = Rc<RefCell<HashMap<String, (i32, i32)>>>;

fn placed(placed: &Placed, name: String) -> impl IntoElement + use<> {
    let placed = placed.clone();
    gpui::canvas(
        |_, _, _| {},
        move |bounds, _, _, _| {
            let centre = bounds.center();
            let at = (
                f32::from(centre.x).round() as i32,
                f32::from(centre.y).round() as i32,
            );
            if placed.borrow_mut().insert(name.clone(), at) != Some(at) {
                log!("browser: icon picker {name} at {} {}", at.0, at.1);
            }
        },
    )
    .absolute()
    .inset_0()
}

pub struct IconPicker {
    host: Rc<dyn Host>,
    focus: FocusHandle,
    search: Entity<TextInput>,
    scroll: UniformListScrollHandle,
    recents: Recents,
    drawable: Option<Drawable>,
    picking: Option<Picking>,
    a11y: bool,
}

struct IconPickerWindow(WindowHandle<IconPicker>);

impl Global for IconPickerWindow {}

pub fn open(
    host: Rc<dyn Host>,
    recents: Recents,
    cx: &mut App,
) -> Option<WindowHandle<IconPicker>> {
    let bounds = Bounds::new(point(px(0.), px(0.)), size(px(WIDTH), px(HEIGHT)));
    open_at(host, recents, bounds, false, cx)
}

pub fn open_at(
    host: Rc<dyn Host>,
    recents: Recents,
    bounds: Bounds<Pixels>,
    show: bool,
    cx: &mut App,
) -> Option<WindowHandle<IconPicker>> {
    cx.bind_keys([
        KeyBinding::new("escape", Dismiss, Some("IconPicker")),
        KeyBinding::new("enter", Keep, Some("IconPicker")),
        KeyBinding::new("up", Up, Some("IconPicker")),
        KeyBinding::new("down", Down, Some("IconPicker")),
    ]);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: (!show).then_some(TitlebarOptions {
            title: None,
            appears_transparent: true,
            traffic_light_position: None,
        }),
        kind: WindowKind::Floating,
        show,
        focus: show,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    };
    let window = cx.open_window(options, |_, cx| {
        let search = cx.new(|cx| {
            TextInput::new("Search", cx).follows(|_| Colors {
                placeholder: rgba(HINT).into(),
                caret: Some(rgb(CARET).into()),
                selection: Some(rgba(HOVERED).into()),
            })
        });
        cx.new(|cx| IconPicker {
            host,
            focus: cx.focus_handle(),
            search,
            scroll: UniformListScrollHandle::new(),
            recents,
            drawable: None,
            picking: None,
            a11y: false,
        })
    });
    match window {
        Ok(window) => {
            cx.set_global(IconPickerWindow(window));
            Some(window)
        }
        Err(error) => {
            log!("couldn't open the icon picker's window: {error}");
            None
        }
    }
}

pub fn corners() -> [(f32, f32, f32); 6] {
    [
        (ARROW_X, 0., ARROW_TIP_RADIUS),
        (ARROW_X + ARROW, ARROW, ARROW_FOOT_RADIUS),
        (WIDTH, ARROW, RADIUS),
        (WIDTH, HEIGHT, RADIUS),
        (0., HEIGHT, RADIUS),
        (0., ARROW, 0.),
    ]
}

pub fn show(
    over: u64,
    subject: Subject,
    icon: SharedString,
    anchor: Point<f32>,
    picked: Picked,
    cx: &mut App,
) {
    crate::lazy_window::ready::<IconPicker>(cx);
    let Some(window) = cx.try_global::<IconPickerWindow>().map(|picker| picker.0) else {
        return;
    };
    window
        .update(cx, |picker, window, cx| {
            let tab = subject.tabs()[0];
            log!("browser: icon picker for {subject} on {}", tab.name());
            picker.picking = Some(Picking {
                subject,
                icon,
                tab,
                picked,
                query: String::new(),
                grid: Grid::default(),
                selected: None,
                tones: false,
                drawn: false,
                placed: Placed::default(),
                _edit: None,
            });
            picker.show_tab(tab, window, cx);
            picker
                .host
                .show(over, anchor.x - ARROW_X, anchor.y + BELOW_ICON - ARROW);
            cx.notify();
        })
        .ok();
}

pub fn entity(cx: &App) -> Option<Entity<IconPicker>> {
    cx.try_global::<IconPickerWindow>()?.0.entity(cx).ok()
}

pub fn leave(cx: &mut App) {
    if let Some(window) = cx.try_global::<IconPickerWindow>().map(|picker| picker.0) {
        window
            .update(cx, |picker, _, cx| {
                picker.close(Close::new(Why::FocusLeft, By::Code), cx)
            })
            .ok();
    }
}

pub fn dismissed(cx: &mut App) {
    if let Some(window) = cx.try_global::<IconPickerWindow>().map(|picker| picker.0) {
        let close = Close::left(cx.active_window().is_none());
        window
            .update(cx, |picker, _, cx| picker.close(close, cx))
            .ok();
    }
}

pub fn is_open(cx: &App) -> bool {
    open_for(cx).is_some()
}

pub fn typing(cx: &mut App) -> bool {
    let Some(picker) = cx.try_global::<IconPickerWindow>().map(|picker| picker.0) else {
        return false;
    };
    is_open(cx)
        && (picker.update(cx, |_, window, cx| text_input::window_typed_in(window, cx)))
            .unwrap_or(false)
}

pub fn open_for(cx: &App) -> Option<Subject> {
    let picker = cx.try_global::<IconPickerWindow>()?.0.read(cx).ok()?;
    picker.picking.as_ref().map(|picking| picking.subject)
}

impl Tab {
    fn name(self) -> &'static str {
        match self {
            Tab::Emoji => "emoji",
            Tab::Icon => "icon",
        }
    }
}

impl IconPicker {
    fn show_tab(&mut self, tab: Tab, window: &mut Window, cx: &mut Context<Self>) {
        let Some(picking) = &mut self.picking else {
            return;
        };
        picking.tab = tab;
        picking.tones = false;
        picking.placed.borrow_mut().clear();
        picking._edit = None;
        if tab == Tab::Icon {
            window.focus(&self.focus, cx);
            cx.notify();
            return;
        }
        picking.query.clear();
        let host = &self.host;
        let drawable = self
            .drawable
            .get_or_insert_with(|| Drawable::new(|emoji| host.draws(emoji)));
        drawable.ask_tone(self.recents.tone(), |emoji| host.draws(emoji));
        picking.grid = Grid::new("", &self.recents, drawable);
        picking.selected = current(&picking.icon, &picking.grid);
        self.search.update(cx, |field, cx| {
            field.reset(SharedString::default(), window, cx)
        });
        self.scroll_to_selected(ScrollStrategy::Center);
        if let Some(picking) = &mut self.picking {
            picking._edit = Some(cx.observe_in(&self.search, window, |picker, field, _, cx| {
                let text = field.read(cx).text().to_string();
                picker.searched(&text, cx);
            }));
        }
        window.focus(&self.search.focus_handle(cx), cx);
        cx.notify();
    }

    fn searched(&mut self, text: &str, cx: &mut Context<Self>) {
        let Some(picking) = &mut self.picking else {
            return;
        };
        if picking.tab != Tab::Emoji || picking.query == text {
            return;
        }
        if self.drawable.is_none() {
            return;
        }
        picking.query = text.to_string();
        self.regrid(cx);
    }

    fn regrid(&mut self, cx: &mut Context<Self>) {
        let (Some(picking), Some(drawable)) = (&mut self.picking, &self.drawable) else {
            return;
        };
        let text = picking.query.as_str();
        picking.grid = Grid::new(text, &self.recents, drawable);
        picking.selected = if text.trim().is_empty() {
            current(&picking.icon, &picking.grid)
        } else {
            (!picking.grid.items.is_empty()).then_some(0)
        };
        if picking.selected.is_some() {
            self.scroll_to_selected(ScrollStrategy::Center);
        } else {
            self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        }
        cx.notify();
    }

    fn scroll_to_selected(&self, strategy: ScrollStrategy) {
        let Some(picking) = &self.picking else {
            return;
        };
        if let Some(row) = picking.selected.and_then(|item| picking.grid.row_of(item)) {
            self.scroll.scroll_to_item(row, strategy);
        }
    }

    fn go(&mut self, across: isize, down: isize, cx: &mut Context<Self>) -> bool {
        let Some(picking) = self
            .picking
            .as_mut()
            .filter(|picking| picking.tab == Tab::Emoji)
        else {
            return false;
        };
        if self.search.read(cx).composing() {
            return false;
        }
        picking.selected = picking.grid.step(picking.selected, across, down);
        self.scroll_to_selected(ScrollStrategy::Nearest);
        cx.notify();
        true
    }

    fn up(&mut self, _: &Up, _: &mut Window, cx: &mut Context<Self>) {
        self.go(0, -1, cx);
    }

    fn down(&mut self, _: &Down, _: &mut Window, cx: &mut Context<Self>) {
        self.go(0, 1, cx);
    }

    fn left(&mut self, _: &text_input::Left, _: &mut Window, cx: &mut Context<Self>) {
        if self.search.read(cx).text().is_empty() && self.go(-1, 0, cx) {
            cx.stop_propagation();
        }
    }

    fn right(&mut self, _: &text_input::Right, _: &mut Window, cx: &mut Context<Self>) {
        if self.search.read(cx).text().is_empty() && self.go(1, 0, cx) {
            cx.stop_propagation();
        }
    }

    fn pick_tone(&mut self, tone: SkinTone, cx: &mut Context<Self>) {
        let Some(picking) = &mut self.picking else {
            return;
        };
        picking.tones = false;
        picking.placed.borrow_mut().clear();
        if tone != self.recents.tone() {
            let host = &self.host;
            if let Some(drawable) = &mut self.drawable {
                drawable.ask_tone(tone, |emoji| host.draws(emoji));
            }
            self.recents.set_tone(tone);
            self.host.keep_recents(&self.recents.to_text());
            self.regrid(cx);
        }
        cx.notify();
    }

    fn tone_button(&self, picking: &Picking, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let a11y = self.a11y;
        let plate = |id: (&'static str, usize), tone: SkinTone| {
            div()
                .id(id)
                .size(px(emoji::TONE_PLATE))
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .rounded(px(SEGMENTS_RADIUS))
                .hover(|plate| plate.bg(Palette::on_dark(STATE_HOVERED)))
                .active(|plate| plate.bg(Palette::on_dark(STATE_PRESSED)))
                .text_size(px(emoji::TONE_EMOJI))
                .child(emoji::hand(tone))
        };
        let shown = self.recents.tone();
        let tones = picking.tones.then(|| {
            emoji::TONES.iter().enumerate().map(|(index, &tone)| {
                plate(("icon-picker-tone", index), tone)
                    .child(placed(&picking.placed, format!("tone {index}")))
                    .when(a11y, |plate| {
                        let name = emoji::tone_name(tone);
                        plate
                            .role(Role::ListBoxOption)
                            .aria_label(name)
                            .aria_selected(tone == shown)
                    })
                    .when(tone == shown, |plate| plate.bg(rgba(CHOSEN)))
                    .on_click(cx.listener(move |picker, _, window, cx| {
                        picker.pick_tone(tone, cx);
                        window.focus(&picker.search.focus_handle(cx), cx);
                    }))
            })
        });
        let button = (!picking.tones).then(|| {
            let name = format!("Skin Tone, {}", emoji::tone_name(shown));
            let plate = plate(("icon-picker-tones", 0), shown)
                .child(placed(&picking.placed, "tones".to_string()));
            let plate = plate.when(a11y, |plate| {
                plate
                    .role(Role::Button)
                    .aria_label(name)
                    .aria_expanded(false)
            });
            plate.on_click(cx.listener(|picker, _, window, cx| {
                if let Some(picking) = &mut picker.picking {
                    picking.tones = true;
                    picking.placed.borrow_mut().clear();
                    cx.notify();
                }
                window.focus(&picker.search.focus_handle(cx), cx);
            }))
        });
        div()
            .id("icon-picker-tone-list")
            .when(a11y && picking.tones, |tones| {
                tones.role(Role::ListBox).aria_label("Skin Tone")
            })
            .flex()
            .flex_none()
            .children(tones.into_iter().flatten())
            .children(button)
    }

    fn pick_emoji(&mut self, item: usize, cx: &mut Context<Self>) {
        let Some(emoji) = self
            .picking
            .as_ref()
            .and_then(|picking| picking.grid.items.get(item).copied())
        else {
            return;
        };
        let emoji = emoji.as_str();
        self.recents.push(emoji);
        self.host.keep_recents(&self.recents.to_text());
        self.pick(emoji, cx);
    }

    fn pick(&mut self, icon: &str, cx: &mut Context<Self>) {
        let Some(picking) = self.picking.take() else {
            return;
        };
        self.host.hide();
        if icon != picking.icon.as_ref() {
            (picking.picked)(icon, cx);
        }
        cx.notify();
    }

    fn dismiss(&mut self, _: &Dismiss, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(close) = Close::escape_from([&self.search.clone()], cx) {
            self.close(close, cx);
        }
    }

    fn close(&mut self, close: Close, cx: &mut Context<Self>) {
        if self.picking.take().is_some() {
            if !matches!(close.why, Why::PressOutside | Why::WindowLeft) {
                log!("browser: icon picker dismissed");
                self.host.hide();
            }
            cx.notify();
        }
    }

    fn keep(&mut self, _: &Keep, _: &mut Window, cx: &mut Context<Self>) {
        let Some(picking) = self
            .picking
            .as_ref()
            .filter(|picking| picking.tab == Tab::Emoji)
        else {
            return;
        };
        let selected = picking.selected;
        if !crate::dismissal::submits([&self.search.clone()], cx) {
            return;
        }
        if let Some(item) = selected {
            self.pick_emoji(item, cx);
        }
    }

    fn top(&self, picking: &Picking, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let a11y = self.a11y;
        let label = match picking.tab {
            Tab::Emoji => "Emoji",
            Tab::Icon => "Icon",
        };
        let (fill, ink) = crate::palette::current(cx).accent_on_dark();
        let segment = div()
            .id(label)
            .when(a11y, |segment| {
                segment
                    .role(Role::Tab)
                    .aria_label(label)
                    .aria_selected(true)
            })
            .w(px(SEGMENT_WIDTH))
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(SEGMENTS_RADIUS))
            .bg(fill)
            .text_color(ink)
            .child(label);
        let shows = match picking.subject {
            Subject::Space(_) => space_icon::has_glyph(&picking.icon),
            _ => has_icon(&picking.icon),
        };
        let trash = shows.then(|| {
            div()
                .id("icon-picker-trash")
                .when(a11y, |trash| {
                    trash.role(Role::Button).aria_label("Remove Icon")
                })
                .size(px(SEGMENTS_HEIGHT))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(SEGMENTS_RADIUS))
                .hover(|trash| trash.bg(Palette::on_dark(STATE_HOVERED)))
                .active(|trash| trash.bg(Palette::on_dark(STATE_PRESSED)))
                .child(
                    svg()
                        .path("icons/trash.svg")
                        .size(px(TRASH_GLYPH))
                        .text_color(rgb(LABEL)),
                )
                .child(placed(&picking.placed, "trash".to_string()))
                .on_click(cx.listener(|picker, _, _, cx| picker.pick("", cx)))
        });
        div()
            .absolute()
            .top(px(ARROW + SEGMENTS_TOP))
            .left_0()
            .w(px(WIDTH))
            .h(px(SEGMENTS_HEIGHT))
            .flex()
            .justify_center()
            .gap(px(TRASH_GAP))
            .child(
                div()
                    .id("icon-picker-tabs")
                    .when(a11y, |tabs| {
                        tabs.role(Role::TabList).aria_label("Kind of Icon")
                    })
                    .h_full()
                    .flex()
                    .rounded(px(SEGMENTS_RADIUS))
                    .bg(rgba(SEGMENTS_FILL))
                    .child(segment),
            )
            .children(trash)
    }

    fn glyphs(&self, picking: &Picking, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let chosen = match SpaceIcon::parse(&picking.icon) {
            SpaceIcon::Glyph(index) => Some(index),
            _ => None,
        };
        let a11y = self.a11y;
        let cells = GLYPHS.iter().enumerate().map(|(index, &(name, path))| {
            let glyph = svg().path(path).size(px(GLYPH_SIZE)).text_color(rgb(LABEL));
            let chosen = chosen == Some(index);
            cell(("glyph", index), chosen, glyph)
                .when(a11y, |cell| {
                    cell.role(Role::ListBoxOption)
                        .aria_label(name)
                        .aria_selected(chosen)
                })
                .on_click(
                    cx.listener(move |picker, _, _, cx| picker.pick(&space_icon::glyph(index), cx)),
                )
        });
        div()
            .id("icon-picker-glyphs")
            .when(a11y, |grid| grid.role(Role::ListBox).aria_label("Icons"))
            .absolute()
            .top(px(ARROW + GRID_TOP))
            .left(px(GRID_X))
            .w(px(PITCH * COLUMNS as f32))
            .flex()
            .flex_wrap()
            .children(cells)
    }

    fn emoji_grid(&self, picking: &Picking, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let list = if picking.grid.items.is_empty() {
            div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_color(rgba(HINT))
                .child("No emoji found")
                .into_any_element()
        } else {
            uniform_list(
                "icon-picker-emoji",
                picking.grid.rows.len(),
                cx.processor(|picker, rows, _, cx| picker.emoji_rows(rows, cx)),
            )
            .track_scroll(&self.scroll)
            .size_full()
            .into_any_element()
        };
        div()
            .absolute()
            .top(px(ARROW + emoji::SEARCH_TOP))
            .left_0()
            .w(px(WIDTH))
            .bottom_0()
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left(px(GRID_X))
                    .w(px(PITCH * COLUMNS as f32))
                    .h(px(emoji::SEARCH_HEIGHT))
                    .pl(px(emoji::SEARCH_PADDING))
                    .pr(px((emoji::SEARCH_HEIGHT - emoji::TONE_PLATE) / 2.))
                    .flex()
                    .items_center()
                    .rounded(px(emoji::SEARCH_RADIUS))
                    .bg(rgba(SEGMENTS_FILL))
                    .child(div().flex_1().min_w_0().child(self.search.clone()))
                    .child(self.tone_button(picking, cx)),
            )
            .child(
                div()
                    .id("icon-picker-emoji-list")
                    .when(self.a11y, |list| {
                        list.role(Role::ListBox).aria_label("Emoji")
                    })
                    .absolute()
                    .top(px(emoji::LIST_TOP - emoji::SEARCH_TOP))
                    .left(px(GRID_X))
                    .w(px(PITCH * COLUMNS as f32))
                    .bottom(px(emoji::LIST_BOTTOM))
                    .child(list),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|picker, _, window, cx| {
                    window.focus(&picker.search.focus_handle(cx), cx)
                }),
            )
    }

    fn emoji_rows(&self, rows: Range<usize>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(picking) = &self.picking else {
            return Vec::new();
        };
        rows.filter_map(|index| picking.grid.rows.get(index))
            .map(|row| match row {
                Row::Header(title) => div()
                    .h(px(PITCH))
                    .flex()
                    .items_end()
                    .pl(px(emoji::HEADER_LEFT))
                    .pb(px(emoji::HEADER_BOTTOM))
                    .text_size(px(emoji::HEADER_TEXT))
                    .text_color(rgba(HINT))
                    .child(*title)
                    .into_any_element(),
                Row::Cells(items) => div()
                    .h(px(PITCH))
                    .flex()
                    .children(items.clone().map(|item| {
                        let emoji = picking.grid.items[item].as_str();
                        let glyph = div().text_size(px(emoji::EMOJI_SIZE)).child(emoji);
                        let selected = picking.selected == Some(item);
                        cell(("emoji", item), selected, glyph)
                            .when(self.a11y, |cell| {
                                cell.role(Role::ListBoxOption)
                                    .aria_label(emoji)
                                    .aria_selected(selected)
                            })
                            .on_click(
                                cx.listener(move |picker, _, _, cx| picker.pick_emoji(item, cx)),
                            )
                    }))
                    .into_any_element(),
            })
            .collect()
    }
}

fn cell(id: (&'static str, usize), chosen: bool, content: impl IntoElement) -> Stateful<Div> {
    div()
        .id(id)
        .size(px(PITCH))
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .id("plate")
                .size(px(PLATE))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(PLATE_RADIUS))
                .when(chosen, |plate| plate.bg(rgba(CHOSEN)))
                .when(!chosen, |plate| {
                    plate
                        .hover(|plate| plate.bg(Palette::on_dark(STATE_HOVERED)))
                        .active(|plate| plate.bg(Palette::on_dark(STATE_PRESSED)))
                })
                .child(content),
        )
}

fn current(icon: &str, grid: &Grid) -> Option<usize> {
    match SpaceIcon::parse(icon) {
        SpaceIcon::Emoji(emoji) => grid.position(emoji),
        _ => None,
    }
}

fn inset_corners(corners: &[(f32, f32, f32)], inset: f32) -> Vec<(Point<f32>, f32, bool)> {
    let count = corners.len();
    let at = |index: usize| {
        let (x, y, _) = corners[index % count];
        point(x, y)
    };
    let unit = |from: Point<f32>, to: Point<f32>| {
        let (dx, dy) = (to.x - from.x, to.y - from.y);
        let length = (dx * dx + dy * dy).sqrt();
        point(dx / length, dy / length)
    };
    (0..count)
        .map(|index| {
            let (before, here, after) = (at(index + count - 1), at(index), at(index + 1));
            let (along_in, along_out) = (unit(before, here), unit(here, after));
            let normal_in = point(-along_in.y, along_in.x);
            let normal_out = point(-along_out.y, along_out.x);
            let scale = inset / (1. + normal_in.x * normal_out.x + normal_in.y * normal_out.y);
            let moved = point(
                here.x + (normal_in.x + normal_out.x) * scale,
                here.y + (normal_in.y + normal_out.y) * scale,
            );
            let convex = along_in.x * along_out.y - along_in.y * along_out.x > 0.;
            let radius = corners[index].2;
            let radius = if radius == 0. {
                0.
            } else if convex {
                (radius - inset).max(0.)
            } else {
                radius + inset
            };
            (moved, radius, convex)
        })
        .collect()
}

pub(crate) fn outline(
    path: &mut PathBuilder,
    origin: Point<Pixels>,
    corners: &[(f32, f32, f32)],
    inset: f32,
) {
    let to = |at: Point<f32>| origin + point(px(at.x), px(at.y));
    trace(corners, inset, |step| match step {
        Step::Move(at) => path.move_to(to(at)),
        Step::Line(at) => path.line_to(to(at)),
        Step::Arc(radius, convex, at) => {
            path.arc_to(point(px(radius), px(radius)), px(0.), false, convex, to(at))
        }
        Step::Close => path.close(),
    });
}

pub fn outline_svg(corners: &[(f32, f32, f32)], x: f32, y: f32) -> String {
    let mut data = String::new();
    trace(corners, 0., |step| {
        data += &match step {
            Step::Move(at) => format!("M{} {}", at.x + x, at.y + y),
            Step::Line(at) => format!("L{} {}", at.x + x, at.y + y),
            Step::Arc(radius, convex, at) => {
                format!(
                    "A{radius} {radius} 0 0 {} {} {}",
                    u8::from(convex),
                    at.x + x,
                    at.y + y
                )
            }
            Step::Close => "Z".into(),
        }
    });
    data
}

enum Step {
    Move(Point<f32>),
    Line(Point<f32>),
    Arc(f32, bool, Point<f32>),
    Close,
}

fn trace(corners: &[(f32, f32, f32)], inset: f32, mut step: impl FnMut(Step)) {
    let corners = inset_corners(corners, inset);
    let count = corners.len();
    for index in 0..count {
        let (here, radius, convex) = corners[index];
        let before = corners[(index + count - 1) % count].0;
        let after = corners[(index + 1) % count].0;
        let toward = |other: Point<f32>, by: f32| {
            let (dx, dy) = (other.x - here.x, other.y - here.y);
            let length = (dx * dx + dy * dy).sqrt();
            point(here.x + dx / length * by, here.y + dy / length * by)
        };
        let (dx0, dy0) = (before.x - here.x, before.y - here.y);
        let (dx1, dy1) = (after.x - here.x, after.y - here.y);
        let lengths = ((dx0 * dx0 + dy0 * dy0) * (dx1 * dx1 + dy1 * dy1)).sqrt();
        let cos = (dx0 * dx1 + dy0 * dy1) / lengths;
        let half = cos.clamp(-1., 1.).acos() / 2.;
        let along = if radius > 0. { radius / half.tan() } else { 0. };
        let (start, end) = (toward(before, along), toward(after, along));
        step(if index == 0 {
            Step::Move(start)
        } else {
            Step::Line(start)
        });
        if radius > 0. {
            step(Step::Arc(radius, convex, end));
        }
    }
    step(Step::Close);
}

pub(crate) fn paint_card(
    origin: Point<Pixels>,
    corners: &[(f32, f32, f32)],
    color: Rgba,
    window: &mut Window,
) {
    let mut fill = PathBuilder::fill();
    outline(&mut fill, origin, corners, 0.);
    if let Ok(path) = fill.build() {
        window.paint_path(path, color);
    }
    let mut edge = PathBuilder::stroke(px(1.));
    outline(&mut edge, origin, corners, 0.5);
    if let Ok(path) = edge.build() {
        window.paint_path(path, Level::Modal.rim());
    }
}

impl Focusable for IconPicker {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for IconPicker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        text_input::drawing(window);
        self.a11y = window.is_a11y_active();
        let root = div()
            .key_context(KEY_CONTEXT)
            .size_full()
            .font_family(crate::face::UI);
        if let Some(picking) = self.picking.as_mut().filter(|picking| !picking.drawn) {
            if window.is_visible() {
                picking.drawn = true;
                log!("browser: icon picker drawn");
            } else {
                window.request_animation_frame();
            }
        }
        let Some(picking) = &self.picking else {
            return root;
        };
        let card_fill = crate::palette::current(cx).card_drawn();
        let card = canvas(
            |_, _, _| {},
            move |bounds, _, window, _| paint_card(bounds.origin, &corners(), card_fill, window),
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full();
        let pane = match picking.tab {
            Tab::Icon => self.glyphs(picking, cx).into_any_element(),
            Tab::Emoji => self.emoji_grid(picking, cx).into_any_element(),
        };
        let content = div().absolute().top_0().left_0().size_full().child(pane);
        let top = self.top(picking, cx);
        root.child(
            div()
                .id("icon-picker")
                .when(self.a11y, |picker| {
                    picker
                        .role(Role::Dialog)
                        .aria_label(picking.subject.picker_name())
                })
                .key_context("IconPicker")
                .track_focus(&self.focus)
                .on_action(cx.listener(Self::dismiss))
                .on_action(cx.listener(Self::keep))
                .on_action(cx.listener(Self::up))
                .on_action(cx.listener(Self::down))
                .capture_action(cx.listener(Self::left))
                .capture_action(cx.listener(Self::right))
                .relative()
                .size_full()
                .text_color(rgb(LABEL))
                .text_size(px(text::BODY))
                .font_weight(FontWeight::MEDIUM)
                .child(card)
                .child(top)
                .child(content),
        )
    }
}

impl IconPicker {
    pub fn picking(&self) -> Option<(Subject, Tab)> {
        self.picking
            .as_ref()
            .map(|picking| (picking.subject, picking.tab))
    }
}

#[cfg(test)]
mod tests;
