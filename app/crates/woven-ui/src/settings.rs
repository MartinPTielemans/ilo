use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    App, BoxShadow, ClickEvent, Context, FocusHandle, Focusable, FontWeight, KeyDownEvent, Render,
    SharedString, Window, WindowAppearance, div, linear_color_stop, linear_gradient, point,
    prelude::*, px, rgba,
};
use woven_agents::runner::Cli;
use woven_agents::tier::Tier;

use crate::cell::{line, monogram};
use crate::glass;
use crate::model;
use crate::stage::Space;
use crate::tokens::{Theme, radius, size, space, text};

pub const WIDTH: f32 = 980.;
pub const HEIGHT: f32 = 676.;
pub const CORNER: f32 = 18.;
pub const RAIL_WIDTH: f32 = 232.;
pub const RAIL_TOP: f32 = 54.;
pub const PANE_PAD: f32 = 72.;
pub const TITLE_TOP: f32 = 44.;
pub const TITLE_HEIGHT: f32 = 30.;
pub const TITLE: f32 = 20.;
pub const GROUP_LABEL: f32 = 44.;
pub const GROUP_PAD: f32 = 4.;
pub const GROUP_RADIUS: f32 = 14.;
pub const SWITCH_WIDTH: f32 = 30.;
pub const SWITCH_HEIGHT: f32 = 18.;
pub const ACTIVITY_SHOWN: usize = 3;
pub const NOTE: &str =
    "Agents work in your sessions and never read passwords, cookies or autofill.";
pub const LICENSE: &str = "GPL-3.0-or-later";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SettingsRoom {
    General,
    Spaces,
    Privacy,
    Agents,
    Sync,
}

impl SettingsRoom {
    pub const ALL: [SettingsRoom; 5] = [
        SettingsRoom::General,
        SettingsRoom::Spaces,
        SettingsRoom::Privacy,
        SettingsRoom::Agents,
        SettingsRoom::Sync,
    ];

    pub fn name(self) -> &'static str {
        match self {
            SettingsRoom::General => "General",
            SettingsRoom::Spaces => "Spaces",
            SettingsRoom::Privacy => "Privacy & Passwords",
            SettingsRoom::Agents => "Agents",
            SettingsRoom::Sync => "Sync & About",
        }
    }

    pub fn icon(self) -> &'static str {
        match self {
            SettingsRoom::General => "◐",
            SettingsRoom::Spaces => "▦",
            SettingsRoom::Privacy => "◇",
            SettingsRoom::Agents => "✦",
            SettingsRoom::Sync => "↻",
        }
    }

    pub fn groups(self) -> &'static [&'static str] {
        match self {
            SettingsRoom::General => &[
                "Browsing",
                "Downloads",
                "Look",
                "Tabs",
                "Windows",
                "Updates",
            ],
            SettingsRoom::Spaces => &["Spaces", "Profiles", "Links", "Bring in, take out"],
            SettingsRoom::Privacy => &["Profile", "Shield", "Browsing", "Passwords", "Reports"],
            SettingsRoom::Agents => &[
                "External apps",
                "Your ⌘T runner",
                "Site permissions",
                "Off limits",
                "Ask first",
                "Activity",
            ],
            SettingsRoom::Sync => &["Sync", "About"],
        }
    }
}

pub trait Choice: Copy + PartialEq + 'static {
    const ALL: &'static [Self];
    fn label(self) -> &'static str;

    fn index(self) -> usize {
        Self::ALL.iter().position(|&it| it == self).unwrap_or(0)
    }

    fn labels() -> Vec<&'static str> {
        Self::ALL.iter().map(|it| it.label()).collect()
    }
}

macro_rules! choice {
    ($name:ident { $($variant:ident => $label:literal),+ $(,)? }) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum $name {
            $($variant),+
        }

        impl Choice for $name {
            const ALL: &'static [Self] = &[$($name::$variant),+];

            fn label(self) -> &'static str {
                match self {
                    $($name::$variant => $label),+
                }
            }
        }
    };
}

choice!(Startup { Restore => "Bring back my windows", Fresh => "Start fresh" });
choice!(Appearance { System => "Auto", Light => "Light", Dark => "Dark" });
choice!(Slimming { Automatic => "Automatic", AlwaysRail => "Always full rail", AlwaysBezel => "Always bezel" });
choice!(SearchEngine {
    DuckDuckGo => "DuckDuckGo",
    Startpage => "Startpage",
    Brave => "Brave Search",
    Ecosia => "Ecosia",
    Kagi => "Kagi",
    Bing => "Bing",
    Google => "Google",
});
choice!(ArchiveAfter {
    Hours12 => "12 hours",
    Hours24 => "24 hours",
    Days7 => "7 days",
    Days30 => "30 days",
    Never => "Never",
});
choice!(LittleArchive { Hour1 => "1 hour", Hours6 => "6 hours", Hours12 => "12 hours", Hours24 => "24 hours" });
choice!(PageZoom {
    P50 => "50%",
    P67 => "67%",
    P75 => "75%",
    P80 => "80%",
    P90 => "90%",
    P100 => "100%",
    P110 => "110%",
    P125 => "125%",
    P150 => "150%",
    P175 => "175%",
    P200 => "200%",
});

impl Choice for Cli {
    const ALL: &'static [Self] = &Cli::ALL;

    fn label(self) -> &'static str {
        match self {
            Cli::Claude => "Claude",
            Cli::Codex => "Codex",
        }
    }
}

impl Choice for Tier {
    const ALL: &'static [Self] = &Tier::ALL;

