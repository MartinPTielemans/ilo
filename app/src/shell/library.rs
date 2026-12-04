use std::time::Instant;
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
    rc::Rc,
    sync::Arc,
};

use gpui::{
    AnyElement, App, Bounds, BoxShadow, ClickEvent, Context, DispatchPhase, Div, DragMoveEvent,
    Entity, Focusable, FontWeight, HitboxBehavior, Hsla, Image, ListAlignment, ListState,
    Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ObjectFit, Pixels, Point,
    RenderImage, Role, SharedString, Stateful, StyledText, Subscription, WeakEntity, Window,
    canvas, deferred, div, img, list, point, prelude::*, px, relative, svg,
};

use super::{
    Command, DRAG_START, Edit, FAVICON_SIZE, FOLDER_INDENT, FOOTER_HEIGHT, FORM_TEXT, MenuEntry,
    NAV, NAV_RADIUS, NAV_SIZE, Naming, PLATE_HEIGHT, PLATE_INSET, PLATE_RADIUS, SECONDARY, Shell,
    Space, UNSELECTED_TITLE, URL_BUTTON_GLYPH, URL_BUTTON_SIZE, What, access::Accessible,
    clear_label, dashed_square, display_face::display_text, divider_box, favicon, file_url,
    folder_icon, header::TipSide, host, keystroke_label, plate, row_box, selected_plate,
    space_order::DraggedSpace, split_plate, spring_to, task_cards::number as task_number, title,
};
use crate::agents::task::{ArchivedTask, TaskAction};
use crate::tokens::shell::EMOJI_SIZE;
use crate::tokens::shell::task::GLYPH as TASK_GLYPH;
use crate::{
    icon_picker::{self, Subject},
    palette::Palette,
    text_input::TextInput,
    theme_picker,
    tooltip::{Anchor, Tip},
};

#[cfg(test)]
use crate::tokens::shell::library::LIBRARY_WIDTH;
const CONVERSATION_REMOVED: &str = "The conversation is removed from this computer.";
const CONVERSATIONS_REMOVED: &str = "Their conversations are removed from this computer.";
pub(super) const LIBRARY_RESPONSE: f32 = 0.245;
pub(super) const LIBRARY_DAMPING: f32 = 0.92;
const SIDEBAR_FADE_OUT: f32 = 0.033;
const SIDEBAR_FADE_IN_DELAY: f32 = 0.08;
const SIDEBAR_FADE_IN: f32 = 0.13;
const RECEDE_SPAN: f32 = 0.48;
const RECEDE_SCALE: f32 = 0.076;
pub(super) const RECEDE_X: f32 = 128.;
const LIBRARY_BAND: f32 = 80.;
const LIBRARY_BAND_STIFFNESS: f32 = 0.25;
const LIBRARY_REST_SLACK: f32 = 0.25;

use crate::palette::{
    BUTTON_PLATE, CARD_PLATE, FIELD_PLATE, Ground, STATE_HOVERED, STATE_PRESSED, TEXT_PRIMARY, Tone,
};
use crate::tokens::shell::library::COLUMN_WIDTH;
pub(super) use crate::tokens::shell::library::LIBRARY_BACK_INSET;
use crate::tokens::shell::library::LIBRARY_PLATE;
use crate::tokens::shell::library::SECTION_COUNT_LINE;
use crate::tokens::shell::library::SECTION_COUNT_TEXT;
use crate::tokens::shell::library::SECTION_GAP;
use crate::tokens::shell::library::SECTION_GLYPH;
use crate::tokens::shell::library::SECTION_GLYPH_UNSELECTED;
use crate::tokens::shell::library::SECTION_HEIGHT;
use crate::tokens::shell::library::SECTION_LINE;
use crate::tokens::shell::library::SECTION_PAD;
use crate::tokens::shell::library::SECTION_RADIUS;
use crate::tokens::shell::library::SECTION_TEXT;
use crate::tokens::shell::library::SECTION_X;
use crate::tokens::shell::library::SECTIONS_TOP;
use crate::tokens::shell::library::TITLE_HEIGHT;
use crate::tokens::shell::library::TITLE_LINE;
use crate::tokens::shell::library::TITLE_SIZE;
use crate::tokens::shell::library::TITLE_TOP;
use crate::tokens::shell::library::TITLE_X;

use super::noted::noted;
use crate::elevation::Level;
use crate::tokens::shell::FAVICON_DRAWN;
use crate::tokens::shell::library::CARD_BRUSH;
use crate::tokens::shell::library::CARD_BRUSH_COLOR;
use crate::tokens::shell::library::CARD_BRUSH_GLYPH;
use crate::tokens::shell::library::CARD_BRUSH_INSET;
use crate::tokens::shell::library::CARD_DROP_RING;
use crate::tokens::shell::library::CARD_FIELD_HEIGHT;
use crate::tokens::shell::library::CARD_FIELD_INSET;
use crate::tokens::shell::library::CARD_FIELD_PLATE;
use crate::tokens::shell::library::CARD_FIELD_RADIUS;
use crate::tokens::shell::library::CARD_NAME_COLOR;
use crate::tokens::shell::library::CARD_NAME_GAP;
use crate::tokens::shell::library::CARD_NAME_HEIGHT;
use crate::tokens::shell::library::CARD_NAME_TOP;
use crate::tokens::shell::library::CARD_RADIUS;
use crate::tokens::shell::library::CARD_SLOT;
use crate::tokens::shell::library::CARD_SLOT_DASH;
use crate::tokens::shell::library::CARD_SLOT_X;
use crate::tokens::shell::library::CARD_WIDTH;
use crate::tokens::shell::library::PLUS_AFTER;
use crate::tokens::shell::library::PLUS_GAP;
use crate::tokens::shell::library::PLUS_GLYPH;
use crate::tokens::shell::library::PLUS_SIZE;
use crate::tokens::shell::library::SPACES_INSET;
use crate::tokens::shell::library::SPACES_LEFT;
use crate::tokens::shell::library::SPACES_PAGE;
use crate::tokens::shell::library::{CARD_GAP, CARD_LIFT_SCALE, HISTORY_GAP, HISTORY_PAD};
use crate::tokens::shell::library::{CARD_MORE_X, CARD_MORE_Y};
use crate::tokens::shell::{FOOT_GLYPH, FOOT_ROW, LIBRARY_BUTTON};
use crate::tokens::shell::{
    FOOT_PLATE, FOOT_PLATE_RADIUS, LIBRARY_OPEN_GLYPH, LIBRARY_OPEN_PLATE, LIGHT_LIBRARY_OPEN_PLATE,
};

use crate::tokens::shell::library::SEARCH_GLYPH;
use crate::tokens::shell::library::SEARCH_GLYPH_X;
use crate::tokens::shell::library::SEARCH_HEIGHT;
use crate::tokens::shell::library::SEARCH_PLACEHOLDER;
use crate::tokens::shell::library::SEARCH_RADIUS;
use crate::tokens::shell::library::SEARCH_RIGHT;
use crate::tokens::shell::library::SEARCH_TEXT_X;
use crate::tokens::shell::library::SEARCH_TOP;
use crate::tokens::shell::library::SEARCH_X;
use crate::tokens::shell::library::{
    FILTER_CHEVRON, FILTER_CHEVRON_GAP, FILTER_GAP, FILTER_PAD_LEFT, FILTER_PAD_RIGHT,
};

use super::recent_downloads::{come, progress, tile_glyph};
use crate::tokens::palette::{LIGHT_SHOWN, SHOWN};
use crate::tokens::shell::library::ARCHIVE_LEAST;
use crate::tokens::shell::library::ARCHIVE_TOP;
use crate::tokens::shell::library::ARCHIVE_WIDTH;
use crate::tokens::shell::library::ARCHIVED_FAVICON_X;
use crate::tokens::shell::library::ARCHIVED_LEFT;
use crate::tokens::shell::library::ARCHIVED_PITCH;
use crate::tokens::shell::library::ARCHIVED_PLATE;
use crate::tokens::shell::library::ARCHIVED_RADIUS;
use crate::tokens::shell::library::ARCHIVED_RIGHT;
use crate::tokens::shell::library::ARCHIVED_TEXT_END;
use crate::tokens::shell::library::ARCHIVED_TEXT_X;
use crate::tokens::shell::library::HEADING_BOTTOM;
use crate::tokens::shell::library::HEADING_HEIGHT;
use crate::tokens::shell::library::HEADING_TOP;
use crate::tokens::shell::library::HEADING_X;
use crate::tokens::shell::library::MEDIA_GAP;
use crate::tokens::shell::library::MEDIA_RADIUS;
use crate::tokens::shell::library::PAGE_LEAST;
use crate::tokens::shell::library::{
    DOWNLOAD_BAR_ABOVE, DOWNLOAD_BAR_GAP, DOWNLOAD_BAR_HEIGHT, DOWNLOAD_BAR_RADIUS,
    DOWNLOAD_BAR_WIDTH, DOWNLOAD_BUTTON, DOWNLOAD_BUTTON_GAP, DOWNLOAD_BUTTON_GLYPH,
    DOWNLOAD_BUTTON_PAD, DOWNLOAD_BUTTON_RADIUS, DOWNLOAD_BUTTON_TEXT, DOWNLOAD_DETAIL_ABOVE,
    DOWNLOAD_DETAIL_LINE, DOWNLOAD_DETAIL_SIZE, DOWNLOAD_GAP, DOWNLOAD_GLYPH, DOWNLOAD_GLYPH_INK,
    DOWNLOAD_LEFT, DOWNLOAD_NAME_LINE, DOWNLOAD_NAME_SIZE, DOWNLOAD_PAUSE_GLYPH, DOWNLOAD_PITCH,
    DOWNLOAD_RIGHT, DOWNLOAD_TILE, DOWNLOAD_TILE_LINE, DOWNLOAD_TILE_LINE_WIDTH,
    DOWNLOAD_TILE_RADIUS,
};
const MEDIA_COLUMNS: usize = 3;

const fn media_tile(list: f32) -> f32 {
    (list - ARCHIVED_LEFT - ARCHIVED_RIGHT - (MEDIA_COLUMNS as f32 - 1.) * MEDIA_GAP)
        / MEDIA_COLUMNS as f32
}

pub(super) fn list_width(window: f32) -> f32 {
    (window - PAGE_LEAST - COLUMN_WIDTH).clamp(ARCHIVE_LEAST, ARCHIVE_WIDTH)
}
const MEDIA_ICON: f32 = 32.;
const CAPTURE_BIT: u64 = 1 << 63;
const ARCHIVE_OVERDRAW: f32 = 300.;
use crate::tokens::shell::library::BUTTON_PROGRESS_BOTTOM;
use crate::tokens::shell::library::BUTTON_PROGRESS_FILL;
use crate::tokens::shell::library::BUTTON_PROGRESS_HEIGHT;
use crate::tokens::shell::library::BUTTON_PROGRESS_TRACK;
use crate::tokens::shell::library::BUTTON_PROGRESS_TRACK_PLATED;
use crate::tokens::shell::library::BUTTON_PROGRESS_WIDTH;
use crate::tokens::shell::library::LIGHT_BUTTON_PROGRESS_TRACK;
use crate::tokens::text;

const HEADINGS: [&str; 2] = ["Today", "Yesterday"];
const NOW: &str = "Now";

fn contains_folded(text: &str, folded_query: &str) -> bool {
    if folded_query.is_empty() {
        return true;
    }
    if folded_query.is_ascii() {
        let needle = folded_query.as_bytes();
        return text
            .as_bytes()
            .windows(needle.len())
            .any(|window| window.eq_ignore_ascii_case(needle));
    }
    text.to_lowercase().contains(folded_query)
}

fn comes_now(download: &Download) -> bool {
    download.held
        || matches!(
            download.state,
            DownloadState::Running | DownloadState::Paused
        )
}

#[derive(Clone)]
pub struct Archived {
    pub id: u64,
    pub url: SharedString,
    pub title: SharedString,
    pub archived: f64,
    pub little: bool,
    pub space: u64,
}

mod board_list;
mod history_list;
pub(super) mod keys;
pub use history_list::Visited;
pub(in crate::shell) use history_list::history_when;
use history_list::{History, Pointed, history_time};

pub(super) struct MediaVideo {
    name: SharedString,
    frame: Option<Arc<RenderImage>>,
}

#[derive(Clone)]
pub struct Captured {
    pub path: SharedString,
    pub name: SharedString,
    pub saved: f64,
}

pub(super) fn capture_id(path: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    path.hash(&mut hasher);
    CAPTURE_BIT | hasher.finish()
}

pub(super) fn is_video(name: &str) -> Option<bool> {
    let extension = name.rsplit_once('.')?.1.to_ascii_lowercase();
    match extension.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "avif" | "heic" | "heif" | "bmp" | "tif"
        | "tiff" | "svg" => Some(false),
        "mp4" | "m4v" | "mov" | "webm" | "mkv" | "ogv" => Some(true),
        _ => None,
    }
}

#[derive(Clone, Copy, PartialEq)]
pub enum DownloadState {
    Running,
    Paused,
    Done,
    Cancelled,
    Failed,
}

impl DownloadState {
    fn name(self) -> &'static str {
        match self {
            DownloadState::Running => "running",
            DownloadState::Paused => "paused",
            DownloadState::Done => "done",
            DownloadState::Cancelled => "cancelled",
            DownloadState::Failed => "failed",
        }
    }
}

#[derive(Clone)]
pub struct Download {
    pub id: u64,
    pub name: SharedString,
    pub url: SharedString,
    pub path: SharedString,
    pub received: i64,
    pub total: i64,
    pub state: DownloadState,
    pub open_when_done: bool,
    pub held: bool,
    pub started: f64,
    pub profile: u64,
    pub private: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DownloadAction {
    Open,
    Show,
    Pause,
    Resume,
    Cancel,
    Remove,
    Keep,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum DownloadChoice {
    Act(DownloadAction),
    CopyPath,
    Trash,
    Clear,
}

const TRASH: &str = match cfg!(all(target_os = "windows", not(test))) {
    true => "Move to Recycle Bin",
    false => "Move to Trash",
};

const SHOW: &str = match super::OFF_THE_MAC {
    true => "Show in Folder",
    false => "Show in Finder",
};

const REOPEN: &str = "Reopen";

fn end_fills(palette: &Palette) -> [Hsla; 3] {
    [
        palette.plate(BUTTON_PLATE),
        palette.ground_plate(Ground::Library, STATE_HOVERED),
        palette.ground_plate(Ground::Library, STATE_PRESSED),
    ]
}

fn end_ink(palette: &Palette) -> Hsla {
    palette.text(UNSELECTED_TITLE)
}

fn download_menu_items(
    download: &Download,
    finished: bool,
) -> Vec<(MenuEntry, Option<DownloadChoice>)> {
    let item = |title: &'static str, choice| (MenuEntry::new(title, true), Some(choice));
    let act = |title: &'static str, action| item(title, DownloadChoice::Act(action));
    let mut items = match download.state {
        _ if download.held => {
            let delete = MenuEntry::new("Delete", true).destructive();
            vec![
                act("Keep", DownloadAction::Keep),
                (delete, Some(DownloadChoice::Act(DownloadAction::Remove))),
            ]
        }
        DownloadState::Running | DownloadState::Paused => vec![
            match download.state {
                DownloadState::Paused => act("Resume", DownloadAction::Resume),
                _ => act("Pause", DownloadAction::Pause),
            },
            act("Cancel", DownloadAction::Cancel),
            (
                MenuEntry::new("Open When Done", true).checked(download.open_when_done),
                Some(DownloadChoice::Act(DownloadAction::Open)),
            ),
        ],
        DownloadState::Done => {
            let mut items = vec![
                act("Open", DownloadAction::Open),
                act(SHOW, DownloadAction::Show),
            ];
            if !download.path.is_empty() {
                items.push(item("Copy Path", DownloadChoice::CopyPath));
            }
            items.push((
                MenuEntry::new(TRASH, true).destructive(),
                Some(DownloadChoice::Trash),
            ));
            items
        }
        DownloadState::Cancelled | DownloadState::Failed => Vec::new(),
    };
    if !download.held {
        if !items.is_empty() {
            items.push((MenuEntry::line(), None));
        }
        items.push(act("Remove from List", DownloadAction::Remove));
    }
    items.push((
        MenuEntry::new("Clear List", finished),
        Some(DownloadChoice::Clear),
    ));
    items
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Section {
    Media,
    Downloads,
    Spaces,
    Archive,
    Agents,
    Boosts,
    Boards,
}

impl Section {
    pub(super) const ORDER: [Section; 7] = [
        Section::Downloads,
        Section::Archive,
        Section::Agents,
        Section::Media,
        Section::Spaces,
        Section::Boards,
        Section::Boosts,
    ];

    fn title(self) -> &'static str {
        match self {
            Section::Media => "Media",
            Section::Downloads => "Downloads",
            Section::Spaces => "Spaces",
            Section::Archive => "History",
            Section::Agents => "Threads",
            Section::Boosts => "Boosts",
            Section::Boards => "Boards",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Section::Media => "media",
            Section::Downloads => "downloads",
            Section::Spaces => "spaces",
            Section::Archive => "archive",
            Section::Agents => "agents",
            Section::Boosts => "boosts",
            Section::Boards => "boards",
        }
    }
}

#[derive(Debug, PartialEq)]
enum Line {
    Folder(u64, usize),
    Tab(u64, usize),
    Divider,
}

impl Space {
    fn card_lines(&self) -> Vec<Line> {
        let (pinned, today) = self.rows();
        let line = |row: u64| match self.is_folder(row) {
            true => Line::Folder(row, self.listed_depth(row)),
            false => Line::Tab(row, self.listed_depth(row)),
        };
        let divider = (!today.is_empty()).then_some(Line::Divider);
        let lines = pinned.into_iter().map(line).chain(divider);
        lines.chain(today.into_iter().map(line)).collect()
    }
}

pub(super) struct Library {
    search: Entity<TextInput>,
    cards: gpui::FocusHandle,
    keyed_card: Option<u64>,
    cards_seen: Vec<u64>,
    keyed_row: Option<(usize, usize)>,
    row_drawn: Rc<Cell<Option<Bounds<Pixels>>>>,
    new_board_drawn: Rc<Cell<Option<Bounds<Pixels>>>>,
    query: String,
    items: Vec<Item>,
    list: ListState,
    only: Only,
    history: History,
    named: bool,
    starts: [f64; 4],
    logged: Option<String>,
    opened: Option<String>,
    sites: Vec<(String, Option<bool>)>,
    drawn: crate::settings_rows::Drawn,
    steps_opened: Vec<(String, usize)>,
    steps_all: Vec<(String, usize)>,
    _search: Subscription,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) enum Only {
    #[default]
    All,
    Closed,
    Little,
    Tasks,
    Visited,
}

impl Only {
    fn label(self) -> &'static str {
        match self {
            Only::All => "All",
            Only::Closed => "Closed Tabs",
            Only::Little => "Little Window",
            Only::Tasks => "Threads",
            Only::Visited => "Visited",
        }
    }

    fn menu(little: bool, tasks: bool) -> Vec<Option<Only>> {
        let mut menu = vec![Some(Only::All), None, Some(Only::Closed)];
        menu.extend(little.then_some(Some(Only::Little)));
        menu.extend(tasks.then_some(Some(Only::Tasks)));
        menu.extend([None, Some(Only::Visited)]);
        menu
    }
}

fn rekeyed(library: &Library, items: &[Item]) -> Option<(usize, usize)> {
    let (line, column) = library.keyed_row?;
    let item = library.items.get(line)?;
    if let Some(at) = items.iter().position(|each| each == item) {
        return Some((at, column));
    }
    let rows = |items: &[Item]| -> Vec<Item> {
        let rings = |each: &&Item| {
            *each == item
                || !matches!(
                    each,
                    Item::Heading(_) | Item::Day(_) | Item::Clear | Item::PastSite(_)
                )
        };
        items.iter().filter(rings).copied().collect()
    };
    let took = crate::list_keys::took_place(item, &rows(&library.items), &rows(items))?;
    let at = items.iter().position(|each| *each == took)?;
    let column = match took {
        Item::Media(tiles) => tiles.iter().position(Option::is_some)?,
        _ => 0,
    };
    Some((at, column))
}

#[derive(Clone, Copy, PartialEq)]
enum Item {
    Heading(&'static str),
    Day(chrono::NaiveDate),
    Tab(usize),
    Visit(usize),
    Task(usize),
    Past(usize),
    Clear,
    PastHead(usize),
    PastSite(usize),
    PastStep(usize, usize),
    Boost(usize),
    Board(usize),
    Download(usize),
    Media([Option<Medium>; MEDIA_COLUMNS]),
}

fn day_heading(day: chrono::NaiveDate) -> String {
    day.format("%A %-d %B").to_string()
}

#[derive(Clone, Copy, PartialEq)]
enum Medium {
    Capture(usize),
    Download(usize),
}

const FIELD: &str = "space-field";

impl Shell {
    #[cfg(test)]
    pub(in crate::shell) fn library_search_keys(&self, window: &Window, cx: &App) -> bool {
        (self.library.as_ref())
            .is_some_and(|library| library.search.focus_handle(cx).is_focused(window))
    }

    pub fn set_archive(&mut self, archive: Vec<Archived>, cx: &mut Context<Self>) {
        let newest = archive.first().map_or(0., |tab| tab.archived);
        if self
            .closed_task
            .as_ref()
            .is_some_and(|(_, at)| newest >= *at)
        {
            self.closed_task = None;
        }
        self.archive_by_url.clear();
        for tab in &archive {
            self.archive_by_url
                .entry(tab.url.clone())
                .or_insert((tab.id, tab.archived));
        }
        self.archive = archive;
        let archive_by_url = &self.archive_by_url;
        let visited = self.library.as_ref().map(|library| &library.history.pages);
        self.page_favicons.retain(|url, _| {
            archive_by_url.contains_key(url)
                || visited.is_some_and(|pages| pages.iter().any(|visit| visit.page.url == *url))
        });
        if self.section == Section::Archive {
            self.filter(true, cx);
        }
    }

    pub fn set_archived_tasks(&mut self, mut tasks: Vec<ArchivedTask>, cx: &mut Context<Self>) {
        if self.one_space() {
            tasks.clear();
        }
        if tasks == self.archived_tasks {
            return;
        }
        self.archived_tasks = tasks;
        if self.section == Section::Archive {
            self.filter(true, cx);
        }
    }

    pub fn set_past_stand_ins(
        &mut self,
        mut titles: Vec<(String, SharedString)>,
        cx: &mut Context<Self>,
    ) {
        if self.one_space() {
            titles.clear();
        }
        if titles == self.past_stand_ins {
            return;
        }
        self.past_stand_ins = titles;
        if self.section == Section::Agents {
            self.filter(true, cx);
        }
    }

    pub(super) fn past_title(&self, past: &crate::agent_history::Past) -> SharedString {
        past_titled(&self.past_stand_ins, past)
    }

