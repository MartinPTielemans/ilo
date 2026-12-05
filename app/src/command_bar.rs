use std::time::Instant;
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
    sync::Arc,
};

use gpui::{
    AnyElement, AnyView, AnyWindowHandle, App, Bounds, Context, Entity, Focusable, FontWeight,
    Global, HoverListenerMode, Hsla, Image, KeyBinding, Pixels, Rgba, ScrollHandle, SharedString,
    TitlebarOptions, WeakEntity, Window, WindowBackgroundAppearance, WindowBounds, WindowHandle,
    WindowKind, WindowOptions, actions, div, img, point, prelude::*, px, size, svg,
};
use gpui::{Role, Size, accesskit::Live, canvas};

use crate::{
    dismissal::{self, By, Close, Why},
    palette,
    shell::{self, Match, MenuEntry},
    text_input::{self, PasteAndGo, PasteAndSearch, TextInput, without_javascript},
    tooltip::{Anchor, Tip},
};

use crate::model_menu::SIGN_IN;
pub use crate::model_menu::{
    ModelPick, TaskAgent, TaskAgents, account_agents, model_choices, model_words, next_model,
    starts_on,
};

mod calculator;
pub mod choices;
mod picks;

actions!(
    command_bar,
    [
        Go,
        GoBeside,
        GoBehind,
        GoDotCom,
        GoWindow,
        GoDotComWindow,
        Search,
        Dismiss,
        Next,
        Previous,
        First,
        Last,
        Remove,
        EnterSite,
        LeaveSite
    ]
);

use crate::settings_column::Section;
use crate::settings_search;
use crate::tokens::command_bar::HEIGHT;
use crate::tokens::command_bar::LINE;
use crate::tokens::command_bar::LINE_INSET;
use crate::tokens::command_bar::LIST_END;
use crate::tokens::command_bar::LIST_TOP;
use crate::tokens::command_bar::LIST_X;
use crate::tokens::command_bar::ROW_HEIGHT;
pub use crate::tokens::command_bar::WIDTH;
const ROWS_SHOWN: usize = 5;
use crate::agents::files::{self as task_files, Never, Picked, words as files_words};
use crate::agents::picture::Picture;
use crate::agents::tier::Tier;
use crate::agents::wall::Granted;
use crate::product;
pub use crate::tokens::command_bar::ABOVE_MIDDLE;
use crate::tokens::command_bar::FIELD_ABOVE;
pub use crate::tokens::command_bar::FIELD_RADIUS;
pub use crate::tokens::command_bar::FIELD_WIDTH;
use crate::tokens::command_bar::HINT_END;
use crate::tokens::command_bar::ICON_BOX;
use crate::tokens::command_bar::ICON_BOX_X;
use crate::tokens::command_bar::ICON_SIZE;
use crate::tokens::command_bar::INPUT_ICON;
use crate::tokens::command_bar::INPUT_ICON_X;
use crate::tokens::command_bar::INPUT_LINE;
use crate::tokens::command_bar::INPUT_TEXT;
use crate::tokens::command_bar::INPUT_TEXT_X;
use crate::tokens::command_bar::PLATE_INSET;
use crate::tokens::command_bar::PLATE_RADIUS;
pub use crate::tokens::command_bar::RADIUS;
use crate::tokens::command_bar::ROW_END;
use crate::tokens::command_bar::TITLE_X;
use crate::tokens::command_bar::{
    FIELD_FADE, HINT_GAP, HINT_KEY_GAP, HINT_KEY_RIM, HINT_KEY_X, MARK,
};
use crate::tokens::command_bar::{
    REST_GAP, REST_HEIGHT, REST_LEFT, REST_LINE, REST_RIGHT, REST_TEXT,
};
const FIELD_INPUT: f32 = ROW_HEIGHT;
const BAR_LEVEL: Level = Level::Popover;
pub const ROOM: Level = BAR_LEVEL;
use crate::elevation::Level;
use crate::tokens::command_bar::ARROW;
use crate::tokens::command_bar::ARROW_TILE;
use crate::tokens::command_bar::BESIDE_END;
use crate::tokens::command_bar::CHIP;
use crate::tokens::command_bar::CHIP_RADIUS;
use crate::tokens::command_bar::DIM;
use crate::tokens::command_bar::FIELD_INPUT_TEXT;
use crate::tokens::command_bar::HOVERED;
use crate::tokens::command_bar::LINE_COLOR;
use crate::tokens::command_bar::PLACEHOLDER;
use crate::tokens::command_bar::ROW_GLYPH;
use crate::tokens::command_bar::SELECTION as FIELD_SELECTION;
use crate::tokens::command_bar::TITLE;
use crate::tokens::command_bar::{CHOICES_HEIGHT, CHOICES_MENU_DROP, PLUS};
use crate::tokens::command_bar::{CHOSEN_KIND, LIGHT_CHOSEN_KIND};
use crate::tokens::shell::HAIRLINE;
use crate::tokens::text;
pub(crate) const PLACEHOLDER_TEXT: &str = "Search or enter address";
const TABS_PLACEHOLDER: &str = "Search Tabs…";
const SPACES_PLACEHOLDER: &str = "Search Spaces…";
const COMMANDS_PLACEHOLDER: &str = "Search Commands…";
const COMMANDS_CHIP: &str = "Commands";
const SITE_PLACEHOLDER: &str = "Search…";

const REMOVE_NAME: &str = "Remove from History";

fn remove_keys() -> Vec<SharedString> {
    let keystroke = if shell::OFF_THE_MAC {
        "shift-delete"
    } else {
        "alt-cmd-backspace"
    };
    shell::keystroke_keys(keystroke)
        .into_iter()
        .map(Into::into)
        .collect()
}

fn hint_key(key: &str, off_the_mac: bool) -> String {
    shell::key_name(key, off_the_mac)
}

const NEW_THREAD: &str = crate::agents::task::handed::NEW_THREAD;
const THREAD_KIND: &str = "Thread";
const SWITCH_KEY: &str = "Tab";
const TO_SWITCH: &str = "to switch";
const SWITCH: [&str; 2] = ["Search", "Ask"];
const SWITCH_NAME: &str = "Search or Ask";
const SWITCH_HELP: &str = "Press Tab to switch";
const ASK_PLACEHOLDER: &str = "Ask anything";

#[derive(Default)]
pub struct Suggestion {
    pub url: String,
    pub text: SharedString,
    pub detail: SharedString,
    pub tab: u64,
    pub completion: String,
    pub removable: bool,
    pub command: Option<shell::Command>,
    pub shortcut: Option<SharedString>,
    pub result: Option<SharedString>,
    pub search: bool,
    pub keyword: String,
    pub site: SharedString,
    pub new_document: bool,
    pub task: Option<TaskRow>,
    pub swatch: Option<crate::menu::Swatch>,
    pub setting: Option<(Section, SharedString)>,
    pub computer: SharedString,
    pub last_visit: i64,
    pub archived: u64,
    pub closed: SharedString,
    pub visited: SharedString,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OtherTab {
    pub url: SharedString,
    pub title: SharedString,
    pub computer: SharedString,
}

const OTHER_TABS_SHOWN: usize = 2;

#[derive(Clone, Debug, PartialEq)]
pub enum TaskRow {
    Thread,
}

pub fn level_choices(current: Tier) -> (Vec<Tier>, Vec<MenuEntry>) {
    let tiers: Vec<Tier> = Tier::ALL.to_vec();
    let mut items: Vec<MenuEntry> = (tiers.iter())
        .map(|&tier| MenuEntry {
            checked: tier == current,
            ..MenuEntry::named(tier.label(), true)
        })
        .collect();
    items.push(MenuEntry::line());
    items.push(MenuEntry::named(choices::NEVER_GETS, false));
    (tiers, items)
}

pub fn effort_choices(
    levels: &[&'static str],
    default: Option<&'static str>,
    picked: Option<&'static str>,
) -> (Vec<Option<&'static str>>, Vec<MenuEntry>) {
    let default = default.filter(|level| levels.contains(level));
    let checked = picked.filter(|level| levels.contains(level)).or(default);
    let picks = (levels.iter())
        .map(|&level| {
            let back = match default {
                Some(_) => default,
                None => checked,
            };
            Some(level).filter(|_| Some(level) != back)
        })
        .collect();
    let items = (levels.iter())
        .map(|&level| MenuEntry {
            checked: checked == Some(level),
            ..MenuEntry::named(effort_name(level), true)
        })
        .collect();
    (picks, items)
}

pub fn effort_words(
    levels: &[&'static str],
    default: Option<&'static str>,
    picked: Option<&'static str>,
) -> String {
    match (picked.or(default)).filter(|level| levels.contains(level)) {
        Some(level) => effort_name(level),
        None => EFFORT_NAME.into(),
    }
}

fn ask_model_on(ask: Option<&Ask>, id: &SharedString) -> bool {
    ask.and_then(|ask| ask.model.as_ref())
        .is_some_and(|(on, _)| on == id)
}

fn granted(picked: &std::path::Path) -> Option<Granted> {
    task_files::grant(picked, &Never::here(None))
}

fn chosen(palette: &palette::Palette) -> (Hsla, Hsla) {
    let kind = palette.toned(CHOSEN_KIND, LIGHT_CHOSEN_KIND);
    (palette.flat_plate(), palette.on_overlay(kind))
}

const LEVEL: &str = "composer-level";
const MODEL: &str = "composer-model";
const EFFORT: &str = "composer-effort";
const PLUS_ID: &str = "composer-plus";
const FILES: &str = "composer-files";
const FOLDER: &str = "composer-folder";
pub const EFFORT_NAME: &str = "Effort";

const SETTINGS_SHOWN: usize = 3;

const CHIP_MAX: f32 = 180.;
const END_TILE_RIGHT: f32 = 3.;
const END_GLYPH: f32 = 14.;

fn bare_end() -> f32 {
    END_TILE_RIGHT + (ICON_BOX - END_GLYPH) / 2.
}

struct Ask {
    tier: Tier,
    model: Option<(SharedString, String)>,
    effort: Option<&'static str>,
    picked: Picked,
    picks: crate::tab_picks::Picks,
    picks_watch: Option<gpui::Subscription>,
    held: Option<futures::channel::oneshot::Sender<()>>,
    pastes: crate::pastes::Pastes,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Opens {
    pub tier: Tier,
    pub model: Option<(SharedString, String)>,
    pub effort: Option<&'static str>,
}

pub fn efforts_of(id: &str) -> &'static [&'static str] {
    crate::agents::provider::caps(id).map_or(&[], |caps| caps.efforts)
}

pub fn effort_default_on(agent: &TaskAgent, model: &str) -> Option<&'static str> {
    let id = match model.is_empty() {
        true => agent.default_id.as_deref()?,
        false => model,
    };
    let (_, name) = agent.models.iter().find(|(each, _)| each == id)?;
    crate::agents::provider::caps(&agent.id)?.effort_default(name)
}

pub fn effort_name(level: &str) -> String {
    match level {
        "low" => "Low".into(),
        "medium" => "Medium".into(),
        "high" => "High".into(),
        "xhigh" => "Extra high".into(),
        "max" => "Max".into(),
        level => {
            let mut chars = level.chars();
            (chars.next().into_iter())
                .flat_map(char::to_uppercase)
                .chain(chars)
                .collect()
        }
    }
}

enum Kind {
    Page,
    Search,
    Command,
    Sum,
}

#[derive(Debug, PartialEq)]
enum Icon {
    Favicon,
    Glyph(&'static str),
    Swatch(crate::menu::Swatch),
    Mark,
    None,
}

const COMMAND_GLYPH: &str = "icons/command.svg";

impl Suggestion {
    fn starts_thread(&self) -> bool {
        self.task == Some(TaskRow::Thread)
    }

    fn named(&self) -> bool {
        self.command.is_some() || self.result.is_some() || self.setting.is_some()
    }

    fn kind(&self) -> Kind {
        if self.setting.is_some() {
            return Kind::Command;
        }
        match (&self.command, &self.result, self.search) {
            (Some(_), _, _) => Kind::Command,
            (_, Some(_), _) => Kind::Sum,
            (_, _, true) => Kind::Search,
            _ => Kind::Page,
        }
    }

    fn icon(&self) -> Icon {
        if let Some(swatch) = self.swatch {
            return Icon::Swatch(swatch);
        }
        match &self.task {
            Some(TaskRow::Thread) => return Icon::Mark,
            None => {}
        }
        if let Some((section, _)) = &self.setting {
            return Icon::Glyph(section.glyph());
        }
        match self.kind() {
            Kind::Page if self.tab == 0 && self.removable && self.archived == 0 => {
                Icon::Glyph("icons/clock.svg")
            }
            Kind::Page => Icon::Favicon,
            Kind::Search => Icon::Glyph("icons/search.svg"),
            Kind::Command => Icon::Glyph(self.command.map_or(COMMAND_GLYPH, command_glyph)),
            Kind::Sum => Icon::None,
        }
    }
}

fn command_glyph(command: shell::Command) -> &'static str {
    use shell::Command;
    match command {
        Command::Clear => "icons/brush-cleaning.svg",
        Command::ClearCacheAndRefresh => "icons/trash.svg",
        Command::ClearCookiesAndRefresh => "icons/cookie.svg",
        Command::ClearArchive | Command::CloseTab | Command::ViewArchive => "icons/archive.svg",
        Command::CollapseFolders | Command::CollapsePinned => "icons/fold-vertical.svg",
        Command::ExpandFolders => "icons/folder-open.svg",
        Command::ExpandPinned => "icons/chevrons-up-down.svg",
        Command::FocusSidebar | Command::FocusAgentQuestion => "icons/keyboard.svg",
        Command::FocusMenu => "icons/nav-menu.svg",
        Command::NewFolder => "icons/folder-plus.svg",
        Command::TogglePin | Command::PinToSpace(_) => "icons/pin.svg",
        Command::OpenFolder(_) => "icons/folder-open.svg",
        Command::SelectSpace(_) => "icons/layers.svg",
        Command::MoveToSpace(_) | Command::MoveToFolder(_) => "icons/arrow-right.svg",
        Command::TurnOffBatterySaver => "icons/leaf.svg",
        Command::TranslatePage | Command::UseOriginal => "icons/languages.svg",
        Command::ToggleMute | Command::MuteAll(false) => "icons/volume-2.svg",
        Command::MuteAll(true) => "icons/volume-x.svg",
        Command::ToggleFullScreen => "icons/maximize.svg",
        Command::Exit => "icons/x.svg",
        Command::ChangeProfile(_) => "icons/user.svg",
        Command::ReopenClosedTab => "icons/undo-2.svg",
        Command::CopyUrl | Command::CopyMarkdownLink => "icons/link.svg",
        Command::PasteUrlAsTab => "icons/clipboard.svg",
        Command::Share => "icons/share.svg",
        Command::Find => "icons/text-search.svg",
        Command::SearchTabs => "icons/search.svg",
        Command::SiteControls => "icons/sliders-horizontal.svg",
        Command::Cast => "icons/cast.svg",
        Command::Back => "icons/arrow-left.svg",
        Command::Forward => "icons/arrow-right.svg",
        Command::Reload | Command::ForceReload => "icons/rotate-cw.svg",
        Command::Stop => "icons/x.svg",
        Command::StayOnTop => "icons/pin.svg",
        Command::ZoomIn => "icons/zoom-in.svg",
        Command::ZoomOut => "icons/zoom-out.svg",
        Command::FlipSplit => "icons/arrow-left-right.svg",
        Command::ToggleSidebar => "icons/panel-left.svg",
        Command::MoveSidebar => "icons/panel-right.svg",
        Command::CapturePortion | Command::CaptureFullPage => "icons/camera.svg",
        Command::CapturePortrait | Command::CapturePortraitNow => "icons/image.svg",
        Command::SavePage => "icons/save.svg",
        Command::Print => "icons/printer.svg",
        Command::ViewSource => "icons/code.svg",
        Command::ToggleDeveloperMode => "icons/square-code.svg",
        Command::InspectElements => "icons/square-mouse-pointer.svg",
        Command::JavaScriptConsole => "icons/terminal.svg",
        Command::RecordTrace => "icons/activity.svg",
        Command::ManageExtensions | Command::AddExtension | Command::RunExtension(_) => {
            "icons/puzzle.svg"
        }
        Command::RenameSpace | Command::RenameTab => "icons/pencil.svg",
        Command::ExportSpace => "icons/file.svg",
        Command::NextTab => "icons/arrow-down.svg",
        Command::PreviousTab => "icons/arrow-up.svg",
        Command::ViewLibrary => "icons/library.svg",
        Command::ViewDownloads => "icons/arrow-down-to-line.svg",
        Command::ViewMedia => "icons/image.svg",
        Command::ViewAgents => "icons/square-mouse-pointer.svg",
        Command::NewBoost | Command::EditBoost | Command::ViewBoosts => "icons/paintbrush.svg",
        Command::ViewHistory | Command::ClearHistory => "icons/rotate-ccw-clock.svg",
        Command::ClearBrowsingData => "icons/brush-cleaning.svg",
        Command::NewNote | Command::NewNoteSplit => "icons/file.svg",
        Command::NewBoard | Command::DuplicateBoard | Command::ViewBoards => {
            "icons/presentation.svg"
        }
        Command::Settings | Command::SiteSearchSettings => "icons/settings.svg",
        Command::KeyboardShortcuts => "icons/keyboard.svg",
        Command::About => "icons/info.svg",
        Command::CheckForUpdates => "icons/rotate-cw.svg",
        Command::Import => "icons/arrow-down-to-line.svg",
        Command::Passwords => "icons/key-round.svg",
        Command::HelpCenter => "icons/book-open.svg",
        Command::WhatsNew => "icons/megaphone.svg",
        Command::PrivacyPolicy => "icons/shield.svg",
        Command::ReportProblem => "icons/flag.svg",
        Command::RestoreEarlierSidebar => "icons/rotate-ccw-clock.svg",
        Command::CopyBuildInfo => "icons/copy.svg",
        _ => COMMAND_GLYPH,
    }
}

impl From<shell::BarTab> for Suggestion {
    fn from(tab: shell::BarTab) -> Self {
        Suggestion {
            url: tab.url.to_string(),
            text: tab.title,
            tab: tab.tab,
            ..Default::default()
        }
    }
}

impl From<shell::BarCommand> for Suggestion {
    fn from(command: shell::BarCommand) -> Self {
        Suggestion {
            text: command.name,
            command: Some(command.command),
            shortcut: command.shortcut,
            ..Suggestion::default()
        }
    }
}

pub trait Host {
    fn suggest(&self, site: Option<&str>, text: &str, complete: bool);
    fn remove_suggestion(&self, url: &str, cx: &mut App);
    fn step_removal(&self, redo: bool, cx: &mut App) -> bool;
    fn typed_url(&self, text: &str) -> Option<String>;
    fn search_url(&self, site: Option<&str>, text: &str) -> Option<String>;
    fn page_favicon(&self, url: &str);
    fn open_tab(&self, url: &str, typed: &str, behind: bool);
    fn open_window(&self, url: &str, typed: &str, cx: &mut App);
    fn navigate(&self, tab: u64, url: &str, typed: &str);
    fn reload(&self, tab: u64);
    fn select(&self, tab: u64);
    fn tab_window(&self, tab: u64) -> Option<u64>;
    fn activate(&self, window: u64, tab: u64, cx: &mut App);
    fn split(&self, tab: u64, with: u64, cx: &mut App);
    fn open_split(&self, url: &str, typed: &str, with: u64, cx: &mut App);
    fn copy(&self, text: &str, cx: &mut App);
    fn show(&self, centered: bool, left: f32, top: f32, width: f32, radius: f32, level: Level);
    fn set_height(&self, height: f32);
    fn hide(&self);
    fn focus_page(&self);
    fn agents_page(&self, cx: &App) -> bool;
    fn dismiss(&self);
    fn take_keyboard(&self);
    fn commands(&self, text: &str, cx: &App) -> Vec<shell::BarCommand>;
    fn task_agents(&self, cx: &App) -> Option<TaskAgents>;
    fn over_private(&self) -> bool;
    fn settings_index(&self, _: &App) -> Option<Rc<Vec<settings_search::Entry>>> {
        None
    }
    fn show_setting(&self, _: Section, _: SharedString, _: &mut App) {}
    fn asking(&self, shown: bool, cx: &mut App);
    fn look_for_agents(&self, cx: &mut App);
    fn run_task(
        &self,
        agent: &str,
        asked: &str,
        tier: Tier,
        model: Option<String>,
        effort: Option<&'static str>,
        files: Picked,
        tabs: crate::agents::task::handed::Picked,
        pictures: Vec<Picture>,
        cx: &mut App,
    );
    fn run_task_at_rest(
        &self,
        agent: &str,
        asked: &str,
        tier: Tier,
        model: Option<String>,
        effort: Option<&'static str>,
        files: Picked,
        tabs: crate::agents::task::handed::Picked,
        pictures: Vec<Picture>,
        cx: &mut App,
    );
    fn lists_tabs_to_hand(&self, _: &App) -> bool {
        false
    }
    fn tabs_to_hand(&self, _: &App) -> crate::tab_picks::Offer {
        Default::default()
    }
    fn tabs_listed(
        &self,
        _then: Box<dyn Fn(crate::tab_picks::Offer, &mut App)>,
        _: &mut App,
    ) -> Option<gpui::Subscription> {
        None
    }
    fn files_available(&self, _: &App) -> bool {
        false
    }
    fn composer_last(&self, _: &App) -> Opens {
        Opens::default()
    }
    fn sign_in(&self, _agent: &str, _: &mut App) {}
    fn set_up_agents(&self, cx: &mut App);
    fn tooltip(&self, tip: Option<(Tip, Anchor)>, cx: &mut App);
    fn other_tabs(&self, _: &App) -> Rc<Vec<OtherTab>> {
        Rc::default()
    }
    fn archived(&self, url: &str, cx: &App) -> Option<(u64, f64)>;
    fn restore_archived(&self, archived: u64, cx: &mut App) -> bool;
    fn now(&self) -> f64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0., |since| since.as_secs_f64() * 1000.)
    }
}

