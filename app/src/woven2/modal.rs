use std::cell::RefCell;
use std::ffi::c_void;
use std::rc::Rc;

use browser::log;
use browser::navigator::Navigator;
use browser::shell::{Browser, Command};
use browser::suggestions::Suggestion as Row;
use browser::woven2_thread::WovenThreadHost;
use gpui::{
    App, Bounds, Context, Entity, Focusable, IntoElement, Render, SharedString, Subscription,
    TitlebarOptions, WeakEntity, Window, WindowBackgroundAppearance, WindowBounds, WindowHandle,
    WindowKind, WindowOptions, div, point, prelude::*, px, size,
};
use woven_ui::field::{
    self, Composer, ComposerState, Effort, FieldAction, FieldAnchor, FieldHost, FieldMode,
    ModelChoice, OneField, Placement, SUGGESTIONS, Submit, Suggestion, TREFOIL, TREFOIL_GAP,
};
use woven_ui::layout::{self, Rect};
use woven_ui::stage::{Command as StageCommand, Stage, StageHost, StageView};
use woven_ui::thread::{TileFocusState, docked_width};
use woven_ui::tokens::{size as sizes, space};
use woven_ui::{AgentSummary, Snapshot};

use super::pill::SHADOW;
use crate::{Bar, COMMAND_BAR, bc, ns_view, platform, update_app};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Shown {
    Field {
        window: bc::bc_id,
        placement: Placement,
        tab: u64,
    },
    Stage {
        window: bc::bc_id,
    },
    Thread {
        window: bc::bc_id,
    },
}

impl Shown {
    fn window(self) -> bc::bc_id {
        match self {
            Shown::Field { window, .. } | Shown::Stage { window } | Shown::Thread { window } => {
                window
            }
        }
    }
}

pub(super) fn knot_room(placement: Placement) -> f32 {
    match placement {
        Placement::EmptySpace => TREFOIL + TREFOIL_GAP,
        Placement::NewTab | Placement::Address => 0.,
    }
}

pub(super) fn field_height(
    placement: Placement,
    mode: FieldMode,
    suggestions: usize,
    menu: Option<usize>,
    chips: usize,
) -> f32 {
    let list = |rows: usize, row: f32| {
        let rows = rows as f32;
        space::DETACHED + 2. * space::PILL_PAD + rows * row + (rows - 1.).max(0.) * space::LIST_GAP
    };
    let mut height = sizes::FIELD;
    if placement.anchor() == FieldAnchor::Top && suggestions > 0 {
        height += list(suggestions.min(SUGGESTIONS), sizes::CELL);
    }
    if mode == FieldMode::Ask {
        height += space::DETACHED + sizes::COMPOSER;
        if let Some(rows) = menu {
            height += list(rows, sizes::CELL - 4.);
        }
    }
    if placement == Placement::EmptySpace && chips > 0 {
        let rows = chips.min(field::CHIPS).div_ceil(3) as f32;
        height += space::SHEET_SECTION + rows * sizes::CELL + (rows - 1.) * space::DETACHED;
    }
    height + knot_room(placement)
}

pub(super) fn top_pad(placement: Placement) -> f32 {
    match placement {
        Placement::Address => woven_ui::capsule::pill_top(0.).min(SHADOW),
        Placement::NewTab | Placement::EmptySpace => SHADOW,
    }
}

pub(super) fn field_window(
    placement: Placement,
    viewport_width: f32,
    viewport_height: f32,
    height: f32,
) -> Rect {
    let pill_top = woven_ui::capsule::pill_top(0.);
    let bar = field::frame(
        placement.anchor(),
        viewport_width,
        viewport_height,
        0.,
        pill_top,
    );
    let pad_top = top_pad(placement);
    let top = (bar.y - knot_room(placement) - pad_top).max(0.);
    Rect {
        x: (bar.x - SHADOW).max(0.),
        y: top,
        width: bar.width + 2. * SHADOW,
        height: (height + pad_top + SHADOW).min(viewport_height - top),
    }
}

pub(super) fn effort_name(effort: Effort) -> &'static str {
    match effort {
        Effort::Low => "low",
        Effort::Medium => "medium",
        Effort::High => "high",
    }
}

