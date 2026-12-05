use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    App, BoxShadow, Context, FocusHandle, Focusable, FontWeight, KeyDownEvent, Render,
    SharedString, Window, WindowAppearance, div, point, prelude::*, px, rgba,
};

use crate::cell::{Cell, line, monogram};
use crate::icon::Icon;
use crate::layout::Rect;
use crate::model::{self, AgentState, AgentSummary, SpaceSummary as Space, TabInfo};
use crate::tokens::{Theme, radius, size, space, text};

pub const FRAME_WIDTH: f32 = 1440.;
pub const FRAME_HEIGHT: f32 = 900.;
pub const FRONT_WIDTH: f32 = 688.;
pub const SIDE_WIDTH: f32 = 440.;
pub const WINDOW_GAP: f32 = 44.;
pub const FRONT_TOP: f32 = 122.;
pub const ASPECT: f32 = 0.625;
pub const LABEL_TOP: f32 = 20.;
pub const FRONT_NAME: f32 = 17.;
pub const SIDE_NAME: f32 = 14.;
pub const DOTS_HEIGHT: f32 = 30.;
pub const DOTS_BOTTOM: f32 = 34.;
pub const DOT: f32 = 8.;
pub const DOT_FRONT: f32 = 20.;
pub const AGENT_WIDTH: f32 = 220.;
pub const AGENTS_TOP: f32 = 40.;
pub const STRIP_TABS: usize = 8;

