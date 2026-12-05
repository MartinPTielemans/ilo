use std::time::Instant;
use std::{cell::Cell, rc::Rc, time::Duration};

use gpui::{
    App, Bounds, ClickEvent, Context, FocusHandle, FontWeight, Global, Pixels, Point, Role,
    SharedString, Subscription, Task, TitlebarOptions, Window, WindowBackgroundAppearance,
    WindowBounds, WindowHandle, WindowKind, WindowOptions, accesskit::Live, canvas, div, point,
    prelude::*, px, size, svg,
};

use crate::glass;
use crate::hold::{Hold, Reason};
use crate::palette::{Float, Ground, Palette, Tone};
use crate::shell::{cubic_bezier, scaled::scaled_from_bottom, spring};

use crate::elevation::{Level, WINDOW_MARGIN};
use crate::tokens::toast::BOTTOM;
use crate::tokens::toast::CHIP_FILL;
use crate::tokens::toast::CHIP_GAP;
use crate::tokens::toast::CHIP_GLYPH;
use crate::tokens::toast::CHIP_HEIGHT;
use crate::tokens::toast::CHIP_X;
use crate::tokens::toast::HEIGHT;
use crate::tokens::toast::ICON;
use crate::tokens::toast::KEY_GAP;
use crate::tokens::toast::QUIET;
#[cfg(test)]
const RADIUS: f32 = HEIGHT / 2.;
use crate::tokens::toast::TEXT_LEFT;
use crate::tokens::toast::TEXT_RIGHT;
use crate::tokens::toast::TEXT_SIZE;
pub use crate::tokens::toast::WINDOW_HEIGHT;
const FROM: f32 = 0.7;
const RESPONSE: f32 = 0.32;
const DAMPING: f32 = 0.52;
const FADE_IN: f32 = 0.1;
const LEAVE: f32 = 0.07;
const BUMP: f32 = 1.044;
const BUMP_UP: f32 = 0.04;
const BUMP_TIME: f32 = 0.2;
const NOTE: &str = match crate::shell::OFF_THE_MAC {
    true => "Press Esc to exit full screen",
    false => "To exit full screen, press ⎋.",
};
const NOTE_TIME: Duration = Duration::from_millis(4800);

const UNDO_BUTTON: &str = "undo";

pub trait Host {
    fn show(&self);
    fn hide(&self);
    fn take_clicks(&self, takes: bool);
    fn plate(&self, bounds: Bounds<Pixels>);
}

#[derive(Clone, Debug, PartialEq)]
pub enum Label {
    Text(SharedString),
    Glyph(&'static str),
    Keyed(SharedString, SharedString),
}

#[derive(Clone)]
pub struct Button {
    pub label: Label,
    pub name: &'static str,
    pub run: Rc<dyn Fn(Point<Pixels>, &mut App)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Pose {
    scale: f32,
    opacity: f32,
}

impl Pose {
    fn arriving(seconds: f32) -> Self {
        Pose {
            scale: FROM + (1. - FROM) * spring(seconds, RESPONSE, DAMPING).unwrap_or(1.),
            opacity: (seconds / FADE_IN).min(1.),
        }
    }

    fn bumped(self, seconds: f32) -> Self {
        Pose {
            scale: self.scale * bump(seconds).unwrap_or(1.),
            ..self
        }
    }