    pub(super) fn lists_download(&self, download: &Download) -> bool {
        match self.private {
            true => download.private && Some(download.profile) == self.private_profile(),
            false => !download.private,
        }
    }

    pub(super) fn private_profile(&self) -> Option<u64> {
        self.private
            .then(|| self.spaces.first().map(|space| space.profile))
            .flatten()
    }

    pub(super) fn has_section(&self, section: Section) -> bool {
        if section == Section::Boosts && crate::boosts::with(|boosts| boosts.all_off()) {
            return false;
        }
        !self.private || matches!(section, Section::Media | Section::Downloads)
    }

    pub(super) fn opening_section(&self) -> Section {
        match self.has_section(self.section) {
            true => self.section,
            false => Section::Downloads,
        }
    }

    pub fn set_downloads(&mut self, downloads: Vec<Download>, cx: &mut Context<Self>) {
        let downloads: Vec<Download> = downloads
            .into_iter()
            .filter(|download| self.lists_download(download))
            .collect();
        for download in &downloads {
            let before = self.downloads.iter().find(|each| each.id == download.id);
            if before.is_none_or(|before| before.state != download.state) {
                let state = download.state.name();
                log!(
                    "browser: download {} {state} {}",
                    download.id,
                    download.name
                );
            }
        }
        if downloads.len() != self.downloads.len() {
            log!("browser: downloads {}", downloads.len());
        }
        self.download_icons
            .retain(|id, _| downloads.iter().any(|each| each.id == *id));
        self.download_previews
            .retain(|id, _| id & CAPTURE_BIT != 0 || downloads.iter().any(|each| each.id == *id));
        let bar = bar_drawn(&self.downloads);
        let flying = self.flight.as_ref().map(|flight| flight.id);
        self.fly_new_download(&downloads, cx);
        self.downloads = downloads;
        self.recent_downloads_changed(cx);
        if matches!(self.section, Section::Downloads | Section::Media) {
            self.filter(true, cx);
        }
        let listed = self.library.is_some() && self.section == Section::Downloads;
        let flying = self.flight.as_ref().map(|flight| flight.id) != flying;
        if listed || flying || bar_drawn(&self.downloads) != bar {
            cx.notify();
        }
    }

    pub fn set_captures(&mut self, captures: Vec<Captured>, cx: &mut Context<Self>) {
        let captures = if self.private { Vec::new() } else { captures };
        self.download_previews.retain(|id, _| {
            id & CAPTURE_BIT == 0 || captures.iter().any(|each| capture_id(&each.path) == *id)
        });
        self.captures = captures;
        if self.section == Section::Media {
            self.filter(true, cx);
        }
        self.recent_downloads_changed(cx);
    }

    pub fn set_download_icon(&mut self, id: u64, icon: Option<Arc<Image>>, cx: &mut Context<Self>) {
        if let Some(entry) = self.download_icons.get_mut(&id) {
            *entry = icon;
            cx.notify();
        }
    }

    pub fn set_page_favicon(
        &mut self,
        url: SharedString,
        favicon: Option<Arc<Image>>,
        cx: &mut Context<Self>,
    ) {
        if let Some(entry) = self.page_favicons.get_mut(&url) {
            *entry = favicon;
            cx.notify();
        }
    }

    pub fn card_push(&self) -> f32 {
        if self.page_fullscreen {
            return 0.;
        }
        let out = match self.right {
            true => self.library_edge(),
            false => self.library_out(),
        };
        (self.library_width() - self.card_left()) * out
    }

    pub(super) fn section_width(&self, section: Section) -> f32 {
        match section {
            Section::Spaces => spaces_width(self.spaces.len(), f32::from(self.viewport.width)),
            _ => COLUMN_WIDTH + self.list_width(),
        }
    }

    pub(super) fn list_width(&self) -> f32 {
        list_width(f32::from(self.viewport.width))
    }

    pub(super) fn library_width(&self) -> f32 {
        let to = self.section_width(self.section);
        let Some((from, start)) = self.library_resize else {
            return to;
        };
        let t = self.since(start);
        spring_to(t, from, to, 0., LIBRARY_RESPONSE, LIBRARY_DAMPING).map_or(to, |(width, _)| width)
    }

    fn library_step(&self) -> Option<(f32, f32)> {
        let (from, speed, start) = self.library_motion?;
        let to = if self.library_open { 1. } else { 0. };
        let t = self.since(start);
        spring_to(t, from, to, speed, LIBRARY_RESPONSE, LIBRARY_DAMPING)
    }

    pub(super) fn library_out(&self) -> f32 {
        if let Some(out) = self
            .swipe
            .as_ref()
            .and_then(|swipe| self.library_swiped(swipe))
        {
            return out;
        }
        match self.library_step() {
            Some((out, _)) => out,
            None => f32::from(u8::from(self.library_open)),
        }
    }

    fn library_swiping(&self) -> bool {
        self.swipe
            .as_ref()
            .and_then(|swipe| self.library_swiped(swipe))
            .is_some()
    }

    pub(super) fn library_moving(&self) -> bool {
        self.library_motion.is_some() || self.library_swiping()
    }

    fn clicked_fade(&self) -> Option<(f32, Instant)> {
        self.sidebar_fade.filter(|_| !self.library_swiping())
    }

    pub(super) fn sidebar_opacity(&self) -> f32 {
        self.sidebar_opacity_at(self.clock.now())
    }

    pub(super) fn sidebar_opacity_at(&self, now: Instant) -> f32 {
        let Some((from, start)) = self.clicked_fade() else {
            return receded_opacity(self.library_out());
        };
        let shown = if self.library_open { 0. } else { 1. };
        let t = now.saturating_duration_since(start).as_secs_f32();
        let done = match self.library_open {
            true => t / SIDEBAR_FADE_OUT,
            false => (t - SIDEBAR_FADE_IN_DELAY) / SIDEBAR_FADE_IN,
        };
        if done >= 1. {
            shown
        } else {
            from + (shown - from) * done.max(0.)
        }
    }

    fn sidebar_fading(&self) -> bool {
        let shown = if self.library_open { 0. } else { 1. };
        self.clicked_fade().is_some() && self.sidebar_opacity() != shown
    }

    pub(super) fn sidebar_scale(&self) -> f32 {
        match self.clicked_fade() {
            Some(_) => 1.,
            None => 1. - RECEDE_SCALE * self.library_out(),
        }
    }

    pub(super) fn library_edge(&self) -> f32 {
        self.library_out().min(1.)
    }

    pub(super) fn library_column_left(&self) -> f32 {
        (self.library_edge() - 1.) * self.library_width()
    }

    fn library_past(&self) -> f32 {
        match self.clicked_fade() {
            Some(_) => 0.,
            None if self.right => 0.,
            None => past_end(self.library_out(), self.library_width()),
        }
    }

    pub(super) fn library_x(&self) -> f32 {
        match self.right {
            true => f32::from(self.viewport.width) - self.library_width() - self.library_behind(),
            false => self.library_column_left() + self.library_past(),
        }
    }

    fn library_behind(&self) -> f32 {
        (1. - self.library_edge()) * self.card_left()
    }

    pub(super) fn sidebar_shift(&self) -> f32 {
        match self.right {
            true => self.card_left() - self.library_behind(),
            false => 0.,
        }
    }

    pub(super) fn library_shown_from(&self) -> f32 {
        f32::from(self.viewport.width) - self.card_left() - self.card_push()
    }

    pub(super) fn library_opacity(sidebar_opacity: f32) -> f32 {
        1. - sidebar_opacity
    }

    pub(super) fn library_at_rest(&self) -> bool {
        panel_at_rest(self.library_edge(), self.library_width())
    }

    pub(super) fn set_library(&mut self, open: bool, cx: &mut Context<Self>) {
        if open == self.library_open || (open && (self.page_fullscreen || self.blank)) {
            return;
        }
        if open {
            self.section = self.opening_section();
            self.hide_link(cx);
        }
        let speed = self.library_step().map_or(0., |(_, speed)| speed);
        let opacity = Some(self.sidebar_opacity());
        self.move_library(open, self.library_out(), speed, opacity, cx);
    }

    pub(super) fn move_library(
        &mut self,
        open: bool,
        out: f32,
        speed: f32,
        opacity: Option<f32>,
        cx: &mut Context<Self>,
    ) {
        self.library_motion = Some((out, speed, crate::motion::start_at(self.clock.now(), cx)));
        self.sidebar_fade = opacity.map(|opacity| (opacity, self.clock.now()));
        self.library_open = open;
        if open {
            self.conceal_now(cx);
            self.recent_downloads_gone(cx);
            if self.library.is_none() {
                self.show_section(self.section, cx);
            }
        }
        cx.notify();
    }

    pub(super) fn view_section(&mut self, section: Section, cx: &mut Context<Self>) {
        if !self.has_section(section) {
            return;
        }
        if !self.library_open {
            self.section = section;
            return self.set_library(true, cx);
        }
        if section == self.section {
            return self.set_library(false, cx);
        }
        self.show_section(section, cx);
    }

    pub(super) fn manage_spaces(&mut self, cx: &mut Context<Self>) {
        if !(self.library_open && self.section == Section::Spaces) {
            self.view_section(Section::Spaces, cx);
        }
    }

    pub(super) fn shown_sections(&self) -> Vec<Section> {
        (Section::ORDER.into_iter())
            .filter(|&section| self.has_section(section))
            .collect()
    }

    pub fn show_spaces(&mut self, cx: &mut Context<Self>) {
        self.view_section(Section::Spaces, cx);
    }

    pub fn show_visited(&mut self, cx: &mut Context<Self>) {
        self.view_section(Section::Archive, cx);
    }

    pub fn show_agents(&mut self, cx: &mut Context<Self>) {
        self.view_section(Section::Agents, cx);
    }

    pub fn show_downloads(&mut self, cx: &mut Context<Self>) {
        if !self.library_open || self.section != Section::Downloads {
            self.run(Command::ViewDownloads, "chrome", cx);
        }
    }

    pub(super) fn show_section(&mut self, section: Section, cx: &mut Context<Self>) {
        if self.library.is_some() && self.section_width(section) != self.library_width() {
            self.library_resize = Some((
                self.library_width(),
                crate::motion::start_at(self.clock.now(), cx),
            ));
        }
        self.section = section;
        let placeholder = match section {
            Section::Media => "Search media",
            Section::Downloads => "Search downloads",
            Section::Spaces => "",
            Section::Archive => "Search history",
            Section::Agents => "Search threads",
            Section::Boosts => "Search boosts",
            Section::Boards => "Search boards",
        };
        let search = cx.new(|cx| TextInput::new(placeholder, cx));
        let observe = cx.observe(&search, |shell, _, cx| shell.filter(false, cx));
        let _ = search.read(cx).focus_handle(cx).tab_stop(true);
        self.library = Some(Library {
            search,
            query: String::new(),
            items: Vec::new(),
            list: ListState::new(0, ListAlignment::Top, px(ARCHIVE_OVERDRAW)),
            only: Only::All,
            history: History::new(self.learning_profile()),
            named: false,
            starts: [0.; 4],
            logged: None,
            opened: None,
            sites: Vec::new(),
            steps_opened: Vec::new(),
            steps_all: Vec::new(),
            drawn: Rc::default(),
            _search: observe,
            cards: cx.focus_handle().tab_stop(true),
            keyed_card: None,
            cards_seen: Vec::new(),
            keyed_row: None,
            row_drawn: Rc::default(),
            new_board_drawn: Rc::default(),
        });
        log!("browser: library section {}", section.name());
        if section == Section::Media && !self.private {
            self.browser.list_captures(cx);
        }
        if section == Section::Spaces {
            self.reset_cards();
            let (count, width) = (self.spaces.len(), self.section_width(section));
            log!("browser: library spaces {count} wide {width}");
        }
        self.filter(true, cx);
    }

    fn step_past_search(&mut self, undoing: bool, cx: &mut Context<Self>) {
        let empty = (self.library.as_ref())
            .is_some_and(|library| library.search.read(cx).text().is_empty());
        let offered = undoing && self.undo_offered && self.browser.undo_toast_showing(cx);
        if empty || offered {
            match undoing {
                true => self.undo(cx),
                false => self.redo(cx),
            };
            cx.stop_propagation();
        }
    }

    pub(super) fn close_library_now(&mut self) {
        self.library = None;
        self.library_open = false;
        self.library_resize = None;
        self.library_motion = None;
        self.sidebar_fade = None;
    }

    pub(super) fn step_library(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(at) = (self.library.as_mut()).and_then(|library| library.history.opening.take())
        {
            let ms = at.elapsed().as_secs_f64() * 1000.;
            log!(
                "browser: library {} first frame at {ms:.1} ms",
                self.section.name()
            );
            cx.on_next_frame(window, |shell, _, cx| shell.library_drawn(cx));
        }
        self.step_library_keys(window, cx);
        if self.library.is_none() {
            self.library_resize = None;
        }
        if self.step_cards() {
            window.request_animation_frame();
        }
        if let Some((from, start)) = self.library_resize {
            let (t, to) = (self.since(start), self.section_width(self.section));
            match spring_to(t, from, to, 0., LIBRARY_RESPONSE, LIBRARY_DAMPING) {
                Some(_) => window.request_animation_frame(),
                None => {
                    self.library_resize = None;
                    log!("browser: library resized {to}");
                }
            }
        }
        if self.library_motion.is_none() {
            if !self.library_open && !self.library_swiping() {
                self.library = None;
            }
            return;
        }
        if self.library_step().is_some() || self.sidebar_fading() {
            window.request_animation_frame();
            return;
        }
        self.library_motion = None;
        self.sidebar_fade = None;
        if self.library_open {
            let left = self.library_x();
            log!(
                "browser: library across {left:.0} to {:.0} of {:.0}",
                left + self.library_width(),
                f32::from(self.viewport.width)
            );
            log!("browser: library shown");
        } else {
            log!("browser: library hidden");
            self.library = None;
        }
    }

    pub(super) fn filter(&mut self, changed: bool, cx: &mut Context<Self>) {
        if changed && self.section == Section::Agents && self.library.is_some() {
            self.read_agent_history();
        }
        if changed && self.section == Section::Boosts && self.library.is_some() {
            self.read_boosts(cx);
        }
        if changed && self.section == Section::Boards && self.library.is_some() {
            self.read_boards(cx);
        }
        if self.section == Section::Archive && self.library.is_some() {
            self.ask_visited(cx);
        }
        let filtered = self.archive_filtered();
        let Some(library) = &mut self.library else {
            return;
        };
        let query = library.search.read(cx).text().trim().to_lowercase();
        if !changed && query == library.query {
            return;
        }
        if query != library.query {
            library.opened = None;
            library.keyed_row = None;
        }
        if self.section == Section::Agents
            && let Some(id) = library.opened.clone()
        {
            match self.agent_history.iter().position(|past| past.id == id) {
                Some(index) => {
                    let past = &self.agent_history[index];
                    let answers = match past.answers.is_empty() {
                        true => Vec::new(),
                        false => self.browser.agent_answers(&past.answers, cx),
                    };
                    library.sites = (past.sites().into_iter())
                        .map(|site| {
                            let answer = answers.iter().find(|(each, _)| *each == site);
                            (site, answer.map(|(_, may)| *may))
                        })
                        .collect();
                    let mut items = vec![Item::PastHead(index)];
                    if !library.sites.is_empty() {
                        items.push(Item::Heading("Sites"));
                        items.extend((0..library.sites.len()).map(Item::PastSite));
                    }
                    if !past.steps.is_empty() {
                        items.push(Item::Heading("Steps"));
                        items.extend(
                            (0..past.steps.len())
                                .rev()
                                .map(|step| Item::PastStep(index, step)),
                        );
                    }
                    let allowed: Vec<String> = (library.sites.iter())
                        .filter_map(|(site, answer)| match answer {
                            Some(true) => Some(format!("{site} allowed")),
                            Some(false) => Some(format!("{site} never")),
                            None => None,
                        })
                        .collect();
                    log!(
                        "browser: agents history shows {id}: {} steps, {} sites, answers {}",
                        past.steps.len(),
                        library.sites.len(),
                        if allowed.is_empty() {
                            "none".to_string()
                        } else {
                            allowed.join(", ")
                        }
                    );
                    if items != library.items {
                        library.list.reset(items.len());
                        library.keyed_row = rekeyed(library, &items);
                        library.items = items;
                    }
                    library.query = query;
                    cx.notify();
                    return;
                }
                None => library.opened = None,
            }
        }
        let found = |text: &str| contains_folded(text, &query);
        let only = if filtered { library.only } else { Only::All };
        let starts = self.browser.day_starts();
        library.starts = starts;
        let found: Vec<(Item, f64)> = match self.section {
            Section::Spaces => Vec::new(),
            Section::Archive => {
                let history = &library.history;
                let horizon = history.horizon().filter(|_| only == Only::All);
                let shown = |time: f64| horizon.is_none_or(|horizon| time >= horizon);
                let tabs = (self.archive.iter().enumerate())
                    .filter(|(_, tab)| match only {
                        Only::All | Only::Closed => true,
                        Only::Little => tab.little,
                        Only::Tasks | Only::Visited => false,
                    })
                    .filter(|(_, tab)| query.is_empty() || found(&tab.title) || found(&tab.url))
                    .filter(|(_, tab)| shown(tab.archived))
                    .map(|(index, tab)| (Item::Tab(index), tab.archived));
                let tasks = (self.archived_tasks.iter().enumerate())
                    .filter(|_| matches!(only, Only::All | Only::Tasks))
                    .filter(|(_, task)| {
                        query.is_empty() || found(&task.title) || found(&task.asked)
                    })
                    .filter(|(_, task)| shown(task.ended))
                    .map(|(index, task)| (Item::Task(index), task.ended));
                let mut listed: Vec<_> = tabs.chain(tasks).collect();
                let little = |little: bool| {
                    listed.iter().any(|(item, _)| {
                        matches!(item, Item::Tab(index) if self.archive[*index].little == little)
                    })
                };
                library.named = little(true) && little(false);
                let searched = query.is_empty() || history.found(&query);
                let visits = (history.pages.iter().enumerate())
                    .filter(|_| matches!(only, Only::All | Only::Visited))
                    .filter(|(_, visit)| !self.archive_by_url.contains_key(&visit.page.url))
                    .filter(|(_, visit)| {
                        searched || found(&visit.page.title) || found(&visit.page.url)
                    })
                    .map(|(index, visit)| (Item::Visit(index), visit.page.visited));
                listed.extend(visits);
                listed.sort_by(|a, b| b.1.total_cmp(&a.1));
                listed
            }
            Section::Agents => (self.agent_history.iter().enumerate())
                .filter(|(_, past)| {
                    query.is_empty()
                        || found(&past_titled(&self.past_stand_ins, past))
                        || found(&past.agent)
                })
                .map(|(index, past)| (Item::Past(index), past.ended as f64 * 1000.))
                .collect(),
            Section::Boosts => (self.boost_list.iter().enumerate())
                .filter(|(_, boost)| query.is_empty() || found(&boost.site))
                .map(|(index, _)| (Item::Boost(index), 0.))
                .collect(),
            Section::Boards => (self.board_list.iter().enumerate())
                .filter(|(_, board)| query.is_empty() || found(&board.name))
                .map(|(index, board)| (Item::Board(index), board.changed))
                .collect(),
            Section::Downloads => {
                let mut listed: Vec<_> = (self.downloads.iter().enumerate())
                    .filter(|(_, each)| query.is_empty() || found(&each.name) || found(&each.url))
                    .collect();
                listed.sort_by(|(_, a), (_, b)| {
                    (comes_now(b).cmp(&comes_now(a))).then(b.started.total_cmp(&a.started))
                });
                (listed.into_iter())
                    .map(|(index, download)| (Item::Download(index), download.started))
                    .collect()
            }
            Section::Media => {
                let tile = |medium| Item::Media([Some(medium), None, None]);
                let captures = (self.captures.iter().enumerate())
                    .filter(|(_, each)| query.is_empty() || found(&each.name))
                    .map(|(index, each)| (tile(Medium::Capture(index)), each.saved));
                let downloads = (self.downloads.iter().enumerate())
                    .filter(|(_, each)| {
                        each.state == DownloadState::Done && !each.held && !each.path.is_empty()
                    })
                    .filter(|(_, each)| is_video(&each.name).is_some())
                    .filter(|(_, each)| query.is_empty() || found(&each.name) || found(&each.url))
                    .map(|(index, each)| (tile(Medium::Download(index)), each.started));
                let mut media: Vec<_> = captures.chain(downloads).collect();
                media.sort_by(|a, b| b.1.total_cmp(&a.1));
                media
            }
        };
        let mut items = Vec::new();
        if self.section == Section::Agents && !found.is_empty() {
            items.push(Item::Clear);
        }
        let mut heading = None;
        for (item, time) in found {
            let day = match (item, starts.iter().position(|&start| time >= start)) {
                (Item::Download(index), _) if comes_now(&self.downloads[index]) => {
                    Item::Heading(NOW)
                }
                (_, Some(day @ (0 | 1))) => Item::Heading(HEADINGS[day]),
                _ => history_list::day(time).map_or(Item::Heading(""), Item::Day),
            };
            if self.section != Section::Boosts && heading != Some(day) {
                heading = Some(day);
                items.push(day);
            }
            if let (Item::Media([Some(medium), ..]), Some(Item::Media(row))) =
                (item, items.last_mut())
                && let Some(free) = row.iter_mut().find(|slot| slot.is_none())
            {
                *free = Some(medium);
                continue;
            }
            items.push(item);
        }
        if self.section == Section::Downloads {
            let names: Vec<&str> = (items.iter())
                .filter_map(|item| match item {
                    Item::Download(index) => Some(self.downloads[*index].name.as_ref()),
                    _ => None,
                })
                .collect();
            let names = names.join(", ");
            if library.logged.as_deref() != Some(names.as_str()) {
                log!("browser: library lists downloads: {names}");
                library.logged = Some(names);
            }
        }
        let old = library.items.len();
        if old > 0 && items.len() > old && items.starts_with(&library.items) {
            library.list.splice(old..old, items.len() - old);
            library.items = items;
        } else if items != library.items {
            library.list.reset(items.len());
            library.keyed_row = rekeyed(library, &items);
            library.items = items;
        }
        library.query = query;
        cx.notify();
    }

    fn open_archived(
        &mut self,
        id: u64,
        at: Point<Pixels>,
        modifiers: Modifiers,
        cx: &mut Context<Self>,
    ) {
        let Some(url) = (self.archive.iter())
            .find(|tab| tab.id == id)
            .map(|tab| tab.url.clone())
        else {
            return;
        };
        let web = url.starts_with("https://") || url.starts_with("http://");
        let page = self.preview_page().filter(|_| {
            web && self.selected != 0 && !modifiers.secondary(cx) && self.browser.link_previews()
        });
        let Some(page) = page else {
            return self.restore_archived(id, cx);
        };
        log!("browser: archived {id} in preview");
        self.browser
            .open_archived_preview(self.selected, id, url, at, page, cx);
    }