pub(super) fn suggestions(rows: &[Row]) -> Vec<Suggestion> {
    (rows.iter())
        .filter(|row| !row.url.is_empty())
        .take(SUGGESTIONS)
        .map(|row| Suggestion {
            title: match row.text.is_empty() {
                true => row.url.as_str().into(),
                false => row.text.as_ref().into(),
            },
            url: row.url.as_str().into(),
        })
        .collect()
}

fn models(cx: &App) -> Vec<ModelChoice> {
    let Some(agents) = browser::agents::global(cx) else {
        return Vec::new();
    };
    let offered = browser::model_menu::offered(agents.read(cx));
    (offered.agents.into_iter())
        .flat_map(|agent| {
            let listed = match agent.models.is_empty() {
                true => vec![(
                    agent.model_id.clone(),
                    (agent.model.clone()).map_or_else(|| agent.name.to_string(), |m| m.to_string()),
                )],
                false => agent.models.clone(),
            };
            (listed.into_iter()).map(move |(id, label)| ModelChoice {
                provider: agent.id.as_ref().into(),
                id: id.into(),
                label: label.into(),
            })
        })
        .collect()
}

fn agent_named<'a>(agents: &'a [AgentSummary], name: &str) -> Option<&'a AgentSummary> {
    (agents.iter()).find(|agent| agent.name.as_ref() == name || agent.id.as_ref() == name)
}

pub(crate) struct Modal {
    field: Entity<OneField>,
    stage: Option<Entity<StageView>>,
    thread: Option<(Entity<WovenThreadHost>, Subscription)>,
    shown: Option<Shown>,
    typed: String,
    suggested: usize,
    chips: usize,
    viewport: (f32, f32),
    ui_view: *mut c_void,
    placed: Option<Rect>,
}

pub(super) fn thread_rect(viewport: (f32, f32), sidebar: f32, folded: bool, docked: bool) -> Rect {
    let (width, height) = viewport;
    match (docked, folded) {
        (true, _) => Rect {
            x: 0.,
            y: 0.,
            width: docked_width().min(width),
            height,
        },
        (false, true) => full(viewport),
        (false, false) => {
            let x = sidebar.clamp(0., width);
            Rect {
                x,
                y: 0.,
                width: width - x,
                height,
            }
        }
    }
}

fn sidebar_edge(window: bc::bc_id, height: f32, cx: &App) -> f32 {
    let pinned = super::woven_of(window).is_some_and(|woven| woven.read(cx).pinned());
    match pinned {
        true => layout::sheet(height).rect.right(),
        false => 0.,
    }
}

impl Modal {
    fn place_thread(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Shown::Thread { window: browser }) = self.shown else {
            return;
        };
        let Some((thread, _)) = &self.thread else {
            return;
        };
        let thread = thread.clone();
        let host = thread.read(cx);
        let workspace = host.workspace().clone();
        let paused = matches!(
            host.focus_state(cx),
            TileFocusState::InteractingPaused { .. }
        );
        let folded = host.folded();
        let docked = workspace.read(cx).docked();
        if docked && !paused {
            workspace.update(cx, |workspace, cx| workspace.set_docked(false, cx));
            window.focus(&thread.focus_handle(cx), cx);
        }
        let docked = docked && paused;
        let sidebar = sidebar_edge(browser, self.viewport.1, cx);
        let rect = thread_rect(self.viewport, sidebar, folded, docked);
        if self.placed == Some(rect) {
            return;
        }
        log!("browser: ui2 thread placed docked {docked} folded {folded}");
        self.placed = Some(rect);
        window.resize(size(px(rect.width), px(rect.height)));
        place(self.ui_view, rect, !docked);
    }

    fn dock_thread(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some((thread, _)) = &self.thread else {
            return false;
        };
        let host = thread.read(cx);
        let paused = matches!(
            host.focus_state(cx),
            TileFocusState::InteractingPaused { .. }
        );
        if !paused {
            return false;
        }
        let workspace = host.workspace().clone();
        workspace.update(cx, |workspace, cx| workspace.set_docked(true, cx));
        let ui_view = self.ui_view;
        let rect = thread_rect(self.viewport, 0., true, true);
        self.placed = Some(rect);
        log!("browser: ui2 thread docked beside the page");
        window.resize(size(px(rect.width), px(rect.height)));
        place(ui_view, rect, false);
        cx.notify();
        true
    }

    fn fit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Shown::Field { placement, .. }) = self.shown else {
            return;
        };
        let field = self.field.read(cx);
        let menu = (field.composer().menu)
            .map(|pill| field.composer().options(pill).len())
            .filter(|rows| *rows > 0);
        let height = field_height(placement, field.mode(), self.suggested, menu, self.chips);
        let (width, viewport_height) = self.viewport;
        let shown = field_window(placement, width, viewport_height, height);
        window.resize(size(px(shown.width), px(shown.height)));
        unsafe { platform::host_set_overlay_height(COMMAND_BAR, shown.height.into()) };
    }

    fn typed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Shown::Field { .. }) = self.shown else {
            return;
        };
        let field = self.field.read(cx);
        let typed = field.input().read(cx).text().to_string();
        if typed == self.typed {
            return;
        }
        self.typed = typed;
        if field.mode() == FieldMode::Search && !self.typed.trim().is_empty() {
            Bar.suggest(None, &self.typed, false);
        } else {
            self.suggested = 0;
            self.field
                .update(cx, |field, cx| field.set_suggestions(Vec::new(), cx));
            self.fit(window, cx);
        }
    }

    fn hide(&mut self, cx: &mut Context<Self>) {
        let Some(shown) = self.shown.take() else {
            return;
        };
        log!("browser: ui2 modal hidden");
        self.stage = None;
        self.thread = None;
        self.placed = None;
        self.suggested = 0;
        self.typed.clear();
        self.field
            .update(cx, |field, cx| field.set_suggestions(Vec::new(), cx));
        unsafe {
            platform::host_hide_overlay(COMMAND_BAR);
            bc::bc_window_focus_page(shown.window());
        }
        let window = shown.window();
        cx.defer(move |cx| super::pill::set_hidden(window, false, cx));
        cx.notify();
    }
}

