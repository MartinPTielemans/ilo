use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, SystemTime};

use gpui::{
    AnyWindowHandle, App, AppContext, Bounds, ClipboardItem, Focusable, Size, Subscription,
    TitlebarOptions, WeakEntity, WindowBounds, WindowHandle, WindowOptions, px,
};
use serde_json::{Value, json};
use woven_ui::onboarding::{AddressPill, SidebarMode};
use woven_ui::onboarding::{
    Appearance, Brought, BroughtSpace, Browser, CliInstallState, Detected, FULL_HEIGHT, FULL_WIDTH,
    HEIGHT, HostOs, ImportPhase, McpMode, OnboardingAction, OnboardingConfig, OnboardingHost,
    OnboardingState, OnboardingView, Provider, Step, SyncChoice, Vault, WIDTH, surface_label,
};
use woven_ui::settings::{AddressPill as SettingsPill, Sidebar};

use crate::agents::{self, clients::Client, runner::Cli, tier::Tier};
use crate::import::{
    self,
    found::{Found, Node},
    read::{self, Tally},
    sources::{Roots, Source},
};
use crate::woven2_settings::Ui2Prefs;
use crate::{build_info, product::PRODUCT, shell, theme};

pub const WINDOW: Size<f32> = Size {
    width: FULL_WIDTH,
    height: FULL_HEIGHT,
};
pub const HELD: f32 = 0.85;
pub const HOLD_TICK: Duration = Duration::from_millis(50);
pub const CHOICES: &str = "first-run-choices.json";

pub trait Backend {
    fn set_appearance(&self, appearance: theme::Appearance, cx: &mut App);
    fn set_telemetry(&self, on: bool, cx: &mut App);
    fn is_default_browser(&self) -> bool;
    fn make_default_browser(&self, cx: &mut App);
    fn sync_sign_in(&self, cx: &mut App);
    fn self_hosted_sync(&self, cx: &mut App);
    fn open_page(&self, url: &str, cx: &mut App);
}

pub struct Shelled(pub Rc<dyn shell::Browser>);

impl Backend for Shelled {
    fn set_appearance(&self, appearance: theme::Appearance, cx: &mut App) {
        self.0.set_appearance(appearance, cx);
    }

    fn set_telemetry(&self, on: bool, cx: &mut App) {
        self.0.set_crash_reports(on, cx);
        self.0.set_daily_count(on, cx);
    }

    fn is_default_browser(&self) -> bool {
        self.0.is_default_browser()
    }

    fn make_default_browser(&self, cx: &mut App) {
        self.0.make_default_browser(cx);
    }

    fn sync_sign_in(&self, _: &mut App) {
        match self.0.account_host() {
            Some(account) => account.sign_in(),
            None => log!("browser: onboarding sync sign-in has no account here"),
        }
    }

    fn self_hosted_sync(&self, cx: &mut App) {
        self.0.settings(cx);
    }

    fn open_page(&self, url: &str, cx: &mut App) {
        self.0.open_page(url, cx);
    }
}

#[derive(Clone, Debug)]
pub struct Local {
    pub browser: Browser,
    pub source: Source,
}

impl Local {
    pub fn profiles(&self) -> usize {
        self.source.profiles.len()
    }
}

#[derive(Clone, Debug)]
pub struct Initial {
    pub config: OnboardingConfig,
    pub appearance: Appearance,
    pub local: Vec<Local>,
}

pub fn onboarding_config() -> OnboardingConfig {
    OnboardingConfig {
        os: HostOs::current(),
        version: build_info::VERSION.into(),
        mono: crate::face::MONO[0].into(),
    }
}

pub fn initial_onboarding_config(roots: &Roots) -> Initial {
    let config = onboarding_config();
    let local = local_browsers(roots, config.os);
    Initial {
        config,
        appearance: Appearance::Auto,
        local,
    }
}

pub fn local_browsers(roots: &Roots, os: HostOs) -> Vec<Local> {
    let offered = |source: &Source| {
        (os.browsers().iter().copied()).find(|browser| browser.name() == source.browser.name)
    };
    (import::importable(roots).into_iter())
        .filter_map(|source| {
            Some(Local {
                browser: offered(&source)?,
                source,
            })
        })
        .collect()
}

pub fn first_found(os: HostOs, local: &[Local]) -> Option<Browser> {
    (os.browsers().iter().copied())
        .find(|browser| local.iter().any(|each| each.browser == *browser))
}