    pub fn kept_from_preview(&mut self, cx: &mut Context<Self>) {
        self.set_library(false, cx);
    }

    pub fn downloads(&self) -> &[Download] {
        &self.downloads
    }

    pub fn archive(&self) -> &[Archived] {
        &self.archive
    }

    pub fn archived_at(&self, url: &str) -> Option<(u64, f64)> {
        self.archive_by_url.get(url).copied()
    }

    pub fn reopen_archived(&mut self, id: u64, cx: &mut Context<Self>) -> bool {
        let kept = self.archive.iter().any(|tab| tab.id == id);
        if kept {
            self.restore_archived(id, cx);
        }
        kept
    }

    fn restore_archived(&mut self, id: u64, cx: &mut Context<Self>) {
        log!("browser: restore archived {id}");
        self.browser.restore_archived(id, cx);
        self.set_library(false, cx);
    }

    pub(super) fn restore_archived_task(&mut self, agent: SharedString, cx: &mut Context<Self>) {
        log!("browser: restore archived task {agent}");
        self.show_restored = Some(agent.clone());
        self.bring_back_task(agent, cx);
        self.set_library(false, cx);
    }

    fn delete_archived_task(&mut self, agent: SharedString, cx: &mut Context<Self>) {
        log!("browser: remove archived task {agent}");
        if self
            .closed_task
            .as_ref()
            .is_some_and(|(closed, _)| *closed == agent)
        {
            self.closed_task = None;
        }
        self.browser.task(agent.clone(), TaskAction::Delete, cx);
        self.keep(What::DELETE_ARCHIVED, Some(Edit::UndeleteTask(agent)), cx);
    }

    fn archive_filtered(&self) -> bool {
        let visited = (self.library.as_ref()).is_some_and(|library| library.history.any);
        let kinds = [
            !self.archive.is_empty(),
            !self.archived_tasks.is_empty(),
            visited,
        ];
        self.section == Section::Archive
            && (kinds.iter().filter(|kind| **kind).count() > 1
                || self.archive.iter().any(|tab| tab.little)
                || !self.archived_tasks.is_empty())
    }

    fn archive_only(&self) -> Only {
        match self.archive_filtered() {
            true => self
                .library
                .as_ref()
                .map_or(Only::All, |library| library.only),
            false => Only::All,
        }
    }

    fn archive_filter_menu(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        let only = self.archive_only();
        let menu = Only::menu(
            self.archive.iter().any(|tab| tab.little),
            !self.archived_tasks.is_empty(),
        );
        let entries = (menu.iter())
            .map(|each| match each {
                Some(each) => MenuEntry::new(each.label(), true).checked(*each == only),
                None => MenuEntry::line(),
            })
            .collect();
        let shell = cx.weak_entity();
        self.browser.context_menu(
            entries,
            position,
            false,
            self.menu_look(),
            Box::new(move |chosen, cx| {
                if let Some(&Some(only)) = chosen.and_then(|chosen| menu.get(chosen)) {
                    shell
                        .update(cx, |shell, cx| shell.filter_archive(only, cx))
                        .ok();
                }
            }),
            cx,
        );
    }

    fn filter_archive(&mut self, only: Only, cx: &mut Context<Self>) {
        let Some(library) = &mut self.library else {
            return;
        };
        library.only = only;
        let name = match only {
            Only::All => "all",
            Only::Closed => "closed",
            Only::Little => "little",
            Only::Tasks => "tasks",
            Only::Visited => "visited",
        };
        log!("browser: archive filter {name}");
        self.filter(true, cx);
    }

    fn archived_task_menu(
        &mut self,
        agent: SharedString,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let entries = vec![
            MenuEntry::new("Open Conversation", true),
            MenuEntry::line(),
            MenuEntry::new("Delete from Archive", true).destructive(),
        ];
        let shell = cx.weak_entity();
        self.browser.context_menu(
            entries,
            position,
            false,
            self.menu_look(),
            Box::new(move |chosen, cx| {
                shell
                    .update(cx, |shell, cx| match chosen {
                        Some(0) => shell.restore_archived_task(agent.clone(), cx),
                        Some(2) => shell.delete_archived_task(agent.clone(), cx),
                        _ => {}
                    })
                    .ok();
            }),
            cx,
        );
    }

    pub(super) fn archived_menu(
        &mut self,
        id: u64,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let Some(url) = self
            .archive
            .iter()
            .find(|tab| tab.id == id)
            .map(|tab| tab.url.clone())
        else {
            return;
        };
        let entries = vec![
            MenuEntry::new("Reopen Tab", true),
            MenuEntry::new("Copy URL", true),
            MenuEntry::line(),
            MenuEntry::new("Delete from Archive", true).destructive(),
        ];
        let shell = cx.weak_entity();
        self.browser.context_menu(
            entries,
            position,
            false,
            self.menu_look(),
            Box::new(move |chosen, cx| {
                shell
                    .update(cx, |shell, cx| match chosen {
                        Some(0) => shell.restore_archived(id, cx),
                        Some(1) => {
                            let link = shell.copied_link(&url);
                            shell.copy(&link, "Copied URL", cx)
                        }
                        Some(3) => {
                            log!("browser: remove archived {id}");
                            shell.delete_archived(id, cx);
                        }
                        _ => {}
                    })
                    .ok();
            }),
            cx,
        );
    }

    fn archive_section_menu(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        let full = !self.archive.is_empty() || !self.archived_tasks.is_empty();
        let entries = vec![
            MenuEntry::new("Clear Archive", full),
            MenuEntry::new("Clear History…", self.history_to_clear()),
        ];
        let shell = cx.weak_entity();
        self.browser.context_menu(
            entries,
            position,
            false,
            self.menu_look(),
            Box::new(move |chosen, cx| {
                let command = match chosen {
                    Some(0) => Command::ClearArchive,
                    Some(1) => Command::ClearHistory,
                    _ => return,
                };
                (shell.update(cx, |shell, cx| shell.run(command, "library", cx))).ok();
            }),
            cx,
        );
    }

    pub(super) fn clear_archive(&mut self, cx: &mut Context<Self>) {
        if self.archive.len() + self.archived_tasks.len() > 0 {
            self.empty_archive(cx);
        }
    }

    fn new_board_button(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let drawn = self
            .library
            .as_ref()
            .map(|library| library.new_board_drawn.clone());
        let log_drawn = canvas(
            |_, _, _| {},
            move |bounds: Bounds<Pixels>, _, _, _| {
                let Some(drawn) = &drawn else {
                    return;
                };
                if drawn.replace(Some(bounds)) != Some(bounds) {
                    log!(
                        "browser: library new board at {:.0} {:.0} {:.0} {:.0}",
                        f32::from(bounds.origin.x),
                        f32::from(bounds.origin.y),
                        f32::from(bounds.size.width),
                        f32::from(bounds.size.height)
                    );
                }
            },
        )
        .absolute()
        .size_full();
        let label = div()
            .flex()
            .items_start()
            .line_height(px(crate::tokens::shell::permission::LINE))
            .gap(px(crate::tokens::menu::GAP))
            .child("New Board")
            .child(
                div()
                    .relative()
                    .top(key_drop(cx))
                    .font_weight(FontWeight::NORMAL)
                    .text_size(px(text::SMALL))
                    .text_color(self.palette.gray(SECONDARY))
                    .child(keystroke_label("ctrl-shift-e")),
            );
        let button = super::permission::card_button_as(
            &self.palette,
            "library-new-board",
            label,
            super::permission::Look::Quiet,
        )
        .flex_none()
        .relative()
        .text_size(px(text::BODY))
        .on_click(cx.listener(|shell, _, _, cx| shell.run(Command::NewBoard, "library", cx)))
        .child(log_drawn);
        div()
            .flex()
            .justify_center()
            .mt(px(12.))
            .child(self.stop(button, "New Board".into()))
    }

    fn empty_line(&self, section: Section, unsearched: bool) -> &'static str {
        let tasks = self.archive_only() == Only::Tasks;
        match (section, unsearched) {
            (Section::Spaces, _) => "",
            (Section::Archive, true) if tasks => "Archived threads show here.",
            (Section::Archive, false) if tasks => "No threads match.",
            (Section::Archive, unsearched) => match (self.archive_only(), unsearched) {
                (Only::Visited, true) => "Pages you visit show here.",
                (Only::Visited, false) => "No visited pages match.",
                (Only::Closed | Only::Little, true) => "Closed Today tabs stay here for 30 days.",
                (Only::Closed | Only::Little, false) => "No closed tabs match.",
                (_, true) => "Pages you visit and tabs you close show here.",
                (_, false) => "No pages match.",
            },
            (Section::Agents, true) => "Archived threads stay here for 30 days.",
            (Section::Agents, false) => "No threads match.",
            (Section::Boosts, true) => {
                "A Boost restyles a site. Open the site, then pick Boost in its Site Controls."
            }
            (Section::Boosts, false) => "No Boosts match.",
            (Section::Boards, true) => {
                "A Board holds notes, pictures, links and drawings, laid out as you like."
            }
            (Section::Boards, false) => "No Boards match.",
            (Section::Downloads, true) => "Files you download show here.",
            (Section::Downloads, false) => "No downloads match.",
            (Section::Media, true) => "Saved captures and downloaded media show here.",
            (Section::Media, false) => "No media match.",
        }
    }

