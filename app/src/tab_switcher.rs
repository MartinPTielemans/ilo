use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, BoxShadow, Context, FocusHandle, Focusable, FontWeight, Global,
    HoverListenerMode, Hsla, KeyBinding, MouseButton, MouseDownEvent, Pixels, Rgba, ScrollHandle,
    SharedString, Size, TitlebarOptions, Window, WindowBackgroundAppearance, WindowBounds,
    WindowHandle, WindowKind, WindowOptions, actions, div, img, linear_color_stop, linear_gradient,
    point, prelude::*, px, rgba, size, svg,
};

use crate::dismissal::{By, Close, Why};
use crate::elevation::{Level, WINDOW_MARGIN};
use crate::glass;
use crate::hover_card::Icon;
use crate::palette::{self, Float, Palette, Tone};
use crate::shell::KEY_CONTEXT;
use crate::tokens::command_bar::{FIELD_FADE, ROW_GLYPH};
use crate::tokens::tab_switcher::{
    CARD_HEIGHT, CARD_PADDING, CARD_RADIUS, CARD_WIDTH, FAVICON, GAP, HIGHLIGHT, HOST, HOST_INK,
    PADDING, RIM, SCRIM, STRIP_RADIUS, TITLE, TITLE_LINE, TITLE_LINES, dark, light,
};

pub const RADIUS: f32 = 0.;

actions!(tab_switcher, [Next, Back, Stay]);

pub const DELAY: std::time::Duration =
    std::time::Duration::from_millis((crate::tokens::tab_switcher::motion::DELAY * 1000.) as u64);

pub trait Host {
    fn show(&self, window: u64, viewport: Size<Pixels>);
    fn hide(&self);
}

#[derive(Clone)]
pub struct Item {
    pub tab: u64,
    pub title: SharedString,
    pub host: SharedString,
    pub icon: Icon,
    pub glyph: Option<&'static str>,
    pub sleeping: bool,
    pub speaker: Option<&'static str>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Heard {
    Step(bool),
    Chose(usize),
    Stay,
    LetGo,
}

#[derive(Clone)]
pub struct Show {
    pub window: u64,
    pub viewport: Size<Pixels>,
    pub items: Vec<Item>,
    pub selected: usize,
    pub heard: Rc<dyn Fn(Heard, &mut App)>,
}

#[derive(Clone)]
pub enum Ask {
    Show(Show),
    Select(usize),
    Close,
}

impl Ask {
    pub fn label(&self) -> String {
        match self {
            Ask::Show(show) => {
                let tabs: Vec<String> =
                    show.items.iter().map(|item| item.tab.to_string()).collect();
                format!("tab switcher show {} at {}", tabs.join(" "), show.selected)
            }
            Ask::Select(at) => format!("tab switcher select {at}"),
            Ask::Close => "tab switcher close".into(),
        }
    }
}

pub fn strip_width(count: usize, viewport_width: f32) -> f32 {
    let cards = count.max(1) as f32;
    let whole = cards * CARD_WIDTH + (cards - 1.) * GAP + 2. * PADDING;
    whole
        .min(viewport_width - 2. * WINDOW_MARGIN)
        .max(2. * PADDING)
}

pub fn scrolled_to(at: usize, scrolled: f32, view: f32) -> f32 {
    let left = at as f32 * (CARD_WIDTH + GAP);
    scrolled.min(left).max(left + CARD_WIDTH - view)
}

pub struct TabSwitcher {
    host: Rc<dyn Host>,
    focus: FocusHandle,
    scroll: ScrollHandle,
    shown: Option<Show>,
    hovered: Option<usize>,
    drawn: bool,
}

struct SwitcherWindow(WindowHandle<TabSwitcher>);

impl Global for SwitcherWindow {}

