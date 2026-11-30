use std::{ops::Range, rc::Rc, time::Duration};

use gpui::{
    AnyElement, App, Bounds, Context, Entity, FocusHandle, Focusable, FontWeight, Global,
    KeyBinding, MouseButton, ScrollStrategy, SharedString, Subscription, Task, TitlebarOptions,
    UniformListScrollHandle, Window, WindowBackgroundAppearance, WindowBounds, WindowHandle,
    WindowKind, WindowOptions, actions, div, img, point, prelude::*, px, size, svg, uniform_list,
};

use crate::dismissal::{By, Close, Why};
use crate::elevation::Level;
use crate::hover_card::{Anchor, Icon};
use crate::hover_intent::{Intent, Next};
use crate::motion::ms;
use crate::palette::{Float, Palette, STATE_SELECTED};
use crate::shell::KEY_CONTEXT;
use crate::text_input::{Colors, TextInput};
use crate::tokens::folder_preview::motion;
use crate::tokens::folder_preview::{
    AGE_LINE, AGE_SIZE, DIVIDER, DIVIDER_ALPHA, HINT, ICON, ICON_X, PADDING, RIM, ROW, ROW_FILL,
    ROW_RADIUS, SEARCH, SEARCH_GLYPH, TALLEST, TITLE, TITLE_LINE, TITLE_SIZE, TITLE_X,
};
pub use crate::tokens::folder_preview::{RADIUS, WIDTH};
use crate::tokens::shell::PLATE_INSET;

actions!(folder_preview, [Dismiss, Choose, Up, Down]);

pub const DWELL: Duration = ms(motion::DWELL);
pub const LEAVE: Duration = ms(motion::LEAVE);
pub const FROM: f32 = 0.85;
const BESIDE: f32 = 4.;
const INSIDE: f32 = 18.;

pub trait Host {
    fn show(&self, window: u64, left: f32, top: f32, height: f32, from: f32);
    fn hide(&self);
}

#[derive(Clone)]
pub struct Item {
    pub tab: u64,
    pub title: SharedString,
    pub url: SharedString,
    pub icon: Icon,
    pub age: SharedString,
}

#[derive(Clone)]
pub struct Rest {
    pub window: u64,
    pub folder: u64,
    pub name: SharedString,
    pub items: Vec<Item>,
    pub anchor: Anchor,
    pub chosen: Rc<dyn Fn(u64, &mut App)>,
}

#[derive(Clone)]
pub enum Ask {
    Rest(Rest),
    Left(u64),
    Close,
}

impl Ask {
    pub fn label(&self) -> String {
        match self {
            Ask::Rest(rest) => {
                let tabs: Vec<String> =
                    rest.items.iter().map(|item| item.tab.to_string()).collect();
                format!("folder preview rest {} {}", rest.folder, tabs.join(" "))
            }
            Ask::Left(folder) => format!("folder preview left {folder}"),
            Ask::Close => "folder preview close".into(),
        }
    }
}

pub fn matches(items: &[Item], query: &str) -> Vec<usize> {
    let query = query.trim().to_lowercase();
    let has = |text: &SharedString| text.to_lowercase().contains(&query);
    (0..items.len())
        .filter(|&at| query.is_empty() || has(&items[at].title) || has(&items[at].url))
        .collect()
}

pub fn height(count: usize) -> f32 {
    let rows = count.max(1) as f32 * ROW - (ROW - ROW_FILL);
    (SEARCH + DIVIDER + 2. * PADDING + rows).min(TALLEST)
}

pub fn place(anchor: Anchor, height: f32) -> (f32, f32) {
    let (width, tall) = (
        f32::from(anchor.window.width),
        f32::from(anchor.window.height),
    );
    let left = match anchor.left {
        true => f32::from(anchor.row.left()) - PLATE_INSET - BESIDE - WIDTH,
        false => f32::from(anchor.row.right()) + PLATE_INSET + BESIDE,
    };
    let top = (f32::from(anchor.row.center().y) - height / 2.).round();
    (
        left.min(width - WIDTH - INSIDE).max(INSIDE),
        top.min(tall - height - INSIDE).max(INSIDE),
    )
}