pub fn detected(local: &[Local]) -> Vec<Detected> {
    (local.iter())
        .map(|each| Detected {
            browser: each.browser,
            profiles: (each.source.profiles.iter())
                .map(|profile| profile.name.clone())
                .collect(),
        })
        .collect()
}

fn pins(nodes: &[Node]) -> usize {
    (nodes.iter())
        .map(|node| match node {
            Node::Folder { children, .. } => pins(children),
            _ => 1,
        })
        .sum()
}

pub fn brought(found: &Found) -> Brought {
    let titled = |name: &str, url: &str| match name.trim() {
        "" => url.to_string(),
        name => name.to_string(),
    };
    Brought {
        spaces: (found.spaces.iter())
            .map(|space| BroughtSpace {
                name: space.name.clone(),
                pins: pins(&space.pinned),
                tabs: space.today.len(),
            })
            .collect(),
        favorites: (found.favorites.iter())
            .flat_map(|(_, tabs)| tabs)
            .map(|tab| titled(&tab.name, &tab.url))
            .collect(),
        tabs: (found.spaces.first().into_iter())
            .flat_map(|space| &space.today)
            .map(|tab| titled(&tab.name, &tab.url))
            .collect(),
    }
}

pub fn tier_of(mode: McpMode) -> Tier {
    match mode {
        McpMode::ReadOnly => Tier::Look,
        McpMode::Guard => Tier::Work,
        McpMode::Full => Tier::Full,
    }
}

pub fn window_size(visible: Option<Size<f32>>) -> Size<f32> {
    match visible {
        Some(room) => Size {
            width: WINDOW.width.min(room.width).max(WIDTH.min(room.width)),
            height: WINDOW.height.min(room.height).max(HEIGHT.min(room.height)),
        },
        None => WINDOW,
    }
}

pub fn theme_appearance(appearance: Appearance) -> theme::Appearance {
    match appearance {
        Appearance::Auto => theme::Appearance::Automatic,
        Appearance::Light => theme::Appearance::Light,
        Appearance::Dark => theme::Appearance::Dark,
    }
}

pub fn cli_of(provider: Provider) -> Cli {
    match provider {
        Provider::Anthropic => Cli::Claude,
        Provider::OpenAi => Cli::Codex,
    }
}

pub fn store_page(vault: Vault) -> &'static str {
    match vault {
        Vault::OnePassword => {
            "https://chromewebstore.google.com/detail/aeblfdkhhhdcdjpifhhbdiojplfjncoa"
        }
        Vault::Bitwarden => {
            "https://chromewebstore.google.com/detail/nngceckbapebfimnlniiiahkandclblb"
        }
        Vault::ICloud => {
            "https://chromewebstore.google.com/detail/pejdijmoenmkgeppbflobdenhhabjlaj"
        }
        Vault::KeePassXc => {
            "https://chromewebstore.google.com/detail/oboonakemofpalcgghocfoadofidjkkk"
        }
    }
}

pub fn held_import(phase: ImportPhase) -> ImportPhase {
    match phase {
        ImportPhase::Importing { progress } => ImportPhase::Importing {
            progress: progress.min(HELD),
        },
        ImportPhase::Done => ImportPhase::Importing { progress: HELD },
        ImportPhase::Idle => ImportPhase::Idle,
    }
}

pub fn choices(state: &OnboardingState, imported: Option<&str>, finished: bool) -> Value {
    json!({
        "sync": state.sync.map(|sync| match sync {
            SyncChoice::Email => "email",
            SyncChoice::NoAccount => "none",
            SyncChoice::SelfHosted => "self-hosted",
        }),
        "imported_from": imported,
        "appearance": state.appearance.label(),
        "surface": surface_label(state.surface),
        "sidebar": state.sidebar.label(),
        "address_pill": state.address.label(),
        "first_space": state.space_name(),
        "providers": state.connected.iter().map(|provider| provider.label()).collect::<Vec<_>>(),
        "default_model": state.model.map(|model| model.id),
        "effort": state.effort.label(),
        "favorites": state.kept_favorites(),
        "vaults_opened": state.opened_vaults.iter().map(|vault| vault.short()).collect::<Vec<_>>(),
        "private_window_agents": state.private_agents,
        "vault": state.vault.short(),
        "agent_autofill": state.agent_autofill,
        "cli": state.cli == CliInstallState::Installed,
        "local_mcp": state.mcp,
        "external_access": state.mcp_mode.label(),
        "telemetry": state.telemetry,
        "default_browser": state.made_default,
        "finished": finished,
    })
}

