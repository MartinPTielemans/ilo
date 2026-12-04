use std::rc::Rc;

use gpui::{
    Animation, AnimationExt, App, BoxShadow, Context, FontWeight, MouseMoveEvent, Render,
    SharedString, Stateful, Task, Window, WindowAppearance, div, linear_color_stop,
    linear_gradient, point, prelude::*, px, rgba,
};

use crate::cell::{Cell, LIST_WIDTH, Look, TILE_WIDTH, line, monogram};
use crate::chrome::{Chrome, Dwell, Mode};
use crate::glass;
use crate::layout::{self, Surface, bezel_tick};
use crate::model::{self, Snapshot, TabInfo};
use crate::tokens::{Theme, motion, size, space, text};

pub trait Host {
    fn select(&self, tab: u64, cx: &mut App);
    fn place(&self, panel_width: f32, cx: &mut App);
}

pub struct WovenShell {
    host: Rc<dyn Host>,
    snapshot: Snapshot,
    chrome: Chrome,
    dwell: Option<Task<()>>,
    placed: Mode,
}

impl WovenShell {
    pub fn new(host: Rc<dyn Host>, snapshot: Snapshot) -> Self {
        let chrome = Chrome::new(snapshot.page_shown());
        Self {
            host,
            snapshot,
            placed: chrome.mode(),
            chrome,
            dwell: None,
        }
    }

    pub fn mode(&self) -> Mode {
        self.chrome.mode()
    }

    pub fn panel_width(&self) -> f32 {
        layout::panel_width(self.placed)
    }

    pub fn set_snapshot(&mut self, snapshot: Snapshot, cx: &mut Context<Self>) {
        if snapshot == self.snapshot {
            return;
        }
        let dwell = self.chrome.page_shown(snapshot.page_shown());
        self.snapshot = snapshot;
        self.follow(dwell, cx);
        cx.notify();
    }

    pub fn pointer_at(&mut self, x: f32, cx: &mut Context<Self>) {
        let dwell = self.chrome.pointer_at(x);
        self.follow(dwell, cx);
    }

    fn rail_hovered(&mut self, hovered: bool, cx: &mut Context<Self>) {
        let dwell = self.chrome.rail_hovered(hovered);
        self.follow(dwell, cx);
    }

    fn sheet_hovered(&mut self, hovered: bool, cx: &mut Context<Self>) {
        self.chrome.sheet_hovered(hovered);
        self.follow(Dwell::Keep, cx);
    }

    fn follow(&mut self, dwell: Dwell, cx: &mut Context<Self>) {
        match dwell {
            Dwell::Start => {
                self.dwell = Some(cx.spawn(async move |shell, cx| {
                    cx.background_executor().timer(motion::DWELL).await;
                    shell
                        .update(cx, |shell, cx| {
                            shell.dwell = None;
                            shell.chrome.dwell_elapsed();
                            shell.follow(Dwell::Keep, cx);
                        })
                        .ok();
                }));
            }
            Dwell::Cancel => self.dwell = None,
            Dwell::Keep => {}
        }
        let mode = self.chrome.mode();
        if mode != self.placed {
            self.placed = mode;
            self.host.place(layout::panel_width(mode), cx);
            cx.notify();
        }
    }

    fn select(&self, tab: u64) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static {
        let host = self.host.clone();
        move |_, _, cx| host.select(tab, cx)
    }

    fn surface(&self, viewport_height: f32) -> Surface {
        let open = self.snapshot.open().count();
        let selected_open = (self.snapshot.open()).position(|tab| tab.id == self.snapshot.selected);
        layout::surface(
            self.chrome.mode(),
            viewport_height,
            self.snapshot.anchors().count(),
            open,
            selected_open,
        )
    }

