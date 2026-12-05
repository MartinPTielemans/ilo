use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    App, BoxShadow, ClickEvent, Context, FocusHandle, Focusable, FontWeight, KeyDownEvent,
    PathBuilder, Render, SharedString, Window, canvas, div, point, prelude::*, px, rgba,
};
use woven_agents::tier::Tier;

use crate::button::icon_button;
use crate::cell::{Glyph, glyph, line};
use crate::edge_sense::Slimming;
use crate::field::{Effort, ModelChoice};
use crate::glass;
use crate::icon::{Icon, icon};
use crate::model::{self, ActivityEntry, SiteGrant, SpaceSummary as Space, SurfaceStyle};
use crate::sheet::badge;
use crate::tokens::{Theme, radius, size, space, text};
use crate::view::theme_of;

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
pub const CATEGORY: f32 = 28.;
pub const MARK: f32 = 56.;
pub const MARK_STROKE: f32 = 0.055;
pub const MARK_GAP: f32 = 0.025;
pub const WEBSITE: &str = "wovenbrowser.com";
pub const SOURCE: &str = "github.com/tielemans-dev/woven";
pub const LICENSE: &str = "GPL-3.0-or-later";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Category {
    General,
    Agents,
    Features,
}

impl Category {
    pub const ALL: [Category; 3] = [Category::General, Category::Agents, Category::Features];

    pub fn name(self) -> &'static str {
        match self {
            Category::General => "General",
            Category::Agents => "Agents",
            Category::Features => "Features",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SettingsRoom {
    General,
    SpacesProfiles,
    PrivacyPasswords,
    Shortcuts,
    SyncAccount,
    Providers,
    Threads,
    ActivityLog,
    BrowsingDev,
    LinkRouting,
    About,
}

impl SettingsRoom {
    pub const ALL: [SettingsRoom; 11] = [
        SettingsRoom::General,
        SettingsRoom::SpacesProfiles,
        SettingsRoom::PrivacyPasswords,
        SettingsRoom::Shortcuts,
        SettingsRoom::SyncAccount,
        SettingsRoom::Providers,
        SettingsRoom::Threads,
        SettingsRoom::ActivityLog,
        SettingsRoom::BrowsingDev,
        SettingsRoom::LinkRouting,
        SettingsRoom::About,
    ];

    pub fn name(self) -> &'static str {
        match self {
            SettingsRoom::General => "General",
            SettingsRoom::SpacesProfiles => "Spaces & Profiles",
            SettingsRoom::PrivacyPasswords => "Privacy & Passwords",
            SettingsRoom::Shortcuts => "Shortcuts",
            SettingsRoom::SyncAccount => "Sync & Account",
            SettingsRoom::Providers => "Providers",
            SettingsRoom::Threads => "Threads",
            SettingsRoom::ActivityLog => "Activity Log",
            SettingsRoom::BrowsingDev => "Browsing & Dev Mode",
            SettingsRoom::LinkRouting => "Link Routing",
            SettingsRoom::About => "About",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            SettingsRoom::General => Icon::Settings,
            SettingsRoom::SpacesProfiles => Icon::Spaces,
            SettingsRoom::PrivacyPasswords => Icon::Lock,
            SettingsRoom::Shortcuts => Icon::Keyboard,
            SettingsRoom::SyncAccount => Icon::Sync,
            SettingsRoom::Providers => Icon::Agent,
            SettingsRoom::Threads => Icon::Ask,
            SettingsRoom::ActivityLog => Icon::Log,
            SettingsRoom::BrowsingDev => Icon::Tune,
            SettingsRoom::LinkRouting => Icon::Link,
            SettingsRoom::About => Icon::Info,
        }
    }

    pub fn category(self) -> Option<Category> {
        match self {
            SettingsRoom::General
            | SettingsRoom::SpacesProfiles
            | SettingsRoom::PrivacyPasswords
            | SettingsRoom::Shortcuts
            | SettingsRoom::SyncAccount => Some(Category::General),
            SettingsRoom::Providers | SettingsRoom::Threads | SettingsRoom::ActivityLog => {
                Some(Category::Agents)
            }
            SettingsRoom::BrowsingDev | SettingsRoom::LinkRouting => Some(Category::Features),
            SettingsRoom::About => None,
        }
    }

    pub fn groups(self) -> &'static [&'static str] {
        match self {
            SettingsRoom::General => &["Browsing", "Downloads", "Tabs"],
            SettingsRoom::SpacesProfiles => &["Spaces", "Profiles", "Bring in, take out"],
            SettingsRoom::PrivacyPasswords => {
                &["Profile", "Shield", "Browsing", "Passwords", "Reports"]
            }
            SettingsRoom::Shortcuts => &["Keyboard", "Tabs"],
            SettingsRoom::SyncAccount => &["Sync"],
            SettingsRoom::Providers => {
                &["Providers", "Private windows", "Local MCP server", "Access"]
            }
            SettingsRoom::Threads => &["Threads", "Blocked sites", "Remembered site permissions"],
            SettingsRoom::ActivityLog => &["Activity"],
            SettingsRoom::BrowsingDev => &["Look", "Browsing", "Developer"],
            SettingsRoom::LinkRouting => &["Rules", "Links"],
            SettingsRoom::About => &["Updates", "Links"],
        }
    }
}

pub trait Choice: Copy + PartialEq + 'static {
    const ALL: &'static [Self];
    fn label(self) -> &'static str;

    fn index(self) -> usize {
        Self::ALL.iter().position(|&it| it == self).unwrap_or(0)
    }

    fn labels() -> Vec<Arc<str>> {
        Self::ALL.iter().map(|it| it.label().into()).collect()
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

macro_rules! labels {
    ($name:ty { $($variant:path => $label:literal),+ $(,)? }) => {
        impl Choice for $name {
            const ALL: &'static [Self] = &[$($variant),+];

            fn label(self) -> &'static str {
                match self {
                    $($variant => $label),+
                }
            }
        }
    };
}

choice!(Startup { Restore => "Bring back my windows", Fresh => "Start fresh" });
choice!(Appearance { System => "Auto", Light => "Light", Dark => "Dark" });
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
choice!(ReleaseTrack { Official => "Official", Nightly => "Nightly" });
choice!(Sidebar { AutoHide => "Auto-hide", Pinned => "Pinned" });
choice!(AddressPill { Smart => "Smart", Minimal => "Minimal" });
choice!(Notify { Always => "Always", NeedsMe => "When it needs me", Never => "Never" });
choice!(ActivityFilter { All => "All events", Actions => "Actions", Refused => "Refused" });

labels!(SurfaceStyle { SurfaceStyle::Glass => "Glass", SurfaceStyle::Solid => "Solid" });
labels!(Tier { Tier::Look => "Look", Tier::Work => "Work", Tier::Full => "Full" });
labels!(Effort { Effort::Low => "Low", Effort::Medium => "Medium", Effort::High => "High" });

impl Sidebar {
    pub fn slimming(self) -> Slimming {
        match self {
            Sidebar::AutoHide => Slimming::Automatic,
            Sidebar::Pinned => Slimming::AlwaysRail,
        }
    }
}