pub fn ui2_prefs_of(state: &OnboardingState, kept: Ui2Prefs) -> Ui2Prefs {
    Ui2Prefs {
        surface: state.surface,
        sidebar: match state.sidebar {
            SidebarMode::AutoHide => Sidebar::AutoHide,
            SidebarMode::Pinned => Sidebar::Pinned,
        },
        address_pill: match state.address {
            AddressPill::Smart => SettingsPill::Smart,
            AddressPill::Minimal => SettingsPill::Minimal,
        },
        ..kept
    }
}

pub fn choices_file() -> PathBuf {
    PathBuf::from(crate::profile_dir()).join(CHOICES)
}

pub fn onboarded(file: &std::path::Path) -> bool {
    (std::fs::read_to_string(file).ok())
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .and_then(|saved| saved.get("finished")?.as_bool())
        .unwrap_or(false)
}

pub struct Imported {
    pub source: Source,
    pub found: Found,
    pub tally: Tally,
}

pub struct Finished {
    pub space: String,
    pub state: OnboardingState,
    pub imported: Option<Imported>,
}

type Done = Rc<dyn Fn(Finished, &mut App)>;

pub struct LiveHost {
    backend: Rc<dyn Backend>,
    file: PathBuf,
    done: Done,
    view: RefCell<WeakEntity<OnboardingView>>,
    window: Cell<Option<AnyWindowHandle>>,
    local: RefCell<Vec<Local>>,
    imported: Rc<RefCell<Option<Imported>>>,
    installing: RefCell<Option<Subscription>>,
}

impl LiveHost {
    pub fn new(
        backend: Rc<dyn Backend>,
        file: PathBuf,
        done: impl Fn(Finished, &mut App) + 'static,
    ) -> Self {
        Self {
            backend,
            file,
            done: Rc::new(done),
            view: RefCell::new(WeakEntity::new_invalid()),
            window: Cell::new(None),
            local: RefCell::new(Vec::new()),
            imported: Rc::new(RefCell::new(None)),
            installing: RefCell::new(None),
        }
    }

    pub fn attach(&self, view: WeakEntity<OnboardingView>, window: Option<AnyWindowHandle>) {
        *self.view.borrow_mut() = view;
        self.window.set(window);
    }

    pub fn imported_tally(&self) -> Option<Tally> {
        self.imported
            .borrow()
            .as_ref()
            .map(|imported| imported.tally)
    }

    pub fn detect(self: &Rc<Self>, roots: Roots, cx: &mut App) {
        let host = self.clone();
        let default = self.backend.is_default_browser();
        cx.spawn(async move |cx| {
            let os = HostOs::current();
            let local = cx
                .background_spawn(async move { local_browsers(&roots, os) })
                .await;
            for each in &local {
                log!(
                    "browser: onboarding found {} with {} profiles",
                    each.browser.name(),
                    each.profiles()
                );
            }
            let first = first_found(os, &local);
            let found = detected(&local);
            *host.local.borrow_mut() = local;
            host.change(cx, move |state| {
                state.made_default |= default;
                state.detected = found;
                if let Some(first) = first
                    && state.step == Step::Welcome
                {
                    state.browser = first;
                }
            });
        })
        .detach();
    }

    fn change(&self, cx: &mut gpui::AsyncApp, change: impl FnOnce(&mut OnboardingState)) {
        let view = self.view.borrow().clone();
        _ = view.update(cx, |view, cx| view.update_state(cx, change));
    }

    fn later(&self, cx: &mut App, change: impl FnOnce(&mut OnboardingState) + 'static) {
        let view = self.view.borrow().clone();
        cx.defer(move |cx| {
            _ = view.update(cx, |view, cx| view.update_state(cx, change));
        });
    }

    fn save(&self, state: &OnboardingState, finished: bool, cx: &mut App) {
        let imported = self.imported.borrow();
        let from = imported
            .as_ref()
            .map(|imported| imported.source.browser.name);
        let text = choices(state, from, finished).to_string();
        let file = self.file.clone();
        cx.background_spawn(async move {
            if let Some(folder) = file.parent() {
                _ = std::fs::create_dir_all(folder);
            }
            if let Err(error) = std::fs::write(&file, text) {
                log!("browser: onboarding choices not saved: {error}");
            }
        })
        .detach();
    }