impl Render for Modal {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let root = div().id("ui2-modal").size_full();
        match (self.shown, &self.stage) {
            (Some(Shown::Stage { .. }), Some(stage)) => root.child(stage.clone()),
            (Some(Shown::Thread { .. }), _) => match &self.thread {
                Some((thread, _)) => root.child(thread.clone()),
                None => root,
            },
            (Some(Shown::Field { placement, .. }), _) => root
                .px(px(SHADOW))
                .pb(px(SHADOW))
                .pt(px(top_pad(placement) + knot_room(placement)))
                .child(self.field.clone()),
            _ => root,
        }
    }
}

#[derive(Clone)]
struct ModalSlot {
    window: WindowHandle<Modal>,
    entity: WeakEntity<Modal>,
}

thread_local! {
    static MODAL: RefCell<Option<ModalSlot>> = const { RefCell::new(None) };
}

fn modal() -> Option<WindowHandle<Modal>> {
    MODAL.with_borrow(|slot| slot.as_ref().map(|slot| slot.window))
}

fn modal_entity() -> Option<Entity<Modal>> {
    MODAL.with_borrow(|slot| slot.as_ref().and_then(|slot| slot.entity.upgrade()))
}

fn hide_later(cx: &mut App) {
    if let Some(modal) = modal() {
        cx.defer(move |cx| _ = modal.update(cx, |modal, _, cx| modal.hide(cx)));
    }
}

struct FieldGlue;

impl FieldHost for FieldGlue {
    fn field(&self, action: FieldAction, cx: &mut App) {
        let Some(entity) = modal_entity() else {
            return;
        };
        let shown = entity.read(cx).shown;
        let Some(Shown::Field {
            window,
            placement,
            tab,
        }) = shown
        else {
            return;
        };
        match action {
            FieldAction::Submit(Submit::Search(typed)) => {
                let url = (Bar.typed_url(&typed)).or_else(|| Bar.search_url(None, &typed));
                let Some(url) = url else {
                    return;
                };
                log!("browser: ui2 field opens {placement:?}");
                match placement {
                    Placement::Address if tab != 0 => Bar.navigate(tab, &url, &typed),
                    _ => Bar.open_tab(&url, &typed, false),
                }
            }
            FieldAction::Submit(Submit::Ask {
                prompt,
                model,
                effort,
                tier,
            }) => {
                log!("browser: ui2 field asks {}", model.provider);
                Bar.run_task_at_rest(
                    &model.provider,
                    &prompt,
                    tier,
                    Some(model.id.to_string()),
                    Some(effort_name(effort)),
                    Default::default(),
                    Default::default(),
                    Vec::new(),
                    cx,
                );
            }
            FieldAction::OpenPinned(pinned) => {
                if let Some((_, engine, _)) = super::live(window) {
                    Navigator::select_tab(engine.as_ref(), pinned, cx);
                }
            }
            FieldAction::ConnectProvider => {
                cx.defer(|cx| {
                    crate::settings::woven2::open(
                        Some(woven_ui::settings::SettingsRoom::Providers),
                        cx,
                    );
                });
            }
            FieldAction::Dismiss => {}
        }
        hide_later(cx);
    }
}