fn day_said(at: f64, now: f64) -> String {
    use chrono::{Local, TimeZone};
    let local = |ms: f64| Local.timestamp_millis_opt(ms as i64).single();
    let (Some(at), Some(now)) = (local(at), local(now)) else {
        return String::new();
    };
    match (now.date_naive() - at.date_naive()).num_days() {
        ..=0 => "today".into(),
        1 => "yesterday".into(),
        2..=6 => at.format("%A").to_string(),
        _ => at.format("%-d %b").to_string(),
    }
}

struct Site {
    keyword: String,
    name: SharedString,
    word: String,
}

#[derive(Clone, Copy)]
enum Target {
    NewTab,
    Tab(u64),
    Beside(u64),
    Tabs,
    Spaces,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    Window,
    InPlace,
}

pub struct CommandBar {
    host: Rc<dyn Host>,
    surface: Surface,
    input: Entity<TextInput>,
    paste_said: Option<SharedString>,
    target: Target,
    asked: String,
    asked_at: Instant,
    complete: bool,
    completion: String,
    before: (usize, usize),
    rows: Vec<Suggestion>,
    suggested: String,
    selected: usize,
    hovered: Option<usize>,
    remove_drawn: Option<(usize, String)>,
    grown_drawn: f32,
    a11y: bool,
    over_field: bool,
    switch_drawn: Rc<RefCell<[Option<Bounds<Pixels>>; 2]>>,
    page: String,
    site: Option<Site>,
    commands: Option<&'static str>,
    settings_index: Option<Rc<Vec<settings_search::Entry>>>,
    opened_at: Option<Instant>,
    opened_drawn: bool,
    opened_drew: bool,
    when_drawn: Option<Box<dyn FnOnce(&mut App)>>,
    task_agents: Option<TaskAgents>,
    rests_private: Option<bool>,
    ask: Option<Ask>,
    plus: crate::plus::Plus,
    picks_height: Rc<Cell<f32>>,
    files_at: Rc<Cell<Option<Bounds<Pixels>>>>,
    folder_at: Rc<Cell<Option<Bounds<Pixels>>>>,
    level_at: Rc<Cell<Option<Bounds<Pixels>>>>,
    model_at: Rc<Cell<Option<Bounds<Pixels>>>>,
    effort_at: Rc<Cell<Option<Bounds<Pixels>>>>,
    menu_open: Option<&'static str>,
    favicons: HashMap<String, Option<Arc<Image>>>,
    tabs: Vec<shell::BarTab>,
    spaces: Vec<shell::BarSpace>,
    shown: Vec<SharedString>,
    scroll: ScrollHandle,
    tipped: Option<usize>,
    remove_frame: Rc<Cell<Option<Bounds<Pixels>>>>,
    open: Cell<bool>,
}

#[derive(Clone)]
struct CommandBarWindow {
    window: AnyWindowHandle,
    bar: Entity<CommandBar>,
}

impl Global for CommandBarWindow {}

struct CommandBarInPlace {
    window: AnyWindowHandle,
    bar: WeakEntity<CommandBar>,
}

impl Global for CommandBarInPlace {}

struct InPlaceKeys;

impl Global for InPlaceKeys {}

fn answering(cx: &App) -> Option<CommandBarWindow> {
    let window = cx.try_global::<CommandBarWindow>().cloned();
    if window
        .as_ref()
        .is_some_and(|window| window.bar.read(cx).open.get())
    {
        return window;
    }
    let resting = cx.try_global::<CommandBarInPlace>().and_then(|resting| {
        Some(CommandBarWindow {
            window: resting.window,
            bar: resting.bar.upgrade()?,
        })
    });
    resting.or(window)
}

impl CommandBarWindow {
    fn update<R>(
        &self,
        cx: &mut App,
        update: impl FnOnce(&mut CommandBar, &mut Window, &mut Context<CommandBar>) -> R,
    ) -> Result<R, ()> {
        let bar = self.bar.clone();
        let update = |_: AnyView, window: &mut Window, cx: &mut App| {
            bar.update(cx, |bar, cx| update(bar, window, cx))
        };
        self.window.update(cx, update).map_err(|_| ())
    }
}

pub const WINDOW_NAME: &str = "Command Bar";

pub fn open(host: Rc<dyn Host>, cx: &mut App) -> Option<WindowHandle<CommandBar>> {
    let window = ROOM.panel_margin().around(size(px(WIDTH), px(HEIGHT)));
    let bounds = Bounds::new(point(px(0.), px(0.)), window);
    open_at(host, bounds, false, cx)
}

pub fn open_at(
    host: Rc<dyn Host>,
    bounds: Bounds<Pixels>,
    show: bool,
    cx: &mut App,
) -> Option<WindowHandle<CommandBar>> {
    bind_keys(cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: (!show).then_some(TitlebarOptions {
            title: Some(WINDOW_NAME.into()),
            appears_transparent: true,
            traffic_light_position: None,
        }),
        kind: WindowKind::Floating,
        show,
        focus: show,
        is_movable: false,
        is_resizable: false,
        is_minimizable: false,
        window_background: WindowBackgroundAppearance::Transparent,
        ..Default::default()
    };
    let window = cx.open_window(options, |window, cx| {
        let bar = new_bar(host, Surface::Window, window, cx);
        window.focus(&bar.read(cx).input.focus_handle(cx), cx);
        bar
    });
    match window {
        Ok(window) => {
            let bar = window.entity(cx).ok()?;
            cx.set_global(CommandBarWindow {
                window: window.into(),
                bar,
            });
            Some(window)
        }
        Err(error) => {
            log!("couldn't open the command bar: {error}");
            None
        }
    }
}

fn bind_keys(cx: &mut App) {
    if !crate::shell::OFF_THE_MAC {
        cx.bind_keys([
            KeyBinding::new("ctrl-enter", GoDotCom, Some("CommandBar")),
            KeyBinding::new("alt-cmd-backspace", Remove, Some("CommandBar")),
        ]);
    }
    let key = |key, action| crate::shell::view_binding(key, action, "CommandBar", cx);
    let mac_keys = [
        key("alt-enter", Box::new(GoBeside)),
        key("cmd-enter", Box::new(GoBehind)),
        key("ctrl-shift-enter", Box::new(GoDotComWindow)),
        key("shift-cmd-enter", Box::new(Search)),
        key("ctrl-n", Box::new(Next)),
        key("ctrl-p", Box::new(Previous)),
    ];
    cx.bind_keys(mac_keys);
    cx.bind_keys([
        KeyBinding::new("enter", Go, Some("CommandBar")),
        KeyBinding::new("shift-enter", GoWindow, Some("CommandBar")),
        KeyBinding::new("escape", Dismiss, Some("CommandBar")),
        KeyBinding::new("down", Next, Some("CommandBar")),
        KeyBinding::new("up", Previous, Some("CommandBar")),
        KeyBinding::new("tab", EnterSite, Some("CommandBar")),
        KeyBinding::new("shift-tab", LeaveSite, Some("CommandBar")),
        KeyBinding::new("pageup", First, Some("CommandBar")),
        KeyBinding::new("pagedown", Last, Some("CommandBar")),
        KeyBinding::new("shift-delete", Remove, Some("CommandBar")),
    ]);
}

pub fn in_place(host: Rc<dyn Host>, window: &mut Window, cx: &mut App) -> Entity<CommandBar> {
    if !cx.has_global::<CommandBarWindow>() && !cx.has_global::<InPlaceKeys>() {
        bind_keys(cx);
        cx.set_global(InPlaceKeys);
    }
    let bar = new_bar(host, Surface::InPlace, window, cx);
    bar.update(cx, |bar, cx| bar.agents_changed(cx));
    bar
}

fn new_bar(
    host: Rc<dyn Host>,
    surface: Surface,
    window: &mut Window,
    cx: &mut App,
) -> Entity<CommandBar> {
    let input = cx.new(|cx| {
        TextInput::new(PLACEHOLDER_TEXT, cx)
            .paste_and_go()
            .passes_undo(surface == Surface::InPlace)
    });
    cx.new(|cx| {
        cx.observe_in(&input, window, |bar: &mut CommandBar, _, window, cx| {
            bar.edited(window, cx)
        })
        .detach();
        cx.subscribe(&input, CommandBar::kept).detach();
        if surface == Surface::Window {
            cx.observe_window_activation(window, |bar: &mut CommandBar, window, cx| {
                bar.activation_changed(window, cx)
            })
            .detach();
            text_input::on_leave(&input.focus_handle(cx), window, cx, |bar, window, cx| {
                bar.keep_focus(window, cx)
            })
            .detach();
            cx.observe_window_visibility(window, |bar: &mut CommandBar, visible, _, _| {
                if visible.is_visible() && std::mem::take(&mut bar.opened_drawn) {
                    bar.log_first_frame();
                }
            })
            .detach();
        }
        CommandBar {
            paste_said: None,
            host,
            surface,
            input,
            target: Target::NewTab,
            asked: String::new(),
            asked_at: Instant::now(),
            complete: false,
            completion: String::new(),
            before: (0, 0),
            rows: Vec::new(),
            suggested: String::new(),
            selected: 0,
            hovered: None,
            remove_drawn: None,
            grown_drawn: 0.,
            a11y: false,
            over_field: false,
            switch_drawn: Rc::default(),
            page: String::new(),
            site: None,
            commands: None,
            settings_index: None,
            opened_at: None,
            opened_drawn: false,
            opened_drew: false,
            when_drawn: None,
            task_agents: None,
            rests_private: None,
            ask: None,
            plus: crate::plus::Plus::default(),
            picks_height: Rc::default(),
            files_at: Rc::default(),
            folder_at: Rc::default(),
            level_at: Rc::default(),
            model_at: Rc::default(),
            effort_at: Rc::default(),
            menu_open: None,
            favicons: HashMap::new(),
            tabs: Vec::new(),
            spaces: Vec::new(),
            shown: Vec::new(),
            scroll: ScrollHandle::new(),
            tipped: None,
            remove_frame: Rc::default(),
            open: Cell::new(surface == Surface::InPlace),
        }
    })
}

pub fn show(
    editing: Option<(u64, SharedString)>,
    shown: Vec<SharedString>,
    tabs: Vec<shell::BarTab>,
    field: Option<Bounds<Pixels>>,
    cx: &mut App,
) {
    let target = editing
        .as_ref()
        .map_or(Target::NewTab, |&(tab, _)| Target::Tab(tab));
    let text = editing.map(|(_, url)| url).unwrap_or_default();
    if crate::logging() {
        let ids: Vec<String> = tabs
            .iter()
            .take(shell::BAR_TABS_SHOWN)
            .map(|tab| tab.tab.to_string())
            .collect();
        log!("browser: command bar tabs {}", ids.join(" "));
    }
    let place = if field.is_some() {
        "over the URL field"
    } else {
        "centred"
    };
    log!("browser: command bar opens {place}");
    let Some(host) = reset(target, text, shown, tabs, field.is_some(), cx) else {
        return;
    };
    match field {
        Some(field) => {
            let top = f32::from(field.top()) - FIELD_ABOVE;
            host.show(
                false,
                field.left().into(),
                top,
                FIELD_WIDTH,
                FIELD_RADIUS,
                BAR_LEVEL,
            );
        }
        None => host.show(true, 0., ABOVE_MIDDLE, WIDTH, RADIUS, BAR_LEVEL),
    }
}

pub fn when_drawn(then: Box<dyn FnOnce(&mut App)>, cx: &mut App) -> bool {
    let Some(window) = cx.try_global::<CommandBarWindow>().cloned() else {
        return false;
    };
    window.bar.update(cx, |bar, _| {
        let waits = bar.open.get() && bar.opened_at.is_some() && !bar.opened_drew;
        if waits {
            bar.when_drawn = Some(then);
        }
        waits
    })
}