    pub(super) fn library_panel(
        &self,
        buttons: bool,
        sidebar_opacity: f32,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let Some(library) = &self.library else {
            return div();
        };
        let past = self.library_past();
        let sections = div()
            .id("library-sections")
            .when(self.a11y, |sections| {
                sections
                    .role(Role::TabList)
                    .aria_label("Sections")
                    .aria_orientation(gpui::Orientation::Vertical)
            })
            .absolute()
            .top(px(SECTIONS_TOP))
            .left(px(SECTION_X + past))
            .w(px(COLUMN_WIDTH - 2. * SECTION_X))
            .flex()
            .flex_col()
            .children(
                self.shown_sections()
                    .into_iter()
                    .map(|section| self.section_button(section, cx)),
            );
        let width = self.library_width();
        let right = self.right;
        let list_x = |x: f32| match right {
            true => x - COLUMN_WIDTH,
            false => x,
        };
        let back = div().id("library-back");
        let back = self
            .stop(back, "Back".into())
            .absolute()
            .map(|back| match right {
                true => back.right(px(LIBRARY_BACK_INSET)),
                false => back.left(px(LIBRARY_BACK_INSET + past)),
            })
            .bottom(px(LIBRARY_BACK_INSET))
            .size(px(NAV_SIZE))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(NAV_RADIUS))
            .block_mouse_except_scroll()
            .hover(|style| style.bg(self.palette.plate(STATE_HOVERED)))
            .active(|style| style.bg(self.palette.plate(STATE_PRESSED)))
            .on_click(cx.listener(|shell, _, _, cx| shell.run(Command::ViewLibrary, "library", cx)))
            .child(
                svg()
                    .path("icons/arrow-left.svg")
                    .size(px(16.))
                    .text_color(self.palette.glyph(NAV)),
            );
        let heading = div()
            .absolute()
            .top(px(TITLE_TOP))
            .left(px(SECTION_X + TITLE_X + past))
            .h(px(TITLE_HEIGHT))
            .flex()
            .items_center()
            .child(
                display_text("Library", TITLE_SIZE, TITLE_LINE, cx)
                    .text_color(self.palette.text(TEXT_PRIMARY)),
            );
        let column = div()
            .absolute()
            .left(px(if right { width - COLUMN_WIDTH } else { -past }))
            .top_0()
            .bottom_0()
            .w(px(COLUMN_WIDTH + past))
            .child(heading)
            .child(sections)
            .child(back)
            .children(buttons.then(|| self.window_buttons(px(COLUMN_WIDTH), cx)));
        let search = library.search.clone();
        let placeholder = self.palette.gray(SEARCH_PLACEHOLDER);
        let (caret, selection) = (self.palette.accent.into(), self.palette.selection());
        search.update(cx, |search, _| {
            search.set_colors(placeholder, caret, selection)
        });
        let filtered = self.archive_filtered();
        let field = div()
            .id("library-search")
            .relative()
            .flex_1()
            .min_w_0()
            .h(px(SEARCH_HEIGHT))
            .flex()
            .items_center()
            .pl(px(SEARCH_TEXT_X))
            .pr(px(12.))
            .rounded(px(SEARCH_RADIUS))
            .bg(self.palette.plate(FIELD_PLATE))
            .block_mouse_except_scroll()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |shell, _, window, cx| {
                    shell.take_keyboard(cx);
                    window.focus(&search.focus_handle(cx), cx);
                }),
            )
            .capture_action(cx.listener(|shell, _: &crate::text_input::Undo, _, cx| {
                shell.step_past_search(true, cx)
            }))
            .capture_action(cx.listener(|shell, _: &crate::text_input::Redo, _, cx| {
                shell.step_past_search(false, cx)
            }))
            .text_size(px(text::BODY))
            .text_color(self.palette.text(FORM_TEXT))
            .child(
                svg()
                    .path("icons/search.svg")
                    .absolute()
                    .left(px(SEARCH_GLYPH_X))
                    .top(px((SEARCH_HEIGHT - SEARCH_GLYPH) / 2.))
                    .size(px(SEARCH_GLYPH))
                    .text_color(placeholder),
            )
            .child(library.search.clone());
        let field = self.with_row_keys(field, cx);
        let filter = filtered.then(|| {
            let label = self.archive_only().label();
            self.stop(div().id("library-filter"), label.into())
                .flex_none()
                .pl(px(FILTER_PAD_LEFT))
                .pr(px(FILTER_PAD_RIGHT))
                .h(px(SEARCH_HEIGHT))
                .flex()
                .items_center()
                .gap(px(FILTER_CHEVRON_GAP))
                .rounded(px(SEARCH_RADIUS))
                .bg(self.palette.plate(FIELD_PLATE))
                .hover(|style| style.bg(self.palette.ground_plate(Ground::Library, STATE_HOVERED)))
                .active(|style| style.bg(self.palette.ground_plate(Ground::Library, STATE_PRESSED)))
                .block_mouse_except_scroll()
                .text_size(px(text::BODY))
                .text_color(self.palette.text(FORM_TEXT))
                .on_click(cx.listener(|shell, event: &ClickEvent, _, cx| {
                    shell.archive_filter_menu(event.position(), cx)
                }))
                .child(label)
                .child(
                    svg()
                        .path("icons/chevron-down.svg")
                        .flex_none()
                        .size(px(FILTER_CHEVRON))
                        .text_color(placeholder),
                )
        });
        let spaces = self.section == Section::Spaces;
        let archive = if library.items.is_empty() {
            let empty = self.empty_line(self.section, library.query.is_empty());
            let line = StyledText::new(empty);
            let laid = line.layout().clone();
            let drawn = self.empty_drawn.clone();
            let section = self.section.name();
            let log_drawn = crate::draws_logged().then(|| {
                canvas(
                    |_, _, _| {},
                    move |_, _, _, _| {
                        let bounds = laid.bounds();
                        let lines: usize = laid
                            .line_layouts()
                            .iter()
                            .map(|line| line.wrap_boundaries.len() + 1)
                            .sum();
                        let at = format!(
                            "{section} at {:.0} {:.0} lines {lines}",
                            f32::from(bounds.origin.x),
                            f32::from(bounds.size.width)
                        );
                        if drawn.replace(at.clone()) != at {
                            log!("browser: library empty {at}");
                        }
                    },
                )
                .absolute()
                .size_full()
            });
            div()
                .size_full()
                .pt(px(HEADING_TOP + 40.))
                .px(px(HEADING_X))
                .text_center()
                .text_size(px(text::SMALL))
                .text_color(self.palette.gray(SECONDARY))
                .child(div().relative().child(line).children(log_drawn))
                .children(
                    (self.section == Section::Boards && library.query.is_empty())
                        .then(|| self.new_board_button(cx)),
                )
                .into_any_element()
        } else {
            let item =
                cx.processor(|shell, index, window, cx| shell.archive_item(index, window, cx));
            let label = self.section.title();
            div()
                .size_full()
                .id("library-rows")
                .when(self.a11y, |rows| rows.role(Role::ListBox).aria_label(label))
                .child(list(library.list.clone(), item).size_full())
                .children(self.a11y.then(|| self.rows_announcer()))
                .into_any_element()
        };
        let (clip, x) = match right {
            true => {
                let from = self.library_shown_from();
                (Some(from), self.library_x() - from)
            }
            false => (None, self.library_x()),
        };
        let panel = div()
            .absolute()
            .left(px(x))
            .top_0()
            .bottom_0()
            .w(px(width))
            .opacity(Shell::library_opacity(sidebar_opacity))
            .child(column);
        let panel = self.with_stops(panel, cx);
        let list = self.list_width();
        let panel = match spaces {
            true => panel.child(self.space_cards(cx)),
            false => panel
                .child(
                    div()
                        .absolute()
                        .left(px(list_x(COLUMN_WIDTH + SEARCH_X)))
                        .top(px(SEARCH_TOP))
                        .w(px(list - SEARCH_X - SEARCH_RIGHT))
                        .flex()
                        .gap(px(FILTER_GAP))
                        .child(field)
                        .children(filter),
                )
                .child(
                    div()
                        .absolute()
                        .left(px(list_x(COLUMN_WIDTH)))
                        .top(px(ARCHIVE_TOP))
                        .bottom_0()
                        .w(px(list))
                        .child(archive),
                )
                .child(self.download_press_listeners(cx)),
        };
        match clip {
            Some(from) => div()
                .absolute()
                .left(px(from))
                .top_0()
                .bottom_0()
                .right_0()
                .overflow_hidden()
                .child(panel),
            None => panel,
        }
    }

    fn space_cards(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let cards: Vec<_> = self
            .spaces
            .iter()
            .map(|space| {
                let id = space.id;
                let card = self.space_card(space, cx).left(px(self.space_shift(id)));
                match self.space_lifted(id) {
                    true => deferred(super::scaled::scaled_from_middle(card, CARD_LIFT_SCALE))
                        .with_priority(1)
                        .into_any_element(),
                    false => card.into_any_element(),
                }
            })
            .collect();
        let plus = div()
            .id("library-new-space")
            .flex_none()
            .ml(px(PLUS_GAP - CARD_GAP))
            .mr(px(PLUS_AFTER))
            .size(px(PLUS_SIZE))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(self.palette.accent)
            .hover({
                let hovered = self.palette.accent_hovered();
                move |style| style.bg(hovered)
            })
            .active({
                let pressed = self.palette.accent_pressed();
                move |style| style.bg(pressed)
            })
            .block_mouse_except_scroll()
            .on_click(cx.listener(|shell, _, _, cx| {
                shell.run(Command::NewSpace, "library", cx);
                shell.set_library(false, cx);
            }))
            .child(
                svg()
                    .path("icons/nav-plus.svg")
                    .size(px(PLUS_GLYPH))
                    .text_color(self.palette.accent_label),
            );
        let (left, right) = match self.right {
            true => (0., COLUMN_WIDTH),
            false => (COLUMN_WIDTH, 0.),
        };
        let cards = div()
            .id("library-spaces")
            .absolute()
            .left(px(left))
            .top_0()
            .bottom_0()
            .right(px(right))
            .overflow_hidden()
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(px(-self.cards_at()))
                    .flex()
                    .items_center()
                    .gap(px(CARD_GAP))
                    .pl(px(SPACES_LEFT))
                    .py(px(SPACES_INSET))
                    .children(cards)
                    .child(plus),
            )
            .on_drag_move(
                cx.listener(|shell, event: &DragMoveEvent<DraggedSpace>, _, cx| {
                    shell.drag_space_over(event, cx)
                }),
            )
            .child(self.space_drop_listener(cx));
        self.with_card_keys(cards, cx)
    }

    fn space_card(&self, space: &Space, cx: &mut Context<Self>) -> Stateful<Div> {
        let id = space.id;
        let shell = cx.weak_entity();
        let palette = self.palette_of(id);
        let tint = self.space_tint_layer(id, CARD_RADIUS);
        let rows = space.card_lines().into_iter().map(|line| match line {
            Line::Divider => {
                let clear = clear_label(&palette, palette.tertiary());
                divider_box(&palette, self.hairline(), Some(clear)).into_any_element()
            }
            Line::Folder(folder, depth) => {
                let name = space
                    .folders
                    .folders
                    .get(&folder)
                    .map(|(name, _)| name.clone());
                let name = title(&palette, name.unwrap_or_default(), false).pr(px(PLATE_INSET));
                let elided = space.elides(folder);
                let icon = folder_icon(&palette, space.is_open(folder), elided);
                card_row(depth, plate(icon, name))
            }
            Line::Tab(tab, depth) => {
                let panes = space.panes(tab);
                if panes.len() == 1 {
                    let label = title(&palette, self.title(tab), false).pr(px(PLATE_INSET));
                    let icon = self.with_return_mark(
                        &palette,
                        tab,
                        FAVICON_SIZE,
                        self.tab_bitmap_in(&palette, tab),
                        || self.tab_icon_in(&palette, tab),
                        cx,
                    );
                    let plate = plate(icon, label);
                    let dragged = CardTab {
                        tab,
                        space: id,
                        depth,
                    };
                    let shell = shell.clone();
                    let plate =
                        plate
                            .id(("card-tab", tab))
                            .on_drag(dragged, move |dragged, _, _, cx| {
                                cx.new(|_| CardGhost {
                                    shell: shell.clone(),
                                    dragged: *dragged,
                                })
                            });
                    return card_row(depth, plate);
                }
                let weights = self.rest_weights(&panes, self.browser.space_tab(id));
                let segments =
                    panes
                        .iter()
                        .zip(weights)
                        .enumerate()
                        .map(|(index, (&pane, weight))| {
                            let speaker = self.still_speaker(&palette, pane);
                            self.segment(
                                &palette,
                                pane,
                                (weight, 0.),
                                index == 0,
                                false,
                                speaker,
                                cx,
                            )
                        });
                card_row(depth, split_plate(segments))
            }
        });
        let rows: Vec<_> = rows.collect();
        let field = self.card_field(space, &palette, cx);
        let half = URL_BUTTON_SIZE / 2.;
        let more = div()
            .id(("space-card-more", id))
            .absolute()
            .right(px(CARD_MORE_X - half))
            .bottom(px(CARD_MORE_Y - half))
            .size(px(URL_BUTTON_SIZE))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(NAV_RADIUS))
            .opacity(0.)
            .group_hover("space-card", |style| style.opacity(1.))
            .hover(|style| style.bg(palette.plate(STATE_HOVERED)))
            .when(self.a11y, |more| {
                more.button_named("Edit Space")
                    .pressed_by_mouse_down(true, false)
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |shell, event: &MouseDownEvent, _, cx| {
                    cx.stop_propagation();
                    shell.space_menu(id, event.position, cx)
                }),
            )
            .child(self.said_place("more", id))
            .child(
                svg()
                    .path("icons/ellipsis.svg")
                    .size(px(URL_BUTTON_GLYPH))
                    .text_color(palette.glyph(NAV)),
            );
        let card = div()
            .id(("space-card", id))
            .flex_none()
            .w(px(CARD_WIDTH))
            .h_full()
            .overflow_hidden()
            .rounded(px(CARD_RADIUS))
            .bg(palette.underlay)
            .child(tint)
            .shadow(Level::Resting.shadow())
            .block_mouse_except_scroll()
            .on_click(cx.listener(move |shell, _, _, cx| shell.pick_space(id, cx)))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |shell, event: &MouseDownEvent, _, cx| {
                    shell.space_menu(id, event.position, cx)
                }),
            )
            .on_drop(cx.listener(move |shell, dragged: &CardTab, _, cx| {
                shell.drop_on_card(*dragged, id, cx)
            }))
            .group("space-card")
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(CARD_RADIUS))
                    .group_hover("space-card", |style| {
                        style.bg(palette.ground_plate(Ground::Library, STATE_HOVERED))
                    })
                    .can_drop(move |dragged, _, _| {
                        dragged
                            .downcast_ref::<CardTab>()
                            .is_some_and(|d| d.space != id)
                    })
                    .group_drag_over::<CardTab>("space-card", |style| {
                        style
                            .border(px(CARD_DROP_RING))
                            .border_color(palette.accent)
                    }),
            )
            .child(self.said_place("card", id))
            .child(field)
            .child(div().children(rows))
            .child(more)
            .child(self.card_handle(id, &palette, cx));
        self.card_keyed(card, id, space.name.clone())
    }

    fn said_place(&self, what: &'static str, space: u64) -> impl IntoElement + use<> {
        let places = self.card_places.clone();
        let at_rest = !self.library_moving() && self.library_resize.is_none();
        canvas(
            move |bounds, _, _| {
                if at_rest && places.borrow_mut().insert((what, space), bounds) != Some(bounds) {
                    log!(
                        "browser: library {what} {space} at {} {} {} {}",
                        f32::from(bounds.origin.x).round(),
                        f32::from(bounds.origin.y).round(),
                        f32::from(bounds.size.width).round(),
                        f32::from(bounds.size.height).round(),
                    );
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full()
    }

    fn card_handle(
        &self,
        id: u64,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let half = URL_BUTTON_SIZE / 2.;
        let shell = cx.weak_entity();
        div()
            .id(("space-card-handle", id))
            .absolute()
            .left(px(CARD_MORE_X - half))
            .bottom(px(CARD_MORE_Y - half))
            .size(px(URL_BUTTON_SIZE))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(NAV_RADIUS))
            .opacity(0.)
            .group_hover("space-card", |style| style.opacity(1.))
            .hover(|style| style.bg(palette.plate(STATE_HOVERED)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|shell, event: &MouseDownEvent, _, cx| {
                    shell.space_press = Some(f32::from(event.position.x));
                    cx.stop_propagation()
                }),
            )
            .on_drag(DraggedSpace, move |_, offset, window, cx| {
                let now = f32::from(window.mouse_position().x);
                let handle = now - f32::from(offset.x);
                let pressed = shell
                    .read_with(cx, |shell, _| shell.space_press)
                    .ok()
                    .flatten()
                    .unwrap_or(now);
                let grab = CARD_MORE_X - half + (pressed - handle);
                Shell::start_space_drag(&shell, id, CARD_WIDTH, grab, cx)
            })
            .child(self.said_place("handle", id))
            .child(
                svg()
                    .path("icons/grip-vertical.svg")
                    .size(px(URL_BUTTON_GLYPH))
                    .text_color(palette.glyph(NAV)),
            )
    }

    fn card_field(
        &self,
        space: &Space,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let id = space.id;
        let renaming = self
            .renaming
            .as_ref()
            .filter(|renaming| renaming.naming == Naming::Space(id) && renaming.in_library);
        let held = renaming.is_some() || self.card_picking(id);
        let ink = palette.text(super::SPACE_NAME);
        let icon = crate::space_icon::mark(&space.icon, &space.name, super::SPACE_GLYPH, ink);
        let frames = self.slot_frames.clone();
        let slot = div()
            .id(("space-icon-slot", id))
            .flex_none()
            .relative()
            .size(px(CARD_SLOT))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(EMOJI_SIZE))
            .on_hover(cx.listener(move |shell, hovered: &bool, _, cx| {
                let frame = shell.slot_frames.borrow().get(&id).copied();
                let tip = frame.filter(|_| *hovered).map(|frame| {
                    (
                        Tip::named("Edit Space icon".into()),
                        Anchor::under(frame, shell.viewport),
                    )
                });
                shell.hover_tip(tip, cx);
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |shell, _, _, cx| {
                    shell.browser.tooltip(None, cx);
                    shell.card_press_closes = icon_picker::open_for(cx) == Some(Subject::Space(id));
                }),
            )
            .on_click(cx.listener(move |shell, _, _, cx| {
                cx.stop_propagation();
                if !std::mem::take(&mut shell.card_press_closes) {
                    shell.change_space_icon_in_card(id, cx);
                }
            }))
            .child(
                canvas(
                    move |bounds, _, _| {
                        frames.borrow_mut().insert(id, bounds);
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .child(
                div()
                    .absolute()
                    .size_full()
                    .when(!held, |dashes| {
                        dashes
                            .opacity(0.)
                            .group_hover(FIELD, |style| style.opacity(1.))
                    })
                    .child(dashed_square(palette.glyph(CARD_SLOT_DASH)).size_full()),
            )
            .child(self.said_place("slot", id))
            .child(icon);
        let name = match renaming {
            Some(renaming) => self
                .naming_field(renaming, cx)
                .id(("space-name", id))
                .pr_0()
                .on_click(|_, _, cx| cx.stop_propagation()),
            None => div()
                .id(("space-name", id))
                .flex_1()
                .min_w_0()
                .h_full()
                .flex()
                .items_center()
                .cursor_text()
                .text_color(palette.text(CARD_NAME_COLOR))
                .on_click(cx.listener(move |shell, _, window, cx| {
                    cx.stop_propagation();
                    shell.rename_space_in_card(id, window, cx);
                }))
                .relative()
                .child(self.said_place("name", id))
                .child(div().truncate().child(space.name.clone())),
        };
        let brushes = self.brush_frames.clone();
        let brush = div()
            .id(("space-brush", id))
            .flex_none()
            .size(px(CARD_BRUSH))
            .flex()
            .items_center()
            .justify_center()
            .relative()
            .rounded(px(NAV_RADIUS))
            .when(!held, |brush| {
                brush
                    .opacity(0.)
                    .group_hover(FIELD, |style| style.opacity(1.))
            })
            .hover(|style| style.bg(palette.plate(STATE_HOVERED)))
            .active(|style| style.bg(palette.plate(STATE_PRESSED)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |shell, _, _, cx| {
                    shell.card_press_closes = theme_picker::open_for(cx) == Some(id);
                }),
            )
            .on_click(cx.listener(move |shell, _, _, cx| {
                cx.stop_propagation();
                if !std::mem::take(&mut shell.card_press_closes) {
                    shell.edit_space_theme_in_card(id, cx);
                }
            }))
            .child(self.said_place("brush", id))
            .child(
                canvas(
                    move |bounds, _, _| {
                        brushes.borrow_mut().insert(id, bounds);
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .child(
                svg()
                    .path("icons/paintbrush.svg")
                    .size(px(CARD_BRUSH_GLYPH))
                    .text_color(palette.glyph(CARD_BRUSH_COLOR)),
            );
        let plate = palette.plate(CARD_FIELD_PLATE);
        let drawn = self.fields_drawn.clone();
        let log_drawn = crate::draws_logged().then(|| {
            canvas(
                |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
                move |_, hitbox, window, _| {
                    let shown = held || hitbox.is_hovered(window);
                    if drawn.borrow_mut().insert(id, shown) != Some(shown) {
                        let state = if shown { "shown" } else { "at rest" };
                        log!("browser: library field {id} {state} drawn");
                    }
                },
            )
            .absolute()
            .size_full()
        });
        div()
            .flex_none()
            .mt(px(CARD_NAME_TOP))
            .h(px(CARD_NAME_HEIGHT))
            .px(px(CARD_FIELD_INSET))
            .flex()
            .items_center()
            .child(
                div()
                    .id(("space-field", id))
                    .group(FIELD)
                    .relative()
                    .w_full()
                    .h(px(CARD_FIELD_HEIGHT))
                    .flex()
                    .items_center()
                    .gap(px(CARD_NAME_GAP))
                    .pl(px(CARD_SLOT_X))
                    .pr(px(CARD_BRUSH_INSET))
                    .rounded(px(CARD_FIELD_RADIUS))
                    .when(held, |field| field.bg(plate))
                    .group_hover(FIELD, |style| style.bg(plate))
                    .text_size(px(text::BODY))
                    .font_weight(FontWeight::SEMIBOLD)
                    .children(log_drawn)
                    .child(self.said_place("field", id))
                    .child(slot)
                    .child(name)
                    .child(brush),
            )
    }

    fn drop_on_card(&mut self, dragged: CardTab, space: u64, cx: &mut Context<Self>) {
        if dragged.space == space {
            return;
        }
        log!("browser: library dragged {} to space {space}", dragged.tab);
        self.move_to_space(dragged.tab, space, false, cx);
    }

    fn card_ghost(&self, dragged: CardTab) -> AnyElement {
        let CardTab { tab, space, depth } = dragged;
        let palette = self.palette_of(space);
        let behind = Hsla::from(self.space_color_of(space));
        let behind = Hsla::from(palette.underlay).blend(behind);
        let label = title(&palette, self.title(tab), true).pr(px(PLATE_INSET));
        let row = plate(self.tab_icon_in(&palette, tab), label);
        let row = selected_plate(&palette, row, 1., 0.);
        div()
            .w(px(CARD_WIDTH
                - 2. * PLATE_INSET
                - depth as f32 * FOLDER_INDENT))
            .h(px(PLATE_HEIGHT))
            .rounded(px(PLATE_RADIUS))
            .bg(behind)
            .shadow(Level::Popover.shadow())
            .child(row)
            .into_any_element()
    }

    fn pick_space(&mut self, space: u64, cx: &mut Context<Self>) {
        log!("browser: library space {space}");
        self.show_space(space, cx);
        self.set_library(false, cx);
    }

    fn archive_item(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        self.history_row_drawn(index, cx);
        let Some(item) = self
            .library
            .as_ref()
            .and_then(|library| library.items.get(index))
        else {
            return div().into_any_element();
        };
        let heading = |heading: SharedString| {
            div()
                .pt(px(HEADING_TOP))
                .pb(px(HEADING_BOTTOM))
                .pl(px(HEADING_X))
                .child(
                    div()
                        .h(px(HEADING_HEIGHT))
                        .flex()
                        .items_center()
                        .text_size(px(text::SMALL))
                        .line_height(px(HEADING_HEIGHT))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(self.palette.gray(SECONDARY))
                        .child(heading),
                )
                .into_any_element()
        };
        let tab = match *item {
            Item::Heading(name) => return heading(name.into()),
            Item::Day(day) => return heading(day_heading(day).into()),
            Item::Tab(tab) => tab,
            Item::Visit(page) => return self.visited_item(page, cx),
            Item::Task(task) => return self.archived_task_item(task, cx),
            Item::Past(past) => return self.past_task_item(past, cx),
            Item::Clear => return self.agents_clear_item(cx),
            Item::PastHead(past) => return self.past_head_item(past, cx),
            Item::PastSite(site) => return self.past_site_item(site, cx),
            Item::PastStep(past, step) => return self.past_step_item(past, step, cx),
            Item::Boost(boost) => return self.boost_item(boost, cx),
            Item::Board(board) => return self.board_item(board, cx),
            Item::Download(download) => return self.download_item(download, cx),
            Item::Media(row) => return self.media_row(row, window, cx),
        };
        let (row, index) = (Item::Tab(tab), tab);
        let Some(tab) = self.archive.get(tab) else {
            return div().into_any_element();
        };
        let (id, url) = (tab.id, tab.url.clone());
        let title = if tab.title.is_empty() {
            url.clone()
        } else {
            tab.title.clone()
        };
        if !self.page_favicons.contains_key(&url) {
            self.page_favicons.insert(url.clone(), None);
            self.browser.page_favicon(&url, cx);
        }
        let icon = div()
            .children(noted(move || format!("favicon archived-tab {index}")))
            .child(favicon(
                &self.palette,
                self.page_favicons.get(&url).cloned().flatten(),
            ));
        let named = self.library.as_ref().is_some_and(|library| library.named);
        let when = history_time(tab.archived, crate::clock::twelve_hour());
        let pointed = (self.library.as_ref())
            .is_some_and(|library| library.history.pointed == Some(Pointed::Closed(id)));
        let mut end = match pointed {
            true => vec![
                (self.end_word(("archived-reopen", id), REOPEN))
                    .on_click(cx.listener(move |shell, _, _, cx| {
                        cx.stop_propagation();
                        shell.restore_archived(id, cx)
                    }))
                    .into_any_element(),
            ],
            false => vec![
                self.history_end_words(
                    match tab.little && named {
                        true => format!("Closed {when} in a Little Window"),
                        false => format!("Closed {when}"),
                    }
                    .into(),
                ),
            ],
        };
        end.extend(pointed.then(|| {
            let remove = move |shell: &mut Shell, cx: &mut Context<Shell>| {
                log!("browser: remove archived {id}");
                shell.delete_archived(id, cx)
            };
            (self.history_trash(("archived-trash", id), "Delete from Archive", remove, cx))
                .into_any_element()
        }));
        let drawn = (self.library.as_ref()).map(|library| {
            crate::settings_rows::drawn(format!("library archived {id}"), library.drawn.clone())
        });
        let plate = div()
            .id(("archived", id))
            .on_hover(cx.listener(move |shell, hovered: &bool, _, cx| {
                shell.point_history(Pointed::Closed(id), *hovered, cx)
            }))
            .hover(|style| style.bg(self.palette.ground_plate(Ground::Library, STATE_HOVERED)))
            .active(|style| style.bg(self.palette.ground_plate(Ground::Library, STATE_PRESSED)))
            .on_click(cx.listener(move |shell, event: &ClickEvent, _, cx| {
                shell.open_archived(id, event.position(), event.modifiers(), cx)
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |shell, event: &MouseDownEvent, _, cx| {
                    shell.archived_menu(id, event.position, cx)
                }),
            )
            .children(drawn);
        self.history_row(plate, row, icon, title, end, pointed)
            .into_any_element()
    }

    fn archived_task_about(&self, task: &ArchivedTask) -> String {
        let when = match &self.library {
            Some(library) if task.ended > 0. => {
                history_when(task.ended, library.starts, crate::clock::twelve_hour())
            }
            _ => String::new(),
        };
        task.about_at(&when)
    }

    fn archived_task_item(&mut self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(task) = self.archived_tasks.get(index) else {
            return div().into_any_element();
        };
        let agent = task.agent.clone();
        let title = if task.title.is_empty() {
            task.asked.clone()
        } else {
            task.title.clone()
        };
        let about = SharedString::from(self.archived_task_about(task));
        let number = task_number(&agent);
        let mark = (div())
            .child(super::knot::listed(
                &self.palette,
                self.palette.text(UNSELECTED_TITLE),
                None,
            ))
            .children(noted(move || format!("knot archived-task {number}")));
        let menu_agent = agent.clone();
        div()
            .h(px(ARCHIVED_PITCH))
            .pl(px(ARCHIVED_LEFT))
            .pr(px(ARCHIVED_RIGHT))
            .py(px((ARCHIVED_PITCH - ARCHIVED_PLATE) / 2.))
            .child(
                div()
                    .id(("archived-task", task_number(&agent)))
                    .map(|plate| self.library_row(plate, Item::Task(index), 0, ARCHIVED_RADIUS))
                    .size_full()
                    .relative()
                    .rounded(px(ARCHIVED_RADIUS))
                    .block_mouse_except_scroll()
                    .hover(|style| {
                        style.bg(self.palette.ground_plate(Ground::Library, STATE_HOVERED))
                    })
                    .active(|style| {
                        style.bg(self.palette.ground_plate(Ground::Library, STATE_PRESSED))
                    })
                    .on_click(cx.listener(move |shell, _, _, cx| {
                        shell.restore_archived_task(agent.clone(), cx)
                    }))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |shell, event: &MouseDownEvent, _, cx| {
                            shell.archived_task_menu(menu_agent.clone(), event.position, cx)
                        }),
                    )
                    .child(
                        div()
                            .absolute()
                            .left(px(HISTORY_PAD))
                            .top_0()
                            .bottom_0()
                            .flex()
                            .items_center()
                            .child(mark),
                    )
                    .child(
                        div()
                            .size_full()
                            .flex()
                            .flex_col()
                            .justify_center()
                            .pl(px(HISTORY_PAD + FAVICON_DRAWN + HISTORY_GAP))
                            .pr(px(12.))
                            .child(
                                text_line(
                                    title,
                                    text::BODY,
                                    17.,
                                    self.palette.text(UNSELECTED_TITLE),
                                )
                                .children(noted(move || format!("title archived-task {number}"))),
                            )
                            .child(text_line(
                                about,
                                text::SMALL,
                                15.,
                                self.palette.gray(SECONDARY),
                            )),
                    ),
            )
            .into_any_element()
    }

    fn read_agent_history(&mut self) {
        let Some(profile) = self.learning_profile() else {
            self.agent_history = Vec::new();
            return;
        };
        let read = crate::agent_history::read(&self.browser.agent_history(profile));
        let count = read.len();
        let living = crate::agent_history::living(read, crate::usage::now());
        if living.len() != count {
            self.browser
                .set_agent_history(profile, &crate::agent_history::write(&living));
        }
        self.agent_history = (living.into_iter())
            .filter(|past| past.sorted.is_none())
            .collect();
    }

    pub(super) fn delete_past_task(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(profile) = self.learning_profile() else {
            return;
        };
        log!("browser: agents history delete {id}");
        let edit = Edit::DeleteThread {
            profile,
            id: id.to_string(),
        };
        let back = edit.apply(self, cx);
        self.keep(What::DELETE_THREAD, back, cx);
    }

    pub(super) fn clear_agent_history(&mut self, cx: &mut Context<Self>) {
        let Some(profile) = self.learning_profile() else {
            return;
        };
        let read = crate::agent_history::read(&self.browser.agent_history(profile));
        let living = crate::agent_history::living(read, crate::usage::now());
        let count = (living.iter()).filter(|past| past.sorted.is_none()).count();
        if count == 0 {
            return;
        }
        let (message, detail) = match count {
            1 => ("Remove 1 thread?".to_string(), CONVERSATION_REMOVED),
            _ => (format!("Remove {count} threads?"), CONVERSATIONS_REMOVED),
        };
        let shell = cx.weak_entity();
        self.browser.confirm(
            message,
            detail.into(),
            "Remove",
            Box::new(move |cx| {
                let clear = |shell: &mut Shell, cx: &mut Context<Shell>| {
                    log!("browser: agents history cleared");
                    let read = crate::agent_history::read(&shell.browser.agent_history(profile));
                    let sorts: Vec<_> = (read.into_iter())
                        .filter(|past| past.sorted.is_some())
                        .collect();
                    let text = crate::agent_history::write(&sorts);
                    shell.browser.set_agent_history(profile, &text);
                    shell.browser.remove_kept_threads(profile, cx);
                    shell.filter(true, cx);
                };
                shell.update(cx, clear).ok();
            }),
            cx,
        );
    }

    fn past_task_item(&mut self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(past) = self.agent_history.get(index) else {
            return div().into_any_element();
        };
        let id = past.id.clone();
        let opened = id.clone();
        let noted_id = id.clone();
        let drawn = (self.library.as_ref()).map(|library| {
            crate::settings_rows::drawn(format!("library past {id}"), library.drawn.clone())
        });
        let group: SharedString = format!("past-{index}").into();
        let about = SharedString::from(past.ended(&crate::agents::time_or_day(past.ended)));
        let dot = match past.end {
            Some(crate::agents::kept::End::Done) | None => crate::agents::task::Dot::Done,
            Some(_) => crate::agents::task::Dot::Ended,
        };
        let ink = self.palette.text(UNSELECTED_TITLE);
        let (mark, mark_x) = match past.thread() {
            true => (
                div()
                    .size(px(FAVICON_SIZE))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .relative()
                            .child(super::knot::listed(&self.palette, ink, None))
                            .children(noted(|| format!("knot past {id}"))),
                    )
                    .into_any_element(),
                ARCHIVED_FAVICON_X,
            ),
            false => (
                div()
                    .relative()
                    .child(self.status_mark(dot))
                    .children(noted(|| format!("mark past {id}")))
                    .into_any_element(),
                ARCHIVED_FAVICON_X + (FAVICON_SIZE - TASK_GLYPH) / 2.,
            ),
        };
        let close = div()
            .id(("past-delete", index))
            .absolute()
            .right(px(8.))
            .top_0()
            .bottom_0()
            .flex()
            .items_center()
            .invisible()
            .group_hover(group.clone(), |style| style.visible())
            .child(
                svg()
                    .path("icons/x.svg")
                    .size(px(14.))
                    .text_color(self.palette.text(SECONDARY)),
            )
            .on_click(cx.listener(move |shell, _, _, cx| {
                cx.stop_propagation();
                shell.delete_past_task(&id, cx)
            }));
        div()
            .h(px(ARCHIVED_PITCH))
            .pl(px(ARCHIVED_LEFT))
            .pr(px(ARCHIVED_RIGHT))
            .py(px((ARCHIVED_PITCH - ARCHIVED_PLATE) / 2.))
            .child(
                div()
                    .id(("past-task", index))
                    .map(|plate| self.library_row(plate, Item::Past(index), 0, ARCHIVED_RADIUS))
                    .group(group)
                    .size_full()
                    .relative()
                    .rounded(px(ARCHIVED_RADIUS))
                    .hover(|style| {
                        style.bg(self.palette.ground_plate(Ground::Library, STATE_HOVERED))
                    })
                    .children(drawn)
                    .on_click(cx.listener(move |shell, _, _, cx| shell.open_past_task(&opened, cx)))
                    .child(
                        div()
                            .absolute()
                            .left(px(mark_x))
                            .top_0()
                            .bottom_0()
                            .flex()
                            .items_center()
                            .child(mark),
                    )
                    .child(
                        div()
                            .size_full()
                            .flex()
                            .flex_col()
                            .justify_center()
                            .pl(px(ARCHIVED_TEXT_X))
                            .pr(px(30.))
                            .child(
                                text_line(self.past_title(past), text::BODY, 17., ink)
                                    .children(noted(|| format!("title past {noted_id}"))),
                            )
                            .child(
                                text_line(about, text::SMALL, 15., self.palette.gray(SECONDARY))
                                    .children(noted(|| format!("about past {noted_id}"))),
                            ),
                    )
                    .child(close),
            )
            .into_any_element()
    }

    pub(super) fn open_past_task(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(library) = &mut self.library else {
            return;
        };
        library.opened = Some(id.to_string());
        self.filter(true, cx);
    }

    pub(super) fn close_past_task(&mut self, cx: &mut Context<Self>) {
        let Some(library) = &mut self.library else {
            return;
        };
        if library.opened.take().is_some() {
            log!("browser: agents history lists");
        }
        self.filter(true, cx);
    }

    pub(super) fn revoke_past_site(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(library) = &self.library else {
            return;
        };
        let opened = library.opened.as_deref();
        let past = self
            .agent_history
            .iter()
            .find(|past| Some(past.id.as_str()) == opened);
        let (Some(past), Some((site, Some(_)))) = (past, library.sites.get(index)) else {
            return;
        };
        let (answers, site) = (past.answers.clone(), site.clone());
        self.browser.revoke_agent_answer(&answers, &site, cx);
        self.filter(true, cx);
    }

    fn list_button(
        &self,
        id: impl Into<gpui::ElementId>,
        label: &'static str,
        name: SharedString,
    ) -> Stateful<Div> {
        self.stop(div().id(id), name)
            .px(px(8.))
            .py(px(3.))
            .rounded(px(ARCHIVED_RADIUS))
            .text_size(px(text::SMALL))
            .text_color(self.palette.gray(SECONDARY))
            .hover(|style| style.bg(self.palette.ground_plate(Ground::Library, STATE_HOVERED)))
            .child(label)
    }

    fn past_head_item(&mut self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(past) = self.agent_history.get(index) else {
            return div().into_any_element();
        };
        let drawn = (self.library.as_ref()).map(|library| {
            crate::settings_rows::drawn("library back".into(), library.drawn.clone())
        });
        let back = div()
            .id("past-back")
            .map(|back| self.library_row(back, Item::PastHead(index), 0, ARCHIVED_RADIUS))
            .absolute()
            .left(px(ARCHIVED_FAVICON_X + FAVICON_SIZE / 2. - 12.))
            .top(px((ARCHIVED_PLATE - 24.) / 2.))
            .size(px(24.))
            .rounded(px(ARCHIVED_RADIUS))
            .flex()
            .items_center()
            .justify_center()
            .hover(|style| style.bg(self.palette.plate(STATE_HOVERED)))
            .children(drawn)
            .child(
                svg()
                    .path("icons/arrow-left.svg")
                    .size(px(FAVICON_SIZE))
                    .text_color(self.palette.text(SECONDARY)),
            )
            .on_click(cx.listener(|shell, _, _, cx| shell.close_past_task(cx)));
        div()
            .h(px(ARCHIVED_PITCH))
            .pl(px(ARCHIVED_LEFT))
            .pr(px(ARCHIVED_RIGHT))
            .py(px((ARCHIVED_PITCH - ARCHIVED_PLATE) / 2.))
            .child(
                div()
                    .size_full()
                    .relative()
                    .child(
                        div()
                            .size_full()
                            .flex()
                            .flex_col()
                            .justify_center()
                            .pl(px(ARCHIVED_TEXT_X))
                            .pr(px(8.))
                            .child(text_line(
                                self.past_title(past),
                                text::BODY,
                                17.,
                                self.palette.text(UNSELECTED_TITLE),
                            ))
                            .child(text_line(
                                past.page_about().into(),
                                text::SMALL,
                                15.,
                                self.palette.gray(SECONDARY),
                            )),
                    )
                    .child(back),
            )
            .into_any_element()
    }

    fn past_site_item(&mut self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some((site, answer)) =
            (self.library.as_ref()).and_then(|library| library.sites.get(index))
        else {
            return div().into_any_element();
        };
        let answer_words = match answer {
            Some(true) => "Always Allow",
            Some(false) => "Never",
            None => "Asks first",
        };
        let revoke = answer.is_some().then(|| {
            let drawn = (self.library.as_ref()).map(|library| {
                crate::settings_rows::drawn(format!("library revoke {site}"), library.drawn.clone())
            });
            self.list_button(
                ("past-revoke", index),
                "Revoke",
                format!("Revoke {site}").into(),
            )
            .relative()
            .children(drawn)
            .on_click(cx.listener(move |shell, _, _, cx| shell.revoke_past_site(index, cx)))
        });
        div()
            .h(px(ARCHIVED_PITCH))
            .pl(px(ARCHIVED_LEFT))
            .pr(px(ARCHIVED_RIGHT + 8.))
            .py(px((ARCHIVED_PITCH - ARCHIVED_PLATE) / 2.))
            .flex()
            .items_center()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .justify_center()
                    .pl(px(ARCHIVED_TEXT_X))
                    .child(text_line(
                        site.clone().into(),
                        text::BODY,
                        17.,
                        self.palette.text(UNSELECTED_TITLE),
                    ))
                    .child(text_line(
                        answer_words.into(),
                        text::SMALL,
                        15.,
                        self.palette.gray(SECONDARY),
                    )),
            )
            .children(revoke)
            .into_any_element()
    }

    fn past_step_title(&self, past: usize, step: usize) -> Option<String> {
        let each = self.agent_history.get(past)?.steps.get(step)?;
        let did = crate::agents::tools::Did {
            tool: each.action.clone(),
            site: each.site.clone(),
            target: each.target.clone(),
            ..Default::default()
        };
        let refused = !each.refused.is_empty();
        let failed = each.failed.as_deref();
        Some(crate::agents::tools::entry_title(&did, refused, failed))
    }

    fn past_step_item(&mut self, index: usize, step: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(past) = self.agent_history.get(index) else {
            return div().into_any_element();
        };
        let Some(each) = past.steps.get(step) else {
            return div().into_any_element();
        };
        let Some(title) = self.past_step_title(index, step) else {
            return div().into_any_element();
        };
        let when = crate::agents::local_time(each.at);
        let refused = crate::agents::tools::refusal_shown(&each.action, &each.refused);
        let under = match refused.is_empty() {
            true => when,
            false => format!("{when} · Refused: {refused}"),
        };
        let key = (past.id.clone(), step);
        let opens = !each.url.is_empty();
        let (opened, all) = match &self.library {
            Some(library) => (
                library.steps_opened.contains(&key),
                library.steps_all.contains(&key),
            ),
            None => (false, false),
        };
        let secondary = self.palette.gray(SECONDARY);
        let head = div()
            .h(px(ARCHIVED_PITCH))
            .pl(px(ARCHIVED_LEFT))
            .pr(px(ARCHIVED_RIGHT + 8.))
            .py(px((ARCHIVED_PITCH - ARCHIVED_PLATE) / 2.))
            .flex()
            .items_center()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .flex()
                    .flex_col()
                    .justify_center()
                    .pl(px(ARCHIVED_TEXT_X))
                    .pr(px(8.))
                    .child(text_line(
                        title.clone().into(),
                        text::BODY,
                        17.,
                        self.palette.text(UNSELECTED_TITLE),
                    ))
                    .child(text_line(under.into(), text::SMALL, 15., secondary)),
            )
            .child(crate::settings_rows::chevron_slot(
                opens.then_some(opened),
                secondary,
            ));
        if !opens {
            return head.into_any_element();
        }
        let drawn = (self.library.as_ref()).map(|library| {
            crate::settings_rows::drawn(format!("library step {step}"), library.drawn.clone())
        });
        let head = head
            .id(("past-step", step))
            .relative()
            .children(drawn)
            .map(|head| self.library_row(head, Item::PastStep(index, step), 0, ARCHIVED_RADIUS))
            .aria_expanded(opened)
            .on_click(cx.listener(move |shell, _, _, cx| shell.open_past_step(step, false, cx)));
        let part = opened.then(|| {
            let more = cx.listener(move |shell, _: &gpui::ClickEvent, _, cx| {
                shell.open_past_step(step, true, cx)
            });
            crate::settings_rows::sent_part(
                ("past-step-all", step),
                None,
                &each.url,
                &each.sent,
                !each.refused.is_empty(),
                all,
                (self.palette.text(UNSELECTED_TITLE), secondary),
                true,
                move |window, cx| more(&gpui::ClickEvent::default(), window, cx),
            )
            .pl(px(ARCHIVED_LEFT + ARCHIVED_TEXT_X))
            .pr(px(ARCHIVED_RIGHT + 8.))
            .pb(px((ARCHIVED_PITCH - ARCHIVED_PLATE) / 2.))
        });
        div().child(head).children(part).into_any_element()
    }

    pub(super) fn open_past_step(&mut self, step: usize, all: bool, cx: &mut Context<Self>) {
        let Some(library) = &mut self.library else {
            return;
        };
        let Some(id) = library.opened.clone() else {
            return;
        };
        let key = (id, step);
        let place = |keys: &[(String, usize)]| keys.iter().position(|each| *each == key);
        let said = match (all, place(&library.steps_opened)) {
            (true, _) => {
                library.steps_all.push(key.clone());
                "shows all"
            }
            (false, Some(at)) => {
                library.steps_opened.remove(at);
                "closed"
            }
            (false, None) => {
                library.steps_opened.push(key.clone());
                "opened"
            }
        };
        let past = (library.items.iter()).position(|item| match item {
            Item::PastStep(_, each) => *each == step,
            _ => false,
        });
        if let Some(at) = past {
            library.list.splice(at..at + 1, 1);
        }
        log!("browser: library step {step} {said}");
        cx.notify();
    }

    fn read_boosts(&mut self, cx: &mut Context<Self>) {
        let Some(profile) = self.learning_profile() else {
            self.boost_list = Vec::new();
            return;
        };
        if !crate::boosts::with(|boosts| boosts.loaded(profile)) {
            self.browser.load_boosts(profile, cx);
        }
        self.boost_list = crate::boosts::with(|boosts| boosts.list(profile));
    }

    pub(super) fn list_boosts(&mut self, cx: &mut Context<Self>) {
        self.filter(true, cx);
    }

    fn boost_item(&mut self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(boost) = self.boost_list.get(index) else {
            return div().into_any_element();
        };
        let site = boost.site.clone();
        let about = match boost.on {
            true => boost.summary.describe(),
            false => format!("Off. {}", boost.summary.describe()),
        };
        let menu = |site: SharedString| {
            move |shell: &mut Shell,
                  event: &MouseDownEvent,
                  _: &mut Window,
                  cx: &mut Context<Shell>| {
                cx.stop_propagation();
                shell.boost_menu(site.clone(), event.position, cx)
            }
        };
        div()
            .h(px(ARCHIVED_PITCH))
            .pl(px(ARCHIVED_LEFT))
            .pr(px(ARCHIVED_RIGHT))
            .py(px((ARCHIVED_PITCH - ARCHIVED_PLATE) / 2.))
            .child(
                div()
                    .id(("boost", index))
                    .map(|plate| self.library_row(plate, Item::Boost(index), 0, ARCHIVED_RADIUS))
                    .size_full()
                    .relative()
                    .rounded(px(ARCHIVED_RADIUS))
                    .hover(|style| {
                        style.bg(self.palette.ground_plate(Ground::Library, STATE_HOVERED))
                    })
                    .when(!boost.on, |row| row.opacity(0.5))
                    .on_mouse_down(MouseButton::Left, cx.listener(menu(site.clone())))
                    .on_mouse_down(MouseButton::Right, cx.listener(menu(site.clone())))
                    .child(
                        div()
                            .absolute()
                            .left(px(ARCHIVED_FAVICON_X))
                            .top_0()
                            .bottom_0()
                            .flex()
                            .items_center()
                            .child(
                                svg()
                                    .path("icons/globe.svg")
                                    .size(px(FAVICON_SIZE))
                                    .text_color(self.palette.text(SECONDARY)),
                            ),
                    )
                    .child(
                        div()
                            .size_full()
                            .flex()
                            .flex_col()
                            .justify_center()
                            .pl(px(ARCHIVED_TEXT_X))
                            .pr(px(12.))
                            .child(text_line(
                                site,
                                text::BODY,
                                17.,
                                self.palette.text(UNSELECTED_TITLE),
                            ))
                            .child(text_line(
                                about.into(),
                                text::SMALL,
                                15.,
                                self.palette.gray(SECONDARY),
                            )),
                    ),
            )
            .into_any_element()
    }

    pub(super) fn boost_menu(
        &mut self,
        site: SharedString,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let Some(profile) = self.learning_profile() else {
            return;
        };
        let Some(on) =
            crate::boosts::with(|boosts| boosts.get(profile, &site)).map(|boost| boost.on)
        else {
            return;
        };
        let show = match super::OFF_THE_MAC {
            true => "Show in Folder",
            false => "Show in Finder",
        };
        let entries = vec![
            MenuEntry::new("Edit CSS…", true),
            MenuEntry::new("Edit Script…", true),
            MenuEntry::new(if on { "Turn Off" } else { "Turn On" }, true),
            MenuEntry::new(show, true),
            MenuEntry::line(),
            MenuEntry::new("Delete…", true).destructive(),
        ];
        let shell = cx.weak_entity();
        self.browser.context_menu(
            entries,
            position,
            false,
            self.menu_look(),
            Box::new(move |chosen, cx| {
                shell
                    .update(cx, |shell, cx| match chosen {
                        Some(0) => shell.edit_boost_file(profile, &site, cx),
                        Some(1) => shell.edit_boost_script_file(profile, &site, cx),
                        Some(2) => shell.set_boost_on(profile, &site, !on, cx),
                        Some(3) => shell.show_boost_file(profile, &site, cx),
                        Some(5) => shell.delete_boost(profile, &site, cx),
                        _ => {}
                    })
                    .ok();
            }),
            cx,
        );
    }

    pub fn set_boost_on(&mut self, profile: u64, site: &str, on: bool, cx: &mut Context<Self>) {
        log!("browser: boost {site} {}", if on { "on" } else { "off" });
        let changes = crate::boosts::with(|boosts| boosts.set_on(profile, site, on));
        self.browser.show_boosts(changes, cx);
        self.list_boosts(cx);
    }

    fn show_boost_file(&mut self, profile: u64, site: &str, cx: &mut Context<Self>) {
        let folder = crate::boosts::with(|boosts| boosts.folder(profile));
        if let Some(folder) = folder {
            self.browser
                .show_file(&folder.join(format!("{site}.css")), cx);
        }
    }

    pub(super) fn delete_boost(&mut self, profile: u64, site: &str, cx: &mut Context<Self>) {
        let edit =
            (self.take_boost(profile, site, cx)).map(|gone| Edit::RestoreBoost { profile, gone });
        self.keep(What::DELETE_BOOST, edit, cx);
    }

    pub(super) fn take_boost(
        &mut self,
        profile: u64,
        site: &str,
        cx: &mut Context<Self>,
    ) -> Option<crate::boosts::Gone> {
        log!("browser: boost {site} deleted");
        let (gone, changes) = crate::boosts::with(|boosts| {
            (boosts.gone(profile, site), boosts.delete(profile, site))
        });
        self.browser.show_boosts(changes, cx);
        self.list_boosts(cx);
        gone
    }

    fn agents_clear_item(&mut self, cx: &mut Context<Self>) -> AnyElement {
        div()
            .w_full()
            .h(px(ARCHIVED_PITCH))
            .pr(px(ARCHIVED_RIGHT + 8.))
            .flex()
            .items_center()
            .justify_end()
            .child(
                self.list_button("agents-clear", "Clear", "Clear".into())
                    .on_click(cx.listener(|shell, _, _, cx| shell.clear_agent_history(cx))),
            )
            .into_any_element()
    }

    fn media_row(
        &mut self,
        row: [Option<Medium>; MEDIA_COLUMNS],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let line = Item::Media(row);
        let tiles: Vec<_> = (row.iter().enumerate())
            .filter_map(|(column, medium)| Some((column, (*medium)?)))
            .filter_map(|(column, medium)| {
                let (id, path, name) = match medium {
                    Medium::Capture(index) => self
                        .captures
                        .get(index)
                        .map(|each| (capture_id(&each.path), each.path.clone(), each.name.clone())),
                    Medium::Download(index) => self
                        .downloads
                        .get(index)
                        .map(|each| (each.id, each.path.clone(), each.name.clone())),
                }?;
                Some(self.media_tile(id, path, name, (line, column), window, cx))
            })
            .collect();
        div()
            .pl(px(ARCHIVED_LEFT))
            .pr(px(ARCHIVED_RIGHT))
            .pb(px(MEDIA_GAP))
            .flex()
            .gap(px(MEDIA_GAP))
            .children(tiles)
            .into_any_element()
    }

    fn media_tile(
        &mut self,
        id: u64,
        path: SharedString,
        name: SharedString,
        (line, column): (Item, usize),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if !self.download_previews.contains_key(&id) {
            self.download_previews.insert(id, None);
            self.browser.file_preview(id, &path, cx);
        }
        let video = is_video(&name) == Some(true);
        let playing = video
            .then(|| self.video_frame(id, &path, &name, window, cx))
            .flatten();
        let picture = match self.download_previews.get(&id).cloned().flatten() {
            _ if let Some(frame) = playing => img(frame)
                .size_full()
                .rounded(px(MEDIA_RADIUS))
                .into_any_element(),
            Some(preview) if preview.photo => img(preview.image)
                .size_full()
                .object_fit(ObjectFit::Cover)
                .into_any_element(),
            Some(preview) => img(preview.image).size(px(MEDIA_ICON)).into_any_element(),
            None => svg()
                .path(if video {
                    "icons/video.svg"
                } else {
                    "icons/image.svg"
                })
                .size(px(MEDIA_ICON * 0.75))
                .text_color(self.palette.text(SECONDARY))
                .into_any_element(),
        };
        let shown = self.palette.plate(STATE_HOVERED);
        div()
            .id(("media", id))
            .map(|tile| self.library_row(tile, line, column, MEDIA_RADIUS))
            .relative()
            .flex_none()
            .size(px(media_tile(self.list_width())))
            .flex()
            .items_center()
            .justify_center()
            .overflow_hidden()
            .rounded(px(MEDIA_RADIUS))
            .bg(self.palette.plate(LIBRARY_PLATE))
            .block_mouse_except_scroll()
            .on_click({
                let path = path.clone();
                cx.listener(move |shell, _, _, cx| shell.open_media(&path, cx))
            })
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(
                    move |shell, event: &MouseDownEvent, _, cx| match id & CAPTURE_BIT {
                        0 => shell.download_menu(id, event.position, cx),
                        _ => shell.capture_menu(path.clone(), event.position, cx),
                    },
                ),
            )
            .child(picture)
            .child(
                div()
                    .id("plate")
                    .absolute()
                    .size_full()
                    .hover(|style| style.bg(shown))
                    .active(|style| style.bg(self.palette.plate(STATE_PRESSED))),
            )
            .children(video.then(|| {
                svg()
                    .path("icons/video.svg")
                    .absolute()
                    .left(px(6.))
                    .bottom(px(6.))
                    .size(px(14.))
                    .text_color(Hsla::white())
            }))
            .into_any_element()
    }

    fn video_frame(
        &mut self,
        id: u64,
        path: &str,
        name: &SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Arc<RenderImage>> {
        if !self.media_videos.contains_key(&id) {
            let side = (media_tile(self.list_width()) * window.scale_factor()).ceil() as u32;
            if !self.browser.open_video(id, path, side, cx) {
                return None;
            }
            self.media_videos.insert(
                id,
                MediaVideo {
                    name: name.clone(),
                    frame: None,
                },
            );
        }
        self.videos_drawn.insert(id);
        window.request_animation_frame();
        let video = self.media_videos.get_mut(&id)?;
        if let Some(frame) = self.browser.video_frame(id, cx) {
            match video.frame.replace(frame) {
                Some(shown) => window.drop_image(shown).unwrap_or_default(),
                None => log!("browser: media video playing {}", video.name),
            }
        }
        video.frame.clone()
    }

    pub(super) fn stop_videos(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let drawn = std::mem::take(&mut self.videos_drawn);
        let gone: Vec<u64> = self
            .media_videos
            .keys()
            .filter(|id| !drawn.contains(id))
            .copied()
            .collect();
        for id in gone {
            self.browser.close_video(id, cx);
            let Some(video) = self.media_videos.remove(&id) else {
                continue;
            };
            if let Some(frame) = video.frame {
                window.drop_image(frame).unwrap_or_default();
            }
            log!("browser: media video stopped {}", video.name);
        }
        if !self.media_videos.is_empty() {
            window.request_animation_frame();
        }
    }

    pub(super) fn open_media(&mut self, path: &str, cx: &mut Context<Self>) {
        log!("browser: open media {path}");
        self.browser.open_at(&[file_url(path)], false, 0, 0, cx);
        self.set_library(false, cx);
    }

    pub(super) fn capture_menu(
        &mut self,
        path: SharedString,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let entries = vec![
            MenuEntry::new("Open", true),
            MenuEntry::line(),
            MenuEntry::new("Delete", true).destructive(),
        ];
        let chosen = move |chosen, shell: &mut Shell, cx: &mut Context<Shell>| match chosen {
            Some(0) => shell.open_media(&path, cx),
            Some(2) => shell.delete_capture(&path, cx),
            _ => {}
        };
        if self.library.is_none() {
            let in_reveal = self.sidebar_hidden;
            return self.context_menu_in(entries, position, in_reveal, Box::new(chosen), cx);
        }
        let shell = cx.weak_entity();
        self.browser.context_menu(
            entries,
            position,
            false,
            self.menu_look(),
            Box::new(move |at, cx| {
                shell.update(cx, |shell, cx| chosen(at, shell, cx)).ok();
            }),
            cx,
        );
    }

    fn delete_capture(&mut self, path: &str, cx: &mut Context<Self>) {
        log!("browser: delete capture {path}");
        if !self.browser.trash(path, cx) {
            return;
        }
        self.captures.retain(|each| each.path.as_ref() != path);
        self.filter(true, cx);
        self.browser.list_captures(cx);
    }

    fn section_button(&self, section: Section, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let selected = section == self.section;
        let label = section.title();
        let glyph = match section {
            Section::Media => "icons/library-media.svg",
            Section::Downloads => "icons/library-downloads.svg",
            Section::Spaces => "icons/library-spaces.svg",
            Section::Archive => "icons/library-history.svg",
            Section::Agents => "icons/library-threads.svg",
            Section::Boosts => "icons/library-boosts.svg",
            Section::Boards => "icons/library-boards.svg",
        };
        let running = match section {
            Section::Downloads => self.downloads_running(),
            _ => 0,
        };
        let (drawn, name) = (self.buttons_drawn.clone(), section.name());
        let at_rest = !self.library_moving() && self.library_resize.is_none();
        let log_drawn = crate::draws_logged().then(|| {
            canvas(
                move |bounds, _, _| {
                    if at_rest && drawn.borrow_mut().insert(name, bounds) != Some(bounds) {
                        log!(
                            "browser: library button {name} at {} {} {} {}",
                            f32::from(bounds.origin.x).round(),
                            f32::from(bounds.origin.y).round(),
                            f32::from(bounds.size.width).round(),
                            f32::from(bounds.size.height).round(),
                        );
                    }
                },
                |_, _, _, _| {},
            )
            .absolute()
            .top_0()
            .left_0()
            .size_full()
        });
        let shown = self.shown_sections();
        let at = shown.iter().position(|&each| each == section).unwrap_or(0);
        let last = shown.len().saturating_sub(1);
        div()
            .id(label)
            .when(self.a11y, |button| {
                button
                    .role(Role::Tab)
                    .aria_label(label)
                    .aria_selected(selected)
            })
            .tab_index(0)
            .focus_from_keys_only()
            .focus_visible(self.stop_ring())
            .on_key_down(move |event, window, cx| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                match event.keystroke.key.as_str() {
                    "down" if at < last => window.focus_next(cx),
                    "up" if at > 0 => window.focus_prev(cx),
                    "down" | "up" => {}
                    _ => return,
                }
                cx.stop_propagation();
            })
            .relative()
            .w_full()
            .h(px(SECTION_HEIGHT))
            .flex()
            .items_center()
            .gap(px(SECTION_GAP))
            .px(px(SECTION_PAD))
            .rounded(px(SECTION_RADIUS))
            .block_mouse_except_scroll()
            .when(selected, |button| button.bg(self.palette.selected(0.)))
            .when(!selected, |button| {
                button
                    .hover(|style| {
                        style.bg(self.palette.ground_plate(Ground::Library, STATE_HOVERED))
                    })
                    .active(|style| {
                        style.bg(self.palette.ground_plate(Ground::Library, STATE_PRESSED))
                    })
            })
            .on_click(cx.listener(move |shell, _, _, cx| {
                if section != shell.section {
                    shell.show_section(section, cx);
                }
            }))
            .when(section == Section::Archive, |button| {
                button.on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|shell, event: &MouseDownEvent, _, cx| {
                        shell.archive_section_menu(event.position, cx)
                    }),
                )
            })
            .child(
                svg()
                    .path(glyph)
                    .flex_none()
                    .size(px(SECTION_GLYPH))
                    .text_color(if selected {
                        self.palette.text(TEXT_PRIMARY)
                    } else {
                        self.palette.glyph(SECTION_GLYPH_UNSELECTED)
                    }),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_size(px(SECTION_TEXT))
                    .line_height(px(SECTION_LINE))
                    .text_color(self.palette.text(TEXT_PRIMARY))
                    .child(label),
            )
            .children((running > 0).then(|| {
                div()
                    .flex_none()
                    .text_size(px(SECTION_COUNT_TEXT))
                    .line_height(px(SECTION_COUNT_LINE))
                    .text_color(self.palette.text(self.palette.secondary()))
                    .child(format!("{running} running"))
            }))
            .children(log_drawn)
    }

    fn downloads_running(&self) -> usize {
        (self.downloads.iter())
            .filter(|each| each.state == DownloadState::Running && !each.held)
            .count()
    }

    fn download_item(&mut self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(download) = self.downloads.get(index) else {
            return div().into_any_element();
        };
        let id = download.id;
        let (state, held) = (download.state, download.held);
        let site = host(&download.url);
        let when = (self.library.as_ref()).map_or(String::new(), |library| {
            history_when(
                download.started,
                library.starts,
                crate::clock::twelve_hour(),
            )
        });
        let come = come(download.received, download.total);
        let status: SharedString = match state {
            _ if held => "May harm your computer".into(),
            DownloadState::Running => come.into(),
            DownloadState::Paused => format!("Paused · {come}").into(),
            DownloadState::Done => format!("{} · {site} · {when}", bytes(download.received)).into(),
            DownloadState::Cancelled => format!("Cancelled · {site}").into(),
            DownloadState::Failed => format!("Failed · {site}").into(),
        };
        let progress = progress(download);
        let (name, glyph) = (download.name.clone(), tile_glyph(download));
        let filed = state == DownloadState::Done && !held && !download.path.is_empty();
        if filed && !self.download_previews.contains_key(&id) {
            let path = download.path.clone();
            self.download_previews.insert(id, None);
            self.browser.file_preview(id, &path, cx);
        }
        let tile = div()
            .flex_none()
            .size(px(DOWNLOAD_TILE))
            .rounded(px(DOWNLOAD_TILE_RADIUS));
        let tile = match self.download_previews.get(&id).cloned().flatten() {
            Some(preview) if preview.photo => tile.overflow_hidden().child(
                img(preview.image)
                    .size(px(DOWNLOAD_TILE))
                    .rounded(px(DOWNLOAD_TILE_RADIUS))
                    .object_fit(ObjectFit::Cover),
            ),
            Some(preview) => tile.child(img(preview.image).size(px(DOWNLOAD_TILE))),
            None if let Some(icon) = self.fetched_file_icon(download) => {
                tile.child(img(icon).size(px(DOWNLOAD_TILE)))
            }
            None => tile
                .flex()
                .items_center()
                .justify_center()
                .bg(self.palette.plate(CARD_PLATE))
                .shadow(vec![BoxShadow {
                    color: self.palette.plate(DOWNLOAD_TILE_LINE),
                    offset: point(px(0.), px(0.)),
                    blur_radius: px(0.),
                    spread_radius: px(DOWNLOAD_TILE_LINE_WIDTH),
                    inset: true,
                }])
                .child(
                    svg()
                        .path(glyph)
                        .size(px(DOWNLOAD_GLYPH))
                        .text_color(self.palette.glyph(DOWNLOAD_GLYPH_INK)),
                ),
        };
        let (lit, on_plate) = (
            self.palette.hovered_plate(),
            self.palette.gray_on_plate(SECONDARY),
        );
        let ink = self.palette.text(UNSELECTED_TITLE);
        let line = div()
            .min_w_0()
            .h(px(DOWNLOAD_DETAIL_LINE))
            .flex()
            .items_center()
            .text_size(px(DOWNLOAD_DETAIL_SIZE))
            .text_color(self.palette.gray(SECONDARY))
            .group_hover(POINTED_ROW, move |style| style.text_color(on_plate))
            .child(div().truncate().child(status));
        let under = match progress {
            Some(done) => div()
                .mt(px(DOWNLOAD_BAR_ABOVE))
                .flex()
                .items_center()
                .gap(px(DOWNLOAD_BAR_GAP))
                .child(
                    div()
                        .flex_none()
                        .w(px(DOWNLOAD_BAR_WIDTH))
                        .h(px(DOWNLOAD_BAR_HEIGHT))
                        .rounded(px(DOWNLOAD_BAR_RADIUS))
                        .bg(self.palette.plate(self.palette.toned(SHOWN, LIGHT_SHOWN)))
                        .child(
                            div()
                                .h_full()
                                .w(relative(done))
                                .rounded(px(DOWNLOAD_BAR_RADIUS))
                                .bg(ink),
                        ),
                )
                .child(line),
            None => div().mt(px(DOWNLOAD_DETAIL_ABOVE)).flex().child(line),
        };
        let words = div()
            .flex_1()
            .min_w_0()
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(DOWNLOAD_NAME_LINE))
                    .flex()
                    .items_center()
                    .text_size(px(DOWNLOAD_NAME_SIZE))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(ink)
                    .child(div().truncate().child(name)),
            )
            .child(under);
        let buttons = self.download_buttons(id, state, held, filed, cx);
        let row = self
            .download_row(div().id(("download", id)), id, "row", lit, cx)
            .map(|plate| self.library_row(plate, Item::Download(index), 0, ARCHIVED_RADIUS))
            .group(POINTED_ROW)
            .block_mouse_except_scroll()
            .on_hover(cx.listener(move |shell, hovered: &bool, _, cx| {
                let pointed = match hovered {
                    true => Some(id),
                    false if shell.download_pointed == Some(id) => None,
                    false => return,
                };
                if shell.download_pointed != pointed {
                    shell.download_pointed = pointed;
                    cx.notify();
                }
            }))
            .size_full()
            .pl(px(DOWNLOAD_LEFT))
            .pr(px(DOWNLOAD_RIGHT))
            .flex()
            .items_center()
            .gap(px(DOWNLOAD_GAP))
            .rounded(px(ARCHIVED_RADIUS))
            .child(tile)
            .child(words)
            .when(!buttons.is_empty(), |row| {
                row.child(
                    div()
                        .flex_none()
                        .flex()
                        .gap(px(DOWNLOAD_BUTTON_GAP))
                        .children(buttons),
                )
            });
        div()
            .h(px(DOWNLOAD_PITCH))
            .pl(px(SEARCH_X))
            .pr(px(SEARCH_RIGHT))
            .child(row)
            .into_any_element()
    }

    fn end_button(&self, id: impl Into<gpui::ElementId>, label: &'static str) -> Stateful<Div> {
        div()
            .id(id)
            .when(self.a11y, |button| button.button_named(label))
            .flex_none()
            .h(px(DOWNLOAD_BUTTON))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(DOWNLOAD_BUTTON_RADIUS))
            .map(|button| {
                let [rest, hovered, pressed] = end_fills(&self.palette);
                button
                    .bg(rest)
                    .hover(move |style| style.bg(hovered))
                    .active(move |style| style.bg(pressed))
            })
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
    }

    fn end_word(&self, id: impl Into<gpui::ElementId>, label: &'static str) -> Stateful<Div> {
        self.end_button(id, label)
            .px(px(DOWNLOAD_BUTTON_PAD))
            .text_size(px(DOWNLOAD_BUTTON_TEXT))
            .font_weight(FontWeight::MEDIUM)
            .text_color(end_ink(&self.palette))
            .child(label)
    }

    fn download_buttons(
        &self,
        id: u64,
        state: DownloadState,
        held: bool,
        filed: bool,
        cx: &mut Context<Self>,
    ) -> Vec<Stateful<Div>> {
        let ink = end_ink(&self.palette);
        let button = |name: &'static str, label: &'static str| self.end_button((name, id), label);
        let glyph = |name, label, path: &'static str, size: f32| {
            button(name, label)
                .w(px(DOWNLOAD_BUTTON))
                .child(svg().path(path).size(px(size)).text_color(ink))
        };
        let word = |name: &'static str, label: &'static str| self.end_word((name, id), label);
        let act = |action| {
            cx.listener(move |shell: &mut Shell, _: &ClickEvent, _, cx| {
                cx.stop_propagation();
                shell.act_on_download(id, action, "row button", cx)
            })
        };
        let more = glyph(
            "download-more",
            "More",
            "icons/ellipsis.svg",
            DOWNLOAD_BUTTON_GLYPH,
        )
        .on_click(cx.listener(move |shell, event: &ClickEvent, _, cx| {
            cx.stop_propagation();
            shell.download_menu(id, event.position(), cx)
        }));
        let pointed = self.download_pointed == Some(id);
        match state {
            _ if held => vec![
                word("download-keep", "Keep").on_click(act(DownloadAction::Keep)),
                word("download-delete", "Delete").on_click(act(DownloadAction::Remove)),
            ],
            DownloadState::Running => vec![
                glyph(
                    "download-pause",
                    "Pause",
                    "icons/pause.svg",
                    DOWNLOAD_PAUSE_GLYPH,
                )
                .on_click(act(DownloadAction::Pause)),
            ],
            DownloadState::Paused => vec![
                glyph(
                    "download-resume",
                    "Resume",
                    "icons/play.svg",
                    DOWNLOAD_PAUSE_GLYPH,
                )
                .on_click(act(DownloadAction::Resume)),
            ],
            _ if !pointed => Vec::new(),
            _ if filed => vec![
                glyph(
                    "download-show",
                    SHOW,
                    "icons/folder.svg",
                    DOWNLOAD_BUTTON_GLYPH,
                )
                .on_click(act(DownloadAction::Show)),
                more,
            ],
            _ => vec![more],
        }
    }

    pub(super) fn download_row(
        &self,
        row: Stateful<Div>,
        id: u64,
        source: &'static str,
        lit: Hsla,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let Some(download) = self.downloads.iter().find(|each| each.id == id) else {
            return row;
        };
        let (state, held) = (download.state, download.held);
        let dragged = matches!(self.download_press, Some((pressed, _, true)) if pressed == id);
        row.hover(move |style| style.bg(lit))
            .when(!dragged, |row| {
                row.active(|style| style.bg(self.palette.plate(STATE_PRESSED)))
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |shell, event: &MouseDownEvent, _, cx| {
                    shell.download_press = Some((id, event.position, false));
                    cx.notify();
                }),
            )
            .on_click(cx.listener(move |shell, event: &ClickEvent, _, cx| {
                if shell
                    .download_press
                    .take()
                    .is_some_and(|(_, _, dragged)| dragged)
                {
                    return;
                }
                if held {
                    shell.download_menu(id, event.position(), cx);
                } else if state == DownloadState::Done {
                    shell.act_on_download(id, DownloadAction::Open, source, cx);
                    shell.hide_recent_downloads(cx);
                }
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |shell, event: &MouseDownEvent, _, cx| {
                    shell.download_menu(id, event.position, cx)
                }),
            )
    }

    fn download_menu(&mut self, id: u64, position: Point<Pixels>, cx: &mut Context<Self>) {
        let Some(download) = self.downloads.iter().find(|each| each.id == id) else {
            return;
        };
        let finished = self
            .downloads
            .iter()
            .any(|each| !matches!(each.state, DownloadState::Running | DownloadState::Paused));
        let items = download_menu_items(download, finished);
        let entries = items.iter().map(|(entry, _)| entry.clone()).collect();
        let in_reveal = self.library.is_none() && self.sidebar_hidden;
        self.context_menu_in(
            entries,
            position,
            in_reveal,
            Box::new(move |chosen, shell, cx| {
                let Some((_, Some(choice))) = chosen.and_then(|at| items.get(at)) else {
                    return;
                };
                match *choice {
                    DownloadChoice::Act(action) => {
                        shell.act_on_download(id, action, "download menu", cx)
                    }
                    DownloadChoice::CopyPath => shell.copy_download_path(id, cx),
                    DownloadChoice::Trash => shell.trash_download(id, cx),
                    DownloadChoice::Clear => {
                        log!("browser: command clear-downloads via download menu");
                        shell.browser.clear_downloads(shell.private_profile(), cx);
                    }
                }
            }),
            cx,
        );
    }

    fn act_on_download(
        &mut self,
        id: u64,
        action: DownloadAction,
        source: &str,
        cx: &mut Context<Self>,
    ) {
        log!("browser: download {id} {action:?} via {source}");
        self.browser.act_on_download(id, action, cx);
    }

    fn copy_download_path(&mut self, id: u64, cx: &mut Context<Self>) {
        if let Some(path) = (self.downloads.iter())
            .find(|each| each.id == id)
            .filter(|each| each.state == DownloadState::Done && !each.held && !each.path.is_empty())
            .map(|each| each.path.clone())
        {
            self.copy(&path, "Copied Path", cx);
        }
    }

    fn trash_download(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(path) = self
            .downloads
            .iter()
            .find(|each| each.id == id)
            .map(|d| d.path.clone())
        else {
            return;
        };
        log!("browser: download {id} Trash via download menu");
        if path.is_empty() || self.browser.trash(&path, cx) {
            self.act_on_download(id, DownloadAction::Remove, "download menu", cx);
        }
    }

    fn drag_download(&mut self, position: Point<Pixels>, cx: &mut Context<Self>) {
        let Some((id, press, false)) = self.download_press else {
            return;
        };
        let moved = position - press;
        if moved.x.abs().max(moved.y.abs()) < px(DRAG_START) {
            return;
        }
        let Some(download) = self.downloads.iter().find(|each| each.id == id) else {
            return;
        };
        if download.state != DownloadState::Done || download.held || download.path.is_empty() {
            return;
        }
        let path = download.path.clone();
        self.download_press = Some((id, press, true));
        if self.browser.drag_file(&path, cx) {
            log!("browser: download {id} drag");
            self.library_dragged = self.library.is_some();
            match self.library_dragged {
                true => self.set_library(false, cx),
                false => self.hide_recent_downloads(cx),
            }
        }
        cx.notify();
    }

    pub fn file_drag_ended(&mut self, taken: bool, cx: &mut Context<Self>) {
        log!(
            "browser: file drag ended {}",
            if taken { "taken" } else { "nowhere" }
        );
        if std::mem::take(&mut self.library_dragged) && !taken {
            self.set_library(true, cx);
        }
    }

    pub(super) fn download_press_listeners(
        &self,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let shell = cx.weak_entity();
        canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                let pressed = shell.clone();
                window.on_mouse_event(move |_: &MouseDownEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture {
                        pressed
                            .update(cx, |shell, _| shell.let_go_of_download())
                            .ok();
                    }
                });
                let moved = shell.clone();
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture && event.dragging() {
                        let position = event.position;
                        moved
                            .update(cx, |shell, cx| shell.drag_download(position, cx))
                            .ok();
                    }
                });
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                        shell.update(cx, |shell, _| shell.let_go_of_download()).ok();
                    }
                });
            },
        )
        .absolute()
        .size_0()
    }

    fn let_go_of_download(&mut self) {
        if matches!(self.download_press, Some((_, _, false))) {
            self.download_press = None;
        }
    }

    pub(super) fn library_lit(&self) -> bool {
        self.library_open
    }

    pub(super) fn library_button(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let progress = downloads_progress(&self.downloads);
        let command = Command::ViewLibrary;
        let plated = self.recent_downloads.plated();
        let lit = self.library_lit() && !plated;
        div()
            .id("library")
            .when(self.a11y, |button| {
                button.button_named(self.button_name(command).unwrap_or(""))
            })
            .absolute()
            .left(px(LIBRARY_BACK_INSET))
            .bottom(px((FOOTER_HEIGHT - FOOT_ROW) / 2.))
            .w(px(LIBRARY_BUTTON))
            .h(px(FOOT_ROW))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(NAV_RADIUS))
            .block_mouse_except_scroll()
            .map(|button| self.with_tip_frame(button, command, cx))
            .when(!plated, |button| {
                button
                    .hover(|style| style.bg(self.palette.plate(STATE_HOVERED)))
                    .active(|style| style.bg(self.palette.plate(STATE_PRESSED)))
            })
            .on_hover(cx.listener(move |shell, hovered: &bool, window, cx| {
                shell.hover_button(
                    command,
                    TipSide::Beside,
                    *hovered,
                    window.mouse_position(),
                    cx,
                );
                shell.hover_recent_downloads(false, *hovered, window, cx)
            }))
            .on_click(cx.listener(move |shell, _, _, cx| shell.run(command, "sidebar", cx)))
            .when(lit, |button| {
                button.child(
                    div()
                        .absolute()
                        .left(px((LIBRARY_BUTTON - FOOT_PLATE) / 2.))
                        .top(px((FOOT_ROW - FOOT_PLATE) / 2.))
                        .size(px(FOOT_PLATE))
                        .rounded(px(FOOT_PLATE_RADIUS))
                        .bg(self.palette.plate(match self.palette.tone {
                            Tone::Dark => LIBRARY_OPEN_PLATE,
                            Tone::Light => LIGHT_LIBRARY_OPEN_PLATE,
                        })),
                )
            })
            .child(
                svg()
                    .path("icons/library.svg")
                    .size(px(FOOT_GLYPH))
                    .text_color(self.palette.glyph(if lit || plated {
                        LIBRARY_OPEN_GLYPH
                    } else {
                        NAV
                    })),
            )
            .when_some(progress, |button, done| {
                button.child(
                    div()
                        .absolute()
                        .left(px((LIBRARY_BUTTON - BUTTON_PROGRESS_WIDTH) / 2.))
                        .bottom(px(BUTTON_PROGRESS_BOTTOM))
                        .w(px(BUTTON_PROGRESS_WIDTH))
                        .h(px(BUTTON_PROGRESS_HEIGHT))
                        .rounded(px(BUTTON_PROGRESS_HEIGHT / 2.))
                        .bg(self.palette.faint(match self.palette.tone {
                            _ if plated => BUTTON_PROGRESS_TRACK_PLATED,
                            Tone::Dark => BUTTON_PROGRESS_TRACK,
                            Tone::Light => LIGHT_BUTTON_PROGRESS_TRACK,
                        }))
                        .child(
                            div()
                                .h_full()
                                .w(relative(done))
                                .rounded(px(BUTTON_PROGRESS_HEIGHT / 2.))
                                .bg(self.palette.glyph(BUTTON_PROGRESS_FILL)),
                        ),
                )
            })
    }
}

