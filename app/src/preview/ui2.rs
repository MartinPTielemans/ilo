use std::cell::RefCell;
use std::rc::Rc;

use browser::log;
use browser::navigator::{Navigator, Security, SpaceState, TabState, Tabs};
use gpui::{
    App, AppContext, Bounds, TitlebarOptions, WeakEntity, WindowBounds, WindowOptions, point, px,
    size,
};
use woven_ui::{
    ActivityEntry as LogLine, AgentState, AgentSummary as Agent, Answer, Handover, Move,
    SheetAction, WovenShell,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Scene {
    Rail,
    Agents,
    Handoff,
}

impl Scene {
    pub(crate) fn asked() -> Option<Scene> {
        std::env::args().find_map(|arg| match arg.as_str() {
            "--ui2" | "--ui2=rail" => Some(Scene::Rail),
            "--ui2=agents" => Some(Scene::Agents),
            "--ui2=handoff" => Some(Scene::Handoff),
            _ => None,
        })
    }

    fn agents(self) -> Vec<Agent> {
        let working = Agent {
            doing: "Comparing three flights".into(),
            tab: Some(13),
            log: vec![LogLine {
                action: "Read the page".into(),
                site: "flights.example".into(),
                refused: "".into(),
                ..Default::default()
            }],
            ..Agent::new("research", "Research", AgentState::Working)
        };
        match self {
            Scene::Rail => Vec::new(),
            Scene::Agents => vec![
                working,
                Agent {
                    doing: "Waiting for a reply".into(),
                    ..Agent::new("inbox", "Inbox", AgentState::Waiting)
                },
            ],
            Scene::Handoff => vec![
                working,
                Agent {
                    doing: "Paying for the order".into(),
                    tab: Some(14),
                    handover: Some(Handover {
                        tab: 14,
                        line: "Sign in, then hand the tab back.".into(),
                    }),
                    ..Agent::new("checkout", "Checkout", AgentState::Handoff)
                },
            ],
        }
    }
}

fn tab(id: u64, title: &str, url: &str, pinned: bool) -> TabState {
    TabState {
        id,
        title: title.into(),
        url: url.into(),
        pinned,
    }
}

pub(crate) fn tabs() -> Tabs {
    Tabs {
        spaces: vec![
            SpaceState {
                id: 1,
                name: "Home".into(),
                tabs: vec![
                    tab(10, "Mail", "https://mail.example/", true),
                    tab(11, "Calendar", "https://calendar.example/", true),
                    tab(12, "Morning news", "https://news.example/today", false),
                    tab(
                        13,
                        "Flights to Lisbon",
                        "https://flights.example/lis",
                        false,
                    ),
                    tab(14, "Checkout", "http://shop.example/cart", false),
                ],
            },
            SpaceState {
                id: 2,
                name: "Work".into(),
                tabs: vec![tab(20, "Roadmap", "https://docs.example/roadmap", true)],
            },
        ],
        space: 1,
        selected: 12,
    }
}

#[derive(Default)]
pub(crate) struct Still {
    tabs: RefCell<Tabs>,
    done: RefCell<Vec<String>>,
}

impl Still {
    pub(crate) fn new(tabs: Tabs) -> Self {
        Still {
            tabs: RefCell::new(tabs),
            done: RefCell::default(),
        }
    }

    fn did(&self, what: String) {
        log!("preview: ui2 {what}");
        self.done.borrow_mut().push(what);
    }

    pub(crate) fn take(&self) -> Vec<String> {
        self.done.take()
    }
}

impl Navigator for Still {
    fn open_url(&self, url: &str, _: &mut App) {
        let mut tabs = self.tabs.borrow_mut();
        let id = (tabs.spaces.iter())
            .flat_map(|space| &space.tabs)
            .map(|tab| tab.id)
            .max()
            .unwrap_or(0)
            + 1;
        let shown = tabs.space;
        if let Some(space) = tabs.spaces.iter_mut().find(|space| space.id == shown) {
            space.tabs.push(tab(id, url, url, false));
            tabs.selected = id;
        }
        drop(tabs);
        self.did(format!("open {url}"));
    }

    fn new_tab(&self, cx: &mut App) {
        self.open_url("about:blank", cx);
    }

    fn select_tab(&self, tab: u64, _: &mut App) {
        let mut tabs = self.tabs.borrow_mut();
        if let Some(space) = tabs.space_of(tab) {
            tabs.space = space;
            tabs.selected = tab;
        }
        drop(tabs);
        self.did(format!("select {tab}"));
    }

    fn close_tab(&self, tab: u64, _: &mut App) {
        let mut tabs = self.tabs.borrow_mut();
        for space in &mut tabs.spaces {
            space.tabs.retain(|each| each.id != tab);
        }
        if tabs.selected == tab {
            tabs.selected = tabs
                .shown()
                .and_then(|space| space.tabs.last())
                .map_or(0, |tab| tab.id);
        }
        drop(tabs);
        self.did(format!("close {tab}"));
    }

    fn select_space(&self, space: u64, _: &mut App) {
        let mut tabs = self.tabs.borrow_mut();
        if let Some(first) = (tabs.spaces.iter().find(|each| each.id == space))
            .map(|each| each.tabs.first().map_or(0, |tab| tab.id))
        {
            tabs.space = space;
            tabs.selected = first;
        }
        drop(tabs);
        self.did(format!("space {space}"));
    }

    fn reload(&self, tab: u64, _: &mut App) {
        self.did(format!("reload {tab}"));
    }

    fn stop_loading(&self, tab: u64, _: &mut App) {
        self.did(format!("stop {tab}"));
    }

    fn go_back(&self, tab: u64, _: &mut App) {
        self.did(format!("back {tab}"));
    }

    fn go_forward(&self, tab: u64, _: &mut App) {
        self.did(format!("forward {tab}"));
    }

    fn find_in_page(&self, tab: u64, _: &mut App) {
        self.did(format!("find {tab}"));
    }

    fn toggle_devtools(&self, tab: u64, _: &mut App) {
        self.did(format!("devtools {tab}"));
    }

    fn new_window(&self, _: &mut App) {
        self.did("new window".into());
    }

    fn security_state(&self, tab: u64, _: &App) -> Security {
        (self.tabs.borrow().tab(tab)).map_or_else(Security::default, |tab| Security::of(&tab.url))
    }

    fn snapshot_tabs_and_spaces(&self, _: &App) -> Tabs {
        self.tabs.borrow().clone()
    }
}

pub(crate) struct Stage {
    navigator: Rc<Still>,
    agents: Vec<Agent>,
    shell: RefCell<WeakEntity<WovenShell>>,
}

impl Stage {
    pub(crate) fn new(scene: Scene) -> Rc<Stage> {
        Rc::new(Stage {
            navigator: Rc::new(Still::new(tabs())),
            agents: scene.agents(),
            shell: RefCell::new(WeakEntity::new_invalid()),
        })
    }

    pub(crate) fn snapshot(&self, cx: &App) -> woven_ui::Snapshot {
        (self.navigator.snapshot_tabs_and_spaces(cx)).woven(self.agents.clone())
    }

    pub(crate) fn navigator(&self) -> &Still {
        &self.navigator
    }

    fn refresh(&self, cx: &mut App) {
        let snapshot = self.snapshot(cx);
        if let Some(shell) = self.shell.borrow().upgrade() {
            shell.update(cx, |shell, cx| shell.set_snapshot(snapshot, cx));
        }
    }

    pub(crate) fn shell(self: &Rc<Self>, cx: &mut App) -> gpui::Entity<WovenShell> {
        let first = self.snapshot(cx);
        let host: Rc<dyn woven_ui::Host> = self.clone();
        let shell = cx.new(|_| WovenShell::new(host, first));
        self.shell.replace(shell.downgrade());
        shell
    }
}

impl woven_ui::Host for Stage {
    fn select(&self, tab: u64, cx: &mut App) {
        self.navigator.select_tab(tab, cx);
        self.refresh(cx);
    }

    fn place(&self, panel_width: f32, _: &mut App) {
        log!("preview: ui2 panel {panel_width}");
    }

    fn focus_agent(&self, agent: &str, _: Option<u64>, _: &mut App) {
        log!("preview: ui2 focus {agent}");
    }

    fn workspace(&self, agent: Option<&str>, _: &mut App) {
        log!("preview: ui2 workspace {agent:?}");
    }

    fn sheet(&self, action: SheetAction, _: &mut App) {
        log!("preview: ui2 sheet {action:?}");
    }

    fn handoff(&self, agent: &str, tab: u64, step: Move, _: &mut App) {
        log!("preview: ui2 handoff {agent} tab {tab} {step:?}");
    }

    fn answer(&self, agent: &str, answer: Answer, _: &mut App) {
        log!("preview: ui2 answer {agent} {answer:?}");
    }

    fn stop(&self, agent: &str, _: &mut App) {
        log!("preview: ui2 stop {agent}");
    }
}

pub(crate) fn open(scene: Scene, cx: &mut App) {
    let (width, height) = (1280., 800.);
    let (mut x, mut y) = (0., 0.);
    unsafe { super::host_centered(width, height, &mut x, &mut y) };
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::new(
            point(px(x as f32), px(y as f32)),
            size(px(width as f32), px(height as f32)),
        ))),
        titlebar: Some(TitlebarOptions {
            title: None,
            appears_transparent: true,
            traffic_light_position: Some(point(px(12.), px(16.))),
        }),
        ..Default::default()
    };
    let stage = Stage::new(scene);
    match cx.open_window(options, |_, cx| stage.shell(cx)) {
        Ok(_) => log!("preview: ui2 {scene:?} shown"),
        Err(error) => log!("preview: ui2 {scene:?} couldn't open: {error}"),
    }
    cx.activate(false);
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::TestAppContext;

    #[gpui::test]
    fn still_navigator_moves_between_tabs_and_spaces(cx: &mut TestAppContext) {
        let still = Still::new(tabs());
        cx.update(|cx| {
            still.select_tab(20, cx);
            assert_eq!(still.snapshot_tabs_and_spaces(cx).space, 2);
            still.select_space(1, cx);
            assert_eq!(still.snapshot_tabs_and_spaces(cx).selected, 10);
            still.new_tab(cx);
            let tabs = still.snapshot_tabs_and_spaces(cx);
            assert_eq!(tabs.selected, 21);
            assert_eq!(
                tabs.tab(21).map(|tab| tab.url.as_str()),
                Some("about:blank")
            );
            still.close_tab(21, cx);
            assert_eq!(still.snapshot_tabs_and_spaces(cx).selected, 14);
            assert_eq!(still.security_state(14, cx), Security::NotSecure);
            assert_eq!(still.security_state(10, cx), Security::Secure);
            still.reload(14, cx);
        });
        assert_eq!(
            still.take(),
            [
                "select 20",
                "space 1",
                "open about:blank",
                "close 21",
                "reload 14"
            ]
        );
    }

    #[gpui::test]
    fn every_scene_draws_its_shell_from_the_navigator(cx: &mut TestAppContext) {
        for scene in [Scene::Rail, Scene::Agents, Scene::Handoff] {
            let stage = Stage::new(scene);
            let shell = cx.update(|cx| stage.shell(cx));
            shell.read_with(cx, |shell, _| {
                let snapshot = shell.snapshot();
                assert_eq!(snapshot.space.as_ref(), "Home");
                assert_eq!(snapshot.tabs.len(), 5);
                assert_eq!(snapshot.selected, 12);
                assert_eq!(snapshot.agents.len(), scene.agents().len());
            });
            cx.update(|cx| woven_ui::Host::select(stage.as_ref(), 13, cx));
            shell.read_with(cx, |shell, _| assert_eq!(shell.snapshot().selected, 13));
            assert_eq!(stage.navigator().take(), ["select 13"]);
        }
    }
}