    fn import(&self, browser: Browser, cx: &mut App) {
        let source = (self.local.borrow().iter())
            .find(|each| each.browser == browser)
            .map(|each| each.source.clone());
        let Some(source) = source else {
            log!(
                "browser: onboarding import found no {} here",
                browser.name()
            );
            self.later(cx, |state| state.import = ImportPhase::Idle);
            return;
        };
        let view = self.view.borrow().clone();
        let settled = Rc::new(Cell::new(false));
        let holding = (view.clone(), settled.clone());
        cx.spawn(async move |cx| {
            let (view, settled) = holding;
            while !settled.get() {
                let hold = |view: &mut OnboardingView, cx: &mut gpui::Context<OnboardingView>| {
                    view.update_state(cx, |state| state.import = held_import(state.import))
                };
                if view.update(cx, hold).is_err() {
                    break;
                }
                cx.background_executor().timer(HOLD_TICK).await;
            }
        })
        .detach();
        let imported = self.imported.clone();
        cx.spawn(async move |cx| {
            let read = cx
                .background_spawn(async move {
                    let found = read::read(&source, read::kinds(&source), SystemTime::now());
                    (source, found)
                })
                .await;
            settled.set(true);
            let phase = match read {
                (source, Ok(found)) => {
                    let tally = read::tally(&found, &source);
                    log!(
                        "browser: onboarding read {}: {tally:?}",
                        source.browser.name
                    );
                    let came = brought(&found);
                    *imported.borrow_mut() = Some(Imported {
                        source,
                        found,
                        tally,
                    });
                    _ = view.update(cx, |view, cx| {
                        view.update_state(cx, |state| state.bring(came))
                    });
                    ImportPhase::Done
                }
                (source, Err(error)) => {
                    log!(
                        "browser: onboarding couldn't read {}: {error}",
                        source.browser.name
                    );
                    ImportPhase::Idle
                }
            };
            _ = view.update(cx, |view, cx| {
                view.update_state(cx, |state| state.import = phase)
            });
        })
        .detach();
    }

    fn install_cli(&self, mcp: bool, cx: &mut App) {
        let Some(agents) = agents::global(cx) else {
            log!("browser: onboarding command line needs agents, which aren't running");
            self.later(cx, |state| state.cli = CliInstallState::Ready);
            return;
        };
        agents.update(cx, |agents, cx| {
            agents.set_other_apps(mcp, cx);
            if !agents.is_connected(Client::Command) {
                agents.connect(Client::Command, cx);
            }
        });
        let view = self.view.borrow().clone();
        let watched = cx.observe(&agents, move |agents, cx| {
            let Some(why) = agents.read(cx).failure(Client::Command) else {
                return;
            };
            log!("browser: onboarding command line not added: {why}");
            _ = view.update(cx, |view, cx| {
                view.update_state(cx, |state| state.cli = CliInstallState::Ready)
            });
        });
        *self.installing.borrow_mut() = Some(watched);
    }

    fn with_agents(
        &self,
        cx: &mut App,
        what: &str,
        change: impl FnOnce(&mut agents::Agents, &mut gpui::Context<agents::Agents>),
    ) {
        match agents::global(cx) {
            Some(agents) => agents.update(cx, change),
            None => log!("browser: onboarding {what} needs agents, which aren't running"),
        }
    }

    fn copy_mcp_config(&self, cx: &mut App) {
        let Some(agents) = agents::global(cx) else {
            log!("browser: onboarding MCP config needs agents, which aren't running");
            return;
        };
        match agents.read(cx).setup(Client::Other) {
            Some(setup) => {
                cx.write_to_clipboard(ClipboardItem::new_string(setup));
                log!("browser: onboarding MCP config copied");
                self.later(cx, |state| state.copied = true);
            }
            None => agents.update(cx, |agents, cx| agents.connect(Client::Other, cx)),
        }
    }

    fn external_access(&self, mode: McpMode, cx: &mut App) {
        let tier = tier_of(mode);
        self.with_agents(cx, "external access", |agents, cx| {
            agents.set_others_start(tier, cx)
        });
    }

    fn finish(&self, space: &str, state: &OnboardingState, cx: &mut App) {
        let finished = Finished {
            space: space.to_string(),
            state: state.clone(),
            imported: self.imported.borrow_mut().take(),
        };
        let window = self.window.get();
        let done = self.done.clone();
        cx.defer(move |cx| {
            done(finished, cx);
            if let Some(window) = window {
                _ = window.update(cx, |_, window, _| window.remove_window());
            }
        });
    }
}

