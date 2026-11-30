use std::collections::{HashMap, HashSet};
use std::time::Duration;

use gpui::{
    AnyElement, Context, FontWeight, MouseButton, Role, SharedString, div, prelude::*, px, svg,
};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use super::{
    FAVICON_DRAWN, FOLDER_INDENT, PLATE_INSET, ROW_PITCH, SECONDARY, Shell, Slot, Space,
    TITLE_END_INSET, plate, row_box, rows::with_host, title,
};
use crate::tokens::shell::live_folder::{DRAFT, FAILED_MARK, HEADING_HEIGHT, HEADING_X};
use crate::tokens::text;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LiveSource {
    PullRequests,
}

impl LiveSource {
    pub const ALL: [LiveSource; 1] = [LiveSource::PullRequests];

    pub fn menu_title(self) -> &'static str {
        match self {
            LiveSource::PullRequests => "GitHub Pull Requests",
        }
    }

    pub fn folder_name(self) -> &'static str {
        match self {
            LiveSource::PullRequests => "Pull Requests",
        }
    }

    pub fn glyph(self) -> &'static str {
        match self {
            LiveSource::PullRequests => "icons/git-pull-request.svg",
        }
    }

    pub fn sign_in_url(self) -> &'static str {
        match self {
            LiveSource::PullRequests => "https://github.com/login",
        }
    }

    pub fn changed_by(self, url: &str) -> bool {
        match self {
            LiveSource::PullRequests => super::host(url) == "github.com",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiveList {
    ReviewRequests,
    Created,
}

impl LiveList {
    pub const ALL: [LiveList; 2] = [LiveList::ReviewRequests, LiveList::Created];

    pub fn heading(self) -> &'static str {
        match self {
            LiveList::ReviewRequests => "Review requests",
            LiveList::Created => "Created by me",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PullState {
    Open,
    Draft,
}

impl PullState {
    pub fn glyph(self) -> &'static str {
        match self {
            PullState::Open => "icons/git-pull-request.svg",
            PullState::Draft => "icons/git-pull-request-draft.svg",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LiveItem {
    pub list: LiveList,
    pub repo: SharedString,
    pub number: u32,
    pub title: SharedString,
    pub state: PullState,
}

impl LiveItem {
    pub fn url(&self) -> String {
        format!("https://github.com/{}/pull/{}", self.repo, self.number)
    }

    pub fn place(&self) -> SharedString {
        format!("{} #{}", self.repo, self.number).into()
    }

    fn key(&self) -> (SharedString, u32) {
        (self.repo.clone(), self.number)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum LiveAnswer {
    Items(Vec<LiveItem>),
    SignedOut,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiveEvent {
    WindowActive,
    SpaceShown,
    Opened,
    Profile,
    Made,
    SiteCommitted,
    Refresh,
}

#[derive(Clone, Debug, PartialEq)]
pub enum LiveRow {
    Heading(LiveList),
    Item { item: LiveItem, new: bool },
    Tab(u64),
    SignIn,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LiveLayout {
    pub runs: Vec<f32>,
    pub tabs: Vec<u64>,
    pub rows: Vec<LiveRow>,
    pub items: HashMap<u64, LiveItem>,
}

#[derive(Clone, Debug, Default)]
pub struct LiveFolder {
    items: Vec<LiveItem>,
    updated: Option<Instant>,
    failed: bool,
    signed_out: bool,
    new: HashSet<(SharedString, u32)>,
    answered: Option<i64>,
}

pub fn answered_at(answered: i64) -> Instant {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let age = now.saturating_sub(Duration::from_millis(answered.max(0) as u64));
    let now = Instant::now();
    now.checked_sub(age).unwrap_or(now)
}

impl LiveFolder {
    pub fn answer(&mut self, answer: LiveAnswer, now: Instant) {
        match answer {
            LiveAnswer::Items(items) => {
                if self.updated.is_some() && !self.signed_out {
                    let before: HashSet<_> = self.items.iter().map(LiveItem::key).collect();
                    let came = items.iter().map(LiveItem::key);
                    self.new.extend(came.filter(|key| !before.contains(key)));
                }
                let now_listed: HashSet<_> = items.iter().map(LiveItem::key).collect();
                self.new.retain(|key| now_listed.contains(key));
                self.items = items;
                self.signed_out = false;
                self.failed = false;
                self.updated = Some(now);
            }
            LiveAnswer::SignedOut => {
                self.items.clear();
                self.new.clear();
                self.signed_out = true;
                self.failed = false;
                self.updated = Some(now);
            }
            LiveAnswer::Failed => self.failed = true,
        }
    }

    pub fn holds(&self, answer: &LiveAnswer, answered: i64) -> bool {
        match answer {
            LiveAnswer::Failed => self.failed,
            _ if self.failed || self.answered != Some(answered) => false,
            LiveAnswer::Items(items) => !self.signed_out && self.items == *items,
            LiveAnswer::SignedOut => self.signed_out,
        }
    }

    pub fn opened(&mut self, url: &str) {
        let item = self.items.iter().find(|item| item.url() == url);
        if let Some(key) = item.map(LiveItem::key) {
            self.new.remove(&key);
        }
    }

    pub fn failed(&self) -> bool {
        self.failed
    }

    pub fn waiting(&self) -> usize {
        (self.items.iter())
            .filter(|item| item.list == LiveList::ReviewRequests)
            .count()
    }

    pub fn rows(&self, opened: impl Fn(&str) -> Option<u64>) -> Vec<LiveRow> {
        if self.signed_out {
            return vec![LiveRow::SignIn];
        }
        let mut rows = Vec::new();
        for list in LiveList::ALL {
            let at = rows.len();
            for item in (self.items.iter()).filter(|item| item.list == list) {
                rows.push(match opened(&item.url()) {
                    Some(tab) => LiveRow::Tab(tab),
                    None => LiveRow::Item {
                        item: item.clone(),
                        new: self.new.contains(&item.key()),
                    },
                });
            }
            if rows.len() > at {
                rows.insert(at, LiveRow::Heading(list));
            }
        }
        rows
    }

    pub fn item_at(&self, url: &str) -> Option<&LiveItem> {
        self.items.iter().find(|item| item.url() == url)
    }

    pub fn age(&self, now: Instant) -> Option<String> {
        let Some(updated) = self.updated else {
            return self.failed.then(|| "Couldn't refresh".to_string());
        };
        let minutes = now.saturating_duration_since(updated).as_secs() / 60;
        let age = match minutes {
            0 => "Updated just now".to_string(),
            1 => "Updated 1 min ago".to_string(),
            minutes if minutes < 60 => format!("Updated {minutes} min ago"),
            minutes if minutes < 120 => "Updated 1 hr ago".to_string(),
            minutes => format!("Updated {} hr ago", minutes / 60),
        };
        Some(match self.failed {
            true => format!("Couldn't refresh · {age}"),
            false => age,
        })
    }
}

pub(super) fn rooms(
    space: &Space,
    live: &HashMap<u64, LiveFolder>,
    url: impl Fn(u64) -> String,
) -> HashMap<u64, LiveLayout> {
    (space.folders.live.keys())
        .map(|&folder| {
            let mut layout = LiveLayout {
                runs: vec![0.],
                ..LiveLayout::default()
            };
            let Some(kept) = live.get(&folder) else {
                return (folder, layout);
            };
            let tabs: Vec<(u64, String)> = (space.pinned.iter().copied())
                .filter(|&tab| space.folder_of(tab) == folder)
                .map(|tab| (tab, url(tab)))
                .collect();
            for (tab, at) in &tabs {
                if let Some(item) = kept.item_at(at) {
                    layout.items.insert(*tab, item.clone());
                }
            }
            let opened = |item: &str| {
                (tabs.iter())
                    .find(|(tab, at)| at == item && !space.later(*tab))
                    .map(|&(tab, _)| tab)
            };
            layout.rows = kept.rows(opened);
            for row in &layout.rows {
                match row {
                    LiveRow::Tab(tab) => {
                        layout.tabs.push(*tab);
                        layout.runs.push(0.);
                    }
                    LiveRow::Heading(_) => *layout.runs.last_mut().unwrap() += HEADING_HEIGHT,
                    _ => *layout.runs.last_mut().unwrap() += ROW_PITCH,
                }
            }
            (folder, layout)
        })
        .collect()
}

impl Shell {
    pub(super) fn live_source(&self, folder: u64) -> Option<LiveSource> {
        (self.spaces.iter()).find_map(|space| space.folders.live.get(&folder).copied())
    }

    pub(super) fn live_folder_of(&self, space: u64, source: LiveSource) -> Option<u64> {
        let space = self.spaces.iter().find(|each| each.id == space)?;
        (space.folders.live.iter()).find_map(|(&folder, &each)| (each == source).then_some(folder))
    }

    pub(super) fn offers_live_folders(&self, space: u64) -> bool {
        !self.private()
            && (self.spaces.iter()).any(|each| each.id == space && each.agent.is_empty())
    }

    pub(super) fn shows_live(&self) -> bool {
        (self.shown_space()).is_some_and(|space| !space.folders.live.is_empty())
    }

    fn shown_live(&self) -> Vec<u64> {
        let live = self
            .shown_space()
            .map(|space| space.folders.live.keys().copied());
        live.into_iter().flatten().collect()
    }

    fn ask_live(&mut self, event: LiveEvent, folders: Vec<u64>, cx: &mut Context<Self>) {
        let refresh = event == LiveEvent::Refresh;
        for folder in folders {
            let Some(source) = self.live_source(folder) else {
                continue;
            };
            log!("browser: live folder {folder} fetch on {event:?}");
            self.browser.fetch_live_folder(folder, source, refresh, cx);
        }
    }

    pub(super) fn live_window_active(&mut self, cx: &mut Context<Self>) {
        let folders = self.shown_live();
        self.ask_live(LiveEvent::WindowActive, folders, cx);
    }

    pub(super) fn live_space_shown(&mut self, cx: &mut Context<Self>) {
        let folders = self.shown_live();
        self.ask_live(LiveEvent::SpaceShown, folders, cx);
    }

    pub(super) fn live_page_committed(&mut self, tab: u64, url: &str, cx: &mut Context<Self>) {
        let Some(space) = self.shown_space() else {
            return;
        };
        if !space.pinned.contains(&tab) && !space.today.contains(&tab) {
            return;
        }
        let folders = (space.folders.live.iter())
            .filter(|&(_, source)| source.changed_by(url))
            .map(|(&folder, _)| folder)
            .collect();
        self.ask_live(LiveEvent::SiteCommitted, folders, cx);
    }

    pub fn set_live_answer(
        &mut self,
        folder: u64,
        answer: LiveAnswer,
        answered: i64,
        cx: &mut Context<Self>,
    ) {
        let failed = answer == LiveAnswer::Failed;
        if self.live_reask.remove(&folder) && failed {
            self.ask_live(LiveEvent::Profile, vec![folder], cx);
            return;
        }
        let kept = self.live.get(&folder);
        if kept.is_some_and(|kept| kept.holds(&answer, answered)) {
            return;
        }
        let older = kept
            .and_then(|kept| kept.answered)
            .is_some_and(|shown| answered < shown);
        if !failed && older {
            return;
        }
        self.set_live_answer_at(folder, answer, answered_at(answered), cx);
        if let Some(kept) = self.live.get_mut(&folder).filter(|_| !failed) {
            kept.answered = Some(answered);
        }
    }

    pub(super) fn live_profiles_changed(&mut self, spaces: &[u64], cx: &mut Context<Self>) {
        let folders: Vec<u64> = (self.spaces.iter())
            .filter(|space| spaces.contains(&space.id))
            .flat_map(|space| space.folders.live.keys().copied())
            .collect();
        if folders.is_empty() {
            return;
        }
        for folder in &folders {
            self.live.remove(folder);
            self.live_reask.insert(*folder);
        }
        self.update_live_rooms(cx);
        self.ask_live(LiveEvent::Profile, folders, cx);
    }

    fn set_live_answer_at(
        &mut self,
        folder: u64,
        answer: LiveAnswer,
        at: Instant,
        cx: &mut Context<Self>,
    ) {
        if self.live_source(folder).is_none() {
            return;
        }
        let kind = match &answer {
            LiveAnswer::Items(items) => format!("items {}", items.len()),
            LiveAnswer::SignedOut => "signed out".into(),
            LiveAnswer::Failed => "failed".into(),
        };
        log!("browser: live folder {folder} answered {kind}");
        self.live.entry(folder).or_default().answer(answer, at);
        self.update_live_rooms(cx);
        cx.notify();
    }

    pub(super) fn update_live_rooms(&mut self, cx: &mut Context<Self>) {
        let before = self.layout();
        let browser = self.browser.clone();
        for space in &mut self.spaces {
            space.live_rooms = rooms(space, &self.live, |tab| browser.pinned_url(tab));
        }
        self.forget_live();
        if before != self.layout() {
            self.move_rows(before, super::Curve::Slide, cx);
        }
    }

    pub(super) fn forget_live(&mut self) {
        if self.live.is_empty() && self.live_reask.is_empty() {
            return;
        }
        let spaces = &self.spaces;
        let live =
            |folder: &u64| (spaces.iter()).any(|space| space.folders.live.contains_key(folder));
        self.live.retain(|folder, _| live(folder));
        self.live_reask.retain(live);
    }

    pub(super) fn live_folders_changed(
        &mut self,
        space: u64,
        was: &super::Folders,
        filled: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(entry) = self.spaces.iter().find(|each| each.id == space) else {
            return;
        };
        let made: Vec<u64> = (entry.folders.live.keys())
            .filter(|folder| filled && !was.live.contains_key(folder))
            .copied()
            .collect();
        let opened: Vec<u64> = (entry.folders.live.keys())
            .filter(|&&folder| {
                entry.is_open(folder) && was.folders.get(&folder).is_some_and(|&(_, open)| !open)
            })
            .copied()
            .collect();
        let shown = space == self.space;
        self.ask_live(LiveEvent::Made, made, cx);
        if shown {
            self.ask_live(LiveEvent::Opened, opened, cx);
        }
    }

    pub(super) fn toggle_live_folder(
        &mut self,
        space: u64,
        source: LiveSource,
        cx: &mut Context<Self>,
    ) {
        if !self.offers_live_folders(space) {
            return;
        }
        match self.live_folder_of(space, source) {
            Some(folder) => self.delete_folder_now(folder, cx),
            None => {
                self.show_space(space, cx);
                self.browser
                    .create_live_folder(space, source, source.folder_name(), cx);
            }
        }
    }

    pub(super) fn refresh_live_folder(&mut self, folder: u64, cx: &mut Context<Self>) {
        self.ask_live(LiveEvent::Refresh, vec![folder], cx);
    }

    pub(super) fn convert_live_folder(&mut self, folder: u64, cx: &mut Context<Self>) {
        let relive = self.convert_live_folder_now(folder, cx);
        self.keep(super::undo::What::CONVERT_TO_FOLDER, relive, cx);
    }

    pub(super) fn convert_live_folder_now(
        &mut self,
        folder: u64,
        cx: &mut Context<Self>,
    ) -> Option<super::undo::Edit> {
        let source = self.live_source(folder)?;
        let space = (self.spaces.iter()).find(|space| space.folders.live.contains_key(&folder));
        let listed = space.and_then(|space| space.live_rooms.get(&folder));
        let listed = listed.map(|layout| layout.tabs.clone()).unwrap_or_default();
        let end = space.map_or(0, |space| {
            (space.pinned.iter())
                .filter(|&&row| space.folder_of(row) == folder)
                .count()
        });
        for tab in listed {
            self.browser
                .move_tab(tab, true, folder, end.saturating_sub(1), cx);
        }
        self.browser.end_live_folder(folder, cx);
        Some(super::undo::Edit::Relive { folder, source })
    }

    fn open_live_item(&mut self, folder: u64, url: String, cx: &mut Context<Self>) {
        let Some(space) = self.shown_space() else {
            return;
        };
        let index = (space.pinned.iter())
            .filter(|&&row| space.folder_of(row) == folder && !space.later(row))
            .count();
        log!("browser: command open-live-item via sidebar");
        if let Some(kept) = self.live.get_mut(&folder) {
            kept.opened(&url);
        }
        self.browser.open_at(&[url], true, folder, index, cx);
    }

    pub(super) fn live_item_of(&self, tab: u64) -> Option<&LiveItem> {
        (self.spaces.iter())
            .flat_map(|space| space.live_rooms.values())
            .find_map(|layout| layout.items.get(&tab))
    }

    pub(super) fn live_glyph(&self, folder: u64, source: LiveSource) -> AnyElement {
        let failed = self.live.get(&folder).is_some_and(LiveFolder::failed);
        let glyph = svg()
            .path(source.glyph())
            .size(px(FAVICON_DRAWN))
            .text_color(self.palette.text(SECONDARY));
        let mark = failed.then(|| {
            div()
                .absolute()
                .right(px(-FAILED_MARK / 3.))
                .bottom(px(-FAILED_MARK / 3.))
                .size(px(FAILED_MARK))
                .rounded_full()
                .bg(self.window_fill())
                .child(
                    svg()
                        .path("icons/circle-alert.svg")
                        .size(px(FAILED_MARK))
                        .text_color(self.palette.text(SECONDARY)),
                )
        });
        div()
            .relative()
            .size(px(FAVICON_DRAWN))
            .child(glyph)
            .children(mark)
            .into_any_element()
    }

    pub(super) fn live_waiting(&self, folder: u64) -> usize {
        self.live.get(&folder).map_or(0, LiveFolder::waiting)
    }

    pub(super) fn live_age(&self, folder: u64) -> Option<String> {
        self.live.get(&folder)?.age(Instant::now())
    }

    pub(super) fn live_block(&self, folder: u64, run: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(space) = self.shown_space() else {
            return div().into_any_element();
        };
        let source = self.live_source(folder).unwrap_or(LiveSource::PullRequests);
        let depth = space.listed_depth(folder) + 1;
        let layout = space.live_rooms.get(&folder);
        let room = (layout.and_then(|layout| layout.runs.get(run).copied())).unwrap_or_default();
        let inset = PLATE_INSET + depth as f32 * FOLDER_INDENT;
        let mut runs = (layout.map_or(&[][..], |layout| &layout.rows[..]))
            .split(|row| matches!(row, LiveRow::Tab(_)));
        let rows = runs.nth(run).unwrap_or_default();
        let rows = rows.iter().map(|row| match row {
            LiveRow::Heading(list) => div()
                .flex_none()
                .h(px(HEADING_HEIGHT))
                .pl(px(inset + HEADING_X))
                .flex()
                .items_center()
                .text_size(px(text::SMALL))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(self.palette.gray(SECONDARY))
                .child(list.heading())
                .into_any_element(),
            LiveRow::Item { item, new } => self.live_row(folder, inset, item, *new, cx),
            LiveRow::SignIn => self.sign_in_row(source, inset, cx),
            LiveRow::Tab(_) => div().into_any_element(),
        });
        div()
            .id(SharedString::from(format!("live-{folder}-{run}")))
            .flex_none()
            .h(px(room))
            .overflow_hidden()
            .top(px(self.slide(Slot::Live(folder, run))))
            .flex()
            .flex_col()
            .when(self.a11y, |block| {
                block.role(Role::List).aria_label(source.folder_name())
            })
            .children(rows)
            .into_any_element()
    }

    fn live_row(
        &self,
        folder: u64,
        inset: f32,
        item: &LiveItem,
        new: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let draft = item.state == PullState::Draft;
        let glyph = svg()
            .path(item.state.glyph())
            .size(px(FAVICON_DRAWN))
            .text_color(self.palette.text(SECONDARY));
        let name = title(&self.palette, item.title.clone(), false)
            .when(new, |name| name.font_weight(FontWeight::SEMIBOLD));
        let label = with_host(&self.palette, name, item.place()).pr(px(TITLE_END_INSET));
        let plate = plate(glyph, label)
            .when(draft, |plate| plate.opacity(DRAFT))
            .id("plate")
            .hover(|plate| plate.bg(self.palette.hovered_row()));
        row_box()
            .pl(px(inset))
            .id(SharedString::from(format!(
                "live-row-{:?}-{}",
                item.list,
                item.url()
            )))
            .when(self.a11y, |row| {
                row.role(Role::Link)
                    .aria_label(format!("{}, {}", item.title, item.place()))
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click({
                let item = item.clone();
                cx.listener(move |shell, _, _, cx| shell.open_live_item(folder, item.url(), cx))
            })
            .child(plate)
            .into_any_element()
    }

    fn sign_in_row(&self, source: LiveSource, inset: f32, cx: &mut Context<Self>) -> AnyElement {
        let glyph = svg()
            .path("icons/log-in.svg")
            .size(px(FAVICON_DRAWN))
            .text_color(self.palette.text(SECONDARY));
        let label = title(&self.palette, "Sign in to GitHub".into(), false).pr(px(TITLE_END_INSET));
        let plate = plate(glyph, label)
            .id("plate")
            .hover(|plate| plate.bg(self.palette.hovered_row()));
        row_box()
            .pl(px(inset))
            .id("live-sign-in")
            .when(self.a11y, |row| {
                row.role(Role::Link).aria_label("Sign in to GitHub")
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |shell, _, _, cx| {
                log!("browser: command live-folder-sign-in via sidebar");
                shell
                    .browser
                    .open_at(&[source.sign_in_url().to_string()], false, 0, 0, cx);
            }))
            .child(plate)
            .into_any_element()
    }
}

#[cfg(test)]
#[path = "live_folders_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "live_folders_sidebar_tests.rs"]
mod sidebar_tests;