struct Shown {
    rest: Rest,
    query: String,
    found: Vec<usize>,
    selected: Option<usize>,
    kept: bool,
    height: f32,
    _edit: Subscription,
}

pub struct FolderPreview {
    host: Rc<dyn Host>,
    focus: FocusHandle,
    search: Entity<TextInput>,
    scroll: UniformListScrollHandle,
    shown: Option<Shown>,
    resting: Option<Rest>,
    wait: Option<Task<()>>,
    intent: Intent,
    on_card: bool,
    on_row: bool,
}

struct PreviewWindow(WindowHandle<FolderPreview>);

impl Global for PreviewWindow {}

pub fn typing(cx: &mut App) -> bool {
    let Some(preview) = cx.try_global::<PreviewWindow>().map(|preview| preview.0) else {
        return false;
    };
    (preview.update(cx, |preview, window, cx| {
        preview.shown.is_some() && crate::text_input::window_typed_in(window, cx)
    }))
    .unwrap_or(false)
}

pub fn open(host: Rc<dyn Host>, cx: &mut App) -> Option<WindowHandle<FolderPreview>> {
    cx.bind_keys([
        KeyBinding::new("escape", Dismiss, Some("FolderPreview")),
        KeyBinding::new("enter", Choose, Some("FolderPreview")),
        KeyBinding::new("up", Up, Some("FolderPreview")),
        KeyBinding::new("down", Down, Some("FolderPreview")),
    ]);
    let bounds = Bounds::new(point(px(0.), px(0.)), size(px(WIDTH), px(TALLEST)));
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: None,
            appears_transparent: true,
            traffic_light_position: None,
        }),
        kind: WindowKind::Floating,
        show: false,
        focus: false,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    };
    let window = cx.open_window(options, |_, cx| {
        let search = cx.new(|cx| TextInput::new("Search", cx).follows(search_colors));
        cx.new(|cx| FolderPreview {
            host,
            focus: cx.focus_handle(),
            search,
            scroll: UniformListScrollHandle::new(),
            shown: None,
            resting: None,
            wait: None,
            intent: Intent::new(DWELL),
            on_card: false,
            on_row: false,
        })
    });
    match window {
        Ok(window) => {
            cx.set_global(PreviewWindow(window));
            Some(window)
        }
        Err(error) => {
            log!("couldn't open the folder preview's window: {error}");
            None
        }
    }
}

fn update(
    cx: &mut App,
    f: impl FnOnce(&mut FolderPreview, &mut Window, &mut Context<FolderPreview>),
) {
    if let Some(window) = cx.try_global::<PreviewWindow>().map(|preview| preview.0) {
        window
            .update(cx, |preview, window, cx| f(preview, window, cx))
            .ok();
    }
}

pub fn ask(ask: Ask, cx: &mut App) {
    if matches!(ask, Ask::Rest(_)) {
        crate::lazy_window::ready::<FolderPreview>(cx);
    }
    update(cx, |preview, window, cx| match ask {
        Ask::Rest(rest) => preview.rest(rest, window, cx),
        Ask::Left(folder) => preview.left(folder, cx),
        Ask::Close => preview.close(Close::new(Why::FocusLeft, By::Code), cx),
    });
}

pub fn dismissed(cx: &mut App) {
    let close = Close::left(cx.active_window().is_none());
    update(cx, |preview, _, cx| preview.close(close, cx));
}

impl FolderPreview {
    pub fn showing(&self) -> Option<(u64, Vec<u64>, Option<u64>)> {
        let shown = self.shown.as_ref()?;
        let tab = |at: usize| shown.rest.items[shown.found[at]].tab;
        let listed = (0..shown.found.len()).map(tab).collect();
        Some((shown.rest.folder, listed, shown.selected.map(tab)))
    }