    fn leaving(self, seconds: f32) -> Self {
        let t = cubic_bezier(0.42, 0., 1., 1., (seconds / LEAVE).min(1.));
        Pose {
            scale: self.scale + (FROM - self.scale) * t,
            opacity: self.opacity * (1. - t),
        }
    }
}

fn bump(seconds: f32) -> Option<f32> {
    let up = if seconds < BUMP_UP {
        cubic_bezier(0., 0., 0.58, 1., seconds.max(0.) / BUMP_UP)
    } else if seconds < BUMP_TIME {
        1. - cubic_bezier(
            0.42,
            0.,
            0.58,
            1.,
            (seconds - BUMP_UP) / (BUMP_TIME - BUMP_UP),
        )
    } else {
        return None;
    };
    Some(1. + (BUMP - 1.) * up)
}

struct Shown {
    text: SharedString,
    icon: Option<&'static str>,
    key: Option<(SharedString, SharedString)>,
    buttons: Vec<Button>,
    hovered: bool,
    shown: Option<Instant>,
    bumped: Option<Instant>,
    leaving: Option<(Instant, Pose)>,
    settled: bool,
    full_screen: bool,
    held: Option<u64>,
    resting: bool,
    _timer: Task<()>,
}

impl Shown {
    fn offers_undo(&self) -> bool {
        let undo_key = crate::shell::keystroke_label("cmd-z");
        self.buttons.iter().any(|button| button.name == UNDO_BUTTON)
            || (self.key.as_ref()).is_some_and(|(key, _)| **key == *undo_key)
    }

    fn pose(&self) -> Pose {
        let arrived = Pose::arriving(self.shown.map_or(0., |shown| shown.elapsed().as_secs_f32()));
        match self.leaving {
            Some((at, from)) => from.leaving(at.elapsed().as_secs_f32()),
            None => match self.bumped {
                Some(at) => arrived.bumped(at.elapsed().as_secs_f32()),
                None => arrived,
            },
        }
    }