    fn rail(
        &self,
        theme: &'static Theme,
        shown: &Surface,
        cx: &mut Context<Self>,
    ) -> Stateful<gpui::Div> {
        let selected = self.snapshot.selected;
        let anchors: Vec<&TabInfo> = self.snapshot.anchors().collect();
        let tabs: Vec<&TabInfo> = self.snapshot.open().take(shown.tabs).collect();
        let anchor_width = layout::ANCHOR_COLUMNS as f32 * size::RAIL_ICON + space::GRID_GAP;
        frosted("woven-rail", theme, shown)
            .flex()
            .flex_col()
            .items_center()
            .py(px(space::RAIL_PAD))
            .gap(px(space::RAIL_SECTION))
            .on_hover(cx.listener(|shell, hovered: &bool, _, cx| shell.rail_hovered(*hovered, cx)))
            .when(!anchors.is_empty(), |rail| {
                rail.child(
                    div()
                        .w(px(anchor_width))
                        .flex()
                        .flex_wrap()
                        .gap(px(space::GRID_GAP))
                        .children(anchors.into_iter().map(|tab| {
                            div()
                                .id(("woven-anchor", tab.id))
                                .child(monogram(
                                    theme,
                                    size::RAIL_ICON,
                                    model::monogram(&tab.title),
                                ))
                                .on_click(self.select(tab.id))
                        })),
                )
            })
            .when(!tabs.is_empty(), |rail| {
                rail.child(div().flex().flex_col().gap(px(space::LIST_GAP)).children(
                    tabs.into_iter().map(|tab| {
                        div()
                            .id(("woven-rail-tab", tab.id))
                            .w(px(size::RAIL_TAB_WIDTH))
                            .h(px(size::RAIL_TAB_HEIGHT))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(size::RAIL_TAB_HEIGHT / 2.))
                            .when(tab.id == selected, |item| {
                                item.bg(rgba(theme.lift))
                                    .shadow(vec![line(theme.lift_line)])
                            })
                            .hover(|item| item.bg(rgba(theme.fill)))
                            .child(monogram(
                                theme,
                                size::RAIL_ICON,
                                model::monogram(&tab.title),
                            ))
                            .on_click(self.select(tab.id))
                    }),
                ))
            })
    }

    fn bezel(
        &self,
        theme: &'static Theme,
        shown: &Surface,
        cx: &mut Context<Self>,
    ) -> Stateful<gpui::Div> {
        let selected = self.snapshot.selected;
        let ticks: Vec<bool> = (self.snapshot.open().take(shown.tabs))
            .map(|tab| tab.id == selected)
            .collect();
        let tint = match glass::live() {
            true => theme.bezel,
            false => theme.glass_solid,
        };
        placed("woven-bezel", theme, shown)
            .bg(rgba(tint))
            .shadow(vec![line(theme.bezel_line)])
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(space::LIST_GAP))
            .on_hover(cx.listener(|shell, hovered: &bool, _, cx| shell.rail_hovered(*hovered, cx)))
            .children(ticks.into_iter().map(|picked| {
                div()
                    .w(px(size::BEZEL_TICK))
                    .h(px(bezel_tick(picked)))
                    .rounded(px(size::BEZEL_TICK / 2.))
                    .bg(rgba(match picked {
                        true => theme.ink2,
                        false => theme.ink4,
                    }))
            }))
    }

    fn sheet(
        &self,
        theme: &'static Theme,
        shown: &Surface,
        cx: &mut Context<Self>,
    ) -> Stateful<gpui::Div> {
        let selected = self.snapshot.selected;
        let tab_cell = |tab: &TabInfo, width: f32, rest: Look| {
            let look = match tab.id == selected {
                true => Look::Lifted,
                false => rest,
            };
            Cell::new(
                ("woven-sheet-tab", tab.id),
                theme,
                width,
                model::monogram(&tab.title),
                SharedString::from(tab.title.to_string()),
            )
            .look(look)
            .on_click(self.select(tab.id))
        };
        let kept: Vec<Cell> = (self.snapshot.kept())
            .map(|tab| tab_cell(tab, TILE_WIDTH, Look::Well))
            .collect();
        let open: Vec<Cell> = (self.snapshot.open())
            .map(|tab| tab_cell(tab, LIST_WIDTH, Look::Plain))
            .collect();
        let agents = self.snapshot.agents_row().map(|row| {
            let label = match row.active {
                1 => row.lead.to_string(),
                more => format!("{} +{}", row.lead, more - 1),
            };
            let (cue, color) = match row.needs_you {
                true => ("needs you", theme.signal),
                false => ("working", theme.ink3),
            };
            Cell::new("woven-agents", theme, LIST_WIDTH, "✦", label).cue(cue, color)
        });
        frosted("woven-sheet", theme, shown)
            .flex()
            .flex_col()
            .p(px(space::SHEET_PAD))
            .on_hover(cx.listener(|shell, hovered: &bool, _, cx| shell.sheet_hovered(*hovered, cx)))
            .child(
                div()
                    .flex_none()
                    .h(px(size::SPACE_HEADER))
                    .px(px(space::CELL_PAD))
                    .flex()
                    .items_center()
                    .text_size(px(text::SPACE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgba(theme.ink))
                    .truncate()
                    .child(SharedString::from(self.snapshot.space.to_string())),
            )
            .when(!kept.is_empty(), |sheet| {
                sheet.child(
                    div()
                        .flex_none()
                        .mt(px(space::SHEET_PAD))
                        .flex()
                        .flex_wrap()
                        .gap(px(space::GRID_GAP))
                        .children(kept),
                )
            })
            .child(
                div()
                    .id("woven-open-tabs")
                    .flex_1()
                    .min_h_0()
                    .mt(px(space::SHEET_SECTION))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(space::LIST_GAP))
                    .children(open),
            )
            .children(agents)
            .child(
                div()
                    .flex_none()
                    .mt(px(space::FOOT))
                    .h(px(0.5))
                    .mx(px(space::CELL_PAD))
                    .bg(rgba(theme.hair)),
            )
            .child(
                div()
                    .flex_none()
                    .mt(px(space::FOOT))
                    .flex()
                    .gap(px(space::GRID_GAP))
                    .child(
                        Cell::new("woven-kept", theme, TILE_WIDTH, "☆", "Kept").look(Look::Quiet),
                    )
                    .child(
                        Cell::new("woven-earlier", theme, TILE_WIDTH, "↺", "Earlier")
                            .look(Look::Quiet),
                    ),
            )
    }
}

