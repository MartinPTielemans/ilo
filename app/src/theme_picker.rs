mod layout;

use std::{cell::Cell, cell::RefCell, rc::Rc, sync::Arc};

use gpui::{
    App, Bounds, Context, DispatchPhase, Div, Entity, FocusHandle, Focusable, FontWeight, Global,
    Hsla, KeyBinding, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PathBuilder,
    Pixels, Point, RenderImage, SharedString, Stateful, TitlebarOptions, Window,
    WindowBackgroundAppearance, WindowBounds, WindowHandle, WindowKind, WindowOptions,
    accesskit::{Action, Role, Toggled},
    actions, canvas, div, fill, linear_color_stop, linear_gradient, point,
    prelude::*,
    px, rgb, rgba, size,
};
use image::{Frame, RgbaImage};

use crate::dismissal::{By, Close, Why};
use crate::text_input::{Colors, TextInput};
use crate::{
    icon_picker,
    palette::{self, Palette, Tone},
    shell::KEY_CONTEXT,
    theme::{self, Appearance, MAX_COLORS, Theme},
};

#[cfg(test)]
use layout::BARS;
pub use layout::{Bar, Form, PANEL, palette_theme};

actions!(
    theme_picker,
    [
        Dismiss,
        NextStop,
        PreviousStop,
        KeyLeft,
        KeyRight,
        KeyLeftFar,
        KeyRightFar,
        KeyPress
    ]
);

use crate::tokens::shell::{KEYED, KEYED_RING};
use crate::tokens::theme_panel::*;
pub use crate::tokens::theme_picker::SWATCHES;
use crate::tokens::theme_picker::{
    ARROW, ARROW_FOOT_RADIUS, ARROW_TIP_RADIUS, CARD_WIDTH, EDGE_INSET, GAP as FORM_GAP,
    MARGIN as FORM_MARGIN, RADIUS as FORM_RADIUS,
};

pub const WIDTH: f32 = crate::tokens::theme_panel::WIDTH;
pub const FORM_WIDTH: f32 = ARROW + CARD_WIDTH;

pub fn panel() -> Form {
    PANEL.with_glass(crate::transparency::has_glass())
}

pub fn height() -> f32 {
    panel().height()
}
const TIP_SHORT: f32 = ARROW_TIP_RADIUS * (std::f32::consts::SQRT_2 - 1.);
const HINT: &str = "Tap to pick a color for this space";
const RING_GAP: f32 = 1.;
const KEY_STEP: f32 = 0.01;
const KEY_FAR: f32 = 0.1;

pub trait Host {
    fn show(&self, window: u64, left: f32, top: f32, corners: &[(f32, f32, f32)]);
    fn hide(&self);
    fn detent(&self);
}

pub type Changed = Rc<dyn Fn(Theme, bool, &mut App)>;

#[derive(Clone)]
pub struct Also {
    pub transparency: f32,
    pub glassed: Rc<dyn Fn(f32, bool, &mut App)>,
    pub cleared: Rc<dyn Fn(&mut App)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    Appearance(Appearance),
    Palette(usize),
    Handle(usize),
    Pad,
    Point(usize),
    Add,
    Value,
    Bar(Bar),
    Reset,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Drag {
    Handle(usize, f32, f32),
    Bar(Bar),
}

struct Editing {
    space: u64,
    theme: Option<Theme>,
    glass: f32,
    appearance: Appearance,
    changed: Changed,
    also: Option<Also>,
    left: bool,
    open: bool,
    drag: Option<Drag>,
    chosen: usize,
    typing: Option<Entity<TextInput>>,
    keyed: Option<Target>,
    drawn: bool,
    drawn_handles: Option<(usize, Option<Drag>)>,
    palette: Palette,
}

pub struct ThemePicker {
    host: Rc<dyn Host>,
    focus: FocusHandle,
    editing: Option<Editing>,
    form: Form,
    rest: Option<FocusHandle>,
    origin: Rc<Cell<Point<Pixels>>>,
}

struct ThemePickerWindow(WindowHandle<ThemePicker>);

impl Global for ThemePickerWindow {}

pub fn open(host: Rc<dyn Host>, cx: &mut App) -> Option<WindowHandle<ThemePicker>> {
    open_form(host, panel(), cx)
}

fn open_form(host: Rc<dyn Host>, form: Form, cx: &mut App) -> Option<WindowHandle<ThemePicker>> {
    let bounds = Bounds::new(point(px(0.), px(0.)), size(px(WIDTH), px(form.height())));
    open_at_form(host, form, bounds, false, cx)
}

pub fn open_at(
    host: Rc<dyn Host>,
    bounds: Bounds<Pixels>,
    show: bool,
    cx: &mut App,
) -> Option<WindowHandle<ThemePicker>> {
    open_at_form(host, panel(), bounds, show, cx)
}

fn open_at_form(
    host: Rc<dyn Host>,
    form: Form,
    bounds: Bounds<Pixels>,
    show: bool,
    cx: &mut App,
) -> Option<WindowHandle<ThemePicker>> {
    bind_keys(cx);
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
        cx.new(|cx| ThemePicker {
            host,
            focus: cx.focus_handle(),
            editing: None,
            form,
            rest: None,
            origin: Rc::default(),
        })
    });
    match window {
        Ok(window) => {
            cx.set_global(ThemePickerWindow(window));
            Some(window)
        }
        Err(error) => {
            log!("couldn't open the theme picker's window: {error}");
            None
        }
    }
}

fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("escape", Dismiss, Some("ThemePicker")),
        KeyBinding::new("tab", NextStop, Some("ThemePicker")),
        KeyBinding::new("shift-tab", PreviousStop, Some("ThemePicker")),
        KeyBinding::new("left", KeyLeft, Some("ThemePicker")),
        KeyBinding::new("right", KeyRight, Some("ThemePicker")),
        KeyBinding::new("shift-left", KeyLeftFar, Some("ThemePicker")),
        KeyBinding::new("shift-right", KeyRightFar, Some("ThemePicker")),
        KeyBinding::new("space", KeyPress, Some("ThemePicker")),
        KeyBinding::new("enter", KeyPress, Some("ThemePicker")),
    ]);
}

#[allow(clippy::too_many_arguments)]
pub fn inline(
    host: Rc<dyn Host>,
    form: Form,
    tone: Tone,
    space: u64,
    theme: Option<Theme>,
    also: Also,
    changed: Changed,
    rest: FocusHandle,
    cx: &mut App,
) -> Entity<ThemePicker> {
    bind_keys(cx);
    cx.new(|cx| ThemePicker {
        host,
        focus: cx.focus_handle(),
        editing: Some(Editing {
            space,
            theme,
            glass: also.transparency.clamp(0., 1.),
            appearance: theme.map_or(Appearance::default(), |theme| theme.appearance),
            changed,
            also: Some(also),
            left: false,
            open: true,
            drag: None,
            chosen: 0,
            typing: None,
            keyed: None,
            drawn: false,
            drawn_handles: None,
            palette: Palette::of(theme.as_ref(), tone),
        }),
        form,
        rest: Some(rest),
        origin: Rc::default(),
    })
}

