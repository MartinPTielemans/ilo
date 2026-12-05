use std::time::Instant;

use gpui::{
    AnyElement, Context, FontWeight, MouseButton, MouseDownEvent, Pixels, Point, SharedString,
    Window, div, prelude::*, px, rgb, svg,
};

use super::{
    FOOTER_HEIGHT, MenuEntry, NAV_GLYPH, NAV_HOVERED, NAV_RADIUS, NAV_SIZE, PLUS_INSET, Shell,
    access::Accessible, drag::EDGE_WAIT, menus::MenuAction,
};
use crate::elevation::Level;
use crate::palette::{Float, PAPER, Tone};
use crate::space_icon::SpaceIcon;
use crate::tokens::shell::space_button::motion::{PILL, PILL_FADE, SLIDE};
use crate::tokens::shell::{
    FOOT_GLYPH, FOOT_PLATE, FOOT_PLATE_RADIUS, ICON_INK, LIBRARY_BUTTON, PLUS_PLATE,
    SPACE_BUTTON_CHEVRON, SPACE_BUTTON_GAP, SPACE_BUTTON_PAD,
};
use crate::tokens::tooltip::{GAP, HEIGHT, NEAR_RADIUS, RIM, TEXT_SIZE, TEXT_X};
use crate::tooltip::{Anchor, Tip};

const NEW_SPACE: u64 = 0;

pub(super) fn space_button_right() -> f32 {
    PLUS_INSET + (NAV_SIZE - FOOT_PLATE) / 2.
}

pub(super) fn space_button_width() -> f32 {
    2. * SPACE_BUTTON_PAD + FOOT_GLYPH + SPACE_BUTTON_GAP + SPACE_BUTTON_CHEVRON
}

pub(super) struct ButtonSwitch {
    before: Option<(SharedString, SharedString)>,
    start: Option<Instant>,
    settled: bool,
}

impl ButtonSwitch {
    fn along(t: f32) -> f32 {
        super::cubic_bezier(0., 0., 0.58, 1., (t / SLIDE).clamp(0., 1.))
    }

    fn pill(t: f32) -> f32 {
        (t / PILL_FADE).min((PILL - t) / PILL_FADE).clamp(0., 1.)
    }
}

impl Shell {
    pub(super) fn switch_space_button(&mut self, before: u64, fades: bool) {
        let Some(space) = self.spaces.iter().find(|space| space.id == before) else {
            return;
        };
        self.space_button_switch = Some(ButtonSwitch {
            before: fades.then(|| (space.icon.clone(), space.name.clone())),
            start: None,
            settled: false,
        });
    }

    pub(super) fn step_space_button(&mut self, window: &mut Window) {
        let settling = self.settle.is_some();
        let now = self.clock.now();
        let Some(switch) = self.space_button_switch.as_mut() else {
            return;
        };
        let start = match switch.start {
            Some(start) => start,
            None if settling => return window.request_animation_frame(),
            None => *switch.start.insert(now),
        };
        let t = now.saturating_duration_since(start).as_secs_f32();
        let fade = if switch.before.is_some() { SLIDE } else { 0. };
        if t >= fade && !std::mem::replace(&mut switch.settled, true) {
            log!("browser: space button settled");
        }
        match t < fade.max(PILL) {
            true => window.request_animation_frame(),
            false => self.space_button_switch = None,
        }
    }

    pub(super) fn space_button_places(&self) -> Vec<(u64, f32)> {
        let width = self.width();
        self.pages()
            .into_iter()
            .map(|(space, x)| (space, x / width * FOOT_GLYPH))
            .collect()
    }