pub fn ask_again(asked: SharedString, cx: &mut App) {
    let Some(window) = cx.try_global::<CommandBarWindow>().cloned() else {
        return;
    };
    _ = window.update(cx, |bar, window, cx| {
        if !bar.open.get() || !matches!(bar.target, Target::NewTab) {
            return;
        }
        let caret = asked.len();
        bar.input.update(cx, |input, cx| {
            input.set_text(asked.clone(), caret, window, cx)
        });
        if bar.offers_ask(cx) {
            bar.enter_ask(window, cx);
        }
    });
}

pub fn show_in(
    editing: Option<(u64, SharedString)>,
    shown: Vec<SharedString>,
    tabs: Vec<shell::BarTab>,
    bar: Bounds<Pixels>,
    cx: &mut App,
) {
    let target = editing
        .as_ref()
        .map_or(Target::NewTab, |&(tab, _)| Target::Tab(tab));
    let text = editing.map(|(_, url)| url).unwrap_or_default();
    log!("browser: command bar opens inside the window");
    if let Some(host) = reset(target, text, shown, tabs, false, cx) {
        let (left, top, width) = (bar.left().into(), bar.top().into(), bar.size.width.into());
        host.show(false, left, top, width, RADIUS, BAR_LEVEL);
    }
}

pub fn show_spaces(spaces: Vec<shell::BarSpace>, bar: Bounds<Pixels>, cx: &mut App) {
    if crate::logging() {
        let ids: Vec<String> = spaces.iter().map(|space| space.space.to_string()).collect();
        log!("browser: command bar lists spaces {}", ids.join(" "));
    }
    let Some(window) = cx.try_global::<CommandBarWindow>().cloned() else {
        return;
    };
    window.update(cx, |bar, _, _| bar.spaces = spaces).ok();
    if let Some(host) = reset(
        Target::Spaces,
        SharedString::default(),
        Vec::new(),
        Vec::new(),
        true,
        cx,
    ) {
        let (left, top, width) = (bar.left().into(), bar.top().into(), bar.size.width.into());
        host.show(false, left, top, width, FIELD_RADIUS, BAR_LEVEL);
    }
}

pub fn show_tabs(tabs: Vec<shell::BarTab>, cx: &mut App) {
    if crate::logging() {
        let ids: Vec<String> = tabs
            .iter()
            .take(shell::BAR_ROWS)
            .map(|tab| tab.tab.to_string())
            .collect();
        log!("browser: command bar searches tabs {}", ids.join(" "));
    }
    if let Some(host) = reset(
        Target::Tabs,
        SharedString::default(),
        Vec::new(),
        tabs,
        false,
        cx,
    ) {
        host.show(true, 0., ABOVE_MIDDLE, WIDTH, RADIUS, BAR_LEVEL);
    }
}

pub fn show_split(with: u64, pane: Bounds<Pixels>, card: Bounds<Pixels>, cx: &mut App) {
    let text = SharedString::default();
    if let Some(host) = reset(
        Target::Beside(with),
        text,
        Vec::new(),
        Vec::new(),
        false,
        cx,
    ) {
        let left = pane.center().x - px(WIDTH / 2.);
        let left = left
            .min(card.right() - px(BESIDE_END + WIDTH))
            .max(card.left());
        let window = f32::from(card.top() + card.bottom());
        let top = centered_top(window) + f32::from(pane.top() - card.top());
        host.show(false, left.into(), top, WIDTH, RADIUS, BAR_LEVEL);
    }
}

fn reset(
    target: Target,
    text: SharedString,
    shown: Vec<SharedString>,
    tabs: Vec<shell::BarTab>,
    over_field: bool,
    cx: &mut App,
) -> Option<Rc<dyn Host>> {
    let window = cx.try_global::<CommandBarWindow>()?.clone();
    window
        .update(cx, |bar, window, cx| {
            bar.target = target;
            bar.over_field = over_field;
            bar.hovered = None;
            bar.tipped = None;
            bar.favicons.clear();
            bar.keep_favicons(&tabs);
            bar.tabs = tabs;
            bar.shown = shown;
            bar.open.set(true);
            bar.page = text.to_string();
            if !text.is_empty() {
                bar.favicons.insert(bar.page.clone(), None);
                bar.host.page_favicon(&bar.page);
            }
            bar.site_left(cx);
            bar.commands = None;
            bar.settings_index = None;
            bar.opened_at = Some(Instant::now());
            bar.opened_drawn = false;
            bar.opened_drew = false;
            bar.end_ask(cx);
            bar.task_agents = bar.learned_agents(cx);
            let placeholder = match target {
                Target::Tabs => TABS_PLACEHOLDER,
                Target::Spaces => SPACES_PLACEHOLDER,
                _ => bar.search_placeholder(),
            };
            bar.input.update(cx, |input, cx| {
                input.set_placeholder(placeholder.into(), cx)
            });
            bar.as_opened(window, cx);
            bar.keep_focus(window, cx);
            bar.host.clone()
        })
        .ok()
}

pub fn space_shown(tabs: Vec<shell::BarTab>, open_tabs: Vec<shell::BarTab>, cx: &mut App) -> bool {
    let Some(bar_window) = cx.try_global::<CommandBarWindow>().cloned() else {
        return false;
    };
    let later = bar_window.clone();
    bar_window
        .update(cx, |bar, window, cx| {
            if !bar.open.get() {
                return false;
            }
            if bar.lists_spaces() {
                return false;
            }
            if let Target::Beside(_) = bar.target {
                bar.close_later(Close::new(Why::FocusLeft, By::Code), cx);
                return false;
            }
            log!("browser: command bar follows the Space");
            let tabs = if matches!(bar.target, Target::Tabs) {
                open_tabs
            } else {
                tabs
            };
            bar.favicons.clear();
            bar.keep_favicons(&tabs);
            bar.tabs = tabs;
            bar.shown.clear();
            bar.leave_site(window, cx);
            if bar.ask.is_some() {
                let host = bar.host.clone();
                cx.defer(move |cx| host.asking(true, cx));
                return matches!(bar.target, Target::NewTab);
            }
            bar.retarget(later, window, cx);
            cx.notify();
            matches!(bar.target, Target::NewTab)
        })
        .unwrap_or(false)
}

pub fn tab_shown(tab: u64, cx: &mut App) -> bool {
    let Some(bar_window) = cx.try_global::<CommandBarWindow>().cloned() else {
        return false;
    };
    let later = bar_window.clone();
    bar_window
        .update(cx, |bar, window, cx| {
            if !bar.open.get() {
                return false;
            }
            match bar.target {
                Target::Tab(edited) if edited != tab => {}
                Target::Beside(with) if with != tab => {
                    bar.close_later(Close::new(Why::FocusLeft, By::Code), cx);
                    return false;
                }
                _ => return false,
            }
            log!("browser: command bar follows the tab shown");
            if bar.ask.is_some() {
                bar.target = Target::NewTab;
                bar.page.clear();
            } else {
                bar.retarget(later, window, cx);
            }
            cx.notify();
            true
        })
        .unwrap_or(false)
}

pub fn dismissed(cx: &mut App) {
    if let Some(window) = cx.try_global::<CommandBarWindow>().cloned() {
        let close = Close::left(cx.active_window().is_none());
        window
            .update(cx, |bar, _, cx| {
                bar.closed(close);
                bar.end_ask(cx);
            })
            .ok();
    }
}

pub fn task_agents_changed(cx: &mut App) {
    let Some(window) = answering(cx) else {
        return;
    };
    window
        .update(cx, |bar, _, cx| {
            if !bar.open.get() {
                return;
            }
            let agents = bar.learned_agents(cx);
            if agents == bar.task_agents {
                return;
            }
            bar.learned(agents);
            if bar.ask.is_some() {
                bar.log_agents();
                bar.show_placeholder(cx);
            } else if bar.site.is_none() && bar.commands.is_none() && bar.lists_commands() {
                bar.show_placeholder(cx);
            }
            cx.notify();
        })
        .ok();
}

pub fn is_open(cx: &App) -> bool {
    cx.try_global::<CommandBarWindow>()
        .is_some_and(|bar| bar.bar.read(cx).open.get())
}

pub fn page_favicon(url: &str, favicon: Option<Arc<Image>>, cx: &mut App) {
    let Some(window) = answering(cx) else {
        return;
    };
    window
        .update(cx, |bar, _, cx| {
            if let Some(entry) = bar.favicons.get_mut(url) {
                *entry = favicon;
                cx.notify();
            }
        })
        .ok();
}

fn mode_chip(fill: impl Into<gpui::Fill>, label: Hsla, name: SharedString) -> gpui::Div {
    div()
        .flex_none()
        .max_w(px(CHIP_MAX))
        .flex()
        .items_center()
        .gap(px(5.))
        .px(px(6.))
        .py(px(2.))
        .rounded(px(CHIP_RADIUS))
        .bg(fill)
        .text_color(label)
        .text_size(px(text::BODY))
        .child(div().min_w_0().truncate().child(name))
}

pub fn centered_top(height: f32) -> f32 {
    height / 2. - ABOVE_MIDDLE
}

pub fn height(rows: usize) -> f32 {
    match rows {
        0 => HEIGHT,
        rows => HEIGHT + LINE + LIST_TOP + rows.min(ROWS_SHOWN) as f32 * ROW_HEIGHT + LIST_END,
    }
}

pub fn field_height(rows: usize) -> f32 {
    match rows {
        0 => FIELD_INPUT,
        rows => FIELD_INPUT + rows.min(ROWS_SHOWN) as f32 * ROW_HEIGHT + LIST_END,
    }
}

pub fn suggested(text: String, rows: Vec<Suggestion>, cx: &mut App) {
    let Some(window) = answering(cx) else {
        return;
    };
    window
        .update(cx, |bar, window, cx| {
            let started = Instant::now();
            if text != bar.request()
                || bar.lists_own()
                || bar.commands.is_some()
                || bar.ask.is_some()
            {
                return;
            }
            if crate::logging() {
                let urls: Vec<String> = rows
                    .iter()
                    .map(|row| {
                        let tab = match row.tab {
                            0 => String::new(),
                            tab => format!(" tab {tab}"),
                        };
                        let site = match row.keyword.as_str() {
                            "" => String::new(),
                            keyword => format!(" site {keyword}"),
                        };
                        let removable = if row.removable { " removable" } else { "" };
                        format!("{}{tab}{site}{removable}", row.url)
                    })
                    .collect();
                log!(
                    "browser: command bar suggestions \"{text}\" in {:.1} ms: {}",
                    bar.asked_at.elapsed().as_secs_f64() * 1000.,
                    urls.join(", ")
                );
            }
            let address = (rows.first())
                .filter(|row| row.completion.is_empty() && text.contains(['.', ':', '/']))
                .map(|row| row.url.clone());
            let places = bar.site.is_none() && !text.is_empty();
            let mut rows = match &bar.site {
                Some(site) => rows
                    .into_iter()
                    .find(|row| {
                        bar.host.search_url(Some(&site.keyword), &row.text).as_ref()
                            == Some(&row.url)
                    })
                    .into_iter()
                    .collect(),
                None if text.is_empty() => bar.tab_rows(),
                None => {
                    let mut rows = rows;
                    if bar.settings_index.is_none() {
                        bar.settings_index = bar.host.settings_index(cx);
                    }
                    let (open, mut risen) = bar.take_open_tabs(&text, &mut rows);
                    let others = bar.host.other_tabs(cx);
                    risen.extend(bar.take_other_tabs(&text, &others, &mut rows));
                    let mut rows = with_calculation(&text, bar.with_commands(&text, rows, cx));
                    let after = rows
                        .iter()
                        .position(|row| row.command.is_none() && row.setting.is_none());
                    let after = after.map_or(rows.len(), |at| at + 1);
                    rows.splice(after..after, risen);
                    rows.splice(0..0, open);
                    let rows = with_new_document(&text, without_repeated_titles(rows));
                    with_shown_last(rows, &bar.shown)
                }
            };
            rows.truncate(shell::BAR_ROWS);
            let site = bar.site.as_ref().map(|site| site.keyword.as_str());
            for row in &mut rows {
                row.search = !row.named()
                    && bar
                        .host
                        .search_url(site, &row.text)
                        .is_some_and(|url| url == row.url);
            }
            if places {
                bar.place(&mut rows, address.as_deref(), cx);
            }
            bar.set_rows(bar.asked.clone(), rows, window, cx);
            log!(
                "browser: command bar rows for \"{text}\" in {:.1} ms",
                started.elapsed().as_secs_f64() * 1000.
            );
            if !crate::logging() {
                return;
            }
            let listed: Vec<String> = bar
                .rows
                .iter()
                .map(|row| match (row.named(), row.tab) {
                    (true, _) => row.text.to_string(),
                    (false, 0) => row.url.to_string(),
                    (false, tab) => format!("{} tab {tab}", row.url),
                })
                .collect();
            log!(
                "browser: command bar lists \"{text}\": {}",
                listed.join(", ")
            );
            let said: Vec<String> = (bar.rows.iter())
                .filter(|row| row.tab == 0 && !row.named())
                .filter_map(|row| match row.archived {
                    0 => (!row.visited.is_empty()).then(|| format!("{} {}", row.url, row.visited)),
                    _ => Some(format!("{} {}", row.url, row.closed)),
                })
                .collect();
            if !said.is_empty() {
                log!("browser: command bar says \"{text}\": {}", said.join("; "));
            }
        })
        .ok();
}

fn pasted(
    cx: &mut Context<CommandBar>,
    then: impl FnOnce(&mut CommandBar, &str, &mut Context<CommandBar>) + 'static,
) {
    let bar = cx.entity().downgrade();
    crate::clipboard::read_text(cx, move |text, cx| {
        let Some(text) = text.map(|text| text.replace('\n', " ")) else {
            return;
        };
        let text = without_javascript(&text).trim();
        if !text.is_empty() {
            bar.update(cx, |bar, cx| then(bar, text, cx)).ok();
        }
    });
}

fn names_space(name: &str, typed: &str) -> bool {
    let name = name.to_lowercase();
    let word_start = |&(at, c): &(usize, char)| {
        c.is_alphanumeric()
            && !name[..at]
                .chars()
                .next_back()
                .is_some_and(char::is_alphanumeric)
    };
    (name.char_indices().filter(word_start)).any(|(at, _)| name[at..].starts_with(typed))
}

fn names_tab(tab: &shell::BarTab, typed: &str) -> bool {
    names_page(&tab.title, &tab.url, typed)
}

fn names_page(title: &str, url: &str, typed: &str) -> bool {
    let title = title.to_lowercase();
    let word_start = |&(at, c): &(usize, char)| {
        c.is_alphanumeric()
            && !title[..at]
                .chars()
                .next_back()
                .is_some_and(char::is_alphanumeric)
    };
    if (title.char_indices().filter(word_start)).any(|(at, _)| title[at..].starts_with(typed)) {
        return true;
    }
    let Some(host) = site_host(url) else {
        return false;
    };
    let labels: Vec<&str> = host.split('.').collect();
    let named = &labels[..labels.len().saturating_sub(1).max(1)];
    named
        .iter()
        .flat_map(|label| label.split('-'))
        .any(|word| word.starts_with(typed))
}

fn site_host(url: &str) -> Option<String> {
    let (_, rest) = url.split_once("://")?;
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = authority.rsplit('@').next().unwrap_or_default();
    let host = host.split(':').next().unwrap_or_default().to_lowercase();
    Some(
        host.strip_prefix("www.")
            .map(str::to_string)
            .unwrap_or(host),
    )
}

const TABS_RISEN: usize = 3;

const ONE_TITLE_SITES: [&str; 5] = [
    "figma.com",
    "notion.so",
    "notion.com",
    "github.com",
    "zoom.us",
];

fn without_repeated_titles(rows: Vec<Suggestion>) -> Vec<Suggestion> {
    let one_title = |row: &Suggestion| {
        let host = site_host(&row.url)?;
        let site = ONE_TITLE_SITES.iter().find(|site| {
            host == **site
                || host
                    .strip_suffix(**site)
                    .is_some_and(|sub| sub.ends_with('.'))
        })?;
        Some((*site, row.text.clone()))
    };
    let page = |row: &Suggestion| !row.named();
    let mut seen: Vec<_> = rows
        .iter()
        .filter(|row| row.tab != 0 && page(row))
        .filter_map(one_title)
        .collect();
    let mut kept = Vec::with_capacity(rows.len());
    for (at, row) in rows.into_iter().enumerate() {
        match one_title(&row).filter(|_| row.tab == 0 && page(&row)) {
            Some(title) if at > 0 && seen.contains(&title) => {}
            Some(title) => {
                seen.push(title);
                kept.push(row);
            }
            None => kept.push(row),
        }
    }
    kept
}

fn with_shown_last(rows: Vec<Suggestion>, shown: &[SharedString]) -> Vec<Suggestion> {
    let mut at = 0;
    let (mut rows, last): (Vec<_>, Vec<_>) = rows.into_iter().partition(|row| {
        at += 1;
        let page = !row.named() && row.tab == 0;
        at == 1 || !page || !shown.iter().any(|shown| **shown == row.url)
    });
    rows.extend(last);
    rows
}

