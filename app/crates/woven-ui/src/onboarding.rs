use std::rc::Rc;
use std::time::{Duration, Instant};

use gpui::{
    AnyElement, App, Background, BoxShadow, ClickEvent, Context, Div, Entity, FocusHandle,
    Focusable, FontWeight, Render, SharedString, Stateful, Subscription, Svg, Window,
    WindowAppearance, canvas, div, fill, linear_color_stop, linear_gradient, point, prelude::*, px,
    relative, rgba, size, svg,
};
use woven_text_input::{Colors, TextInput};

use crate::tokens::{SurfaceStyle, Theme};

pub const WIDTH: f32 = 1240.;
pub const HEIGHT: f32 = 780.;
pub const FULL_WIDTH: f32 = 1440.;
pub const FULL_HEIGHT: f32 = 900.;
pub const RAIL_WIDTH: f32 = 548.;
pub const WELCOME_RAIL: f32 = 640.;
pub const TITLE: f32 = 32.;
pub const HERO: f32 = 52.;
pub const FINALE_HERO: f32 = 56.;
pub const HEADLINE: f32 = 34.;
pub const GESTURE_TITLE: f32 = 17.;
pub const LEDE: f32 = 15.;
pub const BUTTON: f32 = 40.;
pub const FIELD: f32 = 44.;
pub const CTA: f32 = 46.;
pub const SWITCH_WIDTH: f32 = 36.;
pub const SWITCH_HEIGHT: f32 = 21.;
pub const CHECK: f32 = 20.;
pub const GRID: f32 = 64.;
pub const WATERMARK: f32 = 0.045;
pub const DISPLAY: &str = "Outfit";
pub const IMPORT_TIME: Duration = Duration::from_millis(1400);
pub const CLI_LINE: Duration = Duration::from_millis(260);
pub const REVEAL_SPAN: f32 = 0.3;
pub const DEFAULT_SPACE: &str = "Studio";
pub const HOME: &str = "wovenbrowser.com";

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
    pub hair2: u32,
    pub input: u32,
    pub card_on: u32,
    pub seg: u32,
    pub seg_on: u32,
    pub track: u32,
    pub done: u32,
    pub lift: u32,
    pub shade: u32,
    pub glow: u32,
    pub dusk: u32,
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
    ink2: 0x161618B3,
    ink3: 0x16161875,
    ink4: 0x1616183D,
    hair: 0x1616181A,
    hair2: 0x1616182E,
    input: 0xFFFFFFFF,
    card_on: 0xFFFFFFFF,
    seg: 0xEAE6DCFF,
    seg_on: 0xFFFFFFFF,
    track: 0x16161821,
    done: 0x16161873,
    lift: 0x1616181A,
    shade: 0x1616182E,
    glow: 0xFFFFFF8C,
    dusk: 0x1616180A,
    amber: 0xD58A3CFF,
    amber_wash: 0xD58A3C24,
    button: 0x161618FF,
    button_ink: 0xFBF9F4FF,
};