    fn space_button_marks(&self, icon: &str, name: &str, ink: gpui::Hsla) -> AnyElement {
        let mark = |icon: &str, name: &str| crate::space_icon::mark(icon, name, FOOT_GLYPH, ink);
        let places = self.space_button_places();
        let at_rest = matches!(places[..], [(space, x)] if space == self.space && x == 0.);
        let fading = self.space_button_switch.as_ref().and_then(|switch| {
            let before = switch.before.as_ref()?;
            let along = ButtonSwitch::along(self.since(switch.start?));
            (at_rest && along < 1.).then_some((before, along))
        });
        if at_rest && fading.is_none() {
            return mark(icon, name);
        }
        let placed = |element: AnyElement, x: f32, shown: f32| {
            div()
                .absolute()
                .top_0()
                .left(px(x))
                .size(px(FOOT_GLYPH))
                .opacity(shown)
                .child(element)
        };
        let marks = div()
            .relative()
            .flex_none()
            .size(px(FOOT_GLYPH))
            .overflow_hidden();
        if let Some(((before_icon, before_name), along)) = fading {
            return marks
                .child(placed(mark(before_icon, before_name), 0., 1. - along))
                .child(placed(mark(icon, name), 0., along))
                .into_any_element();
        }
        let spaces = places.into_iter().filter_map(|(id, x)| {
            let space = self.spaces.iter().find(|space| space.id == id)?;
            Some(placed(mark(&space.icon, &space.name), x, 1.))
        });
        marks.children(spaces).into_any_element()
    }