fn placed(id: &'static str, theme: &'static Theme, shown: &Surface) -> Stateful<gpui::Div> {
    let dark = std::ptr::eq(theme, Theme::of(true));
    div()
        .id(id)
        .absolute()
        .left(px(shown.rect.x))
        .top(px(shown.rect.y))
        .w(px(shown.rect.width))
        .h(px(shown.rect.height))
        .rounded(px(shown.radius))
        .child(glass::plate(shown.radius, dark))
}

fn frosted(id: &'static str, theme: &'static Theme, shown: &Surface) -> Stateful<gpui::Div> {
    let surface = placed(id, theme, shown).shadow(vec![
        BoxShadow {
            color: rgba(theme.glass_rim).into(),
            offset: point(px(0.), px(1.)),
            blur_radius: px(0.),
            spread_radius: px(0.),
            inset: true,
        },
        line(theme.glass_line),
        BoxShadow {
            color: rgba(theme.glass_shadow).into(),
            offset: point(px(0.), px(20.)),
            blur_radius: px(50.),
            spread_radius: px(0.),
            inset: false,
        },
    ]);
    match glass::live() {
        true => surface.bg(linear_gradient(
            155.,
            linear_color_stop(rgba(theme.glass_top), 0.),
            linear_color_stop(rgba(theme.glass_bottom), 1.),
        )),
        false => surface.bg(rgba(theme.glass_solid)),
    }
}