impl OnboardingHost for LiveHost {
    fn act(&self, action: &OnboardingAction, state: &OnboardingState, cx: &mut App) {
        self.save(state, matches!(action, OnboardingAction::Finish { .. }), cx);
        match action {
            OnboardingAction::Step(_)
            | OnboardingAction::StartWithoutAccount
            | OnboardingAction::ChooseBrowser(_)
            | OnboardingAction::SkipImport
            | OnboardingAction::Surface(_)
            | OnboardingAction::Sidebar(_)
            | OnboardingAction::AddressPill(_)
            | OnboardingAction::NameSpace(_)
            | OnboardingAction::AddProvider
            | OnboardingAction::DefaultModel(_)
            | OnboardingAction::PrivateAgents(_)
            | OnboardingAction::Vault(_)
            | OnboardingAction::AgentAutofill(_)
            | OnboardingAction::KeepFavorite(..)
            | OnboardingAction::Effort(_) => {}
            OnboardingAction::InstallVault(vault) => {
                log!("browser: onboarding opens the {} extension", vault.short());
                self.backend.open_page(store_page(*vault), cx);
            }
            OnboardingAction::CopyMcpConfig => self.copy_mcp_config(cx),
            OnboardingAction::McpMode(mode) => self.external_access(*mode, cx),
            OnboardingAction::SyncWithEmail(_) => self.backend.sync_sign_in(cx),
            OnboardingAction::SelfHostedSync => self.backend.self_hosted_sync(cx),
            OnboardingAction::Import(browser) => self.import(*browser, cx),
            OnboardingAction::Appearance(appearance) => self
                .backend
                .set_appearance(theme_appearance(*appearance), cx),
            OnboardingAction::Connect(provider) => {
                let cli = cli_of(*provider);
                self.with_agents(cx, "sign-in", |agents, cx| agents.sign_in(cli, cx));
            }
            OnboardingAction::Disconnect(provider) => {
                let cli = cli_of(*provider);
                self.with_agents(cx, "sign-out", |agents, cx| agents.sign_out(cli, cx));
            }
            OnboardingAction::InstallCli { mcp, mode, .. } => {
                self.install_cli(*mcp, cx);
                self.external_access(*mode, cx);
            }
            OnboardingAction::Mcp(on) => {
                let on = *on;
                self.with_agents(cx, "local MCP", |agents, cx| agents.set_other_apps(on, cx));
            }
            OnboardingAction::Telemetry(on) => self.backend.set_telemetry(*on, cx),
            OnboardingAction::MakeDefault => self.backend.make_default_browser(cx),
            OnboardingAction::Finish { space } => {
                self.external_access(state.mcp_mode, cx);
                self.finish(space, state, cx);
            }
        }
    }
}