    fn rest(&mut self, rest: Rest, window: &mut Window, cx: &mut Context<Self>) {
        if rest.items.is_empty() {
            return;
        }
        if (self.shown.as_ref()).is_some_and(|shown| shown.rest.folder == rest.folder) {
            self.wait = None;
            self.on_row = true;
            return;
        }
        if (self.resting.as_ref()).is_some_and(|resting| resting.folder == rest.folder) {
            self.resting = Some(rest);
            return;
        }
        match self.intent.enter(cx.background_executor().now()) {
            Next::Open => {
                self.resting = None;
                self.wait = None;
                self.show(rest, window, cx)
            }
            Next::Wait(delay) => {
                self.resting = Some(rest);
                self.wake_after(delay, window, cx);
            }
        }
    }

    fn wake_after(&mut self, delay: Duration, window: &mut Window, cx: &mut Context<Self>) {
        self.wait = Some(cx.spawn_in(window, async move |preview, cx| {
            cx.background_executor().timer(delay).await;
            preview
                .update_in(cx, |preview, window, cx| {
                    preview.wait = None;
                    let now = cx.background_executor().now();
                    if preview.intent.due(now) {
                        if let Some(rest) = preview.resting.take() {
                            preview.show(rest, window, cx)
                        }
                    } else if let Some(left) = preview.intent.early(now) {
                        preview.wake_after(left, window, cx)
                    }
                })
                .ok();
        }));
    }

    fn left(&mut self, folder: u64, cx: &mut Context<Self>) {
        if self
            .resting
            .as_ref()
            .is_some_and(|rest| rest.folder == folder)
        {
            self.resting = None;
            self.wait = None;
            self.intent.leave();
        }
        let leaves = self
            .shown
            .as_ref()
            .is_some_and(|shown| shown.rest.folder == folder);
        if leaves {
            self.on_row = false;
            if !self.on_card {
                self.leave_after(cx);
            }
        }
    }

    fn leave_after(&mut self, cx: &mut Context<Self>) {
        if self.shown.as_ref().is_some_and(|shown| shown.kept) {
            return;
        }
        self.wait = Some(cx.spawn(async move |preview, cx| {
            cx.background_executor().timer(LEAVE).await;
            preview
                .update(cx, |preview, cx| {
                    preview.wait = None;
                    preview.close(Close::new(Why::PointerLeft, By::Pointer), cx)
                })
                .ok();
        }));
    }

    fn on_card(&mut self, hovered: bool, cx: &mut Context<Self>) {
        self.on_card = hovered && self.shown.is_some();
        match hovered {
            true => self.wait = None,
            false if self.shown.is_some() && !self.on_row => self.leave_after(cx),
            false => {}
        }
    }

    fn show(&mut self, rest: Rest, window: &mut Window, cx: &mut Context<Self>) {
        let height = height(rest.items.len());
        let (left, top) = place(rest.anchor, height);
        let found = (0..rest.items.len()).collect();
        let placeholder: SharedString = format!("Search {}", rest.name).into();
        self.search.update(cx, |field, cx| {
            field.set_placeholder(placeholder, cx);
            field.reset(SharedString::default(), window, cx);
        });
        let edit = cx.observe_in(&self.search, window, |preview, field, _, cx| {
            let text = field.read(cx).text().to_string();
            preview.searched(&text, cx);
        });
        let (over, folder) = (rest.window, rest.folder);
        self.shown = Some(Shown {
            rest,
            query: String::new(),
            found,
            selected: Some(0),
            kept: false,
            height,
            _edit: edit,
        });
        self.on_row = true;
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        window.focus(&self.search.focus_handle(cx), cx);
        log!("browser: folder preview shown {folder} at {left} {top} {WIDTH} {height}");
        let from = if crate::motion::still(cx) { 1. } else { FROM };
        self.host.show(over, left, top, height, from);
        cx.notify();
    }

    fn searched(&mut self, text: &str, cx: &mut Context<Self>) {
        let Some(shown) = &mut self.shown else {
            return;
        };
        if shown.query == text {
            return;
        }
        shown.query = text.to_string();
        shown.found = matches(&shown.rest.items, text);
        shown.kept = true;
        shown.selected = (!shown.found.is_empty()).then_some(0);
        log!(
            "browser: folder preview found {} for {text}",
            shown.found.len()
        );
        self.wait = None;
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        cx.notify();
    }

