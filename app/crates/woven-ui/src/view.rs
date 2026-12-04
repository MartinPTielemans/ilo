use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use gpui::{
    Animation, AnimationExt, App, BoxShadow, Context, FontWeight, MouseButton, MouseMoveEvent,
    Render, Stateful, Task, Window, WindowAppearance, div, prelude::*, px, rgba,
};

use crate::agents_row::{Answer, Drawer};
use crate::cell::line;
use crate::chrome::{Chrome, Dwell, Mode};
use crate::corridor::{HoverCorridor, Verdict};
use crate::drag::{Side, SplitDrag, Zone};
use crate::glass;
use crate::handoff::{Handoff, Move, hairline};
use crate::layout::{self, Pt, Rect, Surface, bezel_tick};
use crate::model::{self, Snapshot, TabInfo};
use crate::sheet::{self, Tray};
use crate::tokens::{Theme, motion, radius, size, space, text};

pub const DRAG_SLOP: f32 = 4.;

#[derive(Clone, Debug, PartialEq)]
pub enum SheetAction {
    PinTab(u64),
    SwitchSpace(u64),
    FindSpace,
    ToggleFolder(u64),
    OpenDownload(u64),
    Downloads,
    Reopen(u64),
    History,
    PlayPause(u64),
    StageOverview,
    Settings,
    DropZone(Option<Side>),
    Split(u64, Side),
}

pub trait Host {
    fn select(&self, tab: u64, cx: &mut App);
    fn place(&self, panel_width: f32, cx: &mut App);
    fn focus_agent(&self, agent: &str, tab: Option<u64>, cx: &mut App);
    fn workspace(&self, agent: Option<&str>, cx: &mut App);
    fn handoff(&self, agent: &str, tab: u64, step: Move, cx: &mut App);
    fn answer(&self, agent: &str, answer: Answer, cx: &mut App);
    fn stop(&self, agent: &str, cx: &mut App);
    fn sheet(&self, action: SheetAction, cx: &mut App);
}

pub(crate) fn theme_of(window: &Window) -> &'static Theme {
    Theme::of(matches!(
        window.appearance(),
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    ))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OpenTray {
    pub tray: Tray,
    pub corridor: HoverCorridor,
}

pub struct WovenShell {
    pub(crate) host: Rc<dyn Host>,
    snapshot: Snapshot,
    chrome: Chrome,
    dwell: Option<Task<()>>,
    placed: Mode,
    drawer: Drawer,
    workspace: Option<Arc<str>>,
    handoff: Option<Handoff>,
    tray: Option<OpenTray>,
    pressed: Option<(u64, Pt)>,
    drag: Option<SplitDrag>,
    drag_dwell: Option<Task<()>>,
    viewport_height: f32,
}

impl WovenShell {
    pub fn new(host: Rc<dyn Host>, snapshot: Snapshot) -> Self {
        let mut chrome = Chrome::new(snapshot.page_shown());
        chrome.sensed(snapshot.edge());
        let handoff = Handoff::follow(None, &snapshot.agents);
        Self {
            host,
            placed: chrome.mode(),
            chrome,
            snapshot,
            dwell: None,
            drawer: Drawer::default(),
            workspace: None,
            handoff,
            tray: None,
            pressed: None,
            drag: None,
            drag_dwell: None,
            viewport_height: 0.,
        }
    }

    pub fn snapshot(&self) -> &Snapshot {
        &self.snapshot
    }

    pub fn drawer(&self) -> &Drawer {
        &self.drawer
    }

    pub fn workspace(&self) -> Option<&str> {
        self.workspace.as_deref()
    }

    pub fn handoff(&self) -> Option<&Handoff> {
        self.handoff.as_ref()
    }

    pub fn tray(&self) -> Option<Tray> {
        self.tray.map(|open| open.tray)
    }

    pub fn drop_zone(&self) -> Zone {
        self.drag.map_or(Zone::Hidden, |drag| drag.zone())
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
        if self.workspace.as_deref() == Some(agent) {
            self.set_workspace(None, cx);
        }
        self.drawer.close();
        cx.notify();
    }

    pub fn open_workspace(&mut self, agent: &str, cx: &mut Context<Self>) {
        if let Some(agent) = self.snapshot.agent(agent).map(|agent| agent.id.clone()) {
            self.set_workspace(Some(agent), cx);
        }
    }

    pub fn close_workspace(&mut self, cx: &mut Context<Self>) {
        self.set_workspace(None, cx);
    }

