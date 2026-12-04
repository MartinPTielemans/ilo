use std::ffi::{CString, c_char};
use std::rc::Rc;
use std::sync::Arc;
use std::time::SystemTime;

use gpui::{
    App, Bounds, Context, Focusable, Global, SharedString, WindowHandle, prelude::*, px, size,
};
use woven_agents::runner::Cli;
use woven_agents::tier::Tier;
use woven_ui::field::{Effort, ModelChoice};
use woven_ui::model::{ActivityEntry, SiteGrant, SpaceSummary, SurfaceStyle};
use woven_ui::settings::{
    AboutInfo, AddressPill, ArchiveAfter, Change, Choice, LinkRule, Notify, PageZoom, Pref,
    Preferences, Profile, ProfilePrefs, Provider, ReleaseTrack, Request, SearchEngine,
    SettingsHost, SettingsRoom, SettingsState, SettingsView, Sidebar, Startup,
};

use crate::account::{self, Status};
use crate::agents::{self, Agents};
use crate::link_rules::{self, Condition, Rule};
use crate::needs_you::Notify as Nudge;
use crate::settings_column::{self, Section};
use crate::theme::Appearance as Look;
use crate::updates::{self, Action, Track};
use crate::{bc, build_info, daily_count, log, profile_dir, shell};

pub const ACTIVITY_SHOWN: usize = 50;
pub const WEBSITE_URL: &str = "https://wovenbrowser.com";
pub const SOURCE_URL: &str = "https://github.com/tielemans-dev/woven";

const PREFS_FILE: &str = "ui2-settings";

const ARCHIVE_SECONDS: [(ArchiveAfter, f64); 5] = [
    (ArchiveAfter::Hours12, 12. * 3600.),
    (ArchiveAfter::Hours24, 24. * 3600.),
    (ArchiveAfter::Days7, 7. * 24. * 3600.),
    (ArchiveAfter::Days30, 30. * 24. * 3600.),
    (ArchiveAfter::Never, -1.),
];