    fn go(&mut self, by: isize, cx: &mut Context<Self>) {
        let Some(shown) = &mut self.shown else {
            return;
        };
        if shown.found.is_empty() {
            return;
        }
        let last = shown.found.len() - 1;
        let moved = |at: usize| at.saturating_add_signed(by).min(last);
        shown.selected = Some(shown.selected.map_or(0, moved));
        shown.kept = true;
        self.wait = None;
        if let Some(at) = shown.selected {
            self.scroll.scroll_to_item(at, ScrollStrategy::Nearest);
        }
        cx.notify();
    }

    fn up(&mut self, _: &Up, _: &mut Window, cx: &mut Context<Self>) {
        self.go(-1, cx);
    }

    fn down(&mut self, _: &Down, _: &mut Window, cx: &mut Context<Self>) {
        self.go(1, cx);
    }

    fn choose_selected(&mut self, _: &Choose, _: &mut Window, cx: &mut Context<Self>) {
        if !crate::dismissal::submits([&self.search.clone()], cx) {
            return;
        }
        let Some(shown) = &self.shown else {
            return;
        };
        if let Some(at) = shown.selected {
            let tab = shown.rest.items[shown.found[at]].tab;
            self.choose(tab, By::Keyboard, cx);
        }
    }

    fn choose(&mut self, tab: u64, by: By, cx: &mut Context<Self>) {
        let Some(shown) = &self.shown else {
            return;
        };
        let chosen = shown.rest.chosen.clone();
        log!("browser: folder preview chose {tab}");
        self.close(Close::new(Why::Chosen, by), cx);
        chosen(tab, cx);
    }

    fn dismiss(&mut self, _: &Dismiss, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(close) = Close::escape_from([&self.search.clone()], cx) {
            self.close(close, cx);
        }
    }

    fn close(&mut self, close: Close, cx: &mut Context<Self>) {
        self.wait = None;
        self.resting = None;
        self.intent.close(cx.background_executor().now());
        self.on_card = false;
        self.on_row = false;
        if self.shown.take().is_some() {
            if matches!(close.why, Why::PressOutside | Why::WindowLeft) {
                log!("browser: folder preview dismissed");
            } else {
                self.host.hide();
                log!("browser: folder preview hidden");
            }
            cx.notify();
        }
    }

    fn rows(&self, rows: Range<usize>, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(shown) = &self.shown else {
            return Vec::new();
        };
        let palette = crate::palette::current(cx);
        let fill = palette.on_float(Float::FolderPreview, palette.plate(STATE_SELECTED));
        let line = |text: SharedString, size: f32, height: f32, alpha: f32| {
            div()
                .h(px(height))
                .flex()
                .items_center()
                .text_size(px(size))
                .text_color(palette.on_overlay(alpha))
                .child(div().truncate().child(text))
        };
        rows.filter_map(|at| Some((at, &shown.rest.items[*shown.found.get(at)?])))
            .map(|(at, item)| {
                let tab = item.tab;
                let selected = shown.selected == Some(at);
                let plate = div()
                    .id(("folder-preview-row", tab))
                    .h(px(ROW_FILL))
                    .w_full()
                    .relative()
                    .rounded(px(ROW_RADIUS))
                    .when(selected, |row| row.bg(fill))
                    .hover(|style| style.bg(fill))
                    .child(
                        div()
                            .absolute()
                            .left(px(ICON_X))
                            .top(px((ROW_FILL - ICON) / 2.))
                            .size(px(ICON))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon(&palette, &item.icon)),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(px(TITLE_X))
                            .right(px(ICON_X))
                            .top_0()
                            .h(px(ROW_FILL))
                            .flex()
                            .flex_col()
                            .justify_center()
                            .child(line(item.title.clone(), TITLE_SIZE, TITLE_LINE, TITLE))
                            .when(!item.age.is_empty(), |text| {
                                text.child(line(item.age.clone(), AGE_SIZE, AGE_LINE, HINT))
                            }),
                    )
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(
                        cx.listener(move |preview, _, _, cx| preview.choose(tab, By::Pointer, cx)),
                    );
                div().h(px(ROW)).w_full().child(plate).into_any_element()
            })
            .collect()
    }
}

