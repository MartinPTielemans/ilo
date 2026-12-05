use std::time::Instant;
use std::{rc::Rc, time::Duration};

use gpui::{
    App, Bounds, ClickEvent, Context, CursorStyle, DispatchPhase, Hsla, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point, Rgba, Window, canvas, div, point,
    prelude::*, px, size,
};

use super::access::Accessible as _;
use crate::tokens::shell::{SHOWN_MARKER, SHOWN_MARKER_HIT};

use super::{
    EDGE_STRIP, PLATE_INSET, PRIVATE_SHADE, REVEAL_BACK, REVEAL_HOLD, REVEAL_IN_DAMPING,
    REVEAL_IN_RESPONSE, REVEAL_INSET, REVEAL_MOVE, REVEAL_OUT_DAMPING, REVEAL_OUT_RESPONSE,
    REVEAL_OVERSHOOT, REVEAL_WAIT, ROW_HEIGHT, Row, SIDEBAR_EDGE, SIDEBAR_HIDE, SIDEBAR_MAX,
    SIDEBAR_MIN, SIDEBAR_SHOW, SIDEBAR_WIDTH, Settle, Shell, Slot, Space, settle_progress, spring,
};
use crate::tokens::shell::{FOOTER_HEIGHT, PLUS_INSET};

pub(super) const OPENED: &str = "New Tab Created";
const OPENED_TIME: Duration = Duration::from_millis(4800);

#[derive(Clone, Copy)]
pub struct SidebarEdge(pub bool);

impl gpui::Global for SidebarEdge {}

pub fn edge_reveals(cx: &gpui::App) -> bool {
    cx.try_global::<SidebarEdge>().is_none_or(|edge| edge.0)
}

#[derive(Clone, Copy)]
pub struct SidebarRight(pub bool);

impl gpui::Global for SidebarRight {}

pub fn sidebar_right(cx: &gpui::App) -> bool {
    cx.try_global::<SidebarRight>().is_some_and(|right| right.0)
}

pub(super) fn from_side(right: bool, width: f32, x: f32) -> f32 {
    match right {
        true => width - x,
        false => x,
    }
}

pub(super) fn at_edge(right: bool, width: f32, x: f32) -> bool {
    match right {
        true => (width - EDGE_STRIP..width).contains(&x),
        false => (0. ..EDGE_STRIP).contains(&x),
    }
}

pub(super) fn mirrored(right: bool, width: Pixels, frame: Bounds<Pixels>) -> Bounds<Pixels> {
    match right {
        true => Bounds::new(
            point(width - frame.origin.x - frame.size.width, frame.origin.y),
            frame.size,
        ),
        false => frame,
    }
}

impl Shell {
    pub(super) fn right(&self) -> bool {
        self.right
    }

    pub(super) fn from_side(&self, x: f32) -> f32 {
        from_side(self.right, f32::from(self.viewport.width), x)
    }

    pub(super) fn at_edge(&self, x: f32) -> bool {
        at_edge(self.right, f32::from(self.viewport.width), x)
    }

    pub(super) fn column_x(&self) -> f32 {
        match self.right {
            true => f32::from(self.viewport.width) - self.width(),
            false => 0.,
        }
    }

    pub(super) fn page_edge_x(&self) -> f32 {
        self.column_x() + if self.right { 0. } else { self.width() }
    }

    pub fn set_sidebar_right(&mut self, right: bool, cx: &mut Context<Self>) {
        let right = right && self.little.is_none();
        if right == self.right {
            return;
        }
        self.right = right;
        self.conceal_now(cx);
        self.browser.set_sidebar_right(right, cx);
        log!(
            "browser: sidebar on the {}",
            if right { "right" } else { "left" }
        );
        self.update_menus(cx);
        cx.notify();
    }

    pub(super) fn width(&self) -> f32 {
        if let Some((_, way)) = self.resize {
            return way.clamp(SIDEBAR_MIN, SIDEBAR_MAX).round();
        }
        let Some((from, start)) = self.width_motion else {
            return self.sidebar_width;
        };
        settle_progress(start).map_or(self.sidebar_width, |progress| {
            from + (self.sidebar_width - from) * progress
        })
    }

