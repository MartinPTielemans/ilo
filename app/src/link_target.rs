use std::{cell::Cell, ops::Range, rc::Rc, time::Duration};

use gpui::{
    App, Bounds, Context, FontWeight, Global, Hsla, Pixels, SharedString, Task, TitlebarOptions,
    Window, WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind, WindowOptions,
    WindowTextSystem, canvas, div, point, prelude::*, px, size,
};

use crate::hover_intent::{Intent, Next};
use crate::{palette::Palette, tooltip};

pub mod card;

pub const DELAY: Duration = ms(motion::DELAY);
pub const GRACE: Duration = ms(motion::GRACE);
pub const FADE_IN: Duration = Duration::ZERO;
pub const FADE_OUT: Duration = ms(motion::FADE_OUT);
pub const WHOLE_AFTER: Duration = ms(motion::WHOLE_AFTER);
pub const RELEASE_POLL: Duration = Duration::from_millis(16);
pub use crate::tokens::link_card::ROOM as CARD_ROOM;
pub use crate::tokens::link_target::HEIGHT;
pub use crate::tokens::link_target::MARGIN;
pub use crate::tokens::link_target::NEAR;
pub use crate::tokens::link_target::RESTING_WIDTH;
pub use crate::tokens::link_target::WINDOW_WIDTH;
pub const WINDOW_HEIGHT: f32 = CARD_ROOM + HEIGHT;
use crate::elevation::{Level, WINDOW_MARGIN};
use crate::motion::ms;
use crate::tokens::link_target::PAD_X;
use crate::tokens::link_target::PRIMARY;
use crate::tokens::link_target::RADIUS;
use crate::tokens::link_target::RIM;
use crate::tokens::link_target::SECONDARY;
use crate::tokens::link_target::TEXT_SIZE;
use crate::tokens::link_target::motion;
const ELLIPSIS: &str = "…";
const LONG: usize = 480;
const LONG_HEAD: usize = 320;

#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub text: SharedString,
    pub domain: Range<usize>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Side {
    #[default]
    Left,
    Right,
}