fn pad_ink(palette: &Palette, theme: Option<&Theme>, inline: bool) -> Hsla {
    match inline {
        true => {
            let dark = Palette::of(theme, Tone::Dark);
            dark.on_overlay(dark.secondary())
        }
        false => palette.on_overlay(palette.secondary()),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum At {
    Row(Point<f32>),
    Edge(f32),
    Beside { edge: f32, top: f32 },
}

pub fn corners(left: bool) -> Vec<(f32, f32, f32)> {
    corners_for(&panel(), left)
}

fn corners_for(form: &Form, left: bool) -> Vec<(f32, f32, f32)> {
    let height = form.height();
    let corners = [
        (0., 0., RADIUS),
        (WIDTH, 0., RADIUS),
        (WIDTH, height, RADIUS),
        (0., height, RADIUS),
    ];
    let mut corners = corners.to_vec();
    if left {
        for corner in &mut corners {
            corner.0 = WIDTH - corner.0;
        }
        corners[1..].reverse();
    }
    corners
}

pub fn corners_of(arrow_y: Option<f32>, left: bool, height: f32) -> Vec<(f32, f32, f32)> {
    let card = [
        (ARROW, 0., FORM_RADIUS),
        (FORM_WIDTH, 0., FORM_RADIUS),
        (FORM_WIDTH, height, FORM_RADIUS),
        (ARROW, height, FORM_RADIUS),
    ];
    let mut corners = match arrow_y {
        None => card.to_vec(),
        Some(arrow_y) => {
            let mut corners = vec![
                (0., arrow_y, ARROW_TIP_RADIUS),
                (ARROW, arrow_y - ARROW, ARROW_FOOT_RADIUS),
            ];
            corners.extend(card);
            corners.push((ARROW, arrow_y + ARROW, ARROW_FOOT_RADIUS));
            corners
        }
    };
    if left {
        for corner in &mut corners {
            corner.0 = FORM_WIDTH - corner.0;
        }
        corners[1..].reverse();
    }
    corners
}

pub fn card_x(left: bool) -> f32 {
    if left { 0. } else { ARROW }
}

pub fn placed(at: At, left: bool, height: f32) -> (f32, f32, Option<f32>) {
    placed_for(&panel(), at, left, height)
}

fn placed_for(form: &Form, at: At, left: bool, height: f32) -> (f32, f32, Option<f32>) {
    let (x, top) = match at {
        At::Beside { edge, top } => (edge, top),
        At::Edge(edge) => (edge, MARGIN),
        At::Row(anchor) => (anchor.x, anchor.y - PADDING - HEAD / 2.),
    };
    let top = top.min(height - MARGIN - form.height()).max(MARGIN);
    let x = if left { x - BESIDE - WIDTH } else { x + BESIDE };
    (x, top, None)
}

pub fn placed_of(at: At, left: bool, height: f32, card: f32) -> (f32, f32, Option<f32>) {
    let anchor = match at {
        At::Edge(x) | At::Beside { edge: x, .. } if left => {
            return (x - EDGE_INSET - CARD_WIDTH, EDGE_INSET, None);
        }
        At::Edge(x) | At::Beside { edge: x, .. } => {
            return (x + EDGE_INSET - ARROW, EDGE_INSET, None);
        }
        At::Row(anchor) => anchor,
    };
    let top = (anchor.y - card / 2.)
        .min(height - FORM_MARGIN - card)
        .max(FORM_MARGIN);
    let reach = FORM_RADIUS + ARROW + ARROW_FOOT_RADIUS;
    let arrow_y = (anchor.y - top).clamp(reach, card - reach);
    let x = if left {
        anchor.x - FORM_GAP + TIP_SHORT - FORM_WIDTH
    } else {
        anchor.x + FORM_GAP - TIP_SHORT
    };
    (x, top, Some(arrow_y))
}

pub fn show(
    over: u64,
    space: u64,
    theme: Option<Theme>,
    at: At,
    left: bool,
    height: f32,
    changed: Changed,
    cx: &mut App,
) {
    crate::lazy_window::ready::<ThemePicker>(cx);
    let Some(window) = cx.try_global::<ThemePickerWindow>().map(|picker| picker.0) else {
        return;
    };
    window
        .update(cx, |picker, window, cx| {
            log!("browser: theme picker for {space}");
            let (x, top, _) = placed_for(&picker.form, at, left, height);
            picker.editing = Some(Editing {
                space,
                theme,
                left,
                glass: crate::space_transparency::START,
                appearance: theme.map_or(Appearance::default(), |theme| theme.appearance),
                changed,
                also: None,
                open: true,
                drag: None,
                chosen: 0,
                typing: None,
                keyed: None,
                drawn: false,
                drawn_handles: None,
                palette: Palette::of(theme.as_ref(), Tone::Dark),
            });
            window.focus(&picker.focus, cx);
            picker
                .host
                .show(over, x, top, &corners_for(&picker.form, left));
            cx.notify();
        })
        .ok();
}

pub fn also(also: Also, cx: &mut App) {
    if let Some(window) = cx.try_global::<ThemePickerWindow>().map(|picker| picker.0) {
        window
            .update(cx, |picker, _, cx| {
                if let Some(editing) = picker.editing.as_mut().filter(|editing| editing.open) {
                    editing.glass = also.transparency.clamp(0., 1.);
                    editing.also = Some(also);
                    cx.notify();
                }
            })
            .ok();
    }
}

pub fn dismissed(cx: &mut App) {
    if let Some(window) = cx.try_global::<ThemePickerWindow>().map(|picker| picker.0) {
        let close = Close::left(cx.active_window().is_none());
        window
            .update(cx, |picker, window, cx| picker.close(close, window, cx))
            .ok();
    }
}

pub fn leave(cx: &mut App) {
    if let Some(window) = cx.try_global::<ThemePickerWindow>().map(|picker| picker.0) {
        window
            .update(cx, |picker, window, cx| {
                picker.close(Close::new(Why::FocusLeft, By::Code), window, cx)
            })
            .ok();
    }
}

pub fn is_open(cx: &App) -> bool {
    open_for(cx).is_some()
}

pub fn open_for(cx: &App) -> Option<u64> {
    let picker = cx.try_global::<ThemePickerWindow>()?.0.read(cx).ok()?;
    picker
        .editing
        .as_ref()
        .filter(|editing| editing.open)
        .map(|editing| editing.space)
}

#[cfg(test)]
pub(crate) fn type_value_for_test(text: &str, cx: &mut gpui::TestAppContext) {
    let window = cx.update(|cx| cx.global::<ThemePickerWindow>().0);
    let mut cx = gpui::VisualTestContext::from_window(window.into(), cx);
    (window.update(&mut cx.cx, |picker, window, cx| {
        window.activate_window();
        picker.type_value(window, cx)
    }))
    .unwrap();
    cx.run_until_parked();
    cx.simulate_input(text);
    cx.run_until_parked();
}

pub fn entity(cx: &App) -> Option<Entity<ThemePicker>> {
    cx.try_global::<ThemePickerWindow>()?.0.entity(cx).ok()
}

pub fn target(x: f32, y: f32, theme: Option<&Theme>) -> Option<Target> {
    target_in(&PANEL, x, y, theme)
}

pub fn target_in(form: &Form, x: f32, y: f32, theme: Option<&Theme>) -> Option<Target> {
    let within = |left: f32, top: f32, width: f32, height: f32| {
        (left..=left + width).contains(&x) && (top..=top + height).contains(&y)
    };
    for (index, &appearance) in Appearance::ALL.iter().enumerate() {
        let (left, top) = form.segment(index);
        if within(left, top, SEGMENT_WIDTH, SEGMENT_HEIGHT) {
            return Some(Target::Appearance(appearance));
        }
    }
    for index in 0..layout::palette_count() {
        let (dx, dy) = form.disc(index);
        if (x - dx).hypot(y - dy) <= SLOT / 2. {
            return Some(Target::Palette(index));
        }
    }
    let count = theme.map_or(0, |theme| theme.count);
    let (chip_left, chip_top, chip_width) = form.chip(count);
    if theme.is_some() && within(chip_left, chip_top, chip_width, CHIP_HEIGHT) {
        let nearest = (0..=count.min(MAX_COLORS - 1))
            .filter(|&index| index < count || count < MAX_COLORS)
            .min_by(|&a, &b| {
                let (ax, _) = form.chip_item(count, a);
                let (bx, _) = form.chip_item(count, b);
                (x - ax).abs().total_cmp(&(x - bx).abs())
            });
        return nearest.map(|index| match index < count {
            true => Target::Point(index),
            false => Target::Add,
        });
    }
    let (field_left, field_top) = form.value_field();
    if theme.is_some() && within(field_left, field_top, FIELD_WIDTH, CHIP_HEIGHT) {
        return Some(Target::Value);
    }
    let (pad_left, pad_top) = form.pad();
    if within(pad_left, pad_top, form.inner(), form.pad_height) {
        if let Some(theme) = theme {
            let mut order: Vec<usize> = (1..theme.count).collect();
            order.insert(0, 0);
            for index in order {
                let (hx, hy) = form.handle(theme, index);
                if (x - hx).hypot(y - hy) <= handle_size(index) / 2. {
                    return Some(Target::Handle(index));
                }
            }
        }
        return Some(Target::Pad);
    }
    let (track_left, length) = form.track();
    for &bar in form.bars() {
        let Some(middle) = form.track_y(bar) else {
            continue;
        };
        if (track_left..=track_left + length).contains(&x) && (y - middle).abs() <= THUMB / 2. {
            return Some(Target::Bar(bar));
        }
    }
    let note = form.note_top();
    if form.note && within(WIDTH - form.padding - RESET_WIDTH, note, RESET_WIDTH, LABEL) {
        return Some(Target::Reset);
    }
    None
}

fn handle_size(index: usize) -> f32 {
    if index == 0 { MAIN_HANDLE } else { HANDLE }
}

pub(crate) fn swatch_name(color: u32) -> &'static str {
    let [r, g, b] = [16, 8, 0].map(|shift| ((color >> shift) & 0xff) as f32 / 255.);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let chroma = max - min;
    let hue = match () {
        _ if chroma == 0. => 0.,
        _ if max == r => 60. * ((g - b) / chroma).rem_euclid(6.),
        _ if max == g => 60. * ((b - r) / chroma + 2.),
        _ => 60. * ((r - g) / chroma + 4.),
    };
    let lightness = (max + min) / 2.;
    if chroma < 0.14 {
        return match () {
            _ if lightness > 0.85 => "White",
            _ if lightness < 0.15 => "Black",
            _ if chroma > 0.05 && (200. ..260.).contains(&hue) => "Slate",
            _ => "Gray",
        };
    }
    match hue {
        hue if !(15. ..345.).contains(&hue) => "Red",
        hue if hue < 45. => "Orange",
        hue if hue < 70. => "Yellow",
        hue if hue < 170. => "Green",
        hue if hue < 200. => "Teal",
        hue if hue < 260. => "Blue",
        hue if hue < 320. => "Purple",
        _ => "Pink",
    }
}

fn slider(
    element: Stateful<Div>,
    name: &'static str,
    value: Option<f32>,
    step: impl Fn(f32, &mut App) + 'static,
) -> Stateful<Div> {
    let step = Rc::new(step);
    let down = step.clone();
    element
        .role(Role::Slider)
        .aria_label(name)
        .aria_min_numeric_value(0.)
        .aria_max_numeric_value(100.)
        .aria_numeric_value_step(1.)
        .when_some(value, |slider, value| {
            slider.aria_numeric_value((value * 100.).round() as f64)
        })
        .when(value.is_none(), |slider| {
            slider.a11y_synthetic_children(|builder| builder.parent_node().set_disabled())
        })
        .on_a11y_action(Action::Increment, move |_, _, cx| step(KEY_STEP, cx))
        .on_a11y_action(Action::Decrement, move |_, _, cx| down(-KEY_STEP, cx))
}

fn bar_value(bar: Bar, theme: Option<&Theme>, glass: f32) -> Option<f32> {
    match bar {
        Bar::Intensity => theme.map(|theme| theme.intensity),
        Bar::Transparency => Some(glass),
        Bar::Grain => theme.map(|theme| theme.grain),
    }
}

fn reading(bar: Bar, value: f32) -> String {
    match bar {
        Bar::Grain if value <= 0. => "Off".into(),
        _ => percent(value),
    }
}

fn percent(value: f32) -> String {
    format!("{}%", (value * 100.).round() as i32)
}

fn key_stops(form: &Form, theme: Option<&Theme>) -> Vec<Vec<Target>> {
    let appearances = Appearance::ALL.iter().map(|&each| Target::Appearance(each));
    let palettes = (0..layout::palette_count()).map(Target::Palette).collect();
    let mut stops = vec![appearances.collect(), palettes];
    if let Some(theme) = theme {
        let mut points: Vec<Target> = (0..theme.count).map(Target::Point).collect();
        if theme.count < MAX_COLORS {
            points.push(Target::Add);
        }
        stops.push(points);
        stops.push(vec![Target::Value]);
    }
    for &bar in form.bars() {
        if bar_value(bar, theme, 0.).is_some() {
            stops.push(vec![Target::Bar(bar)]);
        }
    }
    if form.glass || theme.is_some() {
        stops.push(vec![Target::Reset]);
    }
    stops
}

fn key_entry(stop: &[Target], theme: Option<&Theme>, chosen: usize, look: Appearance) -> Target {
    let palette = layout::palette_of(theme);
    let answers = |target: &&Target| match target {
        Target::Appearance(appearance) => *appearance == look,
        Target::Palette(index) => palette.is_none_or(|palette| palette == *index),
        Target::Point(index) => *index == chosen,
        _ => true,
    };
    *stop.iter().find(answers).unwrap_or(&stop[0])
}

fn with_color(theme: &Theme, index: usize, color: u32) -> Theme {
    let made = Theme::of_color(color);
    if index == 0 {
        return Theme {
            x: made.x,
            y: made.y,
            saturation: made.saturation,
            ..*theme
        };
    }
    theme.moved(index, made.x, made.y)
}

impl ThemePicker {
    fn close(&mut self, close: Close, window: &mut Window, cx: &mut Context<Self>) {
        self.commit_value(window, cx);
        self.release(cx);
        let Some(editing) = self.editing.as_mut().filter(|editing| editing.open) else {
            return;
        };
        editing.open = false;
        editing.drag = None;
        cx.notify();
        if !matches!(close.why, Why::PressOutside | Why::WindowLeft) {
            log!("browser: theme picker dismissed");
            self.host.hide();
        }
    }

    fn dismiss(&mut self, _: &Dismiss, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(editing) = self.editing.as_mut()
            && editing.typing.take().is_some()
        {
            self.give_back(window, cx);
            cx.notify();
            return;
        }
        if self.rest.is_some() {
            return cx.propagate();
        }
        self.close(Close::new(Why::Escape, By::Keyboard), window, cx);
    }

    fn changed(&mut self, done: bool, cx: &mut Context<Self>) {
        let Some(editing) = &self.editing else {
            return;
        };
        if let Some(theme) = editing.theme {
            if done && self.rest.is_none() {
                log!(
                    "browser: theme picker set {} {}",
                    editing.space,
                    theme.to_text()
                );
            }
            (editing.changed.clone())(theme, done, cx);
        }
        cx.notify();
    }

    fn glassed(&mut self, done: bool, cx: &mut Context<Self>) {
        let Some(editing) = &self.editing else {
            return;
        };
        if done && self.rest.is_none() {
            log!(
                "browser: theme picker glass {} {:.3}",
                editing.space,
                editing.glass
            );
        }
        if let Some(also) = &editing.also {
            (also.glassed.clone())(editing.glass, done, cx);
        }
        cx.notify();
    }

    fn cleared(&mut self, cx: &mut Context<Self>) {
        let Some(editing) = self.editing.as_mut() else {
            return;
        };
        editing.theme = None;
        editing.chosen = 0;
        if self.rest.is_none() {
            log!("browser: theme picker cleared {}", editing.space);
        }
        if let Some(also) = &editing.also {
            (also.cleared.clone())(cx);
        }
        cx.notify();
    }

    fn set_bar(&mut self, bar: Bar, value: f32, done: bool, cx: &mut Context<Self>) {
        let Some(editing) = self.editing.as_mut().filter(|editing| editing.open) else {
            return;
        };
        let value = value.clamp(0., 1.);
        match bar {
            Bar::Intensity => {
                let Some(theme) = editing.theme else {
                    return;
                };
                if theme.intensity == value && !done {
                    return;
                }
                editing.theme = Some(Theme {
                    intensity: value,
                    ..theme
                });
                self.changed(done, cx);
            }
            Bar::Transparency => {
                if !self.form.glass || (editing.glass == value && !done) {
                    return;
                }
                editing.glass = value;
                self.glassed(done, cx);
            }
            Bar::Grain => {
                let Some(theme) = editing.theme else {
                    return;
                };
                if theme.grain == value && !done {
                    return;
                }
                editing.theme = Some(Theme {
                    grain: value,
                    ..theme
                });
                self.changed(done, cx);
            }
        }
    }

    fn step(&mut self, bar: Bar, by: f32, cx: &mut Context<Self>) {
        let Some(editing) = self.editing.as_ref().filter(|editing| editing.open) else {
            return;
        };
        let Some(before) = bar_value(bar, editing.theme.as_ref(), editing.glass) else {
            return;
        };
        let value = (((before + by) / KEY_STEP).round() * KEY_STEP).clamp(0., 1.);
        if value != before {
            self.set_bar(bar, value, true, cx);
        }
    }

    fn press(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let (x, y) = self.local(event.position);
        let form = self.form;
        let Some(editing) = self.editing.as_ref().filter(|editing| editing.open) else {
            return;
        };
        let theme = editing.theme;
        let target = target_in(&form, x, y, theme.as_ref());
        if target != Some(Target::Value) {
            self.commit_value(window, cx);
        }
        let Some(editing) = self.editing.as_mut() else {
            return;
        };
        editing.keyed = None;
        let Some(target) = target else {
            cx.notify();
            return;
        };
        match (target, editing.theme) {
            (
                Target::Appearance(_)
                | Target::Palette(_)
                | Target::Point(_)
                | Target::Add
                | Target::Reset,
                _,
            ) => {
                self.pick(target, window, cx);
            }
            (Target::Value, Some(_)) => self.type_value(window, cx),
            (Target::Bar(bar), theme) => {
                if bar_value(bar, theme.as_ref(), editing.glass).is_some() {
                    editing.drag = Some(Drag::Bar(bar));
                    self.set_bar(bar, form.value_at(x), false, cx);
                }
            }
            (Target::Handle(index), Some(theme)) => {
                let (hx, hy) = form.handle(&theme, index);
                editing.drag = Some(Drag::Handle(index, x - hx, y - hy));
                editing.chosen = index;
            }
            (Target::Pad, None) => {
                let (across, down) = form.on_pad(x, y);
                let (fx, fy) = layout::field_point(across, down);
                let appearance = editing.appearance;
                editing.theme = Some(Theme {
                    appearance,
                    ..Theme::at(fx, fy)
                });
                editing.drag = Some(Drag::Handle(0, 0., 0.));
                editing.chosen = 0;
                self.changed(false, cx);
            }
            _ => {}
        }
        cx.notify();
    }

    fn pick(&mut self, target: Target, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(editing) = self.editing.as_mut().filter(|editing| editing.open) else {
            return false;
        };
        match (target, editing.theme) {
            (Target::Appearance(appearance), theme) => {
                editing.appearance = appearance;
                editing.theme = theme.map(|theme| Theme {
                    appearance,
                    ..theme
                });
                self.changed(true, cx);
            }
            (Target::Palette(index), _) => return self.palette(index, cx),
            (Target::Point(index), Some(theme)) if index < theme.count => {
                editing.chosen = index;
                cx.notify();
            }
            (Target::Add, Some(theme)) if theme.count < MAX_COLORS => {
                editing.theme = Some(theme.with_count(theme.count + 1));
                editing.chosen = theme.count;
                self.changed(true, cx);
            }
            (Target::Value, Some(_)) => self.type_value(window, cx),
            (Target::Reset, _) => {
                if !self.form.glass && editing.theme.is_none() {
                    return false;
                }
                if editing.theme.is_some() {
                    self.cleared(cx);
                }
                if self.form.glass {
                    if let Some(editing) = self.editing.as_mut() {
                        editing.glass = crate::space_transparency::START;
                    }
                    self.glassed(true, cx);
                }
            }
            _ => return false,
        }
        true
    }

    pub fn palette(&mut self, index: usize, cx: &mut Context<Self>) -> bool {
        let Some(editing) = self.editing.as_mut().filter(|editing| editing.open) else {
            return false;
        };
        if index == 0 {
            self.cleared(cx);
            return true;
        }
        let theme = editing.theme;
        let Some(made) = layout::palette_theme(index, theme.as_ref()) else {
            return false;
        };
        let appearance = theme.map_or(editing.appearance, |theme| theme.appearance);
        editing.theme = Some(Theme { appearance, ..made });
        editing.chosen = 0;
        self.changed(true, cx);
        true
    }

    pub fn palette_by(&mut self, by: isize, cx: &mut Context<Self>) {
        let Some(editing) = self.editing.as_ref().filter(|editing| editing.open) else {
            return;
        };
        let last = layout::palette_count() - 1;
        let next = match layout::palette_of(editing.theme.as_ref()) {
            Some(at) => at.saturating_add_signed(by).min(last),
            None if by > 0 => 1,
            None => last,
        };
        if layout::palette_of(editing.theme.as_ref()) != Some(next) {
            self.palette(next, cx);
        }
    }

    fn give_back(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(self.rest.as_ref().unwrap_or(&self.focus), cx);
    }

    fn local(&self, position: Point<Pixels>) -> (f32, f32) {
        let at = position - self.origin.get();
        (f32::from(at.x), f32::from(at.y))
    }

    fn type_value(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editing) = self.editing.as_mut().filter(|editing| editing.open) else {
            return;
        };
        if editing.typing.is_some() {
            return;
        }
        let Some(theme) = editing.theme else {
            return;
        };
        let shown = theme.colors().get(editing.chosen).copied().unwrap_or(0);
        let palette = editing.palette;
        let input = cx.new(|cx| {
            TextInput::new("Color value", cx)
                .follows(move |_: &App| Colors::placeholder(palette.on_overlay(palette.tertiary())))
                .spoken("Color value")
        });
        input.update(cx, |input, cx| {
            input.reset(layout::color_text(shown).into(), window, cx)
        });
        window.focus(&input.focus_handle(cx), cx);
        window.prevent_default();
        editing.typing = Some(input);
        cx.notify();
    }

    fn commit_value(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editing) = self.editing.as_mut() else {
            return;
        };
        let Some(input) = editing.typing.take() else {
            return;
        };
        let typed = input.read(cx);
        let typed = if typed.composing() {
            typed.text().to_owned()
        } else {
            typed.committed()
        };
        let (color, theme) = (layout::typed_color(&typed), editing.theme);
        self.give_back(window, cx);
        let Some(editing) = self.editing.as_mut() else {
            return;
        };
        let (Some(color), Some(theme)) = (color, theme) else {
            log!("browser: theme picker value refused");
            cx.notify();
            return;
        };
        editing.theme = Some(with_color(&theme, editing.chosen, color));
        self.changed(true, cx);
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let typing = self
            .editing
            .as_ref()
            .and_then(|editing| editing.typing.clone());
        let Some(typing) = typing else {
            return false;
        };
        if crate::dismissal::submits([&typing], cx) {
            self.commit_value(window, cx);
        }
        true
    }

    fn key_stop(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.commit_value(window, cx);
        let form = self.form;
        let Some(editing) = self.editing.as_mut().filter(|editing| editing.open) else {
            return;
        };
        let stops = key_stops(&form, editing.theme.as_ref());
        let at = editing
            .keyed
            .and_then(|keyed| stops.iter().position(|stop| stop.contains(&keyed)));
        let next = match (at, forward) {
            (None, true) => 0,
            (None, false) => stops.len() - 1,
            (Some(at), true) => (at + 1) % stops.len(),
            (Some(at), false) => (at + stops.len() - 1) % stops.len(),
        };
        let look = editing
            .theme
            .map_or(editing.appearance, |theme| theme.appearance);
        let keyed = key_entry(&stops[next], editing.theme.as_ref(), editing.chosen, look);
        editing.keyed = Some(keyed);
        cx.notify();
    }

    fn key_along(&mut self, right: bool, by: f32, cx: &mut Context<Self>) {
        let form = self.form;
        let Some(editing) = self.editing.as_mut().filter(|editing| editing.open) else {
            return;
        };
        let Some(keyed) = editing.keyed else {
            return;
        };
        if let Target::Bar(bar) = keyed {
            self.step(bar, if right { by } else { -by }, cx);
            return;
        }
        let stops = key_stops(&form, editing.theme.as_ref());
        let Some(stop) = stops.iter().find(|stop| stop.contains(&keyed)) else {
            return;
        };
        let at = stop.iter().position(|target| *target == keyed).unwrap_or(0);
        let next = if right {
            (at + 1).min(stop.len() - 1)
        } else {
            at.saturating_sub(1)
        };
        editing.keyed = Some(stop[next]);
        cx.notify();
    }

    fn key_press(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.submit(window, cx) {
            return;
        }
        let open = self.editing.as_ref().filter(|editing| editing.open);
        if let Some(keyed) = open.and_then(|editing| editing.keyed) {
            self.pick(keyed, window, cx);
        }
    }

    fn drag(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        let (x, y) = self.local(position);
        let form = self.form;
        let Some(editing) = self.editing.as_mut() else {
            return;
        };
        let Some(drag) = editing.drag else {
            return;
        };
        match drag {
            Drag::Bar(bar) => {
                let before = bar_value(bar, editing.theme.as_ref(), editing.glass);
                let value = form.value_at(x);
                let at_end = |value: f32| value <= 0. || value >= 1.;
                if before.is_some_and(|before| before != value && !at_end(before)) && at_end(value)
                {
                    self.host.detent();
                }
                self.set_bar(bar, value, false, cx);
            }
            Drag::Handle(index, grab_x, grab_y) => {
                let Some(theme) = editing.theme else {
                    return;
                };
                let (across, down) = form.on_pad(x - grab_x, y - grab_y);
                let (fx, fy) = layout::field_point(across, down);
                let moved = theme.moved(index, fx, fy);
                if moved != theme {
                    editing.theme = Some(moved);
                    self.changed(false, cx);
                }
            }
        }
    }

    fn release(&mut self, cx: &mut Context<Self>) {
        let Some(editing) = self.editing.as_mut() else {
            return;
        };
        match editing.drag.take() {
            Some(Drag::Bar(Bar::Transparency)) => self.glassed(true, cx),
            Some(_) => self.changed(true, cx),
            None => {}
        }
    }

    pub fn editing(&self) -> Option<(u64, Option<Theme>)> {
        let editing = self.editing.as_ref().filter(|editing| editing.open)?;
        Some((editing.space, editing.theme))
    }

    pub fn palette_shown(&self) -> Option<usize> {
        let editing = self.editing.as_ref().filter(|editing| editing.open)?;
        layout::palette_of(editing.theme.as_ref())
    }

    pub fn retone(&mut self, tone: Tone, cx: &mut Context<Self>) {
        if let Some(editing) = self.editing.as_mut() {
            editing.palette = Palette::of(editing.theme.as_ref(), tone);
            cx.notify();
        }
    }

    pub fn glass(&self) -> Option<f32> {
        let editing = self.editing.as_ref().filter(|editing| editing.open)?;
        Some(editing.glass)
    }
}