pub fn open(host: Rc<dyn Host>, cx: &mut App) -> Option<WindowHandle<TabSwitcher>> {
    cx.bind_keys([
        KeyBinding::new("ctrl-tab", Next, Some("TabSwitcher")),
        KeyBinding::new("tab", Next, Some("TabSwitcher")),
        KeyBinding::new("ctrl-right", Next, Some("TabSwitcher")),
        KeyBinding::new("right", Next, Some("TabSwitcher")),
        KeyBinding::new("ctrl-shift-tab", Back, Some("TabSwitcher")),
        KeyBinding::new("shift-tab", Back, Some("TabSwitcher")),
        KeyBinding::new("ctrl-left", Back, Some("TabSwitcher")),
        KeyBinding::new("left", Back, Some("TabSwitcher")),
        KeyBinding::new("ctrl-escape", Stay, Some("TabSwitcher")),
        KeyBinding::new("escape", Stay, Some("TabSwitcher")),
    ]);
    let one = size(
        px(CARD_WIDTH + 2. * PADDING),
        px(CARD_HEIGHT + 2. * PADDING),
    );
    let bounds = Bounds::new(point(px(0.), px(0.)), one);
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
    let window = cx.open_window(options, |_, cx| cx.new(|cx| TabSwitcher::new(host, cx)));
    match window {
        Ok(window) => {
            cx.set_global(SwitcherWindow(window));
            Some(window)
        }
        Err(error) => {
            log!("couldn't open the tab switcher's window: {error}");
            None
        }
    }
}

fn update(cx: &mut App, f: impl FnOnce(&mut TabSwitcher, &mut Window, &mut Context<TabSwitcher>)) {
    if let Some(window) = cx.try_global::<SwitcherWindow>().map(|switcher| switcher.0) {
        window
            .update(cx, |switcher, window, cx| f(switcher, window, cx))
            .ok();
    }
}

pub fn ask(ask: Ask, cx: &mut App) {
    if matches!(ask, Ask::Show(_)) {
        crate::lazy_window::ready::<TabSwitcher>(cx);
    }
    update(cx, |switcher, window, cx| switcher.ask(ask, window, cx));
}

pub fn dismissed(cx: &mut App) {
    let close = Close::left(cx.active_window().is_none());
    update(cx, |switcher, _, cx| {
        switcher.hovered = None;
        if let Some(show) = switcher.shown.take() {
            log!("browser: tab switcher dismissed");
            cx.notify();
            (show.heard)(Heard::closed(close), cx);
        }
    });
}

impl Heard {
    fn closed(close: Close) -> Self {
        match close.why {
            Why::WindowLeft => Heard::LetGo,
            _ => Heard::Stay,
        }
    }
}

struct Look {
    card: Rgba,
    hovered: Rgba,
    selected: Rgba,
    lift_highlight: Rgba,
    lift_ring: Rgba,
}

impl Look {
    fn of(tone: Tone) -> Self {
        match tone {
            Tone::Dark => Look {
                card: rgba(dark::CARD),
                hovered: rgba(dark::HOVERED),
                selected: rgba(dark::SELECTED),
                lift_highlight: rgba(dark::LIFT_HIGHLIGHT),
                lift_ring: rgba(dark::LIFT_RING),
            },
            Tone::Light => Look {
                card: rgba(light::CARD),
                hovered: rgba(light::HOVERED),
                selected: rgba(light::SELECTED),
                lift_highlight: rgba(light::LIFT_HIGHLIGHT),
                lift_ring: rgba(light::LIFT_RING),
            },
        }
    }

    fn lift(&self) -> Vec<BoxShadow> {
        let rim = |color: Rgba, y: f32, spread: f32, inset: bool| BoxShadow {
            color: color.into(),
            offset: point(px(0.), px(y)),
            blur_radius: px(0.),
            spread_radius: px(spread),
            inset,
        };
        vec![
            rim(self.lift_highlight, HIGHLIGHT, 0., true),
            rim(self.lift_ring, 0., RIM, false),
        ]
    }
}

impl TabSwitcher {
    pub fn new(host: Rc<dyn Host>, cx: &mut Context<Self>) -> Self {
        TabSwitcher {
            host,
            focus: cx.focus_handle(),
            scroll: ScrollHandle::new(),
            shown: None,
            hovered: None,
            drawn: false,
        }
    }

    pub fn showing(&self) -> Option<(Vec<u64>, u64)> {
        let shown = self.shown.as_ref()?;
        let tabs: Vec<u64> = shown.items.iter().map(|item| item.tab).collect();
        Some((tabs.clone(), tabs[shown.selected]))
    }