fn search_colors(cx: &App) -> Colors {
    let palette = crate::palette::current(cx);
    Colors {
        placeholder: palette.on_overlay(HINT),
        caret: Some(palette.on_overlay(TITLE)),
        selection: Some(palette.plate(STATE_SELECTED)),
    }
}

fn icon(palette: &Palette, icon: &Icon) -> AnyElement {
    match icon {
        Icon::Favicon(Some(favicon)) => img(favicon.clone()).size(px(ICON)).into_any_element(),
        Icon::Favicon(None) => svg()
            .path("icons/globe.svg")
            .size(px(ICON))
            .text_color(palette.on_overlay_glyph(HINT))
            .into_any_element(),
        Icon::Emoji(emoji) => div()
            .text_size(px(ICON))
            .line_height(px(ICON))
            .child(emoji.clone())
            .into_any_element(),
    }
}

impl Focusable for FolderPreview {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for FolderPreview {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::text_input::drawing(window);
        let root = div()
            .key_context(KEY_CONTEXT)
            .size_full()
            .font_family(crate::face::UI);
        let Some(shown) = &self.shown else {
            return root;
        };
        let palette = crate::palette::current(cx);
        let hint = palette.on_overlay(HINT);
        let glyph_x = PADDING + ICON_X + (ICON - SEARCH_GLYPH) / 2.;
        let search = div()
            .flex_none()
            .h(px(SEARCH))
            .flex()
            .items_center()
            .gap(px(PADDING + TITLE_X - glyph_x - SEARCH_GLYPH))
            .pl(px(glyph_x))
            .pr(px(PADDING + ICON_X))
            .text_size(px(TITLE_SIZE))
            .text_color(palette.on_overlay(TITLE))
            .child(
                svg()
                    .path("icons/search.svg")
                    .flex_none()
                    .size(px(SEARCH_GLYPH))
                    .text_color(palette.on_overlay_glyph(HINT)),
            )
            .child(div().flex_1().child(self.search.clone()));
        let divider = div()
            .flex_none()
            .h(px(DIVIDER))
            .bg(palette.plate(DIVIDER_ALPHA));
        let list = match shown.found.is_empty() {
            true => div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(TITLE_SIZE))
                .text_color(hint)
                .child("No tabs matching that search")
                .into_any_element(),
            false => uniform_list(
                "folder-preview-rows",
                shown.found.len(),
                cx.processor(|preview, rows, _, cx| preview.rows(rows, cx)),
            )
            .track_scroll(&self.scroll)
            .size_full()
            .into_any_element(),
        };
        let list = div()
            .flex_1()
            .min_h_0()
            .px(px(PADDING))
            .pt(px(PADDING))
            .pb(px(PADDING - (ROW - ROW_FILL)))
            .child(list);
        let rim = div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .rounded(px(RADIUS))
            .border(px(RIM))
            .border_color(Level::Popover.rim_in(&palette));
        root.child(
            div()
                .id("folder-preview")
                .key_context("FolderPreview")
                .track_focus(&self.focus)
                .on_action(cx.listener(Self::dismiss))
                .on_action(cx.listener(Self::choose_selected))
                .on_action(cx.listener(Self::up))
                .on_action(cx.listener(Self::down))
                .on_hover(
                    cx.listener(|preview, hovered: &bool, _, cx| preview.on_card(*hovered, cx)),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|preview, _, window, cx| {
                        window.focus(&preview.search.focus_handle(cx), cx)
                    }),
                )
                .relative()
                .w(px(WIDTH))
                .h(px(shown.height))
                .flex()
                .flex_col()
                .rounded(px(RADIUS))
                .bg(Float::FolderPreview.fill(palette.tone))
                .font_weight(FontWeight::NORMAL)
                .child(search)
                .child(divider)
                .child(list)
                .child(rim),
        )
    }
}

#[cfg(test)]
mod tests;