fn with_new_document(text: &str, mut rows: Vec<Suggestion>) -> Vec<Suggestion> {
    let Some((address, name)) = crate::notes::typed_new(text) else {
        return rows;
    };
    let url = format!("https://{address}/");
    log!("browser: command bar new document {address}: {name}");
    rows.retain(|row| row.url != url || row.tab != 0);
    let at = usize::from(rows.first().is_some_and(|row| !row.completion.is_empty()));
    let row = Suggestion {
        url,
        text: name.into(),
        detail: address.into(),
        new_document: true,
        ..Suggestion::default()
    };
    rows.insert(at, row);
    rows
}

fn with_calculation(text: &str, mut rows: Vec<Suggestion>) -> Vec<Suggestion> {
    if let Some(result) = calculator::calculate(text) {
        log!("browser: command bar calculates \"{text}\": {result}");
        let row = Suggestion {
            text: format!("= {result}").into(),
            result: Some(result.into()),
            ..Suggestion::default()
        };
        rows.insert(rows.len().min(1), row);
    }
    rows
}

impl CommandBar {
    fn edited(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        shell::field_typed(cx);
        self.paste_said = None;
        let input = self.input.read(cx);
        let (text, selection) = (input.text().to_string(), input.selection());
        let (length, start) = std::mem::replace(&mut self.before, (text.len(), selection.start));
        if input.composing() {
            self.completion.clear();
            return;
        }
        let shown = format!("{}{}", self.asked, self.completion);
        if text == shown
            && (self.completion.is_empty() || selection == (self.asked.len()..text.len()))
        {
            return;
        }
        if matches!(self.target, Target::Tabs) {
            return self.name_tabs(text, window, cx);
        }
        if self.lists_spaces() {
            return self.name_spaces(text, window, cx);
        }
        if self.commands.is_some() {
            return self.list_commands(text, window, cx);
        }
        if self.ask.is_some() {
            let before = std::mem::replace(&mut self.asked, text);
            if let Some(at) = crate::plus::at_typed(&before, &self.asked, selection.start) {
                self.open_at_menu(at, window, cx);
            }
            return cx.notify();
        }
        let deleted = text.len() < length && selection.start <= start;
        let typing = !deleted && !input.pasted() && selection == (text.len()..text.len());
        let complete = typing && self.site.is_none();
        let slashed =
            typing && self.asked == "/" && text.strip_suffix([' ', '\u{3000}']) == Some("/");
        if slashed && self.site.is_none() && self.lists_commands() {
            return self.enter_commands("/ ", window, cx);
        }
        let completion = shown
            .get(text.len()..)
            .filter(|_| complete)
            .filter(|_| {
                shown
                    .get(..text.len())
                    .is_some_and(|typed| typed.eq_ignore_ascii_case(&text))
            })
            .unwrap_or_default()
            .to_string();
        self.asked = text;
        self.asked_at = Instant::now();
        self.complete = complete;
        self.suggested.clear();
        self.completion.clear();
        self.show_completion(completion, window, cx);
        self.answers_here(window, cx);
        let site = self.site.as_ref().map(|site| site.keyword.as_str());
        self.host.suggest(site, &self.asked, complete);
    }

    fn answers_here(&self, window: &Window, cx: &mut Context<Self>) {
        if self.surface == Surface::InPlace {
            cx.set_global(CommandBarInPlace {
                window: window.window_handle(),
                bar: cx.entity().downgrade(),
            });
        }
    }

    fn name_tabs(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        let typed = text.trim().to_lowercase();
        let rows: Vec<Suggestion> = (self.tabs.iter())
            .filter(|tab| typed.is_empty() || names_tab(tab, &typed))
            .take(shell::BAR_ROWS)
            .cloned()
            .map(Suggestion::from)
            .collect();
        let ids: Vec<String> = rows.iter().map(|row| row.tab.to_string()).collect();
        log!(
            "browser: command bar finds tabs \"{typed}\": {}",
            ids.join(" ")
        );
        self.asked = text.clone();
        self.set_rows(text, rows, window, cx);
    }

    fn keep_favicons(&mut self, tabs: &[shell::BarTab]) {
        for tab in tabs {
            if let Some(favicon) = &tab.favicon {
                self.favicons
                    .insert(tab.url.to_string(), Some(favicon.clone()));
            }
        }
    }

    fn lists_commands(&self) -> bool {
        matches!(self.target, Target::NewTab | Target::Tab(_))
    }

    fn lists_own(&self) -> bool {
        matches!(self.target, Target::Tabs | Target::Spaces)
    }

    fn retarget(&mut self, later: CommandBarWindow, window: &mut Window, cx: &mut Context<Self>) {
        let mut text = self.input.read(cx).text().to_string();
        if let Target::Tab(_) = self.target {
            self.target = Target::NewTab;
            if text == self.page {
                text.clear();
            }
            self.page.clear();
        }
        if self.commands.is_some() {
            cx.defer(move |cx| {
                later
                    .update(cx, |bar, window, cx| bar.list_commands(text, window, cx))
                    .ok();
            });
        } else if matches!(self.target, Target::Tabs) {
            self.name_tabs(text, window, cx);
        } else {
            let typed = self.typed(cx);
            let text = if self.completion.is_empty() {
                text
            } else {
                typed
            };
            let caret = text.len();
            let shown = text.clone().into();
            self.input
                .update(cx, |input, cx| input.set_text(shown, caret, window, cx));
            self.ask_for(text, window, cx);
        }
    }

    fn lists_spaces(&self) -> bool {
        matches!(self.target, Target::Spaces)
    }

    fn space_rows(&self, typed: &str) -> Vec<Suggestion> {
        (self.spaces.iter())
            .filter(|space| typed.is_empty() || names_space(&space.name, typed))
            .map(|space| Suggestion {
                text: space.name.clone(),
                command: Some(shell::Command::MoveToSpace(space.space)),
                swatch: Some(space.swatch),
                ..Suggestion::default()
            })
            .collect()
    }

    fn name_spaces(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        let typed = text.trim().to_lowercase();
        let rows = self.space_rows(&typed);
        let names: Vec<&str> = rows.iter().map(|row| row.text.as_ref()).collect();
        log!(
            "browser: command bar finds spaces \"{typed}\": {}",
            names.join(", ")
        );
        self.asked = text.clone();
        self.set_rows(text, rows, window, cx);
    }

    fn enter_commands(&mut self, by: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        log!(
            "browser: command bar lists commands by {}",
            if by.is_empty() { "tab" } else { "slash" }
        );
        self.commands = Some(by);
        self.completion.clear();
        let placeholder = COMMANDS_PLACEHOLDER.into();
        self.input
            .update(cx, |input, cx| input.set_placeholder(placeholder, cx));
        self.input.update(cx, |input, cx| {
            input.set_text(SharedString::default(), 0, window, cx)
        });
        self.list_commands(String::new(), window, cx);
    }

    fn list_commands(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        let rows: Vec<Suggestion> = self
            .host
            .commands(&text, cx)
            .into_iter()
            .map(Suggestion::from)
            .collect();
        let names: Vec<&str> = rows.iter().map(|row| row.text.as_ref()).collect();
        log!(
            "browser: command bar commands only \"{text}\": {}",
            names.join(", ")
        );
        self.asked = text.clone();
        self.set_rows(text, rows, window, cx);
    }

    fn leave_commands(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(by) = self.commands.take() else {
            return false;
        };
        log!("browser: command bar leaves commands");
        let placeholder = self.search_placeholder();
        self.input.update(cx, |input, cx| {
            input.set_placeholder(placeholder.into(), cx)
        });
        let text = format!("{by}{}", self.input.read(cx).text());
        self.input.update(cx, |input, cx| {
            input.set_text(text.clone().into(), by.len(), window, cx)
        });
        self.ask_for(text, window, cx);
        true
    }

    fn ask_for(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        self.keep_asked(text, window, cx);
        if !self.asked.is_empty() {
            self.answers_here(window, cx);
            let site = self.site.as_ref().map(|site| site.keyword.as_str());
            self.host.suggest(site, &self.asked, false);
        }
    }

    fn keep_asked(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        self.asked = text;
        self.asked_at = Instant::now();
        self.complete = false;
        self.completion.clear();
        let rows = if self.asked.is_empty() {
            self.tab_rows()
        } else {
            Vec::new()
        };
        self.set_rows(String::new(), rows, window, cx);
    }

    fn request(&self) -> String {
        match &self.site {
            Some(site) => format!("{} {}", site.keyword, self.asked),
            None => self.asked.clone(),
        }
    }

    fn enter_site(
        &mut self,
        keyword: String,
        name: SharedString,
        word: String,
        query: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        log!("browser: command bar site search {keyword} by tab");
        let spoken = format!("Search {name}").into();
        self.input.update(cx, |input, cx| {
            input.set_placeholder(SITE_PLACEHOLDER.into(), cx);
            input.set_spoken(Some(spoken), cx);
        });
        self.site = Some(Site {
            keyword,
            name,
            word,
        });
        self.completion.clear();
        let caret = query.len();
        self.input.update(cx, |input, cx| {
            input.set_text(query.into(), caret, window, cx)
        });
        cx.notify();
    }

    fn leave_site(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(site) = self.site_left(cx) else {
            return false;
        };
        log!("browser: command bar leaves site search");
        let typed = self.input.read(cx).text().to_string();
        let space = if typed.is_empty() { "" } else { " " };
        let prefix = format!("{}{space}", site.word);
        let text = format!("{prefix}{typed}");
        self.input.update(cx, |input, cx| {
            input.set_text(text.into(), prefix.len(), window, cx)
        });
        cx.notify();
        true
    }

    fn as_opened(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.page.clone();
        self.asked = text.clone();
        self.asked_at = Instant::now();
        self.complete = false;
        self.completion.clear();
        self.before = (text.len(), 0);
        let rows = if text.is_empty() {
            self.tab_rows()
        } else {
            Vec::new()
        };
        self.set_rows(String::new(), rows, window, cx);
        self.input
            .update(cx, |input, cx| input.reset(text.into(), window, cx));
        self.host.suggest(None, "", false);
    }

    fn site_left(&mut self, cx: &mut Context<Self>) -> Option<Site> {
        let site = self.site.take()?;
        let placeholder = self.search_placeholder();
        self.input.update(cx, |input, cx| {
            input.set_placeholder(placeholder.into(), cx);
            input.set_spoken(None, cx);
        });
        Some(site)
    }

    fn enter_site_or_next(&mut self, _: &EnterSite, window: &mut Window, cx: &mut Context<Self>) {
        if self.leave_ask(window, cx) {
            return;
        }
        if self.surface == Surface::InPlace && self.task_agents.is_none() {
            return;
        }
        let empty = self.input.read(cx).text().is_empty();
        if empty
            && self.task_agents.is_none()
            && self.site.is_none()
            && self.commands.is_none()
            && self.lists_commands()
        {
            return self.enter_commands("", window, cx);
        }
        let hint = self
            .chosen()
            .filter(|row| !row.keyword.is_empty() && self.site.is_none());
        if let Some((keyword, name)) = hint.map(|row| (row.keyword.clone(), row.site.clone())) {
            let typed = self.typed(cx);
            let (word, query) = typed
                .split_once(char::is_whitespace)
                .map_or((typed.as_str(), ""), |(word, rest)| {
                    (word, rest.trim_start())
                });
            let (word, query) = (word.to_string(), query.to_string());
            return self.enter_site(keyword, name, word, query, window, cx);
        }
        if self.may_ask(cx) {
            return self.enter_ask(window, cx);
        }
        self.select_next(true, window, cx);
    }

    fn leave_site_or_previous(
        &mut self,
        _: &LeaveSite,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.leave_site(window, cx)
            && !self.leave_commands(window, cx)
            && !self.leave_ask(window, cx)
        {
            self.select_next(false, window, cx);
        }
    }