impl Render for WovenShell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = matches!(
            window.appearance(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        );
        let theme = Theme::of(dark);
        let shown = self.surface(window.viewport_size().height.into());
        let mode = self.chrome.mode();
        let layer = match mode {
            Mode::Rail => self.rail(theme, &shown, cx),
            Mode::Bezel => self.bezel(theme, &shown, cx),
            Mode::Sheet => self.sheet(theme, &shown, cx),
        };
        div()
            .id("woven-shell")
            .size_full()
            .relative()
            .on_mouse_move(cx.listener(|shell, event: &MouseMoveEvent, _, cx| {
                shell.pointer_at(event.position.x.into(), cx)
            }))
            .child(layer.with_animation(
                ("woven-layer", mode as usize),
                Animation::new(motion::FADE).with_easing(motion::ease),
                |layer, t| layer.opacity(t),
            ))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::time::Duration;

    use gpui::{Bounds, Modifiers, TestAppContext, VisualTestContext, point, size};

    use super::*;
    use crate::glass::Plate;
    use crate::model::{Agent, AgentState};

    #[derive(Default)]
    struct Recorder {
        placed: RefCell<Vec<f32>>,
        selected: RefCell<Vec<u64>>,
    }

    impl Host for Recorder {
        fn select(&self, tab: u64, _: &mut App) {
            self.selected.borrow_mut().push(tab);
        }

        fn place(&self, panel_width: f32, _: &mut App) {
            self.placed.borrow_mut().push(panel_width);
        }
    }

    thread_local! {
        static PLATES: RefCell<Vec<Plate>> = RefCell::default();
    }

    fn record(_: &Window, plate: Plate) -> bool {
        PLATES.with_borrow_mut(|plates| plates.push(plate));
        true
    }

    fn tab(id: u64, title: &str, url: &str, pinned: bool) -> TabInfo {
        TabInfo {
            id,
            title: title.into(),
            url: url.into(),
            pinned,
        }
    }

    fn snapshot() -> Snapshot {
        Snapshot {
            space: "Work".into(),
            tabs: vec![
                tab(1, "Docs", "https://docs.example", false),
                tab(2, "Mail", "https://mail.example", false),
                tab(3, "News", "", false),
            ],
            selected: 1,
            agents: Vec::new(),
        }
    }

    fn open(
        cx: &mut TestAppContext,
        snapshot: Snapshot,
    ) -> (
        gpui::Entity<WovenShell>,
        Rc<Recorder>,
        &mut VisualTestContext,
    ) {
        let host = Rc::new(Recorder::default());
        let shell_host: Rc<dyn Host> = host.clone();
        let (shell, cx) = cx.add_window_view(|_, _| WovenShell::new(shell_host, snapshot));
        cx.run_until_parked();
        (shell, host, cx)
    }

    fn surface_of(shell: &gpui::Entity<WovenShell>, cx: &mut VisualTestContext) -> Surface {
        let height = cx.update(|window, _| window.viewport_size().height.into());
        shell.read_with(cx, |shell, _| shell.surface(height))
    }

    fn bounds(surface: &Surface) -> Bounds<gpui::Pixels> {
        let rect = surface.rect;
        Bounds::new(
            point(px(rect.x), px(rect.y)),
            size(px(rect.width), px(rect.height)),
        )
    }

    #[gpui::test]
    fn the_shell_slims_and_wakes_and_tells_the_host_each_panel_width(cx: &mut TestAppContext) {
        let (shell, host, cx) = open(cx, snapshot());
        assert_eq!(shell.read_with(cx, |shell, _| shell.mode()), Mode::Rail);
        assert_eq!(
            shell.read_with(cx, |shell, _| shell.panel_width()),
            layout::panel_width(Mode::Rail)
        );
        shell.update(cx, |shell, cx| shell.pointer_at(600., cx));
        cx.run_until_parked();
        assert_eq!(shell.read_with(cx, |shell, _| shell.mode()), Mode::Bezel);
        shell.update(cx, |shell, cx| shell.pointer_at(600., cx));
        shell.update(cx, |shell, cx| shell.pointer_at(20., cx));
        cx.run_until_parked();
        assert_eq!(shell.read_with(cx, |shell, _| shell.mode()), Mode::Rail);
        assert_eq!(
            *host.placed.borrow(),
            [
                layout::panel_width(Mode::Bezel),
                layout::panel_width(Mode::Rail)
            ],
            "the host is told once per change, never per pointer move"
        );
    }

    #[gpui::test]
    fn selecting_a_blank_tab_wakes_the_rail(cx: &mut TestAppContext) {
        let (shell, _, cx) = open(cx, snapshot());
        shell.update(cx, |shell, cx| shell.pointer_at(600., cx));
        assert_eq!(shell.read_with(cx, |shell, _| shell.mode()), Mode::Bezel);
        let blank = Snapshot {
            selected: 3,
            ..snapshot()
        };
        shell.update(cx, |shell, cx| shell.set_snapshot(blank, cx));
        assert_eq!(shell.read_with(cx, |shell, _| shell.mode()), Mode::Rail);
    }

    #[gpui::test]
    fn a_dwell_on_the_rail_opens_the_sheet_and_leaving_it_closes_it(cx: &mut TestAppContext) {
        let (shell, host, cx) = open(cx, snapshot());
        shell.update(cx, |shell, cx| shell.rail_hovered(true, cx));
        cx.executor()
            .advance_clock(motion::DWELL - Duration::from_millis(1));
        cx.run_until_parked();
        assert_eq!(shell.read_with(cx, |shell, _| shell.mode()), Mode::Rail);
        cx.executor().advance_clock(Duration::from_millis(1));
        cx.run_until_parked();
        assert_eq!(shell.read_with(cx, |shell, _| shell.mode()), Mode::Sheet);
        shell.update(cx, |shell, cx| shell.sheet_hovered(false, cx));
        assert_eq!(shell.read_with(cx, |shell, _| shell.mode()), Mode::Rail);
        assert_eq!(
            *host.placed.borrow(),
            [
                layout::panel_width(Mode::Sheet),
                layout::panel_width(Mode::Rail)
            ]
        );
    }

    #[gpui::test]
    fn a_rail_left_before_the_dwell_never_opens_the_sheet(cx: &mut TestAppContext) {
        let (shell, host, cx) = open(cx, snapshot());
        shell.update(cx, |shell, cx| shell.rail_hovered(true, cx));
        shell.update(cx, |shell, cx| shell.rail_hovered(false, cx));
        cx.executor().advance_clock(motion::DWELL * 2);
        cx.run_until_parked();
        assert_eq!(shell.read_with(cx, |shell, _| shell.mode()), Mode::Rail);
        assert!(host.placed.borrow().is_empty());
    }

    #[gpui::test]
    fn clicking_a_rail_tab_asks_the_host_to_select_it(cx: &mut TestAppContext) {
        let (shell, host, cx) = open(cx, snapshot());
        let rail = surface_of(&shell, cx).rect;
        let first = point(
            px(rail.x + size::RAIL / 2.),
            px(rail.y + space::RAIL_PAD + size::RAIL_TAB_HEIGHT / 2.),
        );
        let second = point(
            first.x,
            first.y + px(size::RAIL_TAB_HEIGHT + space::LIST_GAP),
        );
        cx.simulate_click(second, Modifiers::none());
        cx.simulate_click(first, Modifiers::none());
        assert_eq!(*host.selected.borrow(), [2, 1]);
    }

    #[gpui::test]
    fn the_glass_plate_is_the_surface_in_every_mode(cx: &mut TestAppContext) {
        glass::set_host(record);
        let (shell, _, cx) = open(cx, snapshot());
        let rail = surface_of(&shell, cx);
        assert_eq!(
            PLATES.take(),
            [Plate {
                bounds: bounds(&rail),
                radius: radius_of(Mode::Rail),
                dark: false
            }]
        );
        shell.update(cx, |shell, cx| shell.pointer_at(600., cx));
        cx.run_until_parked();
        let bezel = surface_of(&shell, cx);
        assert_eq!(
            PLATES.take(),
            [Plate {
                bounds: bounds(&bezel),
                radius: radius_of(Mode::Bezel),
                dark: false
            }]
        );
        shell.update(cx, |shell, cx| {
            shell.pointer_at(20., cx);
            shell.rail_hovered(true, cx);
        });
        cx.executor().advance_clock(motion::DWELL);
        cx.run_until_parked();
        let sheet = surface_of(&shell, cx);
        assert_eq!(sheet.rect.x, space::SHEET_INSET);
        assert_eq!(
            PLATES.take().last(),
            Some(&Plate {
                bounds: bounds(&sheet),
                radius: radius_of(Mode::Sheet),
                dark: false
            })
        );
    }

    fn radius_of(mode: Mode) -> f32 {
        layout::surface(mode, 800., 0, 0, None).radius
    }

    #[gpui::test]
    fn the_sheet_draws_kept_tiles_open_tabs_and_a_waking_agents_row(cx: &mut TestAppContext) {
        let mut busy = snapshot();
        busy.tabs
            .push(tab(4, "Calendar", "https://cal.example", true));
        busy.agents = vec![Agent {
            name: "claude".into(),
            state: AgentState::NeedsYou,
        }];
        let (shell, _, cx) = open(cx, busy);
        shell.update(cx, |shell, cx| shell.rail_hovered(true, cx));
        cx.executor().advance_clock(motion::DWELL);
        cx.run_until_parked();
        assert_eq!(shell.read_with(cx, |shell, _| shell.mode()), Mode::Sheet);
        let idle = Snapshot {
            agents: vec![Agent {
                name: "claude".into(),
                state: AgentState::Idle,
            }],
            ..shell.read_with(cx, |shell, _| shell.snapshot.clone())
        };
        shell.update(cx, |shell, cx| shell.set_snapshot(idle, cx));
        cx.run_until_parked();
        assert_eq!(
            shell.read_with(cx, |shell, _| shell.snapshot.agents_row()),
            None
        );
    }
}