impl ActivityFilter {
    pub fn keeps(self, entry: &ActivityEntry) -> bool {
        match self {
            ActivityFilter::All => true,
            ActivityFilter::Actions => !entry.refused(),
            ActivityFilter::Refused => entry.refused(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Control {
    Switch(bool),
    Choice(Vec<Arc<str>>, usize),
    Value(Arc<str>),
    Button(&'static str),
}

macro_rules! prefs {
    ($($pref:ident => ($room:ident, $group:literal, $label:literal, $terms:literal)),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Pref {
            $($pref),+
        }

        impl Pref {
            pub const ALL: &'static [Pref] = &[$(Pref::$pref),+];

            fn info(self) -> (SettingsRoom, &'static str, &'static str, &'static str) {
                match self {
                    $(Pref::$pref => (SettingsRoom::$room, $group, $label, $terms)),+
                }
            }
        }
    };
}

prefs! {
    DefaultBrowser => (General, "Browsing", "Default browser", "make default"),
    SearchEngine => (General, "Browsing", "Search engine", "search with"),
    Startup => (General, "Browsing", "When woven opens", "startup restore windows launch"),
    AskBeforeQuitting => (General, "Browsing", "Ask before quitting", "quit"),
    Downloads => (General, "Downloads", "Save downloads to", "folder"),
    AskWhereToSave => (General, "Downloads", "Ask where to save each file", "download"),
    ArchiveAfter => (General, "Tabs", "Archive Today tabs after", "close history"),
    UnloadIdleTabs => (General, "Tabs", "Unload tabs you haven't looked at", "memory battery sleep"),
    PageZoom => (General, "Tabs", "Page zoom", "size scale"),
    NewSpace => (SpacesProfiles, "Spaces", "New Space", "create add"),
    NewProfile => (SpacesProfiles, "Profiles", "New profile", "create add logins cookies"),
    AskBeforeProfileMove => (SpacesProfiles, "Profiles", "Ask before moving a tab to another profile", "logins cookies"),
    Import => (SpacesProfiles, "Bring in, take out", "Import from another browser", "chrome safari firefox bookmarks"),
    Export => (SpacesProfiles, "Bring in, take out", "Export Spaces as Markdown", "backup"),
    RestoreBackup => (SpacesProfiles, "Bring in, take out", "Restore earlier Spaces", "backup undo"),
    ProfileScope => (PrivacyPasswords, "Profile", "Settings below are for", "profile scope"),
    Shield => (PrivacyPasswords, "Shield", "Block ads and trackers", "adblock content blocker"),
    ShieldExceptions => (PrivacyPasswords, "Shield", "Sites that show ads", "allow exceptions"),
    MyFilters => (PrivacyPasswords, "Shield", "My filters", "lists rules"),
    CleanLinks => (PrivacyPasswords, "Browsing", "Copy links without tracking", "utm clean url"),
    SiteNotifications => (PrivacyPasswords, "Browsing", "Let sites ask to send notifications", "push"),
    WebRtcPublicOnly => (PrivacyPasswords, "Browsing", "Keep your local address out of calls", "webrtc relay ip leak"),
    SitePermissions => (PrivacyPasswords, "Browsing", "What sites may do", "camera microphone location permissions"),
    ClearData => (PrivacyPasswords, "Browsing", "Browsing data", "clear history cookies cache"),
    SavePasswords => (PrivacyPasswords, "Passwords", "Offer to save passwords", "logins keychain"),
    AgentAutofill => (PrivacyPasswords, "Passwords", "Let agents autofill logins", "agent sign in fill"),
    ManagePasswords => (PrivacyPasswords, "Passwords", "Passwords", "logins vault"),
    ManagePasskeys => (PrivacyPasswords, "Passwords", "Passkeys", "webauthn"),
    SaveAddresses => (PrivacyPasswords, "Passwords", "Save and fill addresses", "autofill"),
    SavePayments => (PrivacyPasswords, "Passwords", "Save and fill payment methods", "autofill cards"),
    CrashReports => (PrivacyPasswords, "Reports", "Send crash reports", "sentry eu telemetry diagnostics"),
    DailyCounts => (PrivacyPasswords, "Reports", "Send an anonymous daily ping", "usage count telemetry analytics"),
    PrivacyPolicy => (PrivacyPasswords, "Reports", "Privacy policy", "services"),
    PinnedInNumberKeys => (Shortcuts, "Tabs", "Include Pinned tabs in ⌘1–⌘8", "favorites number keys"),
    LastTabOnNine => (Shortcuts, "Tabs", "⌘9 goes to the last tab", "ninth"),
    ResetShortcuts => (Shortcuts, "Keyboard", "Reset all shortcuts", "keys hotkeys keyboard defaults"),
    Sync => (SyncAccount, "Sync", "Sync Spaces, tabs and passwords", "end to end encrypted"),
    Account => (SyncAccount, "Sync", "Account", "sign in"),
    SyncServer => (SyncAccount, "Sync", "Server", "self-host"),
    Devices => (SyncAccount, "Sync", "Devices", "pair"),
    RecoveryWords => (SyncAccount, "Sync", "Recovery words", "key"),
    DeleteAccount => (SyncAccount, "Sync", "Delete account", "remove"),
    AddProvider => (Providers, "Providers", "Add provider…", "connect claude codex model"),
    Mcp => (Providers, "Local MCP server", "Let apps connect over MCP", "server other apps"),
    CopyConfig => (Providers, "Local MCP server", "MCP config", "copy json"),
    InstallCli => (Providers, "Local MCP server", "Woven CLI", "command line install"),
    PrivateThreads => (Providers, "Private windows", "Allow agent threads in Private windows", "incognito"),
    McpAccess => (Providers, "Access", "Default access", "look work full tier permission"),
    Threads => (Threads, "Threads", "Let your threads use Woven", "assistant tasks"),
    ThreadAccess => (Threads, "Threads", "Access mode", "look work full tier level"),
    DefaultModel => (Threads, "Threads", "Default model", "provider model"),
    ReasoningEffort => (Threads, "Threads", "Reasoning effort", "thinking"),
    SeeTabs => (Threads, "Threads", "Let threads see your open tabs", "titles"),
    NotifyMe => (Threads, "Threads", "Notify me", "notifications alert"),
    AddBlocked => (Threads, "Blocked sites", "Block a site…", "fence bank off limits"),
    Theme => (BrowsingDev, "Look", "Appearance", "theme dark light mode"),
    Surface => (BrowsingDev, "Look", "Surface", "glass solid translucent material"),
    Sidebar => (BrowsingDev, "Look", "Sidebar", "auto hide pinned rail slim"),
    AddressPill => (BrowsingDev, "Look", "Address pill", "url smart minimal top"),
    LinkPeek => (BrowsingDev, "Browsing", "Shift-click opens links in Peek", "preview"),
    DragToSplit => (BrowsingDev, "Browsing", "Drag a tab past the sidebar to split", "side by side"),
    DeveloperMode => (BrowsingDev, "Developer", "Developer Mode on localhost", "dev tools local"),
    AddLinkRule => (LinkRouting, "Rules", "Add rule…", "route site space profile"),
    LinksFromApps => (LinkRouting, "Links", "Links from other apps open in", "default space"),
    SignInPeek => (LinkRouting, "Links", "Open sign-in pop-ups in Peek", "oauth login"),
    AutoUpdate => (About, "Updates", "Automatic updates", "check background"),
    ReleaseTrack => (About, "Updates", "Channel", "nightly official release track"),
    CheckNow => (About, "Updates", "Check for updates", "version"),
    Website => (About, "Links", "Website", "home page"),
    Source => (About, "Links", "Source", "code github gpl license"),
    Licences => (About, "Links", "Open-source licences", "gpl license credits"),
}

impl Pref {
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
            Pref::SavePasswords | Pref::SaveAddresses | Pref::SavePayments | Pref::AgentAutofill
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
    pub theme: Appearance,
    pub surface: SurfaceStyle,
    pub search_engine: SearchEngine,
    pub startup: Startup,
    pub ask_before_quitting: bool,
    pub downloads: Arc<str>,
    pub ask_where_to_save: bool,
    pub archive_after: ArchiveAfter,
    pub unload_idle_tabs: bool,
    pub page_zoom: PageZoom,
    pub ask_before_profile_move: bool,
    pub shield: bool,
    pub clean_links: bool,
    pub site_notifications: bool,
    pub webrtc_public_interface_only: bool,
    pub crash_reports: bool,
    pub daily_counts: bool,
    pub pinned_in_number_keys: bool,
    pub last_tab_on_nine: bool,
    pub sync: bool,
    pub sync_server: Arc<str>,
    pub mcp: bool,
    pub mcp_access: Tier,
    pub threads: bool,
    pub thread_access: Tier,
    pub default_model: usize,
    pub effort: Effort,
    pub see_tabs: bool,
    pub notify: Notify,
    pub private_threads: bool,
    pub sidebar: Sidebar,
    pub address_pill: AddressPill,
    pub link_peek: bool,
    pub drag_to_split: bool,
    pub developer_mode: bool,
    pub links_from_apps: Arc<str>,
    pub sign_in_peek: bool,
    pub auto_update: bool,
    pub release_track: ReleaseTrack,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            theme: Appearance::System,
            surface: SurfaceStyle::Glass,
            search_engine: SearchEngine::DuckDuckGo,
            startup: Startup::Restore,
            ask_before_quitting: false,
            downloads: "Downloads".into(),
            ask_where_to_save: false,
            archive_after: ArchiveAfter::Hours12,
            unload_idle_tabs: true,
            page_zoom: PageZoom::P100,
            ask_before_profile_move: true,
            shield: true,
            clean_links: true,
            site_notifications: true,
            webrtc_public_interface_only: true,
            crash_reports: false,
            daily_counts: false,
            pinned_in_number_keys: true,
            last_tab_on_nine: true,
            sync: false,
            sync_server: "Not set".into(),
            mcp: false,
            mcp_access: Tier::Look,
            threads: true,
            thread_access: Tier::default(),
            default_model: 0,
            effort: Effort::default(),
            see_tabs: true,
            notify: Notify::NeedsMe,
            private_threads: false,
            sidebar: Sidebar::AutoHide,
            address_pill: AddressPill::Smart,
            link_peek: true,
            drag_to_split: true,
            developer_mode: false,
            links_from_apps: "The Space in front".into(),
            sign_in_peek: true,
            auto_update: true,
            release_track: ReleaseTrack::Official,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ProfilePrefs {
    pub save_passwords: bool,
    pub agent_autofill: bool,
    pub save_addresses: bool,
    pub save_payments: bool,
    pub blocked: Vec<Arc<str>>,
}

impl Default for ProfilePrefs {
    fn default() -> Self {
        Self {
            save_passwords: true,
            agent_autofill: false,
            save_addresses: true,
            save_payments: false,
            blocked: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Profile {
    pub name: Arc<str>,
    pub prefs: ProfilePrefs,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Provider {
    pub name: Arc<str>,
    pub connected: bool,
    pub busy: bool,
    pub status: Arc<str>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shortcut {
    pub action: Arc<str>,
    pub keys: Arc<str>,
}

pub fn default_shortcuts() -> Vec<Shortcut> {
    [
        ("New tab", "⌘T"),
        ("Find on page", "⌘F"),
        ("Close tab", "⌘W"),
        ("Reopen closed tab", "⇧⌘T"),
        ("Show or hide the sidebar", "⌘S"),
        ("Copy link", "⇧⌘C"),
        ("Open in Peek", "⇧⌘O"),
        ("Next Space", "⌥⌘→"),
        ("Previous Space", "⌥⌘←"),
        ("Settings", "⌘,"),
    ]
    .into_iter()
    .map(|(action, keys)| Shortcut {
        action: action.into(),
        keys: keys.into(),
    })
    .collect()
}

#[derive(Clone, Debug, PartialEq)]
pub struct LinkRule {
    pub site: Arc<str>,
    pub space: u64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AboutInfo {
    pub version: Arc<str>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Change {
    Pref(Pref),
    Profile(Arc<str>, Pref),
    Assign { space: u64, profile: Arc<str> },
    Revoke(SiteGrant),
    Unblock { profile: Arc<str>, site: Arc<str> },
    Shortcuts,
    LinkRules,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Request {
    Pref(Pref),
    Provider(Arc<str>),
    RenameSpace(u64),
    DeleteSpace(u64),
    Rebind(usize),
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
    pub providers: Vec<Provider>,
    pub models: Vec<ModelChoice>,
    pub grants: Vec<SiteGrant>,
    pub activity: Vec<ActivityEntry>,
    activity_query: String,
    pub activity_filter: ActivityFilter,
    expanded: Option<usize>,
    pub is_default: bool,
    pub account: Option<Arc<str>>,
    pub shortcuts: Vec<Shortcut>,
    pub link_rules: Vec<LinkRule>,
    pub about: AboutInfo,
}

impl SettingsState {
    pub fn new(
        spaces: Vec<Space>,
        profiles: Vec<Profile>,
        current_space: u64,
        about: AboutInfo,
    ) -> Self {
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
            providers: Vec::new(),
            models: Vec::new(),
            grants: Vec::new(),
            activity: Vec::new(),
            activity_query: String::new(),
            activity_filter: ActivityFilter::All,
            expanded: None,
            is_default: false,
            account: None,
            shortcuts: default_shortcuts(),
            link_rules: Vec::new(),
            about,
        }
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    pub fn activity_query(&self) -> &str {
        &self.activity_query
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

    fn typing_into(&mut self) -> &mut String {
        match self.room == SettingsRoom::ActivityLog && self.query.is_empty() {
            true => &mut self.activity_query,
            false => &mut self.query,
        }
    }

    pub fn type_text(&mut self, typed: &str) {
        let into = self.typing_into();
        into.extend(typed.chars().filter(|c| !c.is_control()));
        self.expanded = None;
    }

    pub fn backspace(&mut self) {
        self.typing_into().pop();
    }

    pub fn results(&self) -> Option<Vec<Pref>> {
        let query = self.query.trim();
        match query.is_empty() {
            true => None,
            false => Some(
                (Pref::ALL.iter().copied())
                    .filter(|pref| self.shown(*pref) && pref.matches(query))
                    .collect(),
            ),
        }
    }

    pub fn escape(&mut self) -> Option<Request> {
        match (self.query.is_empty(), self.activity_query.is_empty()) {
            (false, _) => self.query.clear(),
            (true, false) if self.room == SettingsRoom::ActivityLog => self.activity_query.clear(),
            _ => return Some(Request::Close),
        }
        None
    }

    pub fn shown(&self, pref: Pref) -> bool {
        let signed_in = self.account.is_some();
        match pref {
            Pref::RecoveryWords | Pref::DeleteAccount => signed_in,
            Pref::SyncServer => !signed_in,
            Pref::Devices
            | Pref::ShieldExceptions
            | Pref::MyFilters
            | Pref::AddBlocked
            | Pref::AddLinkRule
            | Pref::DeveloperMode => false,
            Pref::ThreadAccess
            | Pref::DefaultModel
            | Pref::ReasoningEffort
            | Pref::SeeTabs
            | Pref::NotifyMe
            | Pref::PrivateThreads => self.prefs.threads,
            Pref::McpAccess | Pref::CopyConfig => self.prefs.mcp,
            _ => true,
        }
    }

    pub fn prefs_in(&self, room: SettingsRoom, group: &str) -> Vec<Pref> {
        (Pref::ALL.iter().copied())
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
            Pref::AskBeforeProfileMove => p.ask_before_profile_move,
            Pref::Shield => p.shield,
            Pref::CleanLinks => p.clean_links,
            Pref::SiteNotifications => p.site_notifications,
            Pref::WebRtcPublicOnly => p.webrtc_public_interface_only,
            Pref::CrashReports => p.crash_reports,
            Pref::DailyCounts => p.daily_counts,
            Pref::PinnedInNumberKeys => p.pinned_in_number_keys,
            Pref::LastTabOnNine => p.last_tab_on_nine,
            Pref::Sync => p.sync,
            Pref::Mcp => p.mcp,
            Pref::Threads => p.threads,
            Pref::SeeTabs => p.see_tabs,
            Pref::PrivateThreads => p.private_threads,
            Pref::LinkPeek => p.link_peek,
            Pref::DragToSplit => p.drag_to_split,
            Pref::DeveloperMode => p.developer_mode,
            Pref::SignInPeek => p.sign_in_peek,
            Pref::AutoUpdate => p.auto_update,
            Pref::SavePasswords => scoped.save_passwords,
            Pref::AgentAutofill => scoped.agent_autofill,
            Pref::SaveAddresses => scoped.save_addresses,
            Pref::SavePayments => scoped.save_payments,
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
            Pref::AskBeforeProfileMove => &mut p.ask_before_profile_move,
            Pref::Shield => &mut p.shield,
            Pref::CleanLinks => &mut p.clean_links,
            Pref::SiteNotifications => &mut p.site_notifications,
            Pref::WebRtcPublicOnly => &mut p.webrtc_public_interface_only,
            Pref::CrashReports => &mut p.crash_reports,
            Pref::DailyCounts => &mut p.daily_counts,
            Pref::PinnedInNumberKeys => &mut p.pinned_in_number_keys,
            Pref::LastTabOnNine => &mut p.last_tab_on_nine,
            Pref::Sync => &mut p.sync,
            Pref::Mcp => &mut p.mcp,
            Pref::Threads => &mut p.threads,
            Pref::SeeTabs => &mut p.see_tabs,
            Pref::PrivateThreads => &mut p.private_threads,
            Pref::LinkPeek => &mut p.link_peek,
            Pref::DragToSplit => &mut p.drag_to_split,
            Pref::DeveloperMode => &mut p.developer_mode,
            Pref::SignInPeek => &mut p.sign_in_peek,
            Pref::AutoUpdate => &mut p.auto_update,
            Pref::SavePasswords => &mut scoped.save_passwords,
            Pref::AgentAutofill => &mut scoped.agent_autofill,
            Pref::SaveAddresses => &mut scoped.save_addresses,
            Pref::SavePayments => &mut scoped.save_payments,
            _ => return None,
        })
    }

    fn choice(&self, pref: Pref) -> Option<(Vec<Arc<str>>, usize)> {
        fn of<C: Choice>(it: C) -> Option<(Vec<Arc<str>>, usize)> {
            Some((C::labels(), it.index()))
        }
        let p = &self.prefs;
        match pref {
            Pref::Theme => of(p.theme),
            Pref::Surface => of(p.surface),
            Pref::SearchEngine => of(p.search_engine),
            Pref::Startup => of(p.startup),
            Pref::ArchiveAfter => of(p.archive_after),
            Pref::PageZoom => of(p.page_zoom),
            Pref::McpAccess => of(p.mcp_access),
            Pref::ThreadAccess => of(p.thread_access),
            Pref::ReasoningEffort => of(p.effort),
            Pref::NotifyMe => of(p.notify),
            Pref::Sidebar => of(p.sidebar),
            Pref::AddressPill => of(p.address_pill),
            Pref::ReleaseTrack => of(p.release_track),
            Pref::DefaultModel if !self.models.is_empty() => Some((
                self.models
                    .iter()
                    .map(|model| model.label.clone())
                    .collect(),
                p.default_model.min(self.models.len() - 1),
            )),
            Pref::ProfileScope => Some((
                self.profiles
                    .iter()
                    .map(|profile| profile.name.clone())
                    .collect(),
                self.scope.min(self.profiles.len().saturating_sub(1)),
            )),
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
                true => Control::Value("Woven is your default".into()),
                false => Control::Button("Make Default"),
            },
            Pref::Downloads => Control::Value(p.downloads.clone()),
            Pref::LinksFromApps => Control::Value(p.links_from_apps.clone()),
            Pref::SyncServer => Control::Value(p.sync_server.clone()),
            Pref::DefaultModel => Control::Button("Add Provider…"),
            Pref::Account => match &self.account {
                Some(account) => Control::Value(account.clone()),
                None => Control::Button("Sign In…"),
            },
            Pref::Website => Control::Value(WEBSITE.into()),
            Pref::Source => Control::Value(format!("{SOURCE} · {LICENSE}").into()),
            Pref::ResetShortcuts => Control::Button("Reset"),
            Pref::AddLinkRule => Control::Button("Add Rule…"),
            Pref::CheckNow => Control::Button("Check Now"),
            Pref::ClearData => Control::Button("Clear…"),
            Pref::DeleteAccount => Control::Button("Delete…"),
            Pref::NewSpace | Pref::NewProfile => Control::Button("New…"),
            Pref::Import | Pref::RestoreBackup => Control::Button("Choose…"),
            Pref::Export => Control::Button("Export…"),
            Pref::AddBlocked => Control::Button("Add Site…"),
            Pref::AddProvider => Control::Button("Add…"),
            Pref::CopyConfig => Control::Button("Copy Config"),
            Pref::InstallCli => Control::Button("Install"),
            _ => Control::Button("Open"),
        }
    }

    pub fn version_line(&self) -> String {
        let version = self.about.version.trim();
        match version.is_empty() {
            true => "Woven".into(),
            false => format!("Woven {version}"),
        }
    }

    pub fn nightly(&self) -> bool {
        self.prefs.release_track == ReleaseTrack::Nightly
    }

    pub fn profile_names(&self) -> Vec<Arc<str>> {
        (self.profiles.iter())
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
        let models = self.models.len();
        let p = &mut self.prefs;
        match pref {
            Pref::Theme => set(&mut p.theme, at)?,
            Pref::Surface => set(&mut p.surface, at)?,
            Pref::SearchEngine => set(&mut p.search_engine, at)?,
            Pref::Startup => set(&mut p.startup, at)?,
            Pref::ArchiveAfter => set(&mut p.archive_after, at)?,
            Pref::PageZoom => set(&mut p.page_zoom, at)?,
            Pref::McpAccess => set(&mut p.mcp_access, at)?,
            Pref::ThreadAccess => set(&mut p.thread_access, at)?,
            Pref::ReasoningEffort => set(&mut p.effort, at)?,
            Pref::NotifyMe => set(&mut p.notify, at)?,
            Pref::Sidebar => set(&mut p.sidebar, at)?,
            Pref::AddressPill => set(&mut p.address_pill, at)?,
            Pref::ReleaseTrack => set(&mut p.release_track, at)?,
            Pref::DefaultModel => {
                (at < models).then_some(())?;
                p.default_model = at;
            }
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
        let current = (self.spaces.iter().find(|entry| entry.id == space)?)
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

    pub fn revoke(&mut self, at: usize) -> Option<Change> {
        (at < self.grants.len()).then(|| Change::Revoke(self.grants.remove(at)))
    }

    pub fn blocked(&self) -> &[Arc<str>] {
        &self.scope().prefs.blocked
    }

    pub fn block(&mut self, site: &str) -> bool {
        let site = site.trim();
        let blocked = &mut self.profiles[self.scope].prefs.blocked;
        match site.is_empty() || blocked.iter().any(|it| &**it == site) {
            true => false,
            false => {
                blocked.push(site.into());
                true
            }
        }
    }

    pub fn unblock(&mut self, at: usize) -> Option<Change> {
        let profile = self.scope().name.clone();
        let blocked = &mut self.profiles[self.scope].prefs.blocked;
        (at < blocked.len()).then(|| Change::Unblock {
            profile,
            site: blocked.remove(at),
        })
    }

    pub fn rebind(&mut self, at: usize, keys: &str) -> Option<Change> {
        let keys = keys.trim();
        let taken = (self.shortcuts.iter().enumerate())
            .any(|(other, shortcut)| other != at && &*shortcut.keys == keys);
        if keys.is_empty() || taken {
            return None;
        }
        let shortcut = self.shortcuts.get_mut(at)?;
        (&*shortcut.keys != keys).then_some(())?;
        shortcut.keys = keys.into();
        Some(Change::Shortcuts)
    }

    pub fn reset_shortcuts(&mut self) -> Option<Change> {
        let defaults = default_shortcuts();
        (self.shortcuts != defaults).then(|| {
            self.shortcuts = defaults;
            Change::Shortcuts
        })
    }

    pub fn space_name(&self, id: u64) -> Option<&str> {
        (self.spaces.iter())
            .find(|space| space.id == id)
            .map(|space| &*space.name)
    }

    pub fn add_rule(&mut self, site: &str, space: u64) -> Option<Change> {
        let site = site.trim().to_lowercase();
        let known = self.spaces.iter().any(|entry| entry.id == space);
        let taken = self.link_rules.iter().any(|rule| *rule.site == *site);
        (known && !site.is_empty() && !taken).then_some(())?;
        self.link_rules.push(LinkRule {
            site: site.into(),
            space,
        });
        Some(Change::LinkRules)
    }

    pub fn next_rule_space(&mut self, at: usize) -> Option<Change> {
        let rule = self.link_rules.get(at)?;
        let ids: Vec<u64> = self.spaces.iter().map(|space| space.id).collect();
        let now = ids.iter().position(|id| *id == rule.space).unwrap_or(0);
        let next = *ids.get((now + 1) % ids.len().max(1))?;
        (next != rule.space).then_some(())?;
        self.link_rules[at].space = next;
        Some(Change::LinkRules)
    }

    pub fn remove_rule(&mut self, at: usize) -> Option<Change> {
        (at < self.link_rules.len()).then(|| {
            self.link_rules.remove(at);
            Change::LinkRules
        })
    }

    pub fn route(&self, host: &str) -> Option<&Space> {
        let host = host.to_lowercase();
        let rule = self.link_rules.iter().find(|rule| {
            host == *rule.site
                || host
                    .strip_suffix(&*rule.site)
                    .is_some_and(|rest| rest.ends_with('.'))
        })?;
        self.spaces.iter().find(|space| space.id == rule.space)
    }

    pub fn activity_shown(&self) -> Vec<(usize, &ActivityEntry)> {
        let query = self.activity_query.trim();
        (self.activity.iter().enumerate())
            .filter(|(_, entry)| self.activity_filter.keeps(entry))
            .filter(|(_, entry)| query.is_empty() || entry.matches(query))
            .collect()
    }

    pub fn expanded(&self) -> Option<usize> {
        self.expanded
    }

    pub fn expand(&mut self, at: usize) {
        self.expanded = match self.expanded == Some(at) {
            true => None,
            false => Some(at),
        };
    }

    pub fn cycle_filter(&mut self) {
        let at = self.activity_filter.index();
        self.activity_filter = ActivityFilter::ALL[(at + 1) % ActivityFilter::ALL.len()];
        self.expanded = None;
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
        if pref == Pref::ResetShortcuts {
            self.state.reset_shortcuts();
            return self.apply(Some(Change::Shortcuts), cx);
        }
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

    fn room_row(
        &self,
        theme: &'static Theme,
        room: SettingsRoom,
        width: f32,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let searching = !self.state.query().is_empty();
        let look = match room == self.state.room && !searching {
            true => Look::Lifted,
            false => Look::Plain,
        };
        row(
            theme,
            ("woven-settings-room", room as usize),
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
        .into_any_element()
    }

    fn rail(&self, theme: &'static Theme, cx: &mut Context<Self>) -> gpui::AnyElement {
        let width = RAIL_WIDTH - 2. * space::SHEET_PAD;
        let query = self.state.query();
        let search: SharedString = match query.is_empty() {
            true => "Search".into(),
            false => query.to_owned().into(),
        };
        let searching = !query.is_empty();
        let surface = self.state.prefs.surface;
        let categories: Vec<gpui::AnyElement> = (Category::ALL.into_iter())
            .flat_map(|category| {
                let label = div()
                    .h(px(CATEGORY))
                    .px(px(space::CELL_PAD))
                    .flex()
                    .items_end()
                    .pb(px(4.))
                    .text_size(px(text::CUE))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgba(theme.ink3))
                    .child(category.name())
                    .into_any_element();
                let rooms = (SettingsRoom::ALL.into_iter())
                    .filter(move |room| room.category() == Some(category))
                    .map(|room| self.room_row(theme, room, width, cx))
                    .collect::<Vec<_>>();
                std::iter::once(label).chain(rooms)
            })
            .collect();
        div()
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
            .bg(glass::fill(theme, surface))
            .when(glass::translucent(surface), |rail| {
                rail.child(glass::plate(0., glass::dark(theme)))
            })
            .child(
                row(
                    theme,
                    "woven-settings-search",
                    width,
                    Icon::Search,
                    search,
                    Look::Well,
                    None,
                )
                .text_color(rgba(match searching {
                    true => theme.ink,
                    false => theme.ink3,
                })),
            )
            .children(categories)
            .child(div().flex_1())
            .child(self.room_row(theme, SettingsRoom::About, width, cx))
            .into_any_element()
    }

    fn pref_row(
        &self,
        theme: &'static Theme,
        pref: Pref,
        width: f32,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let end = control(theme, &self.state.get(pref));
        text_row(
            theme,
            ("woven-pref", pref as usize),
            width,
            pref.label(),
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
            (SettingsRoom::SpacesProfiles, "Spaces") => (state.spaces.iter().enumerate())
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
                    text_row(
                        theme,
                        ("woven-space", at),
                        width,
                        space.name.to_string(),
                        Some(end),
                    )
                    .into_any_element()
                })
                .collect(),
            (SettingsRoom::Providers, "Providers") => (state.providers.iter().enumerate())
                .map(|(at, provider)| {
                    let name = provider.name.clone();
                    let dot = div()
                        .flex_none()
                        .size(px(size::STATUS_DOT))
                        .rounded_full()
                        .bg(rgba(match (provider.busy, provider.connected) {
                            (true, _) => theme.signal,
                            (false, true) => theme.ink2,
                            (false, false) => theme.ink4,
                        }));
                    let note = (!provider.status.is_empty()).then(|| cue(theme, &provider.status));
                    let action: gpui::AnyElement = match (provider.busy, provider.connected) {
                        (true, _) => div()
                            .flex()
                            .items_center()
                            .gap(px(space::CELL_GAP))
                            .child(dot)
                            .children(note)
                            .child(
                                chip(theme, ("woven-provider-cancel", at), "Cancel").on_click(
                                    self.listener(cx, move |view, cx| {
                                        view.host.request(Request::Provider(name.clone()), cx)
                                    }),
                                ),
                            )
                            .into_any_element(),
                        (false, true) => div()
                            .flex()
                            .items_center()
                            .gap(px(space::CELL_GAP))
                            .child(dot)
                            .child(cue(theme, "Connected"))
                            .child(
                                icon_button(("woven-provider-more", at), theme, Icon::More, "More")
                                    .on_click(self.listener(cx, move |view, cx| {
                                        view.host.request(Request::Provider(name.clone()), cx)
                                    })),
                            )
                            .into_any_element(),
                        (false, false) => div()
                            .flex()
                            .items_center()
                            .gap(px(space::CELL_GAP))
                            .child(dot)
                            .children(note)
                            .child(
                                chip(theme, ("woven-provider-connect", at), "Connect").on_click(
                                    self.listener(cx, move |view, cx| {
                                        view.host.request(Request::Provider(name.clone()), cx)
                                    }),
                                ),
                            )
                            .into_any_element(),
                    };
                    row(
                        theme,
                        ("woven-provider", at),
                        width,
                        model::monogram(&provider.name),
                        provider.name.to_string(),
                        Look::Plain,
                        Some(action),
                    )
                    .into_any_element()
                })
                .collect(),
            (SettingsRoom::Shortcuts, "Keyboard") => (state.shortcuts.iter().enumerate())
                .map(|(at, shortcut)| {
                    let keys = chip(
                        theme,
                        ("woven-shortcut-keys", at),
                        shortcut.keys.to_string(),
                    )
                    .on_click(self.listener(cx, move |view, cx| {
                        view.host.request(Request::Rebind(at), cx)
                    }))
                    .into_any_element();
                    text_row(
                        theme,
                        ("woven-shortcut", at),
                        width,
                        shortcut.action.to_string(),
                        Some(keys),
                    )
                    .into_any_element()
                })
                .collect(),
            (SettingsRoom::LinkRouting, "Rules") => {
                if state.link_rules.is_empty() {
                    return vec![
                        div()
                            .w(px(width))
                            .h(px(size::CELL))
                            .px(px(space::CELL_PAD))
                            .flex()
                            .items_center()
                            .gap(px(space::CELL_GAP))
                            .text_size(px(text::CUE))
                            .text_color(rgba(theme.ink3))
                            .child(icon(Icon::Link, size::ICON, theme.ink4))
                            .child("No link routing rules yet")
                            .into_any_element(),
                    ];
                }
                (state.link_rules.iter().enumerate())
                    .map(|(at, rule)| {
                        let space = state.space_name(rule.space).unwrap_or("Missing Space");
                        let profile = (state.spaces.iter())
                            .find(|entry| entry.id == rule.space)
                            .map_or(String::new(), |entry| entry.profile.to_string());
                        let end = div()
                            .flex()
                            .items_center()
                            .gap(px(space::GRID_GAP))
                            .child(
                                chip(theme, ("woven-rule-space", at), space.to_owned()).on_click(
                                    self.listener(cx, move |view, cx| {
                                        let change = view.state.next_rule_space(at);
                                        view.apply(change, cx);
                                    }),
                                ),
                            )
                            .child(cue(theme, &profile))
                            .child(chip(theme, ("woven-rule-remove", at), "Remove").on_click(
                                self.listener(cx, move |view, cx| {
                                    let change = view.state.remove_rule(at);
                                    view.apply(change, cx);
                                }),
                            ))
                            .into_any_element();
                        text_row(
                            theme,
                            ("woven-rule", at),
                            width,
                            rule.site.to_string(),
                            Some(end),
                        )
                        .into_any_element()
                    })
                    .collect()
            }
            (SettingsRoom::Threads, "Blocked sites") => (state.blocked().iter().enumerate())
                .map(|(at, site)| {
                    let end = chip(theme, ("woven-blocked-remove", at), "Remove")
                        .on_click(self.listener(cx, move |view, cx| {
                            let change = view.state.unblock(at);
                            view.apply(change, cx);
                        }))
                        .into_any_element();
                    row(
                        theme,
                        ("woven-blocked", at),
                        width,
                        model::monogram(site),
                        site.to_string(),
                        Look::Plain,
                        Some(end),
                    )
                    .into_any_element()
                })
                .collect(),
            (SettingsRoom::Threads, "Remembered site permissions") => {
                (state.grants.iter().enumerate())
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
                    .collect()
            }
            (SettingsRoom::ActivityLog, "Activity") => {
                let query = state.activity_query();
                let words: SharedString = match query.is_empty() {
                    true => "Search activity".into(),
                    false => query.to_owned().into(),
                };
                let filter = chip(
                    theme,
                    "woven-activity-filter",
                    state.activity_filter.label(),
                )
                .child(icon(Icon::ChevronDown, 11., theme.ink3))
                .gap(px(3.))
                .on_click(self.listener(cx, |view, cx| {
                    view.state.cycle_filter();
                    cx.notify();
                }));
                let toolbar = row(
                    theme,
                    "woven-activity-search",
                    width,
                    Icon::Search,
                    words,
                    Look::Well,
                    Some(filter.into_any_element()),
                )
                .text_color(rgba(match query.is_empty() {
                    true => theme.ink3,
                    false => theme.ink,
                }))
                .into_any_element();
                let expanded = state.expanded();
                let shown = state.activity_shown();
                if shown.is_empty() {
                    let note =
                        match query.is_empty() && state.activity_filter == ActivityFilter::All {
                            true => "No agent activity yet",
                            false => "No matching activity",
                        };
                    let empty = div()
                        .w(px(width))
                        .py(px(space::CARD_PAD + 4.))
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(px(6.))
                        .child(icon(Icon::Log, size::ICON + 2., theme.ink4))
                        .child(
                            div()
                                .text_size(px(text::CUE))
                                .text_color(rgba(theme.ink3))
                                .child(note),
                        )
                        .into_any_element();
                    return vec![toolbar, empty];
                }
                let entries = shown.into_iter().map(|(at, entry)| {
                    let open = expanded == Some(at);
                    let label = format!("{} {}", entry.agent, entry.line());
                    let detail = (open).then(|| {
                        let reason = match entry.refused() {
                            true => format!("Refused: {}", entry.refused),
                            false => "Allowed".into(),
                        };
                        div()
                            .px(px(space::CELL_PAD + size::ICON + space::CELL_GAP))
                            .pb(px(space::CELL_PAD))
                            .text_size(px(text::CUE))
                            .text_color(rgba(theme.ink2))
                            .child(format!("{reason} · {} · {}", entry.site, entry.when))
                    });
                    div()
                        .flex()
                        .flex_col()
                        .child(
                            row(
                                theme,
                                ("woven-activity", at),
                                width,
                                model::monogram(&entry.agent),
                                label,
                                Look::Plain,
                                Some(cue(theme, &entry.when).into_any_element()),
                            )
                            .hover(|row| row.bg(rgba(theme.fill)))
                            .on_click(self.listener(
                                cx,
                                move |view, cx| {
                                    view.state.expand(at);
                                    cx.notify();
                                },
                            )),
                        )
                        .children(detail)
                        .into_any_element()
                });
                std::iter::once(toolbar).chain(entries).collect()
            }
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

    fn about_mark(&self, theme: &'static Theme) -> gpui::AnyElement {
        let version = self.state.version_line();
        #[cfg(test)]
        crate::button::BUILT.with_borrow_mut(|built| built.push(version.clone()));
        div()
            .pt(px(space::SHEET_SECTION))
            .flex()
            .items_center()
            .gap(px(space::CARD_PAD))
            .child(trefoil(MARK, theme.ink))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(space::LIST_GAP))
                    .child(
                        div()
                            .text_size(px(text::LABEL))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgba(theme.ink))
                            .child(SharedString::from(version)),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(space::GRID_GAP))
                            .child(cue(theme, LICENSE))
                            .when(self.state.nightly(), |line| {
                                line.child(badge(theme, "NIGHTLY"))
                            }),
                    ),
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
                    .collect::<Vec<_>>();
                let groups = match room {
                    SettingsRoom::About => std::iter::once(self.about_mark(theme))
                        .chain(groups)
                        .collect(),
                    _ => groups,
                };
                (room.name().into(), groups)
            }
        };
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
    icon: impl Into<Glyph>,
    label: impl Into<SharedString>,
    look: Look,
    end: Option<gpui::AnyElement>,
) -> gpui::Stateful<gpui::Div> {
    let label = label.into();
    #[cfg(test)]
    crate::button::BUILT.with_borrow_mut(|built| built.push(label.to_string()));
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
        .child(glyph(theme, size::ICON, icon.into()))
        .child(div().flex_1().min_w_0().truncate().child(label))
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

fn text_row(
    theme: &'static Theme,
    id: impl Into<gpui::ElementId>,
    width: f32,
    label: impl Into<SharedString>,
    end: Option<gpui::AnyElement>,
) -> gpui::Stateful<gpui::Div> {
    let label = label.into();
    #[cfg(test)]
    crate::button::BUILT.with_borrow_mut(|built| built.push(label.to_string()));
    div()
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
        .child(div().flex_1().min_w_0().truncate().child(label))
        .children(end)
}

fn trefoil_at(t: f32) -> [f32; 3] {
    [
        t.sin() + 2. * (2. * t).sin(),
        t.cos() - 2. * (2. * t).cos(),
        -(3. * t).sin(),
    ]
}

pub fn trefoil_strands(samples: usize) -> Vec<Vec<[f32; 2]>> {
    let tau = std::f32::consts::TAU;
    let points: Vec<[f32; 3]> = (0..samples)
        .map(|i| trefoil_at(tau * i as f32 / samples as f32))
        .collect();
    let crosses = |a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3]| {
        let side = |p: [f32; 3], q: [f32; 3], r: [f32; 3]| {
            (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0])
        };
        side(a, b, c) * side(a, b, d) < 0. && side(c, d, a) * side(c, d, b) < 0.
    };
    let gap = ((MARK_GAP * samples as f32) as usize).max(1);
    let mut hidden = vec![false; samples];
    for i in 0..samples {
        for j in i + 2..samples {
            if (i + samples - j) % samples < 2 {
                continue;
            }
            let (a, b) = (points[i], points[(i + 1) % samples]);
            let (c, d) = (points[j], points[(j + 1) % samples]);
            if crosses(a, b, c, d) {
                let under = match a[2] + b[2] < c[2] + d[2] {
                    true => i,
                    false => j,
                };
                for k in 0..=2 * gap {
                    hidden[(under + samples + k - gap) % samples] = true;
                }
            }
        }
    }
    let start = hidden.iter().position(|h| *h).unwrap_or(0);
    let mut strands = Vec::new();
    let mut strand: Vec<[f32; 2]> = Vec::new();
    for k in 0..=samples {
        let i = (start + k) % samples;
        match hidden[i] {
            true if !strand.is_empty() => strands.push(std::mem::take(&mut strand)),
            true => {}
            false => strand.push([points[i][0], points[i][1]]),
        }
    }
    if !strand.is_empty() {
        strands.push(strand);
    }
    strands
}

pub(crate) fn trefoil(side: f32, color: u32) -> impl IntoElement {
    static STRANDS: std::sync::OnceLock<Vec<Vec<[f32; 2]>>> = std::sync::OnceLock::new();
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let side = f32::from(bounds.size.width);
            let k = side / 7.;
            let at = |[x, y]: [f32; 2]| {
                point(
                    bounds.origin.x + px(side / 2. + x * k),
                    bounds.origin.y + px(side / 2. - (y + 0.5) * k),
                )
            };
            for strand in STRANDS.get_or_init(|| trefoil_strands(240)) {
                let mut builder = PathBuilder::stroke(px(MARK_STROKE * side));
                let points: Vec<_> = strand.iter().map(|p| at(*p)).collect();
                builder.add_polygon(&points, false);
                if let Ok(path) = builder.build() {
                    window.paint_path(path, rgba(color));
                }
            }
        },
    )
    .flex_none()
    .size(px(side))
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

pub fn switch(theme: &'static Theme, on: bool) -> gpui::Div {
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
        Control::Choice(options, at) if (2..=3).contains(&options.len()) => div()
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
                    .child(SharedString::from(option.to_string()))
            }))
            .into_any_element(),
        Control::Choice(options, at) if options.len() == 1 => {
            cue(theme, options.get(*at).map_or("", |it| it)).into_any_element()
        }
        Control::Choice(options, at) => cue(theme, options.get(*at).map_or("Choose", |it| it))
            .flex()
            .items_center()
            .gap(px(3.))
            .child(icon(Icon::ChevronDown, 11., theme.ink3))
            .into_any_element(),
        Control::Value(value) => cue(theme, value)
            .flex()
            .items_center()
            .gap(px(3.))
            .child(icon(Icon::ChevronRight, 11., theme.ink3))
            .into_any_element(),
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
        let theme = theme_of(window);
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
            AboutInfo {
                version: "7.3.1".into(),
            },
        )
    }

    fn entry(agent: &str, action: &str, refused: &str) -> ActivityEntry {
        ActivityEntry {
            agent: agent.into(),
            action: action.into(),
            site: "rail.example".into(),
            refused: refused.into(),
            when: "now".into(),
        }
    }

    #[test]
    fn three_categories_hold_ten_rooms_and_about_is_pinned_apart() {
        let names = |category: Category| -> Vec<&str> {
            (SettingsRoom::ALL.into_iter())
                .filter(|room| room.category() == Some(category))
                .map(SettingsRoom::name)
                .collect()
        };
        assert_eq!(
            names(Category::General),
            [
                "General",
                "Spaces & Profiles",
                "Privacy & Passwords",
                "Shortcuts",
                "Sync & Account"
            ]
        );
        assert_eq!(
            names(Category::Agents),
            ["Providers", "Threads", "Activity Log"]
        );
        assert_eq!(
            names(Category::Features),
            ["Browsing & Dev Mode", "Link Routing"]
        );
        assert_eq!(SettingsRoom::About.category(), None);
        assert_eq!(SettingsRoom::About.name(), "About");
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
    fn every_room_but_the_log_shows_at_least_one_pref() {
        let state = state();
        for room in SettingsRoom::ALL {
            let count: usize = (room.groups().iter())
                .map(|group| state.prefs_in(room, group).len())
                .sum();
            assert_eq!(
                count > 0,
                room != SettingsRoom::ActivityLog,
                "{}",
                room.name()
            );
        }
    }

    #[test]
    fn browsing_and_dev_mode_holds_the_four_look_choices() {
        let mut state = state();
        assert_eq!(
            state.prefs_in(SettingsRoom::BrowsingDev, "Look"),
            [Pref::Theme, Pref::Surface, Pref::Sidebar, Pref::AddressPill]
        );
        let choices = |state: &SettingsState, pref| match state.get(pref) {
            Control::Choice(options, _) => (pref.label(), options),
            other => panic!("{pref:?} is {other:?}"),
        };
        let words = |list: &[&str]| list.iter().map(|it| Arc::from(*it)).collect::<Vec<_>>();
        assert_eq!(
            choices(&state, Pref::Theme),
            ("Appearance", words(&["Auto", "Light", "Dark"]))
        );
        assert_eq!(
            choices(&state, Pref::Surface),
            ("Surface", words(&["Glass", "Solid"]))
        );
        assert_eq!(
            choices(&state, Pref::Sidebar),
            ("Sidebar", words(&["Auto-hide", "Pinned"]))
        );
        assert_eq!(
            choices(&state, Pref::AddressPill),
            ("Address pill", words(&["Smart", "Minimal"]))
        );
        assert_eq!(
            state.choose(Pref::Surface, 1),
            Some(Change::Pref(Pref::Surface))
        );
        assert_eq!(state.prefs.surface, SurfaceStyle::Solid);
        assert_eq!(state.prefs.sidebar.slimming(), Slimming::Automatic);
        state.choose(Pref::Sidebar, 1);
        assert_eq!(state.prefs.sidebar.slimming(), Slimming::AlwaysRail);
        assert!(state.prefs_in(SettingsRoom::General, "Look").is_empty());
    }

    #[test]
    fn labels_speak_plainly_without_spec_numbers() {
        for pref in Pref::ALL {
            let label = pref.label();
            for word in ["px", "notch", "token", "2.0"] {
                assert!(!label.contains(word), "{label}");
            }
        }
        for room in SettingsRoom::ALL {
            assert!(!room.name().contains("2.0"));
        }
    }

    #[test]
    fn privacy_is_strict_by_default_and_agent_autofill_is_a_real_opt_in() {
        let prefs = Preferences::default();
        assert!(!prefs.crash_reports && !prefs.daily_counts);
        assert!(prefs.webrtc_public_interface_only && prefs.shield && prefs.clean_links);
        assert!(!prefs.mcp, "no outside app connects until you let it");
        assert!(!prefs.sync && !prefs.private_threads);
        let mut state = state();
        assert_eq!(state.get(Pref::AgentAutofill), Control::Switch(false));
        assert_eq!(
            state.toggle(Pref::AgentAutofill),
            Some(Change::Profile("Work".into(), Pref::AgentAutofill))
        );
        let rooms = format!(
            "{:?}",
            Pref::ALL.iter().map(|pref| pref.info()).collect::<Vec<_>>()
        );
        assert!(!rooms.contains("Enforced"), "statements aren't settings");
        assert!(!rooms.contains("Site notes"));
    }

    #[test]
    fn every_switch_and_choice_round_trips() {
        let mut state = state();
        state.models = vec![ModelChoice {
            provider: "Anthropic".into(),
            id: "claude-opus-5-5".into(),
            label: "Opus 5.5".into(),
        }];
        state.prefs.mcp = true;
        for &pref in Pref::ALL {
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
                    assert_eq!(state.choose(pref, options.len()), None, "{pref:?}");
                    state.choose(pref, before);
                }
                _ => assert_eq!(state.toggle(pref), None, "{pref:?} is no switch"),
            }
        }
        state.prefs.mcp = false;
        assert_eq!(state.prefs, Preferences::default());
    }

    #[test]
    fn access_and_effort_read_as_short_words() {
        let mut state = state();
        state.prefs.mcp = true;
        assert_eq!(
            state.get(Pref::McpAccess),
            Control::Choice(vec!["Look".into(), "Work".into(), "Full".into()], 0)
        );
        assert_eq!(
            state.get(Pref::ReasoningEffort),
            Control::Choice(vec!["Low".into(), "Medium".into(), "High".into()], 1)
        );
        assert_eq!(
            state.get(Pref::DefaultModel),
            Control::Button("Add Provider…")
        );
    }

    #[test]
    fn sync_shows_the_server_only_while_signed_out() {
        let mut state = state();
        assert!(state.shown(Pref::SyncServer));
        assert!(!state.shown(Pref::RecoveryWords));
        state.account = Some("me@example.com".into());
        assert!(
            !state.shown(Pref::SyncServer),
            "the default server hides once signed in"
        );
        assert!(state.shown(Pref::RecoveryWords));
        assert_eq!(state.toggle(Pref::Sync), Some(Change::Pref(Pref::Sync)));
        let terms = format!(
            "{:?}",
            Pref::ALL.iter().map(|pref| pref.info()).collect::<Vec<_>>()
        );
        for word in ["upgrade", "premium", "subscribe", "pro plan", "license key"] {
            assert!(!terms.to_lowercase().contains(word), "{word}");
        }
    }

    #[test]
    fn about_shows_the_injected_version_a_channel_and_split_links() {
        let mut state = state();
        assert_eq!(
            state.prefs_in(SettingsRoom::About, "Updates"),
            [Pref::AutoUpdate, Pref::ReleaseTrack, Pref::CheckNow]
        );
        assert_eq!(
            state.prefs_in(SettingsRoom::About, "Links"),
            [Pref::Website, Pref::Source, Pref::Licences]
        );
        assert_eq!(state.version_line(), "Woven 7.3.1");
        state.about.version = "".into();
        assert_eq!(state.version_line(), "Woven", "no made-up version");
        assert_eq!(
            state.get(Pref::ReleaseTrack),
            Control::Choice(vec!["Official".into(), "Nightly".into()], 0)
        );
        assert_eq!(
            state.get(Pref::Website),
            Control::Value("wovenbrowser.com".into())
        );
        assert_eq!(
            state.get(Pref::Source),
            Control::Value("github.com/tielemans-dev/woven · GPL-3.0-or-later".into())
        );
        assert!(!state.nightly());
        state.choose(Pref::ReleaseTrack, 1);
        assert!(state.nightly());
    }

    #[test]
    fn the_mark_is_a_trefoil_with_three_crossings() {
        assert_eq!(trefoil_strands(240).len(), 3);
    }

    #[test]
    fn shortcuts_rebind_without_clashes_and_reset() {
        let mut state = state();
        assert_eq!(
            state.prefs_in(SettingsRoom::Shortcuts, "Keyboard"),
            [Pref::ResetShortcuts]
        );
        assert_eq!(state.reset_shortcuts(), None);
        assert_eq!(&*state.shortcuts[0].keys, "⌘T");
        assert_eq!(state.rebind(0, "⌘W"), None, "⌘W already closes the tab");
        assert_eq!(state.rebind(0, " "), None);
        assert_eq!(state.rebind(0, "⌘N"), Some(Change::Shortcuts));
        assert_eq!(state.rebind(0, "⌘N"), None);
        assert_eq!(state.rebind(99, "⌘J"), None);
        assert_eq!(state.reset_shortcuts(), Some(Change::Shortcuts));
        assert_eq!(state.shortcuts, default_shortcuts());
    }

    #[test]
    fn link_rules_route_sites_to_a_space_and_its_profile() {
        let mut state = state();
        assert!(!state.shown(Pref::AddLinkRule));
        assert_eq!(state.add_rule(" GitHub.com ", 2), Some(Change::LinkRules));
        assert_eq!(state.add_rule("github.com", 1), None, "one rule per site");
        assert_eq!(
            state.add_rule("figma.com", 99),
            None,
            "rules need a real Space"
        );
        assert_eq!(state.route("gist.github.com").map(|it| it.id), Some(2));
        assert_eq!(state.route("notgithub.com"), None);
        assert_eq!(&*state.route("github.com").expect("routed").profile, "Work");
        assert_eq!(state.next_rule_space(0), Some(Change::LinkRules));
        assert_eq!(state.route("github.com").map(|it| it.id), Some(3));
        assert_eq!(state.remove_rule(0), Some(Change::LinkRules));
        assert_eq!(state.remove_rule(0), None);
    }

    #[test]
    fn profile_prefs_and_blocked_sites_belong_to_the_profile() {
        let mut state = state();
        assert_eq!(
            state.toggle(Pref::SavePasswords),
            Some(Change::Profile("Work".into(), Pref::SavePasswords))
        );
        assert!(state.block("bank.example"));
        assert!(!state.block(" bank.example "), "no duplicates");
        assert_eq!(state.spaces_of("Work").len(), 2);
        let work = state.profile("Work").expect("work").prefs.clone();
        let personal = state.profile("Personal").expect("personal").prefs.clone();
        assert!(!work.save_passwords && personal.save_passwords);
        assert_eq!(work.blocked, [Arc::<str>::from("bank.example")]);
        assert!(personal.blocked.is_empty());
        state.choose(Pref::ProfileScope, 0);
        assert!(state.blocked().is_empty());
        state.choose(Pref::ProfileScope, 1);
        assert!(matches!(state.unblock(0), Some(Change::Unblock { .. })));
        assert_eq!(state.unblock(0), None);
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
        assert_eq!(state.spaces()[1].tabs, tabs, "tabs belong to the Space");
        assert_eq!(state.assign(2, "Personal"), None);
        assert_eq!(state.assign(2, "Nobody"), None);
        assert!(state.next_profile(2).is_some());
        assert_eq!(&*state.spaces()[1].profile, "Work");
    }

    #[test]
    fn search_finds_prefs_across_rooms_and_escape_clears_before_closing() {
        let mut state = state();
        assert_eq!(state.results(), None);
        state.search("webrtc");
        assert_eq!(state.results(), Some(vec![Pref::WebRtcPublicOnly]));
        state.search("nightly");
        assert_eq!(state.results(), Some(vec![Pref::ReleaseTrack]));
        state.search("zzzz");
        assert_eq!(state.results(), Some(Vec::new()));
        assert_eq!(state.escape(), None);
        assert_eq!(state.escape(), Some(Request::Close));
    }

    #[test]
    fn the_activity_log_filters_by_words_and_kind_and_expands_one_row() {
        let mut state = state();
        state.activity = vec![
            entry("Claude", "click", ""),
            entry("Codex", "type", "Look only"),
            entry("Claude", "navigate", ""),
        ];
        state.open(SettingsRoom::ActivityLog);
        state.key("c", false, Some("claude"));
        assert_eq!(state.activity_query(), "claude");
        assert_eq!(state.query(), "", "typing in the log searches the log");
        assert_eq!(state.activity_shown().len(), 2);
        state.cycle_filter();
        assert_eq!(state.activity_filter.label(), "Actions");
        state.cycle_filter();
        assert!(state.activity_shown().is_empty(), "no refused Claude rows");
        state.cycle_filter();
        state.expand(2);
        assert_eq!(state.expanded(), Some(2));
        state.expand(2);
        assert_eq!(state.expanded(), None);
        assert_eq!(state.escape(), None);
        assert_eq!(state.activity_query(), "");
        assert_eq!(state.escape(), Some(Request::Close));
    }

    #[test]
    fn threads_off_hides_their_rows() {
        let mut state = state();
        assert!(state.shown(Pref::DefaultModel));
        state.toggle(Pref::Threads);
        assert_eq!(
            state.prefs_in(SettingsRoom::Threads, "Threads"),
            [Pref::Threads]
        );
        assert!(
            !state.shown(Pref::McpAccess),
            "MCP rows wait for MCP to be on"
        );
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

    fn drawn(label: &str, view: &gpui::Entity<SettingsView>, cx: &mut VisualTestContext) -> bool {
        crate::button::BUILT.take();
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        crate::button::BUILT
            .take()
            .iter()
            .any(|built| built == label)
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
        assert!(host.requests.borrow().is_empty());
        cx.simulate_keystrokes("escape");
        assert_eq!(*host.requests.borrow(), [Request::Close]);
    }

    #[gpui::test]
    fn the_sidebar_pins_about_and_providers_have_one_menu_each(cx: &mut TestAppContext) {
        let (view, host, cx) = open(cx);
        assert!(drawn("About", &view, cx));
        assert!(drawn("Activity Log", &view, cx));
        view.update(cx, |view, cx| {
            view.update_state(cx, |state| {
                state.providers = vec![Provider {
                    name: "Anthropic".into(),
                    connected: true,
                    ..Provider::default()
                }];
                state.open(SettingsRoom::Providers);
            })
        });
        assert!(drawn("Anthropic", &view, cx) && drawn("More", &view, cx));
        assert!(drawn("Add provider…", &view, cx));
        view.update(cx, |view, cx| {
            view.press(Pref::Theme, cx);
            view.press(Pref::AddProvider, cx);
        });
        assert_eq!(*host.changes.borrow(), [Change::Pref(Pref::Theme)]);
        assert_eq!(*host.requests.borrow(), [Request::Pref(Pref::AddProvider)]);
        for room in SettingsRoom::ALL {
            view.update(cx, |view, cx| {
                view.update_state(cx, |state| state.open(room))
            });
            cx.run_until_parked();
        }
    }

    #[gpui::test]
    fn about_spaces_shortcuts_and_rules_draw_their_rows(cx: &mut TestAppContext) {
        let (view, host, cx) = open(cx);
        let open_room = |room, view: &gpui::Entity<SettingsView>, cx: &mut VisualTestContext| {
            view.update(cx, |view, cx| {
                view.update_state(cx, |state| state.open(room))
            })
        };
        open_room(SettingsRoom::About, &view, cx);
        assert!(drawn("Woven 7.3.1", &view, cx));
        open_room(SettingsRoom::SpacesProfiles, &view, cx);
        assert!(drawn("Research", &view, cx));
        open_room(SettingsRoom::Shortcuts, &view, cx);
        assert!(drawn("Find on page", &view, cx));
        view.update(cx, |view, cx| {
            view.update_state(cx, |state| {
                state.add_rule("github.com", 2);
                state.open(SettingsRoom::LinkRouting);
            })
        });
        assert!(drawn("github.com", &view, cx) && !drawn("Add rule…", &view, cx));
        view.update(cx, |view, cx| {
            view.update_state(cx, |state| {
                state.rebind(0, "⌘N");
            });
            view.press(Pref::ResetShortcuts, cx);
        });
        assert_eq!(*host.changes.borrow(), [Change::Shortcuts]);
    }
}