    pub(super) fn space_pill(&self) -> Option<impl IntoElement + use<>> {
        let switch = self.space_button_switch.as_ref()?;
        let shown = ButtonSwitch::pill(self.since(switch.start?));
        if shown <= 0. || self.menu_open {
            return None;
        }
        let space = self.spaces.iter().find(|space| space.id == self.space)?;
        let widest = self.width() - 2. * space_button_right();
        Some(
            div()
                .absolute()
                .right(px(space_button_right()))
                .bottom(px((FOOTER_HEIGHT + FOOT_PLATE) / 2. + GAP))
                .max_w(px(widest))
                .h(px(HEIGHT))
                .px(px(TEXT_X))
                .flex()
                .items_center()
                .rounded(px(HEIGHT / 2.))
                .rounded_br(px(NEAR_RADIUS))
                .border(px(RIM))
                .border_color(Level::Popover.rim())
                .shadow(Level::Popover.shadow())
                .bg(Float::Tooltip.fill(Tone::Dark))
                .opacity(shown)
                .text_size(px(TEXT_SIZE))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(PAPER))
                .child(div().truncate().child(space.name.clone())),
        )
    }

    fn space_button_said(&self, space: &super::Space) -> (SharedString, Option<SharedString>) {
        let spaces: Vec<u64> = (self.spaces.iter())
            .filter(|each| each.agent.is_empty())
            .map(|each| each.id)
            .collect();
        let at = spaces
            .iter()
            .position(|&id| id == space.id)
            .map(|at| (at + 1, spaces.len()));
        said(&space.name, at, cfg!(target_os = "linux"))
    }

    pub(super) fn space_button_lit(&self) -> bool {
        self.space_switcher_up && self.menu_open
    }

    pub(super) fn space_button(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let space = self.spaces.iter().find(|space| space.id == self.space)?;
        let ink = self.palette.glyph(ICON_INK);
        Some(
            div()
                .id(SPACE_BUTTON)
                .when(self.a11y, |button| {
                    let (label, value) = self.space_button_said(space);
                    let button = button.button_named(label).opens_menu();
                    match value {
                        Some(value) => button.aria_value(value),
                        None => button,
                    }
                })
                .absolute()
                .right(px(space_button_right()))
                .bottom(px((FOOTER_HEIGHT - FOOT_PLATE) / 2.))
                .w(px(space_button_width()))
                .h(px(FOOT_PLATE))
                .px(px(SPACE_BUTTON_PAD))
                .flex()
                .items_center()
                .gap(px(SPACE_BUTTON_GAP))
                .rounded(px(FOOT_PLATE_RADIUS))
                .block_mouse_except_scroll()
                .when(self.space_button_lit(), |button| {
                    button.bg(self.palette.plate(PLUS_PLATE))
                })
                .hover(|style| style.bg(self.palette.plate(PLUS_PLATE)))
                .on_click(cx.listener(|shell, _, window, cx| shell.space_switcher(window, cx)))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|shell, event: &MouseDownEvent, _, cx| {
                        shell.space_menu(shell.space, event.position, cx)
                    }),
                )
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .child(self.button_frame(SPACE_BUTTON)),
                )
                .children(self.space_button_drawn())
                .child(self.space_button_marks(&space.icon, &space.name, ink.into()))
                .child(
                    svg()
                        .path("icons/chevrons-up-down.svg")
                        .size(px(SPACE_BUTTON_CHEVRON))
                        .flex_none()
                        .text_color(ink),
                ),
        )
    }

    pub(super) fn on_space_button(&self, position: Point<Pixels>) -> bool {
        (self.button_frames.borrow().get(SPACE_BUTTON))
            .is_some_and(|frame| frame.contains(&position))
    }

    pub(super) fn drag_over_space_button(
        &mut self,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(drag) = self
            .drag
            .as_ref()
            .filter(|drag| drag.moving && !drag.dropped)
        else {
            return;
        };
        if drag.space_menu {
            return crate::menu::dragged_over(position, cx);
        }
        let on = self.moving_to_spaces(drag) && self.on_space_button(position);
        if drag.on_space_button.is_some() == on {
            return;
        }
        let since = on.then(Instant::now);
        if let Some(drag) = self.drag.as_mut() {
            drag.on_space_button = since;
        }
        let Some(since) = since else {
            return;
        };
        cx.spawn_in(window, async move |shell, cx| {
            cx.background_executor().timer(EDGE_WAIT).await;
            shell
                .update_in(cx, |shell, window, cx| {
                    let held = shell
                        .drag
                        .as_ref()
                        .filter(|drag| drag.moving && !drag.dropped);
                    if held.and_then(|drag| drag.on_space_button) != Some(since) {
                        return;
                    }
                    log!("browser: drag opened the space menu");
                    shell.space_menu_for_drag(window, cx);
                })
                .ok();
        })
        .detach();
    }

    fn space_menu_for_drag(&mut self, window: &Window, cx: &mut Context<Self>) {
        let Some(frame) = self.button_frames.borrow().get(SPACE_BUTTON).copied() else {
            return;
        };
        let Some(tab) = self.drag.as_ref().map(|drag| drag.tab) else {
            return;
        };
        let mut items: Vec<(MenuEntry, MenuAction)> = Vec::new();
        let mut targets = Vec::new();
        let spaces = (self.spaces.iter()).filter(|space| space.agent.is_empty());
        for space in spaces {
            let mut entry = MenuEntry::named(space.name.clone(), space.id != self.space)
                .checked(space.id == self.space);
            entry.scrolls = true;
            match SpaceIcon::parse(&space.icon).glyph_path() {
                Some(path) => entry.icon = Some(path),
                None => entry.mark = Some(crate::space_icon::letter(&space.name).into()),
            }
            items.push((entry, Box::new(|_, _| {})));
            targets.push(Some(space.id));
        }
        items.push((MenuEntry::line(), Box::new(|_, _| {})));
        targets.push(None);
        items.push((MenuEntry::new("New Space…", true), Box::new(|_, _| {})));
        targets.push(Some(NEW_SPACE));
        let entries: Vec<MenuEntry> = items.iter().map(|(entry, _)| entry.clone()).collect();
        let width = crate::menu::root_width(&entries, window);
        let foot = frame.top() - px(crate::menu::FROM_CONTROL);
        let at = gpui::point(
            frame.right() - px(width),
            foot - px(crate::menu::height(&entries)),
        );
        let shell = cx.weak_entity();
        crate::menu::lead_by_drag(
            move |cx| {
                shell
                    .update(cx, |shell, cx| shell.drop_row_with(false, cx))
                    .ok();
            },
            cx,
        );
        self.show_space_switcher(items, at, cx);
        self.space_menu_targets = targets;
        if let Some(drag) = self.drag.as_mut().filter(|drag| drag.tab == tab) {
            drag.space_menu = true;
        }
    }

    pub(super) fn drop_on_space_menu(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(drag) = self
            .drag
            .as_mut()
            .filter(|drag| drag.space_menu && !drag.dropped)
        else {
            return false;
        };
        drag.space_menu = false;
        let tab = drag.tab;
        let target = crate::menu::drag_target(cx).and_then(|at| self.space_menu_targets.get(at));
        let target = target.copied().flatten();
        cx.defer(crate::menu::drag_ended);
        let Some(target) = target else {
            return false;
        };
        self.cancel_drag(cx);
        log!("browser: dropped tab {tab} on the space menu");
        match target {
            NEW_SPACE => self.new_space_with(Some(tab), cx),
            space => self.move_to_space(tab, space, false, cx),
        }
        true
    }

    fn space_button_drawn(&self) -> Option<impl IntoElement + use<>> {
        let (drawn, window) = (self.space_button_drawn.clone(), self.browser.window());
        crate::draws_logged().then(|| {
            gpui::canvas(
                |_, _, _| {},
                move |bounds, _, _, _| {
                    let centre = bounds.center();
                    let x = f32::from(centre.x).round() as i32;
                    let y = f32::from(centre.y).round() as i32;
                    if drawn.replace(Some((x, y))) != Some((x, y)) {
                        log!("browser: space button in window {window} at {x} {y}");
                    }
                },
            )
            .absolute()
            .inset_0()
        })
    }

    pub(super) fn menu_button(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let lit = self.app_menu && self.menu_open;
        div()
            .id(MENU_CONTROL)
            .when(self.a11y, |button| button.button_named(MENU_CONTROL_NAME))
            .when(self.a11y && self.keyed_menu.is_some(), |button| {
                button.aria_active_descendant()
            })
            .absolute()
            .left(px(super::library::LIBRARY_BACK_INSET + LIBRARY_BUTTON))
            .bottom(px((FOOTER_HEIGHT - NAV_SIZE) / 2.))
            .size(px(NAV_SIZE))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(NAV_RADIUS))
            .block_mouse_except_scroll()
            .when(lit, |button| button.bg(self.palette.plate(NAV_HOVERED)))
            .hover(|style| style.bg(self.palette.plate(NAV_HOVERED)))
            .on_hover(
                cx.listener(|shell, hovered: &bool, _, cx| shell.hover_menu_control(*hovered, cx)),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|shell, _, _, cx| shell.browser.tooltip(None, cx)),
            )
            .on_click(cx.listener(|shell, _, _, cx| shell.app_menu(cx)))
            .child(self.button_frame(MENU_CONTROL))
            .children(self.menu_ring())
            .child(
                svg()
                    .path("icons/nav-menu.svg")
                    .size(px(NAV_GLYPH))
                    .text_color(self.palette.glyph(ICON_INK)),
            )
    }

    fn hover_menu_control(&self, hovered: bool, cx: &mut Context<Self>) {
        let busy = self.dragging().is_some() || self.menu_row.is_some() || self.menu_open;
        let frame = self.button_frames.borrow().get(MENU_CONTROL).copied();
        let tip = frame.filter(|_| hovered && !busy).map(|frame| {
            let tip = Tip::named(MENU_CONTROL_NAME.into());
            (tip, Anchor::under(frame, self.viewport))
        });
        self.hover_tip(tip, cx);
    }
}

