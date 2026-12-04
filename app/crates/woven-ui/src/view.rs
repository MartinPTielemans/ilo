use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    Animation, AnimationExt, App, BoxShadow, Context, FontWeight, MouseMoveEvent, Render,
    SharedString, Stateful, Task, Window, WindowAppearance, div, linear_color_stop,
    linear_gradient, point, prelude::*, px, rgba,
};

use crate::agents_row::{Answer, Drawer};
use crate::cell::{Cell, LIST_WIDTH, Look, TILE_WIDTH, line, monogram};
use crate::chrome::{Chrome, Dwell, Mode};
use crate::cobrowse::{CoBrowse, Control};
use crate::glass;
use crate::handoff::{Handoff, Move, hairline};
use crate::layout::{self, Surface, bezel_tick};
use crate::model::{self, Snapshot, TabInfo};
use crate::tokens::{Theme, motion, size, space, text};

pub trait Host {
    fn select(&self, tab: u64, cx: &mut App);
    fn place(&self, panel_width: f32, cx: &mut App);
    fn focus_agent(&self, agent: &str, tab: Option<u64>, cx: &mut App);
    fn co_browse(&self, split: Option<&CoBrowse>, cx: &mut App);
    fn handoff(&self, agent: &str, tab: u64, step: Move, cx: &mut App);
    fn answer(&self, agent: &str, answer: Answer, cx: &mut App);
    fn stop(&self, agent: &str, cx: &mut App);
}

pub(crate) fn theme_of(window: &Window) -> &'static Theme {
    Theme::of(matches!(
        window.appearance(),
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    ))
}

pub struct WovenShell {
    host: Rc<dyn Host>,
    snapshot: Snapshot,
    chrome: Chrome,
    dwell: Option<Task<()>>,
    placed: Mode,
    drawer: Drawer,
    co_browse: Option<CoBrowse>,
    handoff: Option<Handoff>,
}

impl WovenShell {
    pub fn new(host: Rc<dyn Host>, snapshot: Snapshot) -> Self {
        let chrome = Chrome::new(snapshot.page_shown());
        let handoff = Handoff::follow(None, &snapshot.agents);
        Self {
            host,
            snapshot,
            placed: chrome.mode(),
            chrome,
            dwell: None,
            drawer: Drawer::default(),
            co_browse: None,
            handoff,
        }
    }

    pub fn snapshot(&self) -> &Snapshot {
        &self.snapshot
    }

    pub fn drawer(&self) -> &Drawer {
        &self.drawer
    }

    pub fn co_browse(&self) -> Option<&CoBrowse> {
        self.co_browse.as_ref()
    }

    pub fn handoff(&self) -> Option<&Handoff> {
        self.handoff.as_ref()
    }

    pub fn agent_pressed(&mut self, agent: &Arc<str>, cx: &mut Context<Self>) {
        self.drawer.toggle(agent);
        let tab = (self.snapshot.agent(agent)).and_then(|agent| agent.tab);
        self.host.focus_agent(agent, tab, cx);
        cx.notify();
    }

    pub fn answer(&mut self, agent: &str, answer: Answer, cx: &mut Context<Self>) {
        let asks = (self.snapshot.agent(agent)).is_some_and(|agent| agent.ask.is_some());
        if asks {
            self.host.answer(agent, answer, cx);
        }
    }

    pub fn stop_agent(&mut self, agent: &str, cx: &mut Context<Self>) {
        self.host.stop(agent, cx);
        if self
            .co_browse
            .as_ref()
            .is_some_and(|split| *split.agent == *agent)
        {
            self.set_co_browse(None, cx);
        }
        self.drawer.close();
        cx.notify();
    }

    pub fn open_co_browse(&mut self, agent: &str, cx: &mut Context<Self>) {
        let split = self.snapshot.agent(agent).and_then(CoBrowse::open);
        if split.is_some() {
            self.set_co_browse(split, cx);
        }
    }

    pub fn control(&mut self, control: Control, cx: &mut Context<Self>) {
        let Some(mut split) = self.co_browse.clone() else {
            return;
        };
        match control {
            Control::Swap => split.swap(),
            Control::Resize(share) => split.resize(share),
            Control::Close => return self.set_co_browse(None, cx),
            Control::Stop => return self.stop_agent(&split.agent.clone(), cx),
        }
        self.set_co_browse(Some(split), cx);
    }

