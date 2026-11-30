use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    App, Bounds, Context, FontWeight, Global, Hsla, Pixels, Point, Role, SharedString, Size,
    TitlebarOptions, Window, WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind,
    WindowOptions, canvas, div, point, prelude::*, px, rgb, rgba, size, svg,
};

use crate::elevation::Level;
use crate::palette::{Palette, STATE_HOVERED, STATE_PRESSED};
use crate::tokens::find_bar::FILL;
use crate::tokens::foot_bar::*;

pub trait Host {
    fn show(&self, window: u64, place: Place);
    fn hide(&self);
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub left: f32,
    pub right: f32,
    pub bottom: f32,
    pub size: Size<Pixels>,
}

#[derive(Clone)]
pub struct Bar {
    pub lead: Option<Lead>,
    pub words: SharedString,
    pub hint: Option<SharedString>,
    pub buttons: Vec<Button>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Lead {
    pub glyph: Option<&'static str>,
    pub text: SharedString,
}

#[derive(Clone)]
pub struct Button {
    pub label: SharedString,
    pub key: Option<&'static str>,
    pub primary: bool,
    pub enabled: bool,
    pub name: &'static str,
    pub run: Rc<dyn Fn(&mut App)>,
}

pub fn sample(kind: &str) -> Option<Bar> {
    let button = |label: &str, key, primary, enabled| Button {
        label: label.to_owned().into(),
        key,
        primary,
        enabled,
        name: "sample",
        run: Rc::new(|_: &mut App| {}),
    };
    let question = match kind {
        "long" => {
            "Which one is “the box on the right”, the one with the recipes, or the video above \
             it, or the panel that slides in when the page scrolls past the comments? Show me."
        }
        _ => "Which one is “the box on the right”? Show me.",
    };
    match kind {
        "arrange" => Some(Bar {
            lead: None,
            words: "Traded the video with Trending".into(),
            hint: None,
            buttons: vec![
                button("Undo", Some("cmd-z"), false, true),
                button("Reset", None, false, true),
                button("Done", Some("escape"), true, true),
            ],
        }),
        "point" | "long" => Some(Bar {
            lead: Some(Lead {
                glyph: Some("icons/terminal.svg"),
                text: "Claude asks".into(),
            }),
            words: question.into(),
            hint: Some("Click what you mean".into()),
            buttons: vec![
                button("Not Now", Some("escape"), false, true),
                button("Send", Some("cmd-enter"), true, false),
            ],
        }),
        _ => None,
    }
}

fn key_text(key: &str) -> SharedString {
    match key {
        "escape" => "esc".into(),
        key => crate::shell::keystroke_label(key).into(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Layout {
    size: Size<Pixels>,
    words: f32,
    lines: usize,
    whole: bool,
}

type Measure<'a> = &'a dyn Fn(&SharedString, f32, FontWeight) -> f32;

fn layout(bar: &Bar, room: f32, measure: Measure) -> Layout {
    let button = |button: &Button| {
        let label = measure(&button.label, TEXT, FontWeight::MEDIUM);
        let key = (button.key).map_or(0., |key| {
            KEY_GAP + measure(&key_text(key), TEXT, FontWeight::NORMAL)
        });
        BUTTON_PAD * 2. + label + key
    };
    let tall = bar.lead.is_some();
    let (gap, edges) = match tall {
        true => (TALL_GAP, TALL_LEFT + TALL_RIGHT),
        false => (GAP, LEFT + RIGHT),
    };
    let after: f32 = (bar.hint.iter())
        .map(|hint| gap + measure(hint, HINT, FontWeight::NORMAL))
        .chain(bar.buttons.iter().map(|each| gap + button(each)))
        .sum();
    let after = after
        + if tall || bar.buttons.is_empty() {
            0.
        } else {
            LINE_GAP
        };
    let measured = measure(&bar.words, TEXT, FontWeight::NORMAL);
    let room_for_words = (room - edges - after).max(0.);
    let (words, lines, height) = match &bar.lead {
        Some(lead) => {
            let glyph = lead.glyph.map_or(0., |_| LEAD_GLYPH + LEAD_GLYPH_GAP);
            let lead = glyph + measure(&lead.text, LEAD, FontWeight::NORMAL);
            let lines = if measured > WORDS_WIDTH { 2 } else { 1 };
            let column = measured.min(WORDS_WIDTH).max(lead).min(room_for_words);
            (column, lines, TALL_HEIGHT + WORDS_LINE * (lines - 1) as f32)
        }
        None => (measured.min(room_for_words), 1, HEIGHT),
    };
    let width = (edges + words + after).ceil();
    Layout {
        size: size(px(width), px(height)),
        words: width - edges - after,
        lines,
        whole: lines == 1 && measured <= words,
    }
}

fn place(page: Bounds<Pixels>, content: Size<Pixels>, size: Size<Pixels>) -> Place {
    Place {
        left: f32::from(page.left()),
        right: f32::from(content.width - page.right()),
        bottom: f32::from(content.height - page.bottom()) + BOTTOM,
        size,
    }
}

fn origin(place: &Place, content: Size<Pixels>) -> Point<Pixels> {
    let between = f32::from(content.width) - place.left - place.right;
    point(
        px(place.left + (between - f32::from(place.size.width)) / 2.),
        px(f32::from(content.height) - place.bottom - f32::from(place.size.height)),
    )
}

struct Shown {
    window: u64,
    bar: Rc<Bar>,
    layout: Layout,
    drawn: bool,
    origin: Point<Pixels>,
    placed: Rc<RefCell<Vec<Option<Bounds<Pixels>>>>>,
}

pub struct FootBar {
    host: Rc<dyn Host>,
    look: Box<dyn Fn(u64, &App) -> Palette>,
    shown: Option<Shown>,
    earlier: Vec<Shown>,
    on_screen: Option<Rc<Bar>>,
}

struct FootBarWindow(WindowHandle<FootBar>);

impl Global for FootBarWindow {}

pub fn open(
    host: Rc<dyn Host>,
    look: impl Fn(u64, &App) -> Palette + 'static,
    cx: &mut App,
) -> Option<WindowHandle<FootBar>> {
    let bounds = Bounds::new(point(px(0.), px(0.)), size(px(HEIGHT), px(HEIGHT)));
    open_at(host, look, bounds, false, cx)
}

pub fn open_at(
    host: Rc<dyn Host>,
    look: impl Fn(u64, &App) -> Palette + 'static,
    bounds: Bounds<Pixels>,
    show: bool,
    cx: &mut App,
) -> Option<WindowHandle<FootBar>> {
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(TitlebarOptions {
            title: None,
            appears_transparent: true,
            traffic_light_position: None,
        }),
        kind: WindowKind::Floating,
        show,
        focus: false,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    };
    let window = cx.open_window(options, |_, cx| {
        cx.new(|_| FootBar {
            host,
            look: Box::new(look),
            shown: None,
            earlier: Vec::new(),
            on_screen: None,
        })
    });
    match window {
        Ok(window) => {
            cx.set_global(FootBarWindow(window));
            Some(window)
        }
        Err(error) => {
            log!("couldn't open the foot bar: {error}");
            None
        }
    }
}

pub fn show(window: u64, page: Bounds<Pixels>, content: Size<Pixels>, bar: Bar, cx: &mut App) {
    crate::lazy_window::ready::<FootBar>(cx);
    let Some(handle) = cx.try_global::<FootBarWindow>().map(|bar| bar.0) else {
        return;
    };
    let _ = handle.update(cx, |foot_bar, gpui_window, cx| {
        let system = gpui_window.text_system().clone();
        let measure = |text: &SharedString, size: f32, weight| {
            crate::tooltip::text_width(text, size, weight, &system)
        };
        let room = f32::from(page.size.width) - BOTTOM * 2.;
        let layout = layout(&bar, room, &measure);
        let place = place(page, content, layout.size);
        let origin = origin(&place, content);
        let placed = Rc::new(RefCell::new(vec![None; bar.buttons.len()]));
        if let Some(was) = foot_bar.shown.take() {
            if was.drawn {
                foot_bar.earlier.clear();
            }
            foot_bar.earlier.push(was);
        }
        foot_bar.earlier.retain(|was| was.window == window);
        foot_bar.shown = Some(Shown {
            window,
            bar: Rc::new(bar),
            layout,
            drawn: false,
            origin,
            placed,
        });
        foot_bar.host.show(window, place);
        cx.notify();
    });
}

pub fn hide(cx: &mut App) {
    let Some(handle) = cx.try_global::<FootBarWindow>().map(|bar| bar.0) else {
        return;
    };
    let _ = handle.update(cx, |foot_bar, _, cx| {
        foot_bar.earlier.clear();
        foot_bar.on_screen = None;
        if foot_bar.shown.take().is_some() {
            foot_bar.host.hide();
            cx.notify();
        }
    });
}

pub fn shown_over(cx: &App) -> Option<u64> {
    let handle = cx.try_global::<FootBarWindow>()?.0;
    handle
        .read(cx)
        .ok()?
        .shown
        .as_ref()
        .map(|shown| shown.window)
}

impl FootBar {
    fn press(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(button) = (self.on_screen.as_ref()).and_then(|bar| bar.buttons.get(index)) else {
            return;
        };
        if !button.enabled {
            return;
        }
        log!("browser: foot bar {} pressed", button.name);
        let run = button.run.clone();
        cx.defer(move |cx| run(cx));
    }
}

impl Render for FootBar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let root = div().size_full().font_family(crate::face::UI);
        let viewport = window.viewport_size();
        let fits = |shown: &Shown| {
            let size = shown.layout.size;
            (f32::from(viewport.width) - f32::from(size.width)).abs() < 1.
                && (f32::from(viewport.height) - f32::from(size.height)).abs() < 1.
        };
        let earlier = match &self.shown {
            Some(shown) if !fits(shown) => self.earlier.iter().rposition(fits),
            _ => None,
        };
        match earlier {
            Some(index) => _ = self.earlier.drain(..index),
            None => self.earlier.clear(),
        }
        let shown = match earlier {
            Some(_) => self.earlier.first_mut(),
            None => self.shown.as_mut(),
        };
        self.on_screen = shown.as_ref().map(|shown| shown.bar.clone());
        let Some(shown) = shown else {
            return root;
        };
        if !shown.drawn {
            match window.is_visible() {
                true => {
                    log!("browser: foot bar drawn over {}", shown.window);
                    log!(
                        "browser: foot bar drew {}x{} in {}x{}",
                        f32::from(shown.layout.size.width).round(),
                        f32::from(shown.layout.size.height).round(),
                        f32::from(viewport.width).round(),
                        f32::from(viewport.height).round(),
                    );
                }
                false => window.request_animation_frame(),
            }
            shown.drawn = window.is_visible();
        }
        let shown = &*shown;
        let palette = (self.look)(shown.window, cx);
        let a11y = window.is_a11y_active();
        let bar = &shown.bar;
        let layout = match viewport.width < shown.layout.size.width {
            true => {
                let system = window.text_system().clone();
                let measure = |text: &SharedString, size: f32, weight| {
                    crate::tooltip::text_width(text, size, weight, &system)
                };
                layout(bar, f32::from(viewport.width) - BOTTOM * 2., &measure)
            }
            false => shown.layout,
        };
        let root = root
            .flex()
            .flex_col()
            .items_center()
            .pt((viewport.height - layout.size.height - px(BOTTOM)).max(px(0.)));
        let tall = bar.lead.is_some();
        let bar_said = match &bar.lead {
            Some(lead) => format!("{}: {}", lead.text, bar.words),
            None => bar.words.to_string(),
        };
        let (radius, left, right, gap) = match tall {
            true => (TALL_RADIUS, TALL_LEFT, TALL_RIGHT, TALL_GAP),
            false => (RADIUS, LEFT, RIGHT, GAP),
        };
        let words = div()
            .flex_none()
            .w(px(layout.words))
            .text_color(rgba(INK))
            .text_size(px(TEXT))
            .line_height(px(WORDS_LINE));
        let words = match (layout.lines, layout.whole) {
            (1, true) => words.whitespace_nowrap(),
            (1, false) => words.truncate(),
            (lines, _) => words.line_clamp(lines).text_ellipsis(),
        }
        .child(bar.words.clone());
        let words = match &bar.lead {
            Some(lead) => div()
                .flex()
                .flex_col()
                .gap(px(LINES_GAP))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(LEAD_GLYPH_GAP))
                        .text_size(px(LEAD))
                        .text_color(rgba(QUIET))
                        .children(lead.glyph.map(|path| {
                            svg()
                                .path(path)
                                .size(px(LEAD_GLYPH))
                                .text_color(rgba(QUIET))
                        }))
                        .child(lead.text.clone()),
                )
                .child(words),
            None => words.mr(px(if bar.buttons.is_empty() { 0. } else { LINE_GAP })),
        };
        let buttons = (bar.buttons.iter().enumerate()).map(|(index, button)| {
            let (plate, ink): (Hsla, Hsla) = match button.primary {
                true => (palette.accent.into(), palette.accent_label.into()),
                false => (rgba(BUTTON_PLATE).into(), rgba(INK).into()),
            };
            let key_ink = match button.primary {
                true => ink.opacity(PRIMARY_KEY),
                false => rgba(QUIET).into(),
            };
            let enabled = button.enabled;
            let (name, origin, placed) = (button.name, shown.origin, shown.placed.clone());
            let listener = canvas(
                move |bounds, _, _| {
                    let at = Bounds::new(bounds.origin + origin, bounds.size);
                    let mut placed = placed.borrow_mut();
                    if placed.get(index).is_some_and(|was| *was != Some(at)) {
                        placed[index] = Some(at);
                        log!(
                            "browser: foot bar {name} at {} {} {} {}",
                            f32::from(at.origin.x).round(),
                            f32::from(at.origin.y).round(),
                            f32::from(at.size.width).round(),
                            f32::from(at.size.height).round(),
                        );
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full();
            div()
                .id(("foot-bar-button", index))
                .relative()
                .h(px(BUTTON_HEIGHT))
                .px(px(BUTTON_PAD))
                .flex()
                .flex_none()
                .items_center()
                .gap(px(KEY_GAP))
                .rounded(px(BUTTON_RADIUS))
                .bg(plate)
                .text_color(ink)
                .font_weight(FontWeight::MEDIUM)
                .when(!enabled, |button| button.opacity(DISABLED))
                .when(enabled, |button| {
                    button
                        .hover(|style| style.bg(Palette::on_dark(STATE_HOVERED)))
                        .active(|style| style.bg(Palette::on_dark(STATE_PRESSED)))
                })
                .when(a11y, |each| {
                    each.role(Role::Button)
                        .aria_label(button.label.to_string())
                        .when(!enabled, |each| {
                            each.a11y_synthetic_children(|builder| {
                                builder.parent_node().set_disabled()
                            })
                        })
                })
                .on_click(cx.listener(move |bar, _, _, cx| bar.press(index, cx)))
                .child(listener)
                .child(button.label.clone())
                .children(button.key.map(|key| {
                    div()
                        .font_weight(FontWeight::NORMAL)
                        .text_color(key_ink)
                        .child(key_text(key))
                }))
        });
        root.child(
            div()
                .id("foot-bar")
                .when(a11y, |bar| bar.role(Role::Toolbar).aria_label(bar_said))
                .flex_none()
                .w(layout.size.width)
                .h(layout.size.height)
                .relative()
                .flex()
                .items_center()
                .gap(px(gap))
                .pl(px(left))
                .pr(px(right))
                .rounded(px(radius))
                .bg(rgb(FILL))
                .text_size(px(TEXT))
                .child(words)
                .children(bar.hint.clone().map(|hint| {
                    div()
                        .flex_none()
                        .text_size(px(HINT))
                        .text_color(rgba(QUIET))
                        .child(hint)
                }))
                .children(buttons)
                .child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .size_full()
                        .rounded(px(radius))
                        .border(px(0.5))
                        .border_color(Level::Popover.rim()),
                ),
        )
    }
}

#[cfg(test)]
mod tests;
