use std::{rc::Rc, sync::Arc, time::Duration};

use gpui::{
    App, Bounds, Context, Div, FontWeight, Global, Pixels, Point, Rgba, SharedString, Size, Task,
    TextRun, TitlebarOptions, Window, WindowBackgroundAppearance, WindowBounds, WindowHandle,
    WindowKind, WindowOptions, WindowTextSystem, div, font, point, prelude::*, px, rgb, size,
};

pub const DELAY: Duration = ms(motion::DELAY);
pub const GRACE: Duration = ms(motion::GRACE);
pub const FADE_IN: Duration = Duration::ZERO;
pub const FADE_OUT: Duration = ms(motion::FADE_OUT);
use crate::motion::ms;
pub use crate::tokens::tooltip::BESIDE;
pub use crate::tokens::tooltip::EDGE_INSET;
pub use crate::tokens::tooltip::GAP;
use crate::tokens::tooltip::HEIGHT;
pub use crate::tokens::tooltip::WINDOW_WIDTH;
use crate::tokens::tooltip::motion;
pub use crate::tokens::tooltip::{BUTTON_X, BUTTON_Y};
use crate::tokens::tooltip::{DETAIL, DETAIL_GAP};
pub const WINDOW_HEIGHT: f32 = HEIGHT;
const RADIUS: f32 = HEIGHT / 2.;
use crate::elevation::{Level, WINDOW_MARGIN};
use crate::hover_intent::{Intent, Next};
use crate::palette::{Float, INK, OVERLAY_DARK, PAPER, Tone, over};
use crate::tokens::tooltip::CHIP;
use crate::tokens::tooltip::CHIP_AFTER_TEXT;
use crate::tokens::tooltip::CHIP_BODY;
use crate::tokens::tooltip::CHIP_GAP;
use crate::tokens::tooltip::CHIP_LIP;
use crate::tokens::tooltip::CHIP_LIP_FILL;
use crate::tokens::tooltip::CHIP_PADDING;
use crate::tokens::tooltip::CHIP_RADIUS;
use crate::tokens::tooltip::CHIP_TEXT_SIZE;
use crate::tokens::tooltip::END;
use crate::tokens::tooltip::NEAR_RADIUS;
use crate::tokens::tooltip::RIM;
use crate::tokens::tooltip::TEXT_SIZE;
use crate::tokens::tooltip::TEXT_X;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Over {
    Window(u64),
    Overlay(i32),
}

pub trait Host {
    fn show(&self, over: Over, left: f32, top: f32);
    fn hide(&self);
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tip {
    pub text: SharedString,
    pub keys: Vec<SharedString>,
    pub detail: SharedString,
}

impl Tip {
    pub fn named(text: SharedString) -> Self {
        Tip {
            text,
            keys: Vec::new(),
            detail: SharedString::default(),
        }
    }