impl Editing {
    fn log_handles(&mut self) {
        let held = self.drag.map(|drag| match drag {
            Drag::Handle(index, ..) => Drag::Handle(index, 0., 0.),
            bar => bar,
        });
        let count = self.theme.map_or(0, |theme| theme.count);
        let handles = (self.open && self.drawn).then_some((count, held));
        if handles.is_none() || handles == self.drawn_handles {
            return;
        }
        self.drawn_handles = handles;
        if let Some((count, held)) = handles {
            match held {
                Some(Drag::Handle(index, ..)) => {
                    log!("browser: theme picker handles {count} drawn, {index} held")
                }
                Some(Drag::Bar(bar)) => {
                    let name = bar.name().to_lowercase();
                    log!("browser: theme picker handles {count} drawn, {name} held")
                }
                None => log!("browser: theme picker handles {count} drawn"),
            }
        }
    }
}

thread_local! {
    static DOTS: RefCell<Vec<(Form, Arc<RenderImage>)>> = const { RefCell::new(Vec::new()) };
}

fn dots_image(form: Form) -> Arc<RenderImage> {
    DOTS.with(|dots| {
        if let Some((_, image)) = dots.borrow().iter().find(|(each, _)| *each == form) {
            return image.clone();
        }
        let image = {
            let (width, height) = (
                (form.inner() * 2.) as usize,
                (form.pad_height * 2.) as usize,
            );
            let mut data = vec![0u8; width * height * 4];
            let [dot_left, dot_top, reach_across, reach_down] = form.dots;
            let (across, down) = (
                (reach_across / DOT_PITCH).round() as usize + 1,
                (reach_down / DOT_PITCH).round() as usize + 1,
            );
            let radius = DOT_SIZE;
            for row in 0..down {
                for column in 0..across {
                    let (u, v) = (
                        column as f32 / (across - 1) as f32,
                        row as f32 / (down - 1) as f32,
                    );
                    let (fx, fy) = layout::field_point(u, v);
                    let color = theme::color_at(fx, fy, 1.);
                    let [r, g, b] = [16, 8, 0].map(|shift| ((color >> shift) & 0xff) as u8);
                    let (cx, cy) = (
                        (dot_left + column as f32 * DOT_PITCH) * 2.,
                        (dot_top + row as f32 * DOT_PITCH) * 2.,
                    );
                    let reach = radius.ceil() as i32 + 1;
                    for dy in -reach..=reach {
                        for dx in -reach..=reach {
                            let (x, y) = (cx as i32 + dx, cy as i32 + dy);
                            if x < 0 || y < 0 || x as usize >= width || y as usize >= height {
                                continue;
                            }
                            let distance = ((x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy)
                                - radius)
                                .clamp(-0.5, 0.5);
                            let cover = 0.5 - distance;
                            if cover <= 0. {
                                continue;
                            }
                            let at = (y as usize * width + x as usize) * 4;
                            let alpha = (DOT_ALPHA * cover * 255.).round() as u8;
                            data[at..at + 4].copy_from_slice(&[r, g, b, alpha]);
                        }
                    }
                }
            }
            let image = RgbaImage::from_raw(width as u32, height as u32, data).expect("sized");
            Arc::new(RenderImage::new(vec![Frame::new(image)]))
        };
        dots.borrow_mut().push((form, image.clone()));
        image
    })
}