    fn leave_at_start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.input.read(cx).selection() != (0..0) {
            return;
        }
        if self.unpick_last(cx) {
            return cx.stop_propagation();
        }
        if self.leave_site(window, cx)
            || self.leave_commands(window, cx)
            || self.leave_ask(window, cx)
        {
            cx.stop_propagation();
        }
    }

    fn learned_agents(&self, cx: &App) -> Option<TaskAgents> {
        (!self.private())
            .then(|| self.host.task_agents(cx))
            .flatten()
    }

    fn private(&self) -> bool {
        (self.rests_private).unwrap_or_else(|| self.host.over_private())
    }

    fn may_ask(&self, _: &App) -> bool {
        self.task_agents.is_some()
            && self.lists_commands()
            && self.site.is_none()
            && self.commands.is_none()
            && self.ask.is_none()
    }

    fn offers_ask(&self, cx: &App) -> bool {
        self.agents_ready() && self.may_ask(cx)
    }

    fn agents_ready(&self) -> bool {
        (self.task_agents.as_ref()).is_some_and(|agents| !agents.known || !agents.agents.is_empty())
    }

    fn search_placeholder(&self) -> &'static str {
        PLACEHOLDER_TEXT
    }

    fn enter_ask(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        log!("browser: command bar asks an agent");
        let typed = self.typed(cx);
        let last = self.host.composer_last(cx);
        let picked = Picked::default();
        self.picks_height.set(0.);
        self.ask = Some(Ask {
            tier: last.tier,
            model: last.model,
            effort: last.effort,
            picked,
            picks: Default::default(),
            picks_watch: None,
            held: None,
            pastes: crate::pastes::Pastes::default(),
        });
        self.completion.clear();
        self.asked = typed.clone();
        let caret = typed.len();
        self.input.update(cx, |input, cx| {
            input.set_text(typed.into(), caret, window, cx)
        });
        self.show_placeholder(cx);
        self.ask_shown(true, cx);
        self.log_agents();
        self.set_rows(String::new(), Vec::new(), window, cx);
        self.suggested = self.asked.clone();
    }

    fn log_agents(&self) {
        let agents = self.task_agents.clone().unwrap_or_default();
        let names: Vec<&str> = agents
            .agents
            .iter()
            .map(|agent| agent.name.as_ref())
            .collect();
        log!("browser: command bar agents: {}", names.join(", "));
    }

    fn composer_assistant(&self) -> Option<&TaskAgent> {
        let picked = self.ask.as_ref().and_then(|ask| ask.model.as_ref());
        starts_on(self.task_agents.as_ref()?, picked)
    }

    fn model_chip(&self) -> (Option<crate::shell::MakerMark>, String) {
        if let Some(agent) = self.composer_assistant() {
            let model = self.composer_model().unwrap_or_default();
            return (crate::model_menu::mark(agent), model_words(agent, &model));
        }
        let picked = self.ask.as_ref().and_then(|ask| ask.model.as_ref());
        (self.task_agents.as_ref()).map_or((None, SIGN_IN.to_string()), |agents| {
            crate::model_menu::sign_in_words(agents, picked)
        })
    }

    fn show_placeholder(&self, cx: &mut App) {
        let placeholder: SharedString = match self.ask.is_some() {
            true => ASK_PLACEHOLDER.into(),
            false => self.search_placeholder().into(),
        };
        self.input
            .update(cx, |input, cx| input.set_placeholder(placeholder, cx));
    }

    fn composer_model(&self) -> Option<String> {
        let agent = self.composer_assistant()?;
        let picked = self.ask.as_ref().and_then(|ask| ask.model.as_ref());
        Some(next_model(picked, agent))
    }

    fn leave_ask(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.end_ask(cx) {
            return false;
        }
        log!("browser: command bar leaves the ask");
        let text = self.input.read(cx).text().to_string();
        self.keep_asked(text, window, cx);
        true
    }

    fn empty_at_rest(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.input.read(cx).text().is_empty() {
            return;
        }
        self.asked.clear();
        self.completion.clear();
        self.input
            .update(cx, |input, cx| input.set_text("".into(), 0, window, cx));
        self.set_rows(String::new(), Vec::new(), window, cx);
    }

    fn end_ask(&mut self, cx: &mut App) -> bool {
        if self.ask.take().is_none() {
            return false;
        }
        self.show_placeholder(cx);
        self.ask_shown(false, cx);
        true
    }

    fn ask_shown(&self, shown: bool, cx: &mut App) {
        let rows = shown.then_some(crate::tokens::command_bar::COMPOSER_ROWS as usize);
        self.input.update(cx, |input, cx| {
            input.set_multi_line(rows, cx);
            input.set_keeps_pastes(shown);
        });
        match self.surface {
            Surface::Window => self.host.asking(shown, cx),
            Surface::InPlace if shown => self.host.look_for_agents(cx),
            Surface::InPlace => {}
        }
    }

    fn run_ask(&mut self, by: By, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ask) = self.ask.as_ref() else { return };
        let files = Picked {
            pages: ask.pastes.pages(),
            ..ask.picked.clone()
        };
        let (tier, effort) = (ask.tier, ask.effort);
        let asked = ask.pastes.message(self.input.read(cx).text().trim());
        let pictures = ask.pastes.pictures();
        if asked.is_empty() && pictures.is_empty() {
            return;
        }
        if let Some(agent) = self.signs_in() {
            log!("browser: command bar signs in to {agent}");
            return self.host.sign_in(&agent, cx);
        }
        let (Some(agent), Some(model)) = (self.composer_assistant(), self.composer_model()) else {
            return self.hold_ask(by, window, cx);
        };
        let id = agent.id.clone();
        let picked = ask_model_on(self.ask.as_ref(), &id);
        let effort = effort.filter(|level| agent.efforts(&model).contains(level));
        let model = picked.then_some(model);
        log!("browser: command bar runs a task on {id}");
        let tabs = (self.ask.as_mut()).map(|ask| ask.picks.take());
        let tabs = tabs.unwrap_or_default();
        self.ask = None;
        self.input
            .update(cx, |input, cx| input.set_multi_line(None, cx));
        self.closed(Close::new(Why::Chosen, by));
        if self.surface == Surface::Window {
            return self
                .host
                .run_task(&id, &asked, tier, model, effort, files, tabs, pictures, cx);
        }
        self.show_placeholder(cx);
        self.asked.clear();
        self.input
            .update(cx, |input, cx| input.set_text("".into(), 0, window, cx));
        self.set_rows(String::new(), Vec::new(), window, cx);
        self.host
            .run_task_at_rest(&id, &asked, tier, model, effort, files, tabs, pictures, cx);
    }

    fn kept(&mut self, _: Entity<TextInput>, kept: &text_input::Kept, cx: &mut Context<Self>) {
        let takes = self.composer_assistant().is_none_or(|agent| {
            crate::agents::provider::caps(&agent.id).is_some_and(|caps| caps.images_in)
        });
        let Some(ask) = self.ask.as_mut() else { return };
        let said = match kept {
            text_input::Kept::Long(text) => Some(ask.pastes.add_text(text.clone())),
            text_input::Kept::Images(offered) => ask.pastes.add_images(offered.clone(), takes),
        };
        if said.is_some() {
            self.paste_said = said;
        }
        cx.notify();
    }

    fn paste_chips(&self, inks: choices::Inks, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let Some(ask) = &self.ask else {
            return Vec::new();
        };
        let mut held: Vec<AnyElement> = (ask.pastes.chips().iter().enumerate())
            .map(|(at, chip)| {
                let expand = (!chip.image).then(|| -> choices::Click {
                    Box::new(
                        cx.listener(move |bar, _, window, cx| bar.expand_paste(at, window, cx)),
                    )
                });
                let remove: choices::Click = Box::new(cx.listener(move |bar, _, _, cx| {
                    let Some(ask) = bar.ask.as_mut() else { return };
                    bar.paste_said = ask.pastes.remove(at);
                    cx.notify();
                }));
                choices::paste_chip(
                    inks,
                    self.a11y,
                    ("composer-paste", at),
                    chip,
                    expand,
                    remove,
                )
            })
            .collect();
        held.extend((ask.pastes.hint()).map(|hint| choices::paste_hint(inks, self.a11y, hint)));
        held
    }

    fn expand_paste(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.input.read(cx).text().to_string();
        let Some(text) = (self.ask.as_mut()).and_then(|ask| ask.pastes.expand(at, &typed)) else {
            return;
        };
        let caret = text.len();
        self.input.update(cx, |input, cx| {
            input.set_text(text.into(), caret, window, cx)
        });
        window.focus(&self.input.focus_handle(cx), cx);
        cx.notify();
    }

    fn fold_paste(&mut self, _: &text_input::Undo, window: &mut Window, cx: &mut Context<Self>) {
        let now = self.input.read(cx).text().to_string();
        let Some(before) = (self.ask.as_mut()).and_then(|ask| ask.pastes.fold(&now)) else {
            return;
        };
        cx.stop_propagation();
        let caret = before.len();
        self.input.update(cx, |input, cx| {
            input.set_text(before.into(), caret, window, cx)
        });
        cx.notify();
    }

    fn hold_ask(&mut self, by: By, window: &mut Window, cx: &mut Context<Self>) {
        let unknown = (self.task_agents.as_ref()).is_some_and(|agents| !agents.known);
        let Some(ask) = self.ask.as_mut().filter(|_| unknown) else {
            return self.model_menu(window, cx);
        };
        let (held, learned) = futures::channel::oneshot::channel();
        ask.held = Some(held);
        log!("browser: command bar holds ↩ until the agents are learned");
        cx.spawn_in(window, async move |bar, cx| {
            if learned.await.is_ok() {
                _ = bar.update_in(cx, |bar, window, cx| bar.run_ask(by, window, cx));
            }
        })
        .detach();
    }

    fn learned(&mut self, agents: Option<TaskAgents>) {
        self.task_agents = agents;
        if (self.task_agents.as_ref()).is_some_and(|agents| agents.known)
            && let Some(held) = self.ask.as_mut().and_then(|ask| ask.held.take())
        {
            _ = held.send(());
        }
    }

    fn effort_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ask) = &self.ask else { return };
        let Some(agent) = self.composer_assistant() else {
            return;
        };
        let model = self.composer_model().unwrap_or_default();
        let default = effort_default_on(agent, &model);
        let (levels, items) = effort_choices(agent.efforts(&model), default, ask.effort);
        if levels.is_empty() {
            return;
        }
        let bar = cx.entity().downgrade();
        let chosen = Box::new(
            move |closed: crate::menu::Closed, _: &mut Window, cx: &mut App| {
                let picked = closed.chosen().and_then(|item| levels.get(item).copied());
                let closed = |bar: &mut Self, cx: &mut Context<Self>| {
                    bar.menu_closed(cx);
                    picked.map(|level| bar.pick_effort(level, cx));
                };
                bar.update(cx, closed).ok();
            },
        );
        self.show_choices(EFFORT, items, chosen, window, cx);
    }

    fn pick_effort(&mut self, level: Option<&'static str>, cx: &mut Context<Self>) {
        let Some(ask) = &mut self.ask else { return };
        ask.effort = level;
        log!("browser: composer effort {}", level.unwrap_or("default"));
        cx.notify();
    }

    fn effort_words(&self) -> Option<SharedString> {
        let ask = self.ask.as_ref()?;
        let (agent, model) = (self.composer_assistant()?, self.composer_model()?);
        let levels = agent.efforts(&model);
        if levels.is_empty() {
            return None;
        }
        let default = effort_default_on(agent, &model);
        Some(effort_words(levels, default, ask.effort).into())
    }

    fn add_rows(&self, searched: bool, cx: &mut Context<Self>) -> Vec<crate::plus::Row> {
        let bar = cx.entity().downgrade();
        let tabs = crate::plus::Tabs {
            tabs: self.tabs.clone(),
            picked: Rc::new(move |tab, cx| {
                bar.update(cx, |bar, cx| bar.add_page(tab, cx)).ok();
            }),
        };
        let bar = cx.entity().downgrade();
        let added = (self.host.files_available(cx)).then(|| {
            Rc::new(move |paths, cx: &mut App| {
                bar.update(cx, |bar, cx| bar.added(paths, cx)).ok();
            }) as crate::plus::Added
        });
        crate::plus::rows(Some(tabs), added, searched)
    }

    fn add_page(&mut self, tab: shell::BarTab, cx: &mut Context<Self>) {
        let Some(ask) = &mut self.ask else { return };
        let (title, site) = crate::plus::titled(&tab);
        ask.pastes.add_page(title, site, tab.url.to_string());
        log!("browser: composer pages {}", ask.pastes.pages().len());
        cx.notify();
    }

    fn open_at_menu(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let bar = cx.entity().downgrade();
        let first: Rc<dyn Fn(&mut Window, &mut App)> = Rc::new(move |window, cx| {
            bar.update(cx, |bar, cx| bar.take_at(at, window, cx)).ok();
        });
        let rows = crate::plus::after(self.add_rows(true, cx), first);
        let view = cx.entity_id();
        self.plus.open(rows, view, CHOICES_MENU_DROP, window, cx);
    }

    fn take_at(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let mut text = self.input.read(cx).text().to_string();
        if !(text.get(at..)).is_some_and(|rest| rest.starts_with(crate::plus::AT_SIGNS)) {
            return;
        }
        text.remove(at);
        self.input
            .update(cx, |input, cx| input.set_text(text.into(), at, window, cx));
    }

    #[cfg(test)]
    pub fn open_add_menu_for_test(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.ask.is_none() {
            return;
        }
        let rows = self.add_rows(false, cx);
        let view = cx.entity_id();
        self.plus.open(rows, view, CHOICES_MENU_DROP, window, cx);
    }

    fn added(&mut self, paths: Vec<std::path::PathBuf>, cx: &mut Context<Self>) {
        if self.surface == Surface::Window && self.ask.is_some() {
            self.host.take_keyboard();
        }
        let Some(ask) = &mut self.ask else { return };
        for path in paths {
            if path.is_dir() {
                match granted(&path) {
                    Some(folder) => {
                        ask.picked.folder = Some(folder);
                        log!("browser: composer folder granted");
                    }
                    None => log!("browser: composer folder refused"),
                }
            } else if path.is_file() && !ask.picked.files.contains(&path) {
                ask.picked.files.push(path);
            }
        }
        log!("browser: composer files {}", ask.picked.files.len());
        cx.notify();
    }

    fn files_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ask) = &self.ask else { return };
        let files = ask.picked.files.clone();
        let items = (files.iter())
            .map(|file| MenuEntry {
                checked: true,
                ..MenuEntry::named(task_files::shown_name(file), true)
            })
            .collect();
        let bar = cx.entity().downgrade();
        let chosen = Box::new(
            move |closed: crate::menu::Closed, _: &mut Window, cx: &mut App| {
                let file = closed.chosen().and_then(|at| files.get(at).cloned());
                let closed = |bar: &mut Self, cx: &mut Context<Self>| {
                    bar.menu_closed(cx);
                    let (Some(file), Some(ask)) = (file, &mut bar.ask) else {
                        return;
                    };
                    ask.picked.files.retain(|each| *each != file);
                    log!("browser: composer files {}", ask.picked.files.len());
                };
                bar.update(cx, closed).ok();
            },
        );
        self.show_choices(FILES, items, chosen, window, cx);
    }

    fn folder_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !(self.ask.as_ref()).is_some_and(|ask| ask.picked.folder.is_some()) {
            return;
        }
        let items = vec![MenuEntry::new(files_words::REVOKE, true)];
        let bar = cx.entity().downgrade();
        let chosen = Box::new(
            move |closed: crate::menu::Closed, _: &mut Window, cx: &mut App| {
                let revoked = closed.chosen() == Some(0);
                let closed = |bar: &mut Self, cx: &mut Context<Self>| {
                    bar.menu_closed(cx);
                    if let (true, Some(ask)) = (revoked, &mut bar.ask) {
                        ask.picked.folder = None;
                        log!("browser: composer folder revoked");
                    }
                };
                bar.update(cx, closed).ok();
            },
        );
        self.show_choices(FOLDER, items, chosen, window, cx);
    }

    fn level_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ask) = &self.ask else { return };
        let (tiers, items) = level_choices(ask.tier);
        let bar = cx.entity().downgrade();
        let chosen = Box::new(
            move |closed: crate::menu::Closed, _: &mut Window, cx: &mut App| {
                let tier = closed.chosen().and_then(|item| tiers.get(item).copied());
                let closed = |bar: &mut Self, cx: &mut Context<Self>| {
                    bar.menu_closed(cx);
                    tier.map(|tier| bar.pick_tier(tier, cx));
                };
                bar.update(cx, closed).ok();
            },
        );
        self.show_choices(LEVEL, items, chosen, window, cx);
    }

    fn pick_tier(&mut self, tier: Tier, cx: &mut Context<Self>) {
        let Some(ask) = &mut self.ask else { return };
        ask.tier = tier;
        log!("browser: composer level {}", tier.label());
        cx.notify();
    }

    fn signs_in(&self) -> Option<SharedString> {
        if self.composer_assistant().is_some() {
            return None;
        }
        let agents = self.task_agents.as_ref()?;
        let picked = self.ask.as_ref().and_then(|ask| ask.model.as_ref());
        crate::model_menu::named(agents, picked)
            .filter(|id| agents.signed_out.iter().any(|(each, _)| each == id))
    }

    fn model_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let agents = self.task_agents.clone().unwrap_or_default();
        let picked = self.ask.as_ref().and_then(|ask| ask.model.as_ref());
        let (items, picks) = model_choices(&agents, picked, true);
        let bar = cx.entity().downgrade();
        let chosen = Box::new(
            move |closed: crate::menu::Closed, _: &mut Window, cx: &mut App| {
                let pick = closed.chosen().and_then(|item| picks.get(item).cloned());
                let closed = |bar: &mut Self, cx: &mut Context<Self>| {
                    bar.menu_closed(cx);
                    pick.map(|pick| bar.pick_model(pick, cx));
                };
                bar.update(cx, closed).ok();
            },
        );
        self.show_choices(MODEL, items, chosen, window, cx);
    }

    fn pick_model(&mut self, pick: ModelPick, cx: &mut Context<Self>) {
        match pick {
            ModelPick::Model(agent, id) => {
                let Some(ask) = &mut self.ask else { return };
                log!("browser: composer model picked");
                ask.model = Some((agent, id));
                self.show_placeholder(cx);
                cx.notify();
            }
            ModelPick::SignIn(agent) => self.host.sign_in(&agent, cx),
            ModelPick::Settings => {
                self.end_ask(cx);
                self.close(Close::new(Why::Chosen, By::Pointer));
                self.host.set_up_agents(cx);
            }
            ModelPick::Nothing => {}
        }
    }

    fn show_choices(
        &mut self,
        id: &'static str,
        items: Vec<MenuEntry>,
        chosen: text_input::Chosen,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let trigger = match id {
            FILES => self.files_at.get(),
            FOLDER => self.folder_at.get(),
            LEVEL => self.level_at.get(),
            EFFORT => self.effort_at.get(),
            _ => self.model_at.get(),
        };
        let (Some(trigger), Some(menu)) = (trigger, cx.try_global::<crate::menu::EntriesMenu>())
        else {
            return;
        };
        let menu = menu.0.clone();
        self.menu_open = Some(id);
        cx.notify();
        let at = point(trigger.left(), trigger.bottom() + px(CHOICES_MENU_DROP));
        menu(items, at, false, window, chosen, cx);
    }

    fn menu_closed(&mut self, cx: &mut Context<Self>) {
        self.menu_open = None;
        cx.notify();
    }

    fn typed_url(&self, text: &str) -> Option<String> {
        match &self.site {
            _ if self.lists_own() || self.commands.is_some() => None,
            _ if self.ask.is_some() => None,
            Some(site) => self.host.search_url(Some(&site.keyword), text),
            None => self.host.typed_url(text),
        }
    }

    fn show_completion(&mut self, completion: String, window: &mut Window, cx: &mut Context<Self>) {
        if completion == self.completion {
            return;
        }
        self.completion = completion;
        log!(
            "browser: command bar completes \"{}\" with \"{}\"",
            self.asked,
            self.completion
        );
        let text = format!("{}{}", self.asked, self.completion);
        let typed = self.asked.len();
        self.input.update(cx, |input, cx| {
            input.complete(text.into(), typed, window, cx)
        });
    }

    fn update_completion(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = self.input.read(cx);
        let (typed, end) = (self.asked.len(), self.asked.len() + self.completion.len());
        let selection = if self.completion.is_empty() {
            end..end
        } else {
            typed..end
        };
        if input.composing()
            || input.text() != format!("{}{}", self.asked, self.completion)
            || input.selection() != selection
        {
            return;
        }
        let completion = match self.selected {
            _ if !self.complete => String::new(),
            0 if self.suggested != self.asked => self.completion.clone(),
            0 => self
                .rows
                .first()
                .map(|row| row.completion.clone())
                .unwrap_or_default(),
            _ => String::new(),
        };
        self.show_completion(completion, window, cx);
    }

    fn setting_rows(&self, text: &str) -> Vec<Suggestion> {
        let Some(index) = &self.settings_index else {
            return Vec::new();
        };
        if text.trim().chars().count() < 3 {
            return Vec::new();
        }
        let rows: Vec<Suggestion> = settings_search::named(text, index)
            .into_iter()
            .map(|at| &index[at])
            .filter(|entry| entry.section != Section::Shortcuts)
            .take(SETTINGS_SHOWN)
            .map(|entry| Suggestion {
                text: format!("{} — Settings", entry.name).into(),
                setting: Some((entry.section, entry.name.clone())),
                ..Suggestion::default()
            })
            .collect();
        if !rows.is_empty() {
            let names: Vec<&str> = rows.iter().map(|row| row.text.as_ref()).collect();
            log!(
                "browser: command bar settings \"{text}\": {}",
                names.join(", ")
            );
        }
        rows
    }

    fn with_commands(&self, text: &str, rows: Vec<Suggestion>, cx: &App) -> Vec<Suggestion> {
        if matches!(self.target, Target::Beside(_)) || text.trim().is_empty() {
            return rows;
        }
        let commands = self.host.commands(text, cx);
        let settings = self.setting_rows(text);
        if commands.is_empty() && settings.is_empty() {
            return rows;
        }
        let names: Vec<&str> = commands
            .iter()
            .map(|command| command.name.as_ref())
            .collect();
        log!(
            "browser: command bar commands \"{text}\": {}",
            names.join(", ")
        );
        let completes = rows.first().is_some_and(|row| !row.completion.is_empty());
        let strong = !completes && text.trim().chars().count() >= 3;
        let mut commands = commands.into_iter().peekable();
        let mut rows = rows.into_iter();
        let mut merged = Vec::with_capacity(shell::BAR_ROWS + 1);
        let first = |command: &shell::BarCommand| strong && command.matched >= Match::Word;
        let early = |command: &shell::BarCommand| strong && command.matched >= Match::Keyword;
        merged.extend(commands.next_if(first).map(Suggestion::from));
        merged.extend(rows.next());
        while let Some(command) = commands.next_if(early) {
            merged.push(command.into());
        }
        merged.extend(settings);
        merged.extend(rows);
        merged.extend(commands.map(Suggestion::from));
        merged
    }

    fn place(&self, rows: &mut [Suggestion], address: Option<&str>, cx: &App) {
        let now = self.host.now();
        let reopens = !matches!(self.target, Target::Beside(_));
        for row in rows {
            if row.named() || row.search || row.task.is_some() || row.tab != 0 {
                continue;
            }
            let here = |url: &SharedString| **url == *row.url;
            let open = self.tabs.iter().any(|tab| here(&tab.url)) || self.shown.iter().any(here);
            let reopenable = reopens
                && !open
                && !row.new_document
                && row.computer.is_empty()
                && address != Some(row.url.as_str());
            let archived = reopenable
                .then(|| self.host.archived(&row.url, cx))
                .flatten();
            if let Some((id, closed)) = archived {
                row.archived = id;
                row.closed = format!("Closed {} · Reopen", day_said(closed, now)).into();
            } else if row.last_visit > 0 {
                let visited = day_said(row.last_visit as f64 / 1000., now);
                row.visited = format!("Visited {visited}").into();
            }
        }
    }

    fn end(&self, row: &Suggestion) -> Option<(SharedString, Option<&'static str>)> {
        if row.tab != 0 {
            let action = match self.target {
                Target::Beside(_) => "Add to Split View",
                _ => "Switch to Tab",
            };
            return Some((action.into(), Some("icons/arrow-right.svg")));
        }
        if row.archived != 0 {
            return Some((row.closed.clone(), Some("icons/rotate-ccw.svg")));
        }
        (!row.visited.is_empty()).then(|| (row.visited.clone(), None))
    }

    fn take_open_tabs(
        &self,
        text: &str,
        rows: &mut Vec<Suggestion>,
    ) -> (Option<Suggestion>, Vec<Suggestion>) {
        let first = rows.first();
        let typed = text.trim().to_lowercase();
        let address = typed.contains(['.', ':', '/']);
        if let Some(first) = first.filter(|row| !row.completion.is_empty() || address) {
            let at_page = |tab: &&shell::BarTab| *tab.url == *first.url && !self.is_shown(tab.tab);
            let Some(open) = self.tabs.iter().find(at_page) else {
                return (None, Vec::new());
            };
            let id = open.tab;
            if first.completion.is_empty() {
                log!("browser: command bar puts tab {id} second");
                rows.retain(|row| row.tab != id);
                return (None, vec![open.clone().into()]);
            }
            log!("browser: command bar puts tab {id} first");
            rows[0].tab = id;
            let mut at = 0;
            rows.retain(|row| {
                at += 1;
                at == 1 || row.tab != id
            });
            return (None, Vec::new());
        }
        if address || typed.chars().count() < 2 {
            return (None, Vec::new());
        }
        let named = |tab: &&shell::BarTab| !self.is_shown(tab.tab) && names_tab(tab, &typed);
        let mut named: Vec<&shell::BarTab> = self.tabs.iter().filter(named).collect();
        named.sort_by_cached_key(|tab| {
            let prefix = tab.renamed && tab.title.to_lowercase().starts_with(&typed);
            (!prefix, std::cmp::Reverse(tab.switched.to_bits()))
        });
        named.truncate(TABS_RISEN);
        let mut risen: Vec<Suggestion> = named
            .into_iter()
            .map(|tab| match rows.iter().position(|row| row.tab == tab.tab) {
                Some(at) => rows.remove(at),
                None => tab.clone().into(),
            })
            .collect();
        if risen.is_empty() {
            return (None, risen);
        }
        let mut open = risen.remove(0);
        if let Some(first) = rows.first_mut().filter(|row| !row.keyword.is_empty()) {
            open.keyword = std::mem::take(&mut first.keyword);
            open.site = std::mem::take(&mut first.site);
        }
        log!("browser: command bar puts tab {} first", open.tab);
        (Some(open), risen)
    }

    fn take_other_tabs(
        &self,
        text: &str,
        others: &[OtherTab],
        rows: &mut Vec<Suggestion>,
    ) -> Vec<Suggestion> {
        let typed = text.trim().to_lowercase();
        if typed.contains(['.', ':', '/']) || typed.chars().count() < 2 {
            return Vec::new();
        }
        let first = rows.first().map(|row| row.url.clone());
        let mut taken: Vec<Suggestion> = Vec::new();
        for other in others {
            if taken.len() == OTHER_TABS_SHOWN {
                break;
            }
            let here = |url: &SharedString| **url == *other.url;
            if first.as_deref() == Some(&*other.url)
                || self.tabs.iter().any(|tab| here(&tab.url))
                || self.shown.iter().any(here)
                || taken.iter().any(|row| row.url == *other.url)
                || !names_page(&other.title, &other.url, &typed)
            {
                continue;
            }
            rows.retain(|row| row.named() || row.tab != 0 || row.url != *other.url);
            taken.push(Suggestion {
                url: other.url.to_string(),
                text: other.title.clone(),
                detail: site_host(&other.url).unwrap_or_default().into(),
                computer: other.computer.clone(),
                ..Suggestion::default()
            });
        }
        if !taken.is_empty() {
            let listed: Vec<String> = (taken.iter())
                .map(|row| format!("{} on {}", row.url, row.computer))
                .collect();
            log!(
                "browser: command bar lists other computers' tabs: {}",
                listed.join(", ")
            );
        }
        taken
    }

    fn is_shown(&self, tab: u64) -> bool {
        matches!(self.target, Target::Tab(shown) | Target::Beside(shown) if shown == tab)
    }

    fn set_rows(
        &mut self,
        text: String,
        rows: Vec<Suggestion>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tipped = |rows: &[Suggestion]| {
            let row = rows.get(self.tipped?).filter(|row| row.removable)?;
            Some(row.url.clone())
        };
        if self.tipped.is_some() && tipped(&self.rows) != tipped(&rows) {
            self.end_tip(cx);
        }
        let rows = self.with_thread_row(rows, cx);
        let selected = self
            .rows
            .get(self.selected)
            .filter(|_| text == self.suggested);
        self.selected = match selected {
            Some(old) => rows
                .iter()
                .position(|row| {
                    row.url == old.url
                        && row.command == old.command
                        && row.setting == old.setting
                        && row.task == old.task
                })
                .unwrap_or(self.selected.min(rows.len().saturating_sub(1))),
            None => 0,
        };
        self.rows = rows;
        self.suggested = text;
        if self.surface == Surface::Window {
            self.host.set_height(self.drawn_height(cx));
        }
        self.scroll.scroll_to_item(self.selected);
        for row in self.rows.iter().filter(|row| row.icon() == Icon::Favicon) {
            if !self.favicons.contains_key(&row.url) {
                self.favicons.insert(row.url.clone(), None);
                self.host.page_favicon(&row.url);
            }
        }
        self.update_completion(window, cx);
        cx.notify();
    }

    fn drawn_height(&self, cx: &App) -> f32 {
        let rows = self.rows.len();
        let foot = match self.ask.is_some() {
            true => self.picks_height.get() + CHOICES_HEIGHT + self.input.read(cx).grown(),
            false => 0.,
        };
        foot + match (self.surface, self.over_field) {
            (Surface::InPlace, _) => height(rows) - HEIGHT + REST_HEIGHT,
            (_, true) => field_height(rows),
            (_, false) => height(rows),
        }
    }

    fn with_thread_row(&self, mut rows: Vec<Suggestion>, _: &App) -> Vec<Suggestion> {
        rows.retain(|row| !row.starts_thread());
        rows
    }

    fn chosen(&self) -> Option<&Suggestion> {
        let current =
            self.ask.is_some() || self.suggested == self.asked || !self.completion.is_empty();
        self.rows.get(self.selected).filter(|_| current)
    }

    fn typed(&self, cx: &App) -> String {
        let input = self.input.read(cx);
        let completing = !self.completion.is_empty()
            && input.selection() == (self.asked.len()..input.text().len());
        let typed = if completing {
            self.asked.as_str()
        } else {
            input.text()
        };
        typed.trim().to_string()
    }

    fn go(&mut self, _: &Go, window: &mut Window, cx: &mut Context<Self>) {
        if !dismissal::submits([&self.input], cx) {
            return;
        }
        if self.ask.is_some() {
            return self.run_ask(By::Keyboard, window, cx);
        }
        let text = self.input.read(cx).text().trim().to_string();
        if !text.is_empty() {
            log!("browser: command bar typed {text}");
        }
        if let Target::Tab(tab) = self.target
            && !self.page.is_empty()
            && text == self.page
            && self.chosen().is_none_or(|row| row.url == self.page)
        {
            log!("browser: command bar reloads tab {tab}");
            let users = !self.host.agents_page(cx);
            self.close(Close::new(Why::Chosen, By::Keyboard));
            self.host.reload(tab);
            if users {
                self.host.focus_page();
            }
            return;
        }
        if self.chosen().is_some_and(Suggestion::starts_thread) {
            return self.enter_ask(window, cx);
        }
        if self.chosen().is_some() {
            self.take(self.selected, By::Keyboard, cx);
            return;
        }
        if let Some(url) = self.typed_url(&text).filter(|_| !text.is_empty()) {
            self.go_to(&url, By::Keyboard, cx);
        }
    }

    fn paste_and_go(&mut self, _: &PasteAndGo, _: &mut Window, cx: &mut Context<Self>) {
        pasted(cx, |bar, text, cx| {
            if let Some(url) = bar.typed_url(text) {
                bar.go_to_typed(&url, text, By::Keyboard, cx);
            }
        });
    }

    fn paste_and_search(&mut self, _: &PasteAndSearch, _: &mut Window, cx: &mut Context<Self>) {
        if self.lists_own() || self.commands.is_some() || self.ask.is_some() {
            return;
        }
        let site = self.site.as_ref().map(|site| site.keyword.clone());
        pasted(cx, move |bar, text, cx| {
            if let Some(url) = bar.host.search_url(site.as_deref(), text) {
                bar.go_to(&url, By::Keyboard, cx);
            }
        });
    }

    fn go_to(&self, url: &str, by: By, cx: &mut App) {
        self.go_to_typed(url, &self.typed(cx), by, cx);
    }

    fn go_to_typed(&self, url: &str, typed: &str, by: By, cx: &mut App) {
        log!("browser: command bar go {url}");
        let users = !self.host.agents_page(cx);
        self.show_page(url, typed, cx);
        self.close(Close::new(Why::Chosen, by));
        if users {
            self.host.focus_page();
        }
    }

    fn go_behind(&mut self, _: &GoBehind, window: &mut Window, cx: &mut Context<Self>) {
        if self.takes_in_place() {
            return self.go(&Go, window, cx);
        }
        if let Some(url) = self.return_url(cx) {
            log!("browser: command bar behind {url}");
            self.host.open_tab(&url, &self.typed(cx), true);
        }
    }

    fn takes_in_place(&self) -> bool {
        let command = self.chosen().is_some_and(Suggestion::named);
        command
            || self.ask.is_some()
            || matches!(self.target, Target::Beside(_))
            || self.lists_own()
    }

    fn return_url(&self, cx: &App) -> Option<String> {
        let text = self.input.read(cx).text().trim().to_string();
        match self.chosen() {
            Some(row) => Some(row.url.clone()),
            None if text.is_empty() => None,
            None => self.typed_url(&text),
        }
    }

    fn go_window(&mut self, _: &GoWindow, window: &mut Window, cx: &mut Context<Self>) {
        if self.takes_in_place() {
            return self.go(&Go, window, cx);
        }
        if let Some(url) = self.return_url(cx) {
            self.go_to_window(&url, cx);
        }
    }

    fn go_to_window(&self, url: &str, cx: &mut App) {
        log!("browser: command bar window {url}");
        self.close(Close::new(Why::Chosen, By::Keyboard));
        self.host.open_window(url, &self.typed(cx), cx);
    }

    fn dot_com(&self, cx: &App) -> Option<String> {
        let typed = self.typed(cx);
        let word = !typed.is_empty() && typed.chars().all(|c| c.is_alphanumeric() || c == '-');
        let word = word && self.site.is_none() && self.commands.is_none() && self.ask.is_none();
        let word = word && !self.lists_own();
        word.then(|| self.host.typed_url(&format!("www.{typed}.com")))
            .flatten()
    }

    fn go_dot_com(&mut self, _: &GoDotCom, window: &mut Window, cx: &mut Context<Self>) {
        match self.dot_com(cx) {
            Some(url) => self.go_to(&url, By::Keyboard, cx),
            None => self.go(&Go, window, cx),
        }
    }

    fn go_dot_com_window(
        &mut self,
        _: &GoDotComWindow,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.dot_com(cx) {
            Some(url) => self.go_to_window(&url, cx),
            None => self.go_window(&GoWindow, window, cx),
        }
    }

    fn search(&mut self, _: &Search, _: &mut Window, cx: &mut Context<Self>) {
        if self.lists_own() || self.commands.is_some() || self.ask.is_some() {
            return;
        }
        let typed = self.typed(cx);
        let site = self.site.as_ref().map(|site| site.keyword.as_str());
        if let Some(url) = self
            .host
            .search_url(site, &typed)
            .filter(|_| !typed.is_empty())
        {
            self.go_to(&url, By::Keyboard, cx);
        }
    }

    fn remove(&mut self, _: &Remove, _: &mut Window, cx: &mut Context<Self>) {
        if self.chosen().is_some() {
            self.end_tip(cx);
            self.remove_row(self.selected, cx);
        }
    }

    fn remove_row(&self, index: usize, cx: &mut App) {
        let Some(row) = self.rows.get(index).filter(|row| row.removable) else {
            return;
        };
        log!("browser: command bar removes {}", row.url);
        self.host.remove_suggestion(&row.url, cx);
    }

    fn step_removal(&mut self, redo: bool, cx: &mut Context<Self>) {
        if self.host.step_removal(redo, cx) {
            cx.stop_propagation();
        }
    }

    fn remove_button(&self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let palette = palette::current(cx);
        let (tile, color) = (palette.plate(ARROW_TILE), palette.on_overlay(ARROW));
        div()
            .id(("remove", index))
            .when(self.a11y, |button| {
                button.role(Role::Button).aria_label(REMOVE_NAME)
            })
            .size(px(ICON_BOX))
            .flex_none()
            .ml(px(7.))
            .mr(px(3.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(CHIP_RADIUS))
            .bg(tile)
            .child(
                svg()
                    .path("icons/trash.svg")
                    .size(px(14.))
                    .text_color(color),
            )
            .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |bar, _, _, cx| {
                cx.stop_propagation();
                bar.end_tip(cx);
                bar.remove_row(index, cx);
            }))
            .child({
                let frame = self.remove_frame.clone();
                canvas(|_, _, _| {}, move |bounds, _, _, _| frame.set(Some(bounds)))
                    .absolute()
                    .size_full()
            })
            .on_mouse_move(|_, _, cx| crate::tooltip::moved(cx))
            .on_hover(cx.listener(move |bar, hovered, window, cx| {
                bar.hover_remove(index, *hovered, window.viewport_size(), cx);
            }))
            .into_any_element()
    }

    fn hover_remove(&mut self, index: usize, hovered: bool, window: Size<Pixels>, cx: &mut App) {
        if self.surface == Surface::InPlace {
            return;
        }
        match self.remove_frame.get().filter(|_| hovered) {
            Some(frame) => {
                self.tipped = Some(index);
                let tip = Tip {
                    text: REMOVE_NAME.into(),
                    keys: remove_keys(),
                    detail: SharedString::default(),
                };
                self.host
                    .tooltip(Some((tip, Anchor::under(frame, window))), cx);
            }
            None if self.tipped == Some(index) => self.end_tip(cx),
            None => {}
        }
    }

    fn end_tip(&mut self, cx: &mut App) {
        if self.tipped.take().is_some() {
            self.host.tooltip(None, cx);
        }
    }

    fn go_beside(&mut self, _: &GoBeside, window: &mut Window, cx: &mut Context<Self>) {
        if self.ask.is_some() {
            return self.go(&Go, window, cx);
        }
        let with = match self.target {
            Target::Tab(tab) if shell::task_page_shown(tab, cx) => 0,
            Target::Tab(tab) | Target::Beside(tab) => tab,
            Target::NewTab => shell::shown_tab(cx),
            Target::Tabs | Target::Spaces => 0,
        };
        if with != 0 {
            self.target = Target::Beside(with);
        }
        self.go(&Go, window, cx);
    }

    fn show_page(&self, url: &str, typed: &str, cx: &mut App) {
        match self.target {
            Target::NewTab | Target::Tabs | Target::Spaces => self.host.open_tab(url, typed, false),
            Target::Tab(tab) => self.host.navigate(tab, url, typed),
            Target::Beside(with) => self.host.open_split(url, typed, with, cx),
        }
    }

    fn take(&mut self, index: usize, by: By, cx: &mut App) {
        let Some(row) = self.rows.get(index) else {
            return;
        };
        if row.starts_thread() {
            return;
        }
        if let Some(result) = &row.result {
            log!("browser: command bar copies {result}");
            self.close(Close::new(Why::Chosen, by));
            self.host.copy(result, cx);
            return;
        }
        if let Some((section, name)) = row.setting.clone() {
            log!(
                "browser: command bar shows setting {} › {name}",
                section.name()
            );
            self.close(Close::new(Why::Chosen, by));
            self.host.show_setting(section, name, cx);
            return;
        }
        if let Some(command) = row.command {
            log!("browser: command bar runs {}", row.text);
            shell::picked_in_bar(&row.text, command, cx);
            use shell::Command::{AddSplit, EditUrl, NewTab, SearchTabs};
            if !matches!(command, NewTab | SearchTabs | EditUrl | AddSplit) {
                self.close(Close::new(Why::Chosen, by));
                shell::run_from_bar(command, cx);
                return;
            }
            self.closed(Close::new(Why::Chosen, by));
            let host = (self.surface == Surface::Window).then(|| self.host.clone());
            cx.defer(move |cx| {
                shell::run_from_bar(command, cx);
                if let Some(host) = host.filter(|_| !is_open(cx)) {
                    host.hide();
                }
            });
            return;
        }
        if row.archived != 0 && !matches!(self.target, Target::Beside(_)) {
            let (archived, url) = (row.archived, row.url.clone());
            if !self.host.restore_archived(archived, cx) {
                return self.go_to(&url, by, cx);
            }
            self.close(Close::new(Why::Chosen, by));
            return;
        }
        match (row.tab, self.target) {
            (0, Target::Tab(_)) if row.new_document => {
                log!("browser: command bar new tab {}", row.url);
                let users = !self.host.agents_page(cx);
                self.host.open_tab(&row.url, "", false);
                self.close(Close::new(Why::Chosen, by));
                if users {
                    self.host.focus_page();
                }
                return;
            }
            (0, _) => return self.go_to(&row.url, by, cx),
            (tab, Target::Beside(with)) => {
                log!("browser: command bar split with tab {tab}");
                self.host.split(tab, with, cx);
            }
            (tab, _) => match self.host.tab_window(tab) {
                Some(window) => {
                    log!("browser: command bar switch to tab {tab} in window {window}");
                    self.close(Close::new(Why::Chosen, by));
                    return self.host.activate(window, tab, cx);
                }
                None => {
                    log!("browser: command bar switch to tab {tab}");
                    self.host.select(tab);
                }
            },
        }
        self.close(Close::new(Why::Chosen, by));
    }

    fn select_next(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        let count = self.rows.len();
        if count > 0 {
            self.select(
                (self.selected + if forward { 1 } else { count - 1 }) % count,
                window,
                cx,
            );
        }
    }

    fn select(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if index >= self.rows.len() {
            return;
        }
        self.selected = index;
        self.scroll.scroll_to_item(index);
        let row = &self.rows[self.selected];
        let named = row.named();
        let name = if named {
            row.text.as_ref()
        } else {
            row.url.as_str()
        };
        log!("browser: command bar selected {name}");
        self.update_completion(window, cx);
        cx.notify();
    }

    fn hover(&mut self, index: usize, hovered: bool, cx: &mut Context<Self>) {
        if hovered {
            self.hovered = Some(index);
        } else if self.hovered == Some(index) {
            self.hovered = None;
        }
        if self
            .tipped
            .is_some_and(|tipped| self.hovered != Some(tipped))
        {
            self.end_tip(cx);
        }
        cx.notify();
    }

    fn close(&self, close: Close) {
        self.closed(close);
        if self.surface == Surface::InPlace {
            return;
        }
        match close.why {
            Why::Chosen => self.host.hide(),
            Why::Escape | Why::Toggled | Why::CloseCommand | Why::FocusLeft | Why::PointerLeft => {
                self.host.dismiss()
            }
            Why::PressOutside | Why::WindowLeft => {}
        }
    }

    fn closed(&self, close: Close) {
        if self.surface == Surface::Window && self.open.replace(false) {
            log!(
                "browser: command bar closed: {:?} by {:?}",
                close.why,
                close.by
            );
        }
    }

    fn close_later(&self, close: Close, cx: &mut Context<Self>) {
        self.closed(close);
        let bar = cx.entity().downgrade();
        cx.defer(move |cx| {
            bar.read_with(cx, |bar, _| bar.close(close)).ok();
        });
    }

    fn activation_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.open.get() {
            return;
        }
        if window.is_window_active() {
            self.keep_focus(window, cx);
        } else {
            self.host.take_keyboard();
        }
    }

    fn keep_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let field = self.input.focus_handle(cx);
        if self.open.get() && !field.is_focused(window) {
            let from = if window.focused(cx).is_some() {
                "another view"
            } else {
                "nothing"
            };
            log!("browser: command bar's field takes the focus back from {from}");
            window.focus(&field, cx);
        }
    }

    fn shortcut(&mut self, run: &shell::Run, _: &mut Window, cx: &mut Context<Self>) {
        if self.surface == Surface::InPlace
            || !matches!(run.0, shell::Command::NewTab | shell::Command::EditUrl)
        {
            return cx.propagate();
        }
        log!("browser: command bar closes again on {}", run.0.name());
        self.end_ask(cx);
        self.close(Close::new(Why::Toggled, By::Keyboard));
    }

    fn dismiss(&mut self, _: &Dismiss, window: &mut Window, cx: &mut Context<Self>) {
        let Some(close) = Close::escape_from([&self.input], cx) else {
            return;
        };
        if self.site_left(cx).is_some() {
            log!("browser: command bar leaves site search as it opened");
            return self.as_opened(window, cx);
        }
        if self.leave_commands(window, cx) {
            return;
        }
        if self.surface == Surface::InPlace {
            if !self.leave_ask(window, cx) {
                self.empty_at_rest(window, cx);
            }
            return;
        }
        self.end_ask(cx);
        self.close(close);
    }

    fn glyph(&self, row: &Suggestion, size: f32, color: Hsla, behind: Rgba) -> Option<AnyElement> {
        Some(match row.icon() {
            Icon::Favicon => self.favicon(&row.url, size, color),
            Icon::Glyph(path) => glyph(path, size, color),
            Icon::Swatch(swatch) => swatch.dot(behind).into_any_element(),
            Icon::Mark | Icon::None => return None,
        })
    }

    fn favicon(&self, url: &str, size: f32, color: Hsla) -> AnyElement {
        match self.favicons.get(url).cloned().flatten() {
            Some(favicon) => img(favicon)
                .size(px(size))
                .flex_none()
                .with_loading(move || glyph("icons/globe.svg", size, color))
                .into_any_element(),
            None => glyph("icons/globe.svg", size, color),
        }
    }

    fn tab_rows(&self) -> Vec<Suggestion> {
        let shown = match self.target {
            Target::Tabs => shell::BAR_ROWS,
            Target::Spaces => return self.space_rows(""),
            _ => shell::BAR_TABS_SHOWN,
        };
        self.tabs
            .iter()
            .take(shown)
            .cloned()
            .map(Suggestion::from)
            .collect()
    }

    fn input_icon(&self, cx: &App) -> AnyElement {
        let color = palette::current(cx).ink.into();
        let size = if self.over_field {
            ICON_SIZE
        } else {
            INPUT_ICON
        };
        if !self.page.is_empty() && self.asked == self.page {
            return self.favicon(&self.page, size, color);
        }
        if self.ask.is_some() {
            return product::mark(size, &palette::current(cx)).into_any_element();
        }
        let row = self
            .chosen()
            .filter(|_| !self.asked.is_empty() && !self.lists_spaces());
        let overlay = palette::current(cx).overlay;
        match row.and_then(|row| self.glyph(row, size, color, overlay)) {
            Some(icon) => icon,
            None if self.commands.is_some() => glyph(COMMAND_GLYPH, size, color),
            None => glyph("icons/search.svg", size, color),
        }
    }

    fn mode_name(&self) -> Option<SharedString> {
        if self.ask.is_some() {
            return None;
        }
        match (&self.site, self.commands) {
            (Some(site), _) => Some(site.name.clone()),
            (None, Some(_)) => Some(COMMANDS_CHIP.into()),
            (None, None) => None,
        }
    }

    fn shows_switch(&self) -> bool {
        self.agents_ready()
            && self.lists_commands()
            && !self.over_field
            && self.site.is_none()
            && self.commands.is_none()
            && !self.hints_site()
    }

    fn hints_site(&self) -> bool {
        (self.chosen()).is_some_and(|row| self.site.is_none() && !row.keyword.is_empty())
    }

    fn pick_half(&mut self, ask: bool, window: &mut Window, cx: &mut Context<Self>) {
        log!("browser: command bar switch clicked");
        match ask {
            false => {
                self.leave_ask(window, cx);
            }
            true if self.may_ask(cx) => self.enter_ask(window, cx),
            true => {}
        }
    }

    fn mode_switch(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        use crate::tokens::settings::{
            CONTROL_RADIUS, SEGMENT_HEIGHT, SEGMENT_INSET, SEGMENT_LINE, SEGMENT_RADIUS,
            SEGMENT_TEXT, SEGMENT_X,
        };
        if !self.shows_switch() {
            return None;
        }
        let palette = palette::current(cx);
        let on = usize::from(self.ask.is_some());
        let (plate, _) = chosen(&palette);
        let drawn = self.switch_drawn.clone();
        let halves = SWITCH.iter().enumerate().map(|(index, words)| {
            let drawn = drawn.clone();
            div()
                .id(("switch-half", index))
                .relative()
                .flex_none()
                .h(px(SEGMENT_HEIGHT))
                .px(px(SEGMENT_X))
                .flex()
                .items_center()
                .rounded(px(CONTROL_RADIUS))
                .when(index == on, |half| {
                    half.bg(plate)
                        .shadow(Level::Resting.shadow())
                        .border(px(HAIRLINE))
                        .border_color(Level::Resting.rim_in(&palette))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(palette.on_overlay(TITLE))
                })
                .when(index != on, |half| half.text_color(palette.on_overlay(DIM)))
                .on_click(
                    cx.listener(move |bar, _, window, cx| bar.pick_half(index == 1, window, cx)),
                )
                .child(*words)
                .child(
                    canvas(
                        move |bounds, _, _| drawn.borrow_mut()[index] = Some(bounds),
                        |_, _, _, _| {},
                    )
                    .absolute()
                    .size_full(),
                )
        });
        let track = div()
            .flex_none()
            .flex()
            .items_center()
            .p(px(SEGMENT_INSET))
            .gap(px(SEGMENT_INSET))
            .rounded(px(SEGMENT_RADIUS))
            .bg(palette.plate(CHIP))
            .text_size(px(SEGMENT_TEXT))
            .line_height(px(SEGMENT_LINE))
            .children(halves);
        Some(
            div()
                .id("search-or-ask")
                .when(self.a11y, |switch| {
                    switch
                        .role(Role::Button)
                        .aria_label(SWITCH_NAME)
                        .aria_value(SWITCH[on])
                        .aria_description(SWITCH_HELP)
                })
                .flex_none()
                .ml(px(HINT_GAP))
                .flex()
                .items_center()
                .gap(px(HINT_KEY_GAP))
                .text_size(px(text::BODY))
                .cursor_pointer()
                .child(key_chip(SWITCH_KEY.into(), &palette))
                .child(
                    div()
                        .flex_none()
                        .text_color(palette.on_overlay(DIM))
                        .child(TO_SWITCH),
                )
                .child(div().flex_none().ml(px(HINT_GAP)).child(track)),
        )
    }

    fn site_hint(&self, cx: &App) -> Option<impl IntoElement + use<>> {
        let site = self
            .chosen()
            .filter(|row| self.site.is_none() && !row.keyword.is_empty());
        let (said, key) = match site {
            Some(row) => (format!("Search {}", row.site), "Tab".to_string()),
            None => return None,
        };
        let palette = palette::current(cx);
        let key = key_chip(key, &palette);
        Some(
            div()
                .flex_none()
                .ml(px(HINT_GAP))
                .flex()
                .items_center()
                .gap(px(HINT_KEY_GAP))
                .text_size(px(text::BODY))
                .child(div().text_color(palette.on_overlay(DIM)).child(said))
                .child(key),
        )
    }

    fn choices(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let palette = palette::current(cx);
        let tier = self.ask.as_ref().map(|ask| ask.tier).unwrap_or_default();
        let (dim, plate) = (palette.on_overlay(DIM), palette.plate(CHIP));
        let look = choices::plus_look(dim, plate, PLUS, CHOICES_MENU_DROP, self.a11y);
        let rows = self.add_rows(false, cx);
        let plus = self.plus.draw(PLUS_ID, rows, &look, cx.entity_id());
        let picked = self.ask.as_ref().map(|ask| ask.picked.clone());
        let picked = picked.unwrap_or_default();
        let mut added = Vec::new();
        if !picked.files.is_empty() {
            added.push(choices::Added {
                said: files_words::files(picked.files.len()).into(),
                trigger: choices::Trigger {
                    id: FILES,
                    at: self.files_at.clone(),
                    click: Some(Box::new(
                        cx.listener(|bar, _, window, cx| bar.files_menu(window, cx)),
                    )),
                },
                gives_way: false,
            });
        }
        if let Some(folder) = &picked.folder {
            added.push(choices::Added {
                said: task_files::shown_name(folder.root()).into(),
                trigger: choices::Trigger {
                    id: FOLDER,
                    at: self.folder_at.clone(),
                    click: Some(Box::new(
                        cx.listener(|bar, _, window, cx| bar.folder_menu(window, cx)),
                    )),
                },
                gives_way: true,
            });
        }
        let (mark, said) = self.model_chip();
        let ready = !self.input.read(cx).text().trim().is_empty();
        let level = choices::Trigger {
            id: LEVEL,
            at: self.level_at.clone(),
            click: Some(Box::new(
                cx.listener(|bar, _, window, cx| bar.level_menu(window, cx)),
            )),
        };
        let model = choices::Trigger {
            id: MODEL,
            at: self.model_at.clone(),
            click: Some(Box::new(
                cx.listener(|bar, _, window, cx| bar.model_menu(window, cx)),
            )),
        };
        let effort = self.effort_words().map(|said| {
            let effort = choices::Trigger {
                id: EFFORT,
                at: self.effort_at.clone(),
                click: Some(Box::new(
                    cx.listener(|bar, _, window, cx| bar.effort_menu(window, cx)),
                )),
            };
            (said, effort)
        });
        let start = cx.listener(|bar, _, window, cx| bar.run_ask(By::Pointer, window, cx));
        let inks = choices::Inks {
            light: palette.tone == palette::Tone::Light,
            text: palette.on_overlay(TITLE),
            dim: palette.on_overlay(DIM),
            plate: palette.plate(CHIP),
            primary: palette.ink.into(),
            on_primary: palette.on_fill(palette.ink).ink.into(),
        };
        choices::row(choices::Row {
            form: choices::Form::BAR,
            inks,
            a11y: self.a11y,
            plus: Some(plus),
            added,
            level: (tier, level),
            model: Some((mark, said.clone().into(), said.into(), model)),
            model_least: 0.,
            effort,
            held: self.paste_chips(inks, cx),
            open: self.menu_open,
            round: (
                "composer-start",
                NEW_THREAD.into(),
                choices::Round::Go { ready },
                Box::new(start),
            ),
            round_at: None,
        })
    }

    fn spoken(&self, row: &Suggestion) -> String {
        let mut spoken = row.text.to_string();
        if !row.detail.is_empty() && !self.over_field {
            spoken = format!("{spoken}, {}", row.detail);
        }
        if let Some((said, _)) = self.end(row) {
            spoken = format!("{spoken}, {}", said.replace(" · ", ", "));
        }
        if !row.computer.is_empty() {
            spoken = format!("{spoken}, open on {}", row.computer);
        }
        spoken
    }

    fn announced(&self) -> Option<String> {
        if let Some(said) = &self.paste_said {
            return Some(said.to_string());
        }
        let row = self.rows.get(self.selected)?;
        Some(format!(
            "{}, {} of {}",
            self.spoken(row),
            self.selected + 1,
            self.rows.len()
        ))
    }

    fn row(&self, index: usize, row: &Suggestion, cx: &mut Context<Self>) -> impl IntoElement {
        let selected = index == self.selected;
        let thread = row.starts_thread();
        let end = self.end(row);
        let hovered = !selected && self.hovered == Some(index);
        let palette = palette::current(cx);
        let title = palette.on_overlay(TITLE);
        let dim = match selected {
            true => chosen(&palette).1,
            false => palette.on_overlay(DIM),
        };
        let glyph = palette.on_overlay(ROW_GLYPH);
        let tile = matches!(row.kind(), Kind::Command).then(|| palette.plate(CHIP));
        let tile_behind = Hsla::from(palette.overlay);
        let icon = div()
            .size(px(ICON_BOX))
            .mr(px(TITLE_X - ICON_BOX_X - ICON_BOX))
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(CHIP_RADIUS))
            .when_some(tile, |icon, tile| icon.bg(tile))
            .children(match row.icon() {
                Icon::Mark => Some(product::mark(MARK, &palette).into_any_element()),
                _ => self.glyph(row, ICON_SIZE, glyph, Rgba::from(tile_behind)),
            });
        let chip = |text: SharedString| {
            let (fill, text_color) = (palette.plate(CHIP), dim);
            div()
                .h(px(ICON_BOX))
                .flex_none()
                .px(px(7.))
                .flex()
                .items_center()
                .rounded(px(CHIP_RADIUS))
                .bg(fill)
                .text_color(text_color)
                .text_size(px(text::BODY))
                .child(text)
        };
        div()
            .id(("suggestion", index))
            .when(self.a11y, |line| {
                line.role(Role::ListBoxOption)
                    .aria_label(self.spoken(row))
                    .aria_selected(selected)
                    .aria_position_in_set(index + 1)
                    .aria_size_of_set(self.rows.len())
            })
            .h(px(ROW_HEIGHT - 2. * PLATE_INSET))
            .mx(px(PLATE_INSET))
            .my(px(PLATE_INSET))
            .flex_none()
            .flex()
            .items_center()
            .pl(px(ICON_BOX_X - PLATE_INSET))
            .pr(px(ROW_END))
            .rounded(px(PLATE_RADIUS))
            .text_color(title)
            .when(selected, |line| line.bg(chosen(&palette).0))
            .when(hovered, |line| line.bg(palette.plate(HOVERED)))
            .hover_listener_mode(HoverListenerMode::InputModalityIndependent)
            .on_hover(cx.listener(move |bar, hovered: &bool, _, cx| bar.hover(index, *hovered, cx)))
            .on_click(cx.listener(move |bar, _, window, cx| match thread {
                true => bar.enter_ask(window, cx),
                false => bar.take(index, By::Pointer, cx),
            }))
            .child(icon)
            .child(
                div()
                    .min_w_0()
                    .flex()
                    .gap(px(3.))
                    .child(div().min_w_0().truncate().child(row.text.clone()))
                    .when(!row.detail.is_empty() && !self.over_field, |line| {
                        let detail = format!("— {}", row.detail);
                        line.child(div().min_w_0().truncate().text_color(dim).child(detail))
                    }),
            )
            .when_some(end.clone(), |line, (said, glyph)| {
                let tile = glyph.map(|glyph| {
                    div()
                        .size(px(ICON_BOX))
                        .flex_none()
                        .mr(px(END_TILE_RIGHT))
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded(px(CHIP_RADIUS))
                        .bg(palette.plate(ARROW_TILE))
                        .child(
                            svg()
                                .path(glyph)
                                .size(px(END_GLYPH))
                                .text_color(palette.on_overlay(ARROW)),
                        )
                });
                let end = if tile.is_some() { 7. } else { bare_end() };
                let label = div().flex_none().mr(px(end)).text_color(dim);
                line.child(div().flex_1())
                    .child(label.child(said))
                    .children(tile)
            })
            .when_some(row.shortcut.clone(), |line, shortcut| {
                line.child(div().flex_1()).child(chip(shortcut))
            })
            .when(!row.computer.is_empty(), |line| {
                line.child(div().flex_1()).child(
                    div()
                        .flex_none()
                        .ml(px(HINT_GAP))
                        .text_color(dim)
                        .child(row.computer.clone()),
                )
            })
            .when(thread, |line| {
                line.child(div().flex_1())
                    .child(
                        div()
                            .flex_none()
                            .mr(px(HINT_KEY_GAP))
                            .text_color(dim)
                            .child(THREAD_KIND),
                    )
                    .child(chip(hint_key("tab", shell::OFF_THE_MAC).into()))
            })
            .when(row.removable && self.hovered == Some(index), |line| {
                line.when(end.is_none(), |line| line.child(div().flex_1()))
                    .child(self.remove_button(index, cx))
            })
    }
}