    fn moving(&self, cx: &App) -> bool {
        let bumping = self
            .bumped
            .is_some_and(|at| bump(at.elapsed().as_secs_f32()).is_some());
        match (self.shown, self.leaving) {
            (_, Some(_)) | (None, _) => true,
            (Some(shown), None) if crate::motion::still(cx) => {
                shown.elapsed().as_secs_f32() < FADE_IN
            }
            (Some(shown), None) => {
                bumping || spring(shown.elapsed().as_secs_f32(), RESPONSE, DAMPING).is_some()
            }
        }
    }
}

pub struct Toast {
    host: Rc<dyn Host>,
    look: Box<dyn Fn(&App) -> Palette>,
    shown: Option<Shown>,
    takes_clicks: bool,
    plate: Rc<Cell<Option<Bounds<Pixels>>>>,
    resting: Option<(SharedString, Vec<Button>)>,
    hold: Hold,
    focus: FocusHandle,
    _focus_watch: [Subscription; 2],
}

struct AppAway(bool);

impl Global for AppAway {}

struct ToastWindow(WindowHandle<Toast>);

impl Global for ToastWindow {}

pub fn open(
    host: Rc<dyn Host>,
    look: impl Fn(&App) -> Palette + 'static,
    cx: &mut App,
) -> Option<WindowHandle<Toast>> {
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            point(px(0.), px(0.)),
            size(px(WINDOW_HEIGHT), px(WINDOW_HEIGHT)),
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
    let window = cx.open_window(options, |window, cx| {
        cx.new(|cx| {
            let focus = cx.focus_handle();
            let focused = |toast: &mut Toast, window: &mut Window, cx: &mut Context<Toast>| {
                let held = toast.focus.contains_focused(window, cx);
                toast.hold(Reason::Focus, held, cx);
            };
            let _focus_watch = [
                cx.on_focus_in(&focus, window, focused),
                cx.on_focus_out(&focus, window, move |toast, _, window, cx| {
                    focused(toast, window, cx)
                }),
            ];
            Toast {
                host,
                look: Box::new(look),
                shown: None,
                takes_clicks: false,
                plate: Rc::default(),
                resting: None,
                hold: Hold::default(),
                focus,
                _focus_watch,
            }
        })
    });
    match window {
        Ok(window) => {
            cx.set_global(ToastWindow(window));
            Some(window)
        }
        Err(error) => {
            log!("couldn't open the toast's window: {error}");
            None
        }
    }
}

pub fn show(text: &str, key: Option<(&str, &str)>, time: Duration, cx: &mut App) {
    present(
        text,
        None,
        None,
        key,
        Vec::new(),
        Some(time),
        false,
        None,
        cx,
    );
}

pub fn show_with_buttons(text: &str, buttons: Vec<Button>, time: Duration, cx: &mut App) {
    present(text, None, None, None, buttons, Some(time), false, None, cx);
}

pub fn show_logged_as(
    text: &str,
    logged: &str,
    buttons: Vec<Button>,
    time: Duration,
    cx: &mut App,
) {
    present(
        text,
        None,
        Some(logged),
        None,
        buttons,
        Some(time),
        false,
        None,
        cx,
    );
}

pub fn show_held(text: &str, buttons: Vec<Button>, tab: u64, cx: &mut App) {
    present(text, None, None, None, buttons, None, false, Some(tab), cx);
}

pub fn show_until_answered(text: &str, buttons: Vec<Button>, cx: &mut App) {
    present(text, None, None, None, buttons, None, false, None, cx);
}

pub fn show_resting(text: &str, buttons: Vec<Button>, cx: &mut App) {
    present(
        text,
        None,
        None,
        None,
        buttons.clone(),
        None,
        false,
        None,
        cx,
    );
    let Some(window) = cx.try_global::<ToastWindow>().map(|toast| toast.0) else {
        return;
    };
    window
        .update(cx, |toast, _, _| {
            toast.resting = Some((text.to_string().into(), buttons));
            if let Some(shown) = &mut toast.shown {
                shown.resting = true;
            }
        })
        .ok();
}

pub fn hide_resting(cx: &mut App) {
    let Some(window) = cx.try_global::<ToastWindow>().map(|toast| toast.0) else {
        return;
    };
    window
        .update(cx, |toast, _, cx| {
            toast.resting = None;
            if toast.shown.as_ref().is_some_and(|shown| shown.resting) {
                toast.leave(cx);
            }
        })
        .ok();
}

pub fn hide_held(tab: u64, cx: &mut App) {
    let Some(window) = cx.try_global::<ToastWindow>().map(|toast| toast.0) else {
        return;
    };
    window
        .update(cx, |toast, _, cx| {
            if toast
                .shown
                .as_ref()
                .is_some_and(|shown| shown.held == Some(tab))
            {
                toast.leave(cx);
            }
        })
        .ok();
}

pub fn show_copied(text: &str, buttons: Vec<Button>, time: Duration, cx: &mut App) {
    let icon = Some("icons/copy.svg");
    present(text, icon, None, None, buttons, Some(time), false, None, cx);
}

pub fn hide(text: &str, cx: &mut App) {
    let Some(window) = cx.try_global::<ToastWindow>().map(|toast| toast.0) else {
        return;
    };
    window
        .update(cx, |toast, _, cx| {
            if toast.shown.as_ref().is_some_and(|shown| shown.text == text) {
                toast.leave(cx);
            }
        })
        .ok();
}

pub fn show_undo(text: &str, undo: Rc<dyn Fn(&mut App)>, time: Duration, cx: &mut App) {
    let undo = Button {
        label: Label::Keyed("Undo".into(), crate::shell::keystroke_label("cmd-z").into()),
        name: UNDO_BUTTON,
        run: Rc::new(move |_, cx| undo(cx)),
    };
    show_with_buttons(text, vec![undo], time, cx);
}

pub fn showing(text: &str, cx: &App) -> bool {
    let Some(window) = cx.try_global::<ToastWindow>().map(|toast| toast.0) else {
        return false;
    };
    (window.read(cx).ok())
        .and_then(|toast| toast.shown.as_ref())
        .is_some_and(|shown| shown.leaving.is_none() && shown.text == text)
}

#[cfg(test)]
pub(crate) fn press(name: &str, cx: &mut App) -> bool {
    let Some(window) = cx.try_global::<ToastWindow>().map(|toast| toast.0) else {
        return false;
    };
    (window.update(cx, |toast, _, cx| {
        let at = (toast.shown.as_ref())
            .and_then(|shown| shown.buttons.iter().position(|button| button.name == name))?;
        toast.press(at, point(px(0.), px(0.)), cx);
        Some(())
    }))
    .ok()
    .flatten()
    .is_some()
}

pub fn offers_undo(cx: &App) -> bool {
    let Some(window) = cx.try_global::<ToastWindow>().map(|toast| toast.0) else {
        return false;
    };
    (window.read(cx).ok())
        .and_then(|toast| toast.shown.as_ref())
        .is_some_and(|shown| shown.leaving.is_none() && shown.offers_undo())
}

pub fn hide_undo(cx: &mut App) {
    let Some(window) = cx.try_global::<ToastWindow>().map(|toast| toast.0) else {
        return;
    };
    window
        .update(cx, |toast, _, cx| {
            if toast.shown.as_ref().is_some_and(Shown::offers_undo) {
                toast.leave(cx);
            }
        })
        .ok();
}

pub fn app_away(away: bool, cx: &mut App) {
    cx.set_global(AppAway(away));
    let Some(window) = cx.try_global::<ToastWindow>().map(|toast| toast.0) else {
        return;
    };
    (window.update(cx, |toast, _, cx| toast.hold(Reason::AppAway, away, cx))).ok();
}

pub fn show_full_screen(cx: &mut App) {
    present(
        NOTE,
        None,
        None,
        None,
        Vec::new(),
        Some(NOTE_TIME),
        true,
        None,
        cx,
    );
}

pub fn hide_full_screen(cx: &mut App) {
    let Some(window) = cx.try_global::<ToastWindow>().map(|toast| toast.0) else {
        return;
    };
    window
        .update(cx, |toast, _, cx| {
            if toast.shown.as_ref().is_some_and(|shown| shown.full_screen) {
                toast.leave(cx);
            }
        })
        .ok();
}

fn present(
    text: &str,
    icon: Option<&'static str>,
    logged: Option<&str>,
    key: Option<(&str, &str)>,
    buttons: Vec<Button>,
    time: Option<Duration>,
    full_screen: bool,
    held: Option<u64>,
    cx: &mut App,
) {
    crate::lazy_window::ready::<Toast>(cx);
    let Some(window) = cx.try_global::<ToastWindow>().map(|toast| toast.0) else {
        return;
    };
    window
        .update(cx, |toast, _, cx| {
            let words = key.map_or(String::new(), |(key, rest)| format!(" {key} {rest}"));
            let names: Vec<&str> = buttons.iter().map(|button| button.name).collect();
            let names = if names.is_empty() {
                String::new()
            } else {
                format!(" [{}]", names.join(", "))
            };
            let logged = logged.unwrap_or(text);
            log!("browser: toast shown {logged}{words}{names}");
            let shown = toast.shown.take().filter(|shown| shown.leaving.is_none());
            let in_place = shown.as_ref().is_some_and(|shown| shown.shown.is_some());
            let bumped = (in_place && !crate::motion::still(cx)).then(|| {
                log!("browser: toast bumped");
                Instant::now()
            });
            let hovered = shown.as_ref().is_some_and(|shown| shown.hovered);
            let now = cx.background_executor().now();
            let away = cx.try_global::<AppAway>().is_some_and(|away| away.0);
            toast.hold.set(Reason::AppAway, away, now);
            (toast.hold).set(Reason::Pointer, hovered && !buttons.is_empty(), now);
            toast.hold.start(time, now);
            toast.shown = Some(Shown {
                text: text.to_string().into(),
                icon,
                key: key.map(|(key, rest)| (key.to_string().into(), rest.to_string().into())),
                buttons,
                hovered,
                shown: shown.and_then(|shown| shown.shown),
                bumped,
                leaving: None,
                settled: false,
                full_screen,
                held,
                resting: false,
                _timer: Task::ready(()),
            });
            toast.wake_when_due(cx);
            toast.take_clicks(cx);
            toast.host.show();
            cx.notify();
        })
        .ok();
}

impl Toast {
    fn take_clicks(&mut self, _: &mut Context<Self>) {
        let takes = self
            .shown
            .as_ref()
            .is_some_and(|shown| !shown.buttons.is_empty() && shown.leaving.is_none());
        if takes != self.takes_clicks {
            self.takes_clicks = takes;
            self.host.take_clicks(takes);
        }
    }