fn downloads_progress(downloads: &[Download]) -> Option<f32> {
    let mut running = downloads
        .iter()
        .filter(|each| each.state == DownloadState::Running && !each.held && each.total > 0);
    let first = running.next()?;
    let running = std::iter::once(first).chain(running);
    let (received, total) = running.fold((0, 0), |(received, total), each| {
        (received + each.received.min(each.total), total + each.total)
    });
    Some(received as f32 / total as f32)
}

fn bar_drawn(downloads: &[Download]) -> Option<u32> {
    downloads_progress(downloads).map(|done| (done * BUTTON_PROGRESS_WIDTH * 4.).round() as u32)
}

#[derive(Clone, Copy)]
pub(super) struct CardTab {
    tab: u64,
    space: u64,
    depth: usize,
}

struct CardGhost {
    shell: WeakEntity<Shell>,
    dragged: CardTab,
}

impl Render for CardGhost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let shell = self.shell.upgrade();
        div().children(shell.map(|shell| shell.read(cx).card_ghost(self.dragged)))
    }
}

fn card_row(depth: usize, plate: impl IntoElement) -> AnyElement {
    row_box()
        .pl(px(PLATE_INSET + depth as f32 * FOLDER_INDENT))
        .child(plate)
        .into_any_element()
}

pub(super) type Places = Rc<RefCell<HashMap<(&'static str, u64), Bounds<Pixels>>>>;

fn card_x(index: usize) -> f32 {
    COLUMN_WIDTH + SPACES_LEFT + index as f32 * (CARD_WIDTH + CARD_GAP)
}

fn plus_x(cards: usize) -> f32 {
    card_x(cards.max(1) - 1) + CARD_WIDTH + PLUS_GAP
}

pub(super) fn spaces_content(cards: usize) -> f32 {
    plus_x(cards) + PLUS_SIZE + PLUS_AFTER
}

fn spaces_width(cards: usize, window: f32) -> f32 {
    spaces_content(cards)
        .min(window - SPACES_PAGE)
        .max(COLUMN_WIDTH)
}

fn past_end(out: f32, width: f32) -> f32 {
    width * (out - 1.).max(0.)
}

fn receded_opacity(out: f32) -> f32 {
    (1. - out / RECEDE_SPAN).clamp(0., 1.)
}

fn panel_at_rest(edge: f32, width: f32) -> bool {
    (1. - edge) * width < LIBRARY_REST_SLACK
}

pub(super) fn library_band(way: f32) -> f32 {
    super::band(way, LIBRARY_BAND, LIBRARY_BAND_STIFFNESS)
}

pub(super) const POINTED_ROW: &str = "library-row";

fn past_titled(
    stood: &[(String, SharedString)],
    past: &crate::agent_history::Past,
) -> SharedString {
    let stood = stood.iter().find(|(id, _)| *id == past.id);
    crate::agents::task::handed::titled(past.title.clone().into(), stood.map(|(_, title)| title))
}

fn text_line(text: SharedString, size: f32, height: f32, color: Hsla) -> gpui::Div {
    div()
        .h(px(height))
        .flex()
        .items_center()
        .text_size(px(size))
        .text_color(color)
        .child(div().truncate().child(text))
}

pub(crate) fn bytes(bytes: i64) -> String {
    let bytes = bytes.max(0) as f64;
    match bytes {
        b if b < 1e3 => format!("{b} bytes"),
        b if b < 1e6 => format!("{:.0} KB", b / 1e3),
        b if b < 1e9 => format!("{:.1} MB", b / 1e6),
        b => format!("{:.2} GB", b / 1e9),
    }
}

pub(super) fn of(received: i64, total: i64) -> String {
    match total > 0 {
        true => format!("{} of {}", bytes(received), bytes(total)),
        false => bytes(received),
    }
}

fn key_drop(cx: &App) -> Pixels {
    let system = cx.text_system();
    let baseline = |size: f32, weight: FontWeight| {
        let font = system.resolve_font(&gpui::Font {
            weight,
            ..gpui::font(crate::face::UI)
        });
        system.baseline_offset(font, px(size), px(crate::tokens::shell::permission::LINE))
    };
    baseline(text::BODY, FontWeight::MEDIUM) - baseline(text::SMALL, FontWeight::NORMAL)
}

#[cfg(test)]
mod agents_tests;
#[cfg(test)]
mod board_tests;
#[cfg(test)]
mod drag_tests;
#[cfg(test)]
mod history_tests;
#[cfg(test)]
mod peek_tests;
#[cfg(test)]
mod private_tests;
#[cfg(test)]
mod rename_tests;
#[cfg(test)]
mod task_tests;

#[cfg(test)]
mod tests {
    use super::contains_folded;
    use super::{
        ARCHIVE_LEAST, ARCHIVE_TOP, ARCHIVE_WIDTH, ARCHIVED_LEFT, ARCHIVED_PITCH, Archived,
        CARD_WIDTH, COLUMN_WIDTH, Captured, DOWNLOAD_BUTTON, DOWNLOAD_BUTTON_GAP, DOWNLOAD_PITCH,
        DOWNLOAD_RIGHT, Download, DownloadAction, DownloadChoice, DownloadState, FILTER_CHEVRON,
        FILTER_PAD_RIGHT, HEADING_BOTTOM, HEADING_HEIGHT, HEADING_TOP, HEADING_X, Item,
        LIBRARY_BAND, Line, MEDIA_GAP, Medium, PAGE_LEAST, SEARCH_HEIGHT, SEARCH_RIGHT, SEARCH_TOP,
        SECTION_HEIGHT, SECTION_X, SECTIONS_TOP, Space, bar_drawn, card_x, day_heading,
        download_menu_items, downloads_progress, end_fills, end_ink, history_list, library_band,
        list_width, media_tile, panel_at_rest, past_end, plus_x, receded_opacity, spaces_width,
    };
    use std::rc::Rc;

    use gpui::{
        InputEvent as _, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, TestAppContext,
        point, px,
    };

    use crate::shell::recorder::Recorder;
    use crate::shell::sidebar::window_buttons_at;
    use crate::shell::{Folders, Section, Shell, Split, rubber_band};

    fn space(pinned: &[u64], today: &[u64], folders: Folders, splits: Vec<Split>) -> Space {
        Space {
            id: 1,
            name: "Space 1".into(),
            color: None,
            theme: None,
            transparency: None,
            icon: Default::default(),
            profile: 0,
            agent: Default::default(),
            pinned: pinned.to_vec(),
            today: today.to_vec(),
            splits,
            folders,
            shown: 0,
            peeked: Vec::new(),
            live_rooms: Default::default(),
            placed: Vec::new(),
        }
    }

    const MEDIA_TILE: f32 = media_tile(ARCHIVE_WIDTH);

    #[gpui::test]
    fn the_list_gives_way_in_a_narrow_window_and_the_column_never(cx: &mut TestAppContext) {
        let reaches_least = COLUMN_WIDTH + ARCHIVE_LEAST + PAGE_LEAST;
        assert_eq!(list_width(reaches_least + 400.), ARCHIVE_WIDTH);
        assert_eq!(list_width(reaches_least + 20.), ARCHIVE_LEAST + 20.);
        assert_eq!(list_width(reaches_least), ARCHIVE_LEAST);
        assert_eq!(list_width(640.), ARCHIVE_LEAST);
        let host = Rc::new(Recorder::default());
        let browser = host.clone();
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
        for width in [
            640.,
            reaches_least,
            reaches_least + 20.,
            reaches_least + 400.,
        ] {
            let (library, list) = shell.update(cx, |shell, _| {
                shell.viewport = gpui::size(px(width), px(800.));
                (shell.section_width(Section::Archive), shell.list_width())
            });
            assert_eq!(
                library - list,
                COLUMN_WIDTH,
                "the column in a window {width} wide"
            );
            assert!(
                library >= COLUMN_WIDTH + ARCHIVE_LEAST,
                "a window {width} wide"
            );
        }
    }

    #[test]
    fn a_card_lists_the_rows_of_the_sidebar() {
        let folders = Folders {
            folders: [(10, ("Docs".into(), true))].into(),
            parents: [(2, 10)].into(),
            ..Default::default()
        };
        let split = Split {
            tabs: vec![5, 6],
            ..Split::default()
        };
        let card = space(&[1, 10, 2], &[4, 5, 6], folders, vec![split]);
        assert_eq!(
            card.card_lines(),
            [
                Line::Tab(1, 0),
                Line::Folder(10, 0),
                Line::Tab(2, 1),
                Line::Divider,
                Line::Tab(4, 0),
                Line::Tab(5, 0),
            ]
        );
        let one = space(&[1], &[], Folders::default(), Vec::new());
        assert_eq!(one.card_lines(), [Line::Tab(1, 0)]);
    }

    #[test]
    fn a_closed_folder_hides_its_tabs_but_the_one_shown() {
        let folders = Folders {
            folders: [(10, ("Docs".into(), false))].into(),
            parents: [(2, 10), (3, 10)].into(),
            ..Default::default()
        };
        let mut card = space(&[10, 2, 3], &[], folders, Vec::new());
        assert_eq!(card.card_lines(), [Line::Folder(10, 0)]);
        card.shown = 3;
        assert_eq!(card.card_lines(), [Line::Folder(10, 0), Line::Tab(3, 1)]);
    }

    #[test]
    fn the_tab_shown_in_nested_closed_folders_is_listed_under_the_outermost() {
        let folders = |inner_open| Folders {
            folders: [
                (10, ("Work".into(), false)),
                (11, ("Plans".into(), inner_open)),
            ]
            .into(),
            parents: [(11, 10), (3, 11)].into(),
            ..Default::default()
        };
        for inner_open in [false, true] {
            let mut card = space(&[10, 11, 3, 4], &[], folders(inner_open), Vec::new());
            card.shown = 3;
            assert_eq!(
                card.card_lines(),
                [Line::Folder(10, 0), Line::Tab(3, 1), Line::Tab(4, 0)],
                "Plans open: {inner_open}"
            );
            assert_eq!(
                card.dotted().collect::<Vec<_>>(),
                [(10, 3)],
                "Plans open: {inner_open}"
            );
            assert_eq!(card.depth(3), 2, "the drop's depth is where it is");
        }

        let mut card = space(&[10, 11, 3], &[], folders(false), Vec::new());
        card.folders.folders.insert(10, ("Work".into(), true));
        card.shown = 3;
        assert_eq!(
            card.card_lines(),
            [Line::Folder(10, 0), Line::Folder(11, 1), Line::Tab(3, 2)]
        );
        assert_eq!(card.dotted().count(), 0);
        card.shown = 0;
        assert_eq!(card.dotted().count(), 0);
    }

    #[gpui::test]
    fn a_right_click_on_a_card_shows_its_space_s_menu(cx: &mut TestAppContext) {
        let host = Rc::new(Recorder::default());
        let browser = host.clone();
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
        shell.update(cx, |shell, cx| {
            let space = |id: u64, color| {
                (
                    id,
                    format!("Space {id}").into(),
                    color,
                    1,
                    "".into(),
                    "".into(),
                    "".into(),
                )
            };
            shell.set_spaces(vec![space(1, None), space(2, Some(0x3d81f9))], cx);
            shell.set_space(1, cx);
            shell.section = Section::Spaces;
            shell.set_library(true, cx);
            shell.library_motion = None;
            shell.sidebar_fade = None;
        });
        cx.run_until_parked();
        host.take();
        let height = cx.update(|window, _| f32::from(window.viewport_size().height));
        let card = point(px(card_x(1) + CARD_WIDTH / 2.), px(height / 2.));
        cx.simulate_mouse_down(card, MouseButton::Right, Modifiers::none());
        cx.simulate_mouse_up(card, MouseButton::Right, Modifiers::none());
        cx.run_until_parked();
        let titles = host.menus.borrow().last().cloned().unwrap_or_default();
        assert!(
            titles.iter().any(|(title, _)| title == "Rename Space…"),
            "no Space menu"
        );
        assert!(
            host.shown.borrow().is_empty(),
            "the right-click showed the Space"
        );
        assert!(
            shell.read_with(cx, |shell, _| shell.library_open),
            "the Library closed"
        );
        cx.update(|_, cx| host.choose("Remove Theme Color", cx));
        assert_eq!(host.take(), ["space theme 2 none", "space color 2 none"]);
    }

    #[gpui::test]
    fn an_empty_section_s_line_wraps_inside_its_list(cx: &mut TestAppContext) {
        let host = Rc::new(Recorder::default());
        let browser = host.clone();
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
        for section in [Section::Media, Section::Downloads, Section::Archive] {
            shell.update(cx, |shell, cx| {
                if shell.library_open {
                    shell.show_section(section, cx);
                } else {
                    shell.section = section;
                    shell.set_library(true, cx);
                }
                shell.library_motion = None;
                shell.sidebar_fade = None;
                cx.notify();
            });
            cx.run_until_parked();
            let drawn = shell.read_with(cx, |shell, _| shell.empty_drawn.borrow().clone());
            let words: Vec<&str> = drawn.split(' ').collect();
            let (x, width): (f32, f32) = (words[2].parse().unwrap(), words[3].parse().unwrap());
            assert_eq!(words[0], section.name(), "{drawn}");
            assert!(x >= COLUMN_WIDTH + HEADING_X, "{drawn}");
            assert!(
                x + width <= COLUMN_WIDTH + ARCHIVE_WIDTH - HEADING_X,
                "{drawn}"
            );
        }
    }

    #[gpui::test]
    fn a_right_click_on_archived_tabs_offers_clear_archive(cx: &mut TestAppContext) {
        let host = Rc::new(Recorder::default());
        let browser = host.clone();
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
        shell.update(cx, |shell, cx| {
            shell.set_library(true, cx);
            shell.library_motion = None;
            shell.sidebar_fade = None;
        });
        cx.run_until_parked();
        let section = shell.read_with(cx, |shell, _| {
            shell.buttons_drawn.borrow()["archive"].center()
        });
        assert_eq!(section.x, px(COLUMN_WIDTH / 2.));
        let menu = |cx: &mut gpui::VisualTestContext| {
            cx.simulate_mouse_down(section, MouseButton::Right, Modifiers::none());
            cx.simulate_mouse_up(section, MouseButton::Right, Modifiers::none());
            cx.run_until_parked();
            host.menus.borrow().last().cloned().unwrap_or_default()
        };
        assert_eq!(menu(cx)[0], ("Clear Archive".into(), false));
        let tab = Archived {
            id: 7,
            url: "https://example.org/".into(),
            title: "".into(),
            archived: 0.,
            little: false,
            space: 0,
        };
        shell.update(cx, |shell, cx| shell.set_archive(vec![tab], cx));
        assert_eq!(menu(cx)[0], ("Clear Archive".into(), true));
        assert!(
            shell.read_with(cx, |shell, _| shell.library_open),
            "the Library closed"
        );
    }

    #[gpui::test]
    fn the_librarys_menus_take_the_windows_tone(cx: &mut TestAppContext) {
        let host = Rc::new(Recorder::default());
        let browser = host.clone();
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
        shell.update(cx, |shell, cx| {
            shell.set_library(true, cx);
            shell.library_motion = None;
            shell.sidebar_fade = None;
        });
        cx.run_until_parked();
        let section = shell.read_with(cx, |shell, _| {
            shell.buttons_drawn.borrow()["archive"].center()
        });
        for tone in [crate::palette::Tone::Light, crate::palette::Tone::Dark] {
            shell.update(cx, |shell, cx| {
                shell.force_tone(Some(tone));
                cx.notify();
            });
            cx.run_until_parked();
            cx.simulate_mouse_down(section, MouseButton::Right, Modifiers::none());
            cx.simulate_mouse_up(section, MouseButton::Right, Modifiers::none());
            cx.run_until_parked();
            shell.update(cx, |shell, cx| {
                shell.capture_menu("/tmp/capture.png".into(), section, cx);
                shell.board_menu("board".into(), section, cx);
            });
            let looks = host.menu_looks.take();
            assert_eq!(
                looks.iter().map(|look| look.light).collect::<Vec<_>>(),
                [tone == crate::palette::Tone::Light; 3],
                "{tone:?}"
            );
        }
    }

    #[gpui::test]
    fn the_sections_are_rows_in_the_drawn_order(cx: &mut TestAppContext) {
        let host = Rc::new(Recorder::default());
        let browser = host.clone();
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
        shell.update(cx, |shell, cx| {
            shell.set_library(true, cx);
            shell.library_motion = None;
            shell.sidebar_fade = None;
        });
        cx.run_until_parked();
        let (shown, drawn) = shell.read_with(cx, |shell, _| {
            let shown = shell.shown_sections();
            let drawn = shell.buttons_drawn.borrow();
            let rows: Vec<_> = (shown.iter())
                .map(|section| drawn[section.name()])
                .collect();
            (shown, rows)
        });
        let order: Vec<_> = (Section::ORDER.into_iter())
            .filter(|section| shown.contains(section))
            .collect();
        assert_eq!(shown, order, "the column's order isn't the drawn one");
        assert_eq!(shown[0], Section::Downloads, "Downloads isn't first");
        assert_eq!(drawn[0].origin.y, px(SECTIONS_TOP), "{shown:?} {drawn:?}");
        for (row, next) in drawn.iter().zip(&drawn[1..]) {
            assert_eq!(row.size.height, px(SECTION_HEIGHT), "{drawn:?}");
            assert_eq!(
                row.size.width,
                px(COLUMN_WIDTH - 2. * SECTION_X),
                "{drawn:?}"
            );
            assert_eq!(row.origin.x, px(SECTION_X), "{drawn:?}");
            assert_eq!(next.origin.y, row.origin.y + row.size.height, "{drawn:?}");
        }
    }

    #[test]
    fn a_day_before_yesterday_is_headed_by_its_date() {
        let day = |m, d| chrono::NaiveDate::from_ymd_opt(2026, m, d).unwrap();
        assert_eq!(day_heading(day(11, 22)), "Sunday 22 November");
        assert_eq!(day_heading(day(3, 1)), "Sunday 1 March");
    }

    #[gpui::test]
    fn the_downloads_row_counts_what_runs(cx: &mut TestAppContext) {
        let host = Rc::new(Recorder::default());
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(host, cx));
        let count = |downloads: Vec<Download>, cx: &mut gpui::VisualTestContext| {
            shell.update(cx, |shell, cx| {
                shell.set_downloads(downloads, cx);
                shell.downloads_running()
            })
        };
        let some = |state, held, id| Download {
            id,
            ..download(state, held)
        };
        use DownloadState::{Done, Paused, Running};
        assert_eq!(count(Vec::new(), cx), 0);
        assert_eq!(
            count(
                vec![
                    some(Running, false, 1),
                    some(Running, false, 2),
                    some(Running, true, 3),
                    some(Paused, false, 4),
                    some(Done, false, 5),
                ],
                cx
            ),
            2
        );
    }

    #[gpui::test]
    fn the_archive_filters_to_little_ilos_tabs(cx: &mut TestAppContext) {
        let host = Rc::new(Recorder::default());
        let browser = host.clone();
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
        let tab = |id, little| Archived {
            id,
            url: format!("https://{id}.example/").into(),
            title: "".into(),
            archived: 0.,
            little,
            space: 0,
        };
        shell.update(cx, |shell, cx| {
            shell.section = Section::Archive;
            shell.set_library(true, cx);
            shell.library_motion = None;
            shell.sidebar_fade = None;
            shell.set_archive(vec![tab(1, false), tab(2, false)], cx);
        });
        cx.run_until_parked();
        let filter = point(
            px(COLUMN_WIDTH + ARCHIVE_WIDTH
                - SEARCH_RIGHT
                - FILTER_PAD_RIGHT
                - FILTER_CHEVRON / 2.),
            px(SEARCH_TOP + SEARCH_HEIGHT / 2.),
        );
        let click = |cx: &mut gpui::VisualTestContext| {
            cx.simulate_click(filter, Modifiers::none());
            cx.run_until_parked();
        };
        let tabs = |cx: &mut gpui::VisualTestContext| {
            shell.read_with(cx, |shell, _| {
                let items = &shell.library.as_ref().unwrap().items;
                let ids = items.iter().filter_map(|item| match item {
                    Item::Tab(index) => Some(shell.archive[*index].id),
                    _ => None,
                });
                ids.collect::<Vec<_>>()
            })
        };
        click(cx);
        assert!(
            host.menus.borrow().is_empty(),
            "a menu with nothing to filter"
        );

        shell.update(cx, |shell, cx| {
            shell.set_archive(vec![tab(1, false), tab(2, true), tab(3, false)], cx)
        });
        cx.run_until_parked();
        click(cx);
        let menu = host.menus.borrow().last().cloned().unwrap_or_default();
        assert_eq!(
            menu,
            [
                ("All".into(), true),
                ("".into(), false),
                ("Closed Tabs".into(), true),
                ("Little Window".into(), true),
                ("".into(), false),
                ("Visited".into(), true)
            ]
        );
        assert_eq!(
            host.entries
                .borrow()
                .iter()
                .map(|e| e.checked)
                .collect::<Vec<_>>(),
            [true, false, false, false, false, false]
        );
        cx.update(|_, cx| host.choose("Little Window", cx));
        cx.run_until_parked();
        assert_eq!(tabs(cx), [2]);

        click(cx);
        assert_eq!(
            host.entries
                .borrow()
                .iter()
                .map(|e| e.checked)
                .collect::<Vec<_>>(),
            [false, false, false, true, false, false]
        );
        cx.update(|_, cx| host.choose("All", cx));
        cx.run_until_parked();
        assert_eq!(tabs(cx), [1, 2, 3]);
    }

    #[gpui::test]
    fn media_tiles_captures_and_downloaded_pictures(cx: &mut TestAppContext) {
        let host = Rc::new(Recorder::default());
        let browser = host.clone();
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
        let file = |id, name: &str, state, started| Download {
            id,
            name: name.to_string().into(),
            path: format!("/tmp/{name}").into(),
            state,
            started,
            ..download(DownloadState::Done, false)
        };
        let downloads = vec![
            file(1, "report.pdf", DownloadState::Done, 9.),
            file(2, "my photo.jpg", DownloadState::Done, 8.),
            file(3, "clip.mp4", DownloadState::Done, 6.),
            file(4, "coming.png", DownloadState::Running, 5.),
        ];
        let capture = |name: &str, saved| Captured {
            path: format!("/media/{name}").into(),
            name: name.to_string().into(),
            saved,
        };
        shell.update(cx, |shell, cx| {
            shell.set_downloads(downloads, cx);
            shell.section = Section::Media;
            shell.set_library(true, cx);
            shell.library_motion = None;
            shell.sidebar_fade = None;
        });
        assert!(host.take().contains(&"list captures".to_string()));
        let captures = vec![
            capture("Capture 1.png", 7.),
            capture("Capture 2.png", 3.),
            capture("Old.png", -1.),
        ];
        shell.update(cx, |shell, cx| shell.set_captures(captures, cx));
        let items = shell.read_with(cx, |shell, _| shell.library.as_ref().unwrap().items.clone());
        let (download, capture) = (Medium::Download, Medium::Capture);
        assert!(
            items
                == [
                    Item::Heading("Today"),
                    Item::Media([Some(download(1)), Some(capture(0)), Some(download(2))]),
                    Item::Media([Some(capture(1)), None, None]),
                    Item::Day(history_list::day(-1.).unwrap()),
                    Item::Media([Some(capture(2)), None, None]),
                ]
        );
        cx.run_until_parked();
        host.take();
        let top = ARCHIVE_TOP + HEADING_TOP + HEADING_HEIGHT + HEADING_BOTTOM;
        let left = COLUMN_WIDTH + ARCHIVED_LEFT;
        let first = point(px(left + MEDIA_TILE / 2.), px(top + MEDIA_TILE / 2.));
        cx.simulate_click(first, Modifiers::none());
        cx.run_until_parked();
        let opened = host.take();
        assert!(
            opened
                .iter()
                .any(|call| call.starts_with("open file:///tmp/my%20photo.jpg "))
        );
        assert!(
            !shell.read_with(cx, |shell, _| shell.library_open),
            "the Library stayed open"
        );
    }

    #[gpui::test]
    fn a_download_s_row_dragged_before_the_next_frame_drags_its_file(cx: &mut TestAppContext) {
        let host = Rc::new(Recorder::default());
        let browser = host.clone();
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
        shell.update(cx, |shell, cx| {
            shell.set_downloads(vec![download(DownloadState::Done, false)], cx);
            shell.section = Section::Downloads;
            shell.set_library(true, cx);
            shell.library_motion = None;
            shell.sidebar_fade = None;
        });
        cx.run_until_parked();
        host.take();
        let top = ARCHIVE_TOP + HEADING_TOP + HEADING_HEIGHT + HEADING_BOTTOM;
        let row = point(
            px(COLUMN_WIDTH + ARCHIVED_LEFT + 60.),
            px(top + ARCHIVED_PITCH / 2.),
        );
        cx.update(|window, cx| {
            let press = MouseDownEvent {
                button: MouseButton::Left,
                position: row,
                click_count: 1,
                ..Default::default()
            };
            window.dispatch_event(press.to_platform_input(), cx);
            let moved = MouseMoveEvent {
                position: row + point(px(0.), px(29.)),
                pressed_button: Some(MouseButton::Left),
                ..Default::default()
            };
            window.dispatch_event(moved.to_platform_input(), cx);
        });
        cx.run_until_parked();
        let calls = host.take();
        assert!(
            calls.contains(&"drag file /Users/someone/Downloads/report.pdf".to_string()),
            "no drag of the file: {calls:?}"
        );
        assert!(
            !shell.read_with(cx, |shell, _| shell.library_open),
            "the Library stayed open"
        );
    }

    #[gpui::test]
    fn a_video_plays_in_its_tile_while_media_shows_it(cx: &mut TestAppContext) {
        let host = Rc::new(Recorder::default());
        let browser = host.clone();
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
        let clip = Download {
            id: 3,
            name: "clip.mp4".into(),
            path: "/tmp/clip.mp4".into(),
            started: 1.,
            ..download(DownloadState::Done, false)
        };
        shell.update(cx, |shell, cx| {
            shell.set_downloads(vec![clip], cx);
            shell.section = Section::Media;
            shell.set_library(true, cx);
            shell.library_motion = None;
            shell.sidebar_fade = None;
        });
        cx.run_until_parked();
        let opened = host.take();
        assert!(
            opened.iter().any(|call| call.starts_with("open video 3 ")),
            "{opened:?}"
        );
        let shown = |cx: &mut gpui::VisualTestContext| {
            let video = |shell: &Shell| shell.media_videos.get(&3).map(|each| each.frame.is_some());
            shell.read_with(cx, |shell, _| video(shell))
        };
        assert_eq!(
            shown(cx),
            Some(true),
            "the tile didn't show the video's frame"
        );
        shell.update(cx, |shell, cx| {
            shell.close_library_now();
            cx.notify();
        });
        cx.run_until_parked();
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        assert!(
            host.take().contains(&"close video 3".to_string()),
            "the video played on"
        );
        assert_eq!(shown(cx), None);
    }

    #[gpui::test]
    fn a_right_click_deletes_a_capture_from_media(cx: &mut TestAppContext) {
        let host = Rc::new(Recorder::default());
        let browser = host.clone();
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
        let photo = Download {
            id: 2,
            name: "photo.jpg".into(),
            path: "/tmp/photo.jpg".into(),
            started: 1.,
            ..download(DownloadState::Done, false)
        };
        let (path, name) = ("/media/Capture.png".into(), "Capture.png".into());
        let capture = Captured {
            path,
            name,
            saved: 2.,
        };
        shell.update(cx, |shell, cx| {
            shell.set_downloads(vec![photo], cx);
            shell.set_captures(vec![capture], cx);
            shell.section = Section::Media;
            shell.set_library(true, cx);
            shell.library_motion = None;
            shell.sidebar_fade = None;
        });
        cx.run_until_parked();
        let top = ARCHIVE_TOP + HEADING_TOP + HEADING_HEIGHT + HEADING_BOTTOM + MEDIA_TILE / 2.;
        let left = COLUMN_WIDTH + ARCHIVED_LEFT + MEDIA_TILE / 2.;
        let menu = |x: f32, cx: &mut gpui::VisualTestContext| {
            let at = point(px(x), px(top));
            cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
            cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
            cx.run_until_parked();
            host.menus.borrow().last().cloned().unwrap_or_default()
        };
        let titles = |menu: Vec<(gpui::SharedString, bool)>| {
            menu.into_iter()
                .map(|(title, _)| title.to_string())
                .collect::<Vec<_>>()
        };
        assert!(titles(menu(left + MEDIA_TILE + MEDIA_GAP, cx)).contains(&"Move to Trash".into()));
        cx.update(|_, cx| host.dismiss(cx));
        assert_eq!(titles(menu(left, cx)), ["Open", "", "Delete"]);
        host.take();
        cx.update(|_, cx| host.choose("Delete", cx));
        cx.run_until_parked();
        assert_eq!(host.take(), ["trash /media/Capture.png", "list captures"]);
        let items = shell.read_with(cx, |shell, _| shell.library.as_ref().unwrap().items.clone());
        let left = Item::Media([Some(Medium::Download(0)), None, None]);
        assert!(items == [Item::Heading("Today"), left]);
    }

    #[test]
    fn past_its_end_the_library_gives_and_pulls_back() {
        for way in [20., 100., 300., 600., 2000.] {
            let (library, page) = (library_band(way), rubber_band(way, 0., 0.));
            let gives = if way <= 300. {
                library > 0.9 * page
            } else {
                library < 0.8 * page
            };
            assert!(gives, "{library} past the Library, {page} past a page");
        }
        assert!(library_band(600.) < library_band(2000.) && library_band(2000.) < LIBRARY_BAND);
    }

    fn sheet_left(out: f32, width: f32) -> f32 {
        (out.min(1.) - 1.) * width + past_end(out, width)
    }

    #[test]
    fn every_section_comes_in_as_one_sheet_with_the_card() {
        for (card, plus) in [(309.5, 88.), (365., 195.), (442., 341.)] {
            let left = sheet_left((card - 228.) / 252., 480.) + 413.;
            assert!((left - plus).abs() < 1.5, "the + at {left}, not {plus}");
        }
        for (card, sheet) in [(413., -8.), (376., -90.), (340.5, -169.), (305.5, -246.)] {
            let left = sheet_left((card - 228.) / 189., 417.);
            assert!(
                (left - sheet).abs() < 1.5,
                "the sheet at {left}, not {sheet}"
            );
        }
        let sidebars = [
            (0.107, 0.78),
            (0.202, 0.6),
            (0.28, 0.45),
            (0.331, 0.34),
            (0.138, 0.71),
        ];
        for (out, sidebar) in sidebars {
            let faded = receded_opacity(out);
            assert!(
                (faded - sidebar).abs() < 0.05,
                "the sidebar at {faded} at {out}"
            );
        }
    }

    #[test]
    fn the_spaces_section_grows_with_its_spaces() {
        const WIDER: f32 = COLUMN_WIDTH - 112.;
        assert_eq!(spaces_width(1, 1800.), 480. + WIDER);
        assert_eq!(spaces_width(3, 1800.), 1008. + WIDER);
        assert_eq!(
            [card_x(0), card_x(1), card_x(2)],
            [140. + WIDER, 404. + WIDER, 668. + WIDER]
        );
        assert_eq!(plus_x(3), 941. + WIDER);
        assert_eq!(spaces_width(0, 1800.), 480. + WIDER);
        assert_eq!(spaces_width(8, 1100.), 1044.);
        assert_eq!(spaces_width(8, 500.), 444.);
        assert_eq!(spaces_width(10, 1800.), 1744.);
        assert_eq!(spaces_width(3, 1200.), 1008. + WIDER);
        assert_eq!(spaces_width(3, 700.), 644.);
        assert_eq!(spaces_width(1, 500.), 444.);
        assert_eq!(spaces_width(3, 100.), COLUMN_WIDTH);
    }

    #[test]
    fn the_spaces_section_comes_in_with_the_card() {
        let cards = [
            (565., -216.),
            (630., -125.5),
            (734.5, 21.),
            (905., 260.),
            (947.5, 320.),
        ];
        const WIDER: f32 = COLUMN_WIDTH - 112.;
        for (page, red) in cards {
            let out = (page - 288.) / 720.;
            let left = sheet_left(out, 1008. + WIDER) + card_x(1);
            let red = red + out * WIDER;
            assert!((left - red).abs() < 2., "the card at {left}, not {red}");
        }
        let sidebars = [
            (0.17, 0.66),
            (0.32, 0.36),
            (0.43, 0.05),
            (0.16, 0.68),
            (0.38, 0.22),
        ];
        for (out, sidebar) in sidebars {
            let faded = receded_opacity(out);
            assert!(
                (faded - sidebar).abs() < 0.06,
                "the sidebar at {faded} at {out}"
            );
        }
        assert_eq!(receded_opacity(0.48), 0.);
        let past = past_end(1. + 72. / 720., 1008.);
        assert!((past / 72. - 1.4).abs() < 0.001, "{past} past its end");
    }

    fn buttons(open: bool, out: f32, docked: bool) -> (bool, bool, bool) {
        let at_rest = panel_at_rest(out.min(1.), 417.);
        let drawn = window_buttons_at(open, true, at_rest, docked);
        (drawn.window, drawn.library, drawn.sidebar)
    }

    #[test]
    fn the_windows_buttons_slide_in_with_the_library_and_take_over_at_rest() {
        let mut real = false;
        for step in 0..=1200 {
            let out = step as f32 / 1000.;
            let (window, panel, sidebar) = buttons(true, out, true);
            assert!(!(window && (panel || sidebar)), "drawn twice at {out}");
            assert!(window || panel, "missing at {out}");
            assert!(!real || window, "the window's own went again at {out}");
            if window && !real {
                let offset = (1. - out.min(1.)) * 417.;
                assert!(offset < 0.25, "swapped {offset} pt from the copy's place");
            }
            real |= window;
        }
        assert!(real);
    }

    #[test]
    fn the_windows_buttons_leave_with_the_library() {
        for docked in [true, false] {
            let mut gone = false;
            for step in (0..=1200).rev() {
                let out = step as f32 / 1000.;
                let (window, panel, sidebar) = buttons(false, out, docked);
                assert!(!(window && (panel || sidebar)), "drawn twice at {out}");
                assert!(window || panel, "missing at {out}");
                assert!(!(gone && window), "the window's own came back at {out}");
                gone |= !window;
            }
            assert!(gone);
        }
    }

    #[test]
    fn a_swipe_let_go_short_keeps_the_windows_own_buttons_away() {
        for step in 0..=500 {
            let (window, panel, sidebar) = buttons(false, step as f32 / 1000., true);
            assert!(!window && panel && sidebar, "at {step}");
        }
    }

    #[test]
    fn the_windows_buttons_at_rest() {
        let rest = |open, docked| window_buttons_at(open, false, true, docked);
        assert!(rest(true, false).window && !rest(true, false).library);
        assert!(rest(false, true).window && !rest(false, true).library);
        let none = rest(false, false);
        assert!(!none.window && !none.library && !none.sidebar);
        assert!(panel_at_rest(1., 417.) && !panel_at_rest(0.99, 417.));
    }

    #[gpui::test]
    fn downloads_list_what_still_comes_under_now(cx: &mut TestAppContext) {
        use DownloadState::{Done, Paused, Running};
        let host = Rc::new(Recorder::default());
        host.day_starts.set([200., 100., 0., 0.]);
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(host, cx));
        let some = |id, state, held, started| Download {
            id,
            started,
            ..download(state, held)
        };
        shell.update(cx, |shell, cx| {
            shell.section = Section::Downloads;
            shell.set_library(true, cx);
            shell.library_motion = None;
            shell.sidebar_fade = None;
            let downloads = vec![
                some(1, Done, false, 300.),
                some(2, Done, true, 250.),
                some(3, Running, false, 150.),
                some(4, Done, false, 150.),
                some(5, Paused, false, 50.),
            ];
            shell.set_downloads(downloads, cx);
        });
        cx.run_until_parked();
        let lines = shell.read_with(cx, |shell, _| {
            let items = &shell.library.as_ref().unwrap().items;
            (items.iter())
                .map(|item| match item {
                    Item::Heading(heading) => heading.to_string(),
                    Item::Download(index) => shell.downloads[*index].id.to_string(),
                    _ => "?".into(),
                })
                .collect::<Vec<_>>()
        });
        assert_eq!(
            lines,
            ["Now", "2", "3", "5", "Today", "1", "Yesterday", "4"]
        );
    }

    #[gpui::test]
    fn a_download_s_buttons_do_what_its_menu_does(cx: &mut TestAppContext) {
        use DownloadState::{Done, Running};
        let host = Rc::new(Recorder::default());
        let browser = host.clone();
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
        let some = |id, state, held| Download {
            id,
            ..download(state, held)
        };
        shell.update(cx, |shell, cx| {
            shell.section = Section::Downloads;
            shell.set_library(true, cx);
            shell.library_motion = None;
            shell.sidebar_fade = None;
            let downloads = vec![
                Download {
                    total: 100,
                    received: 40,
                    ..some(1, Running, false)
                },
                some(2, Done, true),
                some(3, Done, false),
            ];
            shell.set_downloads(downloads, cx);
        });
        cx.run_until_parked();
        let heading = HEADING_TOP + HEADING_HEIGHT + HEADING_BOTTOM;
        let at = |headings: f32, row: f32, from_end: f32| {
            point(
                px(COLUMN_WIDTH + ARCHIVE_WIDTH - SEARCH_RIGHT - DOWNLOAD_RIGHT - from_end),
                px(ARCHIVE_TOP + heading * headings + DOWNLOAD_PITCH * (row + 0.5)),
            )
        };
        let click = |point, cx: &mut gpui::VisualTestContext| {
            cx.simulate_click(point, Modifiers::none());
            cx.run_until_parked();
        };
        let end = DOWNLOAD_BUTTON / 2.;
        let folder = DOWNLOAD_BUTTON + DOWNLOAD_BUTTON_GAP + end;
        host.take();
        click(at(1., 0., end), cx);
        assert_eq!(host.take(), ["act on download 1 Pause"]);
        click(at(1., 1., 4.), cx);
        assert_eq!(host.take(), ["act on download 2 Remove"]);
        click(at(2., 2., folder), cx);
        assert_eq!(host.take(), ["act on download 3 Open"]);
        cx.simulate_mouse_move(at(2., 2., 200.), None, Modifiers::none());
        cx.run_until_parked();
        click(at(2., 2., folder), cx);
        assert_eq!(host.take(), ["act on download 3 Show"]);
        assert!(host.menus.borrow().is_empty());
        click(at(2., 2., end), cx);
        assert!(host.take().is_empty(), "More acted on the file");
        let menu = host.menus.borrow().last().cloned().unwrap_or_default();
        assert_eq!(
            menu.first().map(|(title, _)| title.to_string()),
            Some("Open".into())
        );
    }

    fn download(state: DownloadState, held: bool) -> Download {
        Download {
            id: 1,
            name: "report.pdf".into(),
            url: "https://example.com/report.pdf".into(),
            path: "/Users/someone/Downloads/report.pdf".into(),
            received: 0,
            total: 0,
            state,
            open_when_done: false,
            held,
            started: 0.,
            profile: 0,
            private: false,
        }
    }

    #[test]
    fn only_a_finished_file_goes_to_the_trash() {
        use DownloadState::{Cancelled, Done, Failed, Paused, Running};
        let done = download_menu_items(&download(Done, false), true);
        let titles: Vec<_> = done.iter().map(|(entry, _)| entry.title.as_ref()).collect();
        assert_eq!(
            titles,
            [
                "Open",
                "Show in Finder",
                "Copy Path",
                "Move to Trash",
                "",
                "Remove from List",
                "Clear List"
            ]
        );
        assert_eq!(done[3].1, Some(DownloadChoice::Trash));
        assert_eq!(done[5].1, Some(DownloadChoice::Act(DownloadAction::Remove)));
        let trashes = |state, held| {
            download_menu_items(&download(state, held), true)
                .iter()
                .any(|(_, choice)| *choice == Some(DownloadChoice::Trash))
        };
        for state in [Running, Paused, Cancelled, Failed] {
            assert!(!trashes(state, false));
            assert!(!trashes(state, true));
        }
        assert!(!trashes(Done, true));
    }

    #[test]
    fn only_a_finished_file_with_a_path_offers_its_path() {
        use DownloadState::{Cancelled, Done, Failed, Paused, Running};
        let offers = |download: Download| {
            download_menu_items(&download, true)
                .iter()
                .any(|(_, choice)| *choice == Some(DownloadChoice::CopyPath))
        };
        assert!(offers(download(Done, false)));
        for state in [Running, Paused, Cancelled, Failed, Done] {
            assert!(!offers(download(state, true)));
        }
        for state in [Running, Paused, Cancelled, Failed] {
            assert!(!offers(download(state, false)));
        }
        let pathless = Download {
            path: "".into(),
            ..download(Done, false)
        };
        assert!(!offers(pathless));
    }

    #[gpui::test]
    fn copy_path_copies_the_file_s_path_and_says_so(cx: &mut TestAppContext) {
        let host = Rc::new(Recorder::default());
        let browser = host.clone();
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
        let path = "/Users/someone/Downloads/Café report (最終).pdf";
        let file = Download {
            path: path.into(),
            ..download(DownloadState::Done, false)
        };
        let open_menu = |file: &Download, cx: &mut gpui::VisualTestContext| {
            shell.update(cx, |shell, cx| {
                shell.set_downloads(vec![file.clone()], cx);
                shell.download_menu(1, point(px(100.), px(100.)), cx);
            });
            cx.run_until_parked();
            host.toasts.take();
        };
        open_menu(&file, cx);
        cx.update(|_, cx| host.choose("Copy Path", cx));
        cx.run_until_parked();
        assert_eq!(host.copied.take(), [path]);
        assert_eq!(host.toasts.take(), ["Copied Path"]);

        for changed in [
            Download {
                path: "".into(),
                ..file.clone()
            },
            Download {
                held: true,
                ..file.clone()
            },
            Download {
                state: DownloadState::Failed,
                ..file.clone()
            },
        ] {
            open_menu(&file, cx);
            shell.update(cx, |shell, cx| shell.set_downloads(vec![changed], cx));
            cx.update(|_, cx| host.choose("Copy Path", cx));
            cx.run_until_parked();
            assert!(host.copied.take().is_empty());
            assert!(host.toasts.take().is_empty());
        }
    }

    #[test]
    fn a_held_file_s_delete_is_red_only_in_its_menu() {
        use crate::palette::{Palette, Tone, contrast, over, set_transparency};
        use crate::tokens::menu::{DARK_DESTRUCTIVE, LIGHT_DESTRUCTIVE};
        use crate::transparency::Transparency;
        let menu = download_menu_items(&download(DownloadState::Done, true), true);
        let delete = menu
            .iter()
            .find(|(entry, _)| entry.title.as_ref() == "Delete");
        assert!(delete.is_some_and(|(entry, _)| entry.destructive));
        for level in Transparency::ALL {
            set_transparency(level);
            for tone in [Tone::Dark, Tone::Light] {
                let palette = Palette::of(None, tone);
                let window = palette.window();
                let red = gpui::Rgba::from(
                    palette.toned(gpui::rgba(DARK_DESTRUCTIVE), gpui::rgba(LIGHT_DESTRUCTIVE)),
                );
                let ink = gpui::Rgba::from(end_ink(&palette));
                for (state, fill) in ["at rest", "under the pointer", "pressed"]
                    .into_iter()
                    .zip(end_fills(&palette))
                {
                    let fill = gpui::Rgba::from(fill);
                    let worst = |word: gpui::Rgba| {
                        (window.iter())
                            .map(|&at| over(at, fill, fill.a))
                            .map(|under| contrast(over(under, word, word.a), under))
                            .fold(f32::MAX, f32::min)
                    };
                    let (ink, red) = (worst(ink), worst(red));
                    assert!(
                        red < 4.5 && ink > red,
                        "{level:?}, {tone:?}, {state}: Delete's ink reads {ink:.2}:1 on its \
                         button and the menus' red {red:.2}:1"
                    );
                }
            }
        }
        set_transparency(Transparency::Standard);
    }

    fn running(received: i64, total: i64) -> Download {
        Download {
            received,
            total,
            ..download(DownloadState::Running, false)
        }
    }

    #[test]
    fn the_footer_bar_follows_the_running_downloads() {
        let done = download(DownloadState::Done, false);
        assert_eq!(downloads_progress(&[done.clone()]), None);
        assert_eq!(downloads_progress(&[]), None);
        assert_eq!(
            downloads_progress(&[running(50, 100), done.clone()]),
            Some(0.5)
        );
        assert_eq!(
            downloads_progress(&[running(50, 100), running(0, 100)]),
            Some(0.25)
        );
        assert_eq!(downloads_progress(&[running(300, 100)]), Some(1.));
        let held = Download {
            received: 0,
            total: 100,
            ..download(DownloadState::Running, true)
        };
        assert_eq!(downloads_progress(&[running(7, 0)]), None);
        assert_eq!(downloads_progress(&[held.clone()]), None);
        assert_eq!(
            downloads_progress(&[held, running(7, 0), running(25, 100)]),
            Some(0.25)
        );
    }

    #[test]
    fn the_bar_draws_a_frame_only_when_it_moves() {
        let gigabyte = 1_000_000_000;
        let bar = |received| bar_drawn(&[running(received, gigabyte)]);
        assert_eq!(bar(1_000), bar(2_000));
        assert_ne!(bar(0), bar(gigabyte / 4));
        assert_eq!(bar(gigabyte), Some(64));
        assert_eq!(bar_drawn(&[download(DownloadState::Done, false)]), None);
        assert_ne!(bar_drawn(&[]), bar(0));
        let unknown = |received| bar_drawn(&[running(received, 0)]);
        assert_eq!(unknown(1_000), None);
        assert_eq!(unknown(1_000), unknown(gigabyte));
        let held = |received| {
            bar_drawn(&[Download {
                received,
                total: gigabyte,
                held: true,
                ..running(0, 0)
            }])
        };
        assert_eq!(held(0), held(gigabyte / 4));
    }

    #[test]
    fn folded_search_agrees_with_lowercasing() {
        for (text, query) in [
            ("Hello World", "world"),
            ("https://Example.COM/Path", "example.com"),
            ("Rust GPUI Browser", ""),
            ("", "a"),
            ("abc", "abcd"),
            ("Café Müller", "café"),
            ("Café Müller", "müller"),
            ("日本語テキスト", "テキスト"),
            ("MixedCase123", "case123"),
        ] {
            let folded = query.to_lowercase();
            assert_eq!(
                contains_folded(text, &folded),
                text.to_lowercase().contains(&folded),
                "{text:?} vs {query:?}"
            );
        }
    }

    #[gpui::test]
    fn a_seeded_window_keeps_the_archive_index(cx: &mut TestAppContext) {
        let (first, cx_first) =
            cx.add_window_view(|_, cx| Shell::new(Rc::new(Recorder::default()), cx));
        first.update(cx_first, |shell, cx| {
            shell.set_archive(
                vec![Archived {
                    id: 42,
                    url: "https://example.com/kept".into(),
                    title: "Kept".into(),
                    archived: 1234.0,
                    little: false,
                    space: 1,
                }],
                cx,
            );
        });
        let (second, cx_second) = cx
            .add_window_view(|_, cx| Shell::seeded_from(&first, Rc::new(Recorder::default()), cx));
        assert_eq!(
            second.read_with(cx_second, |shell, _| shell
                .archived_at("https://example.com/kept")),
            Some((42, 1234.0))
        );
    }
}