impl Side {
    pub fn other(self) -> Self {
        match self {
            Side::Left => Side::Right,
            Side::Right => Side::Left,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plate {
    pub before: SharedString,
    pub site: SharedString,
    pub after: SharedString,
    pub width: f32,
}

impl Plate {
    pub fn text(&self) -> String {
        format!("{}{}{}", self.before, self.site, self.after)
    }
}

pub fn text_width(text: &str, system: &WindowTextSystem) -> f32 {
    tooltip::text_width(
        &text.to_string().into(),
        TEXT_SIZE,
        FontWeight::NORMAL,
        system,
    )
}

fn fit(text: &str, room: f32, share: f32, measure: &impl Fn(&str) -> f32) -> String {
    let chars: Vec<char> = text.chars().collect();
    if measure(text) <= room {
        return text.to_string();
    }
    let cut = |keep: usize| -> String {
        let head = (keep as f32 * share).ceil() as usize;
        let tail = keep - head;
        let mut cut: String = chars[..head].iter().collect();
        cut.push_str(ELLIPSIS);
        cut.extend(&chars[chars.len() - tail..]);
        cut
    };
    let (mut fits, mut over) = (0, chars.len());
    while fits + 1 < over {
        let keep = (fits + over) / 2;
        match measure(&cut(keep)) <= room {
            true => fits = keep,
            false => over = keep,
        }
    }
    cut(fits)
}

pub fn address_colors(fill: Hsla, palette: &Palette) -> (Hsla, Hsla) {
    (
        palette.text_on(SECONDARY, fill),
        palette.text_on(PRIMARY, fill),
    )
}

pub fn plate(target: &Target, max: f32, measure: impl Fn(&str) -> f32) -> Plate {
    let room = (max - 2. * PAD_X).max(0.);
    let text = target.text.as_ref();
    let domain = match text.get(target.domain.clone()) {
        Some(_) => target.domain.clone(),
        None => 0..0,
    };
    let (before, site, after) = (
        &text[..domain.start],
        &text[domain.clone()],
        &text[domain.end..],
    );
    let long;
    let after = match after.chars().count() > LONG {
        true => {
            let chars: Vec<char> = after.chars().collect();
            long = format!(
                "{}{ELLIPSIS}{}",
                chars[..LONG_HEAD].iter().collect::<String>(),
                chars[chars.len() - (LONG - LONG_HEAD)..]
                    .iter()
                    .collect::<String>()
            );
            long.as_str()
        }
        false => after,
    };
    let head = measure(&format!("{before}{site}"));
    let (before, site, after) = if head + measure(after) <= room {
        (before.to_string(), site.to_string(), after.to_string())
    } else if head + measure(ELLIPSIS) <= room {
        (
            before.to_string(),
            site.to_string(),
            fit(after, room - head, 0.5, &measure),
        )
    } else if measure(site) + measure(ELLIPSIS) <= room {
        (
            fit(before, room - measure(site), 0., &measure),
            site.to_string(),
            String::new(),
        )
    } else {
        (String::new(), fit(site, room, 1., &measure), String::new())
    };
    let width = measure(&format!("{before}{site}{after}")) + 2. * PAD_X;
    Plate {
        before: before.into(),
        site: site.into(),
        after: after.into(),
        width: width.min(max),
    }
}

pub fn place(card: Bounds<Pixels>, width: f32, side: Side) -> Bounds<Pixels> {
    let left = match side {
        Side::Left => f32::from(card.left()) + MARGIN,
        Side::Right => f32::from(card.right()) - MARGIN - width,
    };
    let top = f32::from(card.bottom()) - MARGIN - HEIGHT;
    Bounds::new(
        point(px(left.max(0.)), px(top.max(0.))),
        size(px(width), px(HEIGHT)),
    )
}

pub fn window_left(frame: Bounds<Pixels>, side: Side) -> f32 {
    match side {
        Side::Left => f32::from(frame.left()),
        Side::Right => f32::from(frame.right()) - WINDOW_WIDTH,
    }
}

pub fn window_top(frame: Bounds<Pixels>) -> f32 {
    f32::from(frame.top()) - CARD_ROOM
}

pub fn near(frame: Bounds<Pixels>, x: f32, y: f32) -> bool {
    let (left, top) = (
        f32::from(frame.left()) - NEAR,
        f32::from(frame.top()) - NEAR,
    );
    let (right, bottom) = (
        f32::from(frame.right()) + NEAR,
        f32::from(frame.bottom()) + NEAR,
    );
    (left..=right).contains(&x) && (top..=bottom).contains(&y)
}

pub trait Host {
    fn show(&self, window: u64, left: f32, top: f32);
    fn hide(&self);
    fn pressed(&self) -> bool;
    fn card_picture(&self, card: u64, url: &str, page: &str) -> bool;
    fn card_cancel(&self, card: u64);
    fn outline(&self, window: &mut Window, frame: Bounds<Pixels>, radius: f32);
}

struct Pending {
    window: u64,
    plate: Plate,
    side: Side,
    left: f32,
    top: f32,
}

pub struct LinkTarget {
    host: Rc<dyn Host>,
    look: Box<dyn Fn(&App) -> (Hsla, Palette)>,
    shown: Option<u64>,
    drawn: Option<(Plate, Side)>,
    pending: Option<Pending>,
    wait: Option<Task<()>>,
    intent: Intent,
    hide_held: bool,
    release: Option<Task<()>>,
    card: Option<card::Card>,
    outlined: Rc<Cell<Option<(Bounds<Pixels>, f32)>>>,
}

struct LinkTargetWindow(WindowHandle<LinkTarget>);

impl Global for LinkTargetWindow {}

pub fn open(
    host: Rc<dyn Host>,
    look: impl Fn(&App) -> (Hsla, Palette) + 'static,
    cx: &mut App,
) -> Option<WindowHandle<LinkTarget>> {
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            point(px(0.), px(0.)),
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
        show: false,
        focus: false,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    };
    let window = cx.open_window(options, |_, cx| {
        cx.new(|_| LinkTarget {
            host,
            look: Box::new(look),
            shown: None,
            drawn: None,
            pending: None,
            wait: None,
            intent: Intent::new(DELAY).with_grace(GRACE),
            hide_held: false,
            release: None,
            card: None,
            outlined: Rc::default(),
        })
    });
    match window {
        Ok(window) => {
            cx.set_global(LinkTargetWindow(window));
            Some(window)
        }
        Err(error) => {
            log!("couldn't open the link target's window: {error}");
            None
        }
    }
}

pub fn show(window: u64, plate: Plate, frame: Bounds<Pixels>, side: Side, cx: &mut App) {
    crate::lazy_window::ready::<LinkTarget>(cx);
    let Some(target) = cx.try_global::<LinkTargetWindow>().map(|target| target.0) else {
        return;
    };
    let (left, top) = (window_left(frame, side), window_top(frame));
    target
        .update(cx, |target, _, cx| {
            target.pending = Some(Pending {
                window,
                plate,
                side,
                left,
                top,
            });
            if target.intent.is_waiting() {
                return;
            }
            match target.intent.enter(cx.background_executor().now()) {
                Next::Open => {
                    target.wait = None;
                    target.reveal(cx);
                }
                Next::Wait(delay) => target.wake_after(delay, cx),
            }
        })
        .ok();
}

pub fn hide(cx: &mut App) {
    let Some(window) = cx.try_global::<LinkTargetWindow>().map(|target| target.0) else {
        return;
    };
    window.update(cx, |target, _, cx| target.hide(cx)).ok();
}

pub fn card_asked(id: u64, link: Target, cx: &mut App) {
    let Some(window) = cx.try_global::<LinkTargetWindow>().map(|target| target.0) else {
        return;
    };
    window
        .update(cx, |target, _, cx| {
            target.close_card(cx);
            let task = cx.spawn(async move |target, cx| {
                cx.background_executor().timer(DELAY).await;
                target
                    .update(cx, |target, cx| {
                        let Some(card) = target.card.as_mut().filter(|card| card.id == id) else {
                            return;
                        };
                        card.task = None;
                        card.shown = true;
                        log!("browser: link card {}", card.state.name());
                        cx.notify();
                    })
                    .ok();
            });
            target.card = Some(card::Card {
                id,
                link,
                state: card::State::Loading,
                shown: false,
                task: Some(task),
            });
        })
        .ok();
}

pub fn card_fetched(id: u64, status: i32, url: String, mime: String, bytes: Vec<u8>, cx: &mut App) {
    let Some(window) = cx.try_global::<LinkTargetWindow>().map(|target| target.0) else {
        return;
    };
    window
        .update(cx, |target, _, cx| {
            let Some(card) = target.card.as_ref().filter(|card| card.id == id) else {
                return;
            };
            match card.state {
                card::State::Page {
                    picture: card::Picture::Waiting,
                    ..
                } => target.card_picture(id, status, bytes, cx),
                card::State::Loading => target.card_page(id, status, url, mime, bytes, cx),
                _ => {}
            }
        })
        .ok();
}

pub fn card_for(link: &Target, cx: &App) -> bool {
    cx.try_global::<LinkTargetWindow>()
        .and_then(|target| target.0.read(cx).ok())
        .is_some_and(|target| target.card.as_ref().is_some_and(|card| &card.link == link))
}

pub fn close_card(cx: &mut App) -> bool {
    let Some(window) = cx.try_global::<LinkTargetWindow>().map(|target| target.0) else {
        return false;
    };
    window
        .update(cx, |target, _, cx| {
            let shown = target.card.as_ref().is_some_and(|card| card.shown);
            target.close_card(cx);
            shown
        })
        .unwrap_or(false)
}

pub fn over(cx: &App) -> Option<u64> {
    let window = cx.try_global::<LinkTargetWindow>()?.0;
    window.read(cx).ok()?.shown
}

impl LinkTarget {
    fn wake_after(&mut self, delay: Duration, cx: &mut Context<Self>) {
        self.wait = Some(cx.spawn(async move |target, cx| {
            cx.background_executor().timer(delay).await;
            target
                .update(cx, |target, cx| {
                    target.wait = None;
                    let now = cx.background_executor().now();
                    if target.intent.due(now) {
                        target.reveal(cx)
                    } else if let Some(left) = target.intent.early(now) {
                        target.wake_after(left, cx)
                    }
                })
                .ok();
        }));
    }

    fn reveal(&mut self, cx: &mut Context<Self>) {
        if self.pending.is_some() && self.host.pressed() {
            return self.await_release(cx);
        }
        let Some(Pending {
            window,
            plate,
            side,
            left,
            top,
        }) = self.pending.take()
        else {
            return;
        };
        if self.shown.is_none() {
            log!("browser: link target plate {}", plate.text());
        }
        self.shown = Some(window);
        self.drawn = Some((plate, side));
        self.hide_held = false;
        self.host.show(window, left, top);
        cx.notify();
    }

    fn close_card(&mut self, cx: &mut Context<Self>) {
        if let Some(card) = self.card.take() {
            self.host.card_cancel(card.id);
            log!("browser: link card closed");
            cx.notify();
        }
    }

    fn hide(&mut self, cx: &mut Context<Self>) {
        self.wait = None;
        self.pending = None;
        self.close_card(cx);
        if self.shown.is_none() {
            self.intent.leave();
        }
        if self.shown.take().is_some() {
            self.intent.close(cx.background_executor().now());
            if self.host.pressed() {
                self.hide_held = true;
                return self.await_release(cx);
            }
            self.hide_window();
        }
    }

    fn hide_window(&mut self) {
        self.hide_held = false;
        self.host.hide();
        log!("browser: link target hidden");
    }

    fn await_release(&mut self, cx: &mut Context<Self>) {
        if self.release.is_some() {
            return;
        }
        log!("browser: link target waits for the release");
        self.release = Some(cx.spawn(async move |target, cx| {
            loop {
                cx.background_executor().timer(RELEASE_POLL).await;
                let released = target
                    .update(cx, |target, cx| {
                        if target.host.pressed() {
                            return false;
                        }
                        target.release = None;
                        if target.pending.is_some() {
                            target.reveal(cx);
                        } else if target.hide_held {
                            target.hide_window();
                        }
                        true
                    })
                    .unwrap_or(true);
                if released {
                    break;
                }
            }
        }));
    }
}

impl Render for LinkTarget {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let root = div()
            .size_full()
            .p(px(WINDOW_MARGIN))
            .font_family(crate::face::UI)
            .flex()
            .flex_col()
            .justify_end();
        let Some((plate, side)) = self.drawn.clone() else {
            return root;
        };
        let root = match side {
            Side::Left => root.items_start(),
            Side::Right => root.items_end(),
        };
        let (fill, palette) = (self.look)(cx);
        if let Some(card) = self.card.as_ref().filter(|card| card.shown) {
            let scale = window.scale_factor();
            return root.child(
                div()
                    .relative()
                    .child(card::render(&card.state, &plate, fill, &palette, scale))
                    .child(self.outline(crate::tokens::hover_card::RADIUS)),
            );
        }
        let (path, site) = address_colors(fill, &palette);
        let text = div()
            .absolute()
            .left(px(PAD_X))
            .h_full()
            .flex()
            .items_center()
            .whitespace_nowrap()
            .text_size(px(TEXT_SIZE))
            .text_color(path)
            .child(plate.before)
            .child(div().text_color(site).child(plate.site))
            .child(plate.after);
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
                .relative()
                .w(px(plate.width))
                .h(px(HEIGHT))
                .rounded(px(RADIUS))
                .shadow(Level::Popover.shadow())
                .bg(fill)
                .child(text)
                .child(rim)
                .child(self.outline(RADIUS)),
        )
    }
}

impl LinkTarget {
    fn outline(&self, radius: f32) -> impl IntoElement {
        let (host, outlined) = (self.host.clone(), self.outlined.clone());
        canvas(
            move |frame, window, _| {
                if outlined.get() != Some((frame, radius)) {
                    outlined.set(Some((frame, radius)));
                    host.outline(window, frame, radius);
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }
}

#[cfg(test)]
mod tests;