    fn hold(&mut self, reason: Reason, held: bool, cx: &mut Context<Self>) {
        self.hold.set(reason, held, cx.background_executor().now());
        self.wake_when_due(cx);
    }

    fn wake_when_due(&mut self, cx: &mut Context<Self>) {
        let wake = self.hold.wake();
        let Some(shown) = self.shown.as_mut().filter(|shown| shown.leaving.is_none()) else {
            return;
        };
        shown._timer = match wake {
            Some(wake) => cx.spawn(async move |toast, cx| {
                let executor = cx.background_executor().clone();
                executor
                    .timer(wake.saturating_duration_since(executor.now()))
                    .await;
                toast.update(cx, |toast, cx| toast.leave(cx)).ok();
            }),
            None => Task::ready(()),
        };
    }

    fn hover(&mut self, hovered: bool, cx: &mut Context<Self>) {
        let Some(shown) = self.shown.as_mut().filter(|shown| shown.leaving.is_none()) else {
            return;
        };
        if shown.hovered != hovered {
            log!("browser: toast hovered {hovered}");
        }
        shown.hovered = hovered;
        let held = hovered && !shown.buttons.is_empty();
        self.hold(Reason::Pointer, held, cx);
    }

    fn press(&mut self, index: usize, position: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(button) = self
            .shown
            .as_ref()
            .and_then(|shown| shown.buttons.get(index))
        else {
            return;
        };
        let run = button.run.clone();
        log!("browser: toast button {}", button.name);
        if self.shown.as_ref().is_some_and(|shown| shown.resting) {
            self.resting = None;
        }
        self.leave(cx);
        cx.defer(move |cx| run(position, cx));
    }