fn said(
    name: &str,
    at: Option<(usize, usize)>,
    one_string: bool,
) -> (SharedString, Option<SharedString>) {
    let value = match at {
        Some((n, m)) if m > 1 => format!("{name}, {n} of {m}"),
        _ => name.to_string(),
    };
    match one_string {
        true => (format!("Space: {value}").into(), None),
        false => ("Space".into(), Some(value.into())),
    }
}

pub(super) const SPACE_BUTTON: &str = "space-button";

pub(super) const MENU_CONTROL: &str = "app-menu";
const MENU_CONTROL_NAME: &str = concat!(env!("APP_NAME"), " menu");

#[cfg(test)]
mod tests {
    use std::{rc::Rc, time::Duration};

    use gpui::{
        Entity, Modifiers, Pixels, Point, TestAppContext, TouchPhase, VisualTestContext, point, px,
    };

    use super::{
        ButtonSwitch, EDGE_WAIT, PILL, PILL_FADE, SLIDE, space_button_right, space_button_width,
    };
    use crate::shell::drag::detents::{X, press};
    use crate::shell::{FOOTER_HEIGHT, Shell, library::LIBRARY_BACK_INSET, recorder::Recorder};
    use crate::tokens::shell::LIBRARY_BUTTON;

    fn window(cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext, Rc<Recorder>) {
        let host = Rc::new(Recorder::default());
        let browser = host.clone();
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
        cx.update(|window, _| window.activate_window());
        shell.update(cx, |shell, cx| {
            let spaces = [1, 2]
                .map(|id| {
                    (
                        id,
                        format!("Space {id}").into(),
                        None,
                        1,
                        "".into(),
                        "".into(),
                        "".into(),
                    )
                })
                .to_vec();
            shell.set_spaces(spaces, cx);
            shell.set_space(1, cx);
        });
        cx.run_until_parked();
        cx.update(|window, cx| window.draw(cx).clear(cx));
        (shell, cx, host)
    }