impl CommandBar {
    fn announcer(&self) -> impl IntoElement + use<> {
        div()
            .id("selected-suggestion")
            .absolute()
            .size_0()
            .role(Role::Status)
            .when_some(self.announced(), |announcer, said| {
                announcer.aria_label(said.clone()).aria_value(said)
            })
            .a11y_synthetic_children(|builder| builder.parent_node().set_live(Live::Polite))
    }
}

fn key_chip(key: String, palette: &palette::Palette) -> gpui::Div {
    div()
        .h(px(ICON_BOX))
        .flex_none()
        .px(px(HINT_KEY_X))
        .flex()
        .items_center()
        .rounded(px(CHIP_RADIUS))
        .bg(palette.plate(CHIP))
        .border_1()
        .border_color(palette.plate(HINT_KEY_RIM))
        .text_color(palette.on_overlay(TITLE))
        .child(key)
}

fn glyph(path: &'static str, size: f32, color: Hsla) -> AnyElement {
    svg()
        .path(path)
        .size(px(size))
        .flex_none()
        .text_color(color)
        .into_any_element()
}

impl CommandBar {
    fn with_keys(&self, holder: gpui::Div, cx: &mut Context<Self>) -> gpui::Div {
        holder
            .capture_action(cx.listener(Self::fold_paste))
            .capture_key_down(cx.listener(|bar, _, _, cx| {
                if bar.ask.as_mut().is_some_and(|ask| ask.pastes.key()) {
                    cx.notify()
                }
            }))
            .key_context("CommandBar")
            .on_action(cx.listener(Self::go))
            .on_action(cx.listener(Self::go_beside))
            .on_action(cx.listener(Self::go_behind))
            .on_action(cx.listener(Self::go_dot_com))
            .on_action(cx.listener(Self::go_window))
            .on_action(cx.listener(Self::go_dot_com_window))
            .on_action(cx.listener(Self::search))
            .on_action(cx.listener(Self::paste_and_go))
            .on_action(cx.listener(Self::paste_and_search))
            .on_action(cx.listener(Self::remove))
            .on_action(cx.listener(Self::dismiss))
            .on_action(cx.listener(Self::shortcut))
            .on_action(cx.listener(Self::enter_site_or_next))
            .on_action(cx.listener(Self::leave_site_or_previous))
            .capture_action(
                cx.listener(|bar, _: &text_input::Undo, _, cx| bar.step_removal(false, cx)),
            )
            .capture_action(
                cx.listener(|bar, _: &text_input::Redo, _, cx| bar.step_removal(true, cx)),
            )
            .capture_action(cx.listener(|bar, _: &text_input::Backspace, window, cx| {
                bar.leave_at_start(window, cx)
            }))
            .capture_action(
                cx.listener(|bar, _: &text_input::DeleteToStart, window, cx| {
                    bar.leave_at_start(window, cx)
                }),
            )
            .capture_action(
                cx.listener(|bar, _: &text_input::DeleteWordBack, window, cx| {
                    bar.leave_at_start(window, cx)
                }),
            )
            .on_action(cx.listener(|bar, _: &Next, window, cx| {
                if bar.surface == Surface::InPlace && bar.rows.is_empty() && bar.ask.is_none() {
                    return cx.propagate();
                }
                bar.select_next(true, window, cx)
            }))
            .on_action(
                cx.listener(|bar, _: &Previous, window, cx| bar.select_next(false, window, cx)),
            )
            .on_action(cx.listener(|bar, _: &First, window, cx| bar.select(0, window, cx)))
            .on_action(cx.listener(|bar, _: &Last, window, cx| {
                bar.select(bar.rows.len().saturating_sub(1), window, cx)
            }))
    }

