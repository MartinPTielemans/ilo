use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui::{
    Animation, AnimationExt, App, BoxShadow, Context, FocusHandle, FontWeight, KeyDownEvent,
    MouseButton, MouseMoveEvent, Render, Stateful, Subscription, Task, Window, WindowAppearance,
    div, linear_color_stop, linear_gradient, point, prelude::*, px, rgba,
};

use crate::agents_row::{Answer, Drawer};
use crate::chrome::{Chrome, Dwell, Mode, SHEET_RIGHT};
use crate::corridor::{HoverCorridor, Verdict};
use crate::drag::{Side, SplitDrag, Zone};
use crate::glass;
use crate::handoff::{Handoff, Move};
use crate::icon::{Icon, icon};
use crate::layout::{self, Ambient, Pt, Rect, Surface};
use crate::model::{self, AgentState, AgentSummary, Snapshot};
use crate::sheet::{self, Tray};
use crate::tokens::{Theme, motion, size, space};

pub const DRAG_SLOP: f32 = 4.;
pub const CARD_HOLD: Duration = Duration::from_secs(4);
pub const TOAST_HOLD: Duration = Duration::from_secs(6);
pub const TOAST_HINT: &str = "Hover edge or click to open";

#[derive(Clone, Debug, PartialEq)]
pub enum SheetAction {
    PinTab(u64),
    CloseTab(u64),
    DuplicateTab(u64),
    FavoriteTab(u64),
    MoveTab(u64, u64),
    SplitTab(u64),
    NewTab,
    NewSpace,
    NewAgent,
    SwitchSpace(u64),
    ToggleFolder(u64),
    OpenDownload(u64),
    Downloads,
    Reopen(u64),
    History,
    PlayPause(u64),
    StageOverview,
    Settings,
    FocusPage,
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

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Jump {
    pub query: String,
    pub at: usize,
}

impl Jump {
    pub fn matches<'a>(&self, snapshot: &'a Snapshot) -> Vec<&'a model::SpaceSummary> {
        let query = self.query.trim().to_lowercase();
        (snapshot.spaces.iter())
            .filter(|space| query.is_empty() || space.name.to_lowercase().contains(&query))
            .collect()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TabMenu {
    pub tab: u64,
    pub at: Pt,
    pub spaces: bool,
}

pub fn amber_agent(snapshot: &Snapshot) -> Option<&AgentSummary> {
    (snapshot.agents.iter()).find(|agent| {
        agent.state.amber() || (agent.state == AgentState::Waiting && agent.ask.is_some())
    })
}

pub fn toast_title(agent: &AgentSummary) -> String {
    let what = match agent.state {
        AgentState::Handoff => "Needs you",
        _ => "Approval",
    };
    match agent.site.is_empty() {
        true => format!("Agent paused · {what}"),
        false => format!("Agent paused · {what} on {}", agent.site),
    }
}

pub struct WovenShell {
    pub(crate) host: Rc<dyn Host>,
    snapshot: Snapshot,
    chrome: Chrome,
    dwell: Option<Task<()>>,
    placed: f32,
    drawer: Drawer,
    workspace: Option<Arc<str>>,
    handoff: Option<Handoff>,
    tray: Option<OpenTray>,
    pressed: Option<(u64, Pt)>,
    drag: Option<SplitDrag>,
    drag_dwell: Option<Task<()>>,
    viewport_height: f32,
    jump: Option<Jump>,
    menu: Option<TabMenu>,
    card: Option<u64>,
    card_timer: Option<Task<()>>,
    toast: bool,
    toast_timer: Option<Task<()>>,
    focus: Option<FocusHandle>,
    wants_key: bool,
    active: bool,
    activation: Option<Subscription>,
}

impl WovenShell {
    pub fn new(host: Rc<dyn Host>, snapshot: Snapshot) -> Self {
        let chrome = Chrome::new();
        let handoff = Handoff::follow(None, &snapshot.agents);
        let ambient = Ambient {
            leak: amber_agent(&snapshot).is_some(),
            toast: None,
            download: (snapshot.active_download()).map(pill_width),
        };
        Self {
            host,
            placed: layout::panel_width(chrome.mode(), ambient),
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
            jump: None,
            menu: None,
            card: None,
            card_timer: None,
            toast: false,
            toast_timer: None,
            focus: None,
            wants_key: false,
            active: false,
            activation: None,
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

    pub fn jump(&self) -> Option<&Jump> {
        self.jump.as_ref()
    }

    pub fn menu(&self) -> Option<TabMenu> {
        self.menu
    }

    pub fn card(&self) -> Option<u64> {
        self.card
    }

    pub fn toast(&self) -> bool {
        self.toast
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
        if step == Move::StepIn {
            self.close_workspace(cx);
        }
        self.host.handoff(&handoff.agent, handoff.tab, step, cx);
        if step == Move::Stop {
            return self.stop_agent(&handoff.agent, cx);
        }
        self.handoff = Some(handoff.step(step));
        cx.notify();
    }

    pub fn act(&mut self, action: SheetAction, cx: &mut Context<Self>) {
        if matches!(action, SheetAction::Downloads | SheetAction::History) {
            self.tray = None;
        }
        self.menu = None;
        self.host.sheet(action, cx);
        cx.notify();
    }

    pub fn mode(&self) -> Mode {
        match self.jump.is_some() {
            true => Mode::Sheet,
            false => self.chrome.mode(),
        }
    }

    pub fn pinned(&self) -> bool {
        self.chrome.pinned()
    }

    pub fn panel_width(&self) -> f32 {
        self.placed
    }

    pub fn toggle_pinned(&mut self, cx: &mut Context<Self>) {
        let dwell = self.chrome.toggle_pinned();
        self.follow(dwell, cx);
        cx.notify();
    }

    pub fn find_space(&mut self, cx: &mut Context<Self>) {
        if self.jump.is_some() {
            return self.close_jump(true, cx);
        }
        let at = (self.snapshot.spaces.iter())
            .position(|space| space.id == self.snapshot.space_id)
            .unwrap_or(0);
        self.jump = Some(Jump {
            query: String::new(),
            at,
        });
        self.menu = None;
        self.tray = None;
        self.wants_key = true;
        self.follow(Dwell::Keep, cx);
        cx.notify();
    }

    pub fn close_jump(&mut self, give_back: bool, cx: &mut Context<Self>) {
        if self.jump.take().is_none() {
            return;
        }
        if give_back {
            self.host.sheet(SheetAction::FocusPage, cx);
        }
        self.follow(Dwell::Keep, cx);
        cx.notify();
    }

    pub fn jump_key(&mut self, key: &str, typed: Option<&str>, cx: &mut Context<Self>) {
        let Some(mut jump) = self.jump.take() else {
            return;
        };
        let count = jump.matches(&self.snapshot).len();
        match key {
            "escape" => {
                self.jump = Some(jump);
                return self.close_jump(true, cx);
            }
            "enter" => {
                let picked = jump
                    .matches(&self.snapshot)
                    .get(jump.at)
                    .map(|space| space.id);
                self.jump = Some(jump);
                self.close_jump(true, cx);
                if let Some(id) = picked {
                    self.act(SheetAction::SwitchSpace(id), cx);
                }
                return;
            }
            "up" => jump.at = jump.at.saturating_sub(1),
            "down" => jump.at = (jump.at + 1).min(count.saturating_sub(1)),
            "backspace" => {
                if jump.query.pop().is_some() {
                    jump.at = 0;
                }
            }
            _ => {
                let typed: String = (typed.unwrap_or_default().chars())
                    .filter(|c| !c.is_control())
                    .collect();
                if !typed.is_empty() {
                    jump.query.push_str(&typed);
                    jump.at = 0;
                }
            }
        }
        self.jump = Some(jump);
        cx.notify();
    }

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.jump.is_none() {
            return;
        }
        let keystroke = &event.keystroke;
        if keystroke.modifiers.platform || keystroke.modifiers.control {
            if keystroke.modifiers.shift && keystroke.key == "s" {
                self.close_jump(true, cx);
                cx.stop_propagation();
            }
            return;
        }
        self.jump_key(&keystroke.key, keystroke.key_char.as_deref(), cx);
        cx.stop_propagation();
    }

    pub fn open_menu(&mut self, tab: u64, at: Pt, cx: &mut Context<Self>) {
        self.menu = Some(TabMenu {
            tab,
            at,
            spaces: false,
        });
        self.tray = None;
        cx.notify();
    }

    pub fn menu_spaces(&mut self, spaces: bool, cx: &mut Context<Self>) {
        if let Some(menu) = self.menu.as_mut() {
            menu.spaces = spaces;
            cx.notify();
        }
    }

    pub fn close_menu(&mut self, cx: &mut Context<Self>) {
        if self.menu.take().is_some() {
            cx.notify();
        }
    }

    pub fn set_snapshot(&mut self, snapshot: Snapshot, cx: &mut Context<Self>) {
        if snapshot == self.snapshot {
            return;
        }
        let was_amber = amber_agent(&self.snapshot).is_some();
        let was_active = self.snapshot.active_download().map(|download| download.id);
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
        if (self.menu).is_some_and(|menu| !self.snapshot.tabs.iter().any(|tab| tab.id == menu.tab))
        {
            self.menu = None;
        }
        self.follow_card(was_active, cx);
        self.follow_toast(was_amber, cx);
        self.follow(Dwell::Keep, cx);
        cx.notify();
    }

    fn follow_card(&mut self, was_active: Option<u64>, cx: &mut Context<Self>) {
        let active = self.snapshot.active_download().map(|download| download.id);
        if active.is_none() {
            self.card = None;
            self.card_timer = None;
            return;
        }
        if active == was_active {
            return;
        }
        self.card = active;
        self.card_timer = Some(cx.spawn(async move |shell, cx| {
            cx.background_executor().timer(CARD_HOLD).await;
            shell
                .update(cx, |shell, cx| {
                    shell.card = None;
                    shell.card_timer = None;
                    shell.follow(Dwell::Keep, cx);
                    cx.notify();
                })
                .ok();
        }));
    }

    fn follow_toast(&mut self, was_amber: bool, cx: &mut Context<Self>) {
        let amber = amber_agent(&self.snapshot).is_some();
        if !amber {
            self.toast = false;
            self.toast_timer = None;
            return;
        }
        if was_amber {
            return;
        }
        self.toast = true;
        self.toast_timer = Some(cx.spawn(async move |shell, cx| {
            cx.background_executor().timer(TOAST_HOLD).await;
            shell
                .update(cx, |shell, cx| {
                    shell.toast = false;
                    shell.toast_timer = None;
                    shell.follow(Dwell::Keep, cx);
                    cx.notify();
                })
                .ok();
        }));
    }

    pub fn open_from_toast(&mut self, cx: &mut Context<Self>) {
        self.toast = false;
        self.toast_timer = None;
        self.chrome.pointer_at(0.);
        self.chrome.dwell_elapsed();
        self.follow(Dwell::Keep, cx);
        cx.notify();
    }

    pub fn pointer_at(&mut self, x: f32, cx: &mut Context<Self>) {
        if self.drag.is_some() {
            return;
        }
        if self.jump.is_some() && !self.active && x > SHEET_RIGHT {
            self.close_jump(false, cx);
        }
        let dwell = self.chrome.pointer_at(x);
        self.follow(dwell, cx);
    }

    pub(crate) fn sheet_hovered(&mut self, hovered: bool, cx: &mut Context<Self>) {
        if self.drag.is_some() {
            return;
        }
        self.chrome.sheet_hovered(hovered);
        self.follow(Dwell::Keep, cx);
    }

    fn ambient(&self) -> Ambient {
        let toast = (amber_agent(&self.snapshot))
            .filter(|_| self.toast)
            .map(|agent| layout::toast_width(&toast_title(agent)));
        let download =
            self.snapshot
                .active_download()
                .map(|download| match self.card == Some(download.id) {
                    true => layout::DOWNLOAD_CARD,
                    false => pill_width(download),
                });
        Ambient {
            leak: amber_agent(&self.snapshot).is_some(),
            toast,
            download,
        }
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
        if self.mode() != Mode::Sheet {
            self.tray = None;
            self.menu = None;
        }
        let width = layout::panel_width(self.mode(), self.ambient());
        if width != self.placed {
            self.placed = width;
            self.host.place(width, cx);
            cx.notify();
        }
    }

    pub(crate) fn sheet_rect(&self) -> Rect {
        layout::sheet(self.viewport_height).rect
    }

    pub fn toggle_tray(&mut self, tray: Tray, at: Pt, now: Instant, cx: &mut Context<Self>) {
        if self.tray.is_some_and(|open| open.tray == tray) {
            self.tray = None;
            cx.notify();
            return;
        }
        let rows = sheet::tray_rows(&self.snapshot, tray);
        let target = sheet::tray_rect(self.sheet_rect(), rows);
        self.tray = Some(OpenTray {
            tray,
            corridor: HoverCorridor::new(at, target, now),
        });
        cx.notify();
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

    fn leak(&self, theme: &'static Theme) -> gpui::Div {
        let strip = layout::leak(self.viewport_height);
        let amber = theme.signal;
        let clear = amber & 0xFFFF_FF00;
        let fade = strip.height * 0.35;
        sheet::noted("Edge leak");
        div()
            .absolute()
            .left(px(strip.x))
            .top(px(strip.y))
            .w(px(strip.width))
            .h(px(strip.height))
            .rounded_tr(px(layout::LEAK_RADIUS))
            .rounded_br(px(layout::LEAK_RADIUS))
            .shadow(vec![BoxShadow {
                color: rgba(clear | 0x5C).into(),
                offset: point(px(0.), px(0.)),
                blur_radius: px(22.),
                spread_radius: px(5.),
                inset: false,
            }])
            .flex()
            .flex_col()
            .child(div().h(px(fade)).bg(linear_gradient(
                180.,
                linear_color_stop(rgba(clear), 0.),
                linear_color_stop(rgba(amber), 1.),
            )))
            .child(div().flex_1().bg(rgba(amber)))
            .child(div().h(px(fade)).bg(linear_gradient(
                180.,
                linear_color_stop(rgba(amber), 0.),
                linear_color_stop(rgba(clear), 1.),
            )))
    }

    fn toast_view(
        &self,
        theme: &'static Theme,
        plate: bool,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Div> {
        let agent = amber_agent(&self.snapshot).filter(|_| self.toast)?;
        let title = toast_title(agent);
        sheet::noted(&title);
        let style = self.snapshot.surface;
        let card = div()
            .id("woven-agent-toast")
            .relative()
            .flex_none()
            .max_w(px(layout::TOAST_MAX))
            .px(px(13.))
            .py(px(10.))
            .rounded(px(14.))
            .bg(glass::fill(theme, style))
            .shadow(glass::shadows(theme))
            .when(plate && glass::translucent(style), |card| {
                card.child(glass::plate(14., glass::dark(theme)))
            })
            .flex()
            .items_center()
            .gap(px(9.))
            .child(
                div()
                    .flex_none()
                    .size(px(size::STATUS_DOT))
                    .rounded_full()
                    .bg(rgba(theme.signal)),
            )
            .child(
                div()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .truncate()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgba(theme.ink))
                            .child(title),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(rgba(theme.ink3))
                            .child(TOAST_HINT),
                    ),
            )
            .on_click(cx.listener(|shell, _, _, cx| shell.open_from_toast(cx)));
        Some(
            div()
                .absolute()
                .left(px(space::FLOAT))
                .top_0()
                .h(px(self.viewport_height))
                .flex()
                .items_center()
                .child(card),
        )
    }

    fn download_float(
        &self,
        theme: &'static Theme,
        cx: &mut Context<Self>,
    ) -> Option<Stateful<gpui::Div>> {
        let download = self.snapshot.active_download()?.clone();
        let percent = (download.progress.unwrap_or(1.) * 100.).round() as u32;
        let style = self.snapshot.surface;
        let surface = |id: &'static str, corner: f32| {
            div()
                .id(id)
                .absolute()
                .left(px(space::FLOAT))
                .bottom(px(space::FLOAT))
                .rounded(px(corner))
                .bg(glass::fill(theme, style))
                .shadow(glass::shadows(theme))
                .when(glass::translucent(style), |surface| {
                    surface.child(glass::plate(corner, glass::dark(theme)))
                })
                .on_click(cx.listener(|shell, _, _, cx| shell.act(SheetAction::Downloads, cx)))
        };
        let name = download.name.to_string();
        if self.card == Some(download.id) {
            sheet::noted("Download card");
            let shown = match download.total > 0 {
                true => format!(
                    "{} / {}",
                    sheet::bytes(download.received),
                    sheet::bytes(download.total)
                ),
                false => format!("{percent}%"),
            };
            return Some(
                surface("woven-download-card", 16.)
                    .w(px(layout::DOWNLOAD_CARD))
                    .px(px(14.))
                    .py(px(12.))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .text_size(px(12.))
                            .child(
                                div()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(rgba(theme.ink))
                                    .child("Downloading"),
                            )
                            .child(div().text_color(rgba(theme.ink3)).child(shown)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .child(sheet::file_badge(theme, &name, 28., 20., 9.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .truncate()
                                            .text_size(px(13.))
                                            .font_weight(FontWeight::MEDIUM)
                                            .text_color(rgba(theme.ink))
                                            .child(name),
                                    )
                                    .child(sheet::progress(theme, download.progress, 6.)),
                            ),
                    ),
            );
        }
        sheet::noted("Download pill");
        Some(
            surface("woven-download-pill", layout::DOWNLOAD_PILL / 2.)
                .h(px(layout::DOWNLOAD_PILL))
                .max_w(px(layout::PILL_MAX))
                .px(px(12.))
                .flex()
                .items_center()
                .gap(px(8.))
                .text_size(px(12.))
                .child(icon(Icon::Download, 14., theme.ink2))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(rgba(theme.ink))
                        .child(name),
                )
                .child(
                    div()
                        .flex_none()
                        .text_color(rgba(theme.ink3))
                        .child(format!("{percent}%")),
                ),
        )
    }