struct StageGlue {
    window: bc::bc_id,
}

impl StageHost for StageGlue {
    fn stage(&self, command: StageCommand, cx: &mut App) {
        let Some((shell, engine, _)) = super::live(self.window) else {
            return;
        };
        log!("browser: ui2 stage {command:?}");
        let leaves = match command {
            StageCommand::Enter(space) => {
                Navigator::select_space(engine.as_ref(), space, cx);
                true
            }
            StageCommand::Leave => true,
            StageCommand::NewSpace => {
                shell.update(cx, |shell, cx| shell.run(Command::NewSpace, "ui2", cx));
                true
            }
            StageCommand::CreateSpace(name) => {
                let space = shell.read(cx).space();
                let profile = unsafe { bc::bc_space_profile(space) };
                let created = engine.create_space(&name, profile, space, cx);
                if created != 0 {
                    Navigator::select_space(engine.as_ref(), created, cx);
                }
                true
            }
            StageCommand::Rename(space, name) => {
                engine.rename_space(space, &name, cx);
                false
            }
            StageCommand::Delete(space) => {
                engine.delete_space(space, cx);
                false
            }
            StageCommand::Restore(space, _) => {
                engine.undo_delete_space(space.id, cx);
                false
            }
            StageCommand::OpenAgent(name) => {
                let agents = (super::snapshot_of(self.window, cx)).map(|s| s.agents);
                if let Some(agent) = agents.as_deref().and_then(|all| agent_named(all, &name)) {
                    let id = agent.id.clone();
                    let window = self.window;
                    cx.defer(move |cx| _ = super::open_thread(window, &id, cx));
                }
                true
            }
        };
        if leaves {
            hide_later(cx);
        }
    }
}

pub(crate) fn open_modal(cx: &mut App) -> Option<*mut c_void> {
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            point(px(0.), px(0.)),
            size(px(sizes::FIELD_WIDTH), px(sizes::FIELD)),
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
    let opened = cx.open_window(options, |window, cx| {
        cx.new(|cx| {
            let composer = ComposerState::new(Vec::new(), Composer::default());
            let field =
                cx.new(|cx| OneField::new(Rc::new(FieldGlue), Placement::NewTab, composer, cx));
            cx.observe_in(&field, window, |modal: &mut Modal, _, window, cx| {
                modal.fit(window, cx)
            })
            .detach();
            let input = field.read(cx).input().clone();
            cx.observe_in(&input, window, |modal: &mut Modal, _, window, cx| {
                modal.typed(window, cx)
            })
            .detach();
            Modal {
                field,
                stage: None,
                thread: None,
                shown: None,
                typed: String::new(),
                suggested: 0,
                chips: 0,
                viewport: (0., 0.),
                ui_view: std::ptr::null_mut(),
                placed: None,
            }
        })
    });
    let modal = match opened {
        Ok(modal) => modal,
        Err(error) => {
            log!("browser: ui2 field couldn't open: {error}");
            return None;
        }
    };
    let view = modal.update(cx, |_, window, _| ns_view(window)).ok()?;
    let entity = modal.entity(cx).ok()?.downgrade();
    MODAL.set(Some(ModalSlot {
        window: modal,
        entity,
    }));
    unsafe {
        platform::host_add_overlay(COMMAND_BAR, view, 0., modal_dismissed);
        platform::host_set_overlay_elevation(COMMAND_BAR, 0., 0., 0., 0., 0.);
    }
    log!("browser: ui2 field opened");
    Some(view)
}

fn show(ui_view: *mut c_void, shown: Rect) {
    place(ui_view, shown, true);
}