    fn mode_chip(&self, palette: &palette::Palette) -> Option<gpui::Div> {
        let name = self.mode_name()?;
        Some(mode_chip(palette.plate(CHIP), palette.ink.into(), name))
    }

    fn list(&self, rows: Vec<AnyElement>, top: f32) -> gpui::Stateful<gpui::Div> {
        let shown = rows.len().min(ROWS_SHOWN) as f32;
        div()
            .id("suggestions")
            .when(self.a11y, |list| {
                list.role(Role::ListBox).aria_label("Suggestions")
            })
            .mt(px(top))
            .mx(px(LIST_X))
            .h(px(shown * ROW_HEIGHT))
            .flex_none()
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .children(rows)
    }
}

impl CommandBar {
    pub fn surface(&self) -> Surface {
        self.surface
    }

    pub fn field_focus(&self, cx: &App) -> gpui::FocusHandle {
        self.input.focus_handle(cx)
    }

    pub fn typed_text(&self, cx: &App) -> String {
        self.typed(cx)
    }

    #[cfg(test)]
    pub(crate) fn row_urls(&self) -> Vec<String> {
        self.rows.iter().map(|row| row.url.clone()).collect()
    }

    pub fn composing_thread(&self) -> bool {
        self.ask.is_some()
    }

    #[cfg(test)]
    pub fn composer_agent(&self) -> Option<SharedString> {
        self.composer_assistant().map(|agent| agent.id.clone())
    }