    pub(super) fn sidebar_edge(
        &self,
        revealed: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let width = self.width();
        let (wider, narrower) = match self.right {
            true => (CursorStyle::ResizeLeft, CursorStyle::ResizeRight),
            false => (CursorStyle::ResizeRight, CursorStyle::ResizeLeft),
        };
        let cursor = match width {
            width if width <= SIDEBAR_MIN => wider,
            width if width >= SIDEBAR_MAX => narrower,
            _ => CursorStyle::ResizeLeftRight,
        };
        let resizing = self.resize.is_some();
        let shell = cx.weak_entity();
        let right = self.right;
        let across = move |shell: &Shell, x: Pixels, window: &Window| -> f32 {
            match revealed {
                true => shell.from_reveal(x.into(), window.viewport_size().width.into()),
                false => x.into(),
            }
        };
        let part = move |id: &'static str, wide: f32, cx: &mut Context<Self>| {
            div()
                .id(id)
                .absolute()
                .when(right, |part| part.left_0())
                .when(!right, |part| part.right_0())
                .w(px(wide))
                .cursor(cursor)
                .block_mouse_except_scroll()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |shell, event: &MouseDownEvent, window, cx| {
                        let mut event = event.clone();
                        event.position.x = px(across(shell, event.position.x, window));
                        shell.press_edge(&event, cx)
                    }),
                )
        };
        let left = match (revealed, self.right) {
            (false, true) => self.column_x(),
            (true, true) => 0.,
            (_, false) => width - SIDEBAR_EDGE,
        };
        div()
            .absolute()
            .top_0()
            .bottom_0()
            .left(px(left))
            .w(px(SIDEBAR_EDGE))
            .child(
                part("sidebar-edge", SIDEBAR_EDGE, cx)
                    .top_0()
                    .bottom(px(FOOTER_HEIGHT)),
            )
            .child(
                part("sidebar-edge-foot", PLUS_INSET, cx)
                    .bottom_0()
                    .h(px(FOOTER_HEIGHT)),
            )
            .child(
                canvas(
                    |_, _, _| {},
                    move |_, _, window, _| {
                        if resizing {
                            window.set_window_cursor_style(cursor);
                        }
                        let moved = shell.clone();
                        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                            if phase == DispatchPhase::Capture {
                                moved
                                    .update(cx, |shell, cx| {
                                        let x = across(shell, event.position.x, window);
                                        shell.drag_edge(x, cx)
                                    })
                                    .ok();
                            }
                        });
                        window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                            if phase == DispatchPhase::Capture && event.button == MouseButton::Left
                            {
                                shell.update(cx, |shell, cx| shell.let_go_edge(cx)).ok();
                            }
                        });
                    },
                )
                .absolute()
                .size_0(),
            )
    }

    pub(super) fn press_edge(&mut self, event: &MouseDownEvent, cx: &mut Context<Self>) {
        let width = self.width();
        if event.click_count == 2 {
            self.resize = None;
            self.set_width(width, SIDEBAR_WIDTH, cx);
            return;
        }
        self.width_motion = None;
        self.resize = Some((self.from_side(f32::from(event.position.x)) - width, width));
        cx.notify();
    }

    pub(super) fn drag_edge(&mut self, x: f32, cx: &mut Context<Self>) {
        let Some((grab, _)) = self.resize else {
            return;
        };
        let x = self.from_side(x);
        if x - grab >= SIDEBAR_MIN / 2. || self.sidebar_hidden {
            self.resize = Some((grab, x - grab));
            return cx.notify();
        }
        self.resize = None;
        self.sidebar_hidden = true;
        self.sidebar_motion = None;
        self.sidebar_hover(false, cx);
        self.recent_downloads_gone(cx);
        self.update_menus(cx);
        self.logged_once_laid.push("browser: sidebar hidden".into());
        cx.notify();
    }

    pub(super) fn let_go_edge(&mut self, cx: &mut Context<Self>) {
        if let Some((_, way)) = self.resize.take() {
            let width = way.clamp(SIDEBAR_MIN, SIDEBAR_MAX);
            self.set_width(width, width, cx);
            if self.sidebar_hidden {
                self.pointer_at(self.reveal_x, cx);
            }
        }
    }

    pub(super) fn size_reveal(&mut self, cx: &mut Context<Self>) {
        let wide = match (self.resize, self.width_motion) {
            (Some(_), _) => SIDEBAR_MAX,
            (None, Some((from, _))) => from.max(self.sidebar_width),
            (None, None) => self.width(),
        };
        let wide = REVEAL_INSET + wide;
        if self.revealed && wide != self.reveal_window {
            self.reveal_window = wide;
            self.browser.show_reveal(wide, cx);
        }
    }

    fn set_width(&mut self, from: f32, to: f32, cx: &mut Context<Self>) {
        let to = to.round();
        if to != self.sidebar_width {
            self.sidebar_width = to;
            self.browser.set_sidebar_width(to, cx);
            self.place_cards(cx);
        }
        self.width_motion = (from != to).then(|| (from, crate::motion::start(cx)));
        if self.width_motion.is_none() {
            self.logged_once_laid
                .push(format!("browser: sidebar width {to}"));
        }
        cx.notify();
    }

    pub(super) fn sidebar_progress(&self, start: Instant) -> Option<f32> {
        let t = start.elapsed().as_secs_f32();
        let time = if self.sidebar_hidden {
            SIDEBAR_HIDE
        } else {
            SIDEBAR_SHOW
        };
        (t < time).then(|| 1. - (1. - t / time).powi(3))
    }

    pub(super) fn toggle_sidebar(&mut self, cx: &mut Context<Self>) {
        if self.page_fullscreen {
            return;
        }
        if self.dock(cx) {
            return;
        }
        if !self.sidebar_hidden {
            self.set_library(false, cx);
        }
        let from = self.card_left();
        self.sidebar_hidden = !self.sidebar_hidden;
        self.sidebar_motion = Some((from, crate::motion::start(cx)));
        self.sidebar_hover(false, cx);
        self.recent_downloads_gone(cx);
        self.update_menus(cx);
        cx.notify();
    }

    pub(super) fn reveal_tab(&mut self, cx: &mut Context<Self>) {
        self.reveal_row(self.selected, cx);
    }

    fn reveal_row(&mut self, tab: u64, cx: &mut Context<Self>) {
        let listed = |space: &&Space| space.pinned.contains(&tab) || space.today.contains(&tab);
        let Some(space) = self.shown_space().filter(listed) else {
            return;
        };
        let row = self.row_of(tab);
        let shut: Vec<u64> = space
            .holders(row)
            .filter(|&folder| !space.is_open(folder))
            .collect();
        if self.sidebar_hidden && !self.reveal_shown() {
            self.toggle_sidebar(cx);
        }
        for &folder in &shut {
            self.browser.set_folder_open(folder, true, cx);
        }
        self.revealing = (!shut.is_empty()).then_some(tab);
        self.scroll_to_row(tab);
    }

    pub(super) fn toast_opened(&mut self, tabs: &[u64], cx: &mut Context<Self>) {
        let Some(&tab) = tabs.first().filter(|_| self.unseen_sidebar()) else {
            return;
        };
        let text = match tabs.len() {
            1 => OPENED.to_owned(),
            count => format!("{count} New Tabs Created"),
        };
        let shell = cx.entity().downgrade();
        let show = Rc::new(move |cx: &mut App| {
            shell.update(cx, |shell, cx| shell.reveal_row(tab, cx)).ok();
        });
        self.browser
            .toast_button(&text, ("Show", "show"), show, OPENED_TIME, cx);
    }

    fn unseen_sidebar(&self) -> bool {
        self.sidebar_hidden && !self.reveal_shown() && self.browser.in_front()
    }

    pub(super) fn toast_spaces(&mut self, made: Vec<u64>, cx: &mut Context<Self>) {
        let going = match self.switching {
            Some((super::Switch::Space(space), _)) => Some(space),
            _ => None,
        };
        let made: Vec<u64> = made
            .into_iter()
            .filter(|&space| Some(space) != going && space != self.space)
            .collect();
        if made.is_empty() || !self.unseen_sidebar() {
            return;
        }
        let (told, at) = &mut self.spaces_toasted;
        if at.is_none_or(|at| at.elapsed() >= OPENED_TIME) {
            told.clear();
        }
        told.extend(made);
        *at = Some(Instant::now());
        let first = told[0];
        let text = match told.len() {
            1 => {
                let name = self.spaces.iter().find(|space| space.id == first);
                format!(
                    "Added the Space “{}”",
                    name.map_or("", |space| space.name.as_ref())
                )
            }
            count => format!("Added {count} Spaces"),
        };
        let shell = cx.entity().downgrade();
        let show = Rc::new(move |cx: &mut App| {
            shell
                .update(cx, |shell, cx| shell.show_made_space(first, cx))
                .ok();
        });
        self.browser
            .toast_button(&text, ("Show", "show"), show, OPENED_TIME, cx);
    }

    fn show_made_space(&mut self, space: u64, cx: &mut Context<Self>) {
        if !self.spaces.iter().any(|each| each.id == space) {
            return;
        }
        if self.sidebar_hidden && !self.reveal_shown() {
            self.toggle_sidebar(cx);
        }
        self.show_space(space, cx);
    }

    fn selected_row_past(&self) -> Option<bool> {
        let Some(Row::Tab(row)) = self.selected_row() else {
            return None;
        };
        let top = *self.layout().get(&Slot::Tab(row))? + self.tiles_room() - self.fixed_head();
        let height = f32::from(self.list_scroll.bounds().size.height);
        let most = f32::from(self.list_scroll.max_offset().y);
        let scrolled = (-f32::from(self.list_scroll.offset().y)).clamp(0., most.max(0.));
        past(top, scrolled, height)
    }

    pub(super) fn shown_marker(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let past = self.selected_row_past();
        let list = self.list_scroll.bounds();
        let drawn = past.map(|top| {
            let y = if top {
                list.top()
            } else {
                list.bottom() - px(SHOWN_MARKER_HIT)
            };
            let width = list.size.width - px(2. * PLATE_INSET);
            let origin = point(list.left() + px(PLATE_INSET), y);
            (top, Bounds::new(origin, size(width, px(SHOWN_MARKER_HIT))))
        });
        if self.marker_drawn.replace(drawn) != drawn {
            match drawn {
                Some((top, frame)) => log!(
                    "browser: shown tab marker {} at {} {} {} {}",
                    if top { "top" } else { "bottom" },
                    f32::from(frame.origin.x),
                    f32::from(frame.origin.y),
                    f32::from(frame.size.width),
                    f32::from(frame.size.height)
                ),
                None => log!("browser: shown tab marker hidden"),
            }
        }
        let top = past?;
        let tab = self.selected;
        let sliver = div()
            .w_full()
            .h(px(SHOWN_MARKER))
            .rounded(px(SHOWN_MARKER / 2.))
            .bg(self.palette.shown(0.));
        let marker = div()
            .id("shown-marker")
            .absolute()
            .left(px(PLATE_INSET))
            .right(px(PLATE_INSET))
            .h(px(SHOWN_MARKER_HIT))
            .flex()
            .flex_col()
            .map(|marker| match top {
                true => marker.top(px(self.fixed_head())),
                false => marker.bottom_0().justify_end(),
            })
            .block_mouse_except_scroll()
            .when(self.a11y, |marker| {
                marker.button_named("Scroll to the Selected Tab")
            })
            .on_click(cx.listener(move |shell, _: &ClickEvent, _, cx| {
                shell.scroll_to_row(tab);
                cx.notify();
            }))
            .child(sliver);
        Some(marker)
    }

    pub(super) fn window_buttons_shown(&self) -> bool {
        self.window_buttons_drawn().window
    }

    pub(super) fn library_buttons(&self) -> bool {
        self.window_buttons_drawn().library
    }

    pub(super) fn sidebar_buttons(&self) -> bool {
        self.window_buttons_drawn().sidebar
    }

    fn window_buttons_drawn(&self) -> WindowButtons {
        if self.little.is_some() {
            return WindowButtons {
                window: true,
                library: false,
                sidebar: false,
            };
        }
        window_buttons_at(
            self.library_open,
            self.library_moving(),
            self.library_at_rest(),
            !self.sidebar_hidden && self.sidebar_motion.is_none(),
        )
    }

    pub(super) fn dock(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.reveal_shown() {
            return false;
        }
        self.conceal_now(cx);
        self.sidebar_hidden = false;
        self.sidebar_motion = None;
        self.sidebar_hover(true, cx);
        self.tools_on = true;
        self.tools_fade = None;
        self.update_menus(cx);
        log!("browser: sidebar shown");
        cx.notify();
        true
    }

    pub fn reveal_shown(&self) -> bool {
        self.revealed || self.reveal_motion.is_some()
    }

    pub(super) fn reveal_step(&self) -> Option<f32> {
        let (from, start) = self.reveal_motion?;
        let t = start.elapsed().as_secs_f32();
        if self.revealed {
            spring(t, REVEAL_IN_RESPONSE, REVEAL_IN_DAMPING).map(|eased| from + (1. - from) * eased)
        } else {
            spring(t, REVEAL_OUT_RESPONSE, REVEAL_OUT_DAMPING).map(|eased| from * (1. - eased))
        }
    }

    pub(super) fn reveal_out(&self) -> f32 {
        self.reveal_step()
            .unwrap_or(if self.revealed { 1. } else { 0. })
    }

    pub(super) fn colored_pages(&self) -> (u64, Option<(u64, f32)>) {
        let pages = self.pages();
        let (space, x) = pages[0];
        let Some(&(beside, _)) = pages.get(1) else {
            return (space, None);
        };
        let settle = self.settle.as_ref().filter(|settle| {
            self.swipe.is_none() && settle.space == space && settle.beside == Some(beside)
        });
        let t = match settle.and_then(Settle::color_left) {
            Some(left) => left,
            None => (x.abs() / self.width()).min(1.),
        };
        (space, Some((beside, t)))
    }

    pub(super) fn space_color(&self) -> Hsla {
        let (space, beside) = self.colored_pages();
        let from = self.space_color_of(space);
        let Some((beside, t)) = beside else {
            return from.into();
        };
        let to = self.space_color_of(beside);
        let mix = |from: f32, to: f32| from + (to - from) * t;
        let (r, g, b) = (mix(from.r, to.r), mix(from.g, to.g), mix(from.b, to.b));
        Rgba {
            r,
            g,
            b,
            a: mix(from.a, to.a),
        }
        .into()
    }

    pub(super) fn space_color_of(&self, space: u64) -> Rgba {
        if self.private {
            return Rgba {
                r: 0.,
                g: 0.,
                b: 0.,
                a: PRIVATE_SHADE,
            };
        }
        self.palette_of(space).space_tint
    }

    pub(super) fn space_tint_layer(&self, space: u64, radius: f32) -> gpui::Div {
        div()
            .absolute()
            .size_full()
            .rounded(px(radius))
            .bg(self.palette_of(space).space_tint)
    }

    pub fn window_fill(&self) -> Hsla {
        Hsla::from(self.palette.underlay).blend(self.space_color())
    }

    pub fn palette(&self) -> crate::palette::Palette {
        self.palette
    }

    pub(super) fn reveal_edge(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        if !self.sidebar_hidden || self.page_fullscreen || self.little.is_some() {
            return None;
        }
        let strip = div()
            .id("reveal-edge")
            .absolute()
            .top_0()
            .bottom_0()
            .w(px(EDGE_STRIP))
            .block_mouse_except_scroll()
            .on_mouse_move(cx.listener(|shell, event: &MouseMoveEvent, _, cx| {
                shell.pointer_over(event.position, cx);
                crate::tooltip::moved(cx);
            }));
        Some(match self.right {
            true => strip.right_0(),
            false => strip.left_0(),
        })
    }

    pub(super) fn pointer_over(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let (x, y) = (f32::from(at.x), f32::from(at.y));
        let side = self.from_side(x);
        let mut back = false;
        if y < 0. {
            self.left_by_last_move(cx);
        } else {
            let toward = self.reveal_heard.is_some_and(|(from, _)| side <= from);
            self.reveal_heard = Some((side, toward));
            let left = self.reveal_left.take();
            let now = cx.background_executor().now();
            back = left.is_some_and(|left| now.duration_since(left) <= REVEAL_BACK);
        }
        let in_strip = self.at_edge(x) && y >= 0.;
        self.reveal_strip = in_strip.then(|| match self.reveal_strip {
            Some((from, moved)) => (from, moved || (y - from).abs() >= REVEAL_MOVE),
            None => (y, back),
        });
        self.pointer_at(x, cx);
    }

    pub(super) fn pointer_left(&mut self, cx: &mut Context<Self>) {
        self.left_by_last_move(cx);
        if !self.revealed {
            self.reveal_wait = None;
            self.reveal_strip = None;
        }
    }

    fn left_by_last_move(&mut self, cx: &mut Context<Self>) {
        if self.reveal_heard.take().is_some_and(|(_, toward)| toward) {
            self.left_across_edge(cx);
        }
    }

    fn left_across_edge(&mut self, cx: &mut Context<Self>) {
        if self.can_reveal() && !self.revealed && self.reveal_strip.is_some() {
            log!("browser: reveal left across the edge");
            self.reveal_left = Some(cx.background_executor().now());
        }
    }

    pub fn from_reveal(&self, x: f32, width: f32) -> f32 {
        match self.right {
            true => f32::from(self.viewport.width) - width + x,
            false => x,
        }
    }

    pub fn pointer_at(&mut self, x: f32, cx: &mut Context<Self>) {
        self.reveal_x = x;
        if !self.can_reveal() {
            return;
        }
        let at_edge = self.at_edge(x);
        let x = match x < f32::MAX {
            true => self.from_side(x),
            false => x,
        };
        let held = REVEAL_INSET + self.width() + REVEAL_HOLD;
        if self.revealed_by_option {
            if x > held {
                return;
            }
            self.revealed_by_option = false;
        }
        if !at_edge {
            self.reveal_wait = None;
            self.reveal_strip = None;
            if x > held
                && self.revealed
                && self.resize.is_none()
                && !self.pointer_on_card
                && !self.page_asks()
                && self.cast.is_none()
                && !self.menu_open
            {
                self.set_revealed(false, cx);
                self.browser.hover_card(crate::hover_card::Hover::Close, cx);
            }
        } else if !self.revealed
            && self.reveal_wait.is_none()
            && self.reveal_strip.is_some_and(|(_, moved)| moved)
            && edge_reveals(cx)
            && self.is_key_window(cx)
        {
            log!("browser: reveal waits");
            self.reveal_wait = Some(cx.spawn(async move |shell, cx| {
                cx.background_executor().timer(REVEAL_WAIT).await;
                shell
                    .update(cx, |shell, cx| {
                        shell.reveal_wait = None;
                        if shell.can_reveal() && shell.is_key_window(cx) {
                            shell.set_revealed(true, cx);
                        }
                    })
                    .ok();
            }));
        }
    }

    pub fn option_tapped(&mut self, cx: &mut Context<Self>) {
        if !self.browser.option_reveals_sidebar() {
            return;
        }
        if self.revealed_by_option {
            log!("browser: reveal away by option");
            self.set_revealed(false, cx);
        } else if !self.revealed && self.can_reveal() {
            log!("browser: reveal by option");
            self.reveal_wait = None;
            self.set_revealed(true, cx);
            self.revealed_by_option = true;
        }
    }

    fn is_key_window(&self, cx: &Context<Self>) -> bool {
        super::commands::key_shell(cx).is_none_or(|key| key == cx.weak_entity())
    }

    pub(super) fn can_reveal(&self) -> bool {
        let still = self.sidebar_motion.is_none() && self.library.is_none();
        self.sidebar_hidden && still && !self.page_fullscreen
    }

    pub(super) fn set_revealed(&mut self, revealed: bool, cx: &mut Context<Self>) {
        if revealed == self.revealed || (revealed && self.little.is_some()) {
            return;
        }
        self.reveal_motion = Some((self.reveal_out(), crate::motion::start(cx)));
        self.revealed = revealed;
        self.revealed_by_option = false;
        if revealed {
            self.reveal_window = REVEAL_INSET + self.width() + REVEAL_OVERSHOOT;
            self.browser.show_reveal(self.reveal_window, cx);
        } else {
            self.recent_downloads_gone(cx);
        }
        cx.notify();
    }

    pub(super) fn conceal_now(&mut self, cx: &mut Context<Self>) {
        if self.reveal_shown() {
            self.revealed = false;
            self.revealed_by_option = false;
            self.reveal_motion = None;
            self.browser.hide_reveal(cx);
            self.recent_downloads_gone(cx);
        }
    }

    pub(super) fn sidebar_hover(&mut self, hovered: bool, cx: &mut Context<Self>) {
        let hovered = hovered && !self.sidebar_hidden;
        if hovered != self.sidebar_hovered {
            self.sidebar_hovered = hovered;
            self.hover_changed = true;
            cx.notify();
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct WindowButtons {
    pub window: bool,
    pub library: bool,
    pub sidebar: bool,
}

pub(super) fn window_buttons_at(
    open: bool,
    moving: bool,
    at_rest: bool,
    docked: bool,
) -> WindowButtons {
    let window = if moving {
        at_rest && (open || docked)
    } else {
        open || docked
    };
    WindowButtons {
        window,
        library: (open || moving) && !window,
        sidebar: moving && !window,
    }
}

fn past(top: f32, scrolled: f32, height: f32) -> Option<bool> {
    match () {
        _ if height <= 0. => None,
        _ if top + ROW_HEIGHT <= scrolled => Some(true),
        _ if top >= scrolled + height => Some(false),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::{rc::Rc, time::Duration};

    use gpui::{
        Bounds, Context, Entity, InputEvent as _, Modifiers, MouseButton, MouseDownEvent, Render,
        ScrollDelta, ScrollWheelEvent, TestAppContext, VisualTestContext, Window, WindowBounds,
        WindowOptions, point, prelude::*, px, size,
    };

    use std::ops::DerefMut as _;

    use super::super::{
        Folders, NAME_HEIGHT, PLATE_HEIGHT, REVEAL_INSET, ROW_HEIGHT, SIDEBAR_MAX, SIDEBAR_MIN,
        SIDEBAR_WIDTH, Shell, SidebarRight, Slot,
        drag::detents::{row_y, shell_with},
        recorder::Recorder,
    };
    use crate::tokens::shell::{FOOTER_HEIGHT, PLUS_INSET, WINDOW_BUTTON_Y};

    #[gpui::test]
    fn a_space_made_with_the_sidebar_hidden_is_toasted(cx: &mut TestAppContext) {
        let (shell, host) = shell_with(cx, &[], &[1], Folders::default());
        let spaces = |ids: &'static [u64]| {
            move |shell: &mut Shell, cx: &mut Context<Shell>| {
                let entry = |&id: &u64| {
                    (
                        id,
                        format!("Space {id}").into(),
                        None,
                        0,
                        "".into(),
                        "".into(),
                        "".into(),
                    )
                };
                shell.set_spaces(ids.iter().map(entry).collect(), cx)
            }
        };
        shell.update(cx, spaces(&[1, 2]));
        assert!(
            host.toasts.borrow().is_empty(),
            "a toast with the sidebar shown"
        );
        shell.update(cx, |shell, cx| shell.toggle_sidebar(cx));
        shell.update(cx, spaces(&[1]));
        shell.update(cx, spaces(&[1, 2]));
        assert!(
            host.toasts.borrow().is_empty(),
            "a toast for a Space brought back"
        );
        host.behind.set(true);
        shell.update(cx, spaces(&[1, 2, 3]));
        assert!(
            host.toasts.borrow().is_empty(),
            "a toast from a window behind"
        );
        host.behind.set(false);
        shell.update(cx, spaces(&[1, 2, 3, 4]));
        assert_eq!(*host.toasts.borrow(), ["Added the Space “Space 4”"]);
        shell.update(cx, spaces(&[1, 2, 3, 4, 5]));
        assert_eq!(host.toasts.borrow().last().unwrap(), "Added 2 Spaces");
        let (label, show) = host.toast_run.borrow_mut().take().expect("no Show");
        assert_eq!(label, "Show");
        cx.update(|cx| show(cx));
        assert!(
            !shell.read_with(cx, |shell, _| shell.sidebar_hidden),
            "Show left it hidden"
        );
        assert_eq!(
            host.shown.borrow().last(),
            Some(&4),
            "Show didn't show the first Space"
        );
    }

    #[gpui::test]
    fn a_tab_opened_with_the_sidebar_hidden_is_toasted(cx: &mut TestAppContext) {
        let (shell, host) = shell_with(cx, &[], &[1], Folders::default());
        let tabs = |today: Vec<u64>| {
            move |shell: &mut Shell, cx: &mut Context<Shell>| {
                shell.set_tabs(1, Vec::new(), today, Vec::new(), Folders::default(), cx)
            }
        };
        shell.update(cx, tabs(vec![2, 1]));
        assert!(
            host.toasts.borrow().is_empty(),
            "a toast with the sidebar shown"
        );
        shell.update(cx, |shell, cx| shell.toggle_sidebar(cx));
        shell.update(cx, tabs(vec![1, 2]));
        assert!(host.toasts.borrow().is_empty(), "a toast for tabs moved");
        shell.update(cx, tabs(vec![3, 4, 1, 2]));
        assert_eq!(*host.toasts.borrow(), ["2 New Tabs Created"]);
        shell.update(cx, tabs(vec![5, 3, 4, 1, 2]));
        assert_eq!(host.toasts.borrow().last().unwrap(), super::OPENED);
        let (label, show) = host
            .toast_run
            .borrow_mut()
            .take()
            .expect("the toast has no Show");
        assert_eq!(label, "Show");
        cx.update(|cx| show(cx));
        assert!(
            !shell.read_with(cx, |shell, _| shell.sidebar_hidden),
            "Show left it hidden"
        );
    }

    #[gpui::test]
    fn option_tapped_brings_the_hidden_sidebar_out(cx: &mut TestAppContext) {
        use crate::shell::drag::detents::shell_with;
        let (shell, host) = shell_with(cx, &[], &[1], Default::default());
        let revealed = |cx: &mut TestAppContext| shell.read_with(cx, |shell, _| shell.revealed);
        shell.update(cx, |shell, cx| shell.option_tapped(cx));
        assert!(!revealed(cx), "the docked sidebar came out");
        shell.update(cx, |shell, cx| {
            shell.sidebar_hidden = true;
            shell.option_tapped(cx);
        });
        assert!(revealed(cx), "⌥ didn't bring the hidden sidebar out");
        shell.update(cx, |shell, cx| shell.pointer_at(600., cx));
        assert!(revealed(cx), "the pointer over the page sent it away");
        shell.update(cx, |shell, cx| shell.option_tapped(cx));
        assert!(!revealed(cx), "a second ⌥ didn't send it away");
        shell.update(cx, |shell, cx| {
            shell.reveal_motion = None;
            shell.option_tapped(cx);
            shell.pointer_at(100., cx);
            shell.pointer_at(600., cx);
        });
        assert!(!revealed(cx), "the pointer leaving the panel left it out");
        host.option_off.set(true);
        shell.update(cx, |shell, cx| {
            shell.reveal_motion = None;
            shell.option_tapped(cx);
        });
        assert!(!revealed(cx), "⌥ brought it out with the switch off");
    }

    struct Reveal(Entity<Shell>);

    impl Render for Reveal {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.0
                .update(cx, |shell, cx| shell.render_reveal(window, cx))
        }
    }

    #[gpui::test]
    fn a_hidden_reveal_leaves_the_docked_list_unscrolled(cx: &mut TestAppContext) {
        let host = Rc::new(Recorder::default());
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(host, cx));
        let reveal = shell.clone();
        cx.update(|_, cx| {
            let bounds = Bounds::new(point(px(0.), px(0.)), size(px(SIDEBAR_WIDTH), px(228.)));
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                show: false,
                ..Default::default()
            };
            cx.open_window(options, |_, cx| cx.new(|_| Reveal(reveal)))
                .unwrap();
        });
        shell.update(cx, |shell, cx| {
            let space = (1, "Space".into(), None, 1, "".into(), "".into(), "".into());
            shell.set_spaces(vec![space], cx);
            shell.set_space(1, cx);
        });
        cx.run_until_parked();
        shell.update(cx, |shell, cx| {
            shell.set_tabs(
                1,
                Vec::new(),
                vec![2, 3, 4],
                Vec::new(),
                Folders::default(),
                cx,
            );
            shell.set_selected(4, cx);
        });
        draw(&shell, cx);
        assert_eq!(
            shell.read_with(cx, |shell, _| shell.list_scroll.offset().y),
            px(0.)
        );
    }

    fn draw(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
        shell.update(cx, |shell, cx| {
            shell.land_list_glide();
            cx.notify();
        });
        cx.run_until_parked();
    }

    #[gpui::test]
    fn a_move_in_the_revealed_panel_shows_its_row_after_a_page_key(cx: &mut TestAppContext) {
        let host = Rc::new(Recorder::default());
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(host, cx));
        let reveal = shell.clone();
        let window = cx.update(|_, cx| {
            let bounds = Bounds::new(point(px(0.), px(0.)), size(px(SIDEBAR_WIDTH), px(600.)));
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            };
            cx.open_window(options, |_, cx| cx.new(|_| Reveal(reveal)))
                .unwrap()
        });
        shell.update(cx, |shell, cx| {
            let space = (1, "Space".into(), None, 1, "".into(), "".into(), "".into());
            shell.set_spaces(vec![space], cx);
            shell.set_space(1, cx);
            shell.set_tabs(
                1,
                Vec::new(),
                vec![2, 3],
                Vec::new(),
                Folders::default(),
                cx,
            );
            shell.set_selected(2, cx);
            shell.run_for_page(super::super::Command::ToggleSidebar, cx);
            shell.sidebar_motion = None;
            shell.option_tapped(cx);
            shell.reveal_motion = None;
            cx.notify();
        });
        cx.run_until_parked();
        assert!(
            shell.read_with(cx, |shell, _| shell.revealed),
            "⌥ left it in"
        );
        let mut panel = VisualTestContext::from_window(window.into(), cx.deref_mut());
        let mut hovered = None;
        for y in (0..600).step_by(8) {
            panel.simulate_mouse_move(point(px(100.), px(y as f32)), None, Modifiers::none());
            hovered = shell.read_with(&panel, |shell, _| shell.hovered);
            if hovered.is_some() {
                break;
            }
        }
        assert!(hovered.is_some(), "no row in the panel heard the pointer");
        assert!(
            shell.read_with(&panel, |shell, _| shell.pointer_row() == hovered),
            "the panel's row under the pointer drew no hover"
        );
    }

    #[gpui::test]
    fn a_marker_shows_where_the_selected_row_scrolled_out_is(cx: &mut TestAppContext) {
        let host = Rc::new(Recorder::default());
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(host, cx));
        shell.update(cx, |shell, cx| {
            let space = (1, "Space".into(), None, 1, "".into(), "".into(), "".into());
            shell.set_spaces(vec![space], cx);
            shell.set_space(1, cx);
            shell.set_tabs(
                1,
                Vec::new(),
                (10..70).collect(),
                Vec::new(),
                Folders::default(),
                cx,
            );
            shell.set_selected(69, cx);
        });
        draw(&shell, cx);
        shell.update(cx, |shell, _| {
            shell.list_scroll.set_offset(point(px(0.), px(0.)))
        });
        draw(&shell, cx);
        let marker = shell.read_with(cx, |shell, _| shell.marker_drawn.get());
        let (top, frame) = marker.expect("no marker for the row under the list's bottom");
        assert!(
            !top,
            "the marker for the row under the list's bottom is at its top"
        );
        cx.simulate_click(frame.center(), Modifiers::none());
        draw(&shell, cx);
        let (marker, scrolled) = shell.read_with(cx, |shell, _| {
            (shell.marker_drawn.get(), shell.list_scroll.offset().y)
        });
        assert_eq!(
            marker, None,
            "the marker stayed once its row scrolled into the list"
        );
        assert!(
            scrolled < px(0.),
            "a click on the marker didn't scroll to the row"
        );
        shell.update(cx, |shell, cx| shell.set_selected(10, cx));
        draw(&shell, cx);
        shell.update(cx, |shell, _| {
            shell.list_scroll.set_offset(point(px(0.), scrolled))
        });
        draw(&shell, cx);
        let marker = shell.read_with(cx, |shell, _| shell.marker_drawn.get());
        assert!(
            matches!(marker, Some((true, _))),
            "no marker at the top: {marker:?}"
        );
    }

    #[gpui::test]
    fn the_wheel_brings_the_marker_only_for_a_row_wholly_scrolled_out(cx: &mut TestAppContext) {
        let host = Rc::new(Recorder::default());
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(host, cx));
        cx.simulate_resize(size(px(1000.), px(320.)));
        shell.update(cx, |shell, cx| {
            let space = (1, "Space".into(), None, 1, "".into(), "".into(), "".into());
            shell.set_spaces(vec![space], cx);
            shell.set_space(1, cx);
            shell.set_favorites(vec![(10, 1)], cx);
            shell.set_tabs(
                1,
                Vec::new(),
                vec![11, 12],
                Vec::new(),
                Folders::default(),
                cx,
            );
            shell.set_selected(12, cx);
        });
        draw(&shell, cx);
        let wheel = |cx: &mut VisualTestContext, dy: f32| {
            let past = cx.update(|window, cx| {
                let event = ScrollWheelEvent {
                    position: point(px(100.), px(200.)),
                    delta: ScrollDelta::Pixels(point(px(0.), px(dy))),
                    ..Default::default()
                };
                window.dispatch_event(event.to_platform_input(), cx);
                shell.read(cx).selected_row_past()
            });
            cx.run_until_parked();
            past
        };
        assert_eq!(wheel(cx, 50.), None, "a marker for a row that still shows");
        cx.simulate_resize(size(px(1000.), px(280.)));
        shell.update(cx, |shell, cx| shell.set_selected(12, cx));
        draw(&shell, cx);
        let markers: Vec<_> = (0..8).map(|_| wheel(cx, 10.)).collect();
        let first = markers
            .iter()
            .position(Option::is_some)
            .expect("no marker on the way up");
        assert!(
            markers[first..].iter().all(|&past| past == Some(false)),
            "{markers:?}"
        );
        draw(&shell, cx);
        let marker = shell.read_with(cx, |shell, _| shell.marker_drawn.get());
        let (top, frame) = marker.expect("the marker went once the list was drawn at its top");
        assert!(
            !top,
            "the marker for the row under the list's bottom is at its top"
        );
        cx.simulate_click(frame.center(), Modifiers::none());
        draw(&shell, cx);
        let (marker, scrolled) = shell.read_with(cx, |shell, _| {
            (shell.marker_drawn.get(), shell.list_scroll.offset().y)
        });
        assert_eq!(
            marker, None,
            "the marker stayed once its row scrolled into the list"
        );
        assert!(
            scrolled < px(0.),
            "a click on the marker didn't scroll to the row"
        );
    }

    fn drag_edge(shell: &Entity<Shell>, cx: &mut TestAppContext, to: &[f32]) {
        shell.update(cx, |shell, cx| {
            let at = shell.width() - 3.;
            let event = MouseDownEvent {
                button: MouseButton::Left,
                position: point(px(at), px(300.)),
                modifiers: Default::default(),
                click_count: 1,
                first_mouse: false,
            };
            shell.press_edge(&event, cx);
            for &x in to {
                shell.drag_edge(x - 3., cx);
            }
        });
    }

    #[gpui::test]
    fn the_width_stops_at_arcs_limits(cx: &mut TestAppContext) {
        let (shell, _) = shell_with(cx, &[], &[1], Folders::default());
        drag_edge(&shell, cx, &[300., 900.]);
        assert_eq!(shell.read_with(cx, |shell, _| shell.width()), SIDEBAR_MAX);
        shell.update(cx, |shell, cx| shell.let_go_edge(cx));
        let (width, settling) = shell.read_with(cx, |shell, _| {
            (shell.sidebar_width, shell.width_motion.is_some())
        });
        assert_eq!((width, settling), (SIDEBAR_MAX, false));
        drag_edge(&shell, cx, &[SIDEBAR_MIN - 20.]);
        assert_eq!(shell.read_with(cx, |shell, _| shell.width()), SIDEBAR_MIN);
        shell.update(cx, |shell, cx| shell.let_go_edge(cx));
        assert_eq!(
            shell.read_with(cx, |shell, _| shell.sidebar_width),
            SIDEBAR_MIN
        );
    }

    #[gpui::test]
    fn dragged_past_its_narrowest_the_sidebar_hides(cx: &mut TestAppContext) {
        let (shell, _) = shell_with(cx, &[], &[1], Folders::default());
        drag_edge(&shell, cx, &[200., SIDEBAR_MIN, SIDEBAR_MIN / 2. + 1.]);
        assert!(!shell.read_with(cx, |shell, _| shell.sidebar_hidden));
        drag_edge(&shell, cx, &[SIDEBAR_MIN / 2. - 1.]);
        let (hidden, moving) = shell.read_with(cx, |shell, _| {
            (shell.sidebar_hidden, shell.sidebar_motion.is_some())
        });
        assert_eq!((hidden, moving), (true, false));
        shell.update(cx, |shell, cx| shell.let_go_edge(cx));
        let (hidden, width) =
            shell.read_with(cx, |shell, _| (shell.sidebar_hidden, shell.sidebar_width));
        assert_eq!((hidden, width), (true, SIDEBAR_WIDTH));
    }

    fn list_shell(
        today: Vec<u64>,
        cx: &mut TestAppContext,
    ) -> (Entity<Shell>, &mut VisualTestContext) {
        let host = Rc::new(Recorder::default());
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(host, cx));
        cx.simulate_resize(size(px(1000.), px(340.)));
        shell.update(cx, |shell, cx| {
            let space = (1, "Space".into(), None, 1, "".into(), "".into(), "".into());
            shell.set_spaces(vec![space], cx);
            shell.set_space(1, cx);
            shell.set_tabs(1, Vec::new(), today, Vec::new(), Folders::default(), cx);
        });
        draw(&shell, cx);
        (shell, cx)
    }

    #[gpui::test]
    fn the_rows_scroll_under_the_name_row(cx: &mut TestAppContext) {
        let host = Rc::new(Recorder::default());
        let browser = host.clone();
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
        cx.simulate_resize(size(px(1000.), px(340.)));
        shell.update(cx, |shell, cx| {
            let space = (1, "Space".into(), None, 1, "".into(), "".into(), "".into());
            shell.set_spaces(vec![space], cx);
            shell.set_space(1, cx);
            shell.set_tabs(
                1,
                Vec::new(),
                (10..40).collect(),
                Vec::new(),
                Folders::default(),
                cx,
            );
        });
        draw(&shell, cx);
        let name_top = shell.read_with(cx, |shell, _| {
            shell.sidebar_origin.get().y + px(shell.drawn_list_top())
        });
        let rows_top = |cx: &mut VisualTestContext| {
            shell.read_with(cx, |shell, _| shell.list_scroll.bounds().top())
        };
        assert_eq!(
            rows_top(cx),
            name_top + px(NAME_HEIGHT),
            "the rows don't start under the name"
        );
        shell.update(cx, |shell, _| {
            shell.list_scroll.set_offset(point(px(0.), px(-200.)))
        });
        draw(&shell, cx);
        assert_eq!(
            rows_top(cx),
            name_top + px(NAME_HEIGHT),
            "the name row scrolled with the rows"
        );
        let at = point(px(100.), name_top + px(NAME_HEIGHT / 2.));
        host.menus.borrow_mut().clear();
        cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
        cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
        cx.run_until_parked();
        let menu = host.menus.borrow().last().cloned().unwrap_or_default();
        let space_menu = menu
            .iter()
            .any(|(title, _)| title.as_ref() == "Rename Space…");
        assert!(space_menu, "a right-click on the name row showed {menu:?}");
    }

    #[gpui::test]
    fn the_foot_edge_shows_only_while_rows_are_hidden_under_it(cx: &mut TestAppContext) {
        let (shell, cx) = list_shell((10..30).collect(), cx);
        let edges = |cx: &mut VisualTestContext| {
            shell.read_with(cx, |shell, _| (shell.top_edge.shown, shell.foot_edge.shown))
        };
        assert_eq!(
            edges(cx),
            (false, true),
            "the rows under the foot brought no edge"
        );
        shell.update(cx, |shell, _| {
            shell.list_scroll.set_offset(point(px(0.), px(-1e4)))
        });
        draw(&shell, cx);
        draw(&shell, cx);
        assert_eq!(
            edges(cx),
            (true, false),
            "the list scrolled all the way kept its foot's edge"
        );
        let ends = shell.read_with(cx, |shell, _| {
            let last = shell.layout()[&Slot::Tab(29)] + shell.tiles_room() - shell.fixed_head();
            let plate_end = last + (ROW_HEIGHT + PLATE_HEIGHT) / 2.;
            let height = f32::from(shell.list_scroll.bounds().size.height);
            height - (plate_end + f32::from(shell.list_scroll.offset().y))
        });
        assert!(
            (ends - 121.).abs() < 0.5,
            "the last row's plate ends {ends} above the foot"
        );
        let (shell, cx) = list_shell(vec![10, 11], cx.deref_mut());
        let foot = shell.read_with(cx, |shell, _| shell.foot_edge.shown);
        assert!(!foot, "rows that fit brought the foot's edge");
    }

    #[gpui::test]
    fn the_list_back_at_its_top_hides_its_edge_after_fractional_ticks(cx: &mut TestAppContext) {
        let (shell, cx) = list_shell((10..30).collect(), cx);
        let tick = 26. * (12. / 120. * 3.);
        let mut offset = 0f32;
        for _ in 0..5 {
            offset -= tick;
        }
        shell.update(cx, |shell, _| {
            shell.list_scroll.set_offset(point(px(0.), px(offset)))
        });
        draw(&shell, cx);
        draw(&shell, cx);
        let top = shell.read_with(cx, |shell, _| shell.top_edge.shown);
        assert!(top, "the list scrolled down showed no edge");
        for _ in 0..5 {
            offset += tick;
        }
        assert!(offset < 0., "the ticks summed back to the top exactly");
        shell.update(cx, |shell, _| {
            shell.list_scroll.set_offset(point(px(0.), px(offset)))
        });
        draw(&shell, cx);
        draw(&shell, cx);
        let top = shell.read_with(cx, |shell, _| shell.top_edge.shown);
        assert!(!top, "the list {offset} off its top kept its edge");
    }

    #[gpui::test]
    fn a_scroll_on_the_way_to_a_row_ends_the_glide(cx: &mut TestAppContext) {
        let (shell, cx) = list_shell((10..70).collect(), cx);
        shell.update(cx, |shell, cx| shell.set_selected(69, cx));
        let to = shell.read_with(cx, |shell, _| shell.list_glide.get().map(|glide| glide.to));
        assert!(
            to.is_some_and(|to| to > 0.),
            "showing the last tab didn't glide to its row"
        );
        shell.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        shell.update(cx, |shell, _| {
            shell.list_scroll.set_offset(point(px(0.), px(-37.)))
        });
        draw(&shell, cx);
        let (glide, offset) = shell.read_with(cx, |shell, _| {
            (shell.list_glide.get(), shell.list_scroll.offset().y)
        });
        assert!(glide.is_none(), "the glide went on past the user's scroll");
        assert_eq!(
            offset,
            px(-37.),
            "the glide moved the list from where the user had it"
        );
    }

    #[gpui::test]
    fn new_tab_scrolls_the_list_to_its_row(cx: &mut TestAppContext) {
        let (shell, cx) = list_shell((10..70).collect(), cx);
        shell.update(cx, |shell, cx| shell.set_selected(69, cx));
        draw(&shell, cx);
        shell.update(cx, |shell, cx| shell.set_new_tab(true, cx));
        draw(&shell, cx);
        let (top, offset) = shell.read_with(cx, |shell, _| {
            let top = shell.layout()[&Slot::NewTab] + shell.tiles_room() - shell.fixed_head();
            (top, -f32::from(shell.list_scroll.offset().y))
        });
        assert_eq!(offset, top, "the New Tab row isn't at the list's top");
    }

    #[gpui::test]
    fn only_the_key_windows_edge_reveals(cx: &mut TestAppContext) {
        let (behind, _) = shell_with(cx, &[], &[1], Default::default());
        let (key, _) = shell_with(cx, &[], &[2], Default::default());
        for shell in [&behind, &key] {
            shell.update(cx, |shell, cx| {
                shell.sidebar_hidden = true;
                shell.pointer_over(point(px(1.), px(300.)), cx);
                shell.pointer_over(point(px(1.), px(304.)), cx);
            });
        }
        cx.executor().advance_clock(super::REVEAL_WAIT * 2);
        let revealed = |shell: &Entity<Shell>, cx: &mut TestAppContext| {
            shell.read_with(cx, |shell, _| shell.revealed)
        };
        assert!(
            !revealed(&behind, cx),
            "the window behind brought its sidebar out"
        );
        assert!(
            revealed(&key, cx),
            "the key window's edge didn't bring its sidebar out"
        );
    }

    #[gpui::test]
    fn off_the_edge_brings_nothing_out(cx: &mut TestAppContext) {
        let (shell, _) = shell_with(cx, &[], &[1], Default::default());
        cx.update(|cx| cx.set_global(super::SidebarEdge(false)));
        shell.update(cx, |shell, cx| {
            shell.sidebar_hidden = true;
            shell.pointer_over(point(px(1.), px(300.)), cx);
            shell.pointer_over(point(px(1.), px(304.)), cx);
        });
        cx.executor().advance_clock(super::REVEAL_WAIT * 2);
        cx.run_until_parked();
        shell.read_with(cx, |shell, _| {
            assert!(
                !shell.revealed,
                "the edge brought the sidebar out while off"
            );
            assert!(shell.reveal_wait.is_none());
        });
        shell.update(cx, |shell, cx| {
            shell.run(crate::shell::Command::ToggleSidebar, "key", cx)
        });
        assert!(
            shell.read_with(cx, |shell, _| !shell.sidebar_hidden),
            "⌘S didn't show it"
        );
    }

    #[gpui::test]
    fn the_pointer_has_to_move_in_the_edge_to_reveal(cx: &mut TestAppContext) {
        let (shell, _) = shell_with(cx, &[], &[1], Default::default());
        let to = |shell: &Entity<Shell>, x: f32, y: f32, cx: &mut TestAppContext| {
            shell.update(cx, |shell, cx| shell.pointer_over(point(px(x), px(y)), cx));
            cx.executor().advance_clock(super::REVEAL_WAIT * 2);
            shell.read_with(cx, |shell, _| shell.revealed)
        };
        shell.update(cx, |shell, _| shell.sidebar_hidden = true);
        assert!(
            !to(&shell, 400., 300., cx),
            "the pointer over the page brought it out"
        );
        assert!(
            !to(&shell, 2., 300., cx),
            "a jump into the edge brought it out"
        );
        assert!(
            !to(&shell, 1., 301., cx),
            "a move across the edge brought it out"
        );
        assert!(
            to(&shell, 1., 304., cx),
            "a few points down the edge didn't bring it out"
        );
        shell.update(cx, |shell, cx| {
            shell.set_revealed(false, cx);
            shell.reveal_motion = None;
        });
        assert!(
            !to(&shell, 400., 304., cx),
            "the pointer over the page brought it out"
        );
        assert!(
            !to(&shell, 2., 200., cx),
            "a jump back into the edge brought it out"
        );
        assert!(
            to(&shell, 2., 196., cx),
            "a few points up the edge didn't bring it out"
        );
    }

    #[gpui::test]
    fn the_hidden_sidebars_window_hears_the_pointer_leave_for_the_page(cx: &mut TestAppContext) {
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(Rc::new(Recorder::default()), cx));
        shell.update(cx, |shell, cx| {
            shell.sidebar_hidden = true;
            cx.notify();
        });
        cx.run_until_parked();
        cx.simulate_mouse_move(point(px(1.), px(300.)), None, Modifiers::none());
        cx.simulate_mouse_move(point(px(1.), px(306.)), None, Modifiers::none());
        assert!(
            shell.read_with(cx, |shell, _| shell.reveal_wait.is_some()),
            "the pointer moving down the edge didn't start the wait"
        );
        cx.simulate_event(gpui::MouseExitEvent {
            position: point(px(-1.), px(-1.)),
            pressed_button: None,
            modifiers: Modifiers::none(),
        });
        cx.executor().advance_clock(super::REVEAL_WAIT * 2);
        cx.run_until_parked();
        assert!(
            !shell.read_with(cx, |shell, _| shell.revealed),
            "the pointer gone onto the page brought the sidebar out"
        );
    }

    #[gpui::test]
    fn a_pointer_leaving_the_edge_for_the_page_leaves_the_sidebar_hidden(cx: &mut TestAppContext) {
        let (shell, _) = shell_with(cx, &[], &[1], Default::default());
        shell.update(cx, |shell, cx| {
            shell.sidebar_hidden = true;
            shell.pointer_over(point(px(1.), px(300.)), cx);
            shell.pointer_over(point(px(1.), px(306.)), cx);
            shell.pointer_left(cx);
        });
        cx.executor().advance_clock(super::REVEAL_WAIT * 2);
        assert!(
            !shell.read_with(cx, |shell, _| shell.revealed),
            "the pointer gone onto the page brought the sidebar out"
        );
    }

    fn move_to(shell: &Entity<Shell>, wait: u64, x: f32, y: f32, cx: &mut TestAppContext) {
        cx.executor().advance_clock(Duration::from_millis(wait));
        shell.update(cx, |shell, cx| shell.pointer_over(point(px(x), px(y)), cx));
    }

    fn leave(shell: &Entity<Shell>, wait: u64, cx: &mut TestAppContext) {
        cx.executor().advance_clock(Duration::from_millis(wait));
        shell.update(cx, |shell, cx| {
            shell.pointer_over(point(px(-1.), px(-1.)), cx);
            shell.pointer_left(cx);
        });
    }

    fn out_after_the_wait(shell: &Entity<Shell>, cx: &mut TestAppContext) -> bool {
        cx.executor().advance_clock(super::REVEAL_WAIT * 2);
        cx.run_until_parked();
        shell.read_with(cx, |shell, _| shell.revealed)
    }

    fn hidden_sidebar(cx: &mut TestAppContext) -> Entity<Shell> {
        let (shell, _) = shell_with(cx, &[], &[1], Default::default());
        shell.update(cx, |shell, _| shell.sidebar_hidden = true);
        shell
    }

    fn put_away(shell: &Entity<Shell>, cx: &mut TestAppContext) {
        shell.update(cx, |shell, cx| {
            shell.set_revealed(false, cx);
            shell.reveal_motion = None;
        });
        move_to(shell, 0, 400., 300., cx);
    }

    #[gpui::test]
    fn a_pointer_back_at_the_edge_after_an_overshoot_reveals(cx: &mut TestAppContext) {
        let shell = hidden_sidebar(cx);
        move_to(&shell, 0, 400., 300., cx);
        move_to(&shell, 16, 2., 300., cx);
        leave(&shell, 16, cx);
        move_to(&shell, 200, 1., 300., cx);
        assert!(
            out_after_the_wait(&shell, cx),
            "back at the edge after an overshoot, the pointer didn't bring the sidebar out"
        );
        put_away(&shell, cx);
        move_to(&shell, 16, 2., 300., cx);
        cx.executor().advance_clock(Duration::from_millis(16));
        shell.update(cx, |shell, cx| shell.pointer_left(cx));
        move_to(&shell, 200, 1., 300., cx);
        assert!(
            out_after_the_wait(&shell, cx),
            "back at the edge after a leave alone, the pointer didn't bring the sidebar out"
        );
    }

    #[gpui::test]
    fn a_pointer_heard_only_at_the_edge_reveals_after_an_overshoot(cx: &mut TestAppContext) {
        let shell = hidden_sidebar(cx);
        leave(&shell, 0, cx);
        move_to(&shell, 1500, 8., 300., cx);
        move_to(&shell, 8, 2., 300., cx);
        leave(&shell, 8, cx);
        move_to(&shell, 200, 1., 300., cx);
        assert!(
            out_after_the_wait(&shell, cx),
            "back at the edge after an overshoot from the page, the pointer didn't bring the \
             sidebar out"
        );
    }

    #[gpui::test]
    fn a_pointer_heard_once_at_the_edge_has_to_move_along_it_after_leaving(
        cx: &mut TestAppContext,
    ) {
        let shell = hidden_sidebar(cx);
        leave(&shell, 0, cx);
        move_to(&shell, 1500, 1., 300., cx);
        leave(&shell, 300, cx);
        move_to(&shell, 200, 0., 300., cx);
        assert!(
            !out_after_the_wait(&shell, cx),
            "a pointer jumping back to the edge from the page brought the sidebar out"
        );
    }

    #[gpui::test]
    fn a_pointer_stopped_at_the_edge_reveals_as_it_drifts(cx: &mut TestAppContext) {
        let shell = hidden_sidebar(cx);
        for x in [30., 9., 4., 1.] {
            move_to(&shell, 50, x, 300., cx);
        }
        assert!(
            !out_after_the_wait(&shell, cx),
            "a pointer coming straight in brought the sidebar out"
        );
        move_to(&shell, 300, 1., 304., cx);
        assert!(
            out_after_the_wait(&shell, cx),
            "a drift along the edge didn't bring the sidebar out"
        );
        put_away(&shell, cx);
        for x in [30., 9., 4., 1.] {
            move_to(&shell, 50, x, 300., cx);
        }
        move_to(&shell, 300, 1., 300., cx);
        leave(&shell, 100, cx);
        move_to(&shell, 400, 2., 300., cx);
        assert!(
            out_after_the_wait(&shell, cx),
            "a drift out across the edge and back didn't bring the sidebar out"
        );
    }

    #[gpui::test]
    fn a_pointer_passing_out_across_the_edge_brings_nothing_out(cx: &mut TestAppContext) {
        let shell = hidden_sidebar(cx);
        move_to(&shell, 0, 400., 300., cx);
        move_to(&shell, 16, 2., 300., cx);
        leave(&shell, 16, cx);
        cx.executor().advance_clock(super::REVEAL_BACK);
        assert!(
            !out_after_the_wait(&shell, cx),
            "a pointer gone out across the edge brought the sidebar out"
        );
        assert!(shell.read_with(cx, |shell, _| shell.reveal_wait.is_none()));
    }

    #[gpui::test]
    fn a_late_return_has_to_move_along_the_edge(cx: &mut TestAppContext) {
        let shell = hidden_sidebar(cx);
        move_to(&shell, 0, 400., 300., cx);
        move_to(&shell, 16, 2., 300., cx);
        leave(&shell, 16, cx);
        move_to(&shell, 1100, 1., 300., cx);
        assert!(
            !out_after_the_wait(&shell, cx),
            "a return 1.1 s after leaving brought the sidebar out"
        );
        move_to(&shell, 16, 1., 304., cx);
        assert!(
            out_after_the_wait(&shell, cx),
            "a move along the edge after a late return didn't bring the sidebar out"
        );
    }

    #[gpui::test]
    fn a_pointer_back_from_the_page_has_to_move_along_the_edge(cx: &mut TestAppContext) {
        let shell = hidden_sidebar(cx);
        move_to(&shell, 0, 2., 300., cx);
        move_to(&shell, 16, 8., 300., cx);
        leave(&shell, 16, cx);
        move_to(&shell, 50, 2., 300., cx);
        assert!(
            !out_after_the_wait(&shell, cx),
            "a pointer back from the page brought the sidebar out"
        );
    }

    #[gpui::test]
    fn a_return_passing_on_in_brings_nothing_out(cx: &mut TestAppContext) {
        let shell = hidden_sidebar(cx);
        move_to(&shell, 0, 400., 300., cx);
        move_to(&shell, 16, 2., 300., cx);
        leave(&shell, 16, cx);
        move_to(&shell, 200, 1., 300., cx);
        move_to(&shell, 50, 30., 300., cx);
        assert!(
            !out_after_the_wait(&shell, cx),
            "a pointer passing on in through the edge brought the sidebar out"
        );
    }

    #[gpui::test]
    fn a_leave_with_the_sidebar_out_leaves_nothing_behind(cx: &mut TestAppContext) {
        let shell = hidden_sidebar(cx);
        shell.update(cx, |shell, _| shell.sidebar_hidden = false);
        move_to(&shell, 0, 400., 300., cx);
        move_to(&shell, 16, 2., 300., cx);
        leave(&shell, 16, cx);
        shell.update(cx, |shell, _| shell.sidebar_hidden = true);
        move_to(&shell, 200, 1., 300., cx);
        assert!(
            !out_after_the_wait(&shell, cx),
            "a leave while the sidebar was docked counted after it hid"
        );
        move_to(&shell, 16, 1., 304., cx);
        assert!(out_after_the_wait(&shell, cx), "the edge didn't reveal");
        move_to(&shell, 16, 2., 310., cx);
        leave(&shell, 16, cx);
        move_to(&shell, 200, 1., 310., cx);
        assert!(
            out_after_the_wait(&shell, cx),
            "the revealed sidebar went away"
        );
        put_away(&shell, cx);
        move_to(&shell, 16, 1., 310., cx);
        assert!(
            !out_after_the_wait(&shell, cx),
            "a leave while the sidebar was out counted after it went away"
        );
    }

    #[cfg(target_os = "linux")]
    #[gpui::test]
    fn a_pointer_back_from_a_band_drag_leaves_the_sidebar_hidden(cx: &mut TestAppContext) {
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(Rc::new(Recorder::default()), cx));
        shell.update(cx, |shell, cx| {
            shell.sidebar_hidden = true;
            cx.notify();
        });
        cx.run_until_parked();
        cx.simulate_mouse_move(point(px(1.), px(300.)), None, Modifiers::none());
        cx.simulate_mouse_down(
            point(px(1.), px(300.)),
            MouseButton::Left,
            Modifiers::none(),
        );
        cx.simulate_event(gpui::MouseExitEvent {
            position: point(px(1.), px(300.)),
            pressed_button: Some(MouseButton::Left),
            modifiers: Modifiers::none(),
        });
        cx.simulate_mouse_up(
            point(px(1.), px(300.)),
            MouseButton::Left,
            Modifiers::none(),
        );
        cx.executor().advance_clock(Duration::from_millis(300));
        cx.simulate_mouse_move(point(px(2.), px(300.)), None, Modifiers::none());
        cx.executor().advance_clock(super::REVEAL_WAIT * 2);
        cx.run_until_parked();
        assert!(
            !shell.read_with(cx, |shell, _| shell.revealed),
            "the pointer back from a drag of the window's edge brought the sidebar out"
        );
    }

    fn edge_window<'a>(
        cx: &'a mut TestAppContext,
    ) -> (Entity<Shell>, Rc<Recorder>, &'a mut VisualTestContext) {
        let host = Rc::new(Recorder::default());
        let shell_host = host.clone();
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(shell_host, cx));
        cx.simulate_resize(size(px(1000.), px(600.)));
        shell.update(cx, |shell, cx| {
            let space = (1, "Space".into(), None, 1, "".into(), "".into(), "".into());
            shell.set_spaces(vec![space], cx);
            shell.set_space(1, cx);
            shell.set_tabs(
                1,
                Vec::new(),
                vec![11, 12],
                Vec::new(),
                Folders::default(),
                cx,
            );
            shell.set_selected(12, cx);
        });
        draw(&shell, cx);
        (shell, host, cx)
    }

    fn takes_edge(shell: &Entity<Shell>, cx: &mut VisualTestContext, x: f32, y: f32) -> bool {
        let at = point(px(x), px(y));
        cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
        let took = shell.read_with(cx, |shell, _| shell.resize.is_some());
        cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        took
    }

    #[gpui::test]
    fn the_edge_takes_10_of_a_rows_side(cx: &mut TestAppContext) {
        let (shell, host, cx) = edge_window(cx);
        let y = shell.read_with(cx, |shell, _| row_y(shell, 11));
        host.take();
        assert!(
            takes_edge(&shell, cx, SIDEBAR_WIDTH - 9., y),
            "a press 9 in from the sidebar's edge didn't take the edge"
        );
        assert!(
            !host.take().contains(&"select 11".to_string()),
            "a press 9 in from the sidebar's edge selected the row's tab"
        );
        assert_eq!(shell.read_with(cx, |shell, _| shell.width()), SIDEBAR_WIDTH);
        assert!(
            !takes_edge(&shell, cx, SIDEBAR_WIDTH - 11., y),
            "a press 11 in from the sidebar's edge took the edge"
        );
        assert!(
            host.take().contains(&"select 11".to_string()),
            "a click 11 in from the sidebar's edge didn't select the row's tab"
        );
    }

    #[gpui::test]
    fn the_edge_leaves_the_buttons_their_plates(cx: &mut TestAppContext) {
        let (shell, _, cx) = edge_window(cx);
        let header = WINDOW_BUTTON_Y;
        assert!(!takes_edge(&shell, cx, SIDEBAR_WIDTH - 11., header));
        assert!(takes_edge(&shell, cx, SIDEBAR_WIDTH - 9., header));
        let foot = 600. - FOOTER_HEIGHT / 2.;
        assert!(!takes_edge(
            &shell,
            cx,
            SIDEBAR_WIDTH - PLUS_INSET - 1.,
            foot
        ));
        assert!(takes_edge(
            &shell,
            cx,
            SIDEBAR_WIDTH - PLUS_INSET + 1.,
            foot
        ));
    }

    #[gpui::test]
    fn a_drag_from_the_edge_let_go_over_a_close_button_closes_nothing(cx: &mut TestAppContext) {
        let (shell, host, cx) = edge_window(cx);
        let y = shell.read_with(cx, |shell, _| row_y(shell, 12));
        cx.simulate_mouse_down(
            point(px(SIDEBAR_WIDTH - 5.), px(y)),
            MouseButton::Left,
            Modifiers::none(),
        );
        let over_close = point(px(SIDEBAR_MIN - 24.), px(y));
        cx.simulate_mouse_move(over_close, Some(MouseButton::Left), Modifiers::none());
        host.take();
        cx.simulate_mouse_up(over_close, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
        assert!(
            !host.take().iter().any(|call| call.starts_with("close")),
            "a drag from the edge let go over a close button closed something"
        );
        assert_eq!(
            shell.read_with(cx, |shell, _| shell.sidebar_width),
            SIDEBAR_MIN
        );
    }

    #[gpui::test]
    fn on_the_right_the_edge_is_the_sidebars_left_10(cx: &mut TestAppContext) {
        let (shell, host, cx) = edge_window(cx);
        cx.update(|_, cx| {
            cx.set_global(SidebarRight(true));
            cx.refresh_windows();
        });
        draw(&shell, cx);
        let (x, y) = shell.read_with(cx, |shell, _| (shell.column_x(), row_y(shell, 11)));
        host.take();
        assert!(
            takes_edge(&shell, cx, x + 9., y),
            "a press 9 in didn't take the edge"
        );
        assert!(
            !takes_edge(&shell, cx, x + 11., y),
            "a press 11 in took the edge"
        );
        assert!(host.take().contains(&"select 11".to_string()));
    }

    fn revealed_window<'a>(
        cx: &'a mut TestAppContext,
    ) -> (Entity<Shell>, &'a mut VisualTestContext, VisualTestContext) {
        let host = Rc::new(Recorder::default());
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(host, cx));
        cx.simulate_resize(size(px(1000.), px(600.)));
        let reveal = shell.clone();
        let window = cx.update(|_, cx| {
            let wide = REVEAL_INSET + SIDEBAR_WIDTH;
            let bounds = Bounds::new(point(px(0.), px(0.)), size(px(wide), px(600.)));
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            };
            cx.open_window(options, |_, cx| cx.new(|_| Reveal(reveal)))
                .unwrap()
        });
        shell.update(cx, |shell, cx| {
            let space = (1, "Space".into(), None, 1, "".into(), "".into(), "".into());
            shell.set_spaces(vec![space], cx);
            shell.set_space(1, cx);
            shell.set_tabs(
                1,
                Vec::new(),
                vec![2, 3],
                Vec::new(),
                Folders::default(),
                cx,
            );
            shell.set_selected(2, cx);
            shell.run_for_page(super::super::Command::ToggleSidebar, cx);
            shell.sidebar_motion = None;
            shell.option_tapped(cx);
            shell.revealed_by_option = false;
            shell.reveal_motion = None;
            cx.notify();
        });
        cx.run_until_parked();
        let panel = VisualTestContext::from_window(window.into(), cx.deref_mut());
        (shell, cx, panel)
    }

    #[gpui::test]
    fn the_revealed_panels_edge_drags_the_width_and_keeps_it_out(cx: &mut TestAppContext) {
        let (shell, cx, mut panel) = revealed_window(cx);
        assert!(
            shell.read_with(cx, |shell, _| shell.revealed),
            "⌥ left it in"
        );
        let page = shell.read_with(cx, |shell, _| shell.card_left());
        let edge = REVEAL_INSET + SIDEBAR_WIDTH - 5.;
        panel.simulate_mouse_down(
            point(px(edge), px(300.)),
            MouseButton::Left,
            Modifiers::none(),
        );
        panel.run_until_parked();
        let (resizing, window) = shell.read_with(&panel, |shell, _| {
            (shell.resize.is_some(), shell.reveal_window)
        });
        assert!(
            resizing,
            "a press 5 in from the panel's edge didn't take its edge"
        );
        assert_eq!(
            window,
            REVEAL_INSET + SIDEBAR_MAX,
            "the panel's window didn't widen for the drag"
        );
        panel.simulate_mouse_move(
            point(px(edge + 100.), px(300.)),
            Some(MouseButton::Left),
            Modifiers::none(),
        );
        assert_eq!(
            shell.read_with(&panel, |shell, _| shell.width()),
            SIDEBAR_WIDTH + 100.
        );
        shell.update(&mut panel, |shell, cx| {
            shell.pointer_at(900., cx);
            shell.pointer_at(f32::MAX, cx);
        });
        panel.simulate_mouse_move(
            point(px(20.), px(300.)),
            Some(MouseButton::Left),
            Modifiers::none(),
        );
        panel.run_until_parked();
        let (out, hidden, width, moving, card) = shell.read_with(&panel, |shell, _| {
            (
                shell.revealed,
                shell.sidebar_hidden,
                shell.width(),
                shell.page_moving_told,
                shell.card_left(),
            )
        });
        assert!(out, "the panel went while its edge was dragged");
        assert!(hidden, "the drag docked the sidebar");
        assert_eq!(
            width, SIDEBAR_MIN,
            "past the narrowest the panel didn't stop there"
        );
        assert!(!moving, "the panel's drag told the core the page moves");
        assert_eq!(card, page, "the panel's drag moved the page");
        panel.simulate_mouse_up(
            point(px(20.), px(300.)),
            MouseButton::Left,
            Modifiers::none(),
        );
        panel.run_until_parked();
        let (out, width) =
            shell.read_with(&panel, |shell, _| (shell.revealed, shell.sidebar_width));
        assert_eq!(
            width, SIDEBAR_MIN,
            "the docked sidebar's width isn't the panel's"
        );
        assert!(!out, "let go with the pointer gone, the panel stayed");
    }

    #[gpui::test]
    fn let_go_over_the_panel_it_stays_out(cx: &mut TestAppContext) {
        let (shell, _, mut panel) = revealed_window(cx);
        let edge = REVEAL_INSET + SIDEBAR_WIDTH - 5.;
        panel.simulate_mouse_down(
            point(px(edge), px(300.)),
            MouseButton::Left,
            Modifiers::none(),
        );
        let to = point(px(edge + 50.), px(300.));
        panel.simulate_mouse_move(to, Some(MouseButton::Left), Modifiers::none());
        shell.update(&mut panel, |shell, cx| shell.pointer_at(edge + 40., cx));
        panel.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
        panel.run_until_parked();
        let (out, width, window) = shell.read_with(&panel, |shell, _| {
            (shell.revealed, shell.sidebar_width, shell.reveal_window)
        });
        assert!(out, "let go over the panel, it went");
        assert_eq!(width, SIDEBAR_WIDTH + 50.);
        assert_eq!(
            window,
            REVEAL_INSET + SIDEBAR_WIDTH + 50.,
            "its window didn't end at its edge"
        );
    }
}