fn drop_shadow(color: u32, y: f32, blur: f32) -> Vec<gpui::BoxShadow> {
    vec![gpui::BoxShadow {
        color: rgba(color).into(),
        offset: point(px(0.), px(y)),
        blur_radius: px(blur / 2.),
        spread_radius: px(0.),
        inset: false,
    }]
}

fn at_alpha(color: u32, alpha: f32) -> Hsla {
    Hsla::from(rgb(color)).opacity(alpha)
}

impl Focusable for ThemePicker {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for ThemePicker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let root = div()
            .key_context(KEY_CONTEXT)
            .size_full()
            .font_family(crate::face::UI);
        let entity = cx.weak_entity();
        let origin = self.origin.clone();
        let listener = canvas(
            move |bounds, _, _| origin.set(bounds.origin),
            move |_, _, window, _| {
                let moved = entity.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture {
                        moved
                            .update(cx, |picker, cx| picker.drag(event.position, cx))
                            .ok();
                    }
                });
                let released = entity.clone();
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                        released.update(cx, |picker, cx| picker.release(cx)).ok();
                    }
                });
            },
        )
        .absolute()
        .size_0();
        let a11y = window.is_a11y_active();
        let picker = div()
            .id("theme-picker")
            .when(a11y && self.rest.is_none(), |picker| {
                picker.role(Role::Dialog).aria_label("Space Theme")
            })
            .key_context("ThemePicker")
            .track_focus(&self.focus)
            .on_action(cx.listener(Self::dismiss))
            .on_action(
                cx.listener(|picker, _: &NextStop, window, cx| picker.key_stop(true, window, cx)),
            )
            .on_action(cx.listener(|picker, _: &PreviousStop, window, cx| {
                picker.key_stop(false, window, cx)
            }))
            .on_action(
                cx.listener(|picker, _: &KeyLeft, _, cx| picker.key_along(false, KEY_STEP, cx)),
            )
            .on_action(
                cx.listener(|picker, _: &KeyRight, _, cx| picker.key_along(true, KEY_STEP, cx)),
            )
            .on_action(
                cx.listener(|picker, _: &KeyLeftFar, _, cx| picker.key_along(false, KEY_FAR, cx)),
            )
            .on_action(
                cx.listener(|picker, _: &KeyRightFar, _, cx| picker.key_along(true, KEY_FAR, cx)),
            )
            .on_action(cx.listener(|picker, _: &KeyPress, window, cx| picker.key_press(window, cx)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|picker, event: &MouseDownEvent, window, cx| {
                    picker.press(event, window, cx)
                }),
            )
            .relative()
            .size_full()
            .child(listener);
        let Some(editing) = &mut self.editing else {
            return root.child(picker);
        };
        let inline = self.rest.is_some();
        if editing.open && !editing.drawn && !inline {
            if window.is_visible() {
                editing.drawn = true;
                log!("browser: theme picker drawn");
            } else {
                window.request_animation_frame();
            }
        }
        if !inline {
            editing.log_handles();
        }
        let editing = &*editing;
        let form = self.form;
        let theme = editing.theme;
        let colors = theme.map_or_else(Vec::new, |theme| theme.colors());
        let palette = editing.palette;
        let keyed = editing.keyed;
        let text = palette.on_overlay(1.);
        let text_2 = palette.on_overlay(palette.secondary());
        let text_3 = palette.on_overlay(palette.tertiary());
        let pad_text = pad_ink(&palette, theme.as_ref(), inline);
        let ring_color = palette.plate(KEYED);
        let ring = |x: f32, y: f32, width: f32, height: f32| {
            let reach = 2. * (RING_GAP + KEYED_RING);
            let (width, height) = (width + reach, height + reach);
            div()
                .absolute()
                .left(px(x - width / 2.))
                .top(px(y - height / 2.))
                .w(px(width))
                .h(px(height))
                .rounded(px(width.min(height) / 2.))
                .border(px(KEYED_RING))
                .border_color(ring_color)
        };
        let keyed_ring = keyed.and_then(|keyed| match keyed {
            Target::Appearance(appearance) => {
                let index = Appearance::ALL.iter().position(|&each| each == appearance);
                let (left, top) = form.segment(index.unwrap_or(0));
                Some(ring(
                    left + SEGMENT_WIDTH / 2.,
                    top + SEGMENT_HEIGHT / 2.,
                    SEGMENT_WIDTH,
                    SEGMENT_HEIGHT,
                ))
            }
            Target::Palette(index) => {
                let (x, y) = form.disc(index);
                Some(ring(x, y, SLOT, SLOT))
            }
            Target::Point(index) => {
                let (x, y) = form.chip_item(colors.len(), index);
                Some(ring(x, y, CHIP_DOT, CHIP_DOT))
            }
            Target::Add => {
                let (x, y) = form.chip_item(colors.len(), colors.len());
                Some(ring(x, y, PLUS, PLUS))
            }
            Target::Value => {
                let (left, top) = form.value_field();
                Some(ring(
                    left + FIELD_WIDTH / 2.,
                    top + CHIP_HEIGHT / 2.,
                    FIELD_WIDTH,
                    CHIP_HEIGHT,
                ))
            }
            Target::Bar(bar) => {
                let value = bar_value(bar, theme.as_ref(), editing.glass).unwrap_or(0.);
                form.track_y(bar)
                    .map(|y| ring(form.thumb_x(value), y, THUMB, THUMB))
            }
            _ => {
                let top = form.note_top();
                Some(ring(
                    WIDTH - form.padding - RESET_WIDTH / 2.,
                    top + LABEL / 2.,
                    RESET_WIDTH,
                    LABEL,
                ))
            }
        });

        let left = editing.left;
        let card_fill = palette::current(cx).card_drawn();
        let card = (!inline).then(|| {
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    icon_picker::paint_card(
                        bounds.origin,
                        &corners_for(&form, left),
                        card_fill,
                        window,
                    )
                },
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full()
        });
        let tint = colors.first().filter(|_| !inline).map(|&first| {
            let second = colors.get(1).copied().unwrap_or(first);
            div()
                .absolute()
                .size_full()
                .rounded(px(RADIUS))
                .bg(linear_gradient(
                    TINT_ANGLE,
                    linear_color_stop(at_alpha(first, TINT_FROM), 0.),
                    linear_color_stop(at_alpha(second, TINT_TO), TINT_REACH),
                ))
        });

        let label_row = |top: f32, name: SharedString, name_color: Hsla, value: Option<String>| {
            div()
                .absolute()
                .left(px(form.padding + LABEL_INSET))
                .top(px(top))
                .w(px(form.inner() - 2. * LABEL_INSET))
                .h(px(LABEL))
                .flex()
                .items_center()
                .justify_between()
                .text_size(px(LABEL_SIZE))
                .line_height(px(LABEL))
                .child(div().text_color(name_color).child(name))
                .children(value.map(|value| div().text_color(text_2).child(value)))
        };

        let head = (!inline).then(|| {
            div()
                .absolute()
                .left(px(form.padding + LABEL_INSET))
                .top(px(form.padding))
                .h(px(form.head))
                .flex()
                .items_center()
                .text_size(px(TITLE_SIZE))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(text)
                .child("Theme")
        });

        let look = theme.map_or(editing.appearance, |theme| theme.appearance);
        let frame = 3. * SEGMENT_WIDTH + 2. * SEGMENT_INSET;
        let segments = div()
            .absolute()
            .left(px(WIDTH - form.padding - frame))
            .top(px(form.padding + (form.head - SEGMENT_FRAME) / 2.))
            .w(px(frame))
            .h(px(SEGMENT_FRAME))
            .rounded(px(SEGMENT_FRAME_RADIUS))
            .bg(palette.plate(crate::palette::FIELD_PLATE));
        let segment_words = Appearance::ALL
            .iter()
            .enumerate()
            .map(|(index, &appearance)| {
                let (word, name) = match appearance {
                    Appearance::Automatic => ("Auto", "Automatic"),
                    Appearance::Light => ("Light", "Light"),
                    Appearance::Dark => ("Dark", "Dark"),
                };
                let chosen = appearance == look;
                let (left, top) = form.segment(index);
                div()
                    .id(name)
                    .when(a11y, |segment| {
                        segment
                            .role(Role::RadioButton)
                            .aria_label(name)
                            .aria_toggled(if chosen {
                                Toggled::True
                            } else {
                                Toggled::False
                            })
                            .a11y_synthetic_children(|builder| {
                                builder.parent_node().add_action(Action::Click)
                            })
                    })
                    .absolute()
                    .left(px(left))
                    .top(px(top))
                    .w(px(SEGMENT_WIDTH))
                    .h(px(SEGMENT_HEIGHT))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(SEGMENT_RADIUS))
                    .text_size(px(LABEL_SIZE))
                    .line_height(px(LABEL))
                    .when(chosen, |segment| {
                        segment
                            .bg(palette.shown(0.))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(text)
                    })
                    .when(!chosen, |segment| segment.text_color(text_2))
                    .child(word)
            });

        let chosen_palette = layout::palette_of(theme.as_ref());
        let palettes_label = label_row(
            form.palettes_top(),
            "Palettes".into(),
            text_3,
            layout::chosen_name(theme.as_ref()).map(str::to_owned),
        );
        let discs = (0..layout::palette_count()).map(|index| {
            let (x, y) = form.disc(index);
            let chosen = chosen_palette == Some(index);
            let size = if chosen { CHOSEN_DISC } else { DISC };
            let colors = layout::palette_colors(index);
            let fill = match colors.as_slice() {
                [] => rgb(NO_COLOR).into(),
                [one] => rgb(*one).into(),
                [first, second, ..] => linear_gradient(
                    DISC_ANGLE,
                    linear_color_stop(rgb(*first), 0.),
                    linear_color_stop(rgb(*second), 1.),
                ),
            };
            let name: SharedString = layout::palette_name(index).unwrap_or_default().into();
            div()
                .id(("palette", index))
                .when(a11y, |slot| {
                    slot.role(Role::RadioButton)
                        .aria_label(name)
                        .aria_toggled(if chosen {
                            Toggled::True
                        } else {
                            Toggled::False
                        })
                        .a11y_synthetic_children(|builder| {
                            builder.parent_node().add_action(Action::Click)
                        })
                })
                .absolute()
                .left(px(x - SLOT / 2.))
                .top(px(y - SLOT / 2.))
                .size(px(SLOT))
                .flex()
                .items_center()
                .justify_center()
                .rounded_full()
                .when(chosen, |slot| {
                    slot.border(px(CHOSEN_RING)).border_color(text)
                })
                .child(
                    div()
                        .size(px(size))
                        .rounded_full()
                        .bg(fill)
                        .when(!chosen, |disc| {
                            disc.border_1().border_color(at_alpha(WHITE, DISC_RIM))
                        }),
                )
        });

        let (pad_left, pad_top) = form.pad();
        let dots = canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                window
                    .paint_image(
                        bounds,
                        bounds,
                        px(PAD_RADIUS).into(),
                        dots_image(form),
                        0,
                        false,
                    )
                    .ok();
            },
        )
        .absolute()
        .size_full();
        let shade = div()
            .absolute()
            .size_full()
            .rounded(px(PAD_RADIUS))
            .bg(linear_gradient(
                SHADE_ANGLE,
                linear_color_stop(Hsla::from(rgba(SHADE)).opacity(0.), SHADE_FROM),
                linear_color_stop(rgba(SHADE), 1.),
            ));
        let handles: Vec<(f32, f32)> = theme.map_or_else(Vec::new, |theme| {
            (0..theme.count)
                .map(|index| {
                    let (x, y) = form.handle(&theme, index);
                    (x - pad_left, y - pad_top)
                })
                .collect()
        });
        let line = {
            let (handles, colors) = (handles.clone(), colors.clone());
            canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    for (pair, color) in handles.windows(2).zip(colors.windows(2)) {
                        let (from, to) = (pair[0], pair[1]);
                        let at = |(x, y): (f32, f32)| bounds.origin + point(px(x), px(y));
                        let mut path = PathBuilder::stroke(px(LINE));
                        path.move_to(at(from));
                        path.line_to(at(to));
                        let angle = 90. + (to.1 - from.1).atan2(to.0 - from.0).to_degrees();
                        let blend = linear_gradient(
                            angle,
                            linear_color_stop(rgb(color[0]), 0.),
                            linear_color_stop(rgb(color[1]), 1.),
                        );
                        if let Ok(path) = path.build() {
                            window.paint_path(path, blend);
                        }
                    }
                },
            )
            .absolute()
            .size_full()
        };
        let handle_dots = (1..handles.len())
            .chain((!handles.is_empty()).then_some(0))
            .map(|index| {
                let (x, y) = handles[index];
                let (size, ring) = match index {
                    0 => (MAIN_HANDLE, MAIN_RING),
                    _ => (HANDLE, HANDLE_RING),
                };
                div()
                    .absolute()
                    .left(px(x - size / 2.))
                    .top(px(y - size / 2.))
                    .size(px(size))
                    .rounded_full()
                    .bg(rgb(colors[index]))
                    .border(px(ring))
                    .border_color(rgb(WHITE))
                    .shadow(drop_shadow(
                        HANDLE_SHADOW,
                        HANDLE_SHADOW_Y,
                        HANDLE_SHADOW_BLUR,
                    ))
            });
        let count = colors.len();
        let chip = (count > 0).then(|| {
            let (left, top, width) = form.chip(count);
            let (left, top) = (left - pad_left, top - pad_top);
            let points = (0..count).map(|index| {
                let chosen = index == editing.chosen;
                div()
                    .id(("point", index))
                    .when(a11y, |point| {
                        point
                            .role(Role::RadioButton)
                            .aria_label(swatch_name(colors[index]))
                            .aria_toggled(if chosen {
                                Toggled::True
                            } else {
                                Toggled::False
                            })
                            .a11y_synthetic_children(|builder| {
                                builder.parent_node().add_action(Action::Click)
                            })
                    })
                    .size(px(CHIP_DOT))
                    .flex_none()
                    .rounded_full()
                    .bg(rgb(colors[index]))
                    .when(chosen, |point| {
                        point.border(px(CHIP_RING)).border_color(rgb(WHITE))
                    })
            });
            let plus = (count < MAX_COLORS).then(|| {
                let at =
                    |x: f32, y: f32, bounds: Bounds<Pixels>| bounds.origin + point(px(x), px(y));
                div()
                    .id("add-color")
                    .when(a11y, |plus| {
                        plus.role(Role::Button)
                            .aria_label("Add Color")
                            .a11y_synthetic_children(|builder| {
                                builder.parent_node().add_action(Action::Click)
                            })
                    })
                    .size(px(PLUS))
                    .flex_none()
                    .child(
                        canvas(
                            |_, _, _| {},
                            move |bounds, _, window, _| {
                                let reach = PLUS * 3.5 / 12.;
                                let middle = PLUS / 2.;
                                let mut path = PathBuilder::stroke(px(PLUS_STROKE));
                                path.move_to(at(middle, middle - reach, bounds));
                                path.line_to(at(middle, middle + reach, bounds));
                                path.move_to(at(middle - reach, middle, bounds));
                                path.line_to(at(middle + reach, middle, bounds));
                                if let Ok(path) = path.build() {
                                    window.paint_path(path, pad_text);
                                }
                            },
                        )
                        .size_full(),
                    )
            });
            div()
                .absolute()
                .left(px(left))
                .top(px(top))
                .w(px(width))
                .h(px(CHIP_HEIGHT))
                .pl(px(CHIP_LEFT))
                .pr(px(CHIP_RIGHT))
                .flex()
                .items_center()
                .gap(px(CHIP_GAP))
                .rounded(px(CHIP_HEIGHT / 2.))
                .bg(rgb(CHIP_FILL))
                .border_1()
                .border_color(at_alpha(WHITE, CHIP_RIM))
                .children(points)
                .children(plus)
        });
        let value_field = (count > 0).then(|| {
            let (left, top) = form.value_field();
            let shown = colors.get(editing.chosen).copied().unwrap_or(colors[0]);
            let content = match &editing.typing {
                Some(input) => div().w_full().px(px(CHIP_LEFT)).child(input.clone()),
                None => div().child(layout::color_text(shown)),
            };
            div()
                .absolute()
                .left(px(left - pad_left))
                .top(px(top - pad_top))
                .w(px(FIELD_WIDTH))
                .h(px(CHIP_HEIGHT))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(CHIP_HEIGHT / 2.))
                .bg(rgb(CHIP_FILL))
                .border_1()
                .border_color(at_alpha(WHITE, CHIP_RIM))
                .text_size(px(LABEL_SIZE))
                .text_color(pad_text)
                .child(content)
        });
        let pad = div()
            .id("theme-pad")
            .when(a11y, |pad| {
                let colours = match count {
                    0 => "Colors, none".to_string(),
                    1 => "Colors, 1".to_string(),
                    count => format!("Colors, {count}"),
                };
                pad.role(Role::Group)
                    .aria_label(colours)
                    .when(count == 0, |pad| {
                        pad.aria_description(HINT)
                            .a11y_synthetic_children(|builder| {
                                builder.parent_node().add_action(Action::Click)
                            })
                    })
            })
            .absolute()
            .left(px(pad_left))
            .top(px(pad_top))
            .w(px(form.inner()))
            .h(px(form.pad_height))
            .rounded(px(PAD_RADIUS))
            .overflow_hidden()
            .bg(rgb(PAD_FILL))
            .child(dots)
            .child(shade)
            .child(line)
            .children(handle_dots)
            .children(chip)
            .children(value_field)
            .child(
                div()
                    .absolute()
                    .size_full()
                    .rounded(px(PAD_RADIUS))
                    .border_1()
                    .border_color(at_alpha(WHITE, PAD_RIM)),
            );

        let (track_left, track_length) = form.track();
        let bars = form.bars().iter().filter_map(|&bar| {
            let (bar_top, track_y) = (form.bar_top(bar)?, form.track_y(bar)?);
            let value = bar_value(bar, theme.as_ref(), editing.glass);
            let label = label_row(
                bar_top,
                bar.name().into(),
                text_2,
                value.map(|value| reading(bar, value)),
            );
            let first = colors.first().copied();
            let second = colors.get(1).copied().or(first);
            let field = palette.plate(crate::palette::FIELD_PLATE);
            let track = canvas(
                |_, _, _| {},
                move |bounds, _, window, _| {
                    let o = bounds.origin;
                    let part = |from: f32, to: f32| {
                        Bounds::new(
                            o + point(px(track_length * from), px(0.)),
                            size(px(track_length * (to - from)), px(TRACK)),
                        )
                    };
                    let round = px(TRACK / 2.);
                    let left_round = gpui::Corners {
                        top_left: round,
                        bottom_left: round,
                        ..Default::default()
                    };
                    let right_round = gpui::Corners {
                        top_right: round,
                        bottom_right: round,
                        ..Default::default()
                    };
                    match bar {
                        Bar::Intensity => {
                            let (first, second) = match (first, second) {
                                (Some(first), Some(second)) => (first, second),
                                _ => (NO_COLOR, NO_COLOR),
                            };
                            window.paint_quad(
                                fill(
                                    part(0., INTENSITY_FULL),
                                    linear_gradient(
                                        TRACK_ANGLE,
                                        linear_color_stop(at_alpha(first, INTENSITY_FROM), 0.),
                                        linear_color_stop(at_alpha(first, 1.), 1.),
                                    ),
                                )
                                .corner_radii(left_round),
                            );
                            window.paint_quad(
                                fill(
                                    part(INTENSITY_FULL, 1.),
                                    linear_gradient(
                                        TRACK_ANGLE,
                                        linear_color_stop(rgb(first), 0.),
                                        linear_color_stop(rgb(second), 1.),
                                    ),
                                )
                                .corner_radii(right_round),
                            );
                        }
                        Bar::Transparency => {
                            window.paint_quad(
                                fill(part(0., GLASS_SOLID), rgb(GLASS_FROM))
                                    .corner_radii(left_round),
                            );
                            window.paint_quad(
                                fill(
                                    part(GLASS_SOLID, 1.),
                                    linear_gradient(
                                        TRACK_ANGLE,
                                        linear_color_stop(rgb(GLASS_FROM), 0.),
                                        linear_color_stop(rgb(GLASS_TO), 1.),
                                    ),
                                )
                                .corner_radii(right_round),
                            );
                            for (row, shift) in [(0., 0.), (1., GLASS_DASH), (2., 0.)] {
                                let mut x = shift;
                                while x < track_length {
                                    let along = ((x - GLASS_FADE) / (track_length - GLASS_FADE))
                                        .clamp(0., 1.);
                                    let dash = Bounds::new(
                                        o + point(px(x), px(row * GLASS_DASH)),
                                        size(px(GLASS_DASH.min(track_length - x)), px(GLASS_DASH)),
                                    );
                                    window.paint_quad(fill(
                                        dash,
                                        at_alpha(
                                            crate::tokens::palette::PAPER,
                                            GLASS_LINES * along,
                                        ),
                                    ));
                                    x += 2. * GLASS_DASH;
                                }
                            }
                        }
                        Bar::Grain => {
                            window.paint_quad(
                                fill(part(0., 1.), field).corner_radii(gpui::Corners::all(round)),
                            );
                            let end = track_length - 2.;
                            let rows = [(2., 2.5, end), (4.5, 6., end + 0.5), (2., 9.5, end)];
                            for (start, y, end) in rows {
                                let mut x = start;
                                while x <= end {
                                    let along = (x / track_length).clamp(0., 1.);
                                    let dot = Bounds::new(
                                        o + point(px(x - GRAIN_DOT / 2.), px(y - GRAIN_DOT / 2.)),
                                        size(px(GRAIN_DOT), px(GRAIN_DOT)),
                                    );
                                    window.paint_quad(
                                        fill(
                                            dot,
                                            at_alpha(
                                                crate::tokens::palette::PAPER,
                                                GRAIN_DOTS * along,
                                            ),
                                        )
                                        .corner_radii(gpui::Corners::all(px(GRAIN_DOT / 2.))),
                                    );
                                    x += GRAIN_PITCH;
                                }
                            }
                        }
                    }
                },
            )
            .absolute()
            .size_full();
            let track_top = track_y - TRACK / 2.;
            let track = div()
                .absolute()
                .left(px(track_left))
                .top(px(track_top))
                .w(px(track_length))
                .h(px(TRACK))
                .rounded(px(TRACK / 2.))
                .overflow_hidden()
                .child(track)
                .child(
                    div()
                        .absolute()
                        .size_full()
                        .rounded(px(TRACK / 2.))
                        .border_1()
                        .border_color(at_alpha(WHITE, TRACK_RIM)),
                );
            let thumb = div()
                .absolute()
                .left(px(form.thumb_x(value.unwrap_or(0.)) - THUMB / 2.))
                .top(px(track_y - THUMB / 2.))
                .size(px(THUMB))
                .rounded_full()
                .bg(rgb(WHITE))
                .shadow(drop_shadow(THUMB_SHADOW, THUMB_SHADOW_Y, THUMB_SHADOW_BLUR));
            let entity = cx.weak_entity();
            let stepper = move |by: f32, cx: &mut App| {
                entity
                    .update(cx, |picker, cx| picker.step(bar, by, cx))
                    .ok();
            };
            let spoken = div()
                .id(("theme-bar", bar as usize))
                .absolute()
                .left(px(track_left))
                .top(px(track_y - THUMB / 2.))
                .w(px(track_length))
                .h(px(THUMB));
            let spoken = a11y.then(|| slider(spoken, bar.name(), value, stepper));
            Some(
                div()
                    .absolute()
                    .size_full()
                    .when(value.is_none(), |bar| bar.opacity(DIMMED))
                    .child(label)
                    .child(track)
                    .child(thumb)
                    .children(spoken),
            )
        });

        let note_top = form.note_top();
        let note = form.note.then(|| {
            let words = match form.glass {
                true => "For this Space only. Pages stay solid.",
                false => "For this Space only.",
            };
            div()
                .absolute()
                .left(px(form.padding + LABEL_INSET))
                .top(px(note_top))
                .h(px(LABEL))
                .flex()
                .items_center()
                .text_size(px(LABEL_SIZE))
                .text_color(text_3)
                .child(words)
        });
        let reset_active = form.glass || theme.is_some();
        let reset = form.note.then(|| {
            div()
                .id("theme-reset")
                .when(a11y, |reset| {
                    reset
                        .role(Role::Button)
                        .aria_label("Reset")
                        .a11y_synthetic_children(move |builder| {
                            let node = builder.parent_node();
                            if reset_active {
                                node.add_action(Action::Click);
                            } else {
                                node.set_disabled();
                            }
                        })
                })
                .when(!reset_active, |reset| reset.opacity(DIMMED))
                .absolute()
                .left(px(WIDTH - form.padding - RESET_WIDTH))
                .top(px(note_top))
                .w(px(RESET_WIDTH))
                .h(px(LABEL))
                .flex()
                .items_center()
                .justify_end()
                .pr(px(LABEL_INSET))
                .text_size(px(LABEL_SIZE))
                .text_color(text_2)
                .child("Reset")
        });

        let group = |id: &'static str, name: &'static str| {
            div()
                .id(id)
                .absolute()
                .inset_0()
                .when(a11y, |group| group.role(Role::RadioGroup).aria_label(name))
        };

        root.child(
            picker
                .children(card)
                .children(tint)
                .children(head)
                .child(segments)
                .child(group("appearances", "Appearance").children(segment_words))
                .child(palettes_label)
                .child(group("palettes", "Palettes").children(discs))
                .child(pad)
                .children(bars)
                .children(note)
                .children(reset)
                .children(keyed_ring),
        )
    }
}

#[cfg(test)]
mod tests;
