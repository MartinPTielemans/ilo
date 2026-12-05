use std::time::Instant;
use std::{cell::RefCell, collections::HashMap, rc::Rc};

use crate::command_bar::PLACEHOLDER_TEXT;
use crate::elevation::Level;
use crate::palette::Ground;
use crate::site_controls::Place;

use gpui::{
    App, Bounds, ClickEvent, Context, DispatchPhase, Div, Hsla, MouseButton, MouseDownEvent,
    MouseUpEvent, NavigationDirection, Pixels, Point, SharedString, Stateful, Window, canvas, div,
    point, prelude::*, px, size, svg,
};

use super::{
    CONTROLS_GAP, CONTROLS_GLYPH, CONTROLS_INSET, CONTROLS_PLATE, CONTROLS_SIDEBAR_GLYPH,
    CONTROLS_TOP, Command, HAIRLINE, HeldNav, NAV, NAV_HOVERED, NAV_INACTIVE, NAV_PRESS_SCALE,
    NAV_RADIUS, PLATE_INSET, PLATE_RADIUS, SECONDARY, Shell, Swapped, TILE_HOVERED, TOOLS_FADE,
    Translation, URL_BUTTON_GLYPH, URL_BUTTON_INSET, URL_BUTTON_SIZE, URL_FIELD, URL_FIELD_HEIGHT,
    URL_FIELD_TEXT_X, URL_FIELD_TOP, WINDOW_BUTTONS,
    access::Accessible,
    beside::AtRest,
    commands::BAR_COMMANDS,
    drag::held_depth,
    fade_at, host,
    scaled::scaled_from_middle,
    swap::{CHECK, LINK},
    user_keys,
};
use crate::tooltip::{Anchor, Tip};

#[derive(Clone, Copy)]
pub(super) enum TipSide {
    Under,
    Beside,
}

use crate::passwords::Key;
use crate::tokens::shell::header::KEY_GAP;
use crate::tokens::shell::header::KEY_GLYPH;
use crate::tokens::shell::header::KEY_REACH;
use crate::tokens::shell::header::SITE_CONTROLS_END;
use crate::tokens::shell::header::TOOL_PITCH;
use crate::tokens::shell::header::URL_PLACEHOLDER;
use crate::tokens::shell::{ICON_INK, WINDOW_BUTTON_SIZE};
use crate::tokens::text;

impl Shell {
    pub(super) fn field_tab(&self) -> u64 {
        match self.task_area {
            Some(_) => self.task_page_live().unwrap_or(0),
            None => self.selected,
        }
    }

