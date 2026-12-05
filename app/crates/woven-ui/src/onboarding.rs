use std::f32::consts::TAU;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, Background, ClickEvent, Context, Div, Entity, FocusHandle, Focusable,
    FontWeight, PathBuilder, Render, SharedString, Stateful, Subscription, Window,
    WindowAppearance, canvas, div, linear_color_stop, linear_gradient, point, prelude::*, px, rgba,
};
use woven_text_input::{Colors, TextInput};

use crate::cell::{LIST_WIDTH, TILE_WIDTH, line};
use crate::glass;
use crate::icon::{Icon, icon};
use crate::tokens::{SurfaceStyle, Theme, radius, size, space, text};

pub const WIDTH: f32 = 1240.;
pub const HEIGHT: f32 = 780.;
pub const RAIL_WIDTH: f32 = 420.;
pub const RAIL_PAD: f32 = 40.;
pub const STAGE_INSET: f32 = 16.;
pub const STAGE_RADIUS: f32 = 28.;
pub const TITLE: f32 = 28.;
pub const HERO: f32 = 40.;
pub const LEDE: f32 = 14.;
pub const CONTROL: f32 = 30.;
pub const SWITCH_WIDTH: f32 = 30.;
pub const SWITCH_HEIGHT: f32 = 18.;
pub const IMPORT_TIME: Duration = Duration::from_millis(1400);
pub const CLI_LINE: Duration = Duration::from_millis(260);
pub const REVEAL_SPAN: f32 = 0.3;
pub const DEFAULT_SPACE: &str = "Studio";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Palette {
    pub canvas: u32,
    pub raised: u32,
    pub stage: u32,
    pub ink: u32,
    pub ink2: u32,
    pub ink3: u32,
    pub ink4: u32,
    pub hair: u32,
    pub fill: u32,
    pub fill2: u32,
    pub amber: u32,
    pub amber_wash: u32,
    pub button: u32,
    pub button_ink: u32,
}

pub const WARM_CORD: Palette = Palette {
    canvas: 0xF3F0E8FF,
    raised: 0xFBF9F4FF,
    stage: 0xEAE6DCFF,
    ink: 0x161618FF,
    ink2: 0x161618C2,
    ink3: 0x16161885,
    ink4: 0x16161838,
    hair: 0x1616181A,
    fill: 0x1616180D,
    fill2: 0x16161817,
    amber: crate::tokens::LIGHT.signal,
    amber_wash: 0xD58A3C24,
    button: 0x161618FF,
    button_ink: 0xF3F0E8FF,
};

pub const WARM_CHARCOAL: Palette = Palette {
    canvas: 0x141416FF,
    raised: 0x1C1D21FF,
    stage: 0x0E0F12FF,
    ink: 0xF3F0E8FF,
    ink2: 0xF3F0E8C2,
    ink3: 0xF3F0E885,
    ink4: 0xF3F0E838,
    hair: 0xF3F0E81A,
    fill: 0xF3F0E80F,
    fill2: 0xF3F0E81C,
    amber: crate::tokens::DARK.signal,
    amber_wash: 0xE3A05A2E,
    button: 0xF3F0E8FF,
    button_ink: 0x141416FF,
};

impl Palette {
    pub fn of(dark: bool) -> &'static Palette {
        match dark {
            true => &WARM_CHARCOAL,
            false => &WARM_CORD,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HostOs {
    MacOs,
    Windows,
    Linux,
}

impl HostOs {
    pub const ALL: [HostOs; 3] = [HostOs::MacOs, HostOs::Windows, HostOs::Linux];

    pub fn current() -> HostOs {
        match () {
            _ if cfg!(target_os = "macos") => HostOs::MacOs,
            _ if cfg!(target_os = "windows") => HostOs::Windows,
            _ => HostOs::Linux,
        }
    }

    pub fn browsers(self) -> &'static [Browser] {
        match self {
            HostOs::MacOs => &[Browser::Arc, Browser::Chrome, Browser::Safari],
            HostOs::Windows => &[
                Browser::Chrome,
                Browser::Edge,
                Browser::Firefox,
                Browser::Arc,
            ],
            HostOs::Linux => &[Browser::Chrome, Browser::Firefox, Browser::Brave],
        }
    }

    pub fn vaults(self) -> &'static [Vault] {
        match self {
            HostOs::MacOs => &[Vault::OnePassword, Vault::Bitwarden, Vault::ICloud],
            HostOs::Windows | HostOs::Linux => {
                &[Vault::OnePassword, Vault::Bitwarden, Vault::KeePassXc]
            }
        }
    }