    pub fn handoff_move(&mut self, step: Move, cx: &mut Context<Self>) {
        let Some(handoff) = self.handoff.clone() else {
            return;
        };
        self.host.handoff(&handoff.agent, handoff.tab, step, cx);
        match step {
            Move::Stop => return self.stop_agent(&handoff.agent, cx),
            Move::StepIn
                if self
                    .co_browse
                    .as_ref()
                    .is_none_or(|split| split.agent != handoff.agent) =>
            {
                self.open_co_browse(&handoff.agent, cx)
            }
            Move::StepIn | Move::HandBack => {}
        }
        self.handoff = Some(handoff.step(step));
        cx.notify();
    }

    fn set_co_browse(&mut self, split: Option<CoBrowse>, cx: &mut Context<Self>) {
        if split == self.co_browse {
            return;
        }
        self.co_browse = split;
        self.host.co_browse(self.co_browse.as_ref(), cx);
        cx.notify();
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
        self.drawer.follow(&self.snapshot.agents);
        self.handoff = Handoff::follow(self.handoff.take(), &self.snapshot.agents);
        let split = (self.co_browse.clone()).and_then(|split| split.follow(&self.snapshot.agents));
        self.set_co_browse(split, cx);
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
            .when(self.handoff.is_some(), |rail| rail.shadow(handed(theme)))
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
            .shadow(match self.handoff.is_some() {
                true => handed(theme),
                false => vec![line(theme.bezel_line)],
            })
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
        let agents = self.agents_foot(theme, cx);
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

fn handed(theme: &Theme) -> Vec<BoxShadow> {
    let mut shadows = hairline(theme).to_vec();
    shadows.push(line(theme.glass_line));
    shadows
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
        let theme = theme_of(window);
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
    use crate::cobrowse::CoBrowseView;
    use crate::glass::Plate;
    use crate::handoff::Phase;
    use crate::model::{Agent, AgentState, Ask, Handover, Tier};

    #[derive(Default)]
    struct Recorder {
        placed: RefCell<Vec<f32>>,
        selected: RefCell<Vec<u64>>,
        focused: RefCell<Vec<(String, Option<u64>)>>,
        splits: RefCell<Vec<Option<(u64, bool)>>>,
        handoffs: RefCell<Vec<(String, u64, Move)>>,
        answers: RefCell<Vec<(String, Answer)>>,
        stops: RefCell<Vec<String>>,
    }

    impl Host for Recorder {
        fn select(&self, tab: u64, _: &mut App) {
            self.selected.borrow_mut().push(tab);
        }

        fn place(&self, panel_width: f32, _: &mut App) {
            self.placed.borrow_mut().push(panel_width);
        }

        fn focus_agent(&self, agent: &str, tab: Option<u64>, _: &mut App) {
            self.focused.borrow_mut().push((agent.into(), tab));
        }

        fn co_browse(&self, split: Option<&CoBrowse>, _: &mut App) {
            let split = split.map(|split| (split.tab, split.agent_left));
            self.splits.borrow_mut().push(split);
        }

        fn handoff(&self, agent: &str, tab: u64, step: Move, _: &mut App) {
            self.handoffs.borrow_mut().push((agent.into(), tab, step));
        }

        fn answer(&self, agent: &str, answer: Answer, _: &mut App) {
            self.answers.borrow_mut().push((agent.into(), answer));
        }

        fn stop(&self, agent: &str, _: &mut App) {
            self.stops.borrow_mut().push(agent.into());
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

    fn working(tab: u64) -> Agent {
        Agent {
            tab: Some(tab),
            doing: "Checking fares".into(),
            ..Agent::new("task-1", "Claude", AgentState::Working)
        }
    }

    fn asking() -> Agent {
        Agent {
            state: AgentState::Waiting,
            ask: Some(Ask {
                line: "Sending a message as you isn't part of Work on pages.".into(),
                lift: Tier::Full,
            }),
            ..working(4)
        }
    }

    fn handing(tab: u64) -> Agent {
        Agent {
            state: AgentState::Handoff,
            handover: Some(Handover {
                tab,
                line: "Enter the code from your phone, then hand the tab back.".into(),
            }),
            ..working(4)
        }
    }

    fn with(agents: Vec<Agent>) -> Snapshot {
        Snapshot {
            agents,
            ..snapshot()
        }
    }

    fn open_sheet(shell: &gpui::Entity<WovenShell>, cx: &mut VisualTestContext) {
        shell.update(cx, |shell, cx| shell.rail_hovered(true, cx));
        cx.executor().advance_clock(motion::DWELL);
        cx.run_until_parked();
        assert_eq!(shell.read_with(cx, |shell, _| shell.mode()), Mode::Sheet);
    }

    fn drawn<V: 'static>(label: &str, view: &gpui::Entity<V>, cx: &mut VisualTestContext) -> bool {
        crate::button::BUILT.take();
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        crate::button::BUILT
            .take()
            .iter()
            .any(|built| built == label)
    }

    fn pressed(
        label: &str,
        shell: &gpui::Entity<WovenShell>,
        cx: &mut VisualTestContext,
        press: impl FnOnce(&mut WovenShell, &mut Context<WovenShell>),
    ) {
        assert!(drawn(label, shell, cx), "no {label} button is drawn");
        shell.update(cx, press);
        cx.run_until_parked();
    }

    fn co_browsing(
        agents: Vec<Agent>,
        cx: &mut TestAppContext,
    ) -> (
        gpui::Entity<WovenShell>,
        gpui::Entity<CoBrowseView>,
        Rc<Recorder>,
        &mut VisualTestContext,
    ) {
        let host = Rc::new(Recorder::default());
        let shell_host: Rc<dyn Host> = host.clone();
        let shell = cx.new(|_| WovenShell::new(shell_host, with(agents)));
        let watched = shell.clone();
        let (view, cx) = cx.add_window_view(|_, cx| CoBrowseView::new(watched, cx));
        cx.run_until_parked();
        (shell, view, host, cx)
    }

    #[gpui::test]
    fn the_sheet_draws_an_agents_row_that_opens_its_log_and_vanishes_when_idle(
        cx: &mut TestAppContext,
    ) {
        let (shell, host, cx) = open(cx, with(vec![working(4)]));
        open_sheet(&shell, cx);
        assert!(!drawn("Stop", &shell, cx), "the drawer opened by itself");
        shell.update(cx, |shell, cx| shell.agent_pressed(&"task-1".into(), cx));
        assert_eq!(*host.focused.borrow(), [("task-1".to_string(), Some(4))]);
        assert!(drawn("Stop", &shell, cx), "the activity drawer didn't open");
        assert!(drawn("Co-Browse", &shell, cx));
        let idle = with(vec![Agent::new("task-1", "Claude", AgentState::Idle)]);
        shell.update(cx, |shell, cx| shell.set_snapshot(idle, cx));
        assert!(!drawn("Stop", &shell, cx), "an idle agent kept its row");
        assert!(shell.read_with(cx, |shell, _| shell.drawer().open().is_none()));
    }

    #[gpui::test]
    fn a_permission_card_answers_for_the_task_or_denies_and_leaves_with_the_ask(
        cx: &mut TestAppContext,
    ) {
        let (shell, host, cx) = open(cx, with(vec![asking()]));
        open_sheet(&shell, cx);
        assert!(
            !drawn("Once", &shell, cx),
            "a one-off grant the core can't keep"
        );
        pressed("This task", &shell, cx, |shell, cx| {
            shell.answer("task-1", Answer::Task(Tier::Full), cx)
        });
        pressed("Deny", &shell, cx, |shell, cx| {
            shell.answer("task-1", Answer::Deny, cx)
        });
        assert_eq!(
            *host.answers.borrow(),
            [
                ("task-1".to_string(), Answer::Task(Tier::Full)),
                ("task-1".to_string(), Answer::Deny)
            ]
        );
        shell.update(cx, |shell, cx| {
            shell.set_snapshot(with(vec![working(4)]), cx)
        });
        assert!(!drawn("Deny", &shell, cx), "the card outlived its ask");
        shell.update(cx, |shell, cx| shell.answer("task-1", Answer::Deny, cx));
        assert_eq!(
            host.answers.borrow().len(),
            2,
            "an answer went out with no ask"
        );
    }

    #[gpui::test]
    fn co_browse_opens_swaps_and_closes_telling_the_host_each_time(cx: &mut TestAppContext) {
        let (shell, view, host, cx) = co_browsing(vec![working(4)], cx);
        assert!(!drawn("Swap", &view, cx), "a ribbon showed with no split");
        shell.update(cx, |shell, cx| shell.open_co_browse("task-1", cx));
        assert!(drawn("Swap", &view, cx), "the split drew no ribbon");
        assert!(drawn("Hide", &view, cx) && drawn("Stop", &view, cx));
        shell.update(cx, |shell, cx| shell.control(Control::Swap, cx));
        shell.update(cx, |shell, cx| shell.control(Control::Resize(0.9), cx));
        shell.update(cx, |shell, cx| shell.control(Control::Swap, cx));
        shell.update(cx, |shell, cx| shell.control(Control::Close, cx));
        assert_eq!(
            *host.splits.borrow(),
            [
                Some((4, false)),
                Some((4, true)),
                Some((4, true)),
                Some((4, false)),
                None
            ]
        );
        assert_eq!(
            shell.read_with(cx, |shell, _| shell.co_browse().cloned()),
            None
        );
        assert!(!drawn("Swap", &view, cx), "the ribbon outlived its split");

        shell.update(cx, |shell, cx| shell.open_co_browse("task-1", cx));
        let idle = with(vec![Agent::new("task-1", "Claude", AgentState::Idle)]);
        shell.update(cx, |shell, cx| shell.set_snapshot(idle, cx));
        assert_eq!(
            host.splits.borrow().last(),
            Some(&None),
            "a resting agent kept its split"
        );
    }

    #[gpui::test]
    fn a_handoff_steps_in_hands_back_and_every_way_in_has_a_way_out(cx: &mut TestAppContext) {
        let (shell, view, host, cx) = co_browsing(vec![handing(9)], cx);
        let phase = |cx: &mut VisualTestContext| {
            shell.read_with(cx, |shell, _| shell.handoff().map(|handoff| handoff.phase))
        };
        assert_eq!(phase(cx), Some(Phase::Asked));
        shell.update(cx, |shell, cx| shell.handoff_move(Move::StepIn, cx));
        assert_eq!(phase(cx), Some(Phase::Yours));
        assert_eq!(
            *host.splits.borrow(),
            [Some((9, false))],
            "stepping in didn't show the tab"
        );
        assert!(!drawn("Step In", &view, cx));
        assert!(
            drawn("Hand Back", &view, cx),
            "the amber bar has no way back"
        );
        assert!(
            !drawn("Swap", &view, cx),
            "the work ribbon showed during a handoff"
        );
        shell.update(cx, |shell, cx| shell.handoff_move(Move::HandBack, cx));
        assert_eq!(
            *host.handoffs.borrow(),
            [
                ("task-1".to_string(), 9, Move::StepIn),
                ("task-1".to_string(), 9, Move::HandBack)
            ]
        );
        shell.update(cx, |shell, cx| {
            shell.set_snapshot(with(vec![working(4)]), cx)
        });
        assert_eq!(phase(cx), None, "the amber stayed after the tab went back");
        assert_eq!(host.splits.borrow().last(), Some(&Some((4, false))));
        assert!(drawn("Swap", &view, cx), "the work ribbon didn't come back");
        shell.update(cx, |shell, cx| shell.control(Control::Stop, cx));
        assert_eq!(*host.stops.borrow(), ["task-1"]);
        assert_eq!(
            host.splits.borrow().last(),
            Some(&None),
            "stopping left the split open"
        );
    }

    #[gpui::test]
    fn the_sheet_offers_the_handoff_and_stopping_from_it_closes_the_split(cx: &mut TestAppContext) {
        let (shell, host, cx) = open(cx, with(vec![handing(9)]));
        open_sheet(&shell, cx);
        pressed("Step In", &shell, cx, |shell, cx| {
            shell.handoff_move(Move::StepIn, cx)
        });
        assert_eq!(*host.splits.borrow(), [Some((9, false))]);
        pressed("Stop", &shell, cx, |shell, cx| {
            shell.handoff_move(Move::Stop, cx)
        });
        assert_eq!(*host.stops.borrow(), ["task-1"]);
        assert_eq!(host.splits.borrow().last(), Some(&None));
        assert_eq!(
            host.handoffs.borrow().last().map(|(.., step)| *step),
            Some(Move::Stop)
        );
    }
}