fn place(ui_view: *mut c_void, shown: Rect, keyboard: bool) {
    unsafe {
        platform::host_set_overlay_radius(COMMAND_BAR, 0.);
        platform::host_set_overlay_height(COMMAND_BAR, shown.height.into());
        platform::host_show_overlay(
            COMMAND_BAR,
            ui_view,
            false,
            shown.x.into(),
            shown.y.into(),
            shown.width.into(),
        );
        #[cfg(target_os = "macos")]
        if keyboard {
            platform::host_take_overlay_keyboard(COMMAND_BAR);
        }
        #[cfg(not(target_os = "macos"))]
        let _ = keyboard;
    }
}

fn viewport(snapshot: &Snapshot, cx: &App, window: bc::bc_id) -> (f32, f32) {
    match super::live(window) {
        Some((shell, ..)) => {
            let size = shell.read(cx).at_page_corner(0., 0., 0.).1;
            let width: f32 = size.width.into();
            let height: f32 = size.height.into();
            (
                match width > 0. {
                    true => width,
                    false => snapshot.window_width,
                },
                height,
            )
        }
        None => (snapshot.window_width, 0.),
    }
}

pub(crate) fn field(window: bc::bc_id, editing: Option<(u64, SharedString)>, cx: &mut App) {
    let (Some(modal), Some((_, _, ui_view)), Some(snapshot)) =
        (modal(), super::live(window), super::snapshot_of(window, cx))
    else {
        return;
    };
    let placement = match (&editing, snapshot.tabs.is_empty()) {
        (Some(_), _) => Placement::Address,
        (None, true) => Placement::EmptySpace,
        (None, false) => Placement::NewTab,
    };
    log!("browser: ui2 field shown {placement:?}");
    let pinned: Vec<_> = snapshot.pinned().cloned().collect();
    let viewport = viewport(&snapshot, cx, window);
    let models = models(cx);
    _ = modal.update(cx, |modal, window_of, cx| {
        modal.shown = Some(Shown::Field {
            window,
            placement,
            tab: editing.as_ref().map_or(0, |(tab, _)| *tab),
        });
        modal.stage = None;
        modal.thread = None;
        modal.viewport = viewport;
        modal.ui_view = ui_view;
        modal.chips = pinned.len();
        modal.suggested = 0;
        modal.typed.clear();
        modal.field.update(cx, |field, cx| {
            field.set_pinned(pinned, snapshot.surface, cx);
            field.set_models(models, cx);
            field.set_suggestions(Vec::new(), cx);
            field.show(placement, FieldMode::Search, window_of, cx);
        });
        if let Some((_, url)) = editing {
            let input = modal.field.read(cx).input().clone();
            input.update(cx, |input, cx| input.reset(url, window_of, cx));
        }
        let height = field_height(
            placement,
            FieldMode::Search,
            modal.suggested,
            None,
            modal.chips,
        );
        let rect = field_window(placement, viewport.0, viewport.1, height);
        window_of.resize(size(px(rect.width), px(rect.height)));
        show(ui_view, rect);
        cx.notify();
    });
    super::pill::set_hidden(window, true, cx);
}

pub(crate) fn suggested(text: String, rows: Vec<Row>, cx: &mut App) {
    let Some(modal) = modal() else {
        return;
    };
    _ = modal.update(cx, |modal, window, cx| {
        if !matches!(modal.shown, Some(Shown::Field { .. })) || text != modal.typed {
            return;
        }
        let rows = suggestions(&rows);
        modal.suggested = rows.len();
        modal
            .field
            .update(cx, |field, cx| field.set_suggestions(rows, cx));
        modal.fit(window, cx);
    });
}

pub(super) fn stage(window: bc::bc_id, cx: &mut App) {
    let (Some(modal), Some((_, _, ui_view)), Some(snapshot)) =
        (modal(), super::live(window), super::snapshot_of(window, cx))
    else {
        return;
    };
    log!("browser: ui2 stage shown");
    let viewport = viewport(&snapshot, cx, window);
    let stage = Stage::new(snapshot.spaces, snapshot.space_id, snapshot.agents);
    _ = modal.update(cx, |modal, window_of, cx| {
        let view = cx.new(|cx| StageView::new(Rc::new(StageGlue { window }), stage, cx));
        window_of.focus(&view.focus_handle(cx), cx);
        modal.stage = Some(view);
        modal.thread = None;
        modal.shown = Some(Shown::Stage { window });
        modal.viewport = viewport;
        modal.ui_view = ui_view;
        let (width, height) = viewport;
        window_of.resize(size(px(width), px(height)));
        show(
            ui_view,
            Rect {
                x: 0.,
                y: 0.,
                width,
                height,
            },
        );
        cx.notify();
    });
    super::pill::set_hidden(window, true, cx);
}