    pub fn cli_path(self) -> &'static str {
        match self {
            HostOs::MacOs => "/usr/local/bin/woven",
            HostOs::Windows => "%LOCALAPPDATA%\\woven\\bin\\woven.exe",
            HostOs::Linux => "~/.local/bin/woven",
        }
    }

    pub fn cli_dir(self) -> &'static str {
        match self {
            HostOs::MacOs => "/usr/local/bin",
            HostOs::Windows => "%LOCALAPPDATA%\\woven\\bin",
            HostOs::Linux => "~/.local/bin",
        }
    }

    pub fn mcp_socket(self) -> &'static str {
        match self {
            HostOs::MacOs | HostOs::Linux => "~/.woven/mcp.sock",
            HostOs::Windows => "\\\\.\\pipe\\woven-mcp",
        }
    }

    pub fn modifier(self) -> &'static str {
        match self {
            HostOs::MacOs => "⌘",
            HostOs::Windows | HostOs::Linux => "Ctrl",
        }
    }

    pub fn chord(self, key: &str) -> String {
        match self {
            HostOs::MacOs => format!("⌘{key}"),
            HostOs::Windows | HostOs::Linux => format!("Ctrl+{key}"),
        }
    }

    pub fn gestures(self) -> [(String, &'static str); 4] {
        [
            (self.chord("T"), "Ask or go anywhere"),
            (self.chord("F"), "Find on this page"),
            (self.chord("S"), "Show or hide the sidebar"),
            (self.chord("L"), "Edit the address"),
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Browser {
    Arc,
    Chrome,
    Safari,
    Edge,
    Firefox,
    Brave,
}

impl Browser {
    pub fn name(self) -> &'static str {
        match self {
            Browser::Arc => "Arc",
            Browser::Chrome => "Chrome",
            Browser::Safari => "Safari",
            Browser::Edge => "Edge",
            Browser::Firefox => "Firefox",
            Browser::Brave => "Brave",
        }
    }

    pub fn brings(self) -> &'static str {
        match self {
            Browser::Arc => "Spaces, pinned tabs and favorites",
            Browser::Chrome | Browser::Edge | Browser::Brave => {
                "Profiles as Spaces, bookmarks and open tabs"
            }
            Browser::Safari => "Profiles, favorites and open tabs",
            Browser::Firefox => "Containers as Spaces, bookmarks and open tabs",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Vault {
    OnePassword,
    Bitwarden,
    ICloud,
    KeePassXc,
}

impl Vault {
    pub fn short(self) -> &'static str {
        match self {
            Vault::OnePassword => "1Password",
            Vault::Bitwarden => "Bitwarden",
            Vault::ICloud => "iCloud Passwords",
            Vault::KeePassXc => "KeePassXC",
        }
    }

    pub fn name(self, os: HostOs) -> String {
        match (self, os) {
            (Vault::OnePassword, HostOs::MacOs) => "1Password (Touch ID)".into(),
            (Vault::OnePassword, HostOs::Windows) => "1Password (Windows Hello)".into(),
            _ => self.short().into(),
        }
    }

    pub fn unlock(self, os: HostOs) -> &'static str {
        match (self, os) {
            (Vault::OnePassword | Vault::ICloud, HostOs::MacOs) => "Touch ID",
            (Vault::OnePassword, HostOs::Windows) => "Windows Hello",
            (Vault::OnePassword, HostOs::Linux) => "your 1Password unlock",
            (Vault::Bitwarden, _) => "your Bitwarden unlock",
            _ => "your vault's unlock",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Appearance {
    #[default]
    Auto,
    Light,
    Dark,
}

impl Appearance {
    pub const ALL: [Appearance; 3] = [Appearance::Auto, Appearance::Light, Appearance::Dark];

    pub fn label(self) -> &'static str {
        match self {
            Appearance::Auto => "Auto",
            Appearance::Light => "Light",
            Appearance::Dark => "Dark",
        }
    }

    pub fn dark(self, os_dark: bool) -> bool {
        match self {
            Appearance::Auto => os_dark,
            Appearance::Light => false,
            Appearance::Dark => true,
        }
    }
}

pub const SURFACES: [SurfaceStyle; 2] = [SurfaceStyle::Glass, SurfaceStyle::Solid];

pub fn surface_label(style: SurfaceStyle) -> &'static str {
    match style {
        SurfaceStyle::Glass => "Glass",
        SurfaceStyle::Solid => "Solid",
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SidebarMode {
    #[default]
    AutoHide,
    Pinned,
}

impl SidebarMode {
    pub const ALL: [SidebarMode; 2] = [SidebarMode::AutoHide, SidebarMode::Pinned];

    pub fn label(self) -> &'static str {
        match self {
            SidebarMode::AutoHide => "Auto-hide",
            SidebarMode::Pinned => "Pinned",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum AddressPill {
    #[default]
    Smart,
    Minimal,
}

impl AddressPill {
    pub const ALL: [AddressPill; 2] = [AddressPill::Smart, AddressPill::Minimal];

    pub fn label(self) -> &'static str {
        match self {
            AddressPill::Smart => "Smart",
            AddressPill::Minimal => "Minimal",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Provider {
    Anthropic,
    OpenAi,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Model {
    pub provider: Provider,
    pub id: &'static str,
    pub label: &'static str,
}

const ANTHROPIC_MODELS: [Model; 3] = [
    Model {
        provider: Provider::Anthropic,
        id: "claude-opus-5-5",
        label: "Claude Opus 5.5",
    },
    Model {
        provider: Provider::Anthropic,
        id: "claude-sonnet-5-5",
        label: "Claude Sonnet 5.5",
    },
    Model {
        provider: Provider::Anthropic,
        id: "claude-haiku-5-5",
        label: "Claude Haiku 5.5",
    },
];

const OPENAI_MODELS: [Model; 1] = [Model {
    provider: Provider::OpenAi,
    id: "codex",
    label: "Codex",
}];

impl Provider {
    pub const ALL: [Provider; 2] = [Provider::Anthropic, Provider::OpenAi];

    pub fn label(self) -> &'static str {
        match self {
            Provider::Anthropic => "Anthropic · Claude",
            Provider::OpenAi => "OpenAI · Codex",
        }
    }

    pub fn models(self) -> &'static [Model] {
        match self {
            Provider::Anthropic => &ANTHROPIC_MODELS,
            Provider::OpenAi => &OPENAI_MODELS,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum McpMode {
    ReadOnly,
    #[default]
    Guard,
    Full,
}

impl McpMode {
    pub const ALL: [McpMode; 3] = [McpMode::ReadOnly, McpMode::Guard, McpMode::Full];

    pub fn label(self) -> &'static str {
        match self {
            McpMode::ReadOnly => "Read only",
            McpMode::Guard => "Guard",
            McpMode::Full => "Full",
        }
    }

    pub fn means(self) -> &'static str {
        match self {
            McpMode::ReadOnly => "agents read pages and never act",
            McpMode::Guard => "agents act and ask before anything sensitive",
            McpMode::Full => "agents act on sites you granted without asking",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ImportPhase {
    #[default]
    Idle,
    Importing {
        progress: f32,
    },
    Done,
}

impl ImportPhase {
    pub fn progress(self) -> f32 {
        match self {
            ImportPhase::Idle => 0.,
            ImportPhase::Importing { progress } => progress.clamp(0., 1.),
            ImportPhase::Done => 1.,
        }
    }

    pub fn reveal(self, index: usize, count: usize) -> f32 {
        let start = index as f32 / count.max(1) as f32 * (1. - REVEAL_SPAN);
        ((self.progress() - start) / REVEAL_SPAN).clamp(0., 1.)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CliInstallState {
    #[default]
    Ready,
    Installing {
        step: usize,
    },
    Installed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SyncChoice {
    Email,
    NoAccount,
    SelfHosted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Step {
    Welcome,
    Browser,
    Material,
    Agents,
    Passwords,
    Cli,
    Woven,
}

impl Step {
    pub const ALL: [Step; 7] = [
        Step::Welcome,
        Step::Browser,
        Step::Material,
        Step::Agents,
        Step::Passwords,
        Step::Cli,
        Step::Woven,
    ];

    pub fn index(self) -> usize {
        Step::ALL.iter().position(|&step| step == self).unwrap_or(0)
    }

    pub fn next(self) -> Step {
        Step::ALL[(self.index() + 1).min(Step::ALL.len() - 1)]
    }

    pub fn back(self) -> Step {
        Step::ALL[self.index().saturating_sub(1)]
    }

    pub fn title(self) -> &'static str {
        match self {
            Step::Welcome => "Welcome to woven",
            Step::Browser => "Bring your browser",
            Step::Material => "Material & Space",
            Step::Agents => "AI accounts",
            Step::Passwords => "Passwords",
            Step::Cli => "CLI & local MCP",
            Step::Woven => "You're woven in",
        }
    }

    pub fn lede(self) -> &'static str {
        match self {
            Step::Welcome => {
                "Fast, private and yours to keep. Sync is end-to-end encrypted, and everything works without an account."
            }
            Step::Browser => {
                "Your Spaces, favorites and open tabs come along. Nothing leaves this machine."
            }
            Step::Material => {
                "Choose how woven sits on your screen, then name the Space you start in."
            }
            Step::Agents => {
                "Sign in with your own accounts. Each runs sandboxed and only acts where you let it."
            }
            Step::Passwords => {
                "woven fills from your password manager. Agents can ask for a fill but never see what is filled."
            }
            Step::Cli => {
                "Drive woven from a terminal, or let your own claude or codex CLI work in an Agent Space."
            }
            Step::Woven => {
                "A few gestures to start with. Everything here can change later in Settings."
            }
        }
    }

    pub fn full_bleed(self) -> bool {
        matches!(self, Step::Welcome | Step::Woven)
    }
}

pub const SEED_SPACES: [&str; 2] = ["Research", "Home"];
pub const SEED_FAVORITES: [&str; 4] = ["Figma", "Linear", "Calendar", "Mail"];
pub const SEED_TABS: [&str; 6] = [
    "Q4 launch plan",
    "Type specimen · Söhne",
    "Rust async patterns",
    "Flights to Lisbon",
    "Weekly design review",
    "Climbing gym schedule",
];
pub const SEED_COUNT: usize = SEED_SPACES.len() + SEED_FAVORITES.len() + SEED_TABS.len();

pub fn spring(t: f32) -> f32 {
    match t {
        t if t <= 0. => 0.,
        t if t >= 1. => 1.,
        t => 1. - (-6. * t).exp() * (10. * t).cos(),
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct OnboardingConfig {
    pub os: HostOs,
    pub version: SharedString,
}

#[derive(Clone, Debug, PartialEq)]
pub enum OnboardingAction {
    Step(Step),
    SyncWithEmail(String),
    StartWithoutAccount,
    SelfHostedSync,
    ChooseBrowser(Browser),
    Import(Browser),
    SkipImport,
    Appearance(Appearance),
    Surface(SurfaceStyle),
    Sidebar(SidebarMode),
    AddressPill(AddressPill),
    NameSpace(String),
    Connect(Provider),
    Disconnect(Provider),
    AddProvider,
    DefaultModel(Model),
    PrivateAgents(bool),
    Vault(Vault),
    AgentAutofill(bool),
    InstallCli {
        path: &'static str,
        mcp: bool,
        mode: McpMode,
    },
    Mcp(bool),
    McpMode(McpMode),
    Telemetry(bool),
    MakeDefault,
    Finish {
        space: String,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct OnboardingState {
    pub config: OnboardingConfig,
    pub os_dark: bool,
    pub step: Step,
    pub sync: Option<SyncChoice>,
    pub browser: Browser,
    pub import: ImportPhase,
    pub appearance: Appearance,
    pub surface: SurfaceStyle,
    pub sidebar: SidebarMode,
    pub address: AddressPill,
    pub space: String,
    pub connected: Vec<Provider>,
    pub model: Option<Model>,
    pub private_agents: bool,
    pub vault: Vault,
    pub agent_autofill: bool,
    pub cli: CliInstallState,
    pub mcp: bool,
    pub mcp_mode: McpMode,
    pub telemetry: bool,
    pub made_default: bool,
    clock: Duration,
}

impl OnboardingState {
    pub fn new(config: OnboardingConfig, os_dark: bool) -> Self {
        let os = config.os;
        Self {
            config,
            os_dark,
            step: Step::Welcome,
            sync: None,
            browser: os.browsers()[0],
            import: ImportPhase::Idle,
            appearance: Appearance::Auto,
            surface: SurfaceStyle::Glass,
            sidebar: SidebarMode::AutoHide,
            address: AddressPill::Smart,
            space: DEFAULT_SPACE.into(),
            connected: Vec::new(),
            model: None,
            private_agents: false,
            vault: os.vaults()[0],
            agent_autofill: true,
            cli: CliInstallState::Ready,
            mcp: true,
            mcp_mode: McpMode::Guard,
            telemetry: false,
            made_default: false,
            clock: Duration::ZERO,
        }
    }

    pub fn os(&self) -> HostOs {
        self.config.os
    }

    pub fn dark(&self) -> bool {
        self.appearance.dark(self.os_dark)
    }

    pub fn palette(&self) -> &'static Palette {
        Palette::of(self.dark())
    }

    pub fn theme(&self) -> &'static Theme {
        Theme::of(self.dark())
    }

    pub fn space_name(&self) -> &str {
        match self.space.trim() {
            "" => DEFAULT_SPACE,
            name => name,
        }
    }

    pub fn act(&mut self, action: &OnboardingAction) {
        match action {
            OnboardingAction::Step(step) => self.step = *step,
            OnboardingAction::SyncWithEmail(_) => self.chose_sync(SyncChoice::Email),
            OnboardingAction::StartWithoutAccount => self.chose_sync(SyncChoice::NoAccount),
            OnboardingAction::SelfHostedSync => self.chose_sync(SyncChoice::SelfHosted),
            OnboardingAction::ChooseBrowser(browser) => {
                if self.browser != *browser && !self.importing() {
                    self.browser = *browser;
                    self.import = ImportPhase::Idle;
                }
            }
            OnboardingAction::Import(browser) => {
                if !self.importing() {
                    self.browser = *browser;
                    self.import = ImportPhase::Importing { progress: 0. };
                }
            }
            OnboardingAction::SkipImport => self.step = Step::Material,
            OnboardingAction::Appearance(appearance) => self.appearance = *appearance,
            OnboardingAction::Surface(surface) => self.surface = *surface,
            OnboardingAction::Sidebar(sidebar) => self.sidebar = *sidebar,
            OnboardingAction::AddressPill(address) => self.address = *address,
            OnboardingAction::NameSpace(name) => self.space = name.trim().to_string(),
            OnboardingAction::Connect(provider) => {
                if !self.connected.contains(provider) {
                    self.connected.push(*provider);
                }
                if self.model.is_none() {
                    self.model = provider.models().first().copied();
                }
            }
            OnboardingAction::Disconnect(provider) => {
                self.connected.retain(|connected| connected != provider);
                if self.model.is_some_and(|model| model.provider == *provider) {
                    self.model = self
                        .connected
                        .first()
                        .and_then(|other| other.models().first().copied());
                }
            }
            OnboardingAction::AddProvider => {}
            OnboardingAction::DefaultModel(model) => {
                if self.connected.contains(&model.provider) {
                    self.model = Some(*model);
                }
            }
            OnboardingAction::PrivateAgents(on) => self.private_agents = *on,
            OnboardingAction::Vault(vault) => self.vault = *vault,
            OnboardingAction::AgentAutofill(on) => self.agent_autofill = *on,
            OnboardingAction::InstallCli { .. } => {
                if self.cli == CliInstallState::Ready {
                    self.cli = CliInstallState::Installing { step: 0 };
                    self.clock = Duration::ZERO;
                }
            }
            OnboardingAction::Mcp(on) => self.mcp = *on,
            OnboardingAction::McpMode(mode) => self.mcp_mode = *mode,
            OnboardingAction::Telemetry(on) => self.telemetry = *on,
            OnboardingAction::MakeDefault => self.made_default = true,
            OnboardingAction::Finish { .. } => {}
        }
    }

    fn chose_sync(&mut self, choice: SyncChoice) {
        self.sync = Some(choice);
        self.step = Step::Browser;
    }

    pub fn importing(&self) -> bool {
        matches!(self.import, ImportPhase::Importing { .. })
    }

    pub fn animating(&self) -> bool {
        self.importing() || matches!(self.cli, CliInstallState::Installing { .. })
    }

    pub fn advance(&mut self, dt: Duration) {
        if let ImportPhase::Importing { progress } = self.import {
            let progress = progress + dt.as_secs_f32() / IMPORT_TIME.as_secs_f32();
            self.import = match progress >= 1. {
                true => ImportPhase::Done,
                false => ImportPhase::Importing { progress },
            };
        }
        if let CliInstallState::Installing { .. } = self.cli {
            self.clock += dt;
            let step = (self.clock.as_millis() / CLI_LINE.as_millis()) as usize;
            self.cli = match step >= self.cli_lines().len() {
                true => CliInstallState::Installed,
                false => CliInstallState::Installing { step },
            };
        }
    }

    pub fn install_action(&self) -> OnboardingAction {
        OnboardingAction::InstallCli {
            path: self.os().cli_path(),
            mcp: self.mcp,
            mode: self.mcp_mode,
        }
    }

    pub fn cli_lines(&self) -> Vec<String> {
        let os = self.os();
        let mut lines = vec![
            format!("Linking woven {} to {}", self.config.version, os.cli_path()),
            match os {
                HostOs::Windows => format!("Adding {} to your user PATH", os.cli_dir()),
                HostOs::MacOs | HostOs::Linux => {
                    format!("Verifying PATH: {} is on it", os.cli_dir())
                }
            },
        ];
        match self.mcp {
            true => {
                lines.push(format!(
                    "Starting the local MCP socket in {} mode",
                    self.mcp_mode.label()
                ));
                lines.push(format!(
                    "MCP listening on {}: {}",
                    os.mcp_socket(),
                    self.mcp_mode.means()
                ));
            }
            false => lines.push("Local MCP stays off until you turn it on".into()),
        }
        lines.push("Installed. Try: woven open studio.example".into());
        lines
    }

    pub fn visible_cli_lines(&self) -> usize {
        match self.cli {
            CliInstallState::Ready => 0,
            CliInstallState::Installing { step } => step + 1,
            CliInstallState::Installed => self.cli_lines().len(),
        }
    }

    pub fn models(&self) -> Vec<Model> {
        self.connected
            .iter()
            .flat_map(|provider| provider.models().iter().copied())
            .collect()
    }

    pub fn summary(&self) -> Vec<(&'static str, String)> {
        let look = match self.appearance {
            Appearance::Auto => format!(
                "Auto ({}) · {}",
                if self.dark() { "Dark" } else { "Light" },
                surface_label(self.surface)
            ),
            other => format!("{} · {}", other.label(), surface_label(self.surface)),
        };
        vec![
            (
                "Sync",
                match self.sync {
                    Some(SyncChoice::Email) => "Encrypted email sync",
                    Some(SyncChoice::SelfHosted) => "Self-hosted sync",
                    Some(SyncChoice::NoAccount) | None => "No account",
                }
                .into(),
            ),
            (
                "Brought over",
                match self.import {
                    ImportPhase::Done => format!("From {}", self.browser.name()),
                    _ => "Fresh start".into(),
                },
            ),
            ("Look", look),
            (
                "Sidebar",
                format!("{} · {} pill", self.sidebar.label(), self.address.label()),
            ),
            (
                "Default model",
                self.model
                    .map_or_else(|| "None yet".into(), |model| model.label.into()),
            ),
            (
                "Passwords",
                format!(
                    "{} · {}",
                    self.vault.short(),
                    match self.agent_autofill {
                        true => "agents may ask",
                        false => "agents hand back",
                    }
                ),
            ),
            (
                "CLI",
                match self.cli {
                    CliInstallState::Installed => self.os().cli_path().into(),
                    _ => "Not installed".into(),
                },
            ),
        ]
    }
}

pub trait OnboardingHost {
    fn act(&self, action: &OnboardingAction, state: &OnboardingState, cx: &mut App);
}

fn said(words: impl Into<SharedString>) -> SharedString {
    let words = words.into();
    #[cfg(test)]
    crate::button::BUILT.with_borrow_mut(|built| built.push(words.to_string()));
    words
}

fn os_dark(window: &Window) -> bool {
    matches!(
        window.appearance(),
        WindowAppearance::Dark | WindowAppearance::VibrantDark
    )
}

type Listener = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

pub struct OnboardingView {
    host: Rc<dyn OnboardingHost>,
    state: OnboardingState,
    space_input: Entity<TextInput>,
    email_input: Entity<TextInput>,
    focus_handle: FocusHandle,
    frame: Option<Instant>,
    worn: Option<bool>,
    _appearance: Subscription,
}

impl OnboardingView {
    pub fn new(
        host: Rc<dyn OnboardingHost>,
        config: OnboardingConfig,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let state = OnboardingState::new(config, os_dark(window));
        let space_input = cx.new(|cx| {
            TextInput::new(DEFAULT_SPACE, cx).with_text(SharedString::from(state.space.clone()))
        });
        let email_input = cx.new(|cx| TextInput::new("you@example.com", cx));
        cx.observe(&space_input, |view, input, cx| {
            view.state.space = input.read(cx).text().to_string();
            cx.notify();
        })
        .detach();
        let appearance = cx.observe_window_appearance(window, |view, window, cx| {
            view.state.os_dark = os_dark(window);
            cx.notify();
        });
        Self {
            host,
            state,
            space_input,
            email_input,
            focus_handle: cx.focus_handle(),
            frame: None,
            worn: None,
            _appearance: appearance,
        }
    }

    pub fn state(&self) -> &OnboardingState {
        &self.state
    }

    pub fn update_state(
        &mut self,
        cx: &mut Context<Self>,
        update: impl FnOnce(&mut OnboardingState),
    ) {
        update(&mut self.state);
        cx.notify();
    }

    pub fn act(&mut self, action: OnboardingAction, cx: &mut Context<Self>) {
        self.state.act(&action);
        self.host.act(&action, &self.state, cx);
        cx.notify();
    }

    fn click(&self, action: OnboardingAction, cx: &mut Context<Self>) -> Listener {
        Box::new(cx.listener(move |view, _: &ClickEvent, _, cx| view.act(action.clone(), cx)))
    }

    fn continue_from(&mut self, cx: &mut Context<Self>) {
        if self.state.step == Step::Material {
            let name = self.state.space_name().to_string();
            self.act(OnboardingAction::NameSpace(name), cx);
        }
        let next = self.state.step.next();
        self.act(OnboardingAction::Step(next), cx);
    }

    fn tick(&mut self, window: &Window) {
        if !self.state.animating() {
            self.frame = None;
            return;
        }
        let now = Instant::now();
        if let Some(last) = self.frame.replace(now) {
            self.state.advance(now - last);
        }
        window.request_animation_frame();
    }

    fn wear(&mut self, cx: &mut Context<Self>) {
        let dark = self.state.dark();
        if self.worn == Some(dark) {
            return;
        }
        self.worn = Some(dark);
        let placeholder = rgba(self.state.palette().ink3);
        for input in [&self.space_input, &self.email_input] {
            input.update(cx, |input, cx| {
                input.wear(Colors::placeholder(placeholder));
                cx.notify();
            });
        }
    }

    fn segmented<T: Copy + PartialEq + 'static>(
        &self,
        p: &'static Palette,
        id: &'static str,
        options: &[(T, &'static str)],
        current: T,
        to: fn(T) -> OnboardingAction,
        cx: &mut Context<Self>,
    ) -> Div {
        div()
            .flex()
            .p(px(2.))
            .gap(px(2.))
            .rounded(px(10.))
            .bg(rgba(p.fill))
            .children(options.iter().enumerate().map(|(at, &(value, label))| {
                let picked = value == current;
                div()
                    .id((id, at))
                    .flex_1()
                    .h(px(CONTROL - 4.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(8.))
                    .text_size(px(text::CUE))
                    .text_color(rgba(if picked { p.ink } else { p.ink3 }))
                    .when(picked, |seg| {
                        seg.bg(rgba(p.raised))
                            .font_weight(FontWeight::MEDIUM)
                            .shadow(vec![line(p.hair)])
                    })
                    .when(!picked, |seg| seg.hover(|seg| seg.text_color(rgba(p.ink2))))
                    .child(said(label))
                    .on_click(self.click(to(value), cx))
            }))
    }

    fn toggle_row(
        &self,
        id: &'static str,
        title: &'static str,
        cue: &'static str,
        on: bool,
        action: OnboardingAction,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let p = self.state.palette();
        card(p)
            .id(id)
            .flex()
            .items_center()
            .gap(px(14.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(2.))
                    .child(div().font_weight(FontWeight::MEDIUM).child(said(title)))
                    .child(cue_text(p, cue)),
            )
            .child(switch(p, on))
            .on_click(self.click(action, cx))
    }

    fn choice(
        p: &'static Palette,
        id: (&'static str, usize),
        title: impl Into<SharedString>,
        cue: Option<SharedString>,
        picked: bool,
        end: Option<AnyElement>,
    ) -> Stateful<Div> {
        let title = title.into();
        let letter = title
            .chars()
            .find(|c| c.is_alphanumeric())
            .unwrap_or('w')
            .to_uppercase()
            .to_string();
        div()
            .id(id)
            .flex()
            .items_center()
            .gap(px(12.))
            .p(px(10.))
            .rounded(px(radius::CARD - 2.))
            .bg(rgba(if picked { p.raised } else { p.fill }))
            .when(picked, |row| row.shadow(vec![line(p.ink4)]))
            .when(!picked, |row| row.hover(|row| row.bg(rgba(p.fill2))))
            .child(
                div()
                    .flex_none()
                    .size(px(28.))
                    .rounded(px(8.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(rgba(p.fill2))
                    .text_size(px(text::LABEL))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(letter),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .child(div().font_weight(FontWeight::MEDIUM).child(said(title)))
                    .children(cue.map(|cue| cue_text(p, cue))),
            )
            .children(end)
    }

    fn rail(&mut self, p: &'static Palette, cx: &mut Context<Self>) -> Div {
        let step = self.state.step;
        let controls = match step {
            Step::Browser => self.browser_controls(p, cx),
            Step::Material => self.material_controls(p, cx),
            Step::Agents => self.agent_controls(p, cx),
            Step::Passwords => self.password_controls(p, cx),
            Step::Cli => self.cli_controls(p, cx),
            Step::Welcome | Step::Woven => div(),
        };
        div()
            .flex_none()
            .w(px(RAIL_WIDTH))
            .h_full()
            .p(px(RAIL_PAD))
            .flex()
            .flex_col()
            .gap(px(18.))
            .child(wordmark(p, &self.state.config.version))
            .child(progress(p, step))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(
                        div()
                            .text_size(px(TITLE))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(said(step.title())),
                    )
                    .child(
                        div()
                            .text_size(px(LEDE))
                            .text_color(rgba(p.ink2))
                            .child(said(step.lede())),
                    ),
            )
            .child(controls.flex().flex_col().gap(px(10.)))
            .child(div().flex_1())
            .child(self.footer(p, cx))
    }

    fn footer(&self, p: &'static Palette, cx: &mut Context<Self>) -> Div {
        let back = self.state.step.back();
        div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                pill(p, "woven-onboarding-back", "Back", Weight::Ghost)
                    .on_click(self.click(OnboardingAction::Step(back), cx)),
            )
            .child(
                pill(p, "woven-onboarding-continue", "Continue", Weight::Strong)
                    .on_click(cx.listener(|view, _: &ClickEvent, _, cx| view.continue_from(cx))),
            )
    }

    fn browser_controls(&self, p: &'static Palette, cx: &mut Context<Self>) -> Div {
        let state = &self.state;
        let browser = state.browser;
        let import_label = match state.import {
            ImportPhase::Idle => format!("Import from {}", browser.name()),
            ImportPhase::Importing { progress } => {
                format!("Importing… {}%", (progress * 100.).round() as u32)
            }
            ImportPhase::Done => format!("Imported from {}", browser.name()),
        };
        let import = pill(
            p,
            "woven-onboarding-import",
            import_label,
            match state.import {
                ImportPhase::Idle => Weight::Strong,
                _ => Weight::Quiet,
            },
        )
        .when(state.import == ImportPhase::Idle, |button| {
            button.on_click(self.click(OnboardingAction::Import(browser), cx))
        });
        div()
            .children(
                state
                    .os()
                    .browsers()
                    .iter()
                    .enumerate()
                    .map(|(at, &each)| {
                        Self::choice(
                            p,
                            ("woven-onboarding-browser", at),
                            each.name(),
                            Some(each.brings().into()),
                            each == browser,
                            None,
                        )
                        .on_click(self.click(OnboardingAction::ChooseBrowser(each), cx))
                    })
                    .collect::<Vec<_>>(),
            )
            .child(
                div()
                    .pt(px(6.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(import)
                    .child(
                        pill(p, "woven-onboarding-skip", "Not now", Weight::Ghost)
                            .on_click(self.click(OnboardingAction::SkipImport, cx)),
                    ),
            )
    }

    fn material_controls(&self, p: &'static Palette, cx: &mut Context<Self>) -> Div {
        let state = &self.state;
        div()
            .child(labelled(
                p,
                "Appearance",
                self.segmented(
                    p,
                    "woven-onboarding-appearance",
                    &Appearance::ALL.map(|it| (it, it.label())),
                    state.appearance,
                    OnboardingAction::Appearance,
                    cx,
                ),
            ))
            .child(labelled(
                p,
                "Surface",
                self.segmented(
                    p,
                    "woven-onboarding-surface",
                    &SURFACES.map(|it| (it, surface_label(it))),
                    state.surface,
                    OnboardingAction::Surface,
                    cx,
                ),
            ))
            .child(labelled(
                p,
                "Sidebar",
                self.segmented(
                    p,
                    "woven-onboarding-sidebar",
                    &SidebarMode::ALL.map(|it| (it, it.label())),
                    state.sidebar,
                    OnboardingAction::Sidebar,
                    cx,
                ),
            ))
            .child(labelled(
                p,
                "Address pill",
                self.segmented(
                    p,
                    "woven-onboarding-address",
                    &AddressPill::ALL.map(|it| (it, it.label())),
                    state.address,
                    OnboardingAction::AddressPill,
                    cx,
                ),
            ))
            .child(labelled(
                p,
                "First Space",
                input_box(p).child(self.space_input.clone()),
            ))
    }

    fn agent_controls(&self, p: &'static Palette, cx: &mut Context<Self>) -> Div {
        let state = &self.state;
        let rows: Vec<_> = Provider::ALL
            .iter()
            .enumerate()
            .map(|(at, &provider)| {
                let connected = state.connected.contains(&provider);
                let (end, action) = match connected {
                    true => ("Connected", OnboardingAction::Disconnect(provider)),
                    false => ("Sign in", OnboardingAction::Connect(provider)),
                };
                Self::choice(
                    p,
                    ("woven-onboarding-provider", at),
                    provider.label(),
                    Some("Sandboxed sign-in".into()),
                    connected,
                    Some(tag(p, end, connected).into_any_element()),
                )
                .on_click(self.click(action, cx))
            })
            .collect();
        let models = state.models();
        let picker = match models.is_empty() {
            true => cue_text(p, "Connect a provider to choose a default model").into_any_element(),
            false => div()
                .flex()
                .flex_wrap()
                .gap(px(6.))
                .children(models.iter().enumerate().map(|(at, &model)| {
                    let picked = state.model == Some(model);
                    div()
                        .id(("woven-onboarding-model", at))
                        .h(px(CONTROL - 4.))
                        .px(px(10.))
                        .flex()
                        .items_center()
                        .rounded(px(13.))
                        .text_size(px(text::CUE))
                        .bg(rgba(if picked { p.button } else { p.fill }))
                        .text_color(rgba(if picked { p.button_ink } else { p.ink2 }))
                        .child(said(model.label))
                        .on_click(self.click(OnboardingAction::DefaultModel(model), cx))
                }))
                .into_any_element(),
        };
        div()
            .children(rows)
            .child(
                div()
                    .id("woven-onboarding-add-provider")
                    .px(px(10.))
                    .h(px(CONTROL))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .rounded(px(10.))
                    .text_color(rgba(p.ink2))
                    .hover(|row| row.bg(rgba(p.fill)))
                    .child(icon(Icon::Plus, 14., p.ink3))
                    .child(said("Add another provider…"))
                    .on_click(self.click(OnboardingAction::AddProvider, cx)),
            )
            .child(labelled(p, "Default model", picker))
            .child(self.toggle_row(
                "woven-onboarding-private-agents",
                "Agents in private windows",
                "Off by default. Private windows stay yours alone.",
                state.private_agents,
                OnboardingAction::PrivateAgents(!state.private_agents),
                cx,
            ))
    }

    fn password_controls(&self, p: &'static Palette, cx: &mut Context<Self>) -> Div {
        let state = &self.state;
        let os = state.os();
        div()
            .children(
                os.vaults()
                    .iter()
                    .enumerate()
                    .map(|(at, &vault)| {
                        Self::choice(
                            p,
                            ("woven-onboarding-vault", at),
                            vault.name(os),
                            None,
                            vault == state.vault,
                            None,
                        )
                        .on_click(self.click(OnboardingAction::Vault(vault), cx))
                    })
                    .collect::<Vec<_>>(),
            )
            .child(self.toggle_row(
                "woven-onboarding-autofill",
                "Let agents request password autofill",
                "You approve each fill. Agents never read the password.",
                state.agent_autofill,
                OnboardingAction::AgentAutofill(!state.agent_autofill),
                cx,
            ))
    }

    fn cli_controls(&self, p: &'static Palette, cx: &mut Context<Self>) -> Div {
        let state = &self.state;
        let (label, weight) = match state.cli {
            CliInstallState::Ready => ("Install", Weight::Strong),
            CliInstallState::Installing { .. } => ("Installing…", Weight::Quiet),
            CliInstallState::Installed => ("Installed", Weight::Quiet),
        };
        let install = pill(p, "woven-onboarding-install", label, weight)
            .when(state.cli == CliInstallState::Ready, |button| {
                button.on_click(self.click(state.install_action(), cx))
            });
        div()
            .child(
                card(p)
                    .flex()
                    .items_center()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(said("woven command")),
                            )
                            .child(cue_text(p, state.os().cli_path()).truncate()),
                    )
                    .child(install),
            )
            .child(self.toggle_row(
                "woven-onboarding-mcp",
                "Local MCP server",
                "Your own claude or codex CLI drives woven over a local socket.",
                state.mcp,
                OnboardingAction::Mcp(!state.mcp),
                cx,
            ))
            .when(state.mcp, |controls| {
                controls.child(labelled(
                    p,
                    "Agent mode",
                    self.segmented(
                        p,
                        "woven-onboarding-mcp-mode",
                        &McpMode::ALL.map(|it| (it, it.label())),
                        state.mcp_mode,
                        OnboardingAction::McpMode,
                        cx,
                    ),
                ))
            })
    }

    fn welcome(&self, p: &'static Palette, cx: &mut Context<Self>) -> Div {
        let theme = self.state.theme();
        let equal = |button: Stateful<Div>| button.flex_1().justify_center();
        div()
            .size_full()
            .relative()
            .overflow_hidden()
            .child(
                div()
                    .absolute()
                    .right(px(-140.))
                    .top(px(-90.))
                    .child(trefoil(p.hair, 720.)),
            )
            .child(
                div()
                    .absolute()
                    .right(px(-60.))
                    .bottom(px(-150.))
                    .w(px(640.))
                    .h(px(480.))
                    .rounded(px(STAGE_RADIUS))
                    .bg(rgba(p.stage))
                    .shadow(vec![line(p.hair)])
                    .p(px(18.))
                    .flex()
                    .gap(px(18.))
                    .child(sheet(&self.state, theme, 440., true))
                    .child(editorial(theme, false)),
            )
            .child(
                div()
                    .absolute()
                    .left(px(80.))
                    .top_0()
                    .bottom_0()
                    .w(px(440.))
                    .flex()
                    .flex_col()
                    .justify_center()
                    .gap(px(18.))
                    .child(wordmark(p, &self.state.config.version))
                    .child(
                        div()
                            .text_size(px(HERO))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(said(Step::Welcome.title())),
                    )
                    .child(
                        div()
                            .text_size(px(LEDE))
                            .text_color(rgba(p.ink2))
                            .child(said(Step::Welcome.lede())),
                    )
                    .child(
                        card(p)
                            .flex()
                            .flex_col()
                            .gap(px(10.))
                            .child(labelled(
                                p,
                                "Email for encrypted sync",
                                input_box(p).child(self.email_input.clone()),
                            ))
                            .child(
                                div()
                                    .flex()
                                    .gap(px(8.))
                                    .child(equal(
                                        pill(
                                            p,
                                            "woven-onboarding-email",
                                            "Sync with email",
                                            Weight::Strong,
                                        )
                                        .on_click(
                                            cx.listener(|view, _: &ClickEvent, _, cx| {
                                                let email = view
                                                    .email_input
                                                    .read(cx)
                                                    .text()
                                                    .trim()
                                                    .to_string();
                                                view.act(
                                                    OnboardingAction::SyncWithEmail(email),
                                                    cx,
                                                );
                                            }),
                                        ),
                                    ))
                                    .child(equal(
                                        pill(
                                            p,
                                            "woven-onboarding-no-account",
                                            "Start without an account",
                                            Weight::Quiet,
                                        )
                                        .on_click(
                                            self.click(OnboardingAction::StartWithoutAccount, cx),
                                        ),
                                    )),
                            )
                            .child(
                                pill(
                                    p,
                                    "woven-onboarding-self-hosted",
                                    "Self-hosted sync",
                                    Weight::Ghost,
                                )
                                .on_click(self.click(OnboardingAction::SelfHostedSync, cx)),
                            ),
                    ),
            )
    }

    fn finale(&self, p: &'static Palette, cx: &mut Context<Self>) -> Div {
        let state = &self.state;
        let space = state.space_name().to_string();
        let make_default = match state.made_default {
            true => pill(
                p,
                "woven-onboarding-default",
                "woven is your default",
                Weight::Quiet,
            ),
            false => pill(p, "woven-onboarding-default", "Make default", Weight::Quiet)
                .on_click(self.click(OnboardingAction::MakeDefault, cx)),
        };
        div()
            .size_full()
            .relative()
            .overflow_hidden()
            .child(
                div()
                    .absolute()
                    .left(px(-220.))
                    .bottom(px(-260.))
                    .child(trefoil(p.hair, 640.)),
            )
            .child(
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(24.))
                    .p(px(48.))
                    .child(wordmark(p, &state.config.version))
                    .child(
                        div()
                            .text_size(px(HERO))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(said(Step::Woven.title())),
                    )
                    .child(
                        div()
                            .text_size(px(LEDE))
                            .text_color(rgba(p.ink2))
                            .child(said(Step::Woven.lede())),
                    )
                    .child(div().flex().gap(px(12.)).children(
                        state.os().gestures().into_iter().map(|(chord, what)| {
                            card(p)
                                .w(px(196.))
                                .flex()
                                .flex_col()
                                .gap(px(6.))
                                .child(
                                    div()
                                        .text_size(px(20.))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .child(said(chord)),
                                )
                                .child(cue_text(p, what))
                        }),
                    ))
                    .child(
                        div()
                            .flex()
                            .gap(px(12.))
                            .items_start()
                            .child(card(p).w(px(420.)).flex().flex_col().gap(px(6.)).children(
                                state.summary().into_iter().map(|(what, value)| {
                                    div()
                                        .flex()
                                        .justify_between()
                                        .gap(px(12.))
                                        .child(cue_text(p, what))
                                        .child(div().truncate().child(said(value)))
                                }),
                            ))
                            .child(
                                self.toggle_row(
                                    "woven-onboarding-telemetry",
                                    "Help improve woven",
                                    "Crash reports go to Sentry in the EU, plus one anonymous count a day. Off unless you turn it on.",
                                    state.telemetry,
                                    OnboardingAction::Telemetry(!state.telemetry),
                                    cx,
                                )
                                .w(px(360.)),
                            ),
                    )
                    .child(
                        div().flex().gap(px(10.)).child(make_default).child(
                            pill(
                                p,
                                "woven-onboarding-enter",
                                format!("Enter {space} →"),
                                Weight::Strong,
                            )
                            .on_click(self.click(OnboardingAction::Finish { space }, cx)),
                        ),
                    ),
            )
    }

    fn preview(&self) -> AnyElement {
        let state = &self.state;
        let theme = state.theme();
        match state.step {
            Step::Browser => sheet(state, theme, 560., false).into_any_element(),
            Step::Material => material_preview(state, theme).into_any_element(),
            Step::Agents => field_preview(state, theme).into_any_element(),
            Step::Passwords => vault_preview(state, theme).into_any_element(),
            Step::Cli => terminal_preview(state, theme).into_any_element(),
            Step::Welcome | Step::Woven => div().into_any_element(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Weight {
    Ghost,
    Quiet,
    Strong,
}

fn pill(
    p: &'static Palette,
    id: &'static str,
    label: impl Into<SharedString>,
    weight: Weight,
) -> Stateful<Div> {
    let height = match weight {
        Weight::Strong => size::STRONG_BUTTON,
        Weight::Ghost | Weight::Quiet => size::BUTTON,
    };
    let button = div()
        .id(id)
        .flex_none()
        .h(px(height))
        .px(px(space::STRONG_PAD))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(height / 2.))
        .text_size(px(text::LABEL))
        .whitespace_nowrap()
        .child(said(label));
    match weight {
        Weight::Ghost => button
            .px(px(space::BUTTON_PAD))
            .text_color(rgba(p.ink2))
            .hover(|button| button.bg(rgba(p.fill))),
        Weight::Quiet => button
            .bg(rgba(p.fill2))
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgba(p.ink))
            .hover(|button| button.bg(rgba(p.ink4))),
        Weight::Strong => button
            .bg(rgba(p.button))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(rgba(p.button_ink)),
    }
}

fn card(p: &Palette) -> Div {
    div()
        .p(px(space::CARD_PAD + 2.))
        .rounded(px(radius::CARD))
        .bg(rgba(p.raised))
        .shadow(vec![line(p.hair)])
}

fn cue_text(p: &Palette, words: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(text::CUE))
        .text_color(rgba(p.ink3))
        .child(said(words))
}

fn labelled(p: &Palette, label: &'static str, control: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(cue_text(p, label))
        .child(control)
}

fn input_box(p: &Palette) -> Div {
    div()
        .h(px(CONTROL + 4.))
        .px(px(12.))
        .flex()
        .items_center()
        .rounded(px(10.))
        .bg(rgba(p.raised))
        .shadow(vec![line(p.ink4)])
        .text_size(px(text::LABEL))
        .text_color(rgba(p.ink))
}

fn tag(p: &Palette, words: &'static str, on: bool) -> Div {
    div()
        .flex_none()
        .h(px(22.))
        .px(px(9.))
        .flex()
        .items_center()
        .rounded(px(11.))
        .text_size(px(text::CUE))
        .bg(rgba(if on { p.fill2 } else { p.button }))
        .text_color(rgba(if on { p.ink2 } else { p.button_ink }))
        .child(said(words))
}

fn switch(p: &Palette, on: bool) -> Div {
    let knob = SWITCH_HEIGHT - 4.;
    div()
        .flex_none()
        .relative()
        .w(px(SWITCH_WIDTH))
        .h(px(SWITCH_HEIGHT))
        .rounded(px(SWITCH_HEIGHT / 2.))
        .bg(rgba(if on { p.ink } else { p.fill2 }))
        .child(
            div()
                .absolute()
                .top(px(2.))
                .left(px(if on { SWITCH_WIDTH - knob - 2. } else { 2. }))
                .size(px(knob))
                .rounded_full()
                .bg(rgba(if on { p.canvas } else { p.raised }))
                .shadow(vec![line(p.hair)]),
        )
}

fn wordmark(p: &Palette, version: &SharedString) -> Div {
    div()
        .flex()
        .items_baseline()
        .gap(px(8.))
        .child(
            div()
                .text_size(px(text::SPACE + 2.))
                .font_weight(FontWeight::BOLD)
                .child(said("woven")),
        )
        .child(cue_text(p, version.clone()))
}

fn progress(p: &Palette, step: Step) -> Div {
    let at = step.index();
    div()
        .flex()
        .items_center()
        .gap(px(4.))
        .children(Step::ALL.iter().map(|each| {
            div()
                .w(px(if each.index() == at { 22. } else { 12. }))
                .h(px(3.))
                .rounded(px(1.5))
                .bg(rgba(if each.index() <= at { p.ink } else { p.ink4 }))
        }))
        .child(cue_text(p, format!("{} of {}", at + 1, Step::ALL.len())).ml(px(8.)))
}

fn trefoil(color: u32, side: f32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let centre = bounds.center();
            let scale = f32::from(bounds.size.width.min(bounds.size.height)) / 7.;
            let mut builder = PathBuilder::stroke(px(1.5));
            for at in 0..=480 {
                let t = at as f32 / 480. * TAU;
                let x = t.sin() + 2. * (2. * t).sin();
                let y = t.cos() - 2. * (2. * t).cos();
                let to = point(centre.x + px(x * scale), centre.y + px(y * scale));
                match at {
                    0 => builder.move_to(to),
                    _ => builder.line_to(to),
                }
            }
            if let Ok(path) = builder.build() {
                window.paint_path(path, rgba(color));
            }
        },
    )
    .flex_none()
    .size(px(side))
}

fn surface_fill(theme: &Theme, surface: SurfaceStyle) -> Background {
    match surface {
        SurfaceStyle::Glass => linear_gradient(
            155.,
            linear_color_stop(rgba(theme.glass_top), 0.),
            linear_color_stop(rgba(theme.glass_bottom), 1.),
        ),
        SurfaceStyle::Solid => rgba(theme.glass_solid).into(),
    }
}

fn arrive(element: Div, t: f32) -> Div {
    element
        .relative()
        .top(px((1. - spring(t)) * 10.))
        .opacity(t.clamp(0., 1.))
}

fn monogram(theme: &Theme, word: &str) -> Div {
    let letter: String = word.chars().take(1).collect();
    div()
        .flex_none()
        .size(px(size::ICON))
        .rounded(px(radius::ICON))
        .flex()
        .items_center()
        .justify_center()
        .bg(rgba(theme.fill2))
        .text_size(px(text::MONOGRAM))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgba(theme.ink2))
        .child(letter)
}

fn sheet(state: &OnboardingState, theme: &'static Theme, height: f32, full: bool) -> Div {
    let phase = match full {
        true => ImportPhase::Done,
        false => state.import,
    };
    let reveal = |at: usize| phase.reveal(at, SEED_COUNT);
    let idle = phase == ImportPhase::Idle;
    let header = div()
        .h(px(size::SPACE_HEADER))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(8.))
        .child(
            div()
                .text_size(px(text::SPACE))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgba(theme.ink))
                .child(said(state.space_name().to_string())),
        )
        .children(SEED_SPACES.iter().enumerate().map(|(at, name)| {
            arrive(
                div()
                    .text_size(px(text::CUE))
                    .text_color(rgba(theme.ink3))
                    .child(said(*name)),
                reveal(at),
            )
        }));
    let favorites = div().flex().flex_wrap().gap(px(space::GRID_GAP)).children(
        SEED_FAVORITES.iter().enumerate().map(|(at, name)| {
            let slot = div()
                .w(px(TILE_WIDTH))
                .h(px(size::CELL))
                .rounded(px(radius::CELL))
                .bg(rgba(theme.well))
                .shadow(vec![line(theme.well_line)]);
            match idle {
                true => slot,
                false => arrive(
                    slot.px(px(space::CELL_PAD))
                        .flex()
                        .items_center()
                        .gap(px(space::CELL_GAP))
                        .text_size(px(text::LABEL))
                        .text_color(rgba(theme.ink))
                        .child(monogram(theme, name))
                        .child(div().truncate().child(said(*name))),
                    reveal(SEED_SPACES.len() + at),
                ),
            }
        }),
    );
    let first_tab = SEED_SPACES.len() + SEED_FAVORITES.len();
    let tabs = match idle {
        true => div()
            .flex()
            .flex_col()
            .gap(px(space::LIST_GAP + 6.))
            .pt(px(6.))
            .children((0..3).map(|at| {
                div()
                    .h(px(10.))
                    .w(px(LIST_WIDTH * (0.8 - at as f32 * 0.15)))
                    .rounded(px(5.))
                    .bg(rgba(theme.fill))
            }))
            .child(
                div()
                    .pt(px(10.))
                    .text_size(px(text::CUE))
                    .text_color(rgba(theme.ink3))
                    .child(said("Your Spaces and tabs arrive here")),
            ),
        false => div().flex().flex_col().gap(px(space::LIST_GAP)).children(
            SEED_TABS.iter().enumerate().map(|(at, title)| {
                let cell = div()
                    .w(px(LIST_WIDTH))
                    .h(px(size::CELL))
                    .px(px(space::CELL_PAD))
                    .flex()
                    .items_center()
                    .gap(px(space::CELL_GAP))
                    .rounded(px(radius::CELL))
                    .text_size(px(text::LABEL))
                    .text_color(rgba(theme.ink))
                    .when(at == 0, |cell| {
                        cell.bg(rgba(theme.lift))
                            .shadow(vec![line(theme.lift_line)])
                    })
                    .child(monogram(theme, title))
                    .child(div().truncate().child(said(*title)));
                arrive(cell, reveal(first_tab + at))
            }),
        ),
    };
    div()
        .flex_none()
        .w(px(size::SHEET))
        .h(px(height))
        .p(px(space::SHEET_PAD))
        .flex()
        .flex_col()
        .gap(px(space::SHEET_PAD))
        .rounded(px(radius::SHEET))
        .bg(surface_fill(theme, state.surface))
        .shadow(glass::shadows(theme))
        .overflow_hidden()
        .child(header)
        .child(favorites)
        .child(div().h(px(1.)).bg(rgba(theme.hair)))
        .child(tabs)
}

fn page_colors(theme: &Theme) -> (u32, u32) {
    match glass::dark(theme) {
        true => (0x1A1B1EFF, 0xEDEDF0FF),
        false => (0xFFFFFFFF, 0x1D1D1FFF),
    }
}

fn editorial(theme: &'static Theme, room: bool) -> Div {
    let (page, ink) = page_colors(theme);
    div()
        .flex_1()
        .h_full()
        .rounded(px(radius::FRAME))
        .bg(rgba(page))
        .text_color(rgba(ink))
        .overflow_hidden()
        .p(px(28.))
        .when(room, |page| page.pt(px(64.)))
        .flex()
        .flex_col()
        .gap(px(12.))
        .child(
            div()
                .text_size(px(10.))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgba(theme.ink3))
                .child(said("JOURNAL · ARCHITECTURE")),
        )
        .child(
            div()
                .text_size(px(26.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(said("The quiet return of the reading room")),
        )
        .child(
            div()
                .h(px(150.))
                .rounded(px(12.))
                .bg(linear_gradient(
                    120.,
                    linear_color_stop(rgba(0xC98A4EFF), 0.),
                    linear_color_stop(rgba(0x4F6B7AFF), 1.),
                )),
        )
        .child(
            div()
                .text_size(px(13.))
                .text_color(rgba(theme.ink2))
                .child(said(
                    "Libraries are being rebuilt around light, long tables and silence. A new generation of architects treats attention as the brief, and the results are some of the calmest rooms built this decade.",
                )),
        )
}

fn material_preview(state: &OnboardingState, theme: &'static Theme) -> Div {
    let (page, _) = page_colors(theme);
    let pinned = state.sidebar == SidebarMode::Pinned;
    let sheet = sheet(state, theme, 480., true);
    let sheet = match pinned {
        true => sheet.absolute().left_0().top_0().rounded(px(0.)),
        false => sheet
            .absolute()
            .left(px(space::SHEET_INSET))
            .top(px(space::SHEET_INSET)),
    };
    let pill_body = match state.address {
        AddressPill::Smart => div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(icon(Icon::Lock, 12., theme.ink3))
            .child(
                div()
                    .text_color(rgba(theme.ink))
                    .font_weight(FontWeight::MEDIUM)
                    .child(said("studio.example")),
            )
            .child(
                div()
                    .text_color(rgba(theme.ink3))
                    .child(said("Reading room")),
            ),
        AddressPill::Minimal => div()
            .text_color(rgba(theme.ink3))
            .child(said("studio.example")),
    };
    let pill_width = match state.address {
        AddressPill::Smart => 280.,
        AddressPill::Minimal => 160.,
    };
    let content_left = match pinned {
        true => size::SHEET,
        false => 0.,
    };
    div()
        .relative()
        .w(px(760.))
        .h(px(480.))
        .rounded(px(radius::FRAME + 4.))
        .overflow_hidden()
        .bg(rgba(page))
        .shadow(vec![line(theme.hair)])
        .child(
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .right_0()
                .left(px(content_left))
                .flex()
                .child(editorial(theme, true).rounded(px(0.)).pl(px(match pinned {
                    true => 32.,
                    false => size::SHEET + 40.,
                }))),
        )
        .child(sheet)
        .child(
            div()
                .absolute()
                .top(px(space::TOP))
                .left(px(content_left + (760. - content_left - pill_width) / 2.))
                .w(px(pill_width))
                .h(px(size::PILL))
                .rounded(px(radius::PILL))
                .bg(surface_fill(theme, state.surface))
                .shadow(glass::shadows(theme))
                .flex()
                .items_center()
                .justify_center()
                .text_size(px(text::CUE))
                .child(pill_body),
        )
        .when(!pinned, |frame| {
            frame.child(
                div()
                    .absolute()
                    .left(px(size::SHEET + 2. * space::SHEET_INSET))
                    .bottom(px(14.))
                    .h(px(22.))
                    .px(px(9.))
                    .flex()
                    .items_center()
                    .rounded(px(11.))
                    .bg(rgba(theme.fill2))
                    .text_size(px(text::CUE))
                    .text_color(rgba(theme.ink2))
                    .child(said("Slides away until you reach the edge")),
            )
        })
}

fn keycap(theme: &Theme, words: impl Into<SharedString>) -> Div {
    div()
        .flex_none()
        .h(px(size::KEYCAP))
        .px(px(6.))
        .flex()
        .items_center()
        .rounded(px(radius::KEYCAP))
        .bg(rgba(theme.fill2))
        .text_size(px(text::CUE - 1.))
        .text_color(rgba(theme.ink2))
        .child(said(words))
}

fn field_preview(state: &OnboardingState, theme: &'static Theme) -> Div {
    let os = state.os();
    let models = state.models();
    let model_label = state.model.map_or("No model", |model| model.label);
    let field = div()
        .w(px(size::FIELD_WIDTH))
        .h(px(size::FIELD))
        .px(px(space::FIELD_PAD))
        .flex()
        .items_center()
        .gap(px(10.))
        .rounded(px(radius::FIELD))
        .bg(surface_fill(theme, state.surface))
        .shadow(glass::shadows(theme))
        .child(
            div()
                .flex_none()
                .h(px(26.))
                .px(px(9.))
                .flex()
                .items_center()
                .gap(px(5.))
                .rounded(px(13.))
                .bg(rgba(theme.fill2))
                .text_size(px(text::CUE))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgba(theme.ink))
                .child(icon(Icon::Ask, 13., theme.ink))
                .child(said("Ask")),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(text::FIELD))
                .text_color(rgba(theme.ink3))
                .child(said(match models.is_empty() {
                    true => "Connect a provider to ask",
                    false => "Ask about this page, or anything",
                })),
        )
        .child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(4.))
                .text_size(px(text::CUE))
                .text_color(rgba(theme.ink2))
                .child(said(model_label))
                .child(icon(Icon::ChevronDown, 11., theme.ink3)),
        )
        .child(keycap(theme, os.chord("T")));
    let menu = div()
        .w(px(300.))
        .p(px(6.))
        .rounded(px(radius::CARD))
        .bg(rgba(theme.glass_solid))
        .shadow(glass::shadows(theme))
        .flex()
        .flex_col()
        .gap(px(2.))
        .text_size(px(text::LABEL))
        .text_color(rgba(theme.ink))
        .children(state.connected.iter().map(|provider| {
            div()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(
                    div()
                        .px(px(10.))
                        .pt(px(6.))
                        .pb(px(2.))
                        .text_size(px(text::CUE))
                        .text_color(rgba(theme.ink3))
                        .child(said(provider.label())),
                )
                .children(provider.models().iter().map(|model| {
                    let picked = state.model == Some(*model);
                    div()
                        .h(px(size::CELL - 4.))
                        .px(px(10.))
                        .flex()
                        .items_center()
                        .justify_between()
                        .rounded(px(radius::CELL - 2.))
                        .when(picked, |row| {
                            row.bg(rgba(theme.lift)).shadow(vec![line(theme.lift_line)])
                        })
                        .child(said(model.label))
                        .when(picked, |row| {
                            row.child(
                                div()
                                    .text_size(px(text::CUE))
                                    .text_color(rgba(theme.ink3))
                                    .child(said("Default")),
                            )
                        })
                }))
        }))
        .when(models.is_empty(), |menu| {
            menu.child(
                div()
                    .p(px(10.))
                    .text_color(rgba(theme.ink3))
                    .child(said("No providers yet")),
            )
        });
    div()
        .flex()
        .flex_col()
        .items_end()
        .gap(px(10.))
        .child(field)
        .child(menu)
        .child(
            div()
                .w(px(size::FIELD_WIDTH))
                .text_size(px(text::CUE))
                .text_color(rgba(theme.ink3))
                .child(said(match state.private_agents {
                    true => "Private windows · agents allowed",
                    false => "Private windows · agents off",
                })),
        )
}

fn vault_preview(state: &OnboardingState, theme: &'static Theme) -> Div {
    let os = state.os();
    let (page, ink) = page_colors(theme);
    let blank = |label: &'static str, value: &'static str| {
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .child(
                div()
                    .text_size(px(text::CUE))
                    .text_color(rgba(theme.ink3))
                    .child(said(label)),
            )
            .child(
                div()
                    .h(px(36.))
                    .px(px(12.))
                    .flex()
                    .items_center()
                    .rounded(px(8.))
                    .shadow(vec![line(theme.hair)])
                    .text_color(rgba(theme.ink3))
                    .child(said(value)),
            )
    };
    let form = div()
        .w(px(520.))
        .p(px(24.))
        .rounded(px(radius::FRAME + 4.))
        .bg(rgba(page))
        .text_color(rgba(ink))
        .shadow(vec![line(theme.hair)])
        .flex()
        .flex_col()
        .gap(px(12.))
        .child(
            div()
                .text_size(px(18.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(said("Sign in to studio.example")),
        )
        .child(blank("Email", "mara@studio.example"))
        .child(blank("Password", "••••••••••"));
    let response = match state.agent_autofill {
        true => div()
            .w(px(520.))
            .p(px(14.))
            .rounded(px(radius::SHEET))
            .bg(surface_fill(theme, state.surface))
            .shadow(glass::shadows(theme))
            .flex()
            .flex_col()
            .gap(px(10.))
            .text_color(rgba(theme.ink))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(icon(Icon::Lock, 14., theme.ink2))
                    .child(
                        div()
                            .flex_1()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(said(format!("Fill from {}", state.vault.short()))),
                    )
                    .child(
                        div()
                            .h(px(size::BADGE))
                            .px(px(6.))
                            .flex()
                            .items_center()
                            .rounded(px(radius::KEYCAP))
                            .bg(rgba(theme.fill2))
                            .text_size(px(text::BADGE + 1.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(rgba(theme.ink2))
                            .child(said(state.vault.name(os))),
                    ),
            )
            .child(
                div()
                    .h(px(size::CELL))
                    .px(px(space::CELL_PAD))
                    .flex()
                    .items_center()
                    .gap(px(space::CELL_GAP))
                    .rounded(px(radius::CELL))
                    .bg(rgba(theme.lift))
                    .shadow(vec![line(theme.lift_line)])
                    .child(monogram(theme, "Mara"))
                    .child(div().flex_1().child(said("mara@studio.example")))
                    .child(
                        div()
                            .text_size(px(text::CUE))
                            .text_color(rgba(theme.ink3))
                            .child(said("Studio account")),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(px(text::CUE))
                    .text_color(rgba(theme.ink3))
                    .child(said(format!(
                        "Agent asked to sign in · approve with {}",
                        state.vault.unlock(os)
                    )))
                    .child(said("Sealed: the agent never sees it")),
            ),
        false => div()
            .w(px(520.))
            .h(px(size::NEED))
            .pl(px(space::NEED_LEFT))
            .pr(px(space::NEED_RIGHT))
            .flex()
            .items_center()
            .gap(px(space::NEED_GAP))
            .rounded(px(radius::NEED))
            .bg(rgba(theme.signal_glow))
            .shadow(vec![line(theme.signal)])
            .child(
                div()
                    .flex_none()
                    .size(px(size::NEED_DOT))
                    .rounded_full()
                    .bg(rgba(theme.signal)),
            )
            .child(
                div()
                    .flex_1()
                    .text_size(px(text::NEED_TITLE))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgba(theme.ink))
                    .child(said("Agent paused · Sign in yourself, then hand back ↩")),
            )
            .child(
                div()
                    .flex_none()
                    .h(px(size::STRONG_BUTTON))
                    .px(px(space::STRONG_PAD))
                    .flex()
                    .items_center()
                    .rounded(px(size::STRONG_BUTTON / 2.))
                    .bg(rgba(theme.button))
                    .text_color(rgba(theme.button_ink))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(said("Hand back")),
            ),
    };
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(14.))
        .child(form)
        .child(response)
}

fn terminal_preview(state: &OnboardingState, theme: &'static Theme) -> Div {
    let lines = state.cli_lines();
    let shown = state.visible_cli_lines().min(lines.len());
    let prompt = match state.os() {
        HostOs::Windows => "PS> woven install",
        HostOs::MacOs | HostOs::Linux => "$ woven install",
    };
    div()
        .w(px(620.))
        .h(px(380.))
        .rounded(px(radius::FRAME + 4.))
        .bg(rgba(theme.glass_solid))
        .shadow(glass::shadows(theme))
        .overflow_hidden()
        .flex()
        .flex_col()
        .child(
            div()
                .h(px(34.))
                .px(px(14.))
                .flex()
                .items_center()
                .gap(px(6.))
                .border_b_1()
                .border_color(rgba(theme.hair))
                .children((0..3).map(|_| div().size(px(9.)).rounded_full().bg(rgba(theme.fill2))))
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .justify_center()
                        .text_size(px(text::CUE))
                        .text_color(rgba(theme.ink3))
                        .child(said("Terminal")),
                ),
        )
        .child(
            div()
                .flex_1()
                .p(px(16.))
                .flex()
                .flex_col()
                .gap(px(6.))
                .text_size(px(text::LABEL))
                .text_color(rgba(theme.ink2))
                .child(div().text_color(rgba(theme.ink)).child(said(prompt)))
                .children(lines.into_iter().take(shown).enumerate().map(|(at, line)| {
                    div()
                        .flex()
                        .gap(px(8.))
                        .child(div().text_color(rgba(theme.ink4)).child(said(match at {
                            0 => "→",
                            _ => "·",
                        })))
                        .child(said(line))
                }))
                .child(match state.cli {
                    CliInstallState::Ready => div()
                        .text_color(rgba(theme.ink3))
                        .child(said("Press Install to begin")),
                    CliInstallState::Installing { .. } => {
                        div().w(px(8.)).h(px(15.)).bg(rgba(theme.ink2))
                    }
                    CliInstallState::Installed => div()
                        .text_color(rgba(theme.ink))
                        .child(said(state.os().cli_path())),
                }),
        )
}

impl Focusable for OnboardingView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for OnboardingView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.state.os_dark = os_dark(window);
        self.tick(window);
        self.wear(cx);
        let p = self.state.palette();
        let body = match self.state.step {
            Step::Welcome => self.welcome(p, cx),
            Step::Woven => self.finale(p, cx),
            _ => div().size_full().flex().child(self.rail(p, cx)).child(
                div().flex_1().h_full().p(px(STAGE_INSET)).child(
                    div()
                        .size_full()
                        .rounded(px(STAGE_RADIUS))
                        .bg(rgba(p.stage))
                        .overflow_hidden()
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(self.preview()),
                ),
            ),
        };
        div()
            .id("woven-onboarding")
            .track_focus(&self.focus_handle)
            .size_full()
            .bg(rgba(p.canvas))
            .text_color(rgba(p.ink))
            .text_size(px(text::LABEL))
            .child(body)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{TestAppContext, VisualTestContext};

    use super::*;

    const SOURCE: &str = include_str!("onboarding.rs");

    fn config(os: HostOs) -> OnboardingConfig {
        OnboardingConfig {
            os,
            version: "0.4.1".into(),
        }
    }

    fn state(os: HostOs) -> OnboardingState {
        OnboardingState::new(config(os), false)
    }

    fn run(state: &mut OnboardingState, total: Duration) {
        let frame = Duration::from_millis(16);
        let mut spent = Duration::ZERO;
        while spent < total {
            state.advance(frame);
            spent += frame;
        }
    }

    #[test]
    fn each_os_offers_its_own_browsers() {
        let names = |os: HostOs| -> Vec<&str> { os.browsers().iter().map(|b| b.name()).collect() };
        assert_eq!(names(HostOs::MacOs), ["Arc", "Chrome", "Safari"]);
        assert_eq!(names(HostOs::Windows), ["Chrome", "Edge", "Firefox", "Arc"]);
        assert_eq!(names(HostOs::Linux), ["Chrome", "Firefox", "Brave"]);
        for os in HostOs::ALL {
            assert_eq!(state(os).browser, os.browsers()[0]);
            assert!(os != HostOs::MacOs || !os.browsers().contains(&Browser::Edge));
            assert!(os == HostOs::MacOs || !os.browsers().contains(&Browser::Safari));
        }
    }

    #[test]
    fn each_os_offers_its_own_vaults_and_unlock() {
        let names =
            |os: HostOs| -> Vec<String> { os.vaults().iter().map(|v| v.name(os)).collect() };
        assert_eq!(
            names(HostOs::MacOs),
            ["1Password (Touch ID)", "Bitwarden", "iCloud Passwords"]
        );
        assert_eq!(
            names(HostOs::Windows),
            ["1Password (Windows Hello)", "Bitwarden", "KeePassXC"]
        );
        assert_eq!(
            names(HostOs::Linux),
            ["1Password", "Bitwarden", "KeePassXC"]
        );
        assert_eq!(Vault::OnePassword.unlock(HostOs::MacOs), "Touch ID");
        assert_eq!(Vault::OnePassword.unlock(HostOs::Windows), "Windows Hello");
    }

    #[test]
    fn shortcuts_use_command_on_the_mac_and_ctrl_elsewhere() {
        assert_eq!(HostOs::MacOs.chord("T"), "⌘T");
        assert_eq!(HostOs::Windows.chord("T"), "Ctrl+T");
        assert_eq!(HostOs::Linux.chord("F"), "Ctrl+F");
        for os in HostOs::ALL {
            let gestures = os.gestures();
            assert_eq!(gestures.len(), 4);
            for (chord, _) in gestures {
                assert!(chord.starts_with(os.modifier()), "{chord}");
                assert_eq!(chord.contains('⌘'), os == HostOs::MacOs);
            }
        }
    }

    #[test]
    fn the_cli_lands_where_each_os_keeps_user_binaries() {
        assert_eq!(HostOs::MacOs.cli_path(), "/usr/local/bin/woven");
        assert_eq!(HostOs::Linux.cli_path(), "~/.local/bin/woven");
        assert_eq!(
            HostOs::Windows.cli_path(),
            "%LOCALAPPDATA%\\woven\\bin\\woven.exe"
        );
        for os in HostOs::ALL {
            assert!(os.cli_path().starts_with(os.cli_dir()));
            let state = state(os);
            assert_eq!(
                state.install_action(),
                OnboardingAction::InstallCli {
                    path: os.cli_path(),
                    mcp: true,
                    mode: McpMode::Guard
                }
            );
            assert!(state.cli_lines()[0].contains(os.cli_path()));
        }
    }

    #[test]
    fn auto_follows_the_os_and_manual_choices_override_it() {
        let mut light_os = state(HostOs::MacOs);
        assert!(!light_os.dark());
        assert_eq!(light_os.palette(), &WARM_CORD);
        let mut dark_os = OnboardingState::new(config(HostOs::MacOs), true);
        assert!(dark_os.dark());
        assert_eq!(dark_os.palette(), &WARM_CHARCOAL);
        light_os.os_dark = true;
        assert!(light_os.dark(), "Auto flips live with the OS");
        light_os.act(&OnboardingAction::Appearance(Appearance::Light));
        assert!(!light_os.dark() && light_os.theme() == &crate::tokens::LIGHT);
        dark_os.act(&OnboardingAction::Appearance(Appearance::Light));
        assert_eq!(dark_os.palette(), &WARM_CORD);
        dark_os.act(&OnboardingAction::Appearance(Appearance::Dark));
        dark_os.os_dark = false;
        assert!(dark_os.dark() && dark_os.theme() == &crate::tokens::DARK);
        dark_os.act(&OnboardingAction::Appearance(Appearance::Auto));
        assert!(!dark_os.dark());
    }

    #[test]
    fn the_warm_palettes_carry_the_blueprint_colors() {
        assert_eq!(
            (
                WARM_CORD.canvas,
                WARM_CORD.raised,
                WARM_CORD.stage,
                WARM_CORD.ink
            ),
            (0xF3F0E8FF, 0xFBF9F4FF, 0xEAE6DCFF, 0x161618FF)
        );
        assert_eq!(
            (
                WARM_CHARCOAL.canvas,
                WARM_CHARCOAL.raised,
                WARM_CHARCOAL.stage,
                WARM_CHARCOAL.ink
            ),
            (0x141416FF, 0x1C1D21FF, 0x0E0F12FF, 0xF3F0E8FF)
        );
        assert_eq!(WARM_CORD.amber, crate::tokens::LIGHT.signal);
        assert_eq!(WARM_CHARCOAL.amber, crate::tokens::DARK.signal);
    }

    #[test]
    fn import_runs_from_idle_through_a_staggered_fill_to_done() {
        let mut state = state(HostOs::MacOs);
        assert_eq!(state.import, ImportPhase::Idle);
        assert_eq!(state.import.reveal(0, SEED_COUNT), 0.);
        state.act(&OnboardingAction::Import(Browser::Chrome));
        assert_eq!(state.browser, Browser::Chrome);
        assert_eq!(state.import, ImportPhase::Importing { progress: 0. });
        assert!(state.animating());
        run(&mut state, IMPORT_TIME / 2);
        let ImportPhase::Importing { progress } = state.import else {
            panic!("{:?}", state.import);
        };
        assert!((0.4..0.6).contains(&progress), "{progress}");
        let (first, last) = (
            state.import.reveal(0, SEED_COUNT),
            state.import.reveal(SEED_COUNT - 1, SEED_COUNT),
        );
        assert!(first > last, "earlier rows lead: {first} {last}");
        state.act(&OnboardingAction::ChooseBrowser(Browser::Safari));
        assert_eq!(state.browser, Browser::Chrome, "no switching mid-import");
        run(&mut state, IMPORT_TIME);
        assert_eq!(state.import, ImportPhase::Done);
        assert!(!state.animating());
        assert!((0..SEED_COUNT).all(|at| state.import.reveal(at, SEED_COUNT) == 1.));
        assert_eq!(state.summary()[1].1, "From Chrome");
    }

    #[test]
    fn the_spring_settles_at_one_after_overshooting() {
        assert_eq!((spring(0.), spring(1.)), (0., 1.));
        let peak = (1..100)
            .map(|at| spring(at as f32 / 100.))
            .fold(0., f32::max);
        assert!(peak > 1.05 && peak < 1.25, "{peak}");
    }

    #[test]
    fn the_vault_preview_follows_the_vault_and_the_autofill_switch() {
        let mut state = state(HostOs::Windows);
        assert_eq!(state.vault, Vault::OnePassword);
        assert!(state.agent_autofill);
        state.act(&OnboardingAction::Vault(Vault::KeePassXc));
        state.act(&OnboardingAction::AgentAutofill(false));
        assert_eq!(state.vault, Vault::KeePassXc);
        assert!(!state.agent_autofill);
        assert_eq!(state.summary()[5].1, "KeePassXC · agents hand back");
    }

    #[test]
    fn cli_install_streams_one_line_at_a_time_then_finishes() {
        let mut state = state(HostOs::Linux);
        assert_eq!(
            (state.cli, state.visible_cli_lines()),
            (CliInstallState::Ready, 0)
        );
        state.act(&OnboardingAction::McpMode(McpMode::ReadOnly));
        state.act(&state.install_action());
        assert_eq!(state.cli, CliInstallState::Installing { step: 0 });
        assert_eq!(state.visible_cli_lines(), 1);
        let lines = state.cli_lines();
        assert!(lines.iter().any(|line| line.contains("Read only mode")));
        assert!(lines.iter().any(|line| line.contains("~/.woven/mcp.sock")));
        let mut seen = vec![1];
        for _ in 0..lines.len() * 2 {
            run(&mut state, CLI_LINE / 2);
            seen.push(state.visible_cli_lines());
        }
        assert!(
            seen.windows(2)
                .all(|pair| pair[1] >= pair[0] && pair[1] - pair[0] <= 1)
        );
        assert_eq!(state.cli, CliInstallState::Installed);
        assert_eq!(state.visible_cli_lines(), lines.len());
        assert_eq!(state.summary()[6].1, "~/.local/bin/woven");
        let mut off = self::state(HostOs::Windows);
        off.act(&OnboardingAction::Mcp(false));
        assert!(off.cli_lines().iter().all(|line| !line.contains("socket")));
        assert!(off.cli_lines()[1].contains("user PATH"));
    }

    #[test]
    fn providers_feed_the_default_model() {
        let mut state = state(HostOs::MacOs);
        assert!(state.models().is_empty() && state.model.is_none());
        state.act(&OnboardingAction::DefaultModel(OPENAI_MODELS[0]));
        assert!(state.model.is_none(), "not connected yet");
        state.act(&OnboardingAction::Connect(Provider::Anthropic));
        assert_eq!(state.model, Some(ANTHROPIC_MODELS[0]));
        state.act(&OnboardingAction::Connect(Provider::OpenAi));
        state.act(&OnboardingAction::DefaultModel(OPENAI_MODELS[0]));
        assert_eq!(state.model, Some(OPENAI_MODELS[0]));
        state.act(&OnboardingAction::Disconnect(Provider::OpenAi));
        assert_eq!(state.model, Some(ANTHROPIC_MODELS[0]));
        assert!(!state.private_agents, "private-window agents start off");
    }

    #[test]
    fn welcome_choices_all_move_on_and_telemetry_starts_off() {
        for (action, sync) in [
            (
                OnboardingAction::SyncWithEmail("a@b.c".into()),
                SyncChoice::Email,
            ),
            (OnboardingAction::StartWithoutAccount, SyncChoice::NoAccount),
            (OnboardingAction::SelfHostedSync, SyncChoice::SelfHosted),
        ] {
            let mut state = state(HostOs::Linux);
            assert!(!state.telemetry, "telemetry is opt-in");
            state.act(&action);
            assert_eq!((state.step, state.sync), (Step::Browser, Some(sync)));
        }
        let mut state = state(HostOs::Linux);
        state.act(&OnboardingAction::Telemetry(true));
        assert!(state.telemetry);
    }

    #[test]
    fn steps_walk_forward_and_back_within_bounds() {
        assert_eq!(Step::Welcome.back(), Step::Welcome);
        assert_eq!(Step::Woven.next(), Step::Woven);
        let walked: Vec<Step> = (0..6)
            .scan(Step::Welcome, |step, _| {
                *step = step.next();
                Some(*step)
            })
            .collect();
        assert_eq!(walked, Step::ALL[1..]);
        assert!(Step::Welcome.full_bleed() && Step::Woven.full_bleed());
        assert!(!Step::Material.full_bleed());
    }

    #[test]
    fn the_space_name_is_plain_text_with_a_default() {
        let mut state = state(HostOs::MacOs);
        assert_eq!(state.space_name(), "Studio");
        state.act(&OnboardingAction::NameSpace("  Field notes ".into()));
        assert_eq!(state.space_name(), "Field notes");
        state.act(&OnboardingAction::NameSpace("   ".into()));
        assert_eq!(state.space_name(), "Studio");
    }

    #[test]
    fn the_source_names_no_version_no_google_and_no_emoji() {
        let banned_version = concat!("2", ".0");
        assert!(!SOURCE.contains(banned_version));
        assert!(!SOURCE.contains(&["Continue with ", "Goo", "gle"].concat()));
        let emoji = |c: char| {
            matches!(
                c as u32,
                0x1F000..=0x1FAFF | 0x2600..=0x27BF | 0xFE0F | 0x200D | 0x2B50
            )
        };
        let found: Vec<char> = SOURCE.chars().filter(|&c| emoji(c)).collect();
        assert!(found.is_empty(), "{found:?}");
        for step in Step::ALL {
            assert!(!step.title().contains(banned_version));
        }
    }

    #[derive(Default)]
    struct Recorder {
        actions: RefCell<Vec<OnboardingAction>>,
    }

    impl OnboardingHost for Recorder {
        fn act(&self, action: &OnboardingAction, _: &OnboardingState, _: &mut App) {
            self.actions.borrow_mut().push(action.clone());
        }
    }

    fn open(
        cx: &mut TestAppContext,
        os: HostOs,
    ) -> (Entity<OnboardingView>, Rc<Recorder>, &mut VisualTestContext) {
        let host = Rc::new(Recorder::default());
        let onboarding_host: Rc<dyn OnboardingHost> = host.clone();
        let (view, cx) = cx.add_window_view(|window, cx| {
            OnboardingView::new(onboarding_host, config(os), window, cx)
        });
        cx.run_until_parked();
        (view, host, cx)
    }

    fn drawn(view: &Entity<OnboardingView>, cx: &mut VisualTestContext) -> Vec<String> {
        crate::button::BUILT.take();
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        crate::button::BUILT.take()
    }

    #[gpui::test]
    fn every_step_draws_in_both_themes_with_its_own_words(cx: &mut TestAppContext) {
        let (view, host, cx) = open(cx, HostOs::MacOs);
        let words = drawn(&view, cx);
        for expected in [
            "Sync with email",
            "Start without an account",
            "Self-hosted sync",
        ] {
            assert!(words.iter().any(|w| w == expected), "{expected}");
        }
        assert!(words.iter().any(|w| w == "0.4.1"));
        for appearance in [Appearance::Light, Appearance::Dark] {
            for step in Step::ALL {
                view.update(cx, |view, cx| {
                    view.act(OnboardingAction::Appearance(appearance), cx);
                    view.act(OnboardingAction::Step(step), cx);
                });
                let words = drawn(&view, cx);
                assert!(words.iter().any(|w| w == step.title()), "{step:?}");
            }
        }
        view.update(cx, |view, cx| {
            view.act(OnboardingAction::Step(Step::Browser), cx)
        });
        let words = drawn(&view, cx);
        assert!(words.iter().any(|w| w == "Import from Arc"));
        assert!(
            words
                .iter()
                .any(|w| w == "Your Spaces and tabs arrive here")
        );
        assert!(!words.iter().any(|w| w == SEED_TABS[0]));
        view.update(cx, |view, cx| {
            view.act(OnboardingAction::Import(Browser::Arc), cx)
        });
        view.update(cx, |view, cx| {
            view.update_state(cx, |state| run(state, IMPORT_TIME))
        });
        let words = drawn(&view, cx);
        assert!(words.iter().any(|w| w == SEED_TABS[0]));
        assert!(words.iter().any(|w| w == "Imported from Arc"));
        view.update(cx, |view, cx| {
            view.act(OnboardingAction::Step(Step::Passwords), cx);
            view.act(OnboardingAction::AgentAutofill(false), cx);
        });
        let words = drawn(&view, cx);
        assert!(
            words
                .iter()
                .any(|w| w == "Agent paused · Sign in yourself, then hand back ↩")
        );
        assert!(!words.iter().any(|w| w == "Fill from 1Password"));
        view.update(cx, |view, cx| {
            view.act(OnboardingAction::AgentAutofill(true), cx)
        });
        let words = drawn(&view, cx);
        assert!(words.iter().any(|w| w == "Fill from 1Password"));
        assert!(words.iter().any(|w| w == "1Password (Touch ID)"));
        view.update(cx, |view, cx| {
            view.act(OnboardingAction::Step(Step::Woven), cx)
        });
        let words = drawn(&view, cx);
        assert!(words.iter().any(|w| w == "Enter Studio →"));
        assert!(words.iter().any(|w| w == "⌘T"));
        assert!(!view.read_with(cx, |view, _| view.state().telemetry));
        assert!(
            host.actions
                .borrow()
                .contains(&OnboardingAction::Import(Browser::Arc))
        );
    }

    #[gpui::test]
    fn continuing_from_material_names_the_space(cx: &mut TestAppContext) {
        let (view, host, cx) = open(cx, HostOs::Linux);
        view.update(cx, |view, cx| {
            view.act(OnboardingAction::Step(Step::Material), cx);
            view.update_state(cx, |state| state.space = "Atelier".into());
            view.continue_from(cx);
        });
        assert_eq!(
            host.actions.borrow()[1..],
            [
                OnboardingAction::NameSpace("Atelier".into()),
                OnboardingAction::Step(Step::Agents)
            ]
        );
        view.update(cx, |view, cx| {
            view.act(OnboardingAction::Step(Step::Woven), cx)
        });
        let words = drawn(&view, cx);
        assert!(words.iter().any(|w| w == "Enter Atelier →"));
        assert!(words.iter().any(|w| w == "Ctrl+T"));
    }
}