    pub fn ask(&mut self, ask: Ask, window: &mut Window, cx: &mut Context<Self>) {
        match ask {
            Ask::Show(show) if show.items.is_empty() => self.close(cx),
            Ask::Show(show) => {
                let (over, viewport, count) = (show.window, show.viewport, show.items.len());
                if crate::logging() {
                    let tabs: Vec<String> =
                        show.items.iter().map(|item| item.tab.to_string()).collect();
                    log!(
                        "browser: tab switcher lists {} selected {}",
                        tabs.join(" "),
                        show.items[show.selected.min(count - 1)].tab
                    );
                }
                let selected = show.selected.min(count - 1);
                self.drawn &= self.shown.is_some();
                self.shown = Some(Show { selected, ..show });
                self.hovered = None;
                self.scroll.set_offset(point(px(0.), px(0.)));
                self.scroll_to(selected);
                window.focus(&self.focus, cx);
                self.host.show(over, viewport);
                cx.notify();
            }
            Ask::Select(at) => {
                let Some(shown) = &mut self.shown else {
                    return;
                };
                let at = at.min(shown.items.len() - 1);
                if shown.selected == at {
                    return;
                }
                shown.selected = at;
                log!("browser: tab switcher selected {}", shown.items[at].tab);
                self.scroll_to(at);
                cx.notify();
            }
            Ask::Close => self.close(cx),
        }
    }

    fn view(&self) -> f32 {
        let Some(shown) = &self.shown else {
            return 0.;
        };
        let width = strip_width(shown.items.len(), shown.viewport.width.into());
        width - 2. * PADDING
    }

    fn scroll_to(&mut self, at: usize) {
        let scrolled = -f32::from(self.scroll.offset().x);
        let to = scrolled_to(at, scrolled, self.view());
        self.scroll.set_offset(point(px(-to), px(0.)));
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        self.hovered = None;
        if self.shown.take().is_some() {
            self.host.hide();
            cx.notify();
        }
    }

    fn heard(&self, heard: Heard, cx: &mut Context<Self>) {
        if let Some(shown) = &self.shown {
            (shown.heard)(heard, cx);
        }
    }