    fn set_workspace(&mut self, agent: Option<Arc<str>>, cx: &mut Context<Self>) {
        if agent == self.workspace {
            return;
        }
        self.workspace = agent;
        self.host.workspace(self.workspace.as_deref(), cx);
        cx.notify();
    }

    pub fn handoff_move(&mut self, step: Move, cx: &mut Context<Self>) {
        let Some(handoff) = self.handoff.clone() else {
            return;
        };
        self.host.handoff(&handoff.agent, handoff.tab, step, cx);
        match step {
            Move::Stop => return self.stop_agent(&handoff.agent, cx),
            Move::StepIn => self.open_workspace(&handoff.agent, cx),
            Move::HandBack => {}
        }
        self.handoff = Some(handoff.step(step));
        cx.notify();
    }

    pub fn act(&mut self, action: SheetAction, cx: &mut Context<Self>) {
        if matches!(action, SheetAction::Downloads | SheetAction::History) {
            self.tray = None;
        }
        self.host.sheet(action, cx);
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
        let shown = self.chrome.page_shown(snapshot.page_shown());
        let sensed = self.chrome.sensed(snapshot.edge());
        self.snapshot = snapshot;
        self.drawer.follow(&self.snapshot.agents);
        self.handoff = Handoff::follow(self.handoff.take(), &self.snapshot.agents);
        let resting = (self.workspace.as_deref()).is_some_and(|agent| {
            self.snapshot
                .agent(agent)
                .is_none_or(|agent| agent.state == model::AgentState::Idle)
        });
        if resting {
            self.set_workspace(None, cx);
        }
        self.follow(shown, cx);
        self.follow(sensed, cx);
        cx.notify();
    }

    pub fn pointer_at(&mut self, x: f32, cx: &mut Context<Self>) {
        let dwell = self.chrome.pointer_at(x);
        self.follow(dwell, cx);
    }

    pub(crate) fn rail_hovered(&mut self, hovered: bool, cx: &mut Context<Self>) {
        let dwell = self.chrome.rail_hovered(hovered);
        self.follow(dwell, cx);
    }