pub fn strip_of(space: &Space) -> (Vec<&TabInfo>, Vec<&TabInfo>) {
    let pinned: Vec<&TabInfo> = space.tabs.iter().filter(|tab| tab.pinned).collect();
    let room = STRIP_TABS.saturating_sub(pinned.len());
    let open = (space.tabs.iter())
        .filter(|tab| !tab.pinned)
        .take(room)
        .collect();
    (pinned.into_iter().take(STRIP_TABS).collect(), open)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    Space(usize),
    New,
    Agent(usize),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Enter(u64),
    Leave,
    NewSpace,
    CreateSpace(Arc<str>),
    Rename(u64, Arc<str>),
    Delete(u64),
    Restore(Space, usize),
    OpenAgent(Arc<str>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stage {
    spaces: Vec<Space>,
    agents: Vec<AgentSummary>,
    came_from: u64,
    focus: Focus,
    renaming: Option<(u64, String)>,
    creating: Option<String>,
    deleted: Option<(Space, usize)>,
}

impl Stage {
    pub fn new(spaces: Vec<Space>, current: u64, agents: Vec<AgentSummary>) -> Self {
        let at = spaces.iter().position(|space| space.id == current);
        Self {
            focus: at.map_or(Focus::New, Focus::Space),
            came_from: current,
            spaces,
            agents,
            renaming: None,
            creating: None,
            deleted: None,
        }
    }

    pub fn spaces(&self) -> &[Space] {
        &self.spaces
    }

    pub fn focus(&self) -> Focus {
        self.focus
    }

    pub fn came_from(&self) -> u64 {
        self.came_from
    }

    pub fn renaming(&self) -> Option<(u64, &str)> {
        (self.renaming.as_ref()).map(|(id, draft)| (*id, draft.as_str()))
    }

    pub fn creating(&self) -> Option<&str> {
        self.creating.as_deref()
    }

    pub fn start_create(&mut self) {
        self.renaming = None;
        self.focus = Focus::New;
        self.creating.get_or_insert_with(String::new);
    }

    pub fn commit_create(&mut self) -> Option<Command> {
        let draft = self.creating.take()?;
        let name = draft.trim();
        match name.is_empty() {
            true => Some(Command::NewSpace),
            false => Some(Command::CreateSpace(name.into())),
        }
    }

    pub fn can_undo(&self) -> bool {
        self.deleted.is_some()
    }

    pub fn active_agents(&self) -> Vec<&AgentSummary> {
        (self.agents.iter())
            .filter(|agent| agent.state != AgentState::Idle)
            .collect()
    }

    pub fn front(&self) -> usize {
        match self.focus {
            Focus::Space(at) => at,
            Focus::New => self.spaces.len(),
            Focus::Agent(_) => (self.spaces.iter())
                .position(|space| space.id == self.came_from)
                .unwrap_or(0),
        }
    }

    pub fn set_spaces(&mut self, spaces: Vec<Space>, agents: Vec<AgentSummary>) {
        let focused = match self.focus {
            Focus::Space(at) => self.spaces.get(at).map(|space| space.id),
            _ => None,
        };
        self.spaces = spaces;
        self.agents = agents;
        self.focus = match self.focus {
            Focus::Space(_) => focused
                .and_then(|id| self.spaces.iter().position(|space| space.id == id))
                .map_or(Focus::New, Focus::Space),
            Focus::Agent(at) => match self.active_agents().len() {
                0 => Focus::Space(self.front().min(self.spaces.len().saturating_sub(1))),
                shown => Focus::Agent(at.min(shown - 1)),
            },
            Focus::New => Focus::New,
        };
        if (self.renaming.as_ref()).is_some_and(|(id, _)| !self.spaces.iter().any(|s| s.id == *id))
        {
            self.renaming = None;
        }
    }

    pub fn step(&mut self, by: isize) {
        self.focus = match self.focus {
            Focus::Space(at) => {
                let last = self.spaces.len() as isize;
                match (at as isize + by).clamp(0, last) {
                    to if to == last => Focus::New,
                    to => Focus::Space(to as usize),
                }
            }
            Focus::New => match by < 0 && !self.spaces.is_empty() {
                true => Focus::Space((self.spaces.len() as isize + by).max(0) as usize),
                false => Focus::New,
            },
            Focus::Agent(at) => {
                let last = self.active_agents().len().saturating_sub(1) as isize;
                Focus::Agent((at as isize + by).clamp(0, last) as usize)
            }
        };
    }

    pub fn up(&mut self) {
        if !self.active_agents().is_empty() && !matches!(self.focus, Focus::Agent(_)) {
            self.focus = Focus::Agent(0);
        }
    }

    pub fn down(&mut self) {
        if matches!(self.focus, Focus::Agent(_)) {
            self.focus = match self.spaces.iter().position(|s| s.id == self.came_from) {
                Some(at) => Focus::Space(at),
                None => Focus::New,
            };
        }
    }

    pub fn point_at(&mut self, focus: Focus) {
        if focus != Focus::New {
            self.creating = None;
        }
        self.focus = focus;
    }

    pub fn choose(&mut self) -> Option<Command> {
        if let Some(command) = self.commit_rename() {
            return Some(command);
        }
        if self.creating.is_some() {
            return self.commit_create();
        }
        match self.focus {
            Focus::Space(at) => self.spaces.get(at).map(|space| Command::Enter(space.id)),
            Focus::New => {
                self.start_create();
                None
            }
            Focus::Agent(at) => {
                (self.active_agents().get(at)).map(|agent| Command::OpenAgent(agent.name.clone()))
            }
        }
    }

    pub fn escape(&mut self) -> Option<Command> {
        if self.creating.take().is_some() {
            return None;
        }
        match self.renaming.take() {
            Some(_) => None,
            None => Some(Command::Leave),
        }
    }

    pub fn start_rename(&mut self, id: u64) {
        if let Some(at) = self.spaces.iter().position(|space| space.id == id) {
            self.creating = None;
            self.focus = Focus::Space(at);
            self.renaming = Some((id, self.spaces[at].name.to_string()));
        }
    }

    pub fn type_text(&mut self, typed: &str) {
        if let Some(draft) = self.creating.as_mut() {
            draft.extend(typed.chars().filter(|c| !c.is_control()));
            return;
        }
        if let Some((_, draft)) = self.renaming.as_mut() {
            draft.extend(typed.chars().filter(|c| !c.is_control()));
        }
    }

    pub fn backspace(&mut self) {
        if let Some(draft) = self.creating.as_mut() {
            draft.pop();
            return;
        }
        if let Some((_, draft)) = self.renaming.as_mut() {
            draft.pop();
        }
    }

    pub fn commit_rename(&mut self) -> Option<Command> {
        let (id, draft) = self.renaming.take()?;
        let name: Arc<str> = draft.trim().into();
        let space = self.spaces.iter_mut().find(|space| space.id == id)?;
        match name.is_empty() || name == space.name {
            true => None,
            false => {
                space.name = name.clone();
                Some(Command::Rename(id, name))
            }
        }
    }

    pub fn delete(&mut self, id: u64) -> Option<Command> {
        if self.spaces.len() < 2 {
            return None;
        }
        let at = self.spaces.iter().position(|space| space.id == id)?;
        let space = self.spaces.remove(at);
        self.deleted = Some((space, at));
        if self.came_from == id {
            self.came_from = self.spaces[at.min(self.spaces.len() - 1)].id;
        }
        self.focus = Focus::Space(at.min(self.spaces.len() - 1));
        Some(Command::Delete(id))
    }

    pub fn undo_delete(&mut self) -> Option<Command> {
        let (space, at) = self.deleted.take()?;
        let at = at.min(self.spaces.len());
        self.spaces.insert(at, space.clone());
        self.focus = Focus::Space(at);
        Some(Command::Restore(space, at))
    }

    pub fn key(&mut self, key: &str, command: bool, typed: Option<&str>) -> Option<Command> {
        if self.renaming.is_some() || self.creating.is_some() {
            return match key {
                "enter" => self.choose(),
                "escape" => self.escape(),
                "backspace" => {
                    self.backspace();
                    None
                }
                _ => {
                    if let Some(typed) = typed.filter(|_| !command) {
                        self.type_text(typed);
                    }
                    None
                }
            };
        }
        match (key, command) {
            ("left", _) => self.step(-1),
            ("right", _) => self.step(1),
            ("up", _) => self.up(),
            ("down", _) => self.down(),
            ("enter", _) => return self.choose(),
            ("escape", _) => return self.escape(),
            ("backspace", true) => {
                if let Focus::Space(at) = self.focus {
                    let id = self.spaces.get(at)?.id;
                    return self.delete(id);
                }
            }
            ("z", true) => return self.undo_delete(),
            ("n", true) => {
                self.start_create();
                return None;
            }
            _ => {}
        }
        None
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub rect: Rect,
    pub front: bool,
    pub name_size: f32,
}

pub fn scale(viewport_width: f32, viewport_height: f32) -> f32 {
    (viewport_width / FRAME_WIDTH)
        .min(viewport_height / FRAME_HEIGHT)
        .max(0.25)
}

pub fn place(
    slot: usize,
    front: usize,
    viewport_width: f32,
    viewport_height: f32,
) -> Option<Placed> {
    let k = scale(viewport_width, viewport_height);
    let centre = viewport_width / 2.;
    let away = slot as isize - front as isize;
    let (width, x, y, name) = match away.unsigned_abs() {
        0 => (FRONT_WIDTH, centre, FRONT_TOP, FRONT_NAME),
        1 => {
            let step = FRONT_WIDTH / 2. + WINDOW_GAP + SIDE_WIDTH / 2.;
            let side = away.signum() as f32;
            let top = FRONT_TOP + (FRONT_WIDTH - SIDE_WIDTH) * ASPECT / 2.;
            (SIDE_WIDTH, centre + side * step * k, top, SIDE_NAME)
        }
        _ => return None,
    };
    let width = width * k;
    Some(Placed {
        rect: Rect {
            x: x - width / 2.,
            y: y * k,
            width,
            height: width * ASPECT,
        },
        front: away == 0,
        name_size: name,
    })
}

pub trait StageHost {
    fn stage(&self, command: Command, cx: &mut App);
}

pub struct StageView {
    host: Rc<dyn StageHost>,
    stage: Stage,
    focus_handle: FocusHandle,
}

impl StageView {
    pub fn new(host: Rc<dyn StageHost>, stage: Stage, cx: &mut Context<Self>) -> Self {
        Self {
            host,
            stage,
            focus_handle: cx.focus_handle(),
        }
    }

    pub fn stage(&self) -> &Stage {
        &self.stage
    }

    pub fn set_spaces(
        &mut self,
        spaces: Vec<Space>,
        agents: Vec<AgentSummary>,
        cx: &mut Context<Self>,
    ) {
        self.stage.set_spaces(spaces, agents);
        cx.notify();
    }

    fn run(&mut self, command: Option<Command>, cx: &mut Context<Self>) {
        if let Some(command) = command {
            self.host.stage(command, cx);
        }
        cx.notify();
    }

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        let command = keystroke.modifiers.platform || keystroke.modifiers.control;
        let typed = keystroke.key_char.as_deref();
        let out = self.stage.key(keystroke.key.as_str(), command, typed);
        self.run(out, cx);
        cx.stop_propagation();
    }

    fn window(
        &self,
        theme: &'static Theme,
        slot: usize,
        placed: Placed,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let space = self.stage.spaces.get(slot);
        let rect = placed.rect;
        let corner = rect.width * 0.021;
        let picture = div()
            .relative()
            .w(px(rect.width))
            .h(px(rect.height))
            .rounded(px(corner))
            .overflow_hidden()
            .flex()
            .items_center()
            .justify_center();
        let picture = match space {
            Some(space) => picture
                .bg(rgba(theme.lift))
                .shadow(vec![
                    line(theme.lift_line),
                    BoxShadow {
                        color: rgba(theme.glass_shadow).into(),
                        offset: point(px(0.), px(34.)),
                        blur_radius: px(90.),
                        spread_radius: px(0.),
                        inset: false,
                    },
                ])
                .child(miniature(theme, space, placed.front)),
            None => match self.stage.creating() {
                Some(draft) => {
                    let badge = match draft.trim().is_empty() {
                        true => "+".to_string(),
                        false => model::monogram(draft).to_string(),
                    };
                    let field_text: SharedString = match draft.is_empty() {
                        true => "Name your Space".into(),
                        false => format!("{draft}|").into(),
                    };
                    let field_ink = match draft.is_empty() {
                        true => theme.ink3,
                        false => theme.ink,
                    };
                    picture
                        .bg(rgba(theme.lift))
                        .shadow(vec![line(theme.lift_line)])
                        .child(
                            div()
                                .w(px(300.))
                                .flex()
                                .flex_col()
                                .items_center()
                                .gap(px(14.))
                                .child(
                                    div()
                                        .size(px(48.))
                                        .rounded(px(radius::CARD))
                                        .bg(rgba(theme.fill2))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_size(px(text::SPACE + 4.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgba(theme.ink))
                                        .child(badge),
                                )
                                .child(
                                    div()
                                        .text_size(px(text::SPACE))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(rgba(theme.ink))
                                        .child("New Space"),
                                )
                                .child(
                                    div()
                                        .w_full()
                                        .h(px(38.))
                                        .px(px(14.))
                                        .rounded(px(radius::CELL))
                                        .bg(rgba(theme.well))
                                        .shadow(vec![line(theme.well_line)])
                                        .flex()
                                        .items_center()
                                        .text_size(px(text::LABEL + 1.))
                                        .text_color(rgba(field_ink))
                                        .child(field_text),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .items_center()
                                        .gap(px(8.))
                                        .child(
                                            div()
                                                .id("woven-stage-cancel-new")
                                                .h(px(size::BUTTON))
                                                .px(px(14.))
                                                .rounded(px(radius::PILL))
                                                .bg(rgba(theme.fill))
                                                .hover(|b| b.bg(rgba(theme.fill2)))
                                                .flex()
                                                .items_center()
                                                .text_size(px(text::LABEL))
                                                .text_color(rgba(theme.ink2))
                                                .child("Cancel")
                                                .on_click(cx.listener(|view, _, _, cx| {
                                                    cx.stop_propagation();
                                                    view.stage.escape();
                                                    cx.notify();
                                                })),
                                        )
                                        .child(
                                            div()
                                                .id("woven-stage-confirm-new")
                                                .h(px(size::BUTTON))
                                                .px(px(16.))
                                                .rounded(px(radius::PILL))
                                                .bg(rgba(theme.button))
                                                .flex()
                                                .items_center()
                                                .text_size(px(text::LABEL))
                                                .font_weight(FontWeight::SEMIBOLD)
                                                .text_color(rgba(theme.button_ink))
                                                .child("Create Space")
                                                .on_click(cx.listener(|view, _, _, cx| {
                                                    cx.stop_propagation();
                                                    let out = view.stage.commit_create();
                                                    view.run(out, cx);
                                                })),
                                        ),
                                ),
                        )
                }
                None => picture
                    .bg(rgba(theme.well))
                    .shadow(vec![line(theme.well_line)])
                    .child(
                        div()
                            .size(px(44.))
                            .rounded_full()
                            .bg(rgba(theme.fill))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(px(text::SPACE))
                            .text_color(rgba(theme.ink2))
                            .child("+"),
                    ),
            },
        };
        let picture = match placed.front {
            true => picture,
            false => picture.child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .size_full()
                    .bg(rgba(theme.fill2)),
            ),
        };
        let name_ink = match (space.is_some(), placed.front) {
            (false, _) => theme.ink3,
            (true, true) => theme.ink,
            (true, false) => theme.ink2,
        };
        let renaming = self.stage.renaming();
        let label: SharedString = match (space, renaming) {
            (Some(space), Some((id, draft))) if id == space.id => format!("{draft}|").into(),
            (Some(space), _) => space.name.to_string().into(),
            (None, _) => "New Space".into(),
        };
        let focus = match space {
            Some(_) => Focus::Space(slot),
            None => Focus::New,
        };
        let id = space.map(|space| space.id);
        let name = div()
            .id(("woven-stage-name", slot))
            .h(px(24.))
            .flex()
            .items_center()
            .gap(px(10.))
            .text_size(px(placed.name_size))
            .font_weight(match space {
                Some(_) => FontWeight::SEMIBOLD,
                None => FontWeight::MEDIUM,
            })
            .text_color(rgba(name_ink))
            .when_some(space, |name, space| {
                name.child(monogram(theme, 22., model::monogram(&space.name)))
            })
            .child(label)
            .when_some(space, |name, space| {
                let tabs = space.tabs.len();
                let count = match tabs {
                    1 => "1 tab".to_string(),
                    tabs => format!("{tabs} tabs"),
                };
                name.child(
                    div()
                        .text_size(px(text::CUE))
                        .font_weight(FontWeight::NORMAL)
                        .text_color(rgba(theme.ink3))
                        .child(SharedString::from(format!("{} · {count}", space.profile))),
                )
            })
            .when_some(id, |name, id| {
                name.on_click(cx.listener(move |view, _, _, cx| {
                    view.stage.start_rename(id);
                    cx.notify();
                }))
            });
        div()
            .id(("woven-stage-window", slot))
            .absolute()
            .left(px(rect.x))
            .top(px(rect.y))
            .w(px(rect.width))
            .flex()
            .flex_col()
            .items_center()
            .child(
                div()
                    .id(("woven-stage-picture", slot))
                    .when(self.stage.focus == focus, |picture| {
                        picture
                            .rounded(px(corner + 3.))
                            .p(px(3.))
                            .bg(rgba(theme.fill2))
                    })
                    .child(picture)
                    .on_click(cx.listener(move |view, _, _, cx| {
                        if focus == Focus::New {
                            if view.stage.creating().is_none() {
                                view.stage.start_create();
                                cx.notify();
                            }
                            return;
                        }
                        view.stage.point_at(focus);
                        let out = view.stage.choose();
                        view.run(out, cx);
                    })),
            )
            .child(
                div()
                    .pt(px(LABEL_TOP))
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(9.))
                    .child(name)
                    .when_some(space, |label, space| label.child(strip(theme, space))),
            )
            .into_any_element()
    }

    fn dots(
        &self,
        theme: &'static Theme,
        viewport_height: f32,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let front = self.stage.front();
        let count = self.stage.spaces.len();
        div()
            .absolute()
            .left_0()
            .w_full()
            .top(px(viewport_height - DOTS_BOTTOM - DOTS_HEIGHT))
            .flex()
            .justify_center()
            .child(
                div()
                    .id("woven-stage-dots")
                    .h(px(DOTS_HEIGHT))
                    .pl(px(13.))
                    .pr(px(6.))
                    .rounded(px(DOTS_HEIGHT / 2.))
                    .bg(rgba(theme.glass_solid))
                    .shadow(vec![line(theme.glass_line)])
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .children((0..count).map(|at| {
                        div()
                            .id(("woven-stage-dot", at))
                            .flex_none()
                            .h(px(DOT))
                            .w(px(match at == front {
                                true => DOT_FRONT,
                                false => DOT,
                            }))
                            .rounded(px(DOT / 2.))
                            .bg(rgba(match at == front {
                                true => theme.ink2,
                                false => theme.ink4,
                            }))
                            .on_click(cx.listener(move |view, _, _, cx| {
                                view.stage.point_at(Focus::Space(at));
                                cx.notify();
                            }))
                    }))
                    .child(div().flex_none().w(px(0.5)).h(px(12.)).bg(rgba(theme.hair)))
                    .child(
                        div()
                            .id("woven-stage-add")
                            .size(px(22.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_color(rgba(theme.ink2))
                            .child("+")
                            .on_click(cx.listener(|view, _, _, cx| {
                                view.stage.start_create();
                                cx.notify();
                            })),
                    ),
            )
            .into_any_element()
    }

    fn agents(
        &self,
        theme: &'static Theme,
        viewport_width: f32,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        let active = self.stage.active_agents();
        if active.is_empty() {
            return None;
        }
        let width = active.len() as f32 * (AGENT_WIDTH + space::GRID_GAP) - space::GRID_GAP;
        let focus = self.stage.focus;
        let cells: Vec<Cell> = (active.iter().enumerate())
            .map(|(at, agent)| {
                let (cue, color) = match agent.state {
                    AgentState::Handoff => ("your step", theme.signal),
                    AgentState::Waiting => ("needs you", theme.signal),
                    _ => ("working", theme.ink3),
                };
                let name = agent.name.clone();
                let label = match agent.site.is_empty() {
                    true => agent.name.to_string(),
                    false => format!("{} · {}", agent.name, agent.site),
                };
                Cell::new(
                    ("woven-stage-agent", at),
                    theme,
                    AGENT_WIDTH,
                    Icon::Agent,
                    label,
                )
                .cue(cue, color)
                .look(match focus == Focus::Agent(at) {
                    true => crate::cell::Look::Lifted,
                    false => crate::cell::Look::Well,
                })
                .on_click(cx.listener(move |view, _, _, cx| {
                    view.stage.point_at(Focus::Agent(at));
                    view.run(Some(Command::OpenAgent(name.clone())), cx);
                }))
            })
            .collect();
        Some(
            div()
                .absolute()
                .top(px(AGENTS_TOP))
                .left(px((viewport_width - width) / 2.))
                .flex()
                .gap(px(space::GRID_GAP))
                .children(cells)
                .into_any_element(),
        )
    }
}

fn miniature(theme: &'static Theme, space: &Space, front: bool) -> impl IntoElement {
    let shown = space.shown();
    let title: SharedString =
        shown.map_or("Empty Space".into(), |tab| tab.title.to_string().into());
    let host: SharedString =
        shown.map_or("No open tabs yet".into(), |tab| host_of(&tab.url).into());
    let letter = match shown {
        Some(_) => model::monogram(&title),
        None => model::monogram(&space.name),
    };
    let icon = match front {
        true => 44.,
        false => 32.,
    };
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(space::CELL_GAP))
        .px(px(space::SHEET_PAD))
        .child(monogram(theme, icon, letter))
        .child(
            div()
                .max_w(px(FRONT_WIDTH / 2.))
                .truncate()
                .text_size(px(text::SPACE))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgba(theme.ink))
                .child(title),
        )
        .child(
            div()
                .text_size(px(text::CUE))
                .text_color(rgba(theme.ink3))
                .child(host),
        )
}

fn strip(theme: &'static Theme, space: &Space) -> impl IntoElement {
    let (kept, open) = strip_of(space);
    let tile = |tab: &TabInfo| {
        div()
            .flex_none()
            .size(px(24.))
            .rounded(px(8.))
            .flex()
            .items_center()
            .justify_center()
            .when(tab.id == space.selected, |tile| {
                tile.bg(rgba(theme.lift))
                    .shadow(vec![line(theme.lift_line)])
            })
            .child(monogram(theme, size::ICON, model::monogram(&tab.title)))
    };
    let divider = !kept.is_empty() && !open.is_empty();
    div()
        .flex()
        .items_center()
        .gap(px(1.))
        .children(kept.into_iter().map(tile))
        .when(divider, |strip| {
            strip.child(
                div()
                    .flex_none()
                    .w(px(0.5))
                    .h(px(14.))
                    .mx(px(7.))
                    .bg(rgba(theme.hair)),
            )
        })
        .children(open.into_iter().map(tile))
}

pub fn host_of(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    host.strip_prefix("www.").unwrap_or(host)
}

impl Focusable for StageView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for StageView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = matches!(
            window.appearance(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        );
        let theme = Theme::of(dark);
        let viewport = window.viewport_size();
        let (width, height): (f32, f32) = (viewport.width.into(), viewport.height.into());
        let front = self.stage.front();
        let windows: Vec<gpui::AnyElement> = (0..=self.stage.spaces.len())
            .filter_map(|slot| Some((slot, place(slot, front, width, height)?)))
            .map(|(slot, placed)| self.window(theme, slot, placed, cx))
            .collect();
        let agents = self.agents(theme, width, cx);
        div()
            .id("woven-stage")
            .track_focus(&self.focus_handle)
            .size_full()
            .relative()
            .bg(rgba(theme.glass_solid))
            .rounded(px(radius::SHEET))
            .on_key_down(cx.listener(Self::key_down))
            .children(agents)
            .children(windows)
            .child(self.dots(theme, height, cx))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{TestAppContext, VisualTestContext};

    use super::*;

    fn tab(id: u64, title: &str, url: &str, pinned: bool) -> TabInfo {
        TabInfo {
            id,
            title: title.into(),
            url: url.into(),
            pinned,
        }
    }

    fn space(id: u64, name: &str, profile: &str) -> Space {
        Space {
            id,
            name: name.into(),
            profile: profile.into(),
            tabs: vec![
                tab(id * 10, "Mail", "https://mail.example", true),
                tab(id * 10 + 1, "Docs", "https://www.docs.example/a", false),
            ],
            selected: id * 10 + 1,
        }
    }

    fn spaces() -> Vec<Space> {
        vec![
            space(1, "Home", "Personal"),
            space(2, "Work", "Work"),
            space(3, "Research", "Work"),
        ]
    }

    fn agent(name: &str, state: AgentState) -> AgentSummary {
        AgentSummary {
            site: "rail.example".into(),
            tab: Some(90),
            ..AgentSummary::new(name, name, state)
        }
    }

    #[test]
    fn the_stage_opens_on_the_space_you_were_in() {
        let stage = Stage::new(spaces(), 2, Vec::new());
        assert_eq!(stage.focus(), Focus::Space(1));
        assert_eq!(stage.front(), 1);
        assert_eq!(stage.came_from(), 2);
    }

    #[test]
    fn arrows_walk_the_spaces_and_end_on_the_new_space_window() {
        let mut stage = Stage::new(spaces(), 1, Vec::new());
        stage.key("left", false, None);
        assert_eq!(stage.focus(), Focus::Space(0), "the first Space holds");
        stage.key("right", false, None);
        stage.key("right", false, None);
        assert_eq!(stage.focus(), Focus::Space(2));
        stage.key("right", false, None);
        assert_eq!(stage.focus(), Focus::New);
        stage.key("right", false, None);
        assert_eq!(stage.focus(), Focus::New, "nothing lies past New");
        stage.key("left", false, None);
        assert_eq!(stage.focus(), Focus::Space(2));
    }

    #[test]
    fn enter_switches_to_the_focused_space_and_on_new_opens_setup() {
        let mut stage = Stage::new(spaces(), 1, Vec::new());
        stage.key("right", false, None);
        stage.key("right", false, None);
        assert_eq!(stage.key("enter", false, None), Some(Command::Enter(3)));
        stage.key("right", false, None);
        assert_eq!(stage.key("enter", false, None), None);
        assert_eq!(stage.creating(), Some(""));
        stage.key("s", false, Some("Studio"));
        assert_eq!(stage.creating(), Some("Studio"));
        assert_eq!(
            stage.key("enter", false, None),
            Some(Command::CreateSpace("Studio".into()))
        );
        assert_eq!(stage.creating(), None);
        assert_eq!(stage.key("n", true, None), None);
        assert_eq!(stage.creating(), Some(""));
        assert_eq!(stage.key("escape", false, None), None);
        assert_eq!(stage.creating(), None);
    }

    #[test]
    fn escape_leaves_for_the_tab_you_came_from_without_switching() {
        let mut stage = Stage::new(spaces(), 2, Vec::new());
        stage.key("right", false, None);
        assert_eq!(stage.key("escape", false, None), Some(Command::Leave));
        assert_eq!(stage.came_from(), 2);
    }

    #[test]
    fn the_agent_row_shows_only_while_an_agent_is_active() {
        let mut stage = Stage::new(spaces(), 1, vec![agent("claude", AgentState::Idle)]);
        assert!(stage.active_agents().is_empty());
        stage.key("up", false, None);
        assert_eq!(stage.focus(), Focus::Space(0), "no row to climb to");
        stage.set_spaces(
            spaces(),
            vec![
                agent("claude", AgentState::Working),
                agent("codex", AgentState::Handoff),
            ],
        );
        assert_eq!(stage.active_agents().len(), 2);
        stage.key("up", false, None);
        assert_eq!(stage.focus(), Focus::Agent(0));
        stage.key("right", false, None);
        assert_eq!(
            stage.key("enter", false, None),
            Some(Command::OpenAgent("codex".into()))
        );
        stage.key("down", false, None);
        assert_eq!(
            stage.focus(),
            Focus::Space(0),
            "down returns to where you came from"
        );
        stage.key("up", false, None);
        stage.set_spaces(spaces(), vec![agent("claude", AgentState::Idle)]);
        assert!(
            matches!(stage.focus(), Focus::Space(_)),
            "an emptied row gives focus back"
        );
    }

    #[test]
    fn renaming_commits_on_enter_and_escape_cancels_without_leaving() {
        let mut stage = Stage::new(spaces(), 1, Vec::new());
        stage.start_rename(2);
        for _ in 0..4 {
            stage.key("backspace", false, None);
        }
        stage.key("p", false, Some("P"));
        stage.key("l", false, Some("lay"));
        assert_eq!(stage.renaming(), Some((2, "Play")));
        assert_eq!(
            stage.key("enter", false, None),
            Some(Command::Rename(2, "Play".into()))
        );
        assert_eq!(&*stage.spaces()[1].name, "Play");
        stage.start_rename(2);
        stage.type_text(" Later");
        assert_eq!(stage.key("escape", false, None), None);
        assert_eq!(stage.renaming(), None);
        assert_eq!(
            &*stage.spaces()[1].name,
            "Play",
            "a cancelled rename keeps the name"
        );
        stage.start_rename(2);
        for _ in 0..4 {
            stage.backspace();
        }
        assert_eq!(stage.commit_rename(), None, "an empty name is no rename");
    }

    #[test]
    fn deleting_a_space_can_be_undone_into_its_place() {
        let mut stage = Stage::new(spaces(), 2, Vec::new());
        assert_eq!(stage.key("backspace", true, None), Some(Command::Delete(2)));
        assert_eq!(stage.spaces().len(), 2);
        assert_eq!(
            stage.came_from(),
            3,
            "leaving goes to a Space that still exists"
        );
        assert!(stage.can_undo());
        assert_eq!(
            stage.key("z", true, None),
            Some(Command::Restore(space(2, "Work", "Work"), 1))
        );
        assert_eq!(stage.spaces(), spaces().as_slice());
        assert_eq!(stage.focus(), Focus::Space(1));
        assert!(!stage.can_undo());
    }

    #[test]
    fn the_last_space_cannot_be_deleted() {
        let mut stage = Stage::new(vec![space(1, "Home", "Personal")], 1, Vec::new());
        assert_eq!(stage.delete(1), None);
        assert_eq!(stage.spaces().len(), 1);
    }

    #[test]
    fn a_space_strip_keeps_pinned_before_open_and_stops_at_eight() {
        let mut busy = space(1, "Home", "Personal");
        busy.tabs = (0..12)
            .map(|id| tab(id, "Tab", "https://a.example", id < 3))
            .collect();
        let (kept, open) = strip_of(&busy);
        assert_eq!(kept.len(), 3);
        assert_eq!(open.len(), STRIP_TABS - 3);
        assert!(open.iter().all(|tab| !tab.pinned));
    }

    #[test]
    fn the_front_window_is_centred_and_its_neighbours_step_aside() {
        let front = place(1, 1, FRAME_WIDTH, FRAME_HEIGHT).expect("front shown");
        assert_eq!(front.rect.x, (FRAME_WIDTH - FRONT_WIDTH) / 2.);
        assert_eq!((front.rect.y, front.rect.width), (FRONT_TOP, FRONT_WIDTH));
        assert_eq!(front.rect.height, FRONT_WIDTH * ASPECT);
        assert!(front.front);
        let left = place(0, 1, FRAME_WIDTH, FRAME_HEIGHT).expect("left shown");
        let right = place(2, 1, FRAME_WIDTH, FRAME_HEIGHT).expect("right shown");
        assert_eq!(left.rect.width, SIDE_WIDTH);
        assert_eq!(front.rect.x - left.rect.right(), WINDOW_GAP);
        assert_eq!(right.rect.x - front.rect.right(), WINDOW_GAP);
        assert_eq!(
            left.rect.y + left.rect.height / 2.,
            front.rect.y + front.rect.height / 2.,
            "neighbours sit on the front window's middle"
        );
        assert!(place(3, 1, FRAME_WIDTH, FRAME_HEIGHT).is_none());
        let half = place(1, 1, FRAME_WIDTH / 2., FRAME_HEIGHT / 2.).expect("front shown");
        assert_eq!(half.rect.width, FRONT_WIDTH / 2.);
    }

    #[test]
    fn a_host_is_shown_without_scheme_or_www() {
        assert_eq!(host_of("https://www.docs.example/a?b"), "docs.example");
        assert_eq!(host_of("mail.example"), "mail.example");
        assert_eq!(host_of(""), "");
    }

    #[derive(Default)]
    struct Recorder {
        commands: RefCell<Vec<Command>>,
    }

    impl StageHost for Recorder {
        fn stage(&self, command: Command, _: &mut App) {
            self.commands.borrow_mut().push(command);
        }
    }

    fn open(
        cx: &mut TestAppContext,
        agents: Vec<AgentSummary>,
    ) -> (
        gpui::Entity<StageView>,
        Rc<Recorder>,
        &mut VisualTestContext,
    ) {
        let host = Rc::new(Recorder::default());
        let stage_host: Rc<dyn StageHost> = host.clone();
        let (view, cx) = cx.add_window_view(|_, cx| {
            StageView::new(stage_host, Stage::new(spaces(), 2, agents), cx)
        });
        cx.update(|window, cx| view.read(cx).focus_handle.clone().focus(window, cx));
        cx.run_until_parked();
        (view, host, cx)
    }

    #[gpui::test]
    fn keys_walk_the_stage_and_enter_tells_the_host(cx: &mut TestAppContext) {
        let (view, host, cx) = open(cx, Vec::new());
        cx.simulate_keystrokes("right enter");
        assert_eq!(*host.commands.borrow(), [Command::Enter(3)]);
        cx.simulate_keystrokes("escape");
        assert_eq!(host.commands.borrow().last(), Some(&Command::Leave));
        assert_eq!(
            view.read_with(cx, |view, _| view.stage().focus()),
            Focus::Space(2)
        );
    }

    #[gpui::test]
    fn the_agent_row_renders_while_active_and_opens_its_agent(cx: &mut TestAppContext) {
        let (view, host, cx) = open(cx, vec![agent("claude", AgentState::Handoff)]);
        cx.simulate_keystrokes("up enter");
        assert_eq!(
            *host.commands.borrow(),
            [Command::OpenAgent("claude".into())]
        );
        view.update(cx, |view, cx| {
            view.set_spaces(spaces(), vec![agent("claude", AgentState::Idle)], cx)
        });
        cx.run_until_parked();
        assert!(view.read_with(cx, |view, _| view.stage().active_agents().is_empty()));
    }

    #[gpui::test]
    fn a_deleted_space_comes_back_with_undo(cx: &mut TestAppContext) {
        let (view, host, cx) = open(cx, Vec::new());
        cx.simulate_keystrokes("cmd-backspace");
        assert_eq!(view.read_with(cx, |view, _| view.stage().spaces().len()), 2);
        cx.simulate_keystrokes("cmd-z");
        assert_eq!(view.read_with(cx, |view, _| view.stage().spaces().len()), 3);
        assert_eq!(
            *host.commands.borrow(),
            [
                Command::Delete(2),
                Command::Restore(space(2, "Work", "Work"), 1)
            ]
        );
    }
}