    fn foot(shell: &Entity<Shell>, cx: &mut VisualTestContext, from_right: f32) -> Point<Pixels> {
        shell.read_with(cx, |shell, _| {
            let y = f32::from(shell.viewport.height) - FOOTER_HEIGHT / 2.;
            point(px(shell.width() - from_right), px(y))
        })
    }

    fn button(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Point<Pixels> {
        foot(shell, cx, space_button_right() + space_button_width() / 2.)
    }

    #[gpui::test]
    fn the_space_button_wears_its_plate_while_its_menu_is_up(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx);
        assert!(!shell.read_with(cx, |shell, _| shell.space_button_lit()));
        let at = button(&shell, cx);
        cx.simulate_click(at, Modifiers::none());
        cx.run_until_parked();
        let titles = host.menus.borrow().last().cloned().unwrap_or_default();
        assert!(
            titles.iter().any(|(title, _)| title == "New Space…"),
            "the click opened no menu: {titles:?}"
        );
        let shown = crate::menu::described(&host.entries.borrow());
        assert!(
            shown.starts_with("Space 1 (checked), Space 2, New Space…, "),
            "the menu as the log has it: {shown}"
        );
        assert!(!shown.contains('⌃'), "the log has a key: {shown}");
        assert!(
            shell.read_with(cx, |shell, _| shell.space_button_lit()),
            "no plate while its menu is up"
        );
        cx.update(|_, cx| host.dismiss(cx));
        cx.run_until_parked();
        assert!(
            !shell.read_with(cx, |shell, _| shell.space_button_lit()),
            "the plate outlived the menu"
        );

        let at = button(&shell, cx);
        cx.simulate_event(gpui::MouseDownEvent {
            button: gpui::MouseButton::Right,
            position: at,
            modifiers: Modifiers::none(),
            click_count: 1,
            first_mouse: false,
        });
        cx.run_until_parked();
        let titles = host.menus.borrow().last().cloned().unwrap_or_default();
        assert!(
            titles.iter().any(|(title, _)| title == "Rename Space…"),
            "a right-click opened no Space menu: {titles:?}"
        );
        assert!(shell.read_with(cx, |shell, _| shell.menu_open && !shell.space_button_lit()));
        cx.update(|_, cx| host.dismiss(cx));
    }