    pub fn detailed(text: SharedString, detail: SharedString) -> Self {
        Tip {
            detail,
            ..Tip::named(text)
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Align {
    Under,
    Text,
    Beside,
    BesideLeft,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Anchor {
    pub x: f32,
    pub align: Align,
    pub top: f32,
    pub bottom: f32,
    pub window: (f32, f32),
}

impl Anchor {
    pub fn under(frame: Bounds<Pixels>, window: Size<Pixels>) -> Self {
        Anchor {
            x: f32::from(frame.origin.x + frame.size.width / 2.),
            align: Align::Under,
            top: f32::from(frame.origin.y),
            bottom: f32::from(frame.bottom()),
            window: (window.width.into(), window.height.into()),
        }
    }

    pub fn titled(frame: Bounds<Pixels>, title: f32, window: Size<Pixels>) -> Self {
        let x = f32::from(frame.origin.x) + title;
        Anchor {
            x,
            align: Align::Text,
            ..Self::under(frame, window)
        }
    }

    pub fn beside(frame: Bounds<Pixels>, window: Size<Pixels>, left: bool) -> Self {
        let (x, align) = match left {
            true => (f32::from(frame.left()), Align::BesideLeft),
            false => (f32::from(frame.right()), Align::Beside),
        };
        Anchor {
            x,
            align,
            ..Self::under(frame, window)
        }
    }
}

fn mirrored(anchor: Anchor, width: f32) -> bool {
    match anchor.align {
        Align::Under => {
            anchor.x + BUTTON_X + width > anchor.window.0 - EDGE_INSET
                && anchor.x - BUTTON_X - width >= EDGE_INSET
        }
        Align::BesideLeft => true,
        Align::Text | Align::Beside => false,
    }
}

pub fn place(anchor: Anchor, (width, height): (f32, f32)) -> (f32, f32) {
    let left = match anchor.align {
        Align::Under if mirrored(anchor, width) => anchor.x - BUTTON_X - width,
        Align::Under => anchor.x + BUTTON_X,
        Align::Text => anchor.x - TEXT_X,
        Align::Beside => anchor.x + BESIDE,
        Align::BesideLeft => anchor.x - BESIDE - width,
    };
    let left = left
        .min(anchor.window.0 - width - EDGE_INSET)
        .max(EDGE_INSET);
    let middle = (anchor.top + anchor.bottom) / 2.;
    let top = match anchor.align {
        Align::Beside | Align::BesideLeft => middle - height / 2.,
        Align::Under if above(anchor, height) => middle - BUTTON_Y - height,
        Align::Under => middle + BUTTON_Y,
        _ if above(anchor, height) => anchor.top - GAP - height,
        _ => anchor.bottom + GAP,
    };
    (left, top.min(anchor.window.1 - height).max(0.))
}

fn above(anchor: Anchor, height: f32) -> bool {
    match anchor.align {
        Align::Beside | Align::BesideLeft => false,
        Align::Under => (anchor.top + anchor.bottom) / 2. + BUTTON_Y + height > anchor.window.1,
        Align::Text => anchor.bottom + GAP + height > anchor.window.1,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Near {
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

fn near(anchor: Anchor, width: f32, height: f32) -> Near {
    match (above(anchor, height), mirrored(anchor, width)) {
        (false, false) => Near::TopLeft,
        (false, true) => Near::TopRight,
        (true, false) => Near::BottomLeft,
        (true, true) => Near::BottomRight,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    pub width: f32,
    pub text: f32,
    pub truncated: bool,
    pub chips: Vec<(f32, f32)>,
}

pub fn layout(text: f32, chips: &[f32]) -> Layout {
    let keys = match chips.len() {
        0 => 0.,
        count => CHIP_AFTER_TEXT + chips.iter().sum::<f32>() + CHIP_GAP * (count - 1) as f32,
    };
    let room = (WINDOW_WIDTH - TEXT_X - keys - END).max(0.);
    let (text, truncated) = (text.min(room), text > room);
    let mut left = TEXT_X + text + CHIP_AFTER_TEXT;
    let chips = (chips.iter())
        .map(|&width| {
            let chip = (left, width);
            left += width + CHIP_GAP;
            chip
        })
        .collect();
    Layout {
        width: TEXT_X + text + keys + END,
        text,
        truncated,
        chips,
    }
}

pub(crate) fn text_width(
    text: &SharedString,
    size: f32,
    weight: FontWeight,
    system: &WindowTextSystem,
) -> f32 {
    let run = TextRun {
        len: text.len(),
        font: gpui::Font {
            weight,
            ..font(crate::face::UI)
        },
        color: rgb(PAPER).into(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    f32::from(
        system
            .shape_line(text.clone(), px(size), &[run], None)
            .width,
    )
}

fn measure(tip: &Tip, system: &WindowTextSystem) -> Layout {
    let mut text = text_width(&tip.text, TEXT_SIZE, FontWeight::SEMIBOLD, system);
    if !tip.detail.is_empty() {
        text += DETAIL_GAP + text_width(&tip.detail, TEXT_SIZE, FontWeight::NORMAL, system);
    }
    let chips: Vec<f32> = (tip.keys.iter())
        .map(|key| {
            let glyph = text_width(key, CHIP_TEXT_SIZE, FontWeight::SEMIBOLD, system);
            (glyph + 2. * CHIP_PADDING).max(CHIP)
        })
        .collect();
    layout(text, &chips)
}

pub fn text_for(name: &str) -> Option<SharedString> {
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_string().into())
}

pub struct Tooltip {
    host: Rc<dyn Host>,
    system: Arc<WindowTextSystem>,
    shown: Option<Tip>,
    drawn: Option<(Tip, Layout, Near)>,
    wait: Option<(Task<()>, Waiting)>,
    intent: Intent,
}

type Waiting = (Over, Tip, Anchor);

struct TooltipWindow(WindowHandle<Tooltip>);

impl Global for TooltipWindow {}

pub fn open(host: Rc<dyn Host>, cx: &mut App) -> Option<WindowHandle<Tooltip>> {
    open_at(host, point(px(0.), px(0.)), false, cx)
}

pub fn open_at(
    host: Rc<dyn Host>,
    origin: Point<Pixels>,
    show: bool,
    cx: &mut App,
) -> Option<WindowHandle<Tooltip>> {
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            origin,
            size(
                px(WINDOW_WIDTH + 2. * WINDOW_MARGIN),
                px(WINDOW_HEIGHT + 2. * WINDOW_MARGIN),
            ),
        ))),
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
    let window = cx.open_window(options, |window, cx| {
        let system = window.text_system().clone();
        cx.new(|_| Tooltip {
            host,
            system,
            shown: None,
            drawn: None,
            wait: None,
            intent: Intent::new(DELAY).with_grace(GRACE),
        })
    });
    match window {
        Ok(window) => {
            cx.set_global(TooltipWindow(window));
            Some(window)
        }
        Err(error) => {
            log!("couldn't open the tooltip's window: {error}");
            None
        }
    }
}

pub fn hover(window: u64, tip: Tip, anchor: Anchor, cx: &mut App) {
    hover_over(Over::Window(window), tip, anchor, cx);
}

pub fn hover_over(over: Over, tip: Tip, anchor: Anchor, cx: &mut App) {
    crate::lazy_window::ready::<Tooltip>(cx);
    let Some(tooltip) = cx.try_global::<TooltipWindow>().map(|tooltip| tooltip.0) else {
        return;
    };
    tooltip
        .update(cx, |tooltip, _, cx| {
            let now = cx.background_executor().now();
            match tooltip.intent.enter(now) {
                Next::Open => {
                    tooltip.wait = None;
                    tooltip.show(over, tip, anchor, cx);
                }
                Next::Wait(delay) => tooltip.wait_for((over, tip, anchor), delay, cx),
            }
        })
        .ok();
}

pub fn moved(cx: &mut App) {
    let Some(tooltip) = cx.try_global::<TooltipWindow>().map(|tooltip| tooltip.0) else {
        return;
    };
    if tooltip.read(cx).is_ok_and(|tooltip| tooltip.wait.is_none()) {
        return;
    }
    tooltip
        .update(cx, |tooltip, _, cx| {
            let now = cx.background_executor().now();
            if let Some(delay) = tooltip.intent.restart(now)
                && let Some((_, waiting)) = tooltip.wait.take()
            {
                tooltip.wait_for(waiting, delay, cx);
            }
        })
        .ok();
}

pub fn dismiss(cx: &mut App) {
    let Some(window) = cx.try_global::<TooltipWindow>().map(|tooltip| tooltip.0) else {
        return;
    };
    window.update(cx, |tooltip, _, cx| tooltip.dismiss(cx)).ok();
}

impl Tooltip {
    fn wait_for(&mut self, waiting: Waiting, delay: Duration, cx: &mut Context<Self>) {
        let (over, tip, anchor) = waiting.clone();
        let timer = cx.spawn(async move |tooltip, cx| {
            cx.background_executor().timer(delay).await;
            tooltip
                .update(cx, |tooltip, cx| {
                    tooltip.wait = None;
                    let now = cx.background_executor().now();
                    if tooltip.intent.due(now) {
                        tooltip.show(over, tip, anchor, cx)
                    } else if let Some(left) = tooltip.intent.early(now) {
                        tooltip.wait_for((over, tip, anchor), left, cx)
                    }
                })
                .ok();
        });
        self.wait = Some((timer, waiting));
    }

    fn show(&mut self, over: Over, tip: Tip, anchor: Anchor, cx: &mut Context<Self>) {
        let layout = measure(&tip, &self.system);
        let (left, top) = place(anchor, (layout.width, HEIGHT));
        log!("browser: tooltip at {left} {top} {} {HEIGHT}", layout.width);
        if self.shown.as_ref() != Some(&tip) {
            log!("browser: tooltip shown {}", label(&tip));
        }
        self.shown = Some(tip.clone());
        let near = near(anchor, layout.width, HEIGHT);
        self.drawn = Some((tip, layout, near));
        self.host.show(over, left, top);
        cx.notify();
    }

    fn dismiss(&mut self, cx: &mut Context<Self>) {
        self.wait = None;
        self.intent.close(cx.background_executor().now());
        if self.shown.take().is_some() {
            self.host.hide();
            log!("browser: tooltip hidden");
        }
    }
}

fn label(tip: &Tip) -> String {
    let joint = if crate::shell::OFF_THE_MAC { "+" } else { "" };
    let named = match tip.keys.is_empty() {
        true => tip.text.to_string(),
        false => format!("{} {}", tip.text, tip.keys.join(joint)),
    };
    match tip.detail.is_empty() {
        true => named,
        false => format!("{named} · {}", tip.detail),
    }
}

impl Render for Tooltip {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let root = div()
            .size_full()
            .p(px(WINDOW_MARGIN))
            .font_family(crate::face::UI);
        let Some((tip, layout, near)) = self.drawn.clone() else {
            return root;
        };
        log!("browser: tooltip drawn {}", layout.width);
        let text = div()
            .absolute()
            .left(px(TEXT_X))
            .h_full()
            .flex()
            .items_center()
            .text_size(px(TEXT_SIZE))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgb(PAPER))
            .when(layout.truncated, |text| text.w(px(layout.text)).truncate())
            .child(tip.text)
            .when(!tip.detail.is_empty(), |text| {
                text.child(
                    div()
                        .ml(px(DETAIL_GAP))
                        .font_weight(FontWeight::NORMAL)
                        .text_color(rgb(PAPER).opacity(DETAIL))
                        .child(tip.detail),
                )
            });
        let chip_top = (HEIGHT - CHIP_BODY) / 2.;
        let chips = tip
            .keys
            .into_iter()
            .zip(layout.chips)
            .flat_map(|(key, (left, width))| {
                let chip = |top: f32, fill: Rgba| {
                    div()
                        .absolute()
                        .left(px(left))
                        .top(px(top))
                        .w(px(width))
                        .h(px(CHIP_BODY))
                        .rounded(px(CHIP_RADIUS))
                        .bg(fill)
                };
                let body = (chip(chip_top, rgb(PAPER))
                    .flex()
                    .items_center()
                    .justify_center())
                .text_size(px(CHIP_TEXT_SIZE))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(INK))
                .child(key);
                let lip = over(rgb(OVERLAY_DARK), rgb(PAPER), CHIP_LIP_FILL);
                [chip(chip_top + CHIP_LIP, lip), body]
            });
        let shape = |shape: Div| {
            let shape = shape.rounded(px(RADIUS));
            match near {
                Near::TopLeft => shape.rounded_tl(px(NEAR_RADIUS)),
                Near::TopRight => shape.rounded_tr(px(NEAR_RADIUS)),
                Near::BottomLeft => shape.rounded_bl(px(NEAR_RADIUS)),
                Near::BottomRight => shape.rounded_br(px(NEAR_RADIUS)),
            }
        };
        let rim = shape(div().absolute().top_0().left_0().size_full())
            .border(px(RIM))
            .border_color(Level::Popover.rim());
        root.child(
            shape(div().relative().w(px(layout.width)).h(px(HEIGHT)))
                .shadow(Level::Popover.shadow())
                .bg(Float::Tooltip.fill(Tone::Dark))
                .child(text)
                .children(chips)
                .child(rim),
        )
    }
}

#[cfg(test)]
mod tests;