    fn nav_button(
        &self,
        x: f32,
        icon: &'static str,
        command: Command,
        enabled: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let color = self.nav_glyph(enabled);
        let side = match command {
            Command::ToggleSidebar => CONTROLS_SIDEBAR_GLYPH,
            _ => CONTROLS_GLYPH,
        };
        let glyph = match matches!(command, Command::Reload | Command::Stop) {
            true => self
                .swaps
                .glyph(Swapped::Reload(self.field_tab()), icon, side, color, cx),
            false => svg()
                .path(icon)
                .size(px(side))
                .text_color(color)
                .into_any_element(),
        };
        let button = div()
            .id(command.name())
            .absolute()
            .left(px(x))
            .top(px(CONTROLS_TOP))
            .size(px(CONTROLS_PLATE))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(NAV_RADIUS))
            .block_mouse_except_scroll();
        let name = self.button_name(command).unwrap_or(command.name());
        let button = button.when(self.a11y, |button| {
            button
                .button_named(name)
                .a11y_synthetic_children(move |builder| {
                    if !enabled {
                        builder.parent_node().set_disabled();
                    }
                })
        });
        let lists = matches!(command, Command::Back | Command::Forward);
        let button = self
            .with_tooltip(button, command, TipSide::Under, cx)
            .when(enabled, |button| {
                button
                    .hover(|style| style.bg(self.palette.plate(NAV_HOVERED)))
                    .on_click(cx.listener(move |shell, event: &ClickEvent, _, cx| {
                        shell.click_nav(command, event.modifiers(), cx)
                    }))
                    .on_aux_click(cx.listener(move |shell, event: &ClickEvent, _, cx| {
                        if let ClickEvent::Mouse(click) = event
                            && click.up.button == MouseButton::Middle
                        {
                            shell.open_history(command, cx)
                        }
                    }))
            })
            .when(enabled && command != Command::ToggleSidebar, |button| {
                let release = |shell: &mut Shell,
                               _: &MouseUpEvent,
                               _: &mut Window,
                               cx: &mut Context<Shell>| {
                    shell.release_nav();
                    shell.let_go_nav(cx)
                };
                button
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |shell, event: &MouseDownEvent, _, cx| {
                            shell.hold_nav(x, command, cx);
                            shell.press_nav(command, event.position, cx)
                        }),
                    )
                    .on_mouse_up(MouseButton::Left, cx.listener(release))
                    .on_mouse_up_out(MouseButton::Left, cx.listener(release))
            })
            .when(
                matches!(command, Command::Reload | Command::Stop),
                |button| {
                    button.on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |shell, event: &MouseDownEvent, _, cx| {
                            shell.reload_menu(event.position, cx)
                        }),
                    )
                },
            )
            .when(enabled && lists, |button| {
                button.on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |shell, event: &MouseDownEvent, _, cx| {
                        shell.ask_history(command == Command::Forward, event.position, cx)
                    }),
                )
            })
            .child(glyph);
        scaled_from_middle(button, self.nav_scale(x, cx.background_executor().now()))
    }

    fn hold_nav(&mut self, x: f32, command: Command, cx: &mut Context<Self>) {
        let pressed = cx.background_executor().now();
        self.held_nav = Some(HeldNav {
            x,
            command,
            pressed,
            let_go: None,
            drawn_in: false,
        });
        cx.notify();
    }

    pub(super) fn let_go_nav(&mut self, cx: &mut Context<Self>) {
        if let Some(held) = self.held_nav.as_mut().filter(|held| held.let_go.is_none()) {
            held.let_go = Some(cx.background_executor().now());
            cx.notify();
        }
    }

    pub(super) fn nav_scale(&self, x: f32, now: Instant) -> f32 {
        let Some(held) = self.held_nav.as_ref().filter(|held| held.x == x) else {
            return 1.;
        };
        1. - (1. - NAV_PRESS_SCALE) * held_depth(held.pressed, held.let_go, now)
    }

    pub(super) fn step_held_nav(&mut self, window: &mut Window, cx: &App) {
        let Some(held) = &mut self.held_nav else {
            return;
        };
        let name = held.command.name();
        match (
            held.let_go,
            held_depth(held.pressed, held.let_go, cx.background_executor().now()),
        ) {
            (Some(_), 0.) => {
                log!("browser: nav {name} at rest drawn");
                self.held_nav = None;
            }
            (None, 1.) if !held.drawn_in => {
                held.drawn_in = true;
                log!("browser: nav {name} pressed drawn");
            }
            (None, 1.) => {}
            _ => window.request_animation_frame(),
        }
    }

    pub(super) fn with_tooltip(
        &self,
        button: Stateful<Div>,
        command: Command,
        side: TipSide,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let button = button.on_hover(cx.listener(move |shell, hovered: &bool, window, cx| {
            shell.hover_button(command, side, *hovered, window.mouse_position(), cx)
        }));
        self.with_tip_frame(button, command, cx)
    }

    pub(super) fn with_tip_frame(
        &self,
        button: Stateful<Div>,
        command: Command,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        button
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |shell, _, _, cx| {
                    shell.tip_pressed.set(Some(command.name()));
                    shell.browser.tooltip(None, cx)
                }),
            )
            .child(self.button_frame(command.name()))
    }

    pub(super) fn button_frame(&self, key: &'static str) -> impl IntoElement + use<> {
        let frames = self.button_frames.clone();
        canvas(
            move |bounds, _, _| {
                frames.borrow_mut().insert(key, bounds);
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full()
    }

    pub(super) fn hover_button(
        &self,
        command: Command,
        side: TipSide,
        hovered: bool,
        pointer: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let busy = self.dragging().is_some() || self.menu_row.is_some();
        let frame = self.button_frames.borrow().get(command.name()).copied();
        if self.tip_pressed.get() == Some(command.name()) {
            if frame.is_some_and(|frame| frame.contains(&pointer)) {
                return;
            }
            self.tip_pressed.set(None);
        }
        let tip = (hovered && !busy)
            .then(|| self.button_name(command))
            .flatten()
            .zip(frame)
            .map(|(name, frame)| {
                let keys = user_keys(cx)
                    .chips(command)
                    .into_iter()
                    .map(Into::into)
                    .collect();
                let anchor = match side {
                    TipSide::Under => Anchor::under(frame, self.viewport),
                    TipSide::Beside => Anchor::beside(frame, self.viewport, self.right),
                };
                (
                    Tip {
                        text: name.into(),
                        keys,
                        detail: SharedString::default(),
                    },
                    anchor,
                )
            });
        self.hover_tip(tip, cx);
    }

    pub(super) fn button_name(&self, command: Command) -> Option<&'static str> {
        match command {
            Command::ToggleSidebar if self.sidebar_hidden => Some("Lock Sidebar"),
            Command::ToggleSidebar => Some("Hide Sidebar"),
            Command::ViewLibrary => Some("View Library"),
            Command::ViewDownloads => Some("View Downloads"),
            Command::TranslatePage
                if self.translations.get(&self.field_tab()) == Some(&Translation::Translated) =>
            {
                Some("Translated")
            }
            _ => (BAR_COMMANDS.iter())
                .find(|&&(_, each, _)| each == command)
                .map(|&(name, ..)| name),
        }
    }

    pub fn set_window_main(&mut self, main: bool, cx: &mut Context<Self>) {
        if self.window_main != main {
            self.window_main = main;
            cx.notify();
        }
    }

    pub(super) fn nav_glyph(&self, enabled: bool) -> Hsla {
        match (self.window_main, enabled) {
            (false, _) => self.palette.faint(NAV_INACTIVE),
            (true, true) => self.palette.glyph(ICON_INK),
            (true, false) => self.palette.glyph(self.palette.tertiary()),
        }
    }

    pub(super) fn nav_buttons(&self, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        let dimmed = !self.window_main;
        if self.nav_dimmed_drawn.replace(Some(dimmed)) != Some(dimmed) {
            log!("browser: nav glyphs dimmed {dimmed}");
        }
        let page = self.page(self.field_tab());
        let [sidebar, back, forward, reload_x] =
            nav_places(self.width(), self.full_screen, self.right);
        let reload = match page.loading {
            true => (reload_x, reload_glyph(true), Command::Stop, true),
            false => (
                reload_x,
                reload_glyph(false),
                Command::Reload,
                self.field_tab() != 0,
            ),
        };
        if self.reload_drawn.replace(Some(reload.2)) != Some(reload.2) {
            log!("browser: nav shows {}", reload.2.name());
        }
        if self.back_drawn.replace(Some(page.can_go_back)) != Some(page.can_go_back) {
            log!(
                "browser: nav back drawn {}",
                if page.can_go_back { "on" } else { "dimmed" }
            );
        }
        let buttons = [
            (
                sidebar,
                match self.right {
                    true => "icons/nav-sidebar-right.svg",
                    false => "icons/nav-sidebar.svg",
                },
                Command::ToggleSidebar,
                true,
            ),
            (
                back,
                "icons/arrow-left.svg",
                Command::Back,
                page.can_go_back,
            ),
            (
                forward,
                "icons/arrow-right.svg",
                Command::Forward,
                page.can_go_forward,
            ),
            reload,
        ];
        buttons
            .into_iter()
            .filter_map(|(x, icon, command, enabled)| Some((x?, icon, command, enabled)))
            .map(|(x, icon, command, enabled)| {
                self.nav_button(x, icon, command, enabled, cx)
                    .into_any_element()
            })
            .collect()
    }

    pub(super) fn navigate_listener(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let shell = cx.weak_entity();
        canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                    let MouseButton::Navigate(direction) = event.button else {
                        return;
                    };
                    if phase != DispatchPhase::Bubble {
                        return;
                    }
                    let back = direction == NavigationDirection::Back;
                    shell
                        .update(cx, |shell, cx| shell.navigate(back, window, cx))
                        .ok();
                });
            },
        )
        .absolute()
        .size_0()
    }

    pub(super) fn url_field_bounds(&self) -> Option<Bounds<Pixels>> {
        let docked = !self.page_fullscreen && !self.sidebar_hidden && self.sidebar_motion.is_none();
        (docked && self.library.is_none()).then(|| self.field_frame())
    }

    pub(super) fn field_frame(&self) -> Bounds<Pixels> {
        Bounds::new(
            point(px(self.column_x() + PLATE_INSET), px(URL_FIELD_TOP)),
            size(px(self.field_width()), px(URL_FIELD_HEIGHT)),
        )
    }

    pub(super) fn field_width(&self) -> f32 {
        self.width() - 2. * PLATE_INSET
    }

    fn site_controls_end(&self) -> f32 {
        let (shown, overflow) = self.shown_actions();
        match shown + overflow as usize {
            0 => SITE_CONTROLS_END,
            places => URL_BUTTON_INSET + places as f32 * URL_BUTTON_SIZE,
        }
    }

    pub(super) fn site_controls(&mut self, cx: &mut Context<Self>) {
        if self.field_tab() == 0 {
            return;
        }
        let place = match self.url_field_bounds() {
            Some(field) => {
                let left = field.right() - px(self.site_controls_end() + URL_BUTTON_SIZE);
                let button = Bounds::new(
                    point(left, field.top() + px(URL_BUTTON_INSET)),
                    size(px(URL_BUTTON_SIZE), px(URL_BUTTON_SIZE)),
                );
                Place::Button { field, button }
            }
            None => Place::Corner(point(px(self.card_corner() + PLATE_INSET), px(PLATE_INSET))),
        };
        let extensions = self.site_controls_extensions();
        let profiles = self.site_controls_profiles();
        let tab = self.field_tab();
        let favicon = self.tabs.get(&tab).and_then(|tab| tab.favicon.clone());
        self.browser
            .site_controls(tab, place, self.viewport, favicon, extensions, profiles, cx);
    }

    pub(super) fn site_controls_profiles(&self) -> Option<crate::site_controls::Profiles> {
        if self.private || self.blank || self.little.is_some() || self.profiles.len() < 2 {
            return None;
        }
        let current = self.shown_space()?.profile;
        let name = (self.profiles.iter())
            .find(|(id, _)| *id == current)?
            .1
            .clone();
        let others = (self.profiles.iter())
            .filter(|(id, _)| *id != current)
            .map(|(id, name)| (*id, name.clone(), self.users_space_in(*id).is_some()))
            .collect();
        Some(crate::site_controls::Profiles { name, others })
    }

    fn users_space_in(&self, profile: u64) -> Option<u64> {
        (self.spaces.iter())
            .find(|space| space.profile == profile && space.agent.is_empty())
            .map(|space| space.id)
    }

    pub fn open_in_profile(&mut self, tab: u64, profile: u64, cx: &mut Context<Self>) {
        let url = self.page(tab).url.clone();
        let Some(space) = self.users_space_in(profile) else {
            return;
        };
        self.show_space(space, cx);
        self.browser.open_page(&url, cx);
    }

    pub fn new_space_in_profile(&mut self, profile: u64, cx: &mut Context<Self>) {
        self.new_space_from(None, Some(profile), cx);
    }

    pub(super) fn new_space(&mut self, cx: &mut Context<Self>) {
        self.new_space_from(None, None, cx)
    }

    pub(super) fn new_space_with(&mut self, tab: Option<u64>, cx: &mut Context<Self>) {
        self.new_space_from(tab, None, cx)
    }

    fn new_space_from(&mut self, tab: Option<u64>, profile: Option<u64>, cx: &mut Context<Self>) {
        if self.one_space() {
            return;
        }
        let name = format!("Space {}", self.spaces.len() + 1);
        let shown = self.shown_space();
        let profile = profile.unwrap_or_else(|| shown.map_or(0, |space| space.profile));
        let after = shown
            .filter(|space| space.agent.is_empty())
            .map_or(0, |space| space.id);
        let space = self.browser.create_space(&name, profile, after, cx);
        log!("browser: create space {space} {name}");
        if let Some(tab) = tab {
            self.send_to_space(tab, space, false, cx);
        }
        self.show_space(space, cx);
    }

    fn field_tool(&self, id: &'static str, end: f32) -> gpui::Stateful<gpui::Div> {
        div()
            .id(id)
            .opacity(self.tools_opacity())
            .absolute()
            .top(px(URL_BUTTON_INSET))
            .right(px(end))
            .size(px(URL_BUTTON_SIZE))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(NAV_RADIUS))
    }

    pub(super) fn url_field_words(&self, url: &str, cx: &App) -> (SharedString, Hsla) {
        if let Some(title) = self.thread_title_shown() {
            return (title, self.palette.text(SECONDARY).into());
        }
        let shown = match self.task_area {
            Some(_) => 1.,
            None => self.empty_opacity(cx.background_executor().now()),
        };
        self.url_words(self.field_tab(), url, shown)
    }

    pub(super) fn thread_title_shown(&self) -> Option<SharedString> {
        if self.task_area.is_none() || self.field_tab() != 0 {
            return None;
        }
        let title = &self.task_card_shown()?.title;
        (!title.trim().is_empty()).then(|| title.clone())
    }

    pub(super) fn url_words(&self, tab: u64, url: &str, shown: f32) -> (SharedString, Hsla) {
        if tab == 0 {
            let mut color = self.palette.gray(URL_PLACEHOLDER);
            color.a *= shown;
            return (PLACEHOLDER_TEXT.into(), color);
        }
        let words = match self.extension_name(url) {
            Some(name) => name,
            None if crate::boards::id_in(url).is_some() => "Board".into(),
            None if self.page(tab).developer_mode => url.to_string().into(),
            None => host(url).to_string().into(),
        };
        (words, self.palette.text(SECONDARY).into())
    }

    pub(super) fn url_field(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let url = self.url(self.field_tab());
        let (words, color) = self.url_field_words(&url, cx);
        if *self.url_field_drawn.borrow() != words {
            if self.thread_title_shown().is_some() {
                log!("browser: url field (a thread's title)");
            } else if crate::agents::sign_in::quiet(self.field_tab()) {
                log!("browser: url field (a sign-in's page)");
            } else {
                log!("browser: url field {words}");
            }
            self.url_field_drawn.replace(words.clone());
        }
        let actions = self.action_buttons(cx);
        let buttons_width = actions.len() as f32 * URL_BUTTON_SIZE;
        let live = self.tools_live();
        let tools = self.tools_shown() && !url.is_empty();
        let end = self.site_controls_end();
        let copy = tools.then(|| {
            let button = self.field_tool("copy-url", end + TOOL_PITCH);
            let button = button.when(self.a11y, |button| button.button_named("Copy URL"));
            self.with_tooltip(button, Command::CopyUrl, TipSide::Under, cx)
                .when(live, |button| {
                    button
                        .block_mouse_except_scroll()
                        .hover(|style| style.bg(self.palette.plate(NAV_HOVERED)))
                        .on_click(cx.listener(|shell, _, _, cx| shell.copy_url_from_button(cx)))
                })
                .child(self.swaps.glyph(
                    Swapped::CopyUrl,
                    if self.url_copied.is_some() {
                        CHECK
                    } else {
                        LINK
                    },
                    URL_BUTTON_GLYPH,
                    self.palette.glyph(NAV).into(),
                    cx,
                ))
        });
        let site_controls = tools.then(|| {
            self.field_tool("site-controls", end)
                .when(self.a11y, |button| {
                    button
                        .button_named("Site Controls")
                        .pressed_by_mouse_down(true, false)
                })
                .when(live, |button| {
                    button
                        .block_mouse_except_scroll()
                        .hover(|style| style.bg(self.palette.plate(NAV_HOVERED)))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|shell, _, _, cx| {
                                cx.stop_propagation();
                                shell.run(Command::SiteControls, "sidebar", cx);
                            }),
                        )
                })
                .child(
                    svg()
                        .path("icons/sliders-horizontal.svg")
                        .size(px(URL_BUTTON_GLYPH))
                        .text_color(self.palette.glyph(NAV)),
                )
        });
        let devtools = (tools && self.page(self.field_tab()).developer_mode).then(|| {
            let button = self.field_tool("devtools", end + 2. * TOOL_PITCH);
            let button = button.when(self.a11y, |button| button.button_named("Developer Tools"));
            self.with_tooltip(button, Command::DevTools, TipSide::Under, cx)
                .when(live, |button| {
                    button
                        .block_mouse_except_scroll()
                        .hover(|style| style.bg(self.palette.plate(NAV_HOVERED)))
                        .on_click(cx.listener(|shell, _, _, cx| {
                            shell.run(Command::DevTools, "sidebar", cx)
                        }))
                })
                .child(
                    svg()
                        .path(DEVTOOLS_GLYPH)
                        .size(px(URL_BUTTON_GLYPH))
                        .text_color(self.palette.glyph(NAV)),
                )
        });
        let slots = if self.page(self.field_tab()).developer_mode {
            3.
        } else {
            2.
        };
        let leaf_end = end + slots * TOOL_PITCH;
        let leaf = self.battery_saver.map(|_| {
            let drawn = self.battery_leaf_drawn.clone();
            let frame = crate::draws_logged().then(|| {
                canvas(
                    move |bounds, _, _| {
                        if drawn.replace(Some(bounds)) != Some(bounds) {
                            let (origin, size) = (bounds.origin, bounds.size);
                            log!(
                                "browser: battery saver leaf at {} {} {} {}",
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
            self.field_tool("battery-saver", leaf_end)
                .opacity(1.)
                .when(self.a11y, |button| button.button_named("Battery Saver"))
                .block_mouse_except_scroll()
                .hover(|style| style.bg(self.palette.plate(NAV_HOVERED)))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|shell, _, _, cx| {
                        cx.stop_propagation();
                        shell.show_battery_notice(cx);
                    }),
                )
                .child(
                    svg()
                        .path("icons/leaf.svg")
                        .size(px(URL_BUTTON_GLYPH))
                        .text_color(self.palette.glyph(1.)),
                )
                .children(frame)
        });
        let engine = self.engine_mark(self.field_tab());
        let key = (self.field_tab() != 0)
            .then(|| self.keys.get(&self.field_tab()).copied())
            .flatten();
        let key = key.map(|key| {
            div()
                .id("key")
                .flex_none()
                .ml(px(KEY_GAP - KEY_REACH))
                .p(px(KEY_REACH))
                .when(self.a11y, |button| button.button_named("Passwords"))
                .rounded(px(NAV_RADIUS))
                .hover(|style| style.bg(self.palette.plate(NAV_HOVERED)))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |shell, _, _, cx| {
                        cx.stop_propagation();
                        shell.key_clicked(key, cx);
                    }),
                )
                .relative()
                .child(self.key_glyph())
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .child(key_frame(self.button_frames.clone())),
                )
        });
        let translate = self.translate_mark(cx);
        let text_end = match tools {
            true if devtools.is_some() => end + 2. * TOOL_PITCH + URL_BUTTON_SIZE,
            true => end + TOOL_PITCH + URL_BUTTON_SIZE,
            false if actions.is_empty() => URL_FIELD_TEXT_X - PLATE_INSET,
            false => URL_BUTTON_INSET + buttons_width,
        };
        let text_end = match leaf {
            Some(_) => text_end.max(leaf_end + URL_BUTTON_SIZE),
            None => text_end,
        };
        let field = div().id("url-field").when(self.a11y, |field| {
            field
                .button_named(words.clone())
                .a11y_synthetic_children(|builder| {
                    builder.parent_node().set_role_description("address")
                })
        });
        field
            .absolute()
            .top(px(URL_FIELD_TOP))
            .left(px(PLATE_INSET))
            .w(px(self.field_width()))
            .h(px(URL_FIELD_HEIGHT))
            .flex()
            .items_center()
            .pl(px(URL_FIELD_TEXT_X - PLATE_INSET))
            .pr(px(text_end))
            .rounded(px(PLATE_RADIUS))
            .block_mouse_except_scroll()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|shell, _, _, cx| shell.pressed_bar_target(cx)),
            )
            .on_click(cx.listener(|shell, _, _, cx| {
                shell.clicked_bar_target(Command::EditUrl, "sidebar", cx)
            }))
            .bg(self.palette.ground_plate(Ground::Field, URL_FIELD))
            .hover(|style| style.bg(self.palette.ground_plate(Ground::Field, TILE_HOVERED)))
            .text_size(px(text::BODY))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(PLATE_RADIUS))
                    .border(px(HAIRLINE))
                    .border_color(Level::Resting.rim_in(&self.palette)),
            )
            .child(
                div()
                    .min_w(px(0.))
                    .truncate()
                    .text_color(color)
                    .child(words),
            )
            .children(engine)
            .children(key)
            .children(translate)
            .children(leaf)
            .children(devtools)
            .children(copy)
            .children(site_controls)
            .children(actions)
    }

    pub(super) fn field_part_at(&self, x: f32) -> AtRest {
        let width = self.field_width();
        let (shown, overflow) = self.shown_actions();
        let actions = (shown + overflow as usize) as f32 * URL_BUTTON_SIZE;
        if actions > 0. && x >= width - URL_BUTTON_INSET - actions {
            return AtRest::Action;
        }
        let tools =
            self.tools_shown() && self.tools_live() && !self.url(self.field_tab()).is_empty();
        let button = |end: f32| (width - end - URL_BUTTON_SIZE..width - end).contains(&x);
        let developer = self.page(self.field_tab()).developer_mode;
        match tools {
            true if button(self.site_controls_end()) => AtRest::SiteControls,
            true if button(self.site_controls_end() + TOOL_PITCH) => AtRest::CopyUrl,
            true if developer && button(self.site_controls_end() + 2. * TOOL_PITCH) => {
                AtRest::DevTools
            }
            _ => AtRest::Field,
        }
    }

    pub fn set_key(&mut self, tab: u64, key: Option<Key>, cx: &mut Context<Self>) {
        let changed = match key {
            Some(key) => self.keys.insert(tab, key) != Some(key),
            None => self.keys.remove(&tab).is_some(),
        };
        if changed && tab == self.field_tab() {
            cx.notify();
        }
    }

    fn key_clicked(&mut self, key: Key, cx: &mut Context<Self>) {
        let tab = self.field_tab();
        log!("browser: key {tab} clicked");
        match key {
            Key::Offer => self.browser.show_offer(tab),
            Key::Saved => self.run(Command::SiteControls, "key", cx),
        }
    }

    fn key_glyph(&self) -> gpui::Svg {
        let mut quiet = self.palette.text(SECONDARY);
        quiet.a *= 0.6;
        svg()
            .path("icons/key-round.svg")
            .size(px(KEY_GLYPH))
            .text_color(quiet)
    }

    fn engine_mark(&self, tab: u64) -> Option<gpui::Svg> {
        (tab != 0 && self.page(tab).system_engine).then(|| {
            let mut quiet = self.palette.text(SECONDARY);
            quiet.a *= 0.6;
            svg()
                .path("icons/compass.svg")
                .flex_none()
                .ml(px(5.))
                .size(px(12.))
                .text_color(quiet)
        })
    }

    pub(super) fn still_url_field(&self, tab: u64) -> Div {
        let url = self.url(tab);
        let (words, color) = self.url_words(tab, &url, 1.);
        let tools = self.tools_shown() && !url.is_empty();
        let tool = |end: f32, glyph: &'static str| {
            div()
                .opacity(self.tools_opacity())
                .absolute()
                .top(px(URL_BUTTON_INSET))
                .right(px(end))
                .size(px(URL_BUTTON_SIZE))
                .flex()
                .items_center()
                .justify_center()
                .child(
                    svg()
                        .path(glyph)
                        .size(px(URL_BUTTON_GLYPH))
                        .text_color(self.palette.glyph(NAV)),
                )
        };
        let devtools = tools && self.page(tab).developer_mode;
        let text_end = match tools {
            true if devtools => SITE_CONTROLS_END + 2. * TOOL_PITCH + URL_BUTTON_SIZE,
            true => SITE_CONTROLS_END + TOOL_PITCH + URL_BUTTON_SIZE,
            false => URL_FIELD_TEXT_X - PLATE_INSET,
        };
        let field = div()
            .absolute()
            .top(px(URL_FIELD_TOP))
            .left(px(PLATE_INSET))
            .w(px(self.width() - 2. * PLATE_INSET))
            .h(px(URL_FIELD_HEIGHT))
            .flex()
            .items_center()
            .pl(px(URL_FIELD_TEXT_X - PLATE_INSET))
            .pr(px(text_end))
            .rounded(px(PLATE_RADIUS))
            .bg(self.palette.ground_plate(Ground::Field, URL_FIELD))
            .text_size(px(text::BODY))
            .child(
                div()
                    .min_w(px(0.))
                    .truncate()
                    .text_color(color)
                    .child(words),
            )
            .children(self.engine_mark(tab))
            .children(self.keys.contains_key(&tab).then(|| {
                let reach = div()
                    .flex_none()
                    .ml(px(KEY_GAP - KEY_REACH))
                    .p(px(KEY_REACH));
                reach.child(self.key_glyph())
            }))
            .when(tools, |field| {
                field
                    .child(tool(SITE_CONTROLS_END + TOOL_PITCH, LINK))
                    .child(tool(SITE_CONTROLS_END, "icons/sliders-horizontal.svg"))
            })
            .when(devtools, |field| {
                field.child(tool(SITE_CONTROLS_END + 2. * TOOL_PITCH, DEVTOOLS_GLYPH))
            });
        #[cfg(test)]
        let field = field.child(self.beside_framed(0, 0.));
        field
    }

    pub(super) fn tools_shown(&self) -> bool {
        self.tools_opacity() > 0.
    }

    pub(super) fn tools_live(&self) -> bool {
        self.sidebar_hovered || self.sidebar_hidden || self.a11y
    }

    pub(super) fn tools_opacity(&self) -> f32 {
        if self.sidebar_hidden || self.a11y {
            return 1.;
        }
        let to = if self.tools_on { 1. } else { 0. };
        self.tools_fade.map_or(to, |(start, from)| {
            fade_at(from, to, self.since(start), TOOLS_FADE)
        })
    }

    fn clear_pointed(&self) -> bool {
        self.clear_hovered || self.broom_hovered || self.pointer_row() == Some(super::Row::NewTab)
    }

    fn clear_fading(&self) -> f32 {
        let to = if self.clear_on { 1. } else { 0. };
        self.clear_fade.map_or(to, |(start, from)| {
            fade_at(from, to, self.since(start), TOOLS_FADE)
        })
    }

    pub(super) fn clear_opacity(&self, cx: &App) -> f32 {
        if self.a11y || self.keyed == Some(super::sidebar_keys::NEW_TAB) {
            return 1.;
        }
        match crate::motion::still(cx) {
            true => f32::from(u8::from(self.clear_pointed())),
            false => self.clear_fading(),
        }
    }

    pub(super) fn step_clear(&mut self, window: &mut Window, cx: &App) {
        if self.today().is_empty() {
            self.clear_hovered = false;
            self.broom_hovered = false;
        }
        let pointed = self.clear_pointed();
        if self.a11y || crate::motion::still(cx) {
            self.clear_on = pointed;
            self.clear_fade = None;
            return;
        }
        if pointed != self.clear_on {
            self.clear_fade = Some((self.clock.now(), self.clear_fading()));
            self.clear_on = pointed;
        }
        if let Some((start, _)) = self.clear_fade {
            if self.since(start) < TOOLS_FADE {
                window.request_animation_frame();
                return;
            }
            self.clear_fade = None;
        }
    }

    pub(super) fn step_tools(&mut self, window: &mut Window) {
        if self.sidebar_hidden {
            self.tools_fade = None;
            self.tools_on = self.sidebar_hovered;
        } else if self.sidebar_hovered != self.tools_on {
            self.tools_fade = Some((self.clock.now(), self.tools_opacity()));
            self.tools_on = self.sidebar_hovered;
        }
        if let Some((start, _)) = self.tools_fade {
            if self.since(start) < TOOLS_FADE {
                window.request_animation_frame();
                return;
            }
            self.tools_fade = None;
        }
        let shown = self.tools_shown();
        if shown != self.drawn_tools {
            self.drawn_tools = shown;
            log!(
                "browser: sidebar tools {}",
                if shown { "shown" } else { "hidden" }
            );
        }
    }
}