    fn card(
        &self,
        at: usize,
        item: &Item,
        palette: &Palette,
        look: &Look,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(shown) = &self.shown else {
            return div().into_any_element();
        };
        let selected = at == shown.selected;
        let hovered = !selected && self.hovered == Some(at);
        let fill = match (selected, hovered) {
            (true, _) => look.selected,
            (false, true) => look.hovered,
            (false, false) => look.card,
        };
        let favicon = div()
            .size(px(FAVICON))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(woven_ui::tokens::radius::ICON))
            .overflow_hidden()
            .when(item.sleeping, |icon| {
                icon.opacity(crate::tokens::shell::SLEEPING_FAVICON)
            })
            .child(match item.glyph {
                Some(glyph) => svg()
                    .path(glyph)
                    .size(px(FAVICON))
                    .text_color(glyph_ink(palette))
                    .into_any_element(),
                None => icon(palette, &item.icon),
            });
        let top = div()
            .flex()
            .items_start()
            .justify_between()
            .child(favicon)
            .when_some(item.speaker, |top, speaker| {
                top.child(
                    svg()
                        .path(speaker)
                        .flex_none()
                        .size(px(FAVICON))
                        .text_color(glyph_ink(palette)),
                )
            });
        let words = div()
            .min_w_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .text_size(px(TITLE))
                    .line_height(px(TITLE_LINE))
                    .font_weight(match selected {
                        true => FontWeight::SEMIBOLD,
                        false => FontWeight::MEDIUM,
                    })
                    .text_color(palette.ink)
                    .line_clamp(TITLE_LINES as usize)
                    .text_ellipsis()
                    .child(item.title.clone()),
            )
            .when(!item.host.is_empty(), |words| {
                words.child(
                    div()
                        .text_size(px(HOST))
                        .text_color(palette.on_overlay(HOST_INK))
                        .truncate()
                        .child(item.host.clone()),
                )
            });
        let tab = at;
        div()
            .id(("tab-switcher-card", at))
            .w(px(CARD_WIDTH))
            .h(px(CARD_HEIGHT))
            .flex_none()
            .p(px(CARD_PADDING))
            .flex()
            .flex_col()
            .justify_between()
            .rounded(px(CARD_RADIUS))
            .bg(fill)
            .when(selected, |card| card.shadow(look.lift()))
            .hover_listener_mode(HoverListenerMode::InputModalityIndependent)
            .on_hover(cx.listener(move |switcher, hovered: &bool, _, cx| {
                let was = switcher.hovered;
                switcher.hovered = match hovered {
                    true => Some(tab),
                    false => switcher.hovered.filter(|&at| at != tab),
                };
                if was != switcher.hovered {
                    cx.notify();
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |switcher, _, _, cx| {
                    cx.stop_propagation();
                    switcher.heard(Heard::Chose(tab), cx);
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |switcher, event: &MouseDownEvent, _, cx| {
                    if !event.modifiers.control {
                        cx.stop_propagation();
                        switcher.heard(Heard::Chose(tab), cx);
                    }
                }),
            )
            .child(top)
            .child(words)
            .into_any_element()
    }
}

fn glyph_ink(palette: &Palette) -> Hsla {
    palette.on_overlay_glyph(ROW_GLYPH)
}

fn icon(palette: &Palette, icon: &Icon) -> AnyElement {
    match icon {
        Icon::Favicon(Some(favicon)) => img(favicon.clone()).size(px(FAVICON)).into_any_element(),
        Icon::Favicon(None) => svg()
            .path("icons/globe.svg")
            .size(px(FAVICON))
            .text_color(glyph_ink(palette))
            .into_any_element(),
        Icon::Emoji(emoji) => div()
            .text_size(px(FAVICON))
            .line_height(px(FAVICON))
            .child(emoji.clone())
            .into_any_element(),
    }
}

impl Focusable for TabSwitcher {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for TabSwitcher {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let root = div()
            .key_context(KEY_CONTEXT)
            .size_full()
            .font_family(crate::face::UI);
        let Some(shown) = &self.shown else {
            return root;
        };
        if !self.drawn {
            if window.is_visible() {
                self.drawn = true;
                log!("browser: tab switcher drawn");
            } else {
                window.request_animation_frame();
            }
        }
        let palette = palette::current(cx);
        let look = Look::of(palette.tone);
        let count = shown.items.len();
        let width = strip_width(count, shown.viewport.width.into());
        let cards: Vec<AnyElement> = (shown.items.clone().iter().enumerate())
            .map(|(at, item)| self.card(at, item, &palette, &look, cx))
            .collect();
        let view = self.view();
        let scrolled = -f32::from(self.scroll.offset().x);
        let after = count as f32 * (CARD_WIDTH + GAP) - GAP - view - scrolled;
        let fade = |left: bool| {
            let panel = Hsla::from(Float::TabSwitcher.fill(palette.tone));
            let (from, to) = (panel, panel.opacity(0.));
            let (start, end) = if left { (from, to) } else { (to, from) };
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .w(px(FIELD_FADE))
                .when(left, |fade| fade.left_0())
                .when(!left, |fade| fade.right_0())
                .bg(linear_gradient(
                    90.,
                    linear_color_stop(start, 0.),
                    linear_color_stop(end, 1.),
                ))
        };
        let cards = div()
            .relative()
            .w(px(view))
            .h(px(CARD_HEIGHT))
            .child(
                div()
                    .id("tab-switcher-cards")
                    .size_full()
                    .flex()
                    .gap(px(GAP))
                    .overflow_x_scroll()
                    .track_scroll(&self.scroll)
                    .children(cards),
            )
            .when(scrolled > 0.5, |cards| cards.child(fade(true)))
            .when(after > 0.5, |cards| cards.child(fade(false)));
        let strip = div()
            .id("tab-switcher")
            .relative()
            .w(px(width))
            .p(px(PADDING))
            .rounded(px(STRIP_RADIUS))
            .border(px(RIM))
            .border_color(Level::Modal.rim_in(&palette))
            .bg(Float::TabSwitcher.fill(palette.tone))
            .shadow(Level::Modal.shadow())
            .when(Float::TabSwitcher.over_material(), |strip| {
                strip.child(glass::under(STRIP_RADIUS, 1., palette.tone == Tone::Light))
            })
            .on_any_mouse_down(|_, _, cx| cx.stop_propagation())
            .child(cards);
        root.child(
            div()
                .key_context("TabSwitcher")
                .track_focus(&self.focus)
                .on_action(
                    cx.listener(|switcher, _: &Next, _, cx| switcher.heard(Heard::Step(true), cx)),
                )
                .on_action(
                    cx.listener(|switcher, _: &Back, _, cx| switcher.heard(Heard::Step(false), cx)),
                )
                .on_action(cx.listener(|switcher, _: &Stay, _, cx| {
                    let escape = Close::new(Why::Escape, By::Keyboard);
                    switcher.heard(Heard::closed(escape), cx)
                }))
                .on_any_mouse_down(cx.listener(|switcher, _, _, cx| {
                    let outside = Close::new(Why::PressOutside, By::Pointer);
                    switcher.heard(Heard::closed(outside), cx)
                }))
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(rgba(SCRIM))
                .child(strip),
        )
    }
}

#[cfg(test)]
mod tests;