pub fn open_onboarding_window(
    backend: Rc<dyn Backend>,
    done: impl Fn(Finished, &mut App) + 'static,
    cx: &mut App,
) -> Option<WindowHandle<OnboardingView>> {
    let host = Rc::new(LiveHost::new(backend, choices_file(), done));
    let config = OnboardingConfig {
        mono: crate::face::mono(&cx.text_system().all_font_names()).into(),
        ..onboarding_config()
    };
    _ = shell::display_text(PRODUCT, 0., 0., cx);
    let visible = (cx.primary_display()).map(|display| {
        let room = display.visible_bounds().size;
        Size {
            width: f32::from(room.width),
            height: f32::from(room.height),
        }
    });
    let fitted = window_size(visible);
    let shown = gpui::size(px(fitted.width), px(fitted.height));
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, shown, cx))),
        titlebar: Some(TitlebarOptions {
            title: None,
            appears_transparent: true,
            traffic_light_position: None,
        }),
        window_min_size: Some(gpui::size(
            px(WIDTH.min(fitted.width)),
            px(HEIGHT.min(fitted.height)),
        )),
        ..Default::default()
    };
    let opened = cx.open_window(options, |window, cx| {
        let onboarding_host: Rc<dyn OnboardingHost> = host.clone();
        cx.new(|cx| OnboardingView::new(onboarding_host, config, window, cx))
    });
    let window = match opened {
        Ok(window) => window,
        Err(error) => {
            log!("browser: onboarding window couldn't open: {error}");
            return None;
        }
    };
    let view = window.entity(cx).ok()?;
    host.attach(view.downgrade(), Some(window.into()));
    _ = window.update(cx, |view, window, cx| {
        window.focus(&view.focus_handle(cx), cx)
    });
    host.detect(Roots::system(), cx);
    log!("browser: onboarding window opened");
    Some(window)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use gpui::{Entity, TestAppContext, VisualTestContext};
    use woven_ui::onboarding::McpMode;
    use woven_ui::tokens::SurfaceStyle;

    use super::*;
    use crate::import::sources::Os;

    #[derive(Default)]
    struct Recorded {
        calls: RefCell<Vec<String>>,
    }

    impl Backend for Recorded {
        fn set_appearance(&self, appearance: theme::Appearance, _: &mut App) {
            self.calls
                .borrow_mut()
                .push(format!("appearance {appearance:?}"));
        }
        fn set_telemetry(&self, on: bool, _: &mut App) {
            self.calls.borrow_mut().push(format!("telemetry {on}"));
        }
        fn is_default_browser(&self) -> bool {
            false
        }
        fn make_default_browser(&self, _: &mut App) {
            self.calls.borrow_mut().push("make default".into());
        }
        fn sync_sign_in(&self, _: &mut App) {
            self.calls.borrow_mut().push("sync sign-in".into());
        }
        fn self_hosted_sync(&self, _: &mut App) {
            self.calls.borrow_mut().push("self-hosted sync".into());
        }
        fn open_page(&self, url: &str, _: &mut App) {
            self.calls.borrow_mut().push(format!("open {url}"));
        }
    }

    fn fixture() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src/import/fixture")
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "onboarding-host-{name}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn state() -> OnboardingState {
        OnboardingState::new(onboarding_config(), false)
    }

    type Opened<'a> = (
        Entity<OnboardingView>,
        Rc<LiveHost>,
        Rc<Recorded>,
        Rc<RefCell<Vec<String>>>,
        &'a mut VisualTestContext,
    );

    fn open<'a>(cx: &'a mut TestAppContext, file: PathBuf) -> Opened<'a> {
        let backend = Rc::new(Recorded::default());
        let finished = Rc::new(RefCell::new(Vec::new()));
        let heard = finished.clone();
        let host = Rc::new(LiveHost::new(backend.clone(), file, move |done, _| {
            heard.borrow_mut().push(done.space)
        }));
        let onboarding_host: Rc<dyn OnboardingHost> = host.clone();
        let (view, cx) = cx.add_window_view(|window, cx| {
            OnboardingView::new(onboarding_host, onboarding_config(), window, cx)
        });
        host.attach(view.downgrade(), None);
        cx.run_until_parked();
        (view, host, backend, finished, cx)
    }

    fn act(view: &Entity<OnboardingView>, action: OnboardingAction, cx: &mut VisualTestContext) {
        view.update(cx, |view, cx| view.act(action, cx));
        cx.run_until_parked();
    }

    fn saved(file: &Path) -> Value {
        serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap()
    }

    #[test]
    fn config_carries_the_real_version_and_this_os() {
        let initial = initial_onboarding_config(&Roots::under(&scratch("empty"), Os::Linux));
        assert_eq!(initial.config.version.as_ref(), build_info::VERSION);
        assert_ne!(initial.config.version.as_ref(), "2.0");
        let os = match () {
            _ if cfg!(target_os = "macos") => HostOs::MacOs,
            _ if cfg!(target_os = "windows") => HostOs::Windows,
            _ => HostOs::Linux,
        };
        assert_eq!(initial.config.os, os);
        assert_eq!(initial.appearance, Appearance::Auto);
        assert!(initial.local.is_empty());
    }

    #[test]
    fn the_window_fills_to_the_blueprint_size_and_shrinks_to_the_screen() {
        assert_eq!(window_size(None), WINDOW);
        let big = Size {
            width: 2560.,
            height: 1415.,
        };
        assert_eq!(window_size(Some(big)), WINDOW);
        let air = Size {
            width: 1440.,
            height: 875.,
        };
        assert_eq!(
            window_size(Some(air)),
            Size {
                width: 1440.,
                height: 875.
            }
        );
        let tiny = Size {
            width: 1024.,
            height: 700.,
        };
        assert_eq!(window_size(Some(tiny)), tiny);
    }

    #[test]
    fn external_access_maps_to_the_agents_tiers() {
        assert_eq!(tier_of(McpMode::ReadOnly), Tier::Look);
        assert_eq!(tier_of(McpMode::Guard), Tier::Work);
        assert_eq!(tier_of(McpMode::Full), Tier::Full);
        assert_eq!(tier_of(state().mcp_mode), Tier::Look);
    }

    #[test]
    fn detection_names_each_browsers_profiles() {
        let local = local_browsers(&Roots::under(&fixture(), Os::Mac), HostOs::MacOs);
        let found = detected(&local);
        let arc = found.iter().find(|each| each.browser == Browser::Arc);
        assert_eq!(arc.map(|arc| arc.profiles.len()), Some(2));
        let mut state = state();
        state.detected = found;
        assert_eq!(state.browser_cue(Browser::Arc), "2 profiles");
    }

    #[test]
    fn telemetry_starts_off_and_saves_off() {
        let state = state();
        assert!(!state.telemetry);
        assert!(!state.private_agents);
        let saved = choices(&state, None, false);
        assert_eq!(saved["telemetry"], false);
        assert_eq!(saved["private_window_agents"], false);
        assert_eq!(saved["finished"], false);
        assert_eq!(saved["first_space"], "Studio");
    }

    #[test]
    fn finds_this_machines_browsers_with_their_profiles() {
        let local = local_browsers(&Roots::under(&fixture(), Os::Mac), HostOs::MacOs);
        let arc = local.iter().find(|each| each.browser == Browser::Arc);
        assert_eq!(arc.map(Local::profiles), Some(2));
        assert_eq!(first_found(HostOs::MacOs, &local), Some(Browser::Arc));
        assert!(local_browsers(&Roots::under(&fixture(), Os::Mac), HostOs::Linux).is_empty());
        assert_eq!(first_found(HostOs::Linux, &[]), None);
    }

    #[test]
    fn import_holds_short_of_done_until_the_read_ends() {
        assert_eq!(held_import(ImportPhase::Idle), ImportPhase::Idle);
        assert_eq!(
            held_import(ImportPhase::Importing { progress: 0.3 }),
            ImportPhase::Importing { progress: 0.3 }
        );
        assert_eq!(
            held_import(ImportPhase::Importing { progress: 0.97 }),
            ImportPhase::Importing { progress: HELD }
        );
        assert_eq!(
            held_import(ImportPhase::Done),
            ImportPhase::Importing { progress: HELD }
        );
    }

    #[test]
    fn choices_follow_each_pick() {
        let mut state = state();
        for action in [
            OnboardingAction::StartWithoutAccount,
            OnboardingAction::Appearance(Appearance::Dark),
            OnboardingAction::Surface(SurfaceStyle::Solid),
            OnboardingAction::Sidebar(SidebarMode::Pinned),
            OnboardingAction::AddressPill(AddressPill::Minimal),
            OnboardingAction::NameSpace("Lab".into()),
            OnboardingAction::Connect(Provider::Anthropic),
            OnboardingAction::McpMode(McpMode::ReadOnly),
            OnboardingAction::Telemetry(true),
        ] {
            state.act(&action);
        }
        let saved = choices(&state, Some("Chrome"), true);
        assert_eq!(saved["sync"], "none");
        assert_eq!(saved["appearance"], Appearance::Dark.label());
        assert_eq!(saved["surface"], surface_label(SurfaceStyle::Solid));
        assert_eq!(saved["sidebar"], SidebarMode::Pinned.label());
        assert_eq!(saved["address_pill"], AddressPill::Minimal.label());
        assert_eq!(saved["first_space"], "Lab");
        let kept = Ui2Prefs {
            drag_to_split: false,
            ..Ui2Prefs::default()
        };
        let prefs = ui2_prefs_of(&state, kept.clone());
        assert_eq!(prefs.surface, SurfaceStyle::Solid);
        assert_eq!(prefs.sidebar, Sidebar::Pinned);
        assert_eq!(prefs.address_pill, SettingsPill::Minimal);
        assert_eq!(prefs.drag_to_split, kept.drag_to_split);
        assert_eq!(saved["providers"][0], Provider::Anthropic.label());
        assert!(saved["default_model"].is_string());
        assert_eq!(saved["external_access"], McpMode::ReadOnly.label());
        assert_eq!(saved["telemetry"], true);
        assert_eq!(saved["imported_from"], "Chrome");
        assert_eq!(saved["finished"], true);
    }

    #[test]
    fn maps_picks_to_the_apps_own_settings() {
        assert_eq!(
            theme_appearance(Appearance::Auto),
            theme::Appearance::Automatic
        );
        assert_eq!(theme_appearance(Appearance::Dark), theme::Appearance::Dark);
        assert_eq!(cli_of(Provider::Anthropic), Cli::Claude);
        assert_eq!(cli_of(Provider::OpenAi), Cli::Codex);
        for os in HostOs::ALL {
            for vault in os.vaults() {
                assert!(store_page(*vault).starts_with("https://chromewebstore.google.com/"));
            }
        }
    }

    #[gpui::test]
    fn each_step_reaches_the_app_and_is_saved(cx: &mut TestAppContext) {
        let file = scratch("steps").join(CHOICES);
        let (view, _, backend, finished, cx) = open(cx, file.clone());
        act(&view, OnboardingAction::StartWithoutAccount, cx);
        assert!(backend.calls.borrow().is_empty(), "no account, no call");
        assert_eq!(saved(&file)["sync"], "none");
        act(&view, OnboardingAction::Appearance(Appearance::Dark), cx);
        assert!(view.read_with(cx, |view, _| view.state().dark()));
        act(&view, OnboardingAction::Step(Step::Passwords), cx);
        act(&view, OnboardingAction::Vault(Vault::Bitwarden), cx);
        act(&view, OnboardingAction::Step(Step::Cli), cx);
        act(&view, OnboardingAction::InstallVault(Vault::Bitwarden), cx);
        act(&view, OnboardingAction::CopyMcpConfig, cx);
        act(&view, OnboardingAction::McpMode(McpMode::Full), cx);
        act(
            &view,
            OnboardingAction::InstallCli {
                path: HostOs::current().cli_path(),
                mcp: true,
                mode: McpMode::Guard,
            },
            cx,
        );
        assert_eq!(
            view.read_with(cx, |view, _| view.state().cli),
            CliInstallState::Ready,
            "no agents running, so the install goes back to its button"
        );
        act(&view, OnboardingAction::Telemetry(true), cx);
        act(&view, OnboardingAction::MakeDefault, cx);
        act(
            &view,
            OnboardingAction::SyncWithEmail("a@b.example".into()),
            cx,
        );
        act(&view, OnboardingAction::SelfHostedSync, cx);
        assert_eq!(
            *backend.calls.borrow(),
            [
                "appearance Dark".to_string(),
                format!("open {}", store_page(Vault::Bitwarden)),
                "telemetry true".into(),
                "make default".into(),
                "sync sign-in".into(),
                "self-hosted sync".into(),
            ]
        );
        assert_eq!(saved(&file)["telemetry"], true);
        assert_eq!(saved(&file)["vaults_opened"][0], "Bitwarden");
        assert_eq!(saved(&file)["external_access"], McpMode::Full.label());
        assert!(!onboarded(&file));
        act(&view, OnboardingAction::NameSpace("Lab".into()), cx);
        act(
            &view,
            OnboardingAction::Finish {
                space: "Lab".into(),
            },
            cx,
        );
        assert_eq!(*finished.borrow(), ["Lab"]);
        assert!(onboarded(&file));
        assert_eq!(saved(&file)["first_space"], "Lab");
    }

    #[gpui::test]
    fn import_reads_the_real_profile_then_finishes(cx: &mut TestAppContext) {
        let file = scratch("import").join(CHOICES);
        let (view, host, _, _, cx) = open(cx, file.clone());
        *host.local.borrow_mut() =
            local_browsers(&Roots::under(&fixture(), Os::Mac), HostOs::MacOs);
        act(&view, OnboardingAction::Import(Browser::Arc), cx);
        cx.executor().advance_clock(Duration::from_secs(5));
        cx.run_until_parked();
        assert_eq!(
            view.read_with(cx, |view, _| view.state().import),
            ImportPhase::Done
        );
        let tally = host.imported_tally().expect("read");
        assert!(tally.spaces > 0, "{tally:?}");
        let brought = view.read_with(cx, |view, _| view.state().brought.clone());
        let brought = brought.expect("the view shows what came over");
        assert_eq!(brought.spaces.len(), tally.spaces);
        act(
            &view,
            OnboardingAction::Finish {
                space: "Studio".into(),
            },
            cx,
        );
        assert_eq!(saved(&file)["imported_from"], "Arc");
    }

    #[gpui::test]
    fn import_without_that_browser_goes_back_to_idle(cx: &mut TestAppContext) {
        let (view, _, _, _, cx) = open(cx, scratch("missing").join(CHOICES));
        act(&view, OnboardingAction::Import(Browser::Firefox), cx);
        assert_eq!(
            view.read_with(cx, |view, _| view.state().import),
            ImportPhase::Idle
        );
    }
}
