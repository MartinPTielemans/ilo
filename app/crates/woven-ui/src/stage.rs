use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    AnyElement, App, BoxShadow, Context, Div, FocusHandle, Focusable, FontWeight, KeyDownEvent,
    Render, SharedString, Window, WindowAppearance, div, linear_color_stop, linear_gradient, point,
    prelude::*, px, rgba,
};

use crate::cell::{Cell, Look, line};
use crate::glass;
use crate::icon::{Icon, icon};
use crate::model::{AgentState, AgentSummary, SpaceSummary as Space};
use crate::sheet::noted;
use crate::tokens::{Theme, radius, size, text};

pub const PAD_Y: f32 = 36.;
pub const PAD_X: f32 = 56.;
pub const SECTION_GAP: f32 = 24.;
pub const HEADER: f32 = 36.;
pub const FILTER_WIDTH: f32 = 320.;
pub const NEW_SPACE: f32 = 34.;
pub const MARK: f32 = 22.;
pub const COLUMNS: usize = 3;
pub const ROWS: usize = 2;
pub const GRID_GAP: f32 = 18.;
pub const CARD_RADIUS: f32 = 18.;
pub const CARD_PAD: f32 = 16.;
pub const WELL_RADIUS: f32 = 11.;
pub const RING: f32 = 1.5;
pub const CARD_MIN: f32 = 140.;
pub const AGENT_WIDTH: f32 = 220.;
pub const FILTER_KEYS: &str = "⌘⇧S";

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
    filter: String,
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
            filter: String::new(),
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

    pub fn filter(&self) -> &str {
        &self.filter
    }

    pub fn shown(&self) -> Vec<usize> {
        let query = self.filter.trim().to_lowercase();
        (0..self.spaces.len())
            .filter(|&at| query.is_empty() || self.spaces[at].name.to_lowercase().contains(&query))
            .collect()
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

    fn home(&self) -> Focus {
        (self.spaces.iter())
            .position(|space| space.id == self.came_from)
            .map_or(Focus::New, Focus::Space)
    }

    fn first_shown(&self) -> Focus {
        self.shown()
            .first()
            .map_or(Focus::New, |&at| Focus::Space(at))
    }

    pub fn type_filter(&mut self, typed: &str) {
        let before = self.filter.len();
        self.filter
            .extend(typed.chars().filter(|c| !c.is_control()));
        if self.filter.len() != before {
            self.focus = self.first_shown();
        }
    }

    pub fn step(&mut self, by: isize) {
        let shown = self.shown();
        self.focus = match self.focus {
            Focus::Space(at) => match shown.iter().position(|&each| each == at) {
                Some(place) => {
                    let to = (place as isize + by).max(0) as usize;
                    shown.get(to).map_or(Focus::New, |&at| Focus::Space(at))
                }
                None => self.first_shown(),
            },
            Focus::New => match by < 0 && !shown.is_empty() {
                true => Focus::Space(shown[(shown.len() as isize + by).max(0) as usize]),
                false => Focus::New,
            },
            Focus::Agent(at) => {
                let last = self.active_agents().len().saturating_sub(1) as isize;
                Focus::Agent((at as isize + by).clamp(0, last) as usize)
            }
        };
    }

    pub fn up(&mut self) {
        let top = match self.focus {
            Focus::Agent(_) => return,
            Focus::Space(at) => (self.shown().iter())
                .position(|&each| each == at)
                .is_none_or(|place| place < COLUMNS),
            Focus::New => self.shown().is_empty(),
        };
        match top {
            true if !self.active_agents().is_empty() => self.focus = Focus::Agent(0),
            true => {}
            false => self.step(-(COLUMNS as isize)),
        }
    }

    pub fn down(&mut self) {
        match self.focus {
            Focus::Agent(_) => self.focus = self.home(),
            _ => self.step(COLUMNS as isize),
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
        if self.creating.take().is_some() || self.renaming.take().is_some() {
            return None;
        }
        if !self.filter.is_empty() {
            self.filter.clear();
            self.focus = self.home();
            return None;
        }
        Some(Command::Leave)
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
            ("backspace", false) => {
                if self.filter.pop().is_some() {
                    self.focus = self.first_shown();
                }
            }
            ("z", true) => return self.undo_delete(),
            ("n", true) => {
                self.start_create();
                return None;
            }
            (_, false) => {
                if let Some(typed) = typed {
                    self.type_filter(typed);
                }
            }
            _ => {}
        }
        None
    }
}