pub const WARM_CHARCOAL: Palette = Palette {
    canvas: 0x141416FF,
    raised: 0x1C1D21FF,
    stage: 0x0E0F12FF,
    ink: 0xF3F0E8FF,
    ink2: 0xF3F0E8B8,
    ink3: 0xF3F0E875,
    ink4: 0xF3F0E838,
    hair: 0xF3F0E81A,
    hair2: 0xF3F0E82E,
    input: 0x1C1D21FF,
    card_on: 0x222328FF,
    seg: 0xF3F0E812,
    seg_on: 0x2A2B31FF,
    track: 0xF3F0E824,
    done: 0xF3F0E873,
    lift: 0x00000059,
    shade: 0x00000073,
    glow: 0xF3F0E80F,
    dusk: 0x00000059,
    amber: 0xE3A05AFF,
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

    fn dark(&self) -> bool {
        self == &WARM_CHARCOAL
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HostOs {
    MacOs,
    Windows,
    Linux,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gesture {
    pub title: &'static str,
    pub keys: String,
    pub body: String,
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

    pub fn shell(self) -> &'static str {
        match self {
            HostOs::MacOs => "zsh",
            HostOs::Windows => "PowerShell",
            HostOs::Linux => "bash",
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

    pub fn click(self, with: Click) -> String {
        match (self, with) {
            (HostOs::MacOs, Click::Shift) => "⇧Click".into(),
            (HostOs::MacOs, Click::Option) => "⌥Click".into(),
            (_, Click::Shift) => "Shift+Click".into(),
            (_, Click::Option) => "Alt+Click".into(),
        }
    }

    pub fn gestures(self) -> [Gesture; 4] {
        let (t, l, s) = (self.chord("T"), self.chord("L"), self.chord("S"));
        [
            Gesture {
                title: "One Field",
                keys: format!("{t} · {l}"),
                body: format!(
                    "Press {t} to open a new tab or Agent Thread; {l} expands from the top pill."
                ),
            },
            Gesture {
                title: "Space Sheet",
                keys: s.clone(),
                body: format!(
                    "Brush the left edge or press {s} to glide open your Spaces, pins, downloads, and threads."
                ),
            },
            Gesture {
                title: "Link Peek",
                keys: self.click(Click::Shift),
                body: "Preview any link in a clean floating sheet without leaving the page; press Esc to drop back.".into(),
            },
            Gesture {
                title: "Split View",
                keys: self.click(Click::Option),
                body: "Open any link side by side, or drag a tab onto either edge of the window to split.".into(),
            },
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Click {
    Shift,
    Option,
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

    pub fn badge(self) -> u32 {
        match self {
            Browser::Arc => 0x2563EBFF,
            Browser::Chrome => 0x10B981FF,
            Browser::Safari => 0x0284C7FF,
            Browser::Edge => 0x0EA5E9FF,
            Browser::Firefox => 0xEA580CFF,
            Browser::Brave => 0xF97316FF,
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

    pub fn blurb(self, os: HostOs) -> String {
        match (self, os) {
            (Vault::OnePassword, HostOs::Linux) => "Unlock & autofill extension".into(),
            (Vault::OnePassword, _) => format!("{} unlock & autofill extension", self.unlock(os)),
            (Vault::Bitwarden, _) => "Open-source vault & passkeys".into(),
            (Vault::ICloud, _) => "Sync with macOS & iPhone Keychain".into(),
            (Vault::KeePassXc, _) => "Local vault through KeePassXC-Browser".into(),
        }
    }

    pub fn verb(self) -> &'static str {
        match self {
            Vault::ICloud => "Enable",
            _ => "Install",
        }
    }

    fn badge(self) -> (u32, &'static str) {
        match self {
            Vault::OnePassword => (0x2563EBFF, "icons/key-round.svg"),
            Vault::Bitwarden => (0x175DDCFF, "icons/shield.svg"),
            Vault::ICloud => (0x161618FF, "icons/cloud.svg"),
            Vault::KeePassXc => (0x6CAC4DFF, "icons/lock.svg"),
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
    pub cue: &'static str,
}

const ANTHROPIC_MODELS: [Model; 3] = [
    Model {
        provider: Provider::Anthropic,
        id: "claude-opus-5-5",
        label: "Claude Opus 5.5",
        cue: "",
    },
    Model {
        provider: Provider::Anthropic,
        id: "claude-sonnet-5-5",
        label: "Claude Sonnet 5.5",
        cue: "Fast",
    },
    Model {
        provider: Provider::Anthropic,
        id: "claude-haiku-5-5",
        label: "Claude Haiku 5.5",
        cue: "Fastest",
    },
];

const OPENAI_MODELS: [Model; 1] = [Model {
    provider: Provider::OpenAi,
    id: "codex",
    label: "GPT-5.3-Codex",
    cue: "OpenAI",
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

    fn badge(self) -> (u32, &'static str) {
        match self {
            Provider::Anthropic => (0xD97757FF, "makers/claude-spark.svg"),
            Provider::OpenAi => (0x10A37FFF, "makers/openai-blossom.svg"),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Effort {
    Low,
    #[default]
    Medium,
    High,
}

impl Effort {
    pub fn label(self) -> &'static str {
        match self {
            Effort::Low => "Low",
            Effort::Medium => "Medium",
            Effort::High => "High",
        }
    }

    pub fn next(self) -> Effort {
        match self {
            Effort::Low => Effort::Medium,
            Effort::Medium => Effort::High,
            Effort::High => Effort::Low,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum McpMode {
    #[default]
    ReadOnly,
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

    pub fn id(self) -> &'static str {
        match self {
            McpMode::ReadOnly => "read-only",
            McpMode::Guard => "guard",
            McpMode::Full => "full",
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

    pub fn count(self) -> String {
        format!("{:02} / {:02}", self.index() + 1, Step::ALL.len())
    }

    pub fn title(self) -> &'static str {
        match self {
            Step::Welcome => "The web,\nwithout the noise.",
            Step::Browser => "Bring your browser.",
            Step::Material => "Set your material.",
            Step::Agents => "Connect your AI accounts.",
            Step::Passwords => "Keep your vault sealed.",
            Step::Cli => "Connect your dev tools.",
            Step::Woven => "You’re woven in.",
        }
    }

    pub fn lede(self) -> &'static str {
        match self {
            Step::Welcome => {
                "Full-bleed pages, effortless Spaces, and your own AI agents — open source and built to stay yours."
            }
            Step::Browser => {
                "Import Spaces, pinned tabs, and history directly on this machine. Nothing leaves it."
            }
            Step::Material => {
                "Choose translucent Liquid Glass or crisp Solid, and name your first Space."
            }
            Step::Agents => {
                "Use your own Claude or ChatGPT login — no built-in assistant or extra subscription."
            }
            Step::Passwords => {
                "Install your password manager now so sign-ins work from tab one. Agents get sessions, never passwords."
            }
            Step::Cli => {
                "Let T3 Code, Cursor, Claude Code, or your terminal drive woven in isolated tabs under your rules."
            }
            Step::Woven => {
                "Four quiet gestures are all you need. Everything else stays out of sight until you reach for it."
            }
        }
    }

    pub fn full_bleed(self) -> bool {
        matches!(self, Step::Welcome | Step::Woven)
    }
}

pub const SEED_FAVORITES: [&str; 4] = ["GitHub", "Linear", "Figma", "Mail"];
pub const SEED_TABS: [&str; 3] = [HOME, "Release Notes", "Engineering Notes"];
const MARK_COLORS: [u32; 6] = [
    0x18181BFF, 0x5E6AD2FF, 0x0F766EFF, 0xEA580CFF, 0x2563EBFF, 0x7C3AEDFF,
];

pub fn mark_of(name: &str) -> (String, u32) {
    let letter = (name.chars().find(|c| c.is_alphanumeric()))
        .unwrap_or('w')
        .to_uppercase()
        .to_string();
    let color = match SEED_FAVORITES.iter().position(|seed| *seed == name) {
        Some(at) => MARK_COLORS[at],
        None => MARK_COLORS[name.bytes().map(usize::from).sum::<usize>() % MARK_COLORS.len()],
    };
    (letter, color)
}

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
    pub mono: SharedString,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Detected {
    pub browser: Browser,
    pub profiles: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BroughtSpace {
    pub name: String,
    pub pins: usize,
    pub tabs: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Brought {
    pub spaces: Vec<BroughtSpace>,
    pub favorites: Vec<String>,
    pub tabs: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Favorite {
    pub name: String,
    pub kept: bool,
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
    KeepFavorite(usize, bool),
    Appearance(Appearance),
    Surface(SurfaceStyle),
    Sidebar(SidebarMode),
    AddressPill(AddressPill),
    NameSpace(String),
    Connect(Provider),
    Disconnect(Provider),
    AddProvider,
    DefaultModel(Model),
    Effort(Effort),
    PrivateAgents(bool),
    Vault(Vault),
    InstallVault(Vault),
    AgentAutofill(bool),
    InstallCli {
        path: &'static str,
        mcp: bool,
        mode: McpMode,
    },
    Mcp(bool),
    CopyMcpConfig,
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
    pub detected: Vec<Detected>,
    pub import: ImportPhase,
    pub brought: Option<Brought>,
    pub favorites: Vec<Favorite>,
    pub appearance: Appearance,
    pub surface: SurfaceStyle,
    pub sidebar: SidebarMode,
    pub address: AddressPill,
    pub space: String,
    pub connected: Vec<Provider>,
    pub model: Option<Model>,
    pub effort: Effort,
    pub private_agents: bool,
    pub vault: Vault,
    pub opened_vaults: Vec<Vault>,
    pub agent_autofill: bool,
    pub cli: CliInstallState,
    pub mcp: bool,
    pub mcp_mode: McpMode,
    pub copied: bool,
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
            detected: Vec::new(),
            import: ImportPhase::Idle,
            brought: None,
            favorites: SEED_FAVORITES
                .iter()
                .map(|name| Favorite {
                    name: (*name).into(),
                    kept: true,
                })
                .collect(),
            appearance: Appearance::Auto,
            surface: SurfaceStyle::Glass,
            sidebar: SidebarMode::AutoHide,
            address: AddressPill::Smart,
            space: DEFAULT_SPACE.into(),
            connected: Vec::new(),
            model: None,
            effort: Effort::Medium,
            private_agents: false,
            vault: os.vaults()[0],
            opened_vaults: Vec::new(),
            agent_autofill: true,
            cli: CliInstallState::Ready,
            mcp: true,
            mcp_mode: McpMode::ReadOnly,
            copied: false,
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

    pub fn profiles(&self, browser: Browser) -> Option<&[String]> {
        (self.detected.iter())
            .find(|each| each.browser == browser)
            .map(|each| each.profiles.as_slice())
    }

    pub fn browser_cue(&self, browser: Browser) -> String {
        let plural = |n: usize, one: &str, many: &str| match n {
            1 => format!("1 {one}"),
            n => format!("{n} {many}"),
        };
        match (&self.brought, self.import) {
            (Some(brought), ImportPhase::Done) if browser == self.browser => format!(
                "{} · {}",
                plural(brought.spaces.len(), "Space", "Spaces"),
                plural(
                    brought.spaces.iter().map(|space| space.pins).sum(),
                    "pin",
                    "pins"
                )
            ),
            _ => match self.profiles(browser) {
                Some(profiles) => plural(profiles.len(), "profile", "profiles"),
                None => "Not on this machine".into(),
            },
        }
    }

    pub fn kept_favorites(&self) -> Vec<&str> {
        (self.favorites.iter())
            .filter(|favorite| favorite.kept)
            .map(|favorite| favorite.name.as_str())
            .collect()
    }

    pub fn bring(&mut self, brought: Brought) {
        if !brought.favorites.is_empty() {
            self.favorites = (brought.favorites.iter().take(SEED_FAVORITES.len()))
                .map(|name| Favorite {
                    name: name.clone(),
                    kept: true,
                })
                .collect();
        }
        self.brought = Some(brought);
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
                    self.brought = None;
                }
            }
            OnboardingAction::Import(browser) => {
                if !self.importing() {
                    self.browser = *browser;
                    self.import = ImportPhase::Importing { progress: 0. };
                }
            }
            OnboardingAction::SkipImport => self.step = Step::Material,
            OnboardingAction::KeepFavorite(at, kept) => {
                if let Some(favorite) = self.favorites.get_mut(*at) {
                    favorite.kept = *kept;
                }
            }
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
            OnboardingAction::Effort(effort) => self.effort = *effort,
            OnboardingAction::PrivateAgents(on) => self.private_agents = *on,
            OnboardingAction::Vault(vault) => self.vault = *vault,
            OnboardingAction::InstallVault(vault) => {
                self.vault = *vault;
                if !self.opened_vaults.contains(vault) {
                    self.opened_vaults.push(*vault);
                }
            }
            OnboardingAction::AgentAutofill(on) => self.agent_autofill = *on,
            OnboardingAction::InstallCli { .. } => {
                if self.cli == CliInstallState::Ready {
                    self.cli = CliInstallState::Installing { step: 0 };
                    self.clock = Duration::ZERO;
                }
            }
            OnboardingAction::Mcp(on) => self.mcp = *on,
            OnboardingAction::CopyMcpConfig => {}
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
        lines.push("Installed. Try: woven open wovenbrowser.com".into());
        lines
    }

    pub fn visible_cli_lines(&self) -> usize {
        match self.cli {
            CliInstallState::Ready => 0,
            CliInstallState::Installing { step } => step + 1,
            CliInstallState::Installed => self.cli_lines().len(),
        }
    }

    pub fn status_lines(&self) -> [(&'static str, String); 3] {
        let os = self.os();
        [
            (
                "cli",
                match self.cli {
                    CliInstallState::Installed => {
                        format!("{} ({})", os.cli_path(), self.config.version)
                    }
                    _ => "not installed yet".into(),
                },
            ),
            (
                "mcp",
                match self.mcp {
                    true => format!("{} · listening", os.mcp_socket()),
                    false => "off".into(),
                },
            ),
            (
                "default",
                format!("{} (activity log enabled)", self.mcp_mode.id()),
            ),
        ]
    }

    pub fn models(&self) -> Vec<Model> {
        self.connected
            .iter()
            .flat_map(|provider| provider.models().iter().copied())
            .collect()
    }

    pub fn summary(&self) -> [(String, String); 4] {
        [
            (
                self.space_name().into(),
                format!(
                    "· {}",
                    match self.surface {
                        SurfaceStyle::Glass => "Liquid Glass",
                        SurfaceStyle::Solid => "Solid",
                    }
                ),
            ),
            match self.model {
                Some(model) => (model.label.into(), "default".into()),
                None => ("No model".into(), "yet".into()),
            },
            (
                self.vault.short().into(),
                match self.agent_autofill {
                    true => "autofill",
                    false => "hands back",
                }
                .into(),
            ),
            (
                match self.cli {
                    CliInstallState::Installed => "CLI & MCP",
                    _ => "MCP",
                }
                .into(),
                match self.mcp {
                    true => self.mcp_mode.id().into(),
                    false => "off".into(),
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
    model_menu: bool,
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
        let email_input = cx.new(|cx| TextInput::new("Email for end-to-end encrypted sync…", cx));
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
            model_menu: false,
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

    fn mono(&self) -> SharedString {
        self.state.config.mono.clone()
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
            .flex_none()
            .flex()
            .p(px(3.))
            .gap(px(2.))
            .rounded_full()
            .bg(rgba(p.seg))
            .children(options.iter().enumerate().map(|(at, &(value, label))| {
                let picked = value == current;
                div()
                    .id((id, at))
                    .px(px(12.))
                    .py(px(4.))
                    .rounded_full()
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgba(if picked { p.ink } else { p.ink3 }))
                    .when(picked, |seg| {
                        seg.bg(rgba(p.seg_on)).shadow(vec![cast(p.lift, 1., 3.)])
                    })
                    .when(!picked, |seg| seg.hover(|seg| seg.text_color(rgba(p.ink2))))
                    .child(said(label))
                    .on_click(self.click(to(value), cx))
            }))
    }

    fn switch_row(
        &self,
        p: &'static Palette,
        id: &'static str,
        title: &'static str,
        sub: &'static str,
        on: bool,
        action: OnboardingAction,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        row(p, false)
            .id(id)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(13.))
                            .font_weight(FontWeight::MEDIUM)
                            .child(said(title)),
                    )
                    .child(sub_text(p, sub)),
            )
            .child(switch(p, on))
            .on_click(self.click(action, cx))
    }

    fn rail(&mut self, p: &'static Palette, cx: &mut Context<Self>) -> Div {
        let step = self.state.step;
        let body = match step {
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
            .pt(px(40.))
            .pb(px(40.))
            .pl(px(56.))
            .pr(px(52.))
            .flex()
            .flex_col()
            .bg(rgba(p.canvas))
            .border_r_1()
            .border_color(rgba(p.hair))
            .child(rail_top(p, step, self.mono(), false).mb(px(36.)))
            .child(
                div()
                    .child(display(TITLE, 36.).child(said(step.title())))
                    .child(lede(p, LEDE).mt(px(10.)).child(said(step.lede()))),
            )
            .child(body)
            .child(div().flex_1().min_h(px(24.)))
            .child(self.footer(p, cx))
    }

    fn footer(&self, p: &'static Palette, cx: &mut Context<Self>) -> Div {
        let step = self.state.step;
        let next = step.next();
        let back = button(p, "woven-onboarding-back", Kind::Ghost)
            .child(arrow("icons/arrow-left.svg", 13., p.ink2))
            .child(said("Back"))
            .on_click(self.click(OnboardingAction::Step(step.back()), cx));
        let go_on = button(p, "woven-onboarding-continue", Kind::Primary)
            .child(said("Continue"))
            .child(arrow("icons/arrow-right.svg", 14., p.button_ink))
            .on_click(cx.listener(|view, _: &ClickEvent, _, cx| view.continue_from(cx)));
        let mut skip = |action| {
            button(p, "woven-onboarding-skip", Kind::Plain)
                .child(said("Skip"))
                .on_click(self.click(action, cx))
        };
        let end = match step {
            Step::Browser => {
                let browser = self.state.browser;
                let skip = skip(OnboardingAction::SkipImport);
                match self.state.import {
                    ImportPhase::Idle => div().child(skip).child(
                        button(p, "woven-onboarding-import", Kind::Primary)
                            .child(said(format!("Import from {}", browser.name())))
                            .child(arrow("icons/arrow-right.svg", 14., p.button_ink))
                            .on_click(self.click(OnboardingAction::Import(browser), cx)),
                    ),
                    ImportPhase::Importing { progress } => div().child(skip).child(
                        button(p, "woven-onboarding-import", Kind::Plain).child(said(format!(
                            "Importing… {}%",
                            (progress * 100.).round() as u32
                        ))),
                    ),
                    ImportPhase::Done => div().child(go_on),
                }
            }
            Step::Passwords | Step::Cli => {
                div().child(skip(OnboardingAction::Step(next))).child(go_on)
            }
            _ => div().child(go_on),
        };
        div()
            .flex()
            .items_center()
            .justify_between()
            .child(back)
            .child(end.flex().gap(px(8.)))
    }

    fn browser_controls(&self, p: &'static Palette, cx: &mut Context<Self>) -> Div {
        let state = &self.state;
        let cards = (state.os().browsers().iter().enumerate()).map(|(at, &browser)| {
            let on = browser == state.browser;
            let found = state.profiles(browser).is_some();
            card_btn(p, on)
                .id(("woven-onboarding-browser", at))
                .flex_1()
                .min_w_0()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(badge(
                            browser.badge(),
                            30.,
                            8.,
                            Mark::Letter(&browser.name()[..1], 13.),
                        ))
                        .when(on, |top| top.child(check(p))),
                )
                .child(
                    div()
                        .mt(px(4.))
                        .text_size(px(14.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(said(browser.name())),
                )
                .child(
                    div()
                        .text_size(px(11.5))
                        .text_color(rgba(if found { p.ink3 } else { p.ink4 }))
                        .child(said(state.browser_cue(browser))),
                )
                .on_click(self.click(OnboardingAction::ChooseBrowser(browser), cx))
        });
        let cards: Vec<_> = cards.collect();
        let favorites = state.favorites.iter().enumerate().map(|(at, favorite)| {
            let (letter, color) = mark_of(&favorite.name);
            row(p, favorite.kept)
                .id(("woven-onboarding-favorite", at))
                .child(badge(color, 20., 4., Mark::Text(letter, 10.)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .when(favorite.kept, |name| name.font_weight(FontWeight::MEDIUM))
                        .when(!favorite.kept, |name| name.text_color(rgba(p.ink2)))
                        .child(said(favorite.name.clone())),
                )
                .child(match favorite.kept {
                    true => check(p).into_any_element(),
                    false => cue(p, "Skip").into_any_element(),
                })
                .on_click(self.click(OnboardingAction::KeepFavorite(at, !favorite.kept), cx))
        });
        div()
            .child(div().mt(px(26.)).flex().gap(px(10.)).children(cards))
            .child(
                div()
                    .mt(px(22.))
                    .child(kicker(p, "PINNED FAVORITES TO CARRY OVER").mb(px(8.)))
                    .child(group(p).children(favorites)),
            )
    }

    fn material_controls(&self, p: &'static Palette, cx: &mut Context<Self>) -> Div {
        let state = &self.state;
        let line = |title: &'static str, control: Div| {
            row(p, false)
                .child(
                    div()
                        .flex_1()
                        .font_weight(FontWeight::MEDIUM)
                        .child(said(title)),
                )
                .child(control)
        };
        div()
            .child(
                group(p)
                    .mt(px(24.))
                    .child(line(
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
                    .child(line(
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
                    .child(line(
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
                    .child(line(
                        "Address pill",
                        self.segmented(
                            p,
                            "woven-onboarding-address",
                            &AddressPill::ALL.map(|it| (it, it.label())),
                            state.address,
                            OnboardingAction::AddressPill,
                            cx,
                        ),
                    )),
            )
            .child(
                div()
                    .mt(px(22.))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(kicker(p, "FIRST SPACE"))
                    .child(
                        field(p)
                            .font_weight(FontWeight::MEDIUM)
                            .child(self.space_input.clone()),
                    )
                    .child(div().text_size(px(12.)).text_color(rgba(p.ink3)).child(said(
                        "You can add as many Spaces as you like later from the sidebar or Stage Overview.",
                    ))),
            )
    }

    fn agent_controls(&self, p: &'static Palette, cx: &mut Context<Self>) -> Div {
        let state = &self.state;
        let rows = Provider::ALL.iter().enumerate().map(|(at, &provider)| {
            let connected = state.connected.contains(&provider);
            let action = match connected {
                true => OnboardingAction::Disconnect(provider),
                false => OnboardingAction::Connect(provider),
            };
            let (color, mark) = provider.badge();
            row(p, connected)
                .id(("woven-onboarding-provider", at))
                .min_h(px(52.))
                .child(badge(color, 30., 8., Mark::Icon(mark, 16.)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(said(provider.label())),
                        )
                        .child(sub_text(
                            p,
                            match connected {
                                true => "Signed in via sandboxed session",
                                false => "Sign in with your own account",
                            },
                        )),
                )
                .child(match connected {
                    true => check(p).into_any_element(),
                    false => button(p, ("woven-onboarding-sign-in", at), Kind::Small)
                        .child(said("Sign in"))
                        .into_any_element(),
                })
                .on_click(self.click(action, cx))
        });
        let rows: Vec<_> = rows.collect();
        let add = row(p, false)
            .id("woven-onboarding-add-provider")
            .min_h(px(42.))
            .text_color(rgba(p.ink2))
            .child(
                div()
                    .flex_none()
                    .size(px(30.))
                    .rounded(px(8.))
                    .bg(rgba(p.seg))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_size(px(16.))
                    .child("+"),
            )
            .child(
                div()
                    .flex_1()
                    .font_weight(FontWeight::MEDIUM)
                    .child(said("Add another provider…")),
            )
            .child(cue(p, "›"))
            .on_click(self.click(OnboardingAction::AddProvider, cx));
        let models = state.models();
        let picker = match state.model {
            Some(model) => {
                let (color, mark) = model.provider.badge();
                field(p)
                    .px(px(12.))
                    .justify_between()
                    .child(
                        div()
                            .id("woven-onboarding-model")
                            .flex_1()
                            .flex()
                            .items_center()
                            .gap(px(9.))
                            .font_weight(FontWeight::MEDIUM)
                            .child(badge(color, 20., 5., Mark::Icon(mark, 12.)))
                            .child(said(model.label))
                            .on_click(cx.listener(|view, _: &ClickEvent, _, cx| {
                                view.model_menu = !view.model_menu;
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .id("woven-onboarding-effort")
                            .flex()
                            .items_center()
                            .gap(px(4.))
                            .text_size(px(12.))
                            .text_color(rgba(p.ink3))
                            .child(said(state.effort.label()))
                            .child(arrow("icons/chevron-down.svg", 11., p.ink3))
                            .on_click(
                                self.click(OnboardingAction::Effort(state.effort.next()), cx),
                            ),
                    )
            }
            None => field(p)
                .px(px(12.))
                .text_color(rgba(p.ink3))
                .child(said("Connect a provider to choose a default model")),
        };
        let menu = (self.model_menu && !models.is_empty()).then(|| {
            group(p).children(models.into_iter().enumerate().map(|(at, model)| {
                let picked = state.model == Some(model);
                let (color, mark) = model.provider.badge();
                row(p, picked)
                    .id(("woven-onboarding-model-pick", at))
                    .min_h(px(34.))
                    .child(badge(color, 16., 4., Mark::Icon(mark, 10.)))
                    .child(div().flex_1().child(said(model.label)))
                    .child(match picked {
                        true => check(p).into_any_element(),
                        false => cue(p, model.cue).into_any_element(),
                    })
                    .on_click(cx.listener(move |view, _: &ClickEvent, _, cx| {
                        view.model_menu = false;
                        view.act(OnboardingAction::DefaultModel(model), cx);
                    }))
            }))
        });
        div()
            .child(group(p).mt(px(22.)).children(rows).child(add))
            .child(
                div()
                    .mt(px(16.))
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(kicker(p, "DEFAULT MODEL ACROSS ALL PROVIDERS"))
                    .child(picker)
                    .children(menu),
            )
            .child(group(p).mt(px(14.)).child(self.switch_row(
                p,
                "woven-onboarding-private-agents",
                "Allow threads in Private windows",
                "Off by default. Normal agents never see Private tabs.",
                state.private_agents,
                OnboardingAction::PrivateAgents(!state.private_agents),
                cx,
            )))
    }

    fn password_controls(&self, p: &'static Palette, cx: &mut Context<Self>) -> Div {
        let state = &self.state;
        let os = state.os();
        let cards = os.vaults().iter().enumerate().map(|(at, &vault)| {
            let on = vault == state.vault;
            let opened = state.opened_vaults.contains(&vault);
            let (color, mark) = vault.badge();
            let end = match opened {
                true => div()
                    .flex()
                    .items_center()
                    .gap(px(5.))
                    .text_size(px(12.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(check(p))
                    .child(said("Opened"))
                    .into_any_element(),
                false => button(p, ("woven-onboarding-vault-install", at), Kind::Small)
                    .child(said(vault.verb()))
                    .on_click(self.click(OnboardingAction::InstallVault(vault), cx))
                    .into_any_element(),
            };
            card_btn(p, on)
                .id(("woven-onboarding-vault", at))
                .flex_row()
                .items_center()
                .gap(px(13.))
                .px(px(15.))
                .py(px(13.))
                .child(badge(color, 36., 10., Mark::Icon(mark, 16.)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_size(px(14.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(said(vault.short())),
                        )
                        .child(
                            div()
                                .text_size(px(12.))
                                .text_color(rgba(p.ink3))
                                .child(said(vault.blurb(os))),
                        ),
                )
                .child(end)
                .on_click(self.click(OnboardingAction::Vault(vault), cx))
        });
        div()
            .child(
                div()
                    .mt(px(24.))
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .children(cards),
            )
            .child(group(p).mt(px(18.)).child(self.switch_row(
                p,
                "woven-onboarding-autofill",
                "Let agents request password autofill",
                "Prompts your extension to fill a login — raw passwords stay inside your vault.",
                state.agent_autofill,
                OnboardingAction::AgentAutofill(!state.agent_autofill),
                cx,
            )))
    }

    fn cli_controls(&self, p: &'static Palette, cx: &mut Context<Self>) -> Div {
        let state = &self.state;
        let mono = self.mono();
        let code = |words: &'static str| {
            div()
                .font_family(mono.clone())
                .text_size(px(11.5))
                .child(said(words))
        };
        let head = |icon: &'static str, title: &'static str| {
            div()
                .flex()
                .items_center()
                .gap(px(9.))
                .child(
                    div()
                        .flex_none()
                        .size(px(30.))
                        .rounded(px(8.))
                        .bg(rgba(p.seg))
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(arrow(icon, 14., p.ink)),
                )
                .child(
                    div()
                        .text_size(px(14.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(said(title)),
                )
        };
        let install = match state.cli {
            CliInstallState::Ready => button(p, "woven-onboarding-install", Kind::Small)
                .child(said("Install"))
                .on_click(self.click(state.install_action(), cx))
                .into_any_element(),
            CliInstallState::Installing { .. } => cue(p, "Installing…").into_any_element(),
            CliInstallState::Installed => div()
                .flex()
                .items_center()
                .gap(px(5.))
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(check(p))
                .child(said("Installed"))
                .into_any_element(),
        };
        let cli = card_btn(p, state.cli == CliInstallState::Installed)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(head("icons/terminal.svg", "woven CLI"))
                    .child(install),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_baseline()
                    .gap_x(px(4.))
                    .text_size(px(12.5))
                    .text_color(rgba(p.ink2))
                    .child(said("Adds"))
                    .child(code("woven"))
                    .child(said("to your PATH at"))
                    .child(code(state.os().cli_path()))
                    .child("."),
            );
        let mcp = card_btn(p, false)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(head("icons/network.svg", "Local MCP Server"))
                    .child(
                        div()
                            .id("woven-onboarding-mcp")
                            .child(switch(p, state.mcp))
                            .on_click(self.click(OnboardingAction::Mcp(!state.mcp), cx)),
                    ),
            )
            .child(
                div()
                    .text_size(px(12.5))
                    .text_color(rgba(p.ink2))
                    .child(said(
                        "Exposes woven’s local socket bridge for external coding agents.",
                    )),
            )
            .child(
                div().mt(px(4.)).flex().child(
                    button(p, "woven-onboarding-copy-mcp", Kind::Small)
                        .child(arrow("icons/copy.svg", 12., p.ink))
                        .child(said(match state.copied {
                            true => "Copied",
                            false => "Copy MCP config",
                        }))
                        .when(!state.mcp, |copy| copy.opacity(0.5))
                        .when(state.mcp, |copy| {
                            copy.on_click(self.click(OnboardingAction::CopyMcpConfig, cx))
                        }),
                ),
            );
        div()
            .child(
                div()
                    .mt(px(24.))
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(cli)
                    .child(mcp),
            )
            .child(
                group(p).mt(px(16.)).child(
                    row(p, false)
                        .child(
                            div()
                                .flex_1()
                                .text_size(px(13.))
                                .font_weight(FontWeight::MEDIUM)
                                .child(said("External access default")),
                        )
                        .child(self.segmented(
                            p,
                            "woven-onboarding-mcp-mode",
                            &McpMode::ALL.map(|it| (it, it.label())),
                            state.mcp_mode,
                            OnboardingAction::McpMode,
                            cx,
                        )),
                ),
            )
    }

    fn welcome(&self, p: &'static Palette, room: gpui::Size<f32>, cx: &mut Context<Self>) -> Div {
        let state = &self.state;
        let stage_room = size(room.width - WELCOME_RAIL, room.height);
        let continue_email = button(p, "woven-onboarding-email", Kind::Primary)
            .h(px(FIELD))
            .px(px(22.))
            .child(said("Continue"))
            .child(arrow("icons/arrow-right.svg", 14., p.button_ink))
            .on_click(cx.listener(|view, _: &ClickEvent, _, cx| {
                let email = view.email_input.read(cx).text().trim().to_string();
                view.act(OnboardingAction::SyncWithEmail(email), cx);
            }));
        let rail = div()
            .relative()
            .flex_none()
            .w(px(WELCOME_RAIL))
            .h_full()
            .pt(px(48.))
            .pr(px(64.))
            .pb(px(44.))
            .pl(px(68.))
            .flex()
            .flex_col()
            .child(rail_top(p, Step::Welcome, self.mono(), true).mb(px(58.)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(18.))
                    .child(
                        div()
                            .flex_none()
                            .size(px(58.))
                            .rounded(px(14.))
                            .bg(rgba(0xF5F6F8FF))
                            .border_1()
                            .border_color(rgba(0x1616181A))
                            .shadow(vec![cast(0x00000047, 10., 28.)])
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(knot(0x161618FF, 37.)),
                    )
                    .child(
                        display(HERO, 55.)
                            .mt(px(6.))
                            .child(said(Step::Welcome.title())),
                    )
                    .child(
                        lede(p, 16.)
                            .max_w(px(440.))
                            .child(said(Step::Welcome.lede())),
                    ),
            )
            .child(
                div()
                    .mt(px(36.))
                    .max_w(px(448.))
                    .flex()
                    .flex_col()
                    .gap(px(12.))
                    .child(
                        div()
                            .flex()
                            .gap(px(8.))
                            .child(field(p).flex_1().child(self.email_input.clone()))
                            .child(continue_email),
                    )
                    .child(
                        div()
                            .mt(px(2.))
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .child(
                                button(p, "woven-onboarding-no-account", Kind::Plain)
                                    .flex_1()
                                    .child(said("Start without an account"))
                                    .on_click(
                                        self.click(OnboardingAction::StartWithoutAccount, cx),
                                    ),
                            )
                            .child(
                                button(p, "woven-onboarding-self-hosted", Kind::Plain)
                                    .text_color(rgba(p.ink2))
                                    .child(arrow("icons/database.svg", 14., p.ink2))
                                    .child(said("Self-hosted sync"))
                                    .on_click(self.click(OnboardingAction::SelfHostedSync, cx)),
                            ),
                    ),
            )
            .child(div().flex_1().min_h(px(24.)))
            .child(
                div()
                    .border_t_1()
                    .border_color(rgba(p.hair))
                    .pt(px(18.))
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_color(rgba(p.ink3))
                    .child(
                        div()
                            .text_size(px(12.))
                            .child(said("End-to-end encrypted · Open source (GPL-3.0)")),
                    )
                    .child(
                        div()
                            .font_family(self.mono())
                            .text_size(px(11.5))
                            .child(said(format!("woven {}", state.config.version))),
                    ),
            );
        let look = Look::of(state);
        let window = living(
            state,
            look,
            size(940., fit(680., stage_room.height, 80.)),
            HOME,
            Page::Editorial {
                kicker: HOME.to_uppercase(),
                title: "The browser disappears when you read.",
                links: false,
            },
        );
        div()
            .size_full()
            .relative()
            .flex()
            .overflow_hidden()
            .child(
                stage(p)
                    .ml(px(WELCOME_RAIL))
                    .pl(px(56.))
                    .child(div().size_full().flex().items_center().child(window)),
            )
            .child(
                div()
                    .absolute()
                    .left(px(-140.))
                    .bottom(px(-180.))
                    .child(knot(faint(p.ink), 560.)),
            )
            .child(div().absolute().top_0().left_0().h_full().child(rail))
    }

    fn finale(&self, p: &'static Palette, cx: &mut Context<Self>) -> Div {
        let state = &self.state;
        let space = state.space_name().to_string();
        let mono = self.mono();
        let make_default = match state.made_default {
            true => button(p, "woven-onboarding-default", Kind::Plain)
                .text_color(rgba(p.ink2))
                .child(said("woven is your default")),
            false => button(p, "woven-onboarding-default", Kind::Plain)
                .child(said("Make woven default"))
                .on_click(self.click(OnboardingAction::MakeDefault, cx)),
        }
        .h(px(CTA))
        .px(px(22.))
        .text_size(px(14.));
        let enter = button(p, "woven-onboarding-enter", Kind::Primary)
            .h(px(CTA))
            .px(px(28.))
            .text_size(px(14.5))
            .child(said(format!("Enter {space}")))
            .child(arrow("icons/arrow-right.svg", 14., p.button_ink))
            .on_click(self.click(OnboardingAction::Finish { space }, cx));
        let gestures = state.os().gestures().map(|gesture| {
            card_btn(p, false)
                .flex_1()
                .min_w_0()
                .px(px(20.))
                .py(px(22.))
                .gap(px(12.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .child(display(GESTURE_TITLE, 22.).child(said(gesture.title)))
                        .child(kbd(p, mono.clone(), gesture.keys)),
                )
                .child(
                    div()
                        .text_size(px(13.))
                        .line_height(px(20.))
                        .text_color(rgba(p.ink2))
                        .child(said(gesture.body)),
                )
        });
        let telemetry = group(p).px(px(14.)).py(px(10.)).child(
            div()
                .id("woven-onboarding-telemetry")
                .p(px(4.))
                .flex()
                .items_center()
                .gap(px(16.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_size(px(13.5))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(said("Help improve woven")),
                        )
                        .child(sub_text(
                            p,
                            "Opt in to crash reports (EU Sentry) and a single anonymous daily ping so we know how many people use woven. Off by default.",
                        )),
                )
                .child(switch(p, state.telemetry))
                .on_click(self.click(OnboardingAction::Telemetry(!state.telemetry), cx)),
        );
        let strip = div()
            .border_t_1()
            .border_color(rgba(p.hair))
            .pt(px(20.))
            .flex()
            .items_center()
            .justify_between()
            .gap(px(16.))
            .text_size(px(13.))
            .text_color(rgba(p.ink3))
            .child(div().flex().items_center().gap(px(22.)).children(
                state.summary().into_iter().map(|(strong, rest)| {
                    div()
                        .flex()
                        .gap(px(4.))
                        .whitespace_nowrap()
                        .child(
                            div()
                                .text_color(rgba(p.ink))
                                .font_weight(FontWeight::MEDIUM)
                                .child(said(strong)),
                        )
                        .child(said(rest))
                }),
            ))
            .child(
                div()
                    .font_family(mono.clone())
                    .text_size(px(11.5))
                    .child(said(HOME)),
            );
        div()
            .size_full()
            .relative()
            .overflow_hidden()
            .bg(rgba(p.canvas))
            .child(
                div()
                    .absolute()
                    .right(px(-110.))
                    .top(px(-120.))
                    .child(knot(faint(p.ink), 520.)),
            )
            .child(
                div()
                    .relative()
                    .size_full()
                    .pt(px(44.))
                    .px(px(72.))
                    .pb(px(48.))
                    .flex()
                    .flex_col()
                    .child(rail_top(p, Step::Woven, mono.clone(), true))
                    .child(
                        div().flex_1().flex().flex_col().justify_center().child(
                            div()
                                .w_full()
                                .max_w(px(980.))
                                .mx_auto()
                                .flex()
                                .flex_col()
                                .gap(px(34.))
                                .child(
                                    div()
                                        .flex()
                                        .items_end()
                                        .justify_between()
                                        .gap(px(40.))
                                        .child(
                                            div()
                                                .child(
                                                    display(FINALE_HERO, 59.)
                                                        .child(said(Step::Woven.title())),
                                                )
                                                .child(
                                                    lede(p, 17.)
                                                        .mt(px(10.))
                                                        .max_w(px(480.))
                                                        .child(said(Step::Woven.lede())),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .flex_none()
                                                .pb(px(6.))
                                                .flex()
                                                .gap(px(10.))
                                                .child(make_default)
                                                .child(enter),
                                        ),
                                )
                                .child(div().flex().gap(px(14.)).children(gestures))
                                .child(telemetry)
                                .child(strip),
                        ),
                    ),
            )
    }

    fn preview(&self, room: gpui::Size<f32>) -> AnyElement {
        let state = &self.state;
        let look = Look::of(state);
        let fitted = |width: f32, height: f32| {
            size(fit(width, room.width, 96.), fit(height, room.height, 80.))
        };
        match state.step {
            Step::Browser => import_preview(state, look, fitted(760., 560.)).into_any_element(),
            Step::Material => living(
                state,
                look,
                fitted(780., 580.),
                HOME,
                Page::Editorial {
                    kicker: state.space_name().to_uppercase(),
                    title: "Built to stay fast and stay yours.",
                    links: true,
                },
            )
            .into_any_element(),
            Step::Agents => field_preview(state, look, fitted(780., 570.)).into_any_element(),
            Step::Passwords => vault_preview(state, look, fitted(760., 550.)).into_any_element(),
            Step::Cli => {
                terminal_preview(state, self.mono(), fit(720., room.width, 96.)).into_any_element()
            }
            Step::Welcome | Step::Woven => div().into_any_element(),
        }
    }
}

fn fit(want: f32, room: f32, margin: f32) -> f32 {
    want.min(room - margin).max(want * 0.6)
}

fn alpha(color: u32, a: f32) -> u32 {
    (color & 0xFFFFFF00) | ((a.clamp(0., 1.) * 255.).round() as u32)
}

fn faint(color: u32) -> u32 {
    alpha(color, WATERMARK)
}

fn cast(color: u32, y: f32, blur: f32) -> BoxShadow {
    BoxShadow {
        color: rgba(color).into(),
        offset: point(px(0.), px(y)),
        blur_radius: px(blur),
        spread_radius: px(0.),
        inset: false,
    }
}

fn ring(color: u32, spread: f32) -> BoxShadow {
    BoxShadow {
        color: rgba(color).into(),
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(spread),
        inset: false,
    }
}

fn highlight(color: u32) -> BoxShadow {
    BoxShadow {
        color: rgba(color).into(),
        offset: point(px(0.), px(1.)),
        blur_radius: px(0.),
        spread_radius: px(0.),
        inset: true,
    }
}

fn glow(color: u32, blur: f32, spread: f32) -> Div {
    div().absolute().size(px(1.)).shadow(vec![BoxShadow {
        color: rgba(color).into(),
        offset: point(px(0.), px(0.)),
        blur_radius: px(blur),
        spread_radius: px(spread),
        inset: false,
    }])
}

fn display(size: f32, line: f32) -> Div {
    div()
        .font_family(DISPLAY)
        .font_weight(FontWeight::MEDIUM)
        .text_size(px(size))
        .line_height(px(line))
}

fn lede(p: &Palette, size: f32) -> Div {
    div()
        .text_size(px(size))
        .line_height(px(size * 1.58))
        .text_color(rgba(p.ink2))
}

fn kicker(p: &Palette, words: &'static str) -> Div {
    div()
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgba(p.ink3))
        .child(said(words))
}

fn cue(p: &Palette, words: &'static str) -> Div {
    div()
        .flex_none()
        .text_size(px(12.))
        .text_color(rgba(p.ink3))
        .whitespace_nowrap()
        .child(said(words))
}

fn sub_text(p: &Palette, words: impl Into<SharedString>) -> Div {
    div()
        .mt(px(1.))
        .text_size(px(12.))
        .line_height(px(17.))
        .text_color(rgba(p.ink3))
        .child(said(words))
}

fn arrow(path: &'static str, side: f32, color: u32) -> Svg {
    svg()
        .path(path)
        .flex_none()
        .size(px(side))
        .text_color(rgba(color))
}

fn knot(color: u32, side: f32) -> Svg {
    let path = match side {
        side if side < 24. => "brand/knot-32.svg",
        _ => "brand/knot.svg",
    };
    svg()
        .path(path)
        .flex_none()
        .size(px(side))
        .text_color(rgba(color))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Primary,
    Plain,
    Ghost,
    Small,
}

fn button(p: &'static Palette, id: impl Into<gpui::ElementId>, kind: Kind) -> Stateful<Div> {
    let (height, pad, size) = match kind {
        Kind::Small => (30., 12., 12.),
        Kind::Ghost => (BUTTON, 10., 13.5),
        Kind::Primary | Kind::Plain => (BUTTON, 18., 13.5),
    };
    let button = div()
        .id(id)
        .flex_none()
        .h(px(height))
        .px(px(pad))
        .flex()
        .items_center()
        .justify_center()
        .gap(px(7.))
        .rounded_full()
        .border_1()
        .text_size(px(size))
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap();
    match kind {
        Kind::Primary => button
            .bg(rgba(p.button))
            .border_color(rgba(p.button))
            .text_color(rgba(p.button_ink))
            .shadow(vec![cast(p.shade, 8., 22.)]),
        Kind::Plain | Kind::Small => button
            .bg(rgba(p.raised))
            .border_color(rgba(p.hair2))
            .text_color(rgba(p.ink))
            .hover(|button| button.bg(rgba(p.card_on))),
        Kind::Ghost => button
            .border_color(gpui::transparent_black())
            .text_color(rgba(p.ink2))
            .hover(|button| button.text_color(rgba(p.ink))),
    }
}

fn group(p: &Palette) -> Div {
    div()
        .p(px(6.))
        .flex()
        .flex_col()
        .gap(px(2.))
        .rounded(px(16.))
        .bg(rgba(p.raised))
        .border_1()
        .border_color(rgba(p.hair))
        .shadow(vec![cast(alpha(p.ink, 0.03), 1., 2.)])
}

fn row(p: &Palette, on: bool) -> Div {
    div()
        .min_h(px(44.))
        .px(px(12.))
        .py(px(8.))
        .flex()
        .items_center()
        .gap(px(11.))
        .rounded(px(11.))
        .border_1()
        .text_size(px(13.5))
        .text_color(rgba(p.ink))
        .border_color(rgba(if on { p.hair2 } else { 0 }))
        .when(on, |row| row.bg(rgba(p.canvas)))
}

fn card_btn(p: &Palette, on: bool) -> Div {
    div()
        .px(px(16.))
        .py(px(15.))
        .flex()
        .flex_col()
        .gap(px(7.))
        .rounded(px(16.))
        .border_1()
        .text_color(rgba(p.ink))
        .map(|card| match on {
            true => card
                .bg(rgba(p.card_on))
                .border_color(rgba(p.ink))
                .shadow(vec![ring(p.ink, 1.), cast(p.lift, 10., 26.)]),
            false => card
                .bg(rgba(p.raised))
                .border_color(rgba(p.hair))
                .shadow(vec![cast(alpha(p.ink, 0.03), 1., 2.)]),
        })
}

fn field(p: &Palette) -> Div {
    div()
        .h(px(FIELD))
        .px(px(14.))
        .flex()
        .items_center()
        .rounded(px(12.))
        .bg(rgba(p.input))
        .border_1()
        .border_color(rgba(p.hair2))
        .text_size(px(14.))
        .text_color(rgba(p.ink))
}

fn switch(p: &Palette, on: bool) -> Div {
    let knob = 16.;
    let inset = (SWITCH_HEIGHT - knob) / 2.;
    div()
        .flex_none()
        .relative()
        .w(px(SWITCH_WIDTH))
        .h(px(SWITCH_HEIGHT))
        .rounded_full()
        .bg(rgba(if on { p.ink } else { alpha(p.ink, 0.16) }))
        .child(
            div()
                .absolute()
                .top(px(inset))
                .left(px(match on {
                    true => SWITCH_WIDTH - knob - inset,
                    false => inset,
                }))
                .size(px(knob))
                .rounded_full()
                .bg(rgba(0xFFFFFFFF))
                .shadow(vec![cast(0x0000002E, 1., 3.)]),
        )
}

fn check(p: &Palette) -> Div {
    div()
        .flex_none()
        .size(px(CHECK))
        .rounded_full()
        .bg(rgba(p.ink))
        .flex()
        .items_center()
        .justify_center()
        .child(arrow("icons/check.svg", 13., p.button_ink))
}

fn kbd(p: &Palette, mono: SharedString, keys: impl Into<SharedString>) -> Div {
    div()
        .flex_none()
        .px(px(7.))
        .py(px(3.))
        .rounded(px(6.))
        .bg(rgba(p.seg))
        .border_1()
        .border_color(rgba(p.hair))
        .font_family(mono)
        .text_size(px(11.))
        .text_color(rgba(p.ink2))
        .whitespace_nowrap()
        .child(said(keys))
}

enum Mark<'a> {
    Letter(&'a str, f32),
    Text(String, f32),
    Icon(&'static str, f32),
}

fn badge(color: u32, side: f32, radius: f32, mark: Mark) -> Div {
    let tile = div()
        .flex_none()
        .size(px(side))
        .rounded(px(radius))
        .bg(rgba(color))
        .flex()
        .items_center()
        .justify_center()
        .text_color(rgba(0xFFFFFFFF))
        .font_weight(FontWeight::BOLD);
    match mark {
        Mark::Letter(letter, size) => tile.text_size(px(size)).child(letter.to_string()),
        Mark::Text(letter, size) => tile.text_size(px(size)).child(letter),
        Mark::Icon(path, size) => tile.child(arrow(path, size, 0xFFFFFFFF)),
    }
}

fn brand(p: &Palette, big: bool) -> Div {
    let (mark, size) = match big {
        true => (22., 18.),
        false => (20., 16.),
    };
    div()
        .flex()
        .items_center()
        .gap(px(9.))
        .child(knot(p.ink, mark))
        .child(display(size, size + 4.).child(said("woven")))
}

fn progress(p: &Palette, step: Step, mono: SharedString) -> Div {
    let at = step.index();
    div()
        .flex()
        .items_center()
        .gap(px(5.))
        .children(Step::ALL.iter().map(|each| {
            let index = each.index();
            div()
                .w(px(if index == at { 28. } else { 16. }))
                .h(px(2.5))
                .rounded_full()
                .bg(rgba(match index {
                    index if index == at => p.ink,
                    index if index < at => p.done,
                    _ => p.track,
                }))
        }))
        .child(
            div()
                .ml(px(8.))
                .font_family(mono)
                .text_size(px(11.))
                .text_color(rgba(p.ink3))
                .child(said(step.count())),
        )
}

fn rail_top(p: &Palette, step: Step, mono: SharedString, big: bool) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .child(brand(p, big))
        .child(progress(p, step, mono))
}

fn grid(color: u32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
            let mask = |x: f32, y: f32| {
                let dx = (x - width / 2.) / (width * 0.4);
                let dy = (y - height / 2.) / (height * 0.4);
                let d = (dx * dx + dy * dy).sqrt();
                (1. - (d - 0.35) / 0.65).clamp(0., 1.)
            };
            let segment = 32.;
            let mut paint = |x: f32, y: f32, w: f32, h: f32, at: (f32, f32)| {
                let a = 0.032 * mask(at.0, at.1);
                if a * 255. >= 1. {
                    window.paint_quad(fill(
                        gpui::Bounds::new(bounds.origin + point(px(x), px(y)), size(px(w), px(h))),
                        rgba(alpha(color, a)),
                    ));
                }
            };
            let mut x = 0.;
            while x < width {
                let mut y = 0.;
                while y < height {
                    paint(x, y, 1., segment, (x, y + segment / 2.));
                    y += segment;
                }
                x += GRID;
            }
            let mut y = 0.;
            while y < height {
                let mut x = 0.;
                while x < width {
                    paint(x, y, segment, 1., (x + segment / 2., y));
                    x += segment;
                }
                y += GRID;
            }
        },
    )
    .absolute()
    .size_full()
}

fn stage(p: &Palette) -> Div {
    let line = match p.dark() {
        true => 0xF3F0E8FF,
        false => 0x161618FF,
    };
    div()
        .flex_1()
        .h_full()
        .relative()
        .overflow_hidden()
        .bg(rgba(p.stage))
        .child(
            glow(p.glow, 320., 160.)
                .left(relative(0.62))
                .top(relative(0.24)),
        )
        .child(
            glow(p.dusk, 260., 120.)
                .left(relative(0.2))
                .top(relative(0.95)),
        )
        .child(grid(line))
}

fn framed(p: &Palette, content: impl IntoElement) -> Div {
    stage(p).child(
        div()
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .child(content),
    )
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Look {
    dark: bool,
    surface: SurfaceStyle,
    pinned: bool,
    smart: bool,
    os: HostOs,
}

impl Look {
    fn of(state: &OnboardingState) -> Look {
        Look {
            dark: state.dark(),
            surface: state.surface,
            pinned: state.sidebar == SidebarMode::Pinned,
            smart: state.address == AddressPill::Smart,
            os: state.os(),
        }
    }

    fn ink(self) -> u32 {
        match self.dark {
            true => 0xF3F4F6FF,
            false => 0x161618FF,
        }
    }

    fn soft(self, a: f32) -> u32 {
        match self.dark {
            true => alpha(0xFFFFFFFF, a),
            false => alpha(0x161618FF, a),
        }
    }

    fn page_ink(self, a: f32) -> u32 {
        match self.dark {
            true => alpha(0xF3F0E8FF, a),
            false => alpha(0x161618FF, a),
        }
    }

    fn page(self) -> u32 {
        match self.dark {
            true => 0x0F1115FF,
            false => 0xFFFFFFFF,
        }
    }

    fn glass(self) -> Background {
        match (self.surface, self.dark) {
            (SurfaceStyle::Glass, false) => linear_gradient(
                155.,
                linear_color_stop(rgba(0xFCFCFDE0), 0.),
                linear_color_stop(rgba(0xF4F5F8D1), 1.),
            ),
            (SurfaceStyle::Glass, true) => linear_gradient(
                155.,
                linear_color_stop(rgba(0x20232CDB), 0.),
                linear_color_stop(rgba(0x13151BD6), 1.),
            ),
            (SurfaceStyle::Solid, false) => rgba(0xF4F5F8FF).into(),
            (SurfaceStyle::Solid, true) => rgba(0x191B21FF).into(),
        }
    }

    fn glass_shadows(self, lift: f32) -> Vec<BoxShadow> {
        match self.dark {
            true => vec![
                highlight(0xFFFFFF29),
                ring(0xFFFFFF1F, 0.5),
                cast(0x0000008C, lift, lift * 2.4),
            ],
            false => vec![
                highlight(0xFFFFFFF2),
                ring(0x1616181C, 0.5),
                cast(0x16161821, lift, lift * 2.4),
            ],
        }
    }
}

fn bwin(look: Look, room: gpui::Size<f32>) -> Div {
    div()
        .relative()
        .flex_none()
        .w(px(room.width))
        .h(px(room.height))
        .rounded(px(20.))
        .overflow_hidden()
        .bg(rgba(look.page()))
        .text_color(rgba(look.ink()))
        .shadow(match look.dark {
            true => vec![ring(0xFFFFFF24, 0.5), cast(0x16161857, 38., 92.)],
            false => vec![
                ring(0x16161824, 0.5),
                cast(0x1616182E, 34., 84.),
                cast(0x16161817, 10., 26.),
            ],
        })
}

fn whisper(look: Look, host: &'static str) -> Div {
    let pill = match look.smart {
        true => div()
            .h(px(22.))
            .px(px(12.))
            .flex()
            .items_center()
            .rounded_full()
            .text_size(px(11.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgba(look.soft(if look.dark { 0.76 } else { 0.70 })))
            .bg(rgba(if look.dark { 0x1C1F26DB } else { 0xFCFCFDE0 }))
            .shadow(look.glass_shadows(6.))
            .child(said(host)),
        false => div()
            .mt(px(8.))
            .w(px(40.))
            .h(px(5.))
            .rounded_full()
            .bg(rgba(look.soft(0.22))),
    };
    div()
        .absolute()
        .top(px(12.))
        .left_0()
        .right_0()
        .flex()
        .justify_center()
        .child(pill)
}

struct Fav {
    name: String,
    shown: f32,
}

fn sheet(look: Look, spaces: Div, favorites: Vec<Fav>, tabs: Vec<(String, f32)>) -> Div {
    let favorite = |fav: Option<&Fav>| {
        let well = div()
            .flex_1()
            .min_w_0()
            .h(px(32.))
            .px(px(9.))
            .flex()
            .items_center()
            .gap(px(7.))
            .rounded(px(9.))
            .bg(rgba(look.soft(if look.dark { 0.06 } else { 0.045 })))
            .text_size(px(11.5))
            .font_weight(FontWeight::MEDIUM);
        match fav {
            Some(fav) => {
                let (letter, color) = mark_of(&fav.name);
                arrive(
                    well.child(badge(color, 15., 4., Mark::Text(letter, 8.5)))
                        .child(div().truncate().child(said(fav.name.clone()))),
                    fav.shown,
                )
            }
            None => well,
        }
    };
    let pair = |first: Option<&Fav>, second: Option<&Fav>| {
        div()
            .flex()
            .gap(px(5.))
            .child(favorite(first))
            .child(favorite(second))
    };
    let tab = |(at, (title, shown)): (usize, (String, f32))| {
        let on = at == 0;
        arrive(
            div()
                .h(px(29.))
                .px(px(8.))
                .flex()
                .items_center()
                .gap(px(7.))
                .rounded(px(8.))
                .text_size(px(11.5))
                .text_color(rgba(if on { look.ink() } else { look.soft(0.68) }))
                .when(on, |cell| {
                    cell.font_weight(FontWeight::MEDIUM)
                        .bg(rgba(if look.dark { 0xFFFFFF1F } else { 0xFFFFFFFF }))
                        .shadow(match look.dark {
                            true => vec![highlight(0xFFFFFF26)],
                            false => vec![cast(0x16161814, 1., 3.), ring(0x1616180F, 0.5)],
                        })
                })
                .child(
                    div()
                        .flex_none()
                        .size(px(12.))
                        .rounded(px(3.))
                        .bg(rgba(match on {
                            true => look.ink(),
                            false => look.soft(if look.dark { 0.20 } else { 0.15 }),
                        })),
                )
                .child(div().truncate().child(said(title))),
            shown,
        )
    };
    let footer_icons = |first: &'static str, second: &'static str| {
        div()
            .flex()
            .gap(px(8.))
            .child(arrow(first, 13., look.soft(0.45)))
            .child(arrow(second, 13., look.soft(0.45)))
    };
    let placed = match look.pinned {
        true => div()
            .absolute()
            .left_0()
            .top_0()
            .bottom_0()
            .border_r_1()
            .border_color(rgba(look.soft(0.08))),
        false => div()
            .absolute()
            .left(px(12.))
            .top(px(12.))
            .bottom(px(12.))
            .rounded(px(18.))
            .shadow(look.glass_shadows(18.)),
    };
    placed
        .w(px(236.))
        .pt(px(11.))
        .px(px(9.))
        .pb(px(9.))
        .flex()
        .flex_col()
        .gap(px(4.))
        .bg(look.glass())
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .px(px(4.))
                .py(px(2.))
                .child(
                    div().flex().gap(px(6.)).children(
                        [0xFF5F57FF, 0xFEBC2EFF, 0x28C840FF]
                            .map(|color| div().size(px(9.5)).rounded_full().bg(rgba(color))),
                    ),
                )
                .child(arrow(
                    "icons/panel-left.svg",
                    12.,
                    look.soft(if look.dark { 0.42 } else { 0.40 }),
                )),
        )
        .child(spaces)
        .child(
            div()
                .my(px(4.))
                .flex()
                .flex_col()
                .gap(px(5.))
                .child(pair(favorites.first(), favorites.get(1)))
                .child(pair(favorites.get(2), favorites.get(3))),
        )
        .child(
            div()
                .mx(px(4.))
                .my(px(4.))
                .h(px(0.5))
                .bg(rgba(look.soft(0.08))),
        )
        .child(
            div()
                .h(px(29.))
                .px(px(8.))
                .flex()
                .items_center()
                .justify_between()
                .text_size(px(11.5))
                .text_color(rgba(look.soft(0.40)))
                .child(said("+ New Tab"))
                .child(div().text_size(px(9.5)).child(said(look.os.chord("T")))),
        )
        .children(tabs.into_iter().enumerate().map(tab))
        .child(div().flex_1())
        .child(
            div()
                .border_t(px(0.5))
                .border_color(rgba(look.soft(0.09)))
                .pt(px(7.))
                .px(px(2.))
                .flex()
                .items_center()
                .justify_between()
                .child(footer_icons("icons/download.svg", "icons/clock.svg"))
                .child(
                    div()
                        .relative()
                        .w(px(52.))
                        .h(px(3.5))
                        .rounded_full()
                        .bg(rgba(look.soft(0.12)))
                        .child(
                            div()
                                .absolute()
                                .left(px(9.4))
                                .top_0()
                                .bottom_0()
                                .w(px(14.6))
                                .rounded_full()
                                .bg(rgba(look.soft(0.45))),
                        ),
                )
                .child(footer_icons("icons/grid-2x2.svg", "icons/settings.svg")),
        )
}

fn space_pill(look: Look, name: impl Into<SharedString>) -> Div {
    div()
        .flex_none()
        .px(px(8.))
        .py(px(2.))
        .rounded(px(6.))
        .bg(rgba(look.soft(if look.dark { 0.09 } else { 0.06 })))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgba(look.ink()))
        .child(said(format!("{} ▾", name.into())))
}

fn spaces_row(look: Look) -> Div {
    div()
        .flex()
        .items_center()
        .justify_center()
        .gap(px(5.))
        .pt(px(3.))
        .px(px(4.))
        .pb(px(6.))
        .text_size(px(11.))
        .text_color(rgba(look.soft(0.40)))
        .whitespace_nowrap()
        .overflow_hidden()
}

enum Page {
    Editorial {
        kicker: String,
        title: &'static str,
        links: bool,
    },
}

fn living(
    state: &OnboardingState,
    look: Look,
    room: gpui::Size<f32>,
    host: &'static str,
    page: Page,
) -> Div {
    let Page::Editorial {
        kicker,
        title,
        links,
    } = page;
    let favorites = (state.kept_favorites().into_iter().take(4))
        .map(|name| Fav {
            name: name.into(),
            shown: 1.,
        })
        .collect();
    let tabs = SEED_TABS.iter().map(|tab| (tab.to_string(), 1.)).collect();
    let card = |label: &'static str, value: &'static str| {
        div()
            .flex_1()
            .px(px(16.))
            .py(px(14.))
            .rounded(px(12.))
            .bg(rgba(if look.dark { 0xFFFFFF0A } else { 0xF3F0E8FF }))
            .border_1()
            .border_color(rgba(if look.dark { 0xFFFFFF14 } else { 0x16161812 }))
            .child(
                div()
                    .mb(px(4.))
                    .text_size(px(10.5))
                    .text_color(rgba(look.page_ink(if look.dark { 0.44 } else { 0.46 })))
                    .child(said(label)),
            )
            .child(
                div()
                    .text_size(px(13.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(rgba(look.page_ink(1.)))
                    .child(said(value)),
            )
    };
    bwin(look, room)
        .child(
            div()
                .h(px(46.))
                .px(px(22.))
                .flex()
                .items_center()
                .justify_end()
                .gap(px(16.))
                .border_b_1()
                .border_color(rgba(look.soft(if look.dark { 0.08 } else { 0.07 })))
                .text_size(px(11.5))
                .text_color(rgba(look.page_ink(if look.dark { 0.44 } else { 0.46 })))
                .when(links, |bar| {
                    bar.child(said("Download"))
                        .child(said("Changelog"))
                        .child(said("Source"))
                }),
        )
        .child(
            glow(
                match look.dark {
                    true => 0x94A3B829,
                    false => 0xEADAC38C,
                },
                150.,
                70.,
            )
            .left(px(110.))
            .top(px(250.)),
        )
        .child(
            div()
                .pt(px(46.))
                .pr(px(48.))
                .pl(px(276.))
                .child(
                    div()
                        .mb(px(10.))
                        .text_size(px(10.5))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgba(look.page_ink(if look.dark { 0.44 } else { 0.46 })))
                        .child(said(kicker)),
                )
                .child(
                    display(HEADLINE, 37.)
                        .mb(px(14.))
                        .max_w(px(440.))
                        .text_color(rgba(look.page_ink(1.)))
                        .child(said(title)),
                )
                .child(
                    div()
                        .mb(px(24.))
                        .max_w(px(430.))
                        .text_size(px(13.5))
                        .line_height(px(22.7))
                        .text_color(rgba(look.page_ink(if look.dark { 0.66 } else { 0.64 })))
                        .child(said(
                            "Full-bleed pages, Spaces that keep every project cleanly separated, and your own AI agents working in real tabs you can watch or take over at any moment.",
                        )),
                )
                .child(
                    div()
                        .max_w(px(430.))
                        .flex()
                        .gap(px(12.))
                        .child(card("Privacy", "Zero tracking, GPL-3.0"))
                        .child(card("Engine", "Native Rust UI + Chromium")),
                ),
        )
        .child(sheet(
            look,
            spaces_row(look).child(space_pill(look, state.space_name().to_string())),
            favorites,
            tabs,
        ))
        .child(whisper(look, host))
}

fn arrive(element: Div, t: f32) -> Div {
    element
        .relative()
        .top(px((1. - spring(t)) * 10.))
        .opacity(t.clamp(0., 1.))
}

fn import_preview(state: &OnboardingState, look: Look, room: gpui::Size<f32>) -> Div {
    let phase = state.import;
    let idle = phase == ImportPhase::Idle;
    let kept = state.kept_favorites();
    let mut favorites: Vec<Fav> = (kept.iter().take(3).enumerate())
        .map(|(at, name)| Fav {
            name: (*name).into(),
            shown: phase.reveal(at, 6),
        })
        .collect();
    if !idle {
        favorites.push(Fav {
            name: "Add".into(),
            shown: phase.reveal(3, 6),
        });
    }
    let favorites = match idle {
        true => Vec::new(),
        false => favorites,
    };
    let brought = state.brought.as_ref();
    let tabs: Vec<(String, f32)> = match idle {
        true => Vec::new(),
        false => {
            let named: Vec<String> = brought
                .map(|brought| brought.tabs.iter().take(3).cloned().collect())
                .filter(|tabs: &Vec<String>| !tabs.is_empty())
                .unwrap_or_else(|| SEED_TABS.iter().map(|tab| tab.to_string()).collect());
            (named.into_iter().enumerate())
                .map(|(at, title)| (title, phase.reveal(4 + at, 7)))
                .collect()
        }
    };
    let names: Vec<String> = match brought {
        Some(brought) if !brought.spaces.is_empty() => brought
            .spaces
            .iter()
            .map(|space| space.name.clone())
            .collect(),
        _ => vec![state.space_name().to_string()],
    };
    let spaces = {
        let row = spaces_row(look);
        let current = names[0].clone();
        let row = match names.get(1) {
            Some(left) => row.child(said(left.clone())).child("·"),
            None => row,
        };
        let row = row.child(space_pill(look, current));
        match names.get(2) {
            Some(right) => row.child("·").child(said(right.clone())),
            None => row,
        }
    };
    let cards: Vec<(String, String)> = match brought {
        Some(brought) if phase == ImportPhase::Done => (brought.spaces.iter().take(4))
            .map(|space| {
                (
                    space.name.clone(),
                    format!("{} pins · {} tabs", space.pins, space.tabs),
                )
            })
            .collect(),
        _ => (state
            .profiles(state.browser)
            .unwrap_or_default()
            .iter()
            .take(4))
        .map(|profile| (profile.clone(), "Profile".to_string()))
        .collect(),
    };
    let kicker_words = match (cards.is_empty(), phase) {
        (true, _) => format!("{} isn't on this machine", state.browser.name()),
        (false, ImportPhase::Done) => format!("Imported · {} Spaces", cards.len()),
        (false, _) => format!("Ready to import · {} profiles", cards.len()),
    };
    let card = |(at, (name, sub)): (usize, (String, String))| {
        let on = at == 0;
        div()
            .w(px(((room.width - 278. - 44. - 10.) / 2.).max(80.)))
            .px(px(16.))
            .py(px(14.))
            .rounded(px(14.))
            .border_1()
            .bg(rgba(match (look.dark, on) {
                (true, _) => 0xFFFFFF0A,
                (false, true) => 0xF3F0E8FF,
                (false, false) => 0xFBF9F4FF,
            }))
            .border_color(rgba(match on {
                true => look.page_ink(1.),
                false => look.page_ink(0.09),
            }))
            .child(
                div()
                    .text_size(px(13.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .truncate()
                    .child(said(name)),
            )
            .child(
                div()
                    .mt(px(3.))
                    .text_size(px(11.5))
                    .text_color(rgba(look.page_ink(0.55)))
                    .child(said(sub)),
            )
    };
    let status = match phase {
        ImportPhase::Idle => "~1.2s".to_string(),
        ImportPhase::Importing { progress } => format!("{}%", (progress * 100.).round() as u32),
        ImportPhase::Done => "done".to_string(),
    };
    bwin(look, room)
        .child(
            div()
                .pt(px(64.))
                .pr(px(44.))
                .pl(px(278.))
                .child(
                    div()
                        .mb(px(10.))
                        .text_size(px(11.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgba(look.page_ink(0.46)))
                        .child(said(kicker_words.to_uppercase())),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(10.))
                        .children(cards.into_iter().enumerate().map(card)),
                )
                .child(
                    div()
                        .mt(px(16.))
                        .px(px(14.))
                        .py(px(12.))
                        .rounded(px(12.))
                        .bg(rgba(if look.dark { 0xFFFFFF0A } else { 0xFBF9F4FF }))
                        .border_1()
                        .border_color(rgba(look.page_ink(0.08)))
                        .flex()
                        .items_center()
                        .justify_between()
                        .text_size(px(12.))
                        .text_color(rgba(look.page_ink(0.65)))
                        .child(said(format!(
                            "Local import only · {} stays untouched",
                            state.browser.name()
                        )))
                        .child(div().text_size(px(11.)).child(said(status))),
                ),
        )
        .child(sheet(look, spaces, favorites, tabs).when(idle, |sheet| {
            sheet.child(
                div()
                    .absolute()
                    .left(px(17.))
                    .top(px(170.))
                    .text_size(px(11.5))
                    .text_color(rgba(look.soft(0.46)))
                    .child(said("Your Spaces and tabs arrive here")),
            )
        }))
        .child(whisper(look, HOME))
}

fn field_preview(state: &OnboardingState, look: Look, room: gpui::Size<f32>) -> Div {
    let os = state.os();
    let models = state.models();
    let dark = look.dark;
    let soft = |a: f32| look.soft(a);
    let ask = div()
        .w(px(540.))
        .h(px(50.))
        .pl(px(18.))
        .pr(px(8.))
        .flex()
        .items_center()
        .gap(px(10.))
        .rounded(px(25.))
        .bg(match dark {
            true => linear_gradient(
                155.,
                linear_color_stop(rgba(0x262932F0), 0.),
                linear_color_stop(rgba(0x1A1C22E0), 1.),
            ),
            false => linear_gradient(
                155.,
                linear_color_stop(rgba(0xFFFFFFF0), 0.),
                linear_color_stop(rgba(0xF7F6F2E0), 1.),
            ),
        })
        .shadow(look.glass_shadows(18.))
        .child(arrow("icons/search.svg", 14., soft(0.48)))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(13.5))
                .text_color(rgba(match models.is_empty() {
                    true => soft(0.46),
                    false => look.ink(),
                }))
                .child(said(match models.is_empty() {
                    true => "Connect a provider to ask",
                    false => "Ask about this page, or anything",
                })),
        )
        .child(
            div()
                .px(px(6.))
                .py(px(3.))
                .rounded(px(6.))
                .bg(rgba(soft(0.06)))
                .text_size(px(10.))
                .text_color(rgba(soft(0.48)))
                .child(said("Tab")),
        )
        .child(
            div()
                .h(px(30.))
                .p(px(3.))
                .rounded(px(15.))
                .bg(rgba(soft(0.06)))
                .flex()
                .items_center()
                .gap(px(2.))
                .text_size(px(11.5))
                .child(
                    div()
                        .px(px(9.))
                        .text_color(rgba(soft(0.46)))
                        .child(said("Search")),
                )
                .child(
                    div()
                        .h(px(24.))
                        .px(px(10.))
                        .flex()
                        .items_center()
                        .rounded(px(12.))
                        .bg(rgba(if dark { 0x34363DFF } else { 0xFFFFFFFF }))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(rgba(look.ink()))
                        .shadow(vec![cast(0x1616181A, 1., 3.)])
                        .child(said("Ask")),
                ),
        )
        .child(
            div()
                .size(px(32.))
                .rounded_full()
                .bg(rgba(look.ink()))
                .flex()
                .items_center()
                .justify_center()
                .text_color(rgba(look.page()))
                .font_weight(FontWeight::BOLD)
                .text_size(px(13.))
                .child("↩"),
        );
    let chip = |first: bool| {
        div()
            .h(px(28.))
            .px(px(11.))
            .flex()
            .items_center()
            .gap(px(6.))
            .rounded(px(14.))
            .text_size(px(12.))
            .border(px(0.5))
            .when(first, |chip| {
                chip.bg(rgba(if dark { 0x2A2C33FF } else { 0xFFFFFFFF }))
                    .border_color(rgba(soft(0.12)))
                    .text_color(rgba(look.ink()))
                    .shadow(vec![cast(0x1616180D, 2., 6.)])
            })
            .when(!first, |chip| {
                chip.bg(rgba(if dark { 0xFFFFFF0F } else { 0xFFFFFFB8 }))
                    .border_color(rgba(soft(0.10)))
                    .text_color(rgba(soft(0.72)))
            })
    };
    let chevron = || arrow("icons/chevron-down.svg", 11., soft(0.46));
    let model_chip = match state.model {
        Some(model) => {
            let (color, mark) = model.provider.badge();
            chip(true)
                .child(badge(color, 15., 4., Mark::Icon(mark, 10.)))
                .child(said(model.label))
                .child(chevron())
        }
        None => chip(true).child(said("No model yet")).child(chevron()),
    };
    let chips = div()
        .flex()
        .gap(px(8.))
        .child(model_chip)
        .child(
            chip(false)
                .child(arrow("icons/sliders-horizontal.svg", 12., soft(0.72)))
                .child(said(state.effort.label()))
                .child(chevron()),
        )
        .child(
            chip(false)
                .child(arrow("icons/shield.svg", 14., soft(0.72)))
                .child(said("Guard"))
                .child(chevron()),
        );
    let mut menu_rows: Vec<AnyElement> = Vec::new();
    for (at, provider) in state.connected.iter().enumerate() {
        if at > 0 {
            menu_rows.push(
                div()
                    .mx(px(6.))
                    .my(px(3.))
                    .h(px(0.5))
                    .bg(rgba(soft(0.08)))
                    .into_any_element(),
            );
        }
        for model in provider.models() {
            let picked = state.model == Some(*model);
            let (color, mark) = provider.badge();
            menu_rows.push(
                div()
                    .h(px(31.))
                    .px(px(9.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .rounded(px(8.))
                    .text_size(px(12.))
                    .text_color(rgba(if picked { look.ink() } else { soft(0.72) }))
                    .when(picked, |row| {
                        row.bg(rgba(if dark { 0xFFFFFF14 } else { 0xF3F0E8FF }))
                    })
                    .child(badge(color, 16., 4., Mark::Icon(mark, 10.)))
                    .child(
                        div()
                            .flex_1()
                            .when(picked, |name| name.font_weight(FontWeight::MEDIUM))
                            .child(said(model.label)),
                    )
                    .child(match picked {
                        true => arrow("icons/check.svg", 13., look.ink()).into_any_element(),
                        false => div()
                            .text_size(px(10.5))
                            .text_color(rgba(soft(0.42)))
                            .child(said(model.cue))
                            .into_any_element(),
                    })
                    .into_any_element(),
            );
        }
    }
    if menu_rows.is_empty() {
        menu_rows.push(
            div()
                .h(px(31.))
                .px(px(9.))
                .flex()
                .items_center()
                .text_size(px(12.))
                .text_color(rgba(soft(0.46)))
                .child(said("No providers yet"))
                .into_any_element(),
        );
    }
    let menu = div()
        .mt(px(4.))
        .w(px(260.))
        .p(px(6.))
        .rounded(px(14.))
        .bg(rgba(if dark { 0x1E2026F0 } else { 0xFFFFFFF0 }))
        .border(px(0.5))
        .border_color(rgba(soft(0.11)))
        .shadow(vec![cast(
            if dark { 0x00000066 } else { 0x1616181C },
            18.,
            44.,
        )])
        .flex()
        .flex_col()
        .gap(px(2.))
        .children(menu_rows);
    bwin(look, room)
        .bg(match dark {
            true => linear_gradient(
                180.,
                linear_color_stop(rgba(0x181A20FF), 0.),
                linear_color_stop(rgba(0x0F1115FF), 1.),
            ),
            false => linear_gradient(
                180.,
                linear_color_stop(rgba(0xFFFFFFFF), 0.),
                linear_color_stop(rgba(0xF5F3EEFF), 1.),
            ),
        })
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(18.))
        .child(knot(alpha(look.ink(), 0.35), 34.))
        .child(
            div()
                .text_size(px(11.))
                .text_color(rgba(soft(0.40)))
                .child(said(format!(
                    "{} · {} ONE FIELD",
                    state.space_name().to_uppercase(),
                    os.chord("T")
                ))),
        )
        .child(ask)
        .child(chips)
        .child(menu)
        .child(
            div()
                .text_size(px(11.))
                .text_color(rgba(soft(0.40)))
                .child(said(match state.private_agents {
                    true => "Private windows · agents allowed",
                    false => "Private windows · agents off",
                })),
        )
}

fn vault_preview(state: &OnboardingState, look: Look, room: gpui::Size<f32>) -> Div {
    let os = state.os();
    let dark = look.dark;
    let soft = |a: f32| look.soft(a);
    let theme = Theme::of(dark);
    let (vault_color, vault_mark) = state.vault.badge();
    let input = |value: &'static str, strong: bool| {
        div()
            .h(px(38.))
            .px(px(12.))
            .flex()
            .items_center()
            .justify_between()
            .rounded(px(10.))
            .border(px(if strong { 1.5 } else { 1. }))
            .border_color(rgba(if strong { look.ink() } else { soft(0.14) }))
            .text_size(px(13.))
            .child(said(value))
    };
    let response = match state.agent_autofill {
        true => div()
            .px(px(14.))
            .py(px(12.))
            .flex()
            .items_center()
            .gap(px(11.))
            .rounded(px(14.))
            .bg(rgba(if dark { 0xFFFFFF0D } else { 0xF3F0E8FF }))
            .border_1()
            .border_color(rgba(soft(0.12)))
            .child(
                div()
                    .flex_none()
                    .size(px(34.))
                    .rounded(px(10.))
                    .bg(rgba(look.ink()))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(arrow("icons/key-round.svg", 18., look.page())),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(12.5))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(said(format!("Fill with {}", state.vault.short()))),
                    )
                    .child(
                        div()
                            .text_size(px(11.))
                            .text_color(rgba(soft(0.55)))
                            .child(said(format!(
                                "{} confirms · vault stays sealed",
                                capitalized(state.vault.unlock(os))
                            ))),
                    ),
            )
            .child(
                div()
                    .px(px(10.))
                    .py(px(5.))
                    .rounded_full()
                    .bg(rgba(look.ink()))
                    .text_color(rgba(look.page()))
                    .text_size(px(11.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(said("Fill")),
            ),
        false => div()
            .px(px(12.))
            .py(px(10.))
            .flex()
            .items_center()
            .gap(px(9.))
            .rounded(px(14.))
            .bg(rgba(theme.signal_glow))
            .border_1()
            .border_color(rgba(theme.signal))
            .child(
                div()
                    .flex_none()
                    .size(px(8.))
                    .rounded_full()
                    .bg(rgba(theme.signal)),
            )
            .child(
                div()
                    .flex_1()
                    .text_size(px(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(said("Agent paused · Sign in yourself, then hand back ↩")),
            ),
    };
    bwin(look, room)
        .bg(rgba(if dark { 0x16171BFF } else { 0xFBF9F4FF }))
        .flex()
        .items_center()
        .justify_center()
        .child(
            div()
                .w(px(360.))
                .p(px(28.))
                .flex()
                .flex_col()
                .gap(px(14.))
                .rounded(px(18.))
                .bg(rgba(if dark { 0x1F2126FF } else { 0xFFFFFFFF }))
                .border_1()
                .border_color(rgba(soft(0.10)))
                .shadow(vec![cast(
                    if dark { 0x00000059 } else { 0x16161817 },
                    20.,
                    52.,
                )])
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(9.))
                        .child(badge(0x5E6AD2FF, 24., 6., Mark::Letter("L", 12.)))
                        .child(
                            div()
                                .text_size(px(15.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(said("Sign in to Linear")),
                        ),
                )
                .child(input("mara@studio.example", false))
                .child(input("••••••••••••", true).child(badge(
                    vault_color,
                    20.,
                    5.,
                    Mark::Icon(vault_mark, 12.),
                )))
                .child(response)
                .child(
                    div()
                        .pt(px(2.))
                        .flex()
                        .items_center()
                        .gap(px(7.))
                        .text_size(px(11.5))
                        .text_color(rgba(soft(0.52)))
                        .child(arrow("icons/shield.svg", 14., soft(0.52)))
                        .child(said(
                            "Agent receives the logged-in tab, never the password.",
                        )),
                ),
        )
        .child(whisper(look, "linear.app"))
}

fn capitalized(words: &str) -> String {
    let mut chars = words.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

fn terminal_preview(state: &OnboardingState, mono: SharedString, width: f32) -> Div {
    let p = state.palette();
    let os = state.os();
    let ink = 0xF3F0E8FF;
    let prompt = match os {
        HostOs::Windows => "PS>",
        HostOs::MacOs | HostOs::Linux => "$",
    };
    let command = |words: String| {
        div()
            .flex()
            .gap(px(8.))
            .child(div().text_color(rgba(alpha(ink, 0.45))).child(prompt))
            .child(said(words))
    };
    let out = |words: String, a: f32| {
        div()
            .pl(px(16.))
            .text_color(rgba(alpha(ink, a)))
            .child(said(words))
    };
    let lines = state.cli_lines();
    let shown = state.visible_cli_lines().min(lines.len());
    let mut body: Vec<Div> = Vec::new();
    if state.cli != CliInstallState::Ready {
        body.push(command("woven install".into()));
        body.extend(lines.into_iter().take(shown).map(|line| out(line, 0.78)));
    }
    if !matches!(state.cli, CliInstallState::Installing { .. }) {
        body.push(command("woven status".into()).when(!body.is_empty(), |line| line.mt(px(8.))));
        body.extend(
            state
                .status_lines()
                .into_iter()
                .map(|(what, value)| out(format!("{what:<10} {value}"), 0.78)),
        );
    }
    let space = state.space_name().to_string();
    if state.cli == CliInstallState::Installed {
        body.push(command(format!("woven open https://{HOME} --space {space}")).mt(px(8.)));
        body.push(out(format!("opened a tab in {space}"), 0.55));
    }
    div()
        .w(px(width))
        .flex()
        .flex_col()
        .gap(px(14.))
        .child(
            div()
                .px(px(24.))
                .py(px(22.))
                .rounded(px(16.))
                .bg(rgba(0x161618FF))
                .text_color(rgba(ink))
                .shadow(vec![cast(0x16161838, 24., 60.)])
                .when(p.dark(), |terminal| {
                    terminal.border_1().border_color(rgba(0xF3F0E81A))
                })
                .child(
                    div()
                        .mb(px(14.))
                        .flex()
                        .items_center()
                        .justify_between()
                        .text_size(px(11.5))
                        .text_color(rgba(alpha(ink, 0.48)))
                        .child(said(format!("Terminal · {}", os.shell())))
                        .child(said(state.mcp_mode.label())),
                )
                .child(
                    div()
                        .font_family(mono.clone())
                        .text_size(px(12.5))
                        .line_height(px(23.))
                        .children(body),
                ),
        )
        .child(
            div()
                .px(px(20.))
                .py(px(16.))
                .rounded(px(16.))
                .bg(rgba(p.raised))
                .border_1()
                .border_color(rgba(p.hair))
                .text_color(rgba(p.ink))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(16.))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(
                            div()
                                .text_size(px(13.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(said("Every external action is logged")),
                        )
                        .child(sub_text(
                            p,
                            "Inspect or revoke any CLI or MCP session anytime in Settings → Activity Log.",
                        )),
                )
                .child(
                    div()
                        .flex_none()
                        .px(px(11.))
                        .py(px(5.))
                        .rounded_full()
                        .bg(rgba(p.seg))
                        .font_family(mono)
                        .text_size(px(11.))
                        .text_color(rgba(p.ink2))
                        .child(said(state.mcp_mode.label())),
                ),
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
        let viewport = window.viewport_size();
        let room = size(f32::from(viewport.width), f32::from(viewport.height));
        let body = match self.state.step {
            Step::Welcome => self.welcome(p, room, cx),
            Step::Woven => self.finale(p, cx),
            _ => {
                let stage_room = size(room.width - RAIL_WIDTH, room.height);
                div()
                    .size_full()
                    .flex()
                    .child(self.rail(p, cx))
                    .child(framed(p, self.preview(stage_room)))
            }
        };
        div()
            .id("woven-onboarding")
            .track_focus(&self.focus_handle)
            .size_full()
            .bg(rgba(p.canvas))
            .text_color(rgba(p.ink))
            .text_size(px(13.5))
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
            mono: "Menlo".into(),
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
        assert_eq!(
            Vault::OnePassword.blurb(HostOs::MacOs),
            "Touch ID unlock & autofill extension"
        );
        assert_eq!(Vault::ICloud.verb(), "Enable");
        assert_eq!(Vault::Bitwarden.verb(), "Install");
    }

    #[test]
    fn shortcuts_use_command_on_the_mac_and_ctrl_elsewhere() {
        assert_eq!(HostOs::MacOs.chord("T"), "⌘T");
        assert_eq!(HostOs::Windows.chord("T"), "Ctrl+T");
        assert_eq!(HostOs::Linux.chord("F"), "Ctrl+F");
        let titles = HostOs::MacOs.gestures().map(|gesture| gesture.title);
        assert_eq!(
            titles,
            ["One Field", "Space Sheet", "Link Peek", "Split View"]
        );
        let keys = HostOs::MacOs.gestures().map(|gesture| gesture.keys);
        assert_eq!(keys, ["⌘T · ⌘L", "⌘S", "⇧Click", "⌥Click"]);
        for os in [HostOs::Windows, HostOs::Linux] {
            for gesture in os.gestures() {
                assert!(!gesture.keys.contains('⌘') && !gesture.body.contains('⌘'));
                assert!(!gesture.keys.contains('⇧') && !gesture.keys.contains('⌥'));
            }
            assert_eq!(os.gestures()[0].keys, "Ctrl+T · Ctrl+L");
        }
    }

    #[test]
    fn the_counter_reads_like_the_blueprint() {
        assert_eq!(Step::Welcome.count(), "01 / 07");
        assert_eq!(Step::Woven.count(), "07 / 07");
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
                    mode: McpMode::ReadOnly
                }
            );
            assert!(state.cli_lines()[0].contains(os.cli_path()));
        }
    }

    #[test]
    fn external_access_starts_read_only() {
        let state = state(HostOs::MacOs);
        assert_eq!(state.mcp_mode, McpMode::ReadOnly);
        assert_eq!(
            state.status_lines()[2].1,
            "read-only (activity log enabled)"
        );
        assert_eq!(state.status_lines()[0].1, "not installed yet");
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
                WARM_CORD.ink,
                WARM_CORD.ink2,
                WARM_CORD.ink3,
                WARM_CORD.hair2,
            ),
            (
                0xF3F0E8FF, 0xFBF9F4FF, 0xEAE6DCFF, 0x161618FF, 0x161618B3, 0x16161875, 0x1616182E
            )
        );
        assert_eq!(
            (
                WARM_CHARCOAL.canvas,
                WARM_CHARCOAL.raised,
                WARM_CHARCOAL.stage,
                WARM_CHARCOAL.ink,
                WARM_CHARCOAL.input,
                WARM_CHARCOAL.card_on,
                WARM_CHARCOAL.seg_on,
            ),
            (
                0x141416FF, 0x1C1D21FF, 0x0E0F12FF, 0xF3F0E8FF, 0x1C1D21FF, 0x222328FF, 0x2A2B31FF
            )
        );
        assert_eq!(WARM_CORD.amber, crate::tokens::LIGHT.signal);
        assert_eq!(WARM_CHARCOAL.amber, crate::tokens::DARK.signal);
        assert_eq!(faint(WARM_CORD.ink), 0x1616180B);
    }

    #[test]
    fn import_runs_from_idle_through_a_staggered_fill_to_done() {
        let mut state = state(HostOs::MacOs);
        assert_eq!(state.import, ImportPhase::Idle);
        assert_eq!(state.import.reveal(0, 7), 0.);
        state.act(&OnboardingAction::Import(Browser::Chrome));
        assert_eq!(state.browser, Browser::Chrome);
        assert_eq!(state.import, ImportPhase::Importing { progress: 0. });
        assert!(state.animating());
        run(&mut state, IMPORT_TIME / 2);
        let ImportPhase::Importing { progress } = state.import else {
            panic!("{:?}", state.import);
        };
        assert!((0.4..0.6).contains(&progress), "{progress}");
        let (first, last) = (state.import.reveal(0, 7), state.import.reveal(6, 7));
        assert!(first > last, "earlier rows lead: {first} {last}");
        state.act(&OnboardingAction::ChooseBrowser(Browser::Safari));
        assert_eq!(state.browser, Browser::Chrome, "no switching mid-import");
        run(&mut state, IMPORT_TIME);
        assert_eq!(state.import, ImportPhase::Done);
        assert!(!state.animating());
        assert!((0..7).all(|at| state.import.reveal(at, 7) == 1.));
    }

    #[test]
    fn browser_cards_count_what_this_machine_has_then_what_came_over() {
        let mut state = state(HostOs::MacOs);
        assert_eq!(state.browser_cue(Browser::Safari), "Not on this machine");
        state.detected = vec![Detected {
            browser: Browser::Arc,
            profiles: vec!["Personal".into(), "Work".into()],
        }];
        assert_eq!(state.browser_cue(Browser::Arc), "2 profiles");
        state.act(&OnboardingAction::Import(Browser::Arc));
        run(&mut state, IMPORT_TIME * 2);
        state.bring(Brought {
            spaces: vec![
                BroughtSpace {
                    name: "Lab".into(),
                    pins: 3,
                    tabs: 2,
                },
                BroughtSpace {
                    name: "Home".into(),
                    pins: 1,
                    tabs: 0,
                },
            ],
            favorites: vec!["Docs".into(), "Calendar".into()],
            tabs: vec!["Notes".into()],
        });
        assert_eq!(state.browser_cue(Browser::Arc), "2 Spaces · 4 pins");
        assert_eq!(state.kept_favorites(), ["Docs", "Calendar"]);
        state.act(&OnboardingAction::KeepFavorite(1, false));
        assert_eq!(state.kept_favorites(), ["Docs"]);
        state.act(&OnboardingAction::ChooseBrowser(Browser::Chrome));
        assert_eq!(state.brought, None);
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
        state.act(&OnboardingAction::InstallVault(Vault::KeePassXc));
        state.act(&OnboardingAction::InstallVault(Vault::KeePassXc));
        state.act(&OnboardingAction::AgentAutofill(false));
        assert_eq!(state.vault, Vault::KeePassXc);
        assert_eq!(state.opened_vaults, [Vault::KeePassXc]);
        assert!(!state.agent_autofill);
        assert_eq!(
            state.summary()[2],
            ("KeePassXC".to_string(), "hands back".to_string())
        );
    }

    #[test]
    fn cli_install_streams_one_line_at_a_time_then_finishes() {
        let mut state = state(HostOs::Linux);
        assert_eq!(
            (state.cli, state.visible_cli_lines()),
            (CliInstallState::Ready, 0)
        );
        state.act(&OnboardingAction::McpMode(McpMode::Guard));
        state.act(&state.install_action());
        assert_eq!(state.cli, CliInstallState::Installing { step: 0 });
        assert_eq!(state.visible_cli_lines(), 1);
        let lines = state.cli_lines();
        assert!(lines.iter().any(|line| line.contains("Guard mode")));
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
        assert_eq!(state.status_lines()[0].1, "~/.local/bin/woven (0.4.1)");
        assert_eq!(state.summary()[3], ("CLI & MCP".into(), "guard".into()));
        let mut off = self::state(HostOs::Windows);
        off.act(&OnboardingAction::Mcp(false));
        assert!(off.cli_lines().iter().all(|line| !line.contains("socket")));
        assert!(off.cli_lines()[1].contains("user PATH"));
        assert_eq!(off.status_lines()[1].1, "off");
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
        assert_eq!(OPENAI_MODELS[0].label, "GPT-5.3-Codex");
        state.act(&OnboardingAction::Disconnect(Provider::OpenAi));
        assert_eq!(state.model, Some(ANTHROPIC_MODELS[0]));
        assert!(!state.private_agents, "private-window agents start off");
        assert_eq!(state.effort, Effort::Medium);
        state.act(&OnboardingAction::Effort(state.effort.next()));
        assert_eq!(state.effort, Effort::High);
        assert_eq!(Effort::High.next(), Effort::Low);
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

    fn has(words: &[String], expected: &str) -> bool {
        words.iter().any(|w| w == expected)
    }

    #[gpui::test]
    fn every_step_draws_in_both_themes_with_its_own_words(cx: &mut TestAppContext) {
        let (view, host, cx) = open(cx, HostOs::MacOs);
        let words = drawn(&view, cx);
        for expected in [
            "Continue",
            "Start without an account",
            "Self-hosted sync",
            "End-to-end encrypted · Open source (GPL-3.0)",
            "woven 0.4.1",
            "woven",
            "01 / 07",
            "The browser disappears when you read.",
        ] {
            assert!(has(&words, expected), "{expected}");
        }
        for appearance in [Appearance::Light, Appearance::Dark] {
            for step in Step::ALL {
                view.update(cx, |view, cx| {
                    view.act(OnboardingAction::Appearance(appearance), cx);
                    view.act(OnboardingAction::Step(step), cx);
                });
                let words = drawn(&view, cx);
                assert!(has(&words, step.title()), "{step:?}");
                assert!(has(&words, &step.count()), "{step:?}");
            }
        }
        view.update(cx, |view, cx| {
            view.act(OnboardingAction::Step(Step::Browser), cx)
        });
        let words = drawn(&view, cx);
        for expected in [
            "Import from Arc",
            "PINNED FAVORITES TO CARRY OVER",
            "Your Spaces and tabs arrive here",
            "Skip",
            "Back",
        ] {
            assert!(has(&words, expected), "{expected}");
        }
        assert!(!has(&words, SEED_TABS[1]));
        view.update(cx, |view, cx| {
            view.act(OnboardingAction::Import(Browser::Arc), cx)
        });
        view.update(cx, |view, cx| {
            view.update_state(cx, |state| run(state, IMPORT_TIME))
        });
        let words = drawn(&view, cx);
        assert!(has(&words, SEED_TABS[1]));
        assert!(has(&words, "Continue"));
        view.update(cx, |view, cx| {
            view.act(OnboardingAction::Step(Step::Material), cx)
        });
        let words = drawn(&view, cx);
        for expected in [
            "Built to stay fast and stay yours.",
            "FIRST SPACE",
            "Address pill",
        ] {
            assert!(has(&words, expected), "{expected}");
        }
        view.update(cx, |view, cx| {
            view.act(OnboardingAction::Step(Step::Agents), cx);
            view.act(OnboardingAction::Connect(Provider::OpenAi), cx);
        });
        let words = drawn(&view, cx);
        for expected in [
            "GPT-5.3-Codex",
            "Medium",
            "Ask",
            "Search",
            "Tab",
            "Add another provider…",
        ] {
            assert!(has(&words, expected), "{expected}");
        }
        view.update(cx, |view, cx| {
            view.act(OnboardingAction::Step(Step::Passwords), cx);
            view.act(OnboardingAction::AgentAutofill(false), cx);
        });
        let words = drawn(&view, cx);
        assert!(has(
            &words,
            "Agent paused · Sign in yourself, then hand back ↩"
        ));
        assert!(!has(&words, "Fill with 1Password"));
        assert!(has(&words, "Install") && has(&words, "Enable"));
        view.update(cx, |view, cx| {
            view.act(OnboardingAction::AgentAutofill(true), cx);
            view.act(OnboardingAction::InstallVault(Vault::OnePassword), cx);
        });
        let words = drawn(&view, cx);
        assert!(has(&words, "Fill with 1Password"));
        assert!(has(&words, "Opened"));
        view.update(cx, |view, cx| {
            view.act(OnboardingAction::Step(Step::Cli), cx)
        });
        let words = drawn(&view, cx);
        for expected in [
            "Copy MCP config",
            "External access default",
            "Every external action is logged",
            "Terminal · zsh",
            "woven status",
        ] {
            assert!(has(&words, expected), "{expected}");
        }
        assert_eq!(
            words
                .iter()
                .filter(|w| *w == McpMode::ReadOnly.label())
                .count(),
            3,
            "the segment, the terminal header and the logged chip"
        );
        view.update(cx, |view, cx| {
            view.act(OnboardingAction::Step(Step::Woven), cx)
        });
        let words = drawn(&view, cx);
        for expected in [
            "Enter Studio",
            "Make woven default",
            "⌘T · ⌘L",
            "Link Peek",
            "Split View",
            "Help improve woven",
            HOME,
        ] {
            assert!(has(&words, expected), "{expected}");
        }
        assert!(!view.read_with(cx, |view, _| view.state().telemetry));
        assert!(
            host.actions
                .borrow()
                .contains(&OnboardingAction::Import(Browser::Arc))
        );
    }

    #[gpui::test]
    fn the_model_menu_opens_and_picks(cx: &mut TestAppContext) {
        let (view, _, cx) = open(cx, HostOs::MacOs);
        view.update(cx, |view, cx| {
            view.act(OnboardingAction::Step(Step::Agents), cx);
            view.act(OnboardingAction::Connect(Provider::Anthropic), cx);
        });
        let haiku = |words: Vec<String>| words.iter().filter(|w| *w == "Claude Haiku 5.5").count();
        assert_eq!(haiku(drawn(&view, cx)), 1, "only the stage menu lists it");
        view.update(cx, |view, cx| {
            view.model_menu = true;
            cx.notify();
        });
        assert_eq!(haiku(drawn(&view, cx)), 2, "the rail menu lists it too");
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
        assert!(has(&words, "Enter Atelier"));
        assert!(has(&words, "Ctrl+T · Ctrl+L"));
        assert!(has(&words, "Shift+Click"));
    }
}