fn full(viewport: (f32, f32)) -> Rect {
    let (width, height) = viewport;
    Rect {
        x: 0.,
        y: 0.,
        width,
        height,
    }
}

fn showing(modal: &Modal, window: bc::bc_id, agent: &str, cx: &App) -> bool {
    modal.shown == Some(Shown::Thread { window })
        && (modal.thread.as_ref())
            .is_some_and(|(thread, _)| thread.read(cx).live().thread.agent.id.as_ref() == agent)
}

pub(super) fn thread(window: bc::bc_id, agent: &str, cx: &mut App) -> bool {
    let (Some(modal), Some((shell, _, ui_view)), Some(snapshot)) =
        (modal(), super::live(window), super::snapshot_of(window, cx))
    else {
        return false;
    };
    let viewport = viewport(&snapshot, cx, window);
    let shown = modal.update(cx, |modal, window_of, cx| {
        if !showing(modal, window, agent, cx) {
            let Some(thread) = WovenThreadHost::open(agent, shell, cx) else {
                return false;
            };
            let closes = cx.observe_in(
                &thread,
                window_of,
                move |modal: &mut Modal, thread, window_of, cx| {
                    let moved = thread.update(cx, |thread, _| thread.take_moved());
                    if thread.read(cx).closed() {
                        modal.hide(cx);
                        cx.defer(move |cx| super::thread_closed(window, cx));
                        return;
                    }
                    modal.place_thread(window_of, cx);
                    if !moved.is_empty() {
                        cx.defer(move |cx| super::thread_moved(window, moved, cx));
                    }
                },
            );
            modal.thread = Some((thread, closes));
        }
        let Some((thread, _)) = &modal.thread else {
            return false;
        };
        let thread = thread.clone();
        window_of.focus(&thread.focus_handle(cx), cx);
        thread
            .read(cx)
            .workspace()
            .clone()
            .update(cx, |workspace, cx| workspace.set_docked(false, cx));
        modal.stage = None;
        modal.shown = Some(Shown::Thread { window });
        modal.viewport = viewport;
        modal.ui_view = ui_view;
        modal.placed = None;
        modal.place_thread(window_of, cx);
        cx.notify();
        true
    });
    let shown = shown.unwrap_or(false);
    log!("browser: ui2 thread {agent} shown {shown}");
    shown
}

pub(super) fn close_thread(window: bc::bc_id, cx: &mut App) {
    if let Some(modal) = modal() {
        _ = modal.update(cx, |modal, window_of, cx| {
            if modal.shown == Some(Shown::Thread { window }) && !modal.dock_thread(window_of, cx) {
                modal.hide(cx);
            }
        });
    }
}

pub(super) fn feed(window: bc::bc_id, snapshot: &Snapshot, cx: &mut App) {
    let Some(modal) = modal() else {
        return;
    };
    _ = modal.update(cx, |modal, _, cx| {
        if modal.shown != Some(Shown::Stage { window }) {
            return;
        }
        if let Some(stage) = &modal.stage {
            let (spaces, agents) = (snapshot.spaces.clone(), snapshot.agents.clone());
            stage.update(cx, |stage, cx| stage.set_spaces(spaces, agents, cx));
        }
    });
}