    fn leave(&mut self, cx: &mut Context<Self>) {
        let Some(shown) = &mut self.shown else {
            return;
        };
        if shown.leaving.is_some() {
            return;
        }
        shown.leaving = Some((Instant::now(), shown.pose()));
        self.take_clicks(cx);
        let Some(shown) = &mut self.shown else {
            return;
        };
        shown._timer = cx.spawn(async move |toast, cx| {
            cx.background_executor()
                .timer(Duration::from_secs_f32(LEAVE))
                .await;
            toast
                .update(cx, |toast, cx| {
                    toast.shown = None;
                    toast.plate.set(None);
                    toast.host.hide();
                    log!("browser: toast hidden");
                    if let Some((text, buttons)) = toast.resting.clone() {
                        cx.defer(move |cx| show_resting(&text, buttons, cx));
                    }
                    cx.notify();
                })
                .ok();
        });
        cx.notify();
    }
}

impl Render for Toast {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let root = (div().size_full().flex().justify_center().items_end()).track_focus(&self.focus);
        let Some(shown) = &mut self.shown else {
            return root;
        };
        let height = HEIGHT;
        let root = root.pb(px(BOTTOM)).font_family(crate::face::UI);
        let widest = (window.viewport_size().width - px(2. * WINDOW_MARGIN)).max(px(0.));
        if shown.shown.is_none() && window.is_visible() {
            shown.shown = Some(Instant::now());
        }
        let at_rest = !shown.moving(cx);
        if !at_rest {
            window.request_animation_frame();
        } else if !shown.settled {
            shown.settled = true;
            log!("browser: toast settled");
        }
        let pose = shown.pose();
        let palette = (self.look)(cx);
        let a11y = window.is_a11y_active();
        let (ink, quiet) = (palette.ink, palette.on_overlay(QUIET));
        let buttons: Vec<_> = (shown.buttons.iter().enumerate())
            .map(|(index, button)| {
                let chip = div()
                    .id(("toast-button", index))
                    .h_full()
                    .flex()
                    .items_center()
                    .text_color(quiet)
                    .font_weight(FontWeight::NORMAL)
                    .hover(move |style| style.text_color(ink))
                    .when(a11y, |chip| {
                        let name = match &button.label {
                            Label::Text(text) | Label::Keyed(text, _) => text.to_string(),
                            Label::Glyph(_) => {
                                let mut name = button.name.to_owned();
                                name[..1].make_ascii_uppercase();
                                name
                            }
                        };
                        chip.role(Role::Button).aria_label(name)
                    })
                    .on_click(cx.listener(move |toast, event: &ClickEvent, _, cx| {
                        toast.press(index, event.position(), cx)
                    }));
                match &button.label {
                    Label::Text(text) => chip.child(text.clone()),
                    Label::Glyph(path) => {
                        chip.child(svg().path(*path).size(px(CHIP_GLYPH)).text_color(quiet))
                    }
                    Label::Keyed(text, key) => {
                        chip.gap(px(KEY_GAP)).child(text.clone()).child(key.clone())
                    }
                }
            })
            .collect();
        let said = match &shown.key {
            Some((key, rest)) => format!("{} {key} {rest}", shown.text),
            None => shown.text.to_string(),
        };
        let toast = div()
            .id("toast")
            .when(a11y, |toast| {
                toast
                    .role(Role::Status)
                    .aria_label(said.clone())
                    .aria_value(said)
                    .a11y_synthetic_children(|builder| builder.parent_node().set_live(Live::Polite))
            })
            .on_hover(cx.listener(|toast, hovered: &bool, _, cx| toast.hover(*hovered, cx)))
            .h(px(height))
            .flex_none()
            .max_w(widest)
            .pl(px(TEXT_LEFT))
            .pr(px(TEXT_RIGHT))
            .flex()
            .items_center()
            .gap(px(CHIP_GAP))
            .rounded(px(height / 2.))
            .border(px(0.5))
            .border_color(Level::Popover.rim())
            .bg(Float::Toast.fill(palette.tone))
            .shadow(Level::Popover.shadow())
            .opacity(pose.opacity)
            .when(Float::Toast.over_material(), |toast| {
                toast.child(glass::under(
                    height / 2.,
                    pose.opacity,
                    palette.tone == Tone::Light,
                ))
            })
            .text_size(px(TEXT_SIZE))
            .font_weight(FontWeight::MEDIUM)
            .text_color(palette.ink)
            .children(shown.icon.map(|icon| {
                svg()
                    .path(icon)
                    .flex_none()
                    .size(px(ICON))
                    .text_color(palette.ink)
            }))
            .child(div().min_w_0().truncate().child(shown.text.clone()))
            .children(shown.key.clone().map(|(key, rest)| {
                div()
                    .flex()
                    .items_center()
                    .gap(px(CHIP_GAP))
                    .child(
                        div()
                            .h(px(CHIP_HEIGHT))
                            .px(px(CHIP_X))
                            .flex()
                            .items_center()
                            .rounded(px(CHIP_HEIGHT / 2.))
                            .bg(palette.ground_plate(Ground::Chip, CHIP_FILL))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(key),
                    )
                    .child(rest)
            }))
            .children(buttons)
            .child(
                canvas(
                    {
                        let (host, told) = (self.host.clone(), self.plate.clone());
                        move |bounds, window, _| {
                            let bounds = bounds.dilate(px(0.5));
                            if at_rest && told.replace(Some(bounds)) != Some(bounds) {
                                let (x, y) =
                                    (f32::from(bounds.origin.x), f32::from(bounds.origin.y));
                                let (width, height) = (bounds.size.width, bounds.size.height);
                                let window = window.viewport_size();
                                log!(
                                    "browser: toast plate {x:.0} {y:.0} {:.0} {:.0} in {:.0} {:.0}",
                                    f32::from(width),
                                    f32::from(height),
                                    f32::from(window.width),
                                    f32::from(window.height)
                                );
                                host.plate(bounds);
                            }
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .top_0()
                .left_0()
                .size_full(),
            );
        root.child(scaled_from_bottom(toast, pose.scale))
    }
}

#[cfg(test)]
mod tests;