    fn label(self) -> &'static str {
        Tier::label(self)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Control {
    Switch(bool),
    Choice(Vec<&'static str>, usize),
    Value(Arc<str>),
    Button(&'static str),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Pref {
    DefaultBrowser,
    SearchEngine,
    Startup,
    AskBeforeQuitting,
    Downloads,
    AskWhereToSave,
    Appearance,
    Slimming,
    PageZoom,
    ArchiveAfter,
    UnloadIdleTabs,
    KeptInNumberKeys,
    LastTabOnNine,
    Shortcuts,
    MiniPlayer,
    LittleWindow,
    LittleArchive,
    CloseSignIns,
    NewNote,
    AutoUpdate,
    CheckNow,
    WhatsNew,
    NewSpace,
    SharedKept,
    NewProfile,
    AskBeforeProfileMove,
    LinkCards,
    LinksFromApps,
    Import,
    Export,
    RestoreBackup,
    ProfileScope,
    Shield,
    ShieldExceptions,
    MyFilters,
    CleanLinks,
    SiteNotifications,
    WebRtcPublicOnly,
    AlwaysTranslated,
    SitePermissions,
    ClearData,
    SavePasswords,
    ManagePasswords,
    ManagePasskeys,
    SaveAddresses,
    SavePayments,
    CrashReports,
    DailyCounts,
    PrivacyPolicy,
    Mcp,
    Threads,
    Runner,
    RunnerModel,
    DefaultAccess,
    SeeTabs,
    AgentsInProfile,
    DeveloperSites,
    KeptThreads,
    AddOffLimits,
    AddSensitive,
    ActivityLog,
    Sync,
    SyncServer,
    Account,
    Devices,
    RecoveryWords,
    DeleteAccount,
    Version,
    License,
    Notices,
    Libraries,
    EngineCredits,
}

impl Pref {
    pub const ALL: [Pref; 72] = [
        Pref::DefaultBrowser,
        Pref::SearchEngine,
        Pref::Startup,
        Pref::AskBeforeQuitting,
        Pref::Downloads,
        Pref::AskWhereToSave,
        Pref::Appearance,
        Pref::Slimming,
        Pref::PageZoom,
        Pref::ArchiveAfter,
        Pref::UnloadIdleTabs,
        Pref::KeptInNumberKeys,
        Pref::LastTabOnNine,
        Pref::Shortcuts,
        Pref::MiniPlayer,
        Pref::LittleWindow,
        Pref::LittleArchive,
        Pref::CloseSignIns,
        Pref::NewNote,
        Pref::AutoUpdate,
        Pref::CheckNow,
        Pref::WhatsNew,
        Pref::NewSpace,
        Pref::SharedKept,
        Pref::NewProfile,
        Pref::AskBeforeProfileMove,
        Pref::LinkCards,
        Pref::LinksFromApps,
        Pref::Import,
        Pref::Export,
        Pref::RestoreBackup,
        Pref::ProfileScope,
        Pref::Shield,
        Pref::ShieldExceptions,
        Pref::MyFilters,
        Pref::CleanLinks,
        Pref::SiteNotifications,
        Pref::WebRtcPublicOnly,
        Pref::AlwaysTranslated,
        Pref::SitePermissions,
        Pref::ClearData,
        Pref::SavePasswords,
        Pref::ManagePasswords,
        Pref::ManagePasskeys,
        Pref::SaveAddresses,
        Pref::SavePayments,
        Pref::CrashReports,
        Pref::DailyCounts,
        Pref::PrivacyPolicy,
        Pref::Mcp,
        Pref::Threads,
        Pref::Runner,
        Pref::RunnerModel,
        Pref::DefaultAccess,
        Pref::SeeTabs,
        Pref::AgentsInProfile,
        Pref::DeveloperSites,
        Pref::KeptThreads,
        Pref::AddOffLimits,
        Pref::AddSensitive,
        Pref::ActivityLog,
        Pref::Sync,
        Pref::SyncServer,
        Pref::Account,
        Pref::Devices,
        Pref::RecoveryWords,
        Pref::DeleteAccount,
        Pref::Version,
        Pref::License,
        Pref::Notices,
        Pref::Libraries,
        Pref::EngineCredits,
    ];

    fn info(self) -> (SettingsRoom, &'static str, &'static str, &'static str) {
        use SettingsRoom::*;
        match self {
            Pref::DefaultBrowser => (General, "Browsing", "Default browser", "make default"),
            Pref::SearchEngine => (General, "Browsing", "Search engine", "search with"),
            Pref::Startup => (
                General,
                "Browsing",
                "When woven opens",
                "startup restore windows launch",
            ),
            Pref::AskBeforeQuitting => (General, "Browsing", "Ask before quitting", "quit"),
            Pref::Downloads => (General, "Downloads", "Save downloads to", "folder"),
            Pref::AskWhereToSave => (
                General,
                "Downloads",
                "Ask where to save each file",
                "download",
            ),
            Pref::Appearance => (General, "Look", "Appearance", "dark light theme mode"),
            Pref::Slimming => (
                General,
                "Look",
                "Glass auto-slimming",
                "rail bezel sidebar hide",
            ),
            Pref::PageZoom => (General, "Look", "Page zoom", "size scale"),
            Pref::ArchiveAfter => (
                General,
                "Tabs",
                "Archive open tabs after",
                "today tabs close",
            ),
            Pref::UnloadIdleTabs => (
                General,
                "Tabs",
                "Unload tabs you haven't looked at",
                "memory battery saver sleep",
            ),
            Pref::KeptInNumberKeys => (
                General,
                "Tabs",
                "Include Kept in ⌘1–⌘8",
                "shortcuts favorites pinned",
            ),
            Pref::LastTabOnNine => (
                General,
                "Tabs",
                "⌘9 goes to the last tab",
                "shortcuts ninth",
            ),
            Pref::Shortcuts => (General, "Tabs", "Keyboard shortcuts", "keys hotkeys"),
            Pref::MiniPlayer => (
                General,
                "Windows",
                "Mini Player",
                "video call picture float",
            ),
            Pref::LittleWindow => (General, "Windows", "Little Window", "menu bar quick look"),
            Pref::LittleArchive => (General, "Windows", "Archive Little Windows after", "unused"),
            Pref::CloseSignIns => (
                General,
                "Windows",
                "Close sign-in pages when done",
                "login little window",
            ),
            Pref::NewNote => (General, "Windows", "New Note opens in", "notes document"),
            Pref::AutoUpdate => (
                General,
                "Updates",
                "Update automatically",
                "check background",
            ),
            Pref::CheckNow => (General, "Updates", "Check for updates", "version"),
            Pref::WhatsNew => (
                General,
                "Updates",
                "Show what's new after an update",
                "release notes",
            ),
            Pref::NewSpace => (Spaces, "Spaces", "New Space", "create add"),
            Pref::SharedKept => (
                Spaces,
                "Spaces",
                "Spaces that share Kept tabs",
                "favorites pinned",
            ),
            Pref::NewProfile => (
                Spaces,
                "Profiles",
                "New profile",
                "create add logins cookies",
            ),
            Pref::AskBeforeProfileMove => (
                Spaces,
                "Profiles",
                "Ask before moving a tab to another profile",
                "logins cookies",
            ),
            Pref::LinkCards => (Spaces, "Links", "Link cards", "hover preview shift"),
            Pref::LinksFromApps => (
                Spaces,
                "Links",
                "Links from other apps open in",
                "default space",
            ),
            Pref::Import => (
                Spaces,
                "Bring in, take out",
                "Import from another browser",
                "chrome safari firefox arc bookmarks",
            ),
            Pref::Export => (
                Spaces,
                "Bring in, take out",
                "Export Spaces as Markdown",
                "backup",
            ),
            Pref::RestoreBackup => (
                Spaces,
                "Bring in, take out",
                "Restore earlier Spaces",
                "backup sidebar undo",
            ),
            Pref::ProfileScope => (
                Privacy,
                "Profile",
                "Settings below are for",
                "profile scope",
            ),
            Pref::Shield => (
                Privacy,
                "Shield",
                "Block ads and trackers",
                "adblock content blocker shield",
            ),
            Pref::ShieldExceptions => {
                (Privacy, "Shield", "Sites that show ads", "allow exceptions")
            }
            Pref::MyFilters => (Privacy, "Shield", "My filters", "lists rules"),
            Pref::CleanLinks => (
                Privacy,
                "Browsing",
                "Copy links without tracking",
                "utm clean url",
            ),
            Pref::SiteNotifications => (
                Privacy,
                "Browsing",
                "Let sites ask to send notifications",
                "push",
            ),
            Pref::WebRtcPublicOnly => (
                Privacy,
                "Browsing",
                "Keep your local address out of calls",
                "webrtc relay ip leak",
            ),
            Pref::AlwaysTranslated => (
                Privacy,
                "Browsing",
                "Always translated",
                "language translate",
            ),
            Pref::SitePermissions => (
                Privacy,
                "Browsing",
                "What sites may do",
                "camera microphone location permissions",
            ),
            Pref::ClearData => (
                Privacy,
                "Browsing",
                "Browsing data",
                "clear history cookies cache",
            ),
            Pref::SavePasswords => (
                Privacy,
                "Passwords",
                "Offer to save passwords",
                "logins keychain",
            ),
            Pref::ManagePasswords => (Privacy, "Passwords", "Passwords", "logins vault"),
            Pref::ManagePasskeys => (Privacy, "Passwords", "Passkeys", "webauthn"),
            Pref::SaveAddresses => (Privacy, "Passwords", "Save and fill addresses", "autofill"),
            Pref::SavePayments => (
                Privacy,
                "Passwords",
                "Save and fill payment methods",
                "autofill cards",
            ),
            Pref::CrashReports => (
                Privacy,
                "Reports",
                "Send crash reports",
                "sentry telemetry diagnostics",
            ),
            Pref::DailyCounts => (
                Privacy,
                "Reports",
                "Send a daily usage count",
                "telemetry analytics",
            ),
            Pref::PrivacyPolicy => (Privacy, "Reports", "Privacy policy", "services"),
            Pref::Mcp => (
                Agents,
                "External apps",
                "Let apps connect over MCP",
                "server other apps command line",
            ),
            Pref::Threads => (
                Agents,
                "Your ⌘T runner",
                "Let your assistant use woven",
                "threads",
            ),
            Pref::Runner => (
                Agents,
                "Your ⌘T runner",
                "Run tasks with",
                "claude codex cli",
            ),
            Pref::RunnerModel => (Agents, "Your ⌘T runner", "Model", "effort models"),
            Pref::DefaultAccess => (
                Agents,
                "Your ⌘T runner",
                "A new thread starts with",
                "access tier permission",
            ),
            Pref::SeeTabs => (
                Agents,
                "Your ⌘T runner",
                "Let threads see your open tabs",
                "titles",
            ),
            Pref::KeptThreads => (Agents, "Your ⌘T runner", "Kept threads", "tasks remove"),
            Pref::AgentsInProfile => (
                Agents,
                "Site permissions",
                "Agents may use this profile",
                "profiles",
            ),
            Pref::DeveloperSites => (
                Agents,
                "Site permissions",
                "Developer mode sites",
                "localhost",
            ),
            Pref::AddOffLimits => (
                Agents,
                "Off limits",
                "Add a site agents can't open",
                "fence bank block",
            ),
            Pref::AddSensitive => (Agents, "Ask first", "Add a sensitive site", "confirm"),
            Pref::ActivityLog => (Agents, "Activity", "All activity", "log history"),
            Pref::Sync => (
                Sync,
                "Sync",
                "Sync Spaces, tabs and passwords",
                "end to end encrypted",
            ),
            Pref::SyncServer => (Sync, "Sync", "Server", "self-host ilo"),
            Pref::Account => (Sync, "Sync", "Account", "sign in"),
            Pref::Devices => (Sync, "Sync", "Devices", "pair"),
            Pref::RecoveryWords => (Sync, "Sync", "Recovery words", "key"),
            Pref::DeleteAccount => (Sync, "Sync", "Delete account", "remove"),
            Pref::Version => (Sync, "About", "Version", "about"),
            Pref::License => (Sync, "About", "Licence", "gpl license free software"),
            Pref::Notices => (Sync, "About", "Notices", "credits"),
            Pref::Libraries => (Sync, "About", "Libraries", "rust third party"),
            Pref::EngineCredits => (Sync, "About", "Chromium", "engine credits"),
        }
    }

    pub fn room(self) -> SettingsRoom {
        self.info().0
    }

    pub fn group(self) -> &'static str {
        self.info().1
    }

    pub fn label(self) -> &'static str {
        self.info().2
    }

    pub fn profile_scoped(self) -> bool {
        matches!(
            self,
            Pref::SavePasswords | Pref::SaveAddresses | Pref::SavePayments | Pref::AgentsInProfile
        )
    }

    pub fn matches(self, query: &str) -> bool {
        let (room, group, label, terms) = self.info();
        let haystack = format!("{} {group} {label} {terms}", room.name()).to_lowercase();
        let query = query.to_lowercase();
        let mut words = query.split_whitespace().peekable();
        words.peek().is_some() && words.all(|word| haystack.contains(word))
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Preferences {
    pub search_engine: SearchEngine,
    pub startup: Startup,
    pub ask_before_quitting: bool,
    pub downloads: Arc<str>,
    pub ask_where_to_save: bool,
    pub appearance: Appearance,
    pub slimming: Slimming,
    pub page_zoom: PageZoom,
    pub archive_after: ArchiveAfter,
    pub unload_idle_tabs: bool,
    pub kept_in_number_keys: bool,
    pub last_tab_on_nine: bool,
    pub mini_player: bool,
    pub little_window: bool,
    pub little_archive: LittleArchive,
    pub close_sign_ins: bool,
    pub new_note: Arc<str>,
    pub auto_update: bool,
    pub whats_new: bool,
    pub ask_before_profile_move: bool,
    pub link_cards: bool,
    pub links_from_apps: Arc<str>,
    pub shield: bool,
    pub clean_links: bool,
    pub site_notifications: bool,
    pub webrtc_public_interface_only: bool,
    pub crash_reports: bool,
    pub daily_counts: bool,
    pub mcp: bool,
    pub threads: bool,
    pub runner: Cli,
    pub runner_model: Arc<str>,
    pub default_access: Tier,
    pub see_tabs: bool,
    pub sync: bool,
    pub sync_server: Arc<str>,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            search_engine: SearchEngine::DuckDuckGo,
            startup: Startup::Restore,
            ask_before_quitting: false,
            downloads: "Downloads".into(),
            ask_where_to_save: false,
            appearance: Appearance::System,
            slimming: Slimming::Automatic,
            page_zoom: PageZoom::P100,
            archive_after: ArchiveAfter::Hours12,
            unload_idle_tabs: true,
            kept_in_number_keys: true,
            last_tab_on_nine: true,
            mini_player: true,
            little_window: true,
            little_archive: LittleArchive::Hours6,
            close_sign_ins: true,
            new_note: "Not set".into(),
            auto_update: true,
            whats_new: true,
            ask_before_profile_move: true,
            link_cards: true,
            links_from_apps: "The Space in front".into(),
            shield: true,
            clean_links: true,
            site_notifications: true,
            webrtc_public_interface_only: true,
            crash_reports: false,
            daily_counts: false,
            mcp: false,
            threads: true,
            runner: Cli::Claude,
            runner_model: "Default".into(),
            default_access: Tier::default(),
            see_tabs: true,
            sync: false,
            sync_server: "Not set".into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProfilePrefs {
    pub save_passwords: bool,
    pub save_addresses: bool,
    pub save_payments: bool,
    pub agents_allowed: bool,
    pub off_limits: Vec<Arc<str>>,
    pub sensitive: Vec<Arc<str>>,
}

impl Default for ProfilePrefs {
    fn default() -> Self {
        Self {
            save_passwords: true,
            save_addresses: true,
            save_payments: false,
            agents_allowed: true,
            off_limits: Vec::new(),
            sensitive: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    pub name: Arc<str>,
    pub prefs: ProfilePrefs,
}

#[derive(Clone, Debug, PartialEq)]
pub struct McpClient {
    pub name: Arc<str>,
    pub connected: bool,
    pub allowed: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Grant {
    pub site: Arc<str>,
    pub agent: Arc<str>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Activity {
    pub agent: Arc<str>,
    pub what: Arc<str>,
    pub site: Arc<str>,
    pub when: Arc<str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SiteList {
    OffLimits,
    Sensitive,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    Pref(Pref),
    Profile(Arc<str>, Pref),
    Assign {
        space: u64,
        profile: Arc<str>,
    },
    Client {
        name: Arc<str>,
        allowed: bool,
    },
    Revoke(Grant),
    Unlist {
        profile: Arc<str>,
        list: SiteList,
        site: Arc<str>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    Pref(Pref),
    RenameSpace(u64),
    DeleteSpace(u64),
    Close,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SettingsState {
    pub room: SettingsRoom,
    query: String,
    pub prefs: Preferences,
    profiles: Vec<Profile>,
    scope: usize,
    spaces: Vec<Space>,
    pub clients: Vec<McpClient>,
    pub grants: Vec<Grant>,
    pub activity: Vec<Activity>,
    pub is_default: bool,
    pub account: Option<Arc<str>>,
    pub version: Arc<str>,
}

impl SettingsState {
    pub fn new(spaces: Vec<Space>, profiles: Vec<Profile>, current_space: u64) -> Self {
        let profiles = match profiles.is_empty() {
            true => vec![Profile {
                name: "Default".into(),
                prefs: ProfilePrefs::default(),
            }],
            false => profiles,
        };
        let scope = (spaces.iter().find(|space| space.id == current_space))
            .and_then(|space| profiles.iter().position(|p| p.name == space.profile))
            .unwrap_or(0);
        Self {
            room: SettingsRoom::General,
            query: String::new(),
            prefs: Preferences::default(),
            profiles,
            scope,
            spaces,
            clients: Vec::new(),
            grants: Vec::new(),
            activity: Vec::new(),
            is_default: false,
            account: None,
            version: env!("CARGO_PKG_VERSION").into(),
        }
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    pub fn spaces(&self) -> &[Space] {
        &self.spaces
    }

    pub fn profiles(&self) -> &[Profile] {
        &self.profiles
    }

    pub fn scope(&self) -> &Profile {
        &self.profiles[self.scope]
    }

    pub fn profile(&self, name: &str) -> Option<&Profile> {
        self.profiles.iter().find(|profile| &*profile.name == name)
    }

    pub fn open(&mut self, room: SettingsRoom) {
        self.room = room;
        self.query.clear();
    }

    pub fn search(&mut self, query: &str) {
        self.query = query.to_owned();
    }

    pub fn type_text(&mut self, typed: &str) {
        self.query.extend(typed.chars().filter(|c| !c.is_control()));
    }

    pub fn backspace(&mut self) {
        self.query.pop();
    }

    pub fn results(&self) -> Option<Vec<Pref>> {
        let query = self.query.trim();
        match query.is_empty() {
            true => None,
            false => Some(
                (Pref::ALL.into_iter())
                    .filter(|pref| self.shown(*pref) && pref.matches(query))
                    .collect(),
            ),
        }
    }

    pub fn escape(&mut self) -> Option<Request> {
        match self.query.is_empty() {
            true => Some(Request::Close),
            false => {
                self.query.clear();
                None
            }
        }
    }

    pub fn shown(&self, pref: Pref) -> bool {
        match pref {
            Pref::Devices | Pref::RecoveryWords | Pref::DeleteAccount => self.account.is_some(),
            Pref::LittleArchive | Pref::CloseSignIns => self.prefs.little_window,
            Pref::RunnerModel | Pref::Runner | Pref::DefaultAccess | Pref::SeeTabs => {
                self.prefs.threads
            }
            _ => true,
        }
    }

    pub fn prefs_in(&self, room: SettingsRoom, group: &str) -> Vec<Pref> {
        (Pref::ALL.into_iter())
            .filter(|pref| pref.room() == room && pref.group() == group && self.shown(*pref))
            .collect()
    }

    fn switch(&self, pref: Pref) -> Option<bool> {
        let p = &self.prefs;
        let scoped = &self.scope().prefs;
        Some(match pref {
            Pref::AskBeforeQuitting => p.ask_before_quitting,
            Pref::AskWhereToSave => p.ask_where_to_save,
            Pref::UnloadIdleTabs => p.unload_idle_tabs,
            Pref::KeptInNumberKeys => p.kept_in_number_keys,
            Pref::LastTabOnNine => p.last_tab_on_nine,
            Pref::MiniPlayer => p.mini_player,
            Pref::LittleWindow => p.little_window,
            Pref::CloseSignIns => p.close_sign_ins,
            Pref::AutoUpdate => p.auto_update,
            Pref::WhatsNew => p.whats_new,
            Pref::AskBeforeProfileMove => p.ask_before_profile_move,
            Pref::LinkCards => p.link_cards,
            Pref::Shield => p.shield,
            Pref::CleanLinks => p.clean_links,
            Pref::SiteNotifications => p.site_notifications,
            Pref::WebRtcPublicOnly => p.webrtc_public_interface_only,
            Pref::CrashReports => p.crash_reports,
            Pref::DailyCounts => p.daily_counts,
            Pref::Mcp => p.mcp,
            Pref::Threads => p.threads,
            Pref::SeeTabs => p.see_tabs,
            Pref::Sync => p.sync,
            Pref::SavePasswords => scoped.save_passwords,
            Pref::SaveAddresses => scoped.save_addresses,
            Pref::SavePayments => scoped.save_payments,
            Pref::AgentsInProfile => scoped.agents_allowed,
            _ => return None,
        })
    }

    fn switch_mut(&mut self, pref: Pref) -> Option<&mut bool> {
        let scope = self.scope;
        let scoped = &mut self.profiles[scope].prefs;
        let p = &mut self.prefs;
        Some(match pref {
            Pref::AskBeforeQuitting => &mut p.ask_before_quitting,
            Pref::AskWhereToSave => &mut p.ask_where_to_save,
            Pref::UnloadIdleTabs => &mut p.unload_idle_tabs,
            Pref::KeptInNumberKeys => &mut p.kept_in_number_keys,
            Pref::LastTabOnNine => &mut p.last_tab_on_nine,
            Pref::MiniPlayer => &mut p.mini_player,
            Pref::LittleWindow => &mut p.little_window,
            Pref::CloseSignIns => &mut p.close_sign_ins,
            Pref::AutoUpdate => &mut p.auto_update,
            Pref::WhatsNew => &mut p.whats_new,
            Pref::AskBeforeProfileMove => &mut p.ask_before_profile_move,
            Pref::LinkCards => &mut p.link_cards,
            Pref::Shield => &mut p.shield,
            Pref::CleanLinks => &mut p.clean_links,
            Pref::SiteNotifications => &mut p.site_notifications,
            Pref::WebRtcPublicOnly => &mut p.webrtc_public_interface_only,
            Pref::CrashReports => &mut p.crash_reports,
            Pref::DailyCounts => &mut p.daily_counts,
            Pref::Mcp => &mut p.mcp,
            Pref::Threads => &mut p.threads,
            Pref::SeeTabs => &mut p.see_tabs,
            Pref::Sync => &mut p.sync,
            Pref::SavePasswords => &mut scoped.save_passwords,
            Pref::SaveAddresses => &mut scoped.save_addresses,
            Pref::SavePayments => &mut scoped.save_payments,
            Pref::AgentsInProfile => &mut scoped.agents_allowed,
            _ => return None,
        })
    }

    fn choice(&self, pref: Pref) -> Option<(Vec<&'static str>, usize)> {
        fn of<C: Choice>(it: C) -> Option<(Vec<&'static str>, usize)> {
            Some((C::labels(), it.index()))
        }
        let p = &self.prefs;
        match pref {
            Pref::SearchEngine => of(p.search_engine),
            Pref::Startup => of(p.startup),
            Pref::Appearance => of(p.appearance),
            Pref::Slimming => of(p.slimming),
            Pref::PageZoom => of(p.page_zoom),
            Pref::ArchiveAfter => of(p.archive_after),
            Pref::LittleArchive => of(p.little_archive),
            Pref::Runner => of(p.runner),
            Pref::DefaultAccess => of(p.default_access),
            Pref::ProfileScope => Some((Vec::new(), self.scope)),
            _ => None,
        }
    }

    pub fn get(&self, pref: Pref) -> Control {
        if let Some(on) = self.switch(pref) {
            return Control::Switch(on);
        }
        if let Some((options, at)) = self.choice(pref) {
            return Control::Choice(options, at);
        }
        let p = &self.prefs;
        match pref {
            Pref::DefaultBrowser => match self.is_default {
                true => Control::Value("woven is your default".into()),
                false => Control::Button("Make Default"),
            },
            Pref::Downloads => Control::Value(p.downloads.clone()),
            Pref::NewNote => Control::Value(p.new_note.clone()),
            Pref::LinksFromApps => Control::Value(p.links_from_apps.clone()),
            Pref::RunnerModel => Control::Value(p.runner_model.clone()),
            Pref::SyncServer => Control::Value(p.sync_server.clone()),
            Pref::Account => match &self.account {
                Some(account) => Control::Value(account.clone()),
                None => Control::Button("Sign In…"),
            },
            Pref::Version => Control::Value(format!("woven {}", self.version).into()),
            Pref::License => Control::Value(LICENSE.into()),
            Pref::CheckNow => Control::Button("Check Now"),
            Pref::ClearData => Control::Button("Clear…"),
            Pref::KeptThreads => Control::Button("Remove All"),
            Pref::DeleteAccount => Control::Button("Delete…"),
            Pref::NewSpace | Pref::NewProfile => Control::Button("New…"),
            Pref::Import | Pref::RestoreBackup => Control::Button("Choose…"),
            Pref::Export => Control::Button("Export…"),
            Pref::AddOffLimits | Pref::AddSensitive => Control::Button("Add Site…"),
            _ => Control::Button("Open"),
        }
    }

    pub fn profile_names(&self) -> Vec<Arc<str>> {
        self.profiles
            .iter()
            .map(|profile| profile.name.clone())
            .collect()
    }

    pub fn toggle(&mut self, pref: Pref) -> Option<Change> {
        let on = self.switch_mut(pref)?;
        *on = !*on;
        Some(self.changed(pref))
    }

    fn changed(&self, pref: Pref) -> Change {
        match pref.profile_scoped() {
            true => Change::Profile(self.scope().name.clone(), pref),
            false => Change::Pref(pref),
        }
    }

    pub fn choose(&mut self, pref: Pref, at: usize) -> Option<Change> {
        fn set<C: Choice>(slot: &mut C, at: usize) -> Option<()> {
            *slot = *C::ALL.get(at)?;
            Some(())
        }
        let p = &mut self.prefs;
        match pref {
            Pref::SearchEngine => set(&mut p.search_engine, at)?,
            Pref::Startup => set(&mut p.startup, at)?,
            Pref::Appearance => set(&mut p.appearance, at)?,
            Pref::Slimming => set(&mut p.slimming, at)?,
            Pref::PageZoom => set(&mut p.page_zoom, at)?,
            Pref::ArchiveAfter => set(&mut p.archive_after, at)?,
            Pref::LittleArchive => set(&mut p.little_archive, at)?,
            Pref::Runner => set(&mut p.runner, at)?,
            Pref::DefaultAccess => set(&mut p.default_access, at)?,
            Pref::ProfileScope => {
                (at < self.profiles.len()).then_some(())?;
                self.scope = at;
            }
            _ => return None,
        }
        Some(Change::Pref(pref))
    }

    pub fn cycle(&mut self, pref: Pref) -> Option<Change> {
        let (options, at) = self.choice(pref)?;
        let count = match pref {
            Pref::ProfileScope => self.profiles.len(),
            _ => options.len(),
        };
        self.choose(pref, (at + 1) % count.max(1))
    }

    pub fn assign(&mut self, space: u64, profile: &str) -> Option<Change> {
        let profile = self.profile(profile)?.name.clone();
        let entry = self.spaces.iter_mut().find(|entry| entry.id == space)?;
        if entry.profile == profile {
            return None;
        }
        entry.profile = profile.clone();
        Some(Change::Assign { space, profile })
    }

    pub fn next_profile(&mut self, space: u64) -> Option<Change> {
        let current = self
            .spaces
            .iter()
            .find(|entry| entry.id == space)?
            .profile
            .clone();
        let names = self.profile_names();
        let at = names.iter().position(|name| *name == current).unwrap_or(0);
        let next = names[(at + 1) % names.len()].clone();
        self.assign(space, &next)
    }

    pub fn spaces_of(&self, profile: &str) -> Vec<&Space> {
        (self.spaces.iter())
            .filter(|space| &*space.profile == profile)
            .collect()
    }

    pub fn set_client(&mut self, name: &str, allowed: bool) -> Option<Change> {
        let client = self
            .clients
            .iter_mut()
            .find(|client| &*client.name == name)?;
        client.allowed = allowed;
        Some(Change::Client {
            name: client.name.clone(),
            allowed,
        })
    }

    pub fn revoke(&mut self, at: usize) -> Option<Change> {
        (at < self.grants.len()).then(|| Change::Revoke(self.grants.remove(at)))
    }

    pub fn list(&self, list: SiteList) -> &[Arc<str>] {
        let prefs = &self.scope().prefs;
        match list {
            SiteList::OffLimits => &prefs.off_limits,
            SiteList::Sensitive => &prefs.sensitive,
        }
    }

    pub fn add_site(&mut self, list: SiteList, site: &str) -> bool {
        let site = site.trim();
        let prefs = &mut self.profiles[self.scope].prefs;
        let sites = match list {
            SiteList::OffLimits => &mut prefs.off_limits,
            SiteList::Sensitive => &mut prefs.sensitive,
        };
        match site.is_empty() || sites.iter().any(|it| &**it == site) {
            true => false,
            false => {
                sites.push(site.into());
                true
            }
        }
    }

    pub fn unlist(&mut self, list: SiteList, at: usize) -> Option<Change> {
        let profile = self.scope().name.clone();
        let prefs = &mut self.profiles[self.scope].prefs;
        let sites = match list {
            SiteList::OffLimits => &mut prefs.off_limits,
            SiteList::Sensitive => &mut prefs.sensitive,
        };
        (at < sites.len()).then(|| Change::Unlist {
            profile,
            list,
            site: sites.remove(at),
        })
    }

    pub fn recent_activity(&self) -> &[Activity] {
        &self.activity[..self.activity.len().min(ACTIVITY_SHOWN)]
    }

    pub fn key(&mut self, key: &str, command: bool, typed: Option<&str>) -> Option<Request> {
        match key {
            "escape" => return self.escape(),
            "backspace" => self.backspace(),
            "up" | "down" if self.query.is_empty() => {
                let at = (SettingsRoom::ALL.iter())
                    .position(|room| *room == self.room)
                    .unwrap_or(0);
                let to = match key {
                    "up" => at.saturating_sub(1),
                    _ => (at + 1).min(SettingsRoom::ALL.len() - 1),
                };
                self.open(SettingsRoom::ALL[to]);
            }
            "w" if command => return Some(Request::Close),
            _ if !command => {
                if let Some(typed) = typed {
                    self.type_text(typed);
                }
            }
            _ => {}
        }
        None
    }
}

pub trait SettingsHost {
    fn changed(&self, change: &Change, state: &SettingsState, cx: &mut App);
    fn request(&self, request: Request, cx: &mut App);
}

pub struct SettingsView {
    host: Rc<dyn SettingsHost>,
    state: SettingsState,
    focus_handle: FocusHandle,
}

type Listener = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

impl SettingsView {
    pub fn new(host: Rc<dyn SettingsHost>, state: SettingsState, cx: &mut Context<Self>) -> Self {
        Self {
            host,
            state,
            focus_handle: cx.focus_handle(),
        }
    }

    pub fn state(&self) -> &SettingsState {
        &self.state
    }

    pub fn update_state(
        &mut self,
        cx: &mut Context<Self>,
        update: impl FnOnce(&mut SettingsState),
    ) {
        update(&mut self.state);
        cx.notify();
    }

    fn apply(&mut self, change: Option<Change>, cx: &mut Context<Self>) {
        if let Some(change) = change {
            self.host.changed(&change, &self.state, cx);
        }
        cx.notify();
    }

    fn press(&mut self, pref: Pref, cx: &mut Context<Self>) {
        let change = match self.state.get(pref) {
            Control::Switch(_) => self.state.toggle(pref),
            Control::Choice(..) => self.state.cycle(pref),
            Control::Value(_) | Control::Button(_) => {
                self.host.request(Request::Pref(pref), cx);
                None
            }
        };
        self.apply(change, cx);
    }

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let keystroke = &event.keystroke;
        let command = keystroke.modifiers.platform || keystroke.modifiers.control;
        let typed = keystroke.key_char.as_deref();
        if let Some(request) = self.state.key(keystroke.key.as_str(), command, typed) {
            self.host.request(request, cx);
        }
        cx.notify();
        cx.stop_propagation();
    }

    fn listener(
        &self,
        cx: &mut Context<Self>,
        act: impl Fn(&mut Self, &mut Context<Self>) + 'static,
    ) -> Listener {
        Box::new(cx.listener(move |view, _: &ClickEvent, _, cx| act(view, cx)))
    }

    fn rail(&self, theme: &'static Theme, cx: &mut Context<Self>) -> gpui::AnyElement {
        let width = RAIL_WIDTH - 2. * space::SHEET_PAD;
        let query = self.state.query();
        let search: SharedString = match query.is_empty() {
            true => "Search".into(),
            false => query.to_owned().into(),
        };
        let searching = !query.is_empty();
        let rail = div()
            .relative()
            .flex_none()
            .w(px(RAIL_WIDTH))
            .h_full()
            .pt(px(RAIL_TOP))
            .px(px(space::SHEET_PAD))
            .pb(px(space::SHEET_PAD))
            .flex()
            .flex_col()
            .gap(px(space::LIST_GAP))
            .shadow(vec![line(theme.hair)])
            .child(glass::plate(0., std::ptr::eq(theme, Theme::of(true))))
            .child(
                row(
                    theme,
                    "woven-settings-search",
                    width,
                    "⌕",
                    search,
                    Look::Well,
                    None,
                )
                .text_color(rgba(match searching {
                    true => theme.ink,
                    false => theme.ink3,
                })),
            )
            .child(div().h(px(space::SHEET_PAD)))
            .children(SettingsRoom::ALL.into_iter().enumerate().map(|(at, room)| {
                let look = match room == self.state.room && !searching {
                    true => Look::Lifted,
                    false => Look::Plain,
                };
                row(
                    theme,
                    ("woven-settings-room", at),
                    width,
                    room.icon(),
                    room.name(),
                    look,
                    None,
                )
                .hover(|row| row.bg(rgba(theme.fill)))
                .on_click(self.listener(cx, move |view, cx| {
                    view.state.open(room);
                    cx.notify();
                }))
            }));
        let rail = match glass::live() {
            true => rail.bg(linear_gradient(
                155.,
                linear_color_stop(rgba(theme.glass_top), 0.),
                linear_color_stop(rgba(theme.glass_bottom), 1.),
            )),
            false => rail.bg(rgba(theme.glass_solid)),
        };
        rail.into_any_element()
    }

    fn pref_row(
        &self,
        theme: &'static Theme,
        pref: Pref,
        width: f32,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let end = control(theme, &self.state.get(pref));
        let icon = model::monogram(pref.label());
        row(
            theme,
            ("woven-pref", pref as usize),
            width,
            icon,
            pref.label(),
            Look::Plain,
            Some(end),
        )
        .hover(|row| row.bg(rgba(theme.fill)))
        .on_click(self.listener(cx, move |view, cx| view.press(pref, cx)))
        .into_any_element()
    }

    fn extra_rows(
        &self,
        theme: &'static Theme,
        room: SettingsRoom,
        group: &str,
        width: f32,
        cx: &mut Context<Self>,
    ) -> Vec<gpui::AnyElement> {
        let state = &self.state;
        match (room, group) {
            (SettingsRoom::Spaces, "Spaces") => (state.spaces.iter().enumerate())
                .map(|(at, space)| {
                    let id = space.id;
                    let cue = format!("{} · {} tabs", space.profile, space.tabs.len());
                    let end = div()
                        .flex()
                        .items_center()
                        .gap(px(space::GRID_GAP))
                        .child(chip(theme, ("woven-space-profile", at), cue).on_click(
                            self.listener(cx, move |view, cx| {
                                let change = view.state.next_profile(id);
                                view.apply(change, cx);
                            }),
                        ))
                        .child(chip(theme, ("woven-space-rename", at), "Rename").on_click(
                            self.listener(cx, move |view, cx| {
                                view.host.request(Request::RenameSpace(id), cx)
                            }),
                        ))
                        .child(chip(theme, ("woven-space-delete", at), "Delete…").on_click(
                            self.listener(cx, move |view, cx| {
                                view.host.request(Request::DeleteSpace(id), cx)
                            }),
                        ))
                        .into_any_element();
                    row(
                        theme,
                        ("woven-space", at),
                        width,
                        model::monogram(&space.name),
                        space.name.to_string(),
                        Look::Plain,
                        Some(end),
                    )
                    .into_any_element()
                })
                .collect(),
            (SettingsRoom::Agents, "External apps") => (state.clients.iter().enumerate())
                .map(|(at, client)| {
                    let name = client.name.clone();
                    let allowed = client.allowed;
                    let status = match client.connected {
                        true => "Connected via MCP",
                        false => "Not connected",
                    };
                    let end = div()
                        .flex()
                        .items_center()
                        .gap(px(space::CELL_GAP))
                        .child(cue(theme, status))
                        .child(switch(theme, allowed))
                        .into_any_element();
                    row(
                        theme,
                        ("woven-client", at),
                        width,
                        "✦",
                        client.name.to_string(),
                        Look::Plain,
                        Some(end),
                    )
                    .on_click(self.listener(cx, move |view, cx| {
                        let change = view.state.set_client(&name, !allowed);
                        view.apply(change, cx);
                    }))
                    .into_any_element()
                })
                .collect(),
            (SettingsRoom::Agents, "Site permissions") => (state.grants.iter().enumerate())
                .map(|(at, grant)| {
                    let end = div()
                        .flex()
                        .items_center()
                        .gap(px(space::CELL_GAP))
                        .child(cue(theme, &grant.agent))
                        .child(chip(theme, ("woven-grant-revoke", at), "Revoke").on_click(
                            self.listener(cx, move |view, cx| {
                                let change = view.state.revoke(at);
                                view.apply(change, cx);
                            }),
                        ))
                        .into_any_element();
                    row(
                        theme,
                        ("woven-grant", at),
                        width,
                        model::monogram(&grant.site),
                        grant.site.to_string(),
                        Look::Plain,
                        Some(end),
                    )
                    .into_any_element()
                })
                .collect(),
            (SettingsRoom::Agents, "Off limits" | "Ask first") => {
                let list = match group {
                    "Off limits" => SiteList::OffLimits,
                    _ => SiteList::Sensitive,
                };
                (state.list(list).iter().enumerate())
                    .map(|(at, site)| {
                        let end = chip(
                            theme,
                            ("woven-site-remove", at * 2 + list as usize),
                            "Remove",
                        )
                        .on_click(self.listener(cx, move |view, cx| {
                            let change = view.state.unlist(list, at);
                            view.apply(change, cx);
                        }))
                        .into_any_element();
                        row(
                            theme,
                            ("woven-site", at * 2 + list as usize),
                            width,
                            model::monogram(site),
                            site.to_string(),
                            Look::Plain,
                            Some(end),
                        )
                        .into_any_element()
                    })
                    .collect()
            }
            (SettingsRoom::Agents, "Activity") => (state.recent_activity().iter().enumerate())
                .map(|(at, entry)| {
                    let label = format!("{} {} on {}", entry.agent, entry.what, entry.site);
                    row(
                        theme,
                        ("woven-activity", at),
                        width,
                        model::monogram(&entry.site),
                        label,
                        Look::Plain,
                        Some(cue(theme, &entry.when).into_any_element()),
                    )
                    .into_any_element()
                })
                .collect(),
            _ => Vec::new(),
        }
    }

    fn group(
        &self,
        theme: &'static Theme,
        label: SharedString,
        rows: Vec<gpui::AnyElement>,
    ) -> gpui::AnyElement {
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .h(px(GROUP_LABEL))
                    .px(px(13.))
                    .pb(px(8.))
                    .flex()
                    .items_end()
                    .text_size(px(text::CUE))
                    .text_color(rgba(theme.ink3))
                    .child(label),
            )
            .child(
                div()
                    .p(px(GROUP_PAD))
                    .rounded(px(GROUP_RADIUS))
                    .bg(rgba(theme.well))
                    .shadow(vec![line(theme.well_line)])
                    .flex()
                    .flex_col()
                    .gap(px(space::LIST_GAP))
                    .children(rows),
            )
            .into_any_element()
    }

    fn pane(
        &self,
        theme: &'static Theme,
        viewport_width: f32,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let width =
            (viewport_width - RAIL_WIDTH - 2. * PANE_PAD - 2. * GROUP_PAD).max(size::CELL * 6.);
        let (title, groups): (SharedString, Vec<gpui::AnyElement>) = match self.state.results() {
            Some(found) => {
                let groups = (SettingsRoom::ALL.into_iter())
                    .filter_map(|room| {
                        let rows: Vec<gpui::AnyElement> = (found.iter())
                            .filter(|pref| pref.room() == room)
                            .map(|pref| self.pref_row(theme, *pref, width, cx))
                            .collect();
                        (!rows.is_empty()).then(|| self.group(theme, room.name().into(), rows))
                    })
                    .collect::<Vec<_>>();
                let title = match groups.is_empty() {
                    true => format!("No settings match “{}”", self.state.query().trim()),
                    false => "Results".to_string(),
                };
                (title.into(), groups)
            }
            None => {
                let room = self.state.room;
                let groups = (room.groups().iter())
                    .filter_map(|group| {
                        let mut rows = self.extra_rows(theme, room, group, width, cx);
                        rows.extend(
                            (self.state.prefs_in(room, group).into_iter())
                                .map(|pref| self.pref_row(theme, pref, width, cx)),
                        );
                        (!rows.is_empty()).then(|| self.group(theme, (*group).into(), rows))
                    })
                    .collect();
                (room.name().into(), groups)
            }
        };
        let note = (self.state.results().is_none() && self.state.room == SettingsRoom::Agents)
            .then(|| {
                div()
                    .mt(px(space::SHEET_SECTION))
                    .px(px(13.))
                    .text_size(px(text::CUE))
                    .text_color(rgba(theme.ink3))
                    .child(NOTE)
            });
        div()
            .id("woven-settings-pane")
            .flex_1()
            .h_full()
            .overflow_y_scroll()
            .px(px(PANE_PAD))
            .pb(px(PANE_PAD))
            .bg(rgba(theme.glass_solid))
            .child(
                div()
                    .mt(px(TITLE_TOP))
                    .h(px(TITLE_HEIGHT))
                    .text_size(px(TITLE))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgba(theme.ink))
                    .child(title),
            )
            .children(groups)
            .children(note)
            .into_any_element()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Look {
    Plain,
    Lifted,
    Well,
}

fn row(
    theme: &'static Theme,
    id: impl Into<gpui::ElementId>,
    width: f32,
    icon: impl Into<SharedString>,
    label: impl Into<SharedString>,
    look: Look,
    end: Option<gpui::AnyElement>,
) -> gpui::Stateful<gpui::Div> {
    let row = div()
        .id(id)
        .flex_none()
        .w(px(width))
        .h(px(size::CELL))
        .px(px(space::CELL_PAD))
        .flex()
        .items_center()
        .gap(px(space::CELL_GAP))
        .rounded(px(radius::CELL))
        .text_size(px(text::LABEL))
        .text_color(rgba(theme.ink))
        .child(monogram(theme, size::ICON, icon))
        .child(div().flex_1().min_w_0().truncate().child(label.into()))
        .children(end);
    match look {
        Look::Lifted => row.bg(rgba(theme.lift)).shadow(vec![
            line(theme.lift_line),
            BoxShadow {
                color: rgba(theme.lift_shadow).into(),
                offset: point(px(0.), px(1.)),
                blur_radius: px(4.),
                spread_radius: px(0.),
                inset: false,
            },
        ]),
        Look::Well => row.bg(rgba(theme.well)).shadow(vec![line(theme.well_line)]),
        Look::Plain => row,
    }
}

fn cue(theme: &'static Theme, words: &str) -> gpui::Div {
    div()
        .flex_none()
        .text_size(px(text::CUE))
        .text_color(rgba(theme.ink3))
        .child(SharedString::from(words.to_owned()))
}

fn chip(
    theme: &'static Theme,
    id: impl Into<gpui::ElementId>,
    words: impl Into<SharedString>,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .flex_none()
        .h(px(22.))
        .px(px(space::CELL_PAD))
        .flex()
        .items_center()
        .rounded(px(11.))
        .bg(rgba(theme.fill))
        .hover(|chip| chip.bg(rgba(theme.fill2)))
        .text_size(px(text::CUE))
        .text_color(rgba(theme.ink2))
        .child(words.into())
}

fn switch(theme: &'static Theme, on: bool) -> gpui::Div {
    let knob = SWITCH_HEIGHT - 4.;
    div()
        .flex_none()
        .relative()
        .w(px(SWITCH_WIDTH))
        .h(px(SWITCH_HEIGHT))
        .rounded(px(SWITCH_HEIGHT / 2.))
        .bg(rgba(match on {
            true => theme.ink,
            false => theme.fill2,
        }))
        .child(
            div()
                .absolute()
                .top(px(2.))
                .left(px(match on {
                    true => SWITCH_WIDTH - knob - 2.,
                    false => 2.,
                }))
                .size(px(knob))
                .rounded_full()
                .bg(rgba(match on {
                    true => theme.glass_solid,
                    false => theme.lift,
                }))
                .shadow(vec![line(theme.lift_line)]),
        )
}

fn control(theme: &'static Theme, control: &Control) -> gpui::AnyElement {
    match control {
        Control::Switch(on) => switch(theme, *on).into_any_element(),
        Control::Choice(options, at) if options.len() <= 3 && !options.is_empty() => div()
            .flex_none()
            .flex()
            .p(px(2.))
            .gap(px(2.))
            .rounded(px(9.))
            .bg(rgba(theme.fill))
            .children(options.iter().enumerate().map(|(i, option)| {
                let picked = i == *at;
                div()
                    .h(px(20.))
                    .px(px(8.))
                    .flex()
                    .items_center()
                    .rounded(px(7.))
                    .text_size(px(text::CUE))
                    .text_color(rgba(match picked {
                        true => theme.ink,
                        false => theme.ink3,
                    }))
                    .when(picked, |seg| {
                        seg.bg(rgba(theme.lift)).shadow(vec![line(theme.lift_line)])
                    })
                    .child(*option)
            }))
            .into_any_element(),
        Control::Choice(options, at) => cue(theme, options.get(*at).copied().unwrap_or("Choose"))
            .child(" ↕")
            .into_any_element(),
        Control::Value(value) => cue(theme, value).child(" ›").into_any_element(),
        Control::Button(words) => div()
            .flex_none()
            .h(px(22.))
            .px(px(space::CELL_PAD))
            .flex()
            .items_center()
            .rounded(px(11.))
            .bg(rgba(theme.fill))
            .text_size(px(text::CUE))
            .text_color(rgba(theme.ink2))
            .child(*words)
            .into_any_element(),
    }
}

impl Focusable for SettingsView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let dark = matches!(
            window.appearance(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        );
        let theme = Theme::of(dark);
        let width: f32 = window.viewport_size().width.into();
        let rail = self.rail(theme, cx);
        let pane = self.pane(theme, width, cx);
        div()
            .id("woven-settings")
            .track_focus(&self.focus_handle)
            .size_full()
            .flex()
            .rounded(px(CORNER))
            .overflow_hidden()
            .on_key_down(cx.listener(Self::key_down))
            .child(rail)
            .child(pane)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{TestAppContext, VisualTestContext};

    use super::*;
    use crate::model::TabInfo;

    fn tab(id: u64) -> TabInfo {
        TabInfo {
            id,
            title: "Docs".into(),
            url: "https://docs.example".into(),
            pinned: false,
        }
    }

    fn space(id: u64, name: &str, profile: &str) -> Space {
        Space {
            id,
            name: name.into(),
            profile: profile.into(),
            tabs: vec![tab(id * 10), tab(id * 10 + 1)],
            selected: id * 10,
        }
    }

    fn profile(name: &str) -> Profile {
        Profile {
            name: name.into(),
            prefs: ProfilePrefs::default(),
        }
    }

    fn state() -> SettingsState {
        SettingsState::new(
            vec![
                space(1, "Home", "Personal"),
                space(2, "Work", "Work"),
                space(3, "Research", "Work"),
            ],
            vec![profile("Personal"), profile("Work")],
            2,
        )
    }

    #[test]
    fn there_are_five_rooms_and_every_pref_lives_in_a_group_of_its_room() {
        assert_eq!(
            SettingsRoom::ALL.map(SettingsRoom::name),
            [
                "General",
                "Spaces",
                "Privacy & Passwords",
                "Agents",
                "Sync & About"
            ]
        );
        for pref in Pref::ALL {
            assert!(
                pref.room().groups().contains(&pref.group()),
                "{pref:?} sits in {} which {} lacks",
                pref.group(),
                pref.room().name()
            );
        }
        let mut seen = std::collections::HashSet::new();
        assert!(
            Pref::ALL.iter().all(|pref| seen.insert(*pref)),
            "no pref listed twice"
        );
    }

    #[test]
    fn every_room_shows_at_least_one_pref() {
        let state = state();
        for room in SettingsRoom::ALL {
            let count: usize = (room.groups().iter())
                .map(|group| state.prefs_in(room, group).len())
                .sum();
            assert!(count > 0, "{} is empty", room.name());
        }
    }

    #[test]
    fn privacy_is_strict_by_default() {
        let prefs = Preferences::default();
        assert!(!prefs.crash_reports);
        assert!(!prefs.daily_counts);
        assert!(prefs.webrtc_public_interface_only);
        assert!(prefs.shield);
        assert!(prefs.clean_links);
        assert!(!prefs.mcp, "no outside app connects until you let it");
        assert!(!prefs.sync);
        let state = state();
        assert_eq!(state.get(Pref::CrashReports), Control::Switch(false));
        assert_eq!(state.get(Pref::DailyCounts), Control::Switch(false));
        assert_eq!(state.get(Pref::WebRtcPublicOnly), Control::Switch(true));
    }

    #[test]
    fn every_switch_and_choice_round_trips() {
        let mut state = state();
        for pref in Pref::ALL {
            match state.get(pref) {
                Control::Switch(before) => {
                    assert!(state.toggle(pref).is_some(), "{pref:?}");
                    assert_eq!(state.get(pref), Control::Switch(!before), "{pref:?}");
                    state.toggle(pref);
                    assert_eq!(state.get(pref), Control::Switch(before), "{pref:?}");
                }
                Control::Choice(options, before) if pref != Pref::ProfileScope => {
                    for at in 0..options.len() {
                        assert_eq!(state.choose(pref, at), Some(Change::Pref(pref)));
                        assert_eq!(state.get(pref), Control::Choice(options.clone(), at));
                    }
                    assert_eq!(
                        state.choose(pref, options.len()),
                        None,
                        "{pref:?} out of range"
                    );
                    state.choose(pref, before);
                }
                _ => assert_eq!(state.toggle(pref), None, "{pref:?} is no switch"),
            }
        }
        assert_eq!(state.prefs, Preferences::default());
    }

    #[test]
    fn cycling_a_long_choice_wraps_round() {
        let mut state = state();
        let count = SearchEngine::ALL.len();
        for _ in 0..count {
            state.cycle(Pref::SearchEngine);
        }
        assert_eq!(state.prefs.search_engine, SearchEngine::DuckDuckGo);
        state.cycle(Pref::Runner);
        assert_eq!(state.prefs.runner, Cli::Codex);
    }

    #[test]
    fn the_profile_scope_starts_on_the_current_spaces_profile() {
        let state = state();
        assert_eq!(&*state.scope().name, "Work");
        let home = SettingsState::new(state.spaces().to_vec(), state.profiles().to_vec(), 1);
        assert_eq!(&*home.scope().name, "Personal");
    }

    #[test]
    fn profile_prefs_are_shared_by_every_space_of_a_profile_and_by_no_other() {
        let mut state = state();
        assert_eq!(
            state.toggle(Pref::SavePasswords),
            Some(Change::Profile("Work".into(), Pref::SavePasswords))
        );
        assert!(state.add_site(SiteList::Sensitive, "bank.example"));
        assert!(
            !state.add_site(SiteList::Sensitive, " bank.example "),
            "no duplicates"
        );
        assert_eq!(
            state.spaces_of("Work").len(),
            2,
            "Work and Research share it"
        );
        let work = state.profile("Work").expect("work").prefs.clone();
        let personal = state.profile("Personal").expect("personal").prefs.clone();
        assert!(!work.save_passwords && personal.save_passwords);
        assert_eq!(work.sensitive, [Arc::<str>::from("bank.example")]);
        assert!(personal.sensitive.is_empty());
        state.choose(Pref::ProfileScope, 0);
        assert_eq!(state.get(Pref::SavePasswords), Control::Switch(true));
        assert!(state.list(SiteList::Sensitive).is_empty());
        assert_eq!(state.choose(Pref::ProfileScope, 9), None);
    }

    #[test]
    fn moving_a_space_to_another_profile_keeps_its_tabs() {
        let mut state = state();
        let tabs = state.spaces()[1].tabs.clone();
        assert_eq!(
            state.assign(2, "Personal"),
            Some(Change::Assign {
                space: 2,
                profile: "Personal".into()
            })
        );
        assert_eq!(&*state.spaces()[1].profile, "Personal");
        assert_eq!(state.spaces()[1].tabs, tabs, "tabs belong to the Space");
        assert_eq!(state.assign(2, "Personal"), None, "already there");
        assert_eq!(state.assign(2, "Nobody"), None, "no such profile");
        assert_eq!(state.profiles().len(), 2, "a Space never makes a profile");
        assert!(state.next_profile(2).is_some());
        assert_eq!(&*state.spaces()[1].profile, "Work", "and back again");
    }

    #[test]
    fn search_finds_prefs_across_rooms_and_escape_clears_before_closing() {
        let mut state = state();
        assert_eq!(state.results(), None);
        state.search("webrtc");
        assert_eq!(state.results(), Some(vec![Pref::WebRtcPublicOnly]));
        state.search("CRASH");
        assert_eq!(state.results(), Some(vec![Pref::CrashReports]));
        state.search("claude codex");
        assert_eq!(state.results(), Some(vec![Pref::Runner]));
        state.search("license");
        assert_eq!(state.results(), Some(vec![Pref::License]));
        state.search("passwords");
        let found = state.results().expect("searching");
        assert!(found.contains(&Pref::ManagePasswords) && found.contains(&Pref::SavePasswords));
        assert!(found.contains(&Pref::Sync), "sync mentions passwords too");
        state.search("zzzz");
        assert_eq!(state.results(), Some(Vec::new()));
        assert_eq!(state.escape(), None);
        assert_eq!(state.query(), "");
        assert_eq!(state.escape(), Some(Request::Close));
    }

    #[test]
    fn search_skips_rows_that_are_hidden() {
        let mut state = state();
        state.search("recovery");
        assert_eq!(
            state.results(),
            Some(Vec::new()),
            "signed out has no recovery words"
        );
        state.account = Some("me@example.com".into());
        assert_eq!(state.results(), Some(vec![Pref::RecoveryWords]));
    }

    #[test]
    fn sync_is_self_hostable_with_no_gate_and_about_names_the_licence() {
        let mut state = state();
        assert_eq!(state.get(Pref::Account), Control::Button("Sign In…"));
        assert_eq!(state.get(Pref::License), Control::Value(LICENSE.into()));
        assert_eq!(LICENSE, "GPL-3.0-or-later");
        assert_eq!(state.toggle(Pref::Sync), Some(Change::Pref(Pref::Sync)));
        assert!(state.prefs.sync, "sync turns on without an account check");
        state.prefs.sync_server = "https://sync.example.org".into();
        assert_eq!(
            state.get(Pref::SyncServer),
            Control::Value("https://sync.example.org".into())
        );
        let terms = format!("{:?}", Pref::ALL.map(|pref| pref.info()));
        for word in ["upgrade", "premium", "subscribe", "pro plan", "license key"] {
            assert!(!terms.to_lowercase().contains(word), "{word}");
        }
    }

    #[test]
    fn the_agents_room_holds_runner_grants_lists_and_activity() {
        let mut state = state();
        state.grants = vec![Grant {
            site: "rail.example".into(),
            agent: "Claude Code".into(),
        }];
        state.clients = vec![McpClient {
            name: "T3 Code".into(),
            connected: true,
            allowed: true,
        }];
        state.activity = (0..5)
            .map(|at| Activity {
                agent: "Claude Code".into(),
                what: format!("step {at}").into(),
                site: "rail.example".into(),
                when: "now".into(),
            })
            .collect();
        assert_eq!(state.recent_activity().len(), ACTIVITY_SHOWN);
        assert_eq!(
            state.get(Pref::DefaultAccess),
            Control::Choice(Tier::labels(), 1)
        );
        assert_eq!(
            state.set_client("T3 Code", false),
            Some(Change::Client {
                name: "T3 Code".into(),
                allowed: false
            })
        );
        assert!(matches!(state.revoke(0), Some(Change::Revoke(_))));
        assert!(state.grants.is_empty());
        assert_eq!(state.revoke(0), None);
        state.add_site(SiteList::OffLimits, "bank.example");
        assert!(matches!(
            state.unlist(SiteList::OffLimits, 0),
            Some(Change::Unlist {
                list: SiteList::OffLimits,
                ..
            })
        ));
        state.toggle(Pref::Threads);
        assert!(
            !state.shown(Pref::Runner),
            "no runner rows while threads are off"
        );
    }

    #[test]
    fn arrow_keys_move_between_rooms_and_typing_searches() {
        let mut state = state();
        state.key("down", false, None);
        state.key("down", false, None);
        assert_eq!(state.room, SettingsRoom::Privacy);
        state.key("up", false, None);
        assert_eq!(state.room, SettingsRoom::Spaces);
        state.key("z", false, Some("z"));
        state.key("o", false, Some("oom"));
        assert_eq!(state.query(), "zoom");
        assert_eq!(state.results(), Some(vec![Pref::PageZoom]));
        state.key("down", false, None);
        assert_eq!(
            state.room,
            SettingsRoom::Spaces,
            "arrows don't leave a search"
        );
        state.key("backspace", false, None);
        assert_eq!(state.query(), "zoo");
        assert_eq!(state.key("w", true, Some("w")), Some(Request::Close));
        assert_eq!(state.query(), "zoo", "a shortcut types nothing");
    }

    #[derive(Default)]
    struct Recorder {
        changes: RefCell<Vec<Change>>,
        requests: RefCell<Vec<Request>>,
    }

    impl SettingsHost for Recorder {
        fn changed(&self, change: &Change, _: &SettingsState, _: &mut App) {
            self.changes.borrow_mut().push(change.clone());
        }

        fn request(&self, request: Request, _: &mut App) {
            self.requests.borrow_mut().push(request);
        }
    }

    fn open(
        cx: &mut TestAppContext,
    ) -> (
        gpui::Entity<SettingsView>,
        Rc<Recorder>,
        &mut VisualTestContext,
    ) {
        let host = Rc::new(Recorder::default());
        let settings_host: Rc<dyn SettingsHost> = host.clone();
        let (view, cx) = cx.add_window_view(|_, cx| SettingsView::new(settings_host, state(), cx));
        cx.update(|window, cx| view.read(cx).focus_handle.clone().focus(window, cx));
        cx.run_until_parked();
        (view, host, cx)
    }

    #[gpui::test]
    fn typing_filters_and_escape_clears_then_closes(cx: &mut TestAppContext) {
        let (view, host, cx) = open(cx);
        cx.simulate_keystrokes("c r a s h");
        assert_eq!(
            view.read_with(cx, |view, _| view.state().results()),
            Some(vec![Pref::CrashReports])
        );
        cx.simulate_keystrokes("escape");
        assert_eq!(
            view.read_with(cx, |view, _| view.state().query().to_owned()),
            ""
        );
        assert!(host.requests.borrow().is_empty());
        cx.simulate_keystrokes("escape");
        assert_eq!(*host.requests.borrow(), [Request::Close]);
    }

    #[gpui::test]
    fn pressing_rows_tells_the_host_what_changed(cx: &mut TestAppContext) {
        let (view, host, cx) = open(cx);
        view.update(cx, |view, cx| {
            view.state.open(SettingsRoom::Privacy);
            view.press(Pref::CrashReports, cx);
            view.press(Pref::ClearData, cx);
            view.press(Pref::Appearance, cx);
        });
        cx.run_until_parked();
        assert!(view.read_with(cx, |view, _| view.state().prefs.crash_reports));
        assert_eq!(
            *host.changes.borrow(),
            [
                Change::Pref(Pref::CrashReports),
                Change::Pref(Pref::Appearance)
            ]
        );
        assert_eq!(*host.requests.borrow(), [Request::Pref(Pref::ClearData)]);
        for room in SettingsRoom::ALL {
            view.update(cx, |view, cx| {
                view.update_state(cx, |state| state.open(room))
            });
            cx.run_until_parked();
        }
    }
}