const ZOOM_FACTORS: [(PageZoom, f64); 11] = [
    (PageZoom::P50, 0.5),
    (PageZoom::P67, 2. / 3.),
    (PageZoom::P75, 0.75),
    (PageZoom::P80, 0.8),
    (PageZoom::P90, 0.9),
    (PageZoom::P100, 1.),
    (PageZoom::P110, 1.1),
    (PageZoom::P125, 1.25),
    (PageZoom::P150, 1.5),
    (PageZoom::P175, 1.75),
    (PageZoom::P200, 2.),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppSwitch {
    CleanLinks,
    PinnedInNumberKeys,
    LastTabOnNine,
    SignInPeek,
}

pub trait AppHost {
    fn switch(&self, which: AppSwitch, cx: &App) -> bool;
    fn set_switch(&self, which: AppSwitch, on: bool, cx: &mut App);
    fn show_classic(&self, section: Section, row: SharedString, cx: &mut App);
    fn appearance_changed(&self, cx: &mut App);
    fn is_default_browser(&self) -> bool;
    fn make_default_browser(&self);
    fn front_space(&self, cx: &App) -> u64;
}

#[derive(Clone)]
pub struct Services {
    pub app: Rc<dyn AppHost>,
    pub account: Rc<dyn account::Host>,
    pub link_rules: Rc<dyn link_rules::Host>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ui2Prefs {
    pub surface: SurfaceStyle,
    pub sidebar: Sidebar,
    pub address_pill: AddressPill,
    pub drag_to_split: bool,
    pub thread_access: Tier,
    pub mcp_access: Tier,
    pub effort: Effort,
    pub private_threads: bool,
}

impl Default for Ui2Prefs {
    fn default() -> Self {
        let prefs = Preferences::default();
        Ui2Prefs {
            surface: prefs.surface,
            sidebar: prefs.sidebar,
            address_pill: prefs.address_pill,
            drag_to_split: prefs.drag_to_split,
            thread_access: prefs.thread_access,
            mcp_access: prefs.mcp_access,
            effort: prefs.effort,
            private_threads: prefs.private_threads,
        }
    }
}

impl Global for Ui2Prefs {}

impl Ui2Prefs {
    pub fn to_text(&self) -> String {
        [
            ("surface", Choice::label(self.surface)),
            ("sidebar", self.sidebar.label()),
            ("address-pill", self.address_pill.label()),
            ("drag-to-split", on_off(self.drag_to_split)),
            ("thread-access", self.thread_access.id()),
            ("mcp-access", self.mcp_access.id()),
            ("effort", Choice::label(self.effort)),
            ("private-threads", on_off(self.private_threads)),
        ]
        .iter()
        .map(|(key, value)| format!("{key}={value}\n"))
        .collect()
    }

    pub fn parse(text: &str) -> Ui2Prefs {
        let mut prefs = Ui2Prefs::default();
        for (key, value) in text.lines().filter_map(|line| line.split_once('=')) {
            let value = value.trim();
            match key.trim() {
                "surface" => prefs.surface = labelled(value).unwrap_or(prefs.surface),
                "sidebar" => prefs.sidebar = labelled(value).unwrap_or(prefs.sidebar),
                "address-pill" => {
                    prefs.address_pill = labelled(value).unwrap_or(prefs.address_pill)
                }
                "drag-to-split" => prefs.drag_to_split = value == "on",
                "thread-access" => {
                    prefs.thread_access = Tier::from_id(value).unwrap_or(prefs.thread_access)
                }
                "mcp-access" => prefs.mcp_access = Tier::from_id(value).unwrap_or(prefs.mcp_access),
                "effort" => prefs.effort = labelled(value).unwrap_or(prefs.effort),
                "private-threads" => prefs.private_threads = value == "on",
                _ => {}
            }
        }
        prefs
    }
}

fn on_off(on: bool) -> &'static str {
    match on {
        true => "on",
        false => "off",
    }
}

fn labelled<C: Choice>(label: &str) -> Option<C> {
    C::ALL.iter().copied().find(|it| it.label() == label)
}

fn prefs_path() -> String {
    format!("{}/{PREFS_FILE}", profile_dir())
}

pub fn ui2_prefs(cx: &App) -> Ui2Prefs {
    match cx.try_global::<Ui2Prefs>() {
        Some(prefs) => prefs.clone(),
        None => Ui2Prefs::parse(&std::fs::read_to_string(prefs_path()).unwrap_or_default()),
    }
}

fn save_ui2_prefs(prefs: Ui2Prefs, cx: &mut App) {
    if let Err(error) = std::fs::write(prefs_path(), prefs.to_text()) {
        log!("couldn't save the ui2 settings: {error}");
    }
    cx.set_global(prefs);
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LiveAccount {
    pub status: Status,
    pub email: Arc<str>,
    pub server: Arc<str>,
}

impl LiveAccount {
    pub fn signed_in(&self) -> Option<Arc<str>> {
        let signed_in = self.status != Status::SignedOut && !self.email.trim().is_empty();
        signed_in.then(|| self.email.clone())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LiveAgents {
    pub threads: bool,
    pub other_apps: bool,
    pub your_tabs: bool,
    pub notify: Nudge,
    pub providers: Vec<Provider>,
    pub models: Vec<ModelChoice>,
    pub chosen_model: Option<Arc<str>>,
    pub activity: Vec<ActivityEntry>,
    pub grants: Vec<SiteGrant>,
    pub fenced: Vec<Arc<str>>,
}

impl Default for LiveAgents {
    fn default() -> Self {
        LiveAgents {
            threads: true,
            other_apps: false,
            your_tabs: true,
            notify: Nudge::Away,
            providers: Vec::new(),
            models: Vec::new(),
            chosen_model: None,
            activity: Vec::new(),
            grants: Vec::new(),
            fenced: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LiveProfile {
    pub name: Arc<str>,
    pub save_passwords: bool,
    pub save_addresses: bool,
    pub save_payments: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LiveSpace {
    pub id: u64,
    pub name: Arc<str>,
    pub profile: Arc<str>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Live {
    pub version: Arc<str>,
    pub nightly: bool,
    pub automatic_updates: bool,
    pub is_default: bool,
    pub appearance: Look,
    pub ui2: Ui2Prefs,
    pub search_engine: Option<SearchEngine>,
    pub restore_windows: bool,
    pub warn_before_quitting: bool,
    pub ask_where_to_save: bool,
    pub archive_after: f64,
    pub unload_idle_tabs: bool,
    pub page_zoom: f64,
    pub warn_moving_profiles: bool,
    pub ad_blocking: bool,
    pub clean_links: bool,
    pub notification_prompts: bool,
    pub link_previews: bool,
    pub crash_reports: bool,
    pub daily_counts: bool,
    pub pinned_in_number_keys: bool,
    pub last_tab_on_nine: bool,
    pub sign_in_peek: bool,
    pub account: LiveAccount,
    pub agents: LiveAgents,
    pub profiles: Vec<LiveProfile>,
    pub spaces: Vec<LiveSpace>,
    pub front_space: u64,
    pub link_rules: Vec<LinkRule>,
}

impl Default for Live {
    fn default() -> Self {
        let prefs = Preferences::default();
        Live {
            version: build_info::version().into(),
            nightly: false,
            automatic_updates: prefs.auto_update,
            is_default: false,
            appearance: Look::Automatic,
            ui2: Ui2Prefs::default(),
            search_engine: None,
            restore_windows: prefs.startup == Startup::Restore,
            warn_before_quitting: prefs.ask_before_quitting,
            ask_where_to_save: prefs.ask_where_to_save,
            archive_after: 12. * 3600.,
            unload_idle_tabs: prefs.unload_idle_tabs,
            page_zoom: 1.,
            warn_moving_profiles: prefs.ask_before_profile_move,
            ad_blocking: prefs.shield,
            clean_links: prefs.clean_links,
            notification_prompts: prefs.site_notifications,
            link_previews: prefs.link_peek,
            crash_reports: false,
            daily_counts: false,
            pinned_in_number_keys: prefs.pinned_in_number_keys,
            last_tab_on_nine: prefs.last_tab_on_nine,
            sign_in_peek: prefs.sign_in_peek,
            account: LiveAccount::default(),
            agents: LiveAgents::default(),
            profiles: Vec::new(),
            spaces: Vec::new(),
            front_space: 0,
            link_rules: Vec::new(),
        }
    }
}

pub fn plain(text: &str) -> Arc<str> {
    let kept: String = (text.chars())
        .filter(|c| c.is_alphanumeric() || c.is_whitespace() || c.is_ascii_punctuation())
        .collect();
    kept.split_whitespace().collect::<Vec<_>>().join(" ").into()
}

fn theme_choice(look: Look) -> woven_ui::settings::Appearance {
    match look {
        Look::Automatic => woven_ui::settings::Appearance::System,
        Look::Light => woven_ui::settings::Appearance::Light,
        Look::Dark => woven_ui::settings::Appearance::Dark,
    }
}

pub fn appearance_code(theme: woven_ui::settings::Appearance) -> i32 {
    match theme {
        woven_ui::settings::Appearance::System => 0,
        woven_ui::settings::Appearance::Light => 1,
        woven_ui::settings::Appearance::Dark => 2,
    }
}

fn nearest<C: Copy>(table: &[(C, f64)], value: f64) -> C {
    let distance = |entry: &&(C, f64)| (entry.1 - value).abs();
    let near = table
        .iter()
        .min_by(|a, b| distance(a).total_cmp(&distance(b)));
    near.expect("tables are never empty").0
}

fn archive_choice(seconds: f64) -> ArchiveAfter {
    match seconds < 0. {
        true => ArchiveAfter::Never,
        false => nearest(&ARCHIVE_SECONDS[..4], seconds),
    }
}

fn archive_seconds(after: ArchiveAfter) -> f64 {
    let found = ARCHIVE_SECONDS.iter().find(|(each, _)| *each == after);
    found.map_or(12. * 3600., |(_, seconds)| *seconds)
}

fn zoom_factor(zoom: PageZoom) -> f64 {
    let found = ZOOM_FACTORS.iter().find(|(each, _)| *each == zoom);
    found.map_or(1., |(_, factor)| *factor)
}

fn notify_choice(nudge: Nudge) -> Notify {
    match nudge {
        Nudge::Always => Notify::Always,
        Nudge::Away => Notify::NeedsMe,
        Nudge::Never => Notify::Never,
    }
}

fn nudge(notify: Notify) -> Nudge {
    match notify {
        Notify::Always => Nudge::Always,
        Notify::NeedsMe => Nudge::Away,
        Notify::Never => Nudge::Never,
    }
}

pub fn search_choice(name: &str) -> Option<SearchEngine> {
    let name = name.to_lowercase();
    (SearchEngine::ALL.iter().copied()).find(|engine| {
        let first = engine.label().split_whitespace().next().unwrap_or_default();
        name.contains(&first.to_lowercase())
    })
}

pub fn engine_keyword(engines: &[(String, String)], engine: SearchEngine) -> Option<String> {
    (engines.iter())
        .find(|(_, name)| search_choice(name) == Some(engine))
        .map(|(keyword, _)| keyword.clone())
}

pub fn activity_entry(activity: &agents::Activity, name: &str, now: SystemTime) -> ActivityEntry {
    ActivityEntry {
        agent: plain(name),
        action: plain(&activity.action),
        site: plain(&activity.site),
        refused: plain(&activity.refused),
        when: agents::ago(activity.at, now).into(),
    }
}

pub fn build_settings_snapshot(live: &Live) -> SettingsState {
    let spaces = (live.spaces.iter())
        .map(|space| SpaceSummary {
            id: space.id,
            name: plain(&space.name),
            profile: space.profile.clone(),
            ..Default::default()
        })
        .collect();
    let blocked = live.agents.fenced.clone();
    let profiles = (live.profiles.iter())
        .map(|profile| Profile {
            name: profile.name.clone(),
            prefs: ProfilePrefs {
                save_passwords: profile.save_passwords,
                agent_autofill: false,
                save_addresses: profile.save_addresses,
                save_payments: profile.save_payments,
                blocked: blocked.clone(),
            },
        })
        .collect();
    let about = AboutInfo {
        version: live.version.clone(),
    };
    let mut state = SettingsState::new(spaces, profiles, live.front_space, about);
    let agents = &live.agents;
    let ui2 = &live.ui2;
    let default_model = (agents.chosen_model.as_ref())
        .and_then(|chosen| agents.models.iter().position(|model| model.id == *chosen))
        .unwrap_or(0);
    state.prefs = Preferences {
        theme: theme_choice(live.appearance),
        surface: ui2.surface,
        search_engine: live.search_engine.unwrap_or(SearchEngine::DuckDuckGo),
        startup: match live.restore_windows {
            true => Startup::Restore,
            false => Startup::Fresh,
        },
        ask_before_quitting: live.warn_before_quitting,
        ask_where_to_save: live.ask_where_to_save,
        archive_after: archive_choice(live.archive_after),
        unload_idle_tabs: live.unload_idle_tabs,
        page_zoom: nearest(&ZOOM_FACTORS, live.page_zoom),
        ask_before_profile_move: live.warn_moving_profiles,
        shield: live.ad_blocking,
        clean_links: live.clean_links,
        site_notifications: live.notification_prompts,
        webrtc_public_interface_only: true,
        crash_reports: live.crash_reports,
        daily_counts: live.daily_counts,
        pinned_in_number_keys: live.pinned_in_number_keys,
        last_tab_on_nine: live.last_tab_on_nine,
        sync: live.account.status == Status::On,
        sync_server: match live.account.server.trim() {
            "" => "Not set".into(),
            server => server.into(),
        },
        mcp: agents.other_apps,
        mcp_access: ui2.mcp_access,
        threads: agents.threads,
        thread_access: ui2.thread_access,
        default_model,
        effort: ui2.effort,
        see_tabs: agents.your_tabs,
        notify: notify_choice(agents.notify),
        private_threads: ui2.private_threads,
        sidebar: ui2.sidebar,
        address_pill: ui2.address_pill,
        link_peek: live.link_previews,
        drag_to_split: ui2.drag_to_split,
        sign_in_peek: live.sign_in_peek,
        auto_update: live.automatic_updates,
        release_track: match live.nightly {
            true => ReleaseTrack::Nightly,
            false => ReleaseTrack::Official,
        },
        ..state.prefs
    };
    state.providers = agents.providers.clone();
    state.models = agents.models.clone();
    state.grants = agents.grants.clone();
    state.activity = agents.activity.clone();
    state.is_default = live.is_default;
    state.account = live.account.signed_in();
    state.link_rules = live.link_rules.clone();
    state
}

pub fn carry(state: &mut SettingsState, fresh: SettingsState) {
    let same_places = state.spaces() == fresh.spaces() && state.profiles() == fresh.profiles();
    if !same_places {
        let (room, filter) = (state.room, state.activity_filter);
        *state = fresh;
        state.room = room;
        state.activity_filter = filter;
        return;
    }
    state.prefs = fresh.prefs;
    state.providers = fresh.providers;
    state.models = fresh.models;
    state.grants = fresh.grants;
    state.activity = fresh.activity;
    state.is_default = fresh.is_default;
    state.account = fresh.account;
    state.link_rules = fresh.link_rules;
    state.about = fresh.about;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoreSwitch {
    RestoreWindows,
    WarnBeforeQuitting,
    AskWhereToSave,
    UnloadIdleTabs,
    WarnMovingProfiles,
    AdBlocking,
    NotificationPrompts,
    LinkPreviews,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Telemetry {
    CrashReports,
    DailyCount,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Saving {
    Passwords,
    Addresses,
    Payments,
}

#[derive(Clone, Debug, PartialEq)]
pub enum AgentEdit {
    Threads(bool),
    OtherApps(bool),
    YourTabs(bool),
    Notify(Nudge),
    Model(Cli, Arc<str>),
    Revoke { agent: Arc<str>, site: Arc<str> },
    Unfence(Arc<str>),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Effect {
    Core(CoreSwitch, bool),
    ArchiveAfter(f64),
    PageZoom(f64),
    Appearance(i32),
    SearchEngine(Arc<str>, SearchEngine),
    Saving(Arc<str>, Saving, bool),
    SpaceProfile(u64, Arc<str>),
    Telemetry(Telemetry, bool),
    App(AppSwitch, bool),
    Ui2(Ui2Prefs),
    Agents(AgentEdit),
    AutomaticUpdates(bool),
    Follow(Track),
    CheckForUpdates,
    SignIn,
    MakeDefault,
    LinkRules(Vec<LinkRule>),
    Open(&'static str),
    Scope(Arc<str>),
    Kept(Pref),
    Classic(Section, &'static str),
    Close,
}

pub enum SettingsAction<'a> {
    Change(&'a Change, &'a SettingsState),
    Request(&'a Request),
}

pub fn classic_section(room: SettingsRoom) -> Section {
    match room {
        SettingsRoom::General => Section::General,
        SettingsRoom::SpacesProfiles => Section::TabsAndSpaces,
        SettingsRoom::PrivacyPasswords => Section::Privacy,
        SettingsRoom::Shortcuts => Section::Shortcuts,
        SettingsRoom::SyncAccount => Section::SyncImport,
        SettingsRoom::Providers => Section::OtherApps,
        SettingsRoom::Threads => Section::Threads,
        SettingsRoom::ActivityLog => Section::Access,
        SettingsRoom::BrowsingDev => Section::Window,
        SettingsRoom::LinkRouting => Section::Links,
        SettingsRoom::About => Section::About,
    }
}

fn classic(pref: Pref) -> Effect {
    let section = match pref {
        Pref::ManagePasswords | Pref::ManagePasskeys => Section::Passwords,
        Pref::Import | Pref::Export | Pref::RestoreBackup => Section::SyncImport,
        Pref::DefaultModel | Pref::AddProvider => Section::Models,
        Pref::AddBlocked => Section::Access,
        _ => classic_section(pref.room()),
    };
    Effect::Classic(section, pref.label())
}

fn ui2_of(state: &SettingsState) -> Ui2Prefs {
    let p = &state.prefs;
    Ui2Prefs {
        surface: p.surface,
        sidebar: p.sidebar,
        address_pill: p.address_pill,
        drag_to_split: p.drag_to_split,
        thread_access: p.thread_access,
        mcp_access: p.mcp_access,
        effort: p.effort,
        private_threads: p.private_threads,
    }
}

fn profile_switch(state: &SettingsState, profile: &Arc<str>, pref: Pref) -> Effect {
    let prefs = (state.profile(profile)).map_or(ProfilePrefs::default(), |it| it.prefs.clone());
    let (saving, on) = match pref {
        Pref::SavePasswords => (Saving::Passwords, prefs.save_passwords),
        Pref::SaveAddresses => (Saving::Addresses, prefs.save_addresses),
        Pref::SavePayments => (Saving::Payments, prefs.save_payments),
        _ => return Effect::Kept(pref),
    };
    Effect::Saving(profile.clone(), saving, on)
}

fn model_effect(state: &SettingsState) -> Effect {
    let chosen = state.models.get(state.prefs.default_model);
    let cli = chosen.and_then(|model| {
        (Cli::ALL.into_iter())
            .find(|cli| cli.name() == &*model.provider)
            .map(|cli| (cli, model.id.clone()))
    });
    match cli {
        Some((cli, id)) => Effect::Agents(AgentEdit::Model(cli, id)),
        None => classic(Pref::DefaultModel),
    }
}

fn pref_effect(pref: Pref, state: &SettingsState) -> Effect {
    let p = &state.prefs;
    let core = |switch: CoreSwitch, on: bool| Effect::Core(switch, on);
    match pref {
        Pref::AskBeforeQuitting => core(CoreSwitch::WarnBeforeQuitting, p.ask_before_quitting),
        Pref::AskWhereToSave => core(CoreSwitch::AskWhereToSave, p.ask_where_to_save),
        Pref::UnloadIdleTabs => core(CoreSwitch::UnloadIdleTabs, p.unload_idle_tabs),
        Pref::AskBeforeProfileMove => {
            core(CoreSwitch::WarnMovingProfiles, p.ask_before_profile_move)
        }
        Pref::Shield => core(CoreSwitch::AdBlocking, p.shield),
        Pref::SiteNotifications => core(CoreSwitch::NotificationPrompts, p.site_notifications),
        Pref::LinkPeek => core(CoreSwitch::LinkPreviews, p.link_peek),
        Pref::Startup => core(CoreSwitch::RestoreWindows, p.startup == Startup::Restore),
        Pref::ArchiveAfter => Effect::ArchiveAfter(archive_seconds(p.archive_after)),
        Pref::PageZoom => Effect::PageZoom(zoom_factor(p.page_zoom)),
        Pref::Theme => Effect::Appearance(appearance_code(p.theme)),
        Pref::SearchEngine => Effect::SearchEngine(state.scope().name.clone(), p.search_engine),
        Pref::CrashReports => Effect::Telemetry(Telemetry::CrashReports, p.crash_reports),
        Pref::DailyCounts => Effect::Telemetry(Telemetry::DailyCount, p.daily_counts),
        Pref::CleanLinks => Effect::App(AppSwitch::CleanLinks, p.clean_links),
        Pref::PinnedInNumberKeys => {
            Effect::App(AppSwitch::PinnedInNumberKeys, p.pinned_in_number_keys)
        }
        Pref::LastTabOnNine => Effect::App(AppSwitch::LastTabOnNine, p.last_tab_on_nine),
        Pref::SignInPeek => Effect::App(AppSwitch::SignInPeek, p.sign_in_peek),
        Pref::Surface
        | Pref::Sidebar
        | Pref::AddressPill
        | Pref::DragToSplit
        | Pref::ThreadAccess
        | Pref::McpAccess
        | Pref::ReasoningEffort
        | Pref::PrivateThreads => Effect::Ui2(ui2_of(state)),
        Pref::Threads => Effect::Agents(AgentEdit::Threads(p.threads)),
        Pref::Mcp => Effect::Agents(AgentEdit::OtherApps(p.mcp)),
        Pref::SeeTabs => Effect::Agents(AgentEdit::YourTabs(p.see_tabs)),
        Pref::NotifyMe => Effect::Agents(AgentEdit::Notify(nudge(p.notify))),
        Pref::DefaultModel => model_effect(state),
        Pref::AutoUpdate => Effect::AutomaticUpdates(p.auto_update),
        Pref::ReleaseTrack => Effect::Follow(match p.release_track {
            ReleaseTrack::Nightly => Track::Nightly,
            ReleaseTrack::Official => Track::Release,
        }),
        Pref::Sync if p.sync && state.account.is_none() => Effect::SignIn,
        Pref::ProfileScope => Effect::Scope(state.scope().name.clone()),
        Pref::AgentAutofill | Pref::WebRtcPublicOnly => Effect::Kept(pref),
        _ => classic(pref),
    }
}

fn request_effect(pref: Pref) -> Effect {
    match pref {
        Pref::DefaultBrowser => Effect::MakeDefault,
        Pref::Account => Effect::SignIn,
        Pref::CheckNow => Effect::CheckForUpdates,
        Pref::Website => Effect::Open(WEBSITE_URL),
        Pref::Source => Effect::Open(SOURCE_URL),
        Pref::PrivacyPolicy => Effect::Open(build_info::PRIVACY_POLICY),
        _ => classic(pref),
    }
}

pub fn route(action: SettingsAction) -> Effect {
    match action {
        SettingsAction::Change(change, state) => match change {
            Change::Pref(pref) => pref_effect(*pref, state),
            Change::Profile(profile, pref) => profile_switch(state, profile, *pref),
            Change::Assign { space, profile } => Effect::SpaceProfile(*space, profile.clone()),
            Change::Revoke(grant) => Effect::Agents(AgentEdit::Revoke {
                agent: grant.agent.clone(),
                site: grant.site.clone(),
            }),
            Change::Unblock { site, .. } => Effect::Agents(AgentEdit::Unfence(site.clone())),
            Change::Shortcuts => Effect::Classic(Section::Shortcuts, Pref::ResetShortcuts.label()),
            Change::LinkRules => Effect::LinkRules(state.link_rules.clone()),
        },
        SettingsAction::Request(request) => match request {
            Request::Pref(pref) => request_effect(*pref),
            Request::Provider(_) => Effect::Classic(Section::Models, Pref::AddProvider.label()),
            Request::RenameSpace(_) | Request::DeleteSpace(_) => {
                Effect::Classic(Section::TabsAndSpaces, Pref::NewSpace.label())
            }
            Request::Rebind(_) => Effect::Classic(Section::Shortcuts, "Keyboard"),
            Request::Close => Effect::Close,
        },
    }
}

pub fn merged_rules(mut rules: link_rules::Rules, shown: &[LinkRule]) -> link_rules::Rules {
    rules.rules.retain(|rule| !shown_rule(rule));
    rules.rules.extend(shown.iter().map(|rule| Rule {
        condition: Condition::Contains,
        text: rule.site.to_string(),
        space: rule.space,
    }));
    rules
}

fn shown_rule(rule: &Rule) -> bool {
    let special = rule.space == link_rules::FRONT || rule.space == link_rules::LITTLE;
    rule.condition == Condition::Contains && !special
}

pub fn shown_rules(rules: &link_rules::Rules) -> Vec<LinkRule> {
    (rules.rules.iter())
        .filter(|rule| shown_rule(rule))
        .map(|rule| LinkRule {
            site: rule.text.to_lowercase().into(),
            space: rule.space,
        })
        .collect()
}

fn ids(copy: unsafe extern "C" fn(*mut bc::bc_id, usize) -> usize) -> Vec<bc::bc_id> {
    let count = unsafe { copy(std::ptr::null_mut(), 0) };
    let mut ids = vec![0; count];
    let count = unsafe { copy(ids.as_mut_ptr(), ids.len()) };
    ids.truncate(count);
    ids
}

fn named(copy: unsafe extern "C" fn(bc::bc_id, *mut c_char, usize) -> usize, id: u64) -> String {
    let length = unsafe { copy(id, std::ptr::null_mut(), 0) };
    let mut text = vec![0u8; length + 1];
    unsafe { copy(id, text.as_mut_ptr().cast(), text.len()) };
    text.truncate(length);
    String::from_utf8_lossy(&text).into_owned()
}

fn saving_code(saving: Saving) -> i32 {
    (match saving {
        Saving::Passwords => bc::BC_SAVE_PASSWORDS,
        Saving::Addresses => bc::BC_SAVE_ADDRESSES,
        Saving::Payments => bc::BC_SAVE_CARDS,
    }) as i32
}

fn offers_to_save(profile: u64, saving: Saving) -> bool {
    let mut offers = false;
    let known = unsafe { bc::bc_profile_offers_to_save(profile, saving_code(saving), &mut offers) };
    known && offers
}

fn profile_ids() -> Vec<(u64, String)> {
    (ids(bc::bc_profiles).into_iter())
        .map(|id| (id, named(bc::bc_profile_name, id)))
        .collect()
}

fn profile_id(name: &str) -> Option<u64> {
    (profile_ids().into_iter())
        .find(|(_, each)| each == name)
        .map(|(id, _)| id)
}

fn search_engines(profile: u64) -> Vec<(String, String)> {
    (named(bc::bc_profile_search_engines, profile).lines())
        .filter_map(|line| line.split_once('\t'))
        .map(|(keyword, name)| (keyword.to_owned(), name.to_owned()))
        .collect()
}

fn live_search_engine(profile: u64) -> Option<SearchEngine> {
    let keyword = named(bc::bc_profile_search_engine, profile);
    let engines = search_engines(profile);
    let (_, name) = engines.iter().find(|(each, _)| *each == keyword)?;
    search_choice(name)
}

fn live_agents(cx: &App) -> LiveAgents {
    let Some(agents) = agents::global(cx) else {
        return LiveAgents::default();
    };
    let agents = agents.read(cx);
    let connected = |cli: Cli| agents.found(cli) == woven_agents::ready::Ready::SignedIn;
    let providers = (Cli::ALL.into_iter())
        .map(|cli| Provider {
            name: cli.name().into(),
            connected: connected(cli),
        })
        .collect();
    let models = (Cli::ALL.into_iter().filter(|cli| connected(*cli)))
        .flat_map(|cli| {
            (agents.task_listing(cli).listed.into_iter()).map(move |(id, label)| ModelChoice {
                provider: cli.name().into(),
                id: id.into(),
                label: plain(&label),
            })
        })
        .collect();
    let chosen_model = (Cli::ALL.into_iter())
        .find(|cli| connected(*cli))
        .map(|cli| agents.task_model(cli))
        .filter(|chosen| !chosen.is_empty())
        .map(Arc::from);
    let now = SystemTime::now();
    let activity: Vec<ActivityEntry> = (agents.recent().take(ACTIVITY_SHOWN))
        .map(|entry| activity_entry(entry, &agents.agent_name(&entry.agent), now))
        .collect();
    let mut seen: Vec<&str> = (agents.recent().take(ACTIVITY_SHOWN))
        .map(|entry| entry.agent.as_ref())
        .collect();
    seen.sort_unstable();
    seen.dedup();
    let grants = (seen.into_iter())
        .flat_map(|agent| {
            (agents.grants(agent).into_iter())
                .filter(|(_, may)| *may)
                .map(move |(site, _)| SiteGrant {
                    site: site.as_ref().into(),
                    agent: agent.into(),
                })
        })
        .collect();
    LiveAgents {
        threads: agents.threads(),
        other_apps: agents.other_apps(),
        your_tabs: agents.your_tabs(),
        notify: agents.notify(),
        providers,
        models,
        chosen_model,
        activity,
        grants,
        fenced: agents
            .fenced()
            .iter()
            .map(|site| site.as_str().into())
            .collect(),
    }
}

pub fn gather(services: &Services, cx: &App) -> Live {
    let synced = account::synced(cx);
    let profiles: Vec<(u64, String)> = profile_ids();
    let front_space = services.app.front_space(cx);
    let front_profile = unsafe { bc::bc_space_profile(front_space) };
    let spaces = (ids(bc::bc_spaces).into_iter())
        .filter(|space| named(bc::bc_space_agent, *space).is_empty())
        .map(|space| {
            let profile = unsafe { bc::bc_space_profile(space) };
            LiveSpace {
                id: space,
                name: named(bc::bc_space_name, space).into(),
                profile: named(bc::bc_profile_name, profile).into(),
            }
        })
        .collect();
    let app = &services.app;
    let followed = updates::followed(cx).unwrap_or(updates::built(cx));
    Live {
        version: build_info::version().into(),
        nightly: followed == Track::Nightly,
        automatic_updates: updates::automatic(cx).unwrap_or(true),
        is_default: app.is_default_browser(),
        appearance: shell::app_appearance(cx),
        ui2: ui2_prefs(cx),
        search_engine: live_search_engine(front_profile),
        restore_windows: unsafe { bc::bc_restore_windows() },
        warn_before_quitting: unsafe { bc::bc_warn_before_quitting() },
        ask_where_to_save: unsafe { bc::bc_ask_where_to_save() },
        archive_after: unsafe { bc::bc_archive_after() },
        unload_idle_tabs: unsafe { bc::bc_unload_idle_tabs() },
        page_zoom: unsafe { bc::bc_page_zoom() },
        warn_moving_profiles: unsafe { bc::bc_warn_moving_profiles() },
        ad_blocking: unsafe { bc::bc_ad_blocking() },
        clean_links: app.switch(AppSwitch::CleanLinks, cx),
        notification_prompts: unsafe { bc::bc_notification_prompts() },
        link_previews: unsafe { bc::bc_link_previews() },
        crash_reports: unsafe { bc::bc_send_crash_reports() },
        daily_counts: daily_count::on(std::path::Path::new(&profile_dir())),
        pinned_in_number_keys: app.switch(AppSwitch::PinnedInNumberKeys, cx),
        last_tab_on_nine: app.switch(AppSwitch::LastTabOnNine, cx),
        sign_in_peek: app.switch(AppSwitch::SignInPeek, cx),
        account: LiveAccount {
            status: synced.status,
            email: synced.email.as_ref().into(),
            server: synced.server.as_ref().into(),
        },
        agents: live_agents(cx),
        profiles: (profiles.into_iter())
            .map(|(id, name)| LiveProfile {
                name: name.into(),
                save_passwords: offers_to_save(id, Saving::Passwords),
                save_addresses: offers_to_save(id, Saving::Addresses),
                save_payments: offers_to_save(id, Saving::Payments),
            })
            .collect(),
        spaces,
        front_space,
        link_rules: shown_rules(&services.link_rules.rules()),
    }
}

fn set_core(switch: CoreSwitch, on: bool) {
    unsafe {
        match switch {
            CoreSwitch::RestoreWindows => bc::bc_set_restore_windows(on),
            CoreSwitch::WarnBeforeQuitting => bc::bc_set_warn_before_quitting(on),
            CoreSwitch::AskWhereToSave => bc::bc_set_ask_where_to_save(on),
            CoreSwitch::UnloadIdleTabs => bc::bc_set_unload_idle_tabs(on),
            CoreSwitch::WarnMovingProfiles => bc::bc_set_warn_moving_profiles(on),
            CoreSwitch::AdBlocking => bc::bc_set_ad_blocking(on),
            CoreSwitch::NotificationPrompts => bc::bc_set_notification_prompts(on),
            CoreSwitch::LinkPreviews => bc::bc_set_link_previews(on),
        }
    }
}

fn edit_agents(edit: AgentEdit, cx: &mut App) {
    let Some(agents) = agents::global(cx) else {
        return;
    };
    agents.update(cx, |agents: &mut Agents, cx| match edit {
        AgentEdit::Threads(on) => agents.set_threads(on, cx),
        AgentEdit::OtherApps(on) => agents.set_other_apps(on, cx),
        AgentEdit::YourTabs(on) => agents.set_your_tabs(on, cx),
        AgentEdit::Notify(nudge) => agents.set_notify(nudge, cx),
        AgentEdit::Model(cli, id) => agents.set_task_model(cli, &id, cx),
        AgentEdit::Revoke { agent, site } => agents.revoke(&agent, Some(&site), cx),
        AgentEdit::Unfence(site) => agents.unfence(&site, cx),
    });
}

fn open_url(url: &str, cx: &mut App) {
    let url = match url.contains("://") {
        true => url.to_owned(),
        false => format!("https://{url}"),
    };
    cx.open_url(&url);
}

pub fn apply_settings_action(action: SettingsAction, services: &Services, cx: &mut App) {
    let effect = route(action);
    log!("browser: ui2 settings {effect:?}");
    run(effect, services, cx);
}

fn run(effect: Effect, services: &Services, cx: &mut App) {
    match effect {
        Effect::Core(switch, on) => set_core(switch, on),
        Effect::ArchiveAfter(seconds) => unsafe { bc::bc_set_archive_after(seconds) },
        Effect::PageZoom(factor) => unsafe { bc::bc_set_page_zoom(factor) },
        Effect::Appearance(code) => {
            unsafe { bc::bc_set_appearance(code) };
            services.app.appearance_changed(cx);
        }
        Effect::SearchEngine(profile, engine) => {
            let id = profile_id(&profile);
            let keyword =
                id.and_then(|id| Some((id, engine_keyword(&search_engines(id), engine)?)));
            match keyword.and_then(|(id, keyword)| Some((id, CString::new(keyword).ok()?))) {
                Some((id, keyword)) => unsafe {
                    bc::bc_profile_set_search_engine(id, keyword.as_ptr());
                },
                None => services.app.show_classic(
                    Section::General,
                    Pref::SearchEngine.label().into(),
                    cx,
                ),
            }
        }
        Effect::Saving(profile, saving, on) => {
            if let Some(id) = profile_id(&profile) {
                unsafe { bc::bc_profile_set_offers_to_save(id, saving_code(saving), on) };
            }
        }
        Effect::SpaceProfile(space, profile) => {
            if let Some(id) = profile_id(&profile) {
                unsafe { bc::bc_space_set_profile(space, id) };
            }
        }
        Effect::Telemetry(Telemetry::CrashReports, on) => unsafe {
            bc::bc_set_send_crash_reports(on)
        },
        Effect::Telemetry(Telemetry::DailyCount, on) => {
            let dir = profile_dir();
            if let Err(error) = daily_count::answer(std::path::Path::new(&dir), on) {
                log!("couldn't keep the daily count answer: {error}");
            }
        }
        Effect::App(which, on) => services.app.set_switch(which, on, cx),
        Effect::Ui2(prefs) => save_ui2_prefs(prefs, cx),
        Effect::Agents(edit) => edit_agents(edit, cx),
        Effect::AutomaticUpdates(on) => updates::set_automatic(on, cx),
        Effect::Follow(track) => updates::follow(track, cx),
        Effect::CheckForUpdates => updates::act(Action::Check, cx),
        Effect::SignIn => match account::synced(cx).status {
            Status::SignedOut => services.account.sign_in(),
            _ => services
                .app
                .show_classic(Section::SyncImport, Pref::Account.label().into(), cx),
        },
        Effect::MakeDefault => services.app.make_default_browser(),
        Effect::LinkRules(shown) => {
            let host = &services.link_rules;
            host.set_rules(&merged_rules(host.rules(), &shown));
        }
        Effect::Open(url) => open_url(url, cx),
        Effect::Scope(profile) => log!("browser: ui2 settings for profile {profile}"),
        Effect::Kept(_) => refresh_window(services, cx),
        Effect::Classic(section, row) => services.app.show_classic(section, row.into(), cx),
        Effect::Close => close_settings_window(cx),
    }
}

struct Glue {
    services: Services,
}

impl SettingsHost for Glue {
    fn changed(&self, change: &Change, state: &SettingsState, cx: &mut App) {
        apply_settings_action(SettingsAction::Change(change, state), &self.services, cx);
    }

    fn request(&self, request: Request, cx: &mut App) {
        apply_settings_action(SettingsAction::Request(&request), &self.services, cx);
    }
}

struct SettingsWindow {
    window: WindowHandle<SettingsView>,
    services: Services,
}

impl Global for SettingsWindow {}

fn refresh(view: &mut SettingsView, services: &Services, cx: &mut Context<SettingsView>) {
    let fresh = build_settings_snapshot(&gather(services, cx));
    view.update_state(cx, |state| carry(state, fresh));
}

fn refresh_window(services: &Services, cx: &mut App) {
    let Some(window) = cx.try_global::<SettingsWindow>().map(|open| open.window) else {
        return;
    };
    let services = services.clone();
    cx.defer(move |cx| {
        _ = window.update(cx, |view, _, cx| refresh(view, &services, cx));
    });
}

pub fn close_settings_window(cx: &mut App) {
    let Some(open) = cx.try_global::<SettingsWindow>() else {
        return;
    };
    let window = open.window;
    cx.remove_global::<SettingsWindow>();
    cx.defer(move |cx| {
        _ = window.update(cx, |_, window, _| window.remove_window());
    });
}

pub fn open_settings_window(services: Services, cx: &mut App) {
    if let Some(window) = cx.try_global::<SettingsWindow>().map(|open| open.window) {
        let services = cx.global::<SettingsWindow>().services.clone();
        let shown = window.update(cx, |view, window, cx| {
            window.activate_window();
            refresh(view, &services, cx);
        });
        if shown.is_ok() {
            return;
        }
        cx.remove_global::<SettingsWindow>();
    }
    let first = build_settings_snapshot(&gather(&services, cx));
    let host: Rc<dyn SettingsHost> = Rc::new(Glue {
        services: services.clone(),
    });
    let bounds = Bounds::centered(
        None,
        size(
            px(woven_ui::settings::WIDTH),
            px(woven_ui::settings::HEIGHT),
        ),
        cx,
    );
    let options = settings_column::window_options(bounds, SettingsRoom::General.name().into());
    let watched = services.clone();
    let window = cx.open_window(options, move |window, cx| {
        cx.new(|cx: &mut Context<SettingsView>| {
            let live = watched.clone();
            if let Some(agents) = agents::global(cx) {
                cx.observe(&agents, move |view, _, cx| refresh(view, &live, cx))
                    .detach();
            }
            let live = watched.clone();
            cx.observe_global::<account::Synced>(move |view, cx| refresh(view, &live, cx))
                .detach();
            let live = watched.clone();
            updates::observe_view(cx, move |view, cx| refresh(view, &live, cx)).detach();
            let live = watched.clone();
            cx.observe_global::<shell::AppAppearance>(move |view, cx| refresh(view, &live, cx))
                .detach();
            cx.observe_window_appearance(window, |_, _, cx| cx.notify())
                .detach();
            window.on_window_should_close(cx, |_, cx| {
                cx.remove_global::<SettingsWindow>();
                true
            });
            let view = SettingsView::new(host, first, cx);
            window.focus(&view.focus_handle(cx), cx);
            view
        })
    });
    match window {
        Ok(window) => {
            cx.set_global(SettingsWindow { window, services });
            log!("browser: ui2 settings opened");
        }
        Err(error) => log!("browser: ui2 settings couldn't open: {error}"),
    }
}

#[cfg(test)]
mod tests;