    pub(crate) fn sheet_hovered(&mut self, hovered: bool, cx: &mut Context<Self>) {
        if self.drag.is_some() {
            return;
        }
        self.chrome.sheet_hovered(hovered);
        if self.chrome.mode() != Mode::Sheet {
            self.tray = None;
        }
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

    pub(crate) fn sheet_rect(&self) -> Rect {
        layout::surface(Mode::Sheet, self.viewport_height, 0, 0, None).rect
    }

    pub fn foot_hovered(&mut self, tray: Tray, at: Pt, now: Instant, cx: &mut Context<Self>) {
        if let Some(open) = self.tray {
            if open.tray == tray {
                return;
            }
            if open.corridor.holds(at, now) {
                return;
            }
        }
        let rows = sheet::tray_rows(&self.snapshot, tray);
        let target = sheet::tray_rect(self.sheet_rect(), rows);
        self.tray = Some(OpenTray {
            tray,
            corridor: HoverCorridor::new(at, target, now),
        });
        cx.notify();
    }

    pub fn pointer_moved(&mut self, at: Pt, now: Instant, cx: &mut Context<Self>) {
        let Some(mut open) = self.tray else {
            return;
        };
        let over_own = sheet::foot_rect(self.sheet_rect(), open.tray).contains(at);
        match (open.corridor.track(at, now), over_own) {
            (Verdict::Left, false) => self.tray = None,
            (Verdict::Left, true) => {
                open.corridor = HoverCorridor::new(at, open.corridor.target(), now);
                self.tray = Some(open);
            }
            _ => self.tray = Some(open),
        }
        cx.notify();
    }

    pub fn press(&mut self, tab: u64, at: Pt) {
        self.pressed = Some((tab, at));
    }

    pub fn drag_to(&mut self, at: Pt, now: Instant, cx: &mut Context<Self>) {
        let Some((tab, from)) = self.pressed else {
            return;
        };
        if self.drag.is_none() {
            if (at.x - from.x).abs().max((at.y - from.y).abs()) < DRAG_SLOP {
                return;
            }
            let width = match self.snapshot.window_width > 0. {
                true => self.snapshot.window_width,
                false => f32::INFINITY,
            };
            self.drag = Some(SplitDrag::start(tab, self.sheet_rect(), width));
        }
        let Some(drag) = self.drag.as_mut() else {
            return;
        };
        let before = drag.zone();
        let zone = drag.moved(at, now);
        if let Zone::Pending(_, wait) = zone {
            self.drag_dwell = Some(cx.spawn(async move |shell, cx| {
                cx.background_executor().timer(wait).await;
                shell
                    .update(cx, |shell, cx| shell.drag_dwelt(Instant::now(), cx))
                    .ok();
            }));
        }
        self.tell_zone(before, zone, cx);
    }

    pub fn drag_dwelt(&mut self, now: Instant, cx: &mut Context<Self>) {
        let Some(drag) = self.drag.as_mut() else {
            return;
        };
        let before = drag.zone();
        let zone = drag.dwell_elapsed(now);
        self.tell_zone(before, zone, cx);
    }

    fn tell_zone(&mut self, before: Zone, zone: Zone, cx: &mut Context<Self>) {
        let shown = |zone: Zone| match zone {
            Zone::Shown(side) => Some(side),
            Zone::Hidden | Zone::Pending(..) => None,
        };
        if shown(before) != shown(zone) {
            self.host.sheet(SheetAction::DropZone(shown(zone)), cx);
            cx.notify();
        }
    }

    pub fn release(&mut self, cx: &mut Context<Self>) {
        self.pressed = None;
        self.drag_dwell = None;
        let Some(drag) = self.drag.take() else {
            return;
        };
        if let Some((tab, side)) = drag.drop() {
            self.host.sheet(SheetAction::DropZone(None), cx);
            self.host.sheet(SheetAction::Split(tab, side), cx);
        }
        cx.notify();
    }

    pub(crate) fn select(
        &self,
        tab: u64,
    ) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static {
        let host = self.host.clone();
        move |_, _, cx| host.select(tab, cx)
    }

    pub(crate) fn surface(&self, viewport_height: f32) -> Surface {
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
        frosted("woven-rail", theme, shown, &self.snapshot)
            .when(self.handoff.is_some(), |rail| rail.shadow(handed(theme)))
            .flex()
            .flex_col()
            .items_center()
            .py(px(space::RAIL_PAD))
            .gap(px(space::RAIL_SECTION))
            .on_hover(cx.listener(|shell, hovered: &bool, _, cx| shell.rail_hovered(*hovered, cx)))
            .child(
                div()
                    .id("woven-rail-space")
                    .flex_none()
                    .size(px(size::RAIL_HEAD))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(radius::CELL))
                    .bg(rgba(theme.fill2))
                    .text_size(px(text::CUE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgba(theme.ink))
                    .child(self.snapshot.monogram())
                    .on_click(cx.listener(|shell, _, _, cx| shell.act(SheetAction::FindSpace, cx))),
            )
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
                                .child(crate::cell::monogram(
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
                            .child(crate::cell::monogram(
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
        let tint = match glass::translucent(self.snapshot.surface) {
            true => theme.bezel,
            false => theme.glass_solid,
        };
        placed("woven-bezel", shown)
            .when(glass::translucent(self.snapshot.surface), |bezel| {
                bezel.child(glass::plate(shown.radius, glass::dark(theme)))
            })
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
}

fn handed(theme: &Theme) -> Vec<BoxShadow> {
    let mut shadows = hairline(theme).to_vec();
    shadows.push(line(theme.glass_line));
    shadows
}

fn placed(id: &'static str, shown: &Surface) -> Stateful<gpui::Div> {
    div()
        .id(id)
        .absolute()
        .left(px(shown.rect.x))
        .top(px(shown.rect.y))
        .w(px(shown.rect.width))
        .h(px(shown.rect.height))
        .rounded(px(shown.radius))
}

pub(crate) fn frosted(
    id: &'static str,
    theme: &'static Theme,
    shown: &Surface,
    snapshot: &Snapshot,
) -> Stateful<gpui::Div> {
    let style = snapshot.surface;
    placed(id, shown)
        .when(glass::translucent(style), |surface| {
            surface.child(glass::plate(shown.radius, glass::dark(theme)))
        })
        .shadow(glass::shadows(theme))
        .bg(glass::fill(theme, style))
}

impl Render for WovenShell {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = theme_of(window);
        self.viewport_height = window.viewport_size().height.into();
        let shown = self.surface(self.viewport_height);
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
                let at = Pt::new(event.position.x.into(), event.position.y.into());
                match event.pressed_button {
                    Some(MouseButton::Left) => shell.drag_to(at, Instant::now(), cx),
                    _ => {
                        shell.pointer_at(at.x, cx);
                        shell.pointer_moved(at, Instant::now(), cx);
                    }
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|shell, _, _, cx| shell.release(cx)),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|shell, _, _, cx| shell.release(cx)),
            )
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
    use crate::edge_sense::Edge;
    use crate::glass::Plate;
    use crate::handoff::Phase;
    use crate::model::{AgentState, AgentSummary as Agent, Ask, Handover, SurfaceStyle, Tier};

    #[derive(Default)]
    struct Recorder {
        placed: RefCell<Vec<f32>>,
        selected: RefCell<Vec<u64>>,
        focused: RefCell<Vec<(String, Option<u64>)>>,
        workspaces: RefCell<Vec<Option<String>>>,
        handoffs: RefCell<Vec<(String, u64, Move)>>,
        answers: RefCell<Vec<(String, Answer)>>,
        stops: RefCell<Vec<String>>,
        sheet: RefCell<Vec<SheetAction>>,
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

        fn workspace(&self, agent: Option<&str>, _: &mut App) {
            self.workspaces.borrow_mut().push(agent.map(Into::into));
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

        fn sheet(&self, action: SheetAction, _: &mut App) {
            self.sheet.borrow_mut().push(action);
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
            space: "Nordic Bank".into(),
            tabs: vec![
                tab(1, "Docs", "https://docs.example", false),
                tab(2, "Mail", "https://mail.example", false),
                tab(3, "News", "", false),
            ],
            selected: 1,
            ..Default::default()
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
    fn a_page_with_a_clear_edge_keeps_the_rail_until_it_turns_out_to_be_a_web_app(
        cx: &mut TestAppContext,
    ) {
        let mut clear = snapshot();
        clear.page.edge = Some(Edge::Clear);
        let (shell, _, cx) = open(cx, clear.clone());
        shell.update(cx, |shell, cx| shell.pointer_at(600., cx));
        assert_eq!(shell.read_with(cx, |shell, _| shell.mode()), Mode::Rail);
        let mut busy = clear.clone();
        busy.page.edge = Some(Edge::Busy);
        shell.update(cx, |shell, cx| shell.set_snapshot(busy, cx));
        assert_eq!(shell.read_with(cx, |shell, _| shell.mode()), Mode::Bezel);
        let always = Snapshot {
            slimming: model::Slimming::AlwaysRail,
            ..clear
        };
        shell.update(cx, |shell, cx| shell.set_snapshot(always, cx));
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
    fn clicking_a_rail_tab_asks_the_host_to_select_it(cx: &mut TestAppContext) {
        let (shell, host, cx) = open(cx, snapshot());
        let rail = surface_of(&shell, cx).rect;
        let first = point(
            px(rail.x + size::RAIL / 2.),
            px(rail.y + layout::rail_first_tab(0) + size::RAIL_TAB_HEIGHT / 2.),
        );
        let second = point(
            first.x,
            first.y + px(size::RAIL_TAB_HEIGHT + space::LIST_GAP),
        );
        cx.simulate_click(second, Modifiers::none());
        cx.simulate_click(first, Modifiers::none());
        assert_eq!(*host.selected.borrow(), [2, 1]);
        let head = point(first.x, px(rail.y + space::RAIL_PAD + size::RAIL_HEAD / 2.));
        cx.simulate_click(head, Modifiers::none());
        assert_eq!(*host.sheet.borrow(), [SheetAction::FindSpace]);
    }

    #[gpui::test]
    fn the_glass_plate_follows_the_surface_style(cx: &mut TestAppContext) {
        glass::set_host(record);
        let (shell, _, cx) = open(cx, snapshot());
        let rail = surface_of(&shell, cx);
        assert_eq!(
            PLATES.take(),
            [Plate {
                bounds: bounds(&rail),
                radius: radius::RAIL,
                dark: false
            }]
        );
        let solid = Snapshot {
            surface: SurfaceStyle::Solid,
            selected: 2,
            ..snapshot()
        };
        shell.update(cx, |shell, cx| shell.set_snapshot(solid, cx));
        cx.run_until_parked();
        assert_eq!(PLATES.take(), [], "a solid surface asks for no glass");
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

    pub(crate) fn drawn<V: 'static>(
        label: &str,
        view: &gpui::Entity<V>,
        cx: &mut VisualTestContext,
    ) -> bool {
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

    #[gpui::test]
    fn the_agent_foot_row_opens_its_log_and_thread_and_vanishes_when_idle(cx: &mut TestAppContext) {
        let (shell, host, cx) = open(cx, with(vec![working(4)]));
        open_sheet(&shell, cx);
        assert!(!drawn("Stop", &shell, cx), "the drawer opened by itself");
        shell.update(cx, |shell, cx| shell.agent_pressed(&"task-1".into(), cx));
        assert_eq!(*host.focused.borrow(), [("task-1".to_string(), Some(4))]);
        assert!(drawn("Stop", &shell, cx), "the activity drawer didn't open");
        pressed("Open Thread", &shell, cx, |shell, cx| {
            shell.open_workspace("task-1", cx)
        });
        assert_eq!(*host.workspaces.borrow(), [Some("task-1".to_string())]);
        let idle = with(vec![Agent::new("task-1", "Claude", AgentState::Idle)]);
        shell.update(cx, |shell, cx| shell.set_snapshot(idle, cx));
        assert!(!drawn("Stop", &shell, cx), "an idle agent kept its row");
        assert!(shell.read_with(cx, |shell, _| shell.drawer().open().is_none()));
        assert_eq!(
            host.workspaces.borrow().last(),
            Some(&None),
            "a resting agent kept its workspace"
        );
    }

    #[gpui::test]
    fn a_permission_card_answers_for_the_task_or_denies_and_leaves_with_the_ask(
        cx: &mut TestAppContext,
    ) {
        let (shell, host, cx) = open(cx, with(vec![asking()]));
        open_sheet(&shell, cx);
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
    fn a_handoff_steps_in_to_the_thread_hands_back_and_stops(cx: &mut TestAppContext) {
        let (shell, host, cx) = open(cx, with(vec![handing(9)]));
        open_sheet(&shell, cx);
        let phase = |cx: &mut VisualTestContext| {
            shell.read_with(cx, |shell, _| shell.handoff().map(|handoff| handoff.phase))
        };
        assert_eq!(phase(cx), Some(Phase::Asked));
        pressed("Step In", &shell, cx, |shell, cx| {
            shell.handoff_move(Move::StepIn, cx)
        });
        assert_eq!(phase(cx), Some(Phase::Yours));
        assert_eq!(*host.workspaces.borrow(), [Some("task-1".to_string())]);
        pressed("Hand Back", &shell, cx, |shell, cx| {
            shell.handoff_move(Move::HandBack, cx)
        });
        shell.update(cx, |shell, cx| {
            shell.set_snapshot(with(vec![working(4)]), cx)
        });
        assert_eq!(phase(cx), None, "the amber stayed after the tab went back");
        shell.update(cx, |shell, cx| shell.stop_agent("task-1", cx));
        assert_eq!(*host.stops.borrow(), ["task-1"]);
        assert_eq!(host.workspaces.borrow().last(), Some(&None));
        assert_eq!(
            *host.handoffs.borrow(),
            [
                ("task-1".to_string(), 9, Move::StepIn),
                ("task-1".to_string(), 9, Move::HandBack)
            ]
        );
    }

    fn with_archive() -> Snapshot {
        Snapshot {
            archive: (1..=3)
                .map(|tab| model::Archived {
                    tab: 100 + tab,
                    space: 1,
                    at: 0,
                    title: format!("Closed {tab}"),
                    url: "https://closed.example".into(),
                    closed: 0,
                })
                .collect(),
            downloads: vec![model::Download {
                id: 7,
                name: "statement.pdf".into(),
                progress: Some(0.5),
            }],
            ..snapshot()
        }
    }

    #[gpui::test]
    fn the_history_tray_survives_a_diagonal_toward_its_far_corner(cx: &mut TestAppContext) {
        let (shell, host, cx) = open(cx, with_archive());
        open_sheet(&shell, cx);
        let sheet = shell.read_with(cx, |shell, _| shell.sheet_rect());
        let history = sheet::foot_rect(sheet, Tray::History);
        let downloads = sheet::foot_rect(sheet, Tray::Downloads);
        let start = Instant::now();
        let apex = Pt::new(history.x + history.width / 2., history.y + 4.);
        shell.update(cx, |shell, cx| {
            shell.foot_hovered(Tray::History, apex, start, cx)
        });
        assert_eq!(
            shell.read_with(cx, |shell, _| shell.tray()),
            Some(Tray::History)
        );
        let tray = sheet::tray_rect(sheet, 3);
        let goal = Pt::new(tray.right() - 6., tray.y + 6.);
        for step in 1..=10u64 {
            let t = step as f32 / 10.;
            let at = Pt::new(
                apex.x + (goal.x - apex.x) * t,
                apex.y + (goal.y - apex.y) * t,
            );
            shell.update(cx, |shell, cx| {
                shell.pointer_moved(at, start + Duration::from_millis(step * 15), cx)
            });
            assert_eq!(
                shell.read_with(cx, |shell, _| shell.tray()),
                Some(Tray::History),
                "the tray dropped at step {step}"
            );
        }
        assert!(
            drawn("Closed 1", &shell, cx),
            "the tray lists recently closed tabs"
        );
        shell.update(cx, |shell, cx| shell.act(SheetAction::Reopen(101), cx));
        let away = Pt::new(downloads.x + 2., downloads.bottom() + 20.);
        shell.update(cx, |shell, cx| {
            shell.pointer_moved(away, start + Duration::from_millis(400), cx)
        });
        assert_eq!(shell.read_with(cx, |shell, _| shell.tray()), None);
        assert_eq!(*host.sheet.borrow(), [SheetAction::Reopen(101)]);
    }

    #[gpui::test]
    fn passing_over_the_downloads_icon_inside_the_corridor_keeps_history_open(
        cx: &mut TestAppContext,
    ) {
        let (shell, _, cx) = open(cx, with_archive());
        open_sheet(&shell, cx);
        let sheet = shell.read_with(cx, |shell, _| shell.sheet_rect());
        let history = sheet::foot_rect(sheet, Tray::History);
        let start = Instant::now();
        let apex = Pt::new(history.x + 2., history.y + 2.);
        shell.update(cx, |shell, cx| {
            shell.foot_hovered(Tray::History, apex, start, cx)
        });
        let tray = sheet::tray_rect(sheet, 3);
        let inside = Pt::new(tray.x + 4., tray.bottom() - 2.);
        shell.update(cx, |shell, cx| {
            shell.foot_hovered(
                Tray::Downloads,
                inside,
                start + Duration::from_millis(30),
                cx,
            )
        });
        assert_eq!(
            shell.read_with(cx, |shell, _| shell.tray()),
            Some(Tray::History)
        );
        let later = start + Duration::from_secs(2);
        let elsewhere = sheet::foot_rect(sheet, Tray::Downloads);
        let on = Pt::new(elsewhere.x + 4., elsewhere.bottom() - 2.);
        shell.update(cx, |shell, cx| {
            shell.foot_hovered(Tray::Downloads, on, later, cx)
        });
        assert_eq!(
            shell.read_with(cx, |shell, _| shell.tray()),
            Some(Tray::Downloads),
            "a deliberate move to the other icon still switches"
        );
    }

    #[gpui::test]
    fn dragging_a_tab_inside_the_sheet_never_offers_a_split(cx: &mut TestAppContext) {
        let (shell, host, cx) = open(cx, snapshot());
        open_sheet(&shell, cx);
        let start = Instant::now();
        shell.update(cx, |shell, cx| {
            shell.press(2, Pt::new(60., 200.));
            for step in 1..=10u64 {
                let at = Pt::new(60. + step as f32, 200. + step as f32 * 20.);
                shell.drag_to(at, start + Duration::from_millis(step * 40), cx);
            }
            shell.release(cx);
        });
        assert!(host.sheet.borrow().is_empty(), "{:?}", host.sheet.borrow());
    }

    #[gpui::test]
    fn dragging_past_the_sheet_onto_the_edge_splits_after_the_dwell(cx: &mut TestAppContext) {
        let (shell, host, cx) = open(cx, snapshot());
        open_sheet(&shell, cx);
        let sheet = shell.read_with(cx, |shell, _| shell.sheet_rect());
        let start = Instant::now();
        let edge = Pt::new(sheet.right() + 30., 300.);
        shell.update(cx, |shell, cx| {
            shell.press(2, Pt::new(60., 300.));
            shell.drag_to(edge, start, cx);
        });
        assert_eq!(
            shell.read_with(cx, |shell, _| shell.drop_zone()),
            Zone::Pending(Side::Left, motion::SPLIT_DWELL)
        );
        assert!(
            host.sheet.borrow().is_empty(),
            "the zone showed before the dwell"
        );
        shell.update(cx, |shell, cx| {
            shell.drag_dwelt(start + motion::SPLIT_DWELL, cx)
        });
        shell.update(cx, |shell, cx| shell.release(cx));
        assert_eq!(
            *host.sheet.borrow(),
            [
                SheetAction::DropZone(Some(Side::Left)),
                SheetAction::DropZone(None),
                SheetAction::Split(2, Side::Left)
            ]
        );
    }
}