    #[gpui::test]
    fn the_space_button_takes_the_pointer_in_its_plates_box(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx);
        let past = foot(&shell, cx, space_button_right() + space_button_width() + 1.);
        cx.simulate_click(past, Modifiers::none());
        cx.run_until_parked();
        assert!(
            host.menus.borrow().is_empty(),
            "a click past the plate opened a menu"
        );
        let at = button(&shell, cx);
        cx.simulate_click(at, Modifiers::none());
        cx.run_until_parked();
        assert_eq!(host.menus.borrow().len(), 1);
        let (frame, width) = shell.read_with(cx, |shell, _| {
            (
                shell.button_frames.borrow()[super::SPACE_BUTTON],
                shell.width(),
            )
        });
        let right = width - space_button_right();
        assert_eq!(f32::from(frame.right()), right);
        assert_eq!(f32::from(frame.left()), right - space_button_width());
    }

    #[gpui::test]
    fn the_library_button_wears_its_plate_while_the_library_is_open(cx: &mut TestAppContext) {
        let (shell, cx, _host) = window(cx);
        assert!(!shell.read_with(cx, |shell, _| shell.library_lit()));
        let y = shell.read_with(cx, |shell, _| {
            f32::from(shell.viewport.height) - FOOTER_HEIGHT / 2.
        });
        let button = point(px(LIBRARY_BACK_INSET + LIBRARY_BUTTON / 2.), px(y));
        cx.simulate_click(button, Modifiers::none());
        cx.run_until_parked();
        assert!(
            shell.read_with(cx, |shell, _| shell.library_open && shell.library_lit()),
            "no plate with the Library open"
        );
        shell.update(cx, |shell, cx| shell.set_library(false, cx));
        cx.run_until_parked();
        assert!(
            !shell.read_with(cx, |shell, _| shell.library_lit()),
            "the plate outlived the Library"
        );
    }

    fn frame(cx: &mut VisualTestContext) {
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }

    #[gpui::test]
    fn after_a_switch_the_marks_slide_with_the_rows_and_then_the_name_shows(
        cx: &mut TestAppContext,
    ) {
        let (shell, cx, _host) = window(cx);
        shell.update(cx, |shell, cx| shell.set_space(2, cx));
        let started = |shell: &Shell| {
            shell
                .space_button_switch
                .as_ref()
                .map(|s| s.start.is_some())
        };
        assert_eq!(shell.read_with(cx, |shell, _| started(shell)), Some(false));
        frame(cx);
        assert!(
            shell.read_with(cx, |shell, _| shell.settle.is_some()
                && started(shell) == Some(false)),
            "the pill came while the rows still slid"
        );
        let places = shell.read_with(cx, |shell, _| shell.space_button_places());
        assert!(
            matches!(places[..], [(2, x), (1, _)] if x > 0.),
            "the marks didn't slide with the rows: {places:?}"
        );
        cx.executor().advance_clock(Duration::from_secs(1));
        frame(cx);
        assert_eq!(shell.read_with(cx, |shell, _| started(shell)), Some(true));
        assert!(
            shell.read_with(cx, |shell, _| settled(shell)),
            "the mark settled after the rows had"
        );
        cx.executor().advance_clock(Duration::from_millis(50));
        frame(cx);
        assert!(
            shell.read_with(cx, |shell, _| shell.space_pill().is_some()),
            "no name's pill"
        );
        cx.executor().advance_clock(Duration::from_secs_f32(PILL));
        frame(cx);
        assert!(
            shell.read_with(cx, |shell, _| shell.space_button_switch.is_none()),
            "the pill outlived its moment"
        );
        shell.update(cx, |shell, cx| shell.set_space(2, cx));
        assert!(shell.read_with(cx, |shell, _| shell.space_button_switch.is_none()));
    }

    fn settled(shell: &Shell) -> bool {
        (shell.space_button_switch.as_ref()).is_some_and(|switch| switch.settled)
    }

    #[gpui::test]
    fn under_reduce_motion_a_key_switch_cross_fades_the_marks_and_a_swipe_lands_as_it_went(
        cx: &mut TestAppContext,
    ) {
        let (shell, cx, host) = window(cx);
        cx.update(|_, cx| cx.set_reduce_motion(true));
        let fades = |shell: &Shell| {
            (shell.space_button_switch.as_ref()).map(|switch| switch.before.is_some())
        };
        shell.update(cx, |shell, cx| shell.set_space(2, cx));
        assert_eq!(shell.read_with(cx, |shell, _| fades(shell)), Some(true));
        frame(cx);
        cx.executor()
            .advance_clock(Duration::from_secs_f32(SLIDE / 2.));
        frame(cx);
        assert!(!shell.read_with(cx, |shell, _| settled(shell)));
        cx.executor().advance_clock(Duration::from_secs_f32(SLIDE));
        frame(cx);
        assert!(shell.read_with(cx, |shell, _| settled(shell)));
        cx.executor().advance_clock(Duration::from_secs_f32(PILL));
        frame(cx);

        shell.update_in(cx, |shell, window, cx| {
            let way = 0.6 * shell.width() / crate::shell::SWIPE_TRACKING;
            shell.preview_fingers(0., TouchPhase::Started, window, cx);
            shell.preview_fingers(way, TouchPhase::Moved, window, cx);
            let places = shell.space_button_places();
            assert!(
                matches!(places[..], [(2, x), (1, _)] if x > 0.),
                "the marks didn't go with the fingers: {places:?}"
            );
            shell.preview_fingers(0., TouchPhase::Ended, window, cx);
        });
        assert_eq!(*host.shown.borrow(), [1]);
        frame(cx);
        shell.update(cx, |shell, cx| shell.set_space(1, cx));
        assert_eq!(
            shell.read_with(cx, |shell, _| fades(shell)),
            Some(false),
            "the mark the swipe brought in faded back to the Space it left"
        );
    }

    #[test]
    fn the_space_button_says_the_space_and_its_place() {
        use super::said;
        let pair = |(label, value): (gpui::SharedString, Option<gpui::SharedString>)| {
            (label.to_string(), value.map(|value| value.to_string()))
        };
        let mac = |label: &str, value: &str| (label.to_string(), Some(value.to_string()));
        assert_eq!(
            pair(said("Work", Some((2, 4)), false)),
            mac("Space", "Work, 2 of 4")
        );
        assert_eq!(
            pair(said("Work", Some((1, 1)), false)),
            mac("Space", "Work")
        );
        assert_eq!(
            pair(said("Work", Some((2, 4)), true)),
            ("Space: Work, 2 of 4".to_string(), None)
        );
        assert_eq!(
            pair(said("Work", Some((1, 1)), true)),
            ("Space: Work".to_string(), None)
        );
    }

    #[test]
    fn the_pill_fades_in_and_out_over_its_moment() {
        assert_eq!(ButtonSwitch::pill(0.), 0.);
        assert_eq!(ButtonSwitch::pill(PILL / 2.), 1.);
        assert!(ButtonSwitch::pill(PILL_FADE / 2.) < 1.);
        assert!(ButtonSwitch::pill(PILL - PILL_FADE / 2.) < 1.);
        assert_eq!(ButtonSwitch::pill(PILL), 0.);
        assert_eq!(ButtonSwitch::along(SLIDE), 1.);
    }

    #[gpui::test]
    fn a_tab_held_on_the_space_button_springs_its_menu_open(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx);
        shell.update(cx, |shell, cx| {
            let folders = crate::shell::Folders::default();
            shell.set_tabs(1, Vec::new(), vec![3, 4], Vec::new(), folders, cx);
        });
        cx.run_until_parked();
        frame(cx);
        let y = press(&shell, cx, 4);
        let over = button(&shell, cx);
        let drag = |shell: &Entity<Shell>, cx: &mut VisualTestContext, to: Point<Pixels>| {
            shell.update_in(cx, |shell, window, cx| {
                shell.drag_to(to, cx);
                shell.drag_over_space_button(to, window, cx);
            });
        };
        drag(&shell, cx, point(px(X), px(y + 10.)));
        drag(&shell, cx, over);
        drag(&shell, cx, point(px(X), px(y + 10.)));
        cx.executor().advance_clock(EDGE_WAIT);
        cx.run_until_parked();
        assert!(
            host.menus.borrow().is_empty(),
            "a tab passing the button opened its menu"
        );

        drag(&shell, cx, over);
        cx.run_until_parked();
        assert!(
            host.menus.borrow().is_empty(),
            "the menu sprang open at once"
        );
        cx.executor().advance_clock(EDGE_WAIT);
        cx.run_until_parked();
        assert!(
            host.shown.take().is_empty(),
            "the edge under the button paged"
        );
        let titles = host
            .menus
            .borrow()
            .last()
            .cloned()
            .expect("no menu sprang open");
        let titles: Vec<(&str, bool)> = (titles.iter())
            .filter(|(title, _)| !title.is_empty())
            .map(|(title, enabled)| (title.as_ref(), *enabled))
            .collect();
        assert_eq!(
            titles,
            [("Space 1", false), ("Space 2", true), ("New Space…", true)]
        );
        assert!(shell.read_with(cx, |shell, _| {
            shell.drag.as_ref().is_some_and(|drag| drag.space_menu) && shell.space_button_lit()
        }));
        assert_eq!(
            shell.read_with(cx, |shell, _| shell.space_menu_targets.clone()),
            [Some(1), Some(2), None, Some(super::NEW_SPACE)]
        );
    }
}