fn key_frame(frames: Rc<RefCell<HashMap<&'static str, Bounds<Pixels>>>>) -> impl IntoElement {
    canvas(
        move |bounds, _, _| {
            if frames.borrow_mut().insert("key", bounds) != Some(bounds) {
                let at = bounds.center();
                log!(
                    "browser: key drawn at {:.0} {:.0}",
                    f32::from(at.x),
                    f32::from(at.y)
                );
            }
        },
        |_, _, _, _| {},
    )
    .size_full()
}

const DEVTOOLS_GLYPH: &str = "icons/code.svg";

pub(super) fn reload_glyph(loading: bool) -> &'static str {
    if loading {
        "icons/x.svg"
    } else {
        "icons/rotate-cw.svg"
    }
}

pub(super) fn nav_places(width: f32, full_screen: bool, right: bool) -> [Option<f32>; 4] {
    let edge = PLATE_INSET + CONTROLS_INSET;
    let plate = |glyph_left: f32, glyph: f32| glyph_left - (CONTROLS_PLATE - glyph) / 2.;
    let after_buttons = WINDOW_BUTTONS[2].0 + WINDOW_BUTTON_SIZE / 2. + CONTROLS_GAP;
    let sidebar = plate(
        if full_screen { edge } else { after_buttons },
        CONTROLS_SIDEBAR_GLYPH,
    );
    let pitch = CONTROLS_GLYPH + CONTROLS_GAP;
    let first = sidebar + (CONTROLS_PLATE + CONTROLS_SIDEBAR_GLYPH) / 2. + CONTROLS_GAP;
    let last = plate(width - edge - CONTROLS_GLYPH, CONTROLS_GLYPH);
    let glyph_left = |plate: f32| plate + (CONTROLS_PLATE - CONTROLS_GLYPH) / 2.;
    let count = (0..=3)
        .rev()
        .find(|&count| glyph_left(last - (count as f32 - 1.) * pitch) >= first);
    let mut places = [Some(sidebar), None, None, None];
    if let Some(count) = count.filter(|&count| count > 0) {
        for index in 0..count {
            places[1 + index] = Some(match right {
                true => width - last - CONTROLS_PLATE + index as f32 * pitch,
                false => last - (count - 1 - index) as f32 * pitch,
            });
        }
    }
    if right {
        places[0] = Some(width - sidebar - CONTROLS_PLATE);
    }
    places
}

#[cfg(test)]
mod tests;