    #[cfg(test)]
    pub fn field(&self) -> Entity<TextInput> {
        self.input.clone()
    }

    #[cfg(test)]
    pub fn placeholder(&self, cx: &App) -> SharedString {
        self.input.read(cx).placeholder().clone()
    }

    pub fn space_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.leave_ask(window, cx);
    }

    pub fn rests_in_private(&mut self, private: bool, cx: &mut Context<Self>) {
        let was = self.private();
        self.rests_private = Some(private);
        if was != private {
            self.agents_changed(cx);
        }
    }

    pub fn agents_changed(&mut self, cx: &mut Context<Self>) -> bool {
        let agents = self.learned_agents(cx);
        if agents == self.task_agents {
            return false;
        }
        self.learned(agents);
        if self.ask.is_some() {
            self.log_agents();
            self.show_placeholder(cx);
        } else if self.site.is_none() && self.commands.is_none() {
            self.show_placeholder(cx);
        }
        cx.notify();
        true
    }
}

impl CommandBar {
    fn log_drawn(&mut self, cx: &mut Context<Self>) {
        if let Some(opened) = self.opened_at.filter(|_| !self.opened_drew) {
            self.opened_drew = true;
            log!(
                "browser: command bar frame drawn in {:.1} ms",
                opened.elapsed().as_secs_f64() * 1000.
            );
            if let Some(then) = self.when_drawn.take() {
                cx.defer(then);
            }
        }
    }

    fn log_first_frame(&mut self) {
        if let Some(opened) = self.opened_at.take() {
            log!(
                "browser: command bar first frame in {:.1} ms",
                opened.elapsed().as_secs_f64() * 1000.
            );
        }
    }
}

impl Render for CommandBar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let in_place = self.surface == Surface::InPlace;
        if !in_place {
            log!(
                "browser: command bar drew \"{}\"",
                self.input.read(cx).text()
            );
        }
        self.log_drawn(cx);
        if window.is_visible() {
            self.log_first_frame();
        } else {
            self.opened_drawn = self.opened_at.is_some();
        }
        let remove = self.hovered.and_then(|index| {
            let row = self.rows.get(index).filter(|row| row.removable)?;
            Some((index, row.url.clone()))
        });
        if remove != self.remove_drawn {
            if let Some((index, url)) = &remove {
                log!("browser: command bar drew remove on row {index} {url}");
            }
            self.remove_drawn = remove;
        }
        self.a11y = window.is_a11y_active();
        let grown = self.input.read(cx).grown();
        if grown != self.grown_drawn {
            self.grown_drawn = grown;
            if !in_place {
                self.host.set_height(self.drawn_height(cx));
            }
        }
        let rows: Vec<_> = self
            .rows
            .iter()
            .enumerate()
            .map(|(index, row)| self.row(index, row, cx).into_any_element())
            .collect();
        let (radius, input_height, list_top, level) = match (in_place, self.over_field) {
            (true, _) => (
                crate::tokens::radius::PANEL,
                REST_HEIGHT,
                LIST_TOP,
                BAR_LEVEL,
            ),
            (false, true) => (FIELD_RADIUS, FIELD_INPUT, 0., BAR_LEVEL),
            (false, false) => (RADIUS, HEIGHT, LIST_TOP, BAR_LEVEL),
        };
        let (icon_x, icon, text_x, text_size) = match (in_place, self.over_field) {
            (true, _) => (
                REST_LEFT,
                INPUT_ICON,
                REST_LEFT + INPUT_ICON + REST_GAP,
                REST_TEXT,
            ),
            (false, true) => {
                let icon_x = LIST_X + ICON_BOX_X + (ICON_BOX - ICON_SIZE) / 2.;
                (icon_x, ICON_SIZE, LIST_X + TITLE_X, FIELD_INPUT_TEXT)
            }
            (false, false) => (INPUT_ICON_X, INPUT_ICON, INPUT_TEXT_X, INPUT_TEXT),
        };
        let (input_end, input_line) = match in_place {
            true => (REST_RIGHT, REST_LINE),
            false => (HINT_END, INPUT_LINE),
        };
        let bare = in_place && rows.is_empty() && self.ask.is_none();
        let hairline = 1. / window.scale_factor();
        let edge = |inset: f32, width: f32, color: Hsla| {
            div()
                .absolute()
                .top(px(inset))
                .left(px(inset))
                .right(px(inset))
                .bottom(px(inset))
                .rounded(px(radius - inset))
                .border(px(width))
                .border_color(color)
        };
        let palette = palette::current(cx);
        self.input.update(cx, |input, _| {
            input.set_colors(
                palette.on_overlay(PLACEHOLDER),
                palette.ink.into(),
                palette.plate(FIELD_SELECTION),
            );
            input.set_fade(px(FIELD_FADE), palette.overlay.into());
        });
        let panel =
            self.with_keys(div(), cx)
                .relative()
                .size_full()
                .overflow_hidden()
                .rounded(px(radius))
                .bg(match bare {
                    true => palette
                        .ground_plate(crate::palette::Ground::Field, crate::palette::FIELD_PLATE),
                    false => palette.overlay.into(),
                })
                .text_color(palette.ink)
                .font_weight(FontWeight::MEDIUM)
                .text_size(px(text::BODY))
                .children(self.picked_chips(&palette, cx))
                .child(
                    div()
                        .h(px(input_height + self.grown_drawn))
                        .flex_none()
                        .flex()
                        .items_center()
                        .pl(px(icon_x))
                        .pr(px(input_end))
                        .gap(px(text_x - icon_x - icon))
                        .text_size(px(text_size))
                        .line_height(px(input_line))
                        .child(self.input_icon(cx))
                        .children(self.mode_chip(&palette))
                        .child(div().flex_1().min_w_0().child(self.input.clone()))
                        .children(self.site_hint(cx))
                        .children(self.mode_switch(cx)),
                )
                .when(!rows.is_empty() && !self.over_field, |bar| {
                    bar.child(
                        div()
                            .h(px(hairline))
                            .mx(px(LINE_INSET))
                            .flex_none()
                            .bg(palette.faint(LINE_COLOR)),
                    )
                })
                .when(!rows.is_empty(), |bar| bar.child(self.list(rows, list_top)))
                .when(self.ask.is_some(), |bar| bar.child(self.choices(cx)))
                .children(self.a11y.then(|| self.announcer()))
                .child(edge(
                    0.,
                    1.,
                    match bare {
                        true => Level::Resting.rim_in(&palette),
                        false => BAR_LEVEL.rim_in(&palette),
                    },
                ));
        if in_place {
            return div()
                .w_full()
                .h(px(self.drawn_height(cx)))
                .font_family(crate::face::UI)
                .child(panel.when(!bare, |panel| panel.shadow(BAR_LEVEL.shadow())))
                .into_any_element();
        }
        div()
            .key_context(shell::KEY_CONTEXT)
            .size_full()
            .font_family(crate::face::UI)
            .child(level.in_room_of(ROOM, panel))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests;