    fn hidden(&self, theme: &'static Theme, cx: &mut Context<Self>) -> Stateful<gpui::Div> {
        let ambient = self.ambient();
        let download = self.download_float(theme, cx);
        let toast = self.toast_view(theme, download.is_none(), cx);
        div()
            .id("woven-hidden")
            .size_full()
            .when(ambient.leak, |hidden| hidden.child(self.leak(theme)))
            .children(toast)
            .children(download)
    }
}

pub fn pill_width(download: &model::Download) -> f32 {
    let percent = (download.progress.unwrap_or(1.) * 100.).round() as u32;
    layout::pill_width(&download.name, &format!("{percent}%"))
}

pub(crate) fn frosted(
    id: &'static str,
    theme: &'static Theme,
    shown: &Surface,
    snapshot: &Snapshot,
) -> Stateful<gpui::Div> {
    let style = snapshot.surface;
    div()
        .id(id)
        .absolute()
        .left(px(shown.rect.x))
        .top(px(shown.rect.y))
        .w(px(shown.rect.width))
        .h(px(shown.rect.height))
        .rounded(px(shown.radius))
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
        let focus = self.focus.get_or_insert_with(|| cx.focus_handle()).clone();
        if self.activation.is_none() {
            self.activation = Some(cx.observe_window_activation(window, |shell, window, cx| {
                shell.active = window.is_window_active();
                if !shell.active {
                    shell.close_jump(false, cx);
                }
            }));
        }
        if std::mem::take(&mut self.wants_key) {
            window.activate_window();
            window.focus(&focus, cx);
        }
        let mode = self.mode();
        let layer = match mode {
            Mode::Hidden => self.hidden(theme, cx),
            Mode::Sheet => self.sheet(theme, &layout::sheet(self.viewport_height), cx),
        };
        div()
            .id("woven-shell")
            .track_focus(&focus)
            .size_full()
            .relative()
            .on_key_down(cx.listener(Self::key_down))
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
    use crate::glass::Plate;
    use crate::handoff::Phase;
    use crate::model::{
        AgentState, AgentSummary as Agent, Ask, Download, Handover, SurfaceStyle, TabInfo, Tier,
    };
    use crate::tokens::radius;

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

    fn sheet_of(shell: &gpui::Entity<WovenShell>, cx: &mut VisualTestContext) -> Surface {
        let height = cx.update(|window, _| window.viewport_size().height.into());
        shell.read_with(cx, |_, _| layout::sheet(height))
    }

    fn bounds(surface: &Surface) -> Bounds<gpui::Pixels> {
        let rect = surface.rect;
        Bounds::new(
            point(px(rect.x), px(rect.y)),
            size(px(rect.width), px(rect.height)),
        )
    }

    fn mode(shell: &gpui::Entity<WovenShell>, cx: &mut VisualTestContext) -> Mode {
        shell.read_with(cx, |shell, _| shell.mode())
    }

    #[gpui::test]
    fn a_dwell_on_the_edge_opens_the_sheet_and_leaving_it_hides_it(cx: &mut TestAppContext) {
        let (shell, host, cx) = open(cx, snapshot());
        assert_eq!(mode(&shell, cx), Mode::Hidden);
        assert_eq!(shell.read_with(cx, |shell, _| shell.panel_width()), 0.);
        shell.update(cx, |shell, cx| shell.pointer_at(600., cx));
        shell.update(cx, |shell, cx| shell.pointer_at(0., cx));
        cx.executor()
            .advance_clock(motion::DWELL - Duration::from_millis(1));
        cx.run_until_parked();
        assert_eq!(mode(&shell, cx), Mode::Hidden);
        cx.executor().advance_clock(Duration::from_millis(1));
        cx.run_until_parked();
        assert_eq!(mode(&shell, cx), Mode::Sheet);
        shell.update(cx, |shell, cx| shell.pointer_at(150., cx));
        assert_eq!(mode(&shell, cx), Mode::Sheet);
        shell.update(cx, |shell, cx| shell.pointer_at(600., cx));
        assert_eq!(mode(&shell, cx), Mode::Hidden);
        assert_eq!(
            *host.placed.borrow(),
            [layout::SHEET_PANEL, 0.],
            "the host is told once per change, never per pointer move"
        );
    }

    #[gpui::test]
    fn a_quick_pass_over_the_edge_never_opens_the_sheet(cx: &mut TestAppContext) {
        let (shell, host, cx) = open(cx, snapshot());
        shell.update(cx, |shell, cx| {
            shell.pointer_at(2., cx);
            shell.pointer_at(40., cx);
        });
        cx.executor().advance_clock(motion::DWELL * 2);
        cx.run_until_parked();
        assert_eq!(mode(&shell, cx), Mode::Hidden);
        assert!(host.placed.borrow().is_empty());
    }

    #[gpui::test]
    fn an_agent_that_needs_you_lights_the_edge_with_a_toast_and_a_download_floats_a_card(
        cx: &mut TestAppContext,
    ) {
        let (shell, host, cx) = open(cx, snapshot());
        shell.update(cx, |shell, cx| {
            shell.set_snapshot(with(vec![handing(9)]), cx)
        });
        assert_eq!(mode(&shell, cx), Mode::Hidden);
        let title = "Agent paused · Needs you";
        assert!(drawn("Edge leak", &shell, cx));
        assert!(drawn(title, &shell, cx), "no toast beside the leak");
        let toast = layout::floating(layout::toast_width(title));
        assert_eq!(*host.placed.borrow(), [toast]);
        cx.executor().advance_clock(TOAST_HOLD);
        cx.run_until_parked();
        assert!(
            !drawn(title, &shell, cx),
            "the toast never folded into the leak"
        );
        assert!(drawn("Edge leak", &shell, cx));
        assert!(!drawn("Download pill", &shell, cx));
        let download = Download {
            id: 7,
            name: "statement.pdf".into(),
            progress: Some(0.4),
            received: 12_000_000,
            total: 48_000_000,
        };
        let downloading = Snapshot {
            downloads: vec![download.clone()],
            ..with(vec![handing(9)])
        };
        shell.update(cx, |shell, cx| shell.set_snapshot(downloading, cx));
        assert!(drawn("Download card", &shell, cx));
        assert!(!drawn("Download pill", &shell, cx));
        cx.executor().advance_clock(CARD_HOLD);
        cx.run_until_parked();
        assert!(
            drawn("Download pill", &shell, cx),
            "the card never became a pill"
        );
        shell.update(cx, |shell, cx| shell.set_snapshot(snapshot(), cx));
        assert!(!drawn("Download pill", &shell, cx));
        assert_eq!(
            *host.placed.borrow(),
            [
                toast,
                size::LEAK + layout::BLOOM,
                layout::floating(layout::DOWNLOAD_CARD),
                layout::floating(pill_width(&download)),
                0.
            ]
        );
    }

    #[gpui::test]
    fn a_guard_approval_lights_the_edge_too_and_the_toast_opens_the_sheet(cx: &mut TestAppContext) {
        let (shell, _, cx) = open(cx, snapshot());
        shell.update(cx, |shell, cx| shell.set_snapshot(with(vec![asking()]), cx));
        assert!(drawn("Edge leak", &shell, cx));
        assert!(drawn("Agent paused · Approval", &shell, cx));
        shell.update(cx, |shell, cx| shell.open_from_toast(cx));
        assert_eq!(mode(&shell, cx), Mode::Sheet);
        assert!(!shell.read_with(cx, |shell, _| shell.toast()));
    }

    #[gpui::test]
    fn the_pin_button_keeps_the_sheet_and_the_shortcut_hides_it(cx: &mut TestAppContext) {
        let (shell, _, cx) = open(cx, snapshot());
        open_sheet(&shell, cx);
        let sheet = sheet_of(&shell, cx).rect;
        let pin = point(
            px(sheet.right() - space::SHEET_PAD - sheet::FOOT_SIDE - sheet::DOCK / 2.),
            px(sheet.y + sheet::SHEET_TOP_PAD + sheet::TOP_ROW / 2.),
        );
        cx.simulate_click(pin, Modifiers::none());
        assert!(shell.read_with(cx, |shell, _| shell.pinned()));
        shell.update(cx, |shell, cx| shell.pointer_at(900., cx));
        assert_eq!(mode(&shell, cx), Mode::Sheet);
        shell.update(cx, |shell, cx| shell.toggle_pinned(cx));
        assert_eq!(mode(&shell, cx), Mode::Hidden);
        shell.update(cx, |shell, cx| shell.toggle_pinned(cx));
        assert_eq!(mode(&shell, cx), Mode::Sheet, "the shortcut opens it too");
    }

    #[gpui::test]
    fn the_sheet_draws_its_sections_in_order(cx: &mut TestAppContext) {
        let (shell, host, cx) = open(cx, with(vec![handing(9)]));
        open_sheet(&shell, cx);
        for label in [
            "Pin Sidebar",
            "New Tab",
            "AGENTS",
            "New Agent",
            "Step In",
            "Downloads",
            "History",
            "Stage Overview",
            "Settings",
        ] {
            assert!(drawn(label, &shell, cx), "no {label}");
        }
        assert!(
            !drawn("Needs you", &shell, cx),
            "the handoff card already says so"
        );
        let sheet = sheet_of(&shell, cx).rect;
        let new_tab = point(
            px(sheet.x + sheet.width / 2.),
            px(sheet.y
                + sheet::SHEET_TOP_PAD
                + sheet::TOP_ROW
                + sheet::SPACE_ROW
                + size::CELL / 2.),
        );
        cx.simulate_click(new_tab, Modifiers::none());
        assert_eq!(*host.sheet.borrow(), [SheetAction::NewTab]);
    }

    #[gpui::test]
    fn the_glass_plate_follows_the_surface_style(cx: &mut TestAppContext) {
        glass::set_host(record);
        let (shell, _, cx) = open(cx, snapshot());
        assert_eq!(PLATES.take(), [], "hidden draws no glass at all");
        open_sheet(&shell, cx);
        let sheet = sheet_of(&shell, cx);
        assert_eq!(
            PLATES.take(),
            [Plate {
                bounds: bounds(&sheet),
                radius: radius::SHEET,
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
        shell.update(cx, |shell, cx| shell.pointer_at(0., cx));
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
    fn a_handoff_steps_in_to_the_page_hands_back_and_stops(cx: &mut TestAppContext) {
        let (shell, host, cx) = open(cx, with(vec![handing(9)]));
        open_sheet(&shell, cx);
        shell.update(cx, |shell, cx| shell.open_workspace("task-1", cx));
        let phase = |cx: &mut VisualTestContext| {
            shell.read_with(cx, |shell, _| shell.handoff().map(|handoff| handoff.phase))
        };
        assert_eq!(phase(cx), Some(Phase::Asked));
        pressed("Step In", &shell, cx, |shell, cx| {
            shell.handoff_move(Move::StepIn, cx)
        });
        assert_eq!(phase(cx), Some(Phase::Yours));
        assert_eq!(
            *host.workspaces.borrow(),
            [Some("task-1".to_string()), None],
            "stepping in leaves the thread so nothing covers the page"
        );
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
                ..Default::default()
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

    fn spaced() -> Snapshot {
        Snapshot {
            space_id: 2,
            spaces: vec![
                model::SpaceSummary::named(1, "Acme Cloud"),
                model::SpaceSummary::named(2, "Nordic Bank"),
                model::SpaceSummary::named(3, "Meridian Health"),
            ],
            ..snapshot()
        }
    }

    #[gpui::test]
    fn the_space_pill_opens_a_jump_list_that_filters_and_switches(cx: &mut TestAppContext) {
        let (shell, host, cx) = open(cx, spaced());
        shell.update(cx, |shell, cx| shell.find_space(cx));
        assert_eq!(
            mode(&shell, cx),
            Mode::Sheet,
            "the jump list holds the sheet open"
        );
        assert!(drawn("Jump to Space", &shell, cx));
        assert!(drawn("+ New Space", &shell, cx));
        let at = |cx: &mut VisualTestContext| {
            shell.read_with(cx, |shell, _| shell.jump().map(|jump| jump.at))
        };
        assert_eq!(at(cx), Some(1), "it opens on the current Space");
        shell.update(cx, |shell, cx| shell.jump_key("m", Some("mer"), cx));
        assert!(drawn("Meridian Health", &shell, cx));
        assert!(!drawn("Acme Cloud", &shell, cx), "the filter kept Acme");
        assert_eq!(at(cx), Some(0));
        shell.update(cx, |shell, cx| shell.jump_key("enter", None, cx));
        assert!(shell.read_with(cx, |shell, _| shell.jump().is_none()));
        assert_eq!(
            *host.sheet.borrow(),
            [SheetAction::FocusPage, SheetAction::SwitchSpace(3)]
        );
        assert_eq!(
            mode(&shell, cx),
            Mode::Hidden,
            "closing lets the sheet hide"
        );
        shell.update(cx, |shell, cx| shell.find_space(cx));
        shell.update(cx, |shell, cx| shell.jump_key("escape", None, cx));
        assert!(shell.read_with(cx, |shell, _| shell.jump().is_none()));
    }

    #[gpui::test]
    fn a_right_click_on_a_tab_opens_its_menu_and_acts_on_that_tab(cx: &mut TestAppContext) {
        let (shell, host, cx) = open(cx, spaced());
        open_sheet(&shell, cx);
        shell.update(cx, |shell, cx| shell.open_menu(2, Pt::new(80., 200.), cx));
        for label in [
            "Pin Tab",
            "Add to Favorites",
            "Move to Space ›",
            "Open in Split View",
            "Duplicate Tab",
            "Close Tab",
        ] {
            assert!(drawn(label, &shell, cx), "no {label}");
        }
        shell.update(cx, |shell, cx| shell.menu_spaces(true, cx));
        assert!(drawn("Acme Cloud", &shell, cx));
        shell.update(cx, |shell, cx| shell.act(SheetAction::MoveTab(2, 1), cx));
        assert_eq!(shell.read_with(cx, |shell, _| shell.menu()), None);
        assert_eq!(*host.sheet.borrow(), [SheetAction::MoveTab(2, 1)]);
        shell.update(cx, |shell, cx| shell.open_menu(2, Pt::new(80., 200.), cx));
        shell.update(cx, |shell, cx| shell.pointer_at(900., cx));
        assert_eq!(mode(&shell, cx), Mode::Hidden);
        assert_eq!(
            shell.read_with(cx, |shell, _| shell.menu()),
            None,
            "the menu outlived its sheet"
        );
    }

    #[test]
    fn the_toast_names_what_the_agent_waits_for() {
        let mut agent = Agent {
            site: "linear.app".into(),
            ..Agent::new("a", "Claude", AgentState::Handoff)
        };
        assert_eq!(
            toast_title(&agent),
            "Agent paused · Needs you on linear.app"
        );
        agent.state = AgentState::Waiting;
        assert_eq!(toast_title(&agent), "Agent paused · Approval on linear.app");
    }
}