pub(crate) extern "C" fn modal_dismissed() {
    update_app(|cx| {
        if let Some(modal) = modal() {
            _ = modal.update(cx, |modal, _, cx| {
                let shown = modal.shown.take();
                if let Some(Shown::Thread { window }) = shown {
                    cx.defer(move |cx| super::thread_closed(window, cx));
                }
                if let Some(shown) = shown {
                    let window = shown.window();
                    cx.defer(move |cx| super::pill::set_hidden(window, false, cx));
                    modal.stage = None;
                    modal.thread = None;
                    modal.placed = None;
                    modal.typed.clear();
                    cx.notify();
                }
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_tab_opens_dead_centre_and_the_address_opens_from_the_pill() {
        let height = field_height(Placement::NewTab, FieldMode::Search, 0, None, 0);
        assert_eq!(height, sizes::FIELD);
        let centre = field_window(Placement::NewTab, 1200., 800., height);
        assert_eq!(centre.y + SHADOW + sizes::FIELD / 2., 400.);
        assert_eq!(centre.x + centre.width / 2., 600.);
        let empty = field_window(
            Placement::EmptySpace,
            1200.,
            800.,
            field_height(Placement::EmptySpace, FieldMode::Search, 0, None, 0),
        );
        assert_eq!(
            empty.y + SHADOW + TREFOIL + TREFOIL_GAP,
            centre.y + SHADOW,
            "the bar sits at the Empty Space height, the knot above it"
        );
        let top = field_window(Placement::Address, 1200., 800., height);
        assert_eq!(
            top.y + top_pad(Placement::Address),
            woven_ui::capsule::pill_top(0.)
        );
    }

    #[test]
    fn the_window_grows_with_suggestions_composer_menu_and_chips() {
        let bare = field_height(Placement::Address, FieldMode::Search, 0, None, 0);
        let listed = field_height(Placement::Address, FieldMode::Search, 3, None, 0);
        assert_eq!(
            listed - bare,
            space::DETACHED + 2. * space::PILL_PAD + 3. * sizes::CELL + 2. * space::LIST_GAP
        );
        let centred = field_height(Placement::NewTab, FieldMode::Search, 3, None, 0);
        assert_eq!(centred, bare, "a centred field never lists suggestions");
        let asking = field_height(Placement::NewTab, FieldMode::Ask, 0, None, 0);
        assert_eq!(asking - bare, space::DETACHED + sizes::COMPOSER);
        let menu = field_height(Placement::NewTab, FieldMode::Ask, 0, Some(3), 0);
        assert!(menu > asking);
        let chips = field_height(Placement::EmptySpace, FieldMode::Search, 0, None, 4);
        let none = field_height(Placement::EmptySpace, FieldMode::Search, 0, None, 0);
        assert_eq!(
            chips - none,
            space::SHEET_SECTION + 2. * sizes::CELL + space::DETACHED
        );
    }

    #[test]
    fn engine_suggestions_become_field_rows() {
        let row = |url: &str, text: &str| Row {
            url: url.into(),
            text: SharedString::from(text.to_string()),
            ..Row::default()
        };
        let rows = suggestions(&[
            row("https://a.example/", "A"),
            row("", "search for a"),
            row("https://b.example/", ""),
        ]);
        let shown: Vec<(&str, &str)> = rows.iter().map(|r| (&*r.title, &*r.url)).collect();
        assert_eq!(
            shown,
            [
                ("A", "https://a.example/"),
                ("https://b.example/", "https://b.example/")
            ]
        );
        assert_eq!(
            Effort::ALL.map(effort_name),
            ["low", "medium", "high"],
            "efforts use the CLI's names"
        );
    }

    #[test]
    fn the_thread_sits_beside_the_sidebar_folds_over_it_and_docks_to_its_chat() {
        let viewport = (1440., 900.);
        let beside = thread_rect(viewport, 292., false, false);
        assert_eq!((beside.x, beside.width, beside.height), (292., 1148., 900.));
        assert_eq!(thread_rect(viewport, 0., false, false), full(viewport));
        assert_eq!(
            thread_rect(viewport, 292., true, false),
            full(viewport),
            "a focused tile folds the sidebar away"
        );
        let docked = thread_rect(viewport, 292., true, true);
        assert_eq!((docked.x, docked.width), (0., docked_width()));
        assert_eq!(thread_rect((300., 900.), 292., false, true).width, 300.);
    }

    #[test]
    fn the_stage_finds_an_agent_by_its_name() {
        let agents = [
            AgentSummary::new("task-1", "Research", woven_ui::AgentState::Working),
            AgentSummary::new("task-2", "Inbox", woven_ui::AgentState::Waiting),
        ];
        assert_eq!(
            agent_named(&agents, "Inbox").map(|a| &*a.id),
            Some("task-2")
        );
        assert!(agent_named(&agents, "Nobody").is_none());
    }
}