pub fn card_height(grid_height: f32) -> f32 {
    ((grid_height - (ROWS - 1) as f32 * GRID_GAP) / ROWS as f32).max(CARD_MIN)
}

pub fn count_line(space: &Space, active: bool) -> String {
    let tabs = match space.tabs.len() {
        1 => "1 tab".to_string(),
        tabs => format!("{tabs} tabs"),
    };
    match active {
        true => format!("{tabs} · Active"),
        false => tabs,
    }
}

pub fn preview_line(space: &Space) -> String {
    match space.tabs.is_empty() {
        true => "No open tabs".to_string(),
        false => (space.tabs.iter())
            .map(|tab| tab.title.as_ref())
            .collect::<Vec<_>>()
            .join(" · "),
    }
}

fn glass_card(theme: &'static Theme, corner: f32, ring: Option<u32>) -> Div {
    let mut shadows = glass::shadows(theme);
    if let Some(color) = ring {
        shadows.push(BoxShadow {
            color: rgba(color).into(),
            offset: point(px(0.), px(0.)),
            blur_radius: px(0.),
            spread_radius: px(RING),
            inset: false,
        });
    }
    div()
        .rounded(px(corner))
        .bg(linear_gradient(
            155.,
            linear_color_stop(rgba(theme.glass_top), 0.),
            linear_color_stop(rgba(theme.glass_bottom), 1.),
        ))
        .shadow(shadows)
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

    fn header(&self, theme: &'static Theme, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let count = self.stage.spaces.len();
        let typed = self.stage.filter();
        let (words, ink): (SharedString, u32) = match typed.is_empty() {
            true => (format!("Filter {count} Spaces…").into(), theme.ink3),
            false => (format!("{typed}|").into(), theme.ink),
        };
        noted("Spaces");
        let title = div()
            .flex()
            .items_center()
            .gap(px(10.))
            .child(crate::settings::trefoil(MARK, theme.ink))
            .child(
                div()
                    .text_size(px(16.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgba(theme.ink))
                    .child("Spaces"),
            )
            .child(
                div()
                    .text_size(px(12.))
                    .text_color(rgba(theme.ink3))
                    .child(format!("{count} total")),
            );
        let filter = glass_card(theme, HEADER / 2., None)
            .id("woven-stage-filter")
            .flex_none()
            .w(px(FILTER_WIDTH))
            .h(px(HEADER))
            .px(px(14.))
            .flex()
            .items_center()
            .gap(px(8.))
            .text_size(px(12.5))
            .text_color(rgba(ink))
            .child(icon(Icon::Search, 13., theme.ink3))
            .child(div().flex_1().min_w_0().truncate().child(words))
            .child(
                div()
                    .flex_none()
                    .font_family("Menlo")
                    .text_size(px(10.5))
                    .text_color(rgba(theme.ink3))
                    .child(FILTER_KEYS),
            );
        let on_new = self.stage.focus == Focus::New && self.stage.creating().is_none();
        noted("New Space");
        let new_space = glass_card(theme, NEW_SPACE / 2., on_new.then_some(theme.ink3))
            .id("woven-stage-add")
            .flex_none()
            .h(px(NEW_SPACE))
            .px(px(13.))
            .flex()
            .items_center()
            .gap(px(6.))
            .text_size(px(12.5))
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgba(theme.ink))
            .child(icon(Icon::Plus, 12., theme.ink))
            .child("New Space")
            .on_click(cx.listener(|view, _, _, cx| {
                view.stage.start_create();
                cx.notify();
            }));
        let undo = self.stage.can_undo().then(|| {
            noted("Undo");
            glass_card(theme, NEW_SPACE / 2., None)
                .id("woven-stage-undo")
                .flex_none()
                .h(px(NEW_SPACE))
                .px(px(13.))
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(px(12.5))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgba(theme.ink2))
                .child("Undo")
                .child(
                    div()
                        .font_family("Menlo")
                        .text_size(px(10.5))
                        .text_color(rgba(theme.ink3))
                        .child("⌘Z"),
                )
                .on_click(cx.listener(|view, _, _, cx| {
                    let out = view.stage.undo_delete();
                    view.run(out, cx);
                }))
        });
        div()
            .flex_none()
            .h(px(HEADER))
            .flex()
            .items_center()
            .justify_between()
            .child(title)
            .child(filter)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .children(undo)
                    .child(new_space),
            )
    }

    fn card(
        &self,
        theme: &'static Theme,
        at: usize,
        height: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let space = &self.stage.spaces[at];
        let active = space.id == self.stage.came_from;
        let focused = self.stage.focus == Focus::Space(at);
        let ring = match (active, focused) {
            (true, _) => Some(theme.ink),
            (false, true) => Some(theme.ink3),
            (false, false) => None,
        };
        let name: SharedString = match self.stage.renaming() {
            Some((id, draft)) if id == space.id => format!("{draft}|").into(),
            _ => space.name.to_string().into(),
        };
        noted(&space.name);
        let id = space.id;
        glass_card(theme, CARD_RADIUS, ring)
            .id(("woven-stage-card", at))
            .flex_1()
            .min_w_0()
            .h(px(height))
            .p(px(CARD_PAD))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .child(
                        div()
                            .id(("woven-stage-name", at))
                            .min_w_0()
                            .truncate()
                            .text_size(px(14.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgba(theme.ink))
                            .child(name)
                            .on_click(cx.listener(move |view, _, _, cx| {
                                cx.stop_propagation();
                                view.stage.start_rename(id);
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .flex_none()
                            .text_size(px(11.5))
                            .text_color(rgba(theme.ink3))
                            .child(count_line(space, active)),
                    ),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .rounded(px(WELL_RADIUS))
                    .bg(rgba(theme.fill))
                    .shadow(vec![line(theme.hair)])
                    .p(px(14.))
                    .flex()
                    .items_end()
                    .text_size(px(12.))
                    .text_color(rgba(theme.ink3))
                    .child(div().line_clamp(3).child(preview_line(space))),
            )
            .on_click(cx.listener(move |view, _, _, cx| {
                view.stage.point_at(Focus::Space(at));
                let out = view.stage.choose();
                view.run(out, cx);
            }))
            .into_any_element()
    }

    fn create_card(
        &self,
        theme: &'static Theme,
        draft: &str,
        height: f32,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (words, ink): (SharedString, u32) = match draft.is_empty() {
            true => ("Name your Space".into(), theme.ink3),
            false => (format!("{draft}|").into(), theme.ink),
        };
        let pill = |id: &'static str, label: &'static str| {
            noted(label);
            div()
                .id(id)
                .h(px(size::BUTTON))
                .px(px(14.))
                .rounded(px(radius::PILL))
                .flex()
                .items_center()
                .text_size(px(text::LABEL))
                .child(label)
        };
        glass_card(theme, CARD_RADIUS, Some(theme.ink))
            .id("woven-stage-new")
            .flex_1()
            .min_w_0()
            .h(px(height))
            .p(px(CARD_PAD))
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(
                div()
                    .text_size(px(14.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgba(theme.ink))
                    .child("New Space"),
            )
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .rounded(px(WELL_RADIUS))
                    .bg(rgba(theme.fill))
                    .shadow(vec![line(theme.hair)])
                    .p(px(14.))
                    .flex()
                    .flex_col()
                    .justify_end()
                    .gap(px(10.))
                    .child(
                        div()
                            .h(px(size::BUTTON))
                            .px(px(12.))
                            .rounded(px(radius::CELL))
                            .bg(rgba(theme.well))
                            .shadow(vec![line(theme.well_line)])
                            .flex()
                            .items_center()
                            .text_size(px(text::LABEL))
                            .text_color(rgba(ink))
                            .child(words),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap(px(8.))
                            .child(
                                pill("woven-stage-cancel-new", "Cancel")
                                    .text_color(rgba(theme.ink2))
                                    .hover(|b| b.bg(rgba(theme.fill2)))
                                    .on_click(cx.listener(|view, _, _, cx| {
                                        cx.stop_propagation();
                                        view.stage.escape();
                                        cx.notify();
                                    })),
                            )
                            .child(
                                pill("woven-stage-confirm-new", "Create Space")
                                    .bg(rgba(theme.button))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(rgba(theme.button_ink))
                                    .on_click(cx.listener(|view, _, _, cx| {
                                        cx.stop_propagation();
                                        let out = view.stage.commit_create();
                                        view.run(out, cx);
                                    })),
                            ),
                    ),
            )
            .into_any_element()
    }

    fn grid(
        &self,
        theme: &'static Theme,
        grid_height: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let height = card_height(grid_height);
        let shown = self.stage.shown();
        let mut cards: Vec<AnyElement> = (shown.iter())
            .map(|&at| self.card(theme, at, height, cx))
            .collect();
        if let Some(draft) = self.stage.creating() {
            cards.push(self.create_card(theme, draft, height, cx));
        }
        let empty = cards.is_empty().then(|| {
            div()
                .pt(px(40.))
                .flex()
                .justify_center()
                .text_size(px(text::LABEL))
                .text_color(rgba(theme.ink3))
                .child(format!("No Spaces match “{}”", self.stage.filter()))
        });
        let mut rows = Vec::new();
        let mut cards = cards.into_iter().peekable();
        while cards.peek().is_some() {
            let row: Vec<AnyElement> = cards.by_ref().take(COLUMNS).collect();
            let room = COLUMNS - row.len();
            rows.push(
                div()
                    .flex_none()
                    .flex()
                    .gap(px(GRID_GAP))
                    .children(row)
                    .children((0..room).map(|_| div().flex_1().min_w_0())),
            );
        }
        div()
            .id("woven-stage-grid")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(px(GRID_GAP))
            .children(rows)
            .children(empty)
    }

    fn agents(&self, theme: &'static Theme, cx: &mut Context<Self>) -> Option<AnyElement> {
        let active = self.stage.active_agents();
        if active.is_empty() {
            return None;
        }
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
                    true => Look::Lifted,
                    false => Look::Well,
                })
                .on_click(cx.listener(move |view, _, _, cx| {
                    view.stage.point_at(Focus::Agent(at));
                    view.run(Some(Command::OpenAgent(name.clone())), cx);
                }))
            })
            .collect();
        Some(
            div()
                .flex_none()
                .flex()
                .gap(px(8.))
                .children(cells)
                .into_any_element(),
        )
    }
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
        let height: f32 = window.viewport_size().height.into();
        let agents = self.agents(theme, cx);
        let agents_room = match agents.is_some() {
            true => size::CELL + SECTION_GAP,
            false => 0.,
        };
        let grid_height = height - 2. * PAD_Y - HEADER - SECTION_GAP - agents_room;
        div()
            .id("woven-stage")
            .track_focus(&self.focus_handle)
            .size_full()
            .relative()
            .bg(rgba(theme.glass_solid))
            .rounded(px(radius::SHEET))
            .px(px(PAD_X))
            .py(px(PAD_Y))
            .flex()
            .flex_col()
            .gap(px(SECTION_GAP))
            .on_key_down(cx.listener(Self::key_down))
            .child(self.header(theme, cx))
            .children(agents)
            .child(self.grid(theme, grid_height, cx))
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{TestAppContext, VisualTestContext};

    use super::*;
    use crate::model::TabInfo;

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

    fn many(count: u64) -> Vec<Space> {
        (1..=count)
            .map(|id| space(id, &format!("Space {id}"), "Personal"))
            .collect()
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
    fn arrows_walk_the_spaces_and_end_on_the_new_space_button() {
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
    fn up_and_down_move_a_whole_row_of_the_three_column_grid() {
        let mut stage = Stage::new(many(8), 2, Vec::new());
        assert_eq!(stage.focus(), Focus::Space(1));
        stage.key("down", false, None);
        assert_eq!(stage.focus(), Focus::Space(4));
        stage.key("down", false, None);
        assert_eq!(stage.focus(), Focus::Space(7));
        stage.key("down", false, None);
        assert_eq!(stage.focus(), Focus::New, "past the last row is New Space");
        stage.key("up", false, None);
        assert_eq!(stage.focus(), Focus::Space(5));
        stage.key("up", false, None);
        stage.key("up", false, None);
        assert_eq!(stage.focus(), Focus::Space(2), "the top row holds");
    }

    #[test]
    fn typing_filters_the_grid_and_escape_clears_it_before_leaving() {
        let mut stage = Stage::new(spaces(), 1, Vec::new());
        assert_eq!(stage.key("r", false, Some("r")), None);
        assert_eq!(stage.key("e", false, Some("es")), None);
        assert_eq!(stage.filter(), "res");
        assert_eq!(stage.shown(), [2]);
        assert_eq!(
            stage.focus(),
            Focus::Space(2),
            "the first match takes focus"
        );
        assert_eq!(stage.key("enter", false, None), Some(Command::Enter(3)));
        stage.key("backspace", false, None);
        assert_eq!(stage.filter(), "re");
        assert_eq!(stage.key("escape", false, None), None);
        assert_eq!(stage.filter(), "");
        assert_eq!(stage.focus(), Focus::Space(0), "focus returns home");
        assert_eq!(stage.key("escape", false, None), Some(Command::Leave));
        stage.type_filter("zzz");
        assert!(stage.shown().is_empty());
        assert_eq!(stage.focus(), Focus::New);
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
    fn a_card_counts_its_tabs_and_previews_their_titles() {
        let home = space(1, "Home", "Personal");
        assert_eq!(count_line(&home, true), "2 tabs · Active");
        assert_eq!(count_line(&home, false), "2 tabs");
        assert_eq!(preview_line(&home), "Mail · Docs");
        let empty = Space::named(4, "Empty");
        assert_eq!(count_line(&empty, false), "0 tabs");
        assert_eq!(preview_line(&empty), "No open tabs");
    }

    #[test]
    fn two_rows_of_cards_fill_the_grid_and_more_scroll() {
        let grid = 900. - 2. * PAD_Y - HEADER - SECTION_GAP;
        let card = card_height(grid);
        assert_eq!(2. * card + GRID_GAP, grid);
        assert_eq!(card_height(100.), CARD_MIN);
    }

    fn drawn(label: &str, view: &gpui::Entity<StageView>, cx: &mut VisualTestContext) -> bool {
        crate::button::BUILT.take();
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        crate::button::BUILT
            .take()
            .iter()
            .any(|built| built == label)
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
    fn the_grid_draws_every_space_card_under_its_header(cx: &mut TestAppContext) {
        let (view, _, cx) = open(cx, Vec::new());
        for label in ["Spaces", "New Space", "Home", "Work", "Research"] {
            assert!(drawn(label, &view, cx), "no {label}");
        }
        cx.simulate_keystrokes("w");
        assert!(!drawn("Home", &view, cx), "the filter kept Home");
        assert!(drawn("Work", &view, cx));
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
        assert!(drawn("Undo", &view, cx));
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
