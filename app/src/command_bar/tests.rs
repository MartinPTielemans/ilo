use std::{cell::RefCell, ops::Range, rc::Rc};

use gpui::{
    App, ClipboardItem, EntityInputHandler, Modifiers, MouseButton, TestAppContext,
    VisualTestContext, WindowHandle, WindowVisibility,
};

use super::*;
use crate::agents::runner::Cli;
use crate::text_input::{self, Chosen, FieldMenu, korean};

#[derive(Default)]
struct Recorder {
    calls: RefCell<Vec<String>>,
    page_keyboard: RefCell<Vec<String>>,
    agents_page: std::cell::Cell<bool>,
    typed: RefCell<Vec<String>>,
    asked: RefCell<Vec<(String, bool)>>,
    shown: RefCell<Vec<String>>,
    levels: RefCell<Vec<(Level, Option<f32>)>>,
    heights: RefCell<Vec<f32>>,
    commands: bool,
    idle: Vec<shell::Command>,
    elsewhere: RefCell<HashMap<u64, u64>>,
    agents: RefCell<Option<TaskAgents>>,
    private: bool,
    tips: RefCell<Vec<String>>,
    anchors: RefCell<Vec<Anchor>>,
    settings: RefCell<Option<Rc<Vec<settings_search::Entry>>>>,
    settings_read: std::cell::Cell<usize>,
    others: Vec<OtherTab>,
    archive: RefCell<Vec<(u64, String, f64)>>,
    now: f64,
    last: RefCell<Opens>,
    files: std::cell::Cell<bool>,
    listed: RefCell<Vec<(u64, &'static str)>>,
    unfit: RefCell<Vec<u64>>,
    hand_asks: std::cell::Cell<usize>,
    watch: Rc<RefCell<Option<Rc<dyn Fn(crate::tab_picks::Offer, &mut App)>>>>,
}

impl Recorder {
    fn record(&self, call: String) {
        self.calls.borrow_mut().push(call);
    }

    fn tabs_now(&self) -> crate::tab_picks::Offer {
        let tabs = (self.listed.borrow().iter())
            .map(|&(tab, title)| crate::tab_picks::Offered {
                tab,
                title: title.into(),
                favicon: None,
            })
            .collect();
        crate::tab_picks::Offer { space: 1, tabs }
    }
}

fn search(text: &str) -> String {
    format!("https://search.test/?q={text}")
}

impl Host for Recorder {
    fn suggest(&self, _: Option<&str>, text: &str, complete: bool) {
        if !text.is_empty() {
            self.asked.borrow_mut().push((text.into(), complete));
        }
    }

    fn remove_suggestion(&self, url: &str, _: &mut App) {
        self.record(format!("remove {url}"));
    }

    fn step_removal(&self, redo: bool, _: &mut App) -> bool {
        self.record(format!("{} removal", if redo { "redo" } else { "undo" }));
        true
    }

    fn typed_url(&self, text: &str) -> Option<String> {
        Some(if text.contains('.') {
            format!("https://{text}/")
        } else {
            search(text)
        })
    }

    fn search_url(&self, site: Option<&str>, text: &str) -> Option<String> {
        Some(match site {
            Some(site) => format!("https://{site}/?q={text}"),
            None => search(text),
        })
    }

    fn page_favicon(&self, _: &str) {}

    fn open_tab(&self, url: &str, typed: &str, behind: bool) {
        self.typed.borrow_mut().push(typed.to_string());
        self.record(format!("open {url}{}", if behind { " behind" } else { "" }));
    }

    fn open_window(&self, url: &str, typed: &str, _: &mut App) {
        self.typed.borrow_mut().push(typed.to_string());
        self.record(format!("window {url}"));
    }

    fn navigate(&self, tab: u64, url: &str, typed: &str) {
        self.typed.borrow_mut().push(typed.to_string());
        self.record(format!("navigate {tab} {url}"));
    }

    fn reload(&self, tab: u64) {
        self.record(format!("reload {tab}"));
    }

    fn select(&self, tab: u64) {
        self.record(format!("select {tab}"));
    }

    fn tab_window(&self, tab: u64) -> Option<u64> {
        self.elsewhere.borrow().get(&tab).copied()
    }

    fn activate(&self, window: u64, tab: u64, _: &mut App) {
        self.record(format!("activate {window} with {tab}"));
    }

    fn split(&self, tab: u64, with: u64, _: &mut App) {
        self.record(format!("split {tab} with {with}"));
    }

    fn open_split(&self, url: &str, typed: &str, with: u64, _: &mut App) {
        self.typed.borrow_mut().push(typed.to_string());
        self.record(format!("open {url} beside {with}"));
    }

    fn copy(&self, text: &str, _: &mut App) {
        self.record(format!("copy {text}"));
    }

    fn show(&self, centered: bool, left: f32, top: f32, width: f32, radius: f32, level: Level) {
        let place = match centered {
            true => format!("centred {top} above the middle"),
            false => format!("at {left} {top}"),
        };
        self.shown
            .borrow_mut()
            .push(format!("{place}, {width} wide, radius {radius}"));
        self.levels
            .borrow_mut()
            .push((level, self.heights.borrow().last().copied()));
    }

    fn set_height(&self, height: f32) {
        self.heights.borrow_mut().push(height);
    }

    fn hide(&self) {
        self.record("hide".into());
    }

    fn focus_page(&self) {
        let before = self.calls.borrow().join(", ");
        self.page_keyboard.borrow_mut().push(before);
    }

    fn agents_page(&self, _: &App) -> bool {
        self.agents_page.get()
    }

    fn dismiss(&self) {
        self.record("dismiss".into());
    }

    fn take_keyboard(&self) {
        self.record("take keyboard".into());
    }

    fn commands(&self, text: &str, _: &App) -> Vec<shell::BarCommand> {
        if !self.commands {
            return Vec::new();
        }
        let keys = shell::UserKeys::default();
        shell::find_commands(text, &keys, |name, command| {
            (!self.idle.contains(&command)).then_some(name)
        })
    }

    fn task_agents(&self, _: &App) -> Option<TaskAgents> {
        self.agents.borrow().clone()
    }

    fn over_private(&self) -> bool {
        self.private
    }

    fn other_tabs(&self, _: &App) -> Rc<Vec<OtherTab>> {
        Rc::new(self.others.clone())
    }

    fn archived(&self, url: &str, _: &App) -> Option<(u64, f64)> {
        (self.archive.borrow().iter())
            .find(|(_, page, _)| page == url)
            .map(|&(id, _, closed)| (id, closed))
    }

    fn restore_archived(&self, archived: u64, _: &mut App) -> bool {
        let kept = (self.archive.borrow().iter()).any(|&(id, _, _)| id == archived);
        if kept {
            self.record(format!("restore archived {archived}"));
        }
        kept
    }

    fn now(&self) -> f64 {
        self.now
    }

    fn settings_index(&self, _: &App) -> Option<Rc<Vec<settings_search::Entry>>> {
        self.settings_read.set(self.settings_read.get() + 1);
        self.settings.borrow().clone()
    }

    fn show_setting(&self, section: Section, name: SharedString, _: &mut App) {
        self.record(format!("show setting {} › {name}", section.name()));
    }

    fn look_for_agents(&self, _: &mut App) {
        self.record("look for agents".into());
    }

    fn asking(&self, shown: bool, _: &mut App) {
        self.record(format!("asking {shown}"));
    }

    fn run_task(
        &self,
        agent: &str,
        asked: &str,
        tier: Tier,
        model: Option<String>,
        effort: Option<&'static str>,
        files: Picked,
        tabs: crate::agents::task::handed::Picked,
        pictures: Vec<crate::agents::picture::Picture>,
        _: &mut App,
    ) {
        let tabs = match tabs.is_empty() {
            true => String::new(),
            false => format!(" tabs {:?}", tabs.tabs()),
        };
        let tier = match tier {
            Tier::Work => String::new(),
            tier => format!(" at {}", tier.id()),
        };
        let model = model.map_or(String::new(), |model| format!(" with {model:?}"));
        let effort = effort.map_or(String::new(), |effort| format!(" effort {effort}"));
        let pages = match files.pages.is_empty() {
            true => String::new(),
            false => format!(" pages {}", files.pages.join(" ")),
        };
        let name =
            |path: &std::path::Path| path.file_name().unwrap().to_string_lossy().into_owned();
        let files = match files.files.is_empty() {
            true => String::new(),
            false => format!(
                " files {}",
                files
                    .files
                    .iter()
                    .map(|file| name(file))
                    .collect::<Vec<_>>()
                    .join(" ")
            ),
        } + &match &files.folder {
            Some(folder) => format!(" folder {}", name(folder.root())),
            None => String::new(),
        };
        let images = match pictures.len() {
            0 => String::new(),
            count => format!(" images {count}"),
        };
        self.record(format!(
            "task {agent} {asked}{tier}{model}{effort}{files}{pages}{tabs}{images}"
        ));
    }

    fn run_task_at_rest(
        &self,
        agent: &str,
        asked: &str,
        tier: Tier,
        model: Option<String>,
        effort: Option<&'static str>,
        files: Picked,
        tabs: crate::agents::task::handed::Picked,
        pictures: Vec<crate::agents::picture::Picture>,
        cx: &mut App,
    ) {
        self.run_task(agent, asked, tier, model, effort, files, tabs, pictures, cx);
        self.record("at rest".into());
    }

    fn lists_tabs_to_hand(&self, _: &App) -> bool {
        !self.listed.borrow().is_empty()
    }

    fn tabs_to_hand(&self, _: &App) -> crate::tab_picks::Offer {
        self.hand_asks.set(self.hand_asks.get() + 1);
        let unfit = self.unfit.borrow();
        let mut offer = self.tabs_now();
        offer.tabs.retain(|tab| !unfit.contains(&tab.tab));
        offer
    }

    fn tabs_listed(
        &self,
        then: Box<dyn Fn(crate::tab_picks::Offer, &mut App)>,
        _: &mut App,
    ) -> Option<gpui::Subscription> {
        *self.watch.borrow_mut() = Some(Rc::from(then));
        let watch = self.watch.clone();
        Some(gpui::Subscription::new(move || {
            watch.borrow_mut().take();
        }))
    }

    fn files_available(&self, _: &App) -> bool {
        self.files.get()
    }

    fn composer_last(&self, _: &App) -> Opens {
        self.last.borrow().clone()
    }

    fn sign_in(&self, agent: &str, _: &mut App) {
        self.record(format!("sign in {agent}"));
    }

    fn set_up_agents(&self, _: &mut App) {
        self.record("set up agents".into());
    }

    fn tooltip(&self, tip: Option<(Tip, Anchor)>, _: &mut App) {
        let Some((tip, anchor)) = tip else {
            return self.tips.borrow_mut().push("no tooltip".into());
        };
        self.tips
            .borrow_mut()
            .push(format!("tooltip {} {}", tip.text, tip.keys.join(" ")));
        self.anchors.borrow_mut().push(anchor);
    }
}

fn settings_heading(cli: Cli) -> String {
    format!("# {}", crate::settings_rows::assistant_name(cli))
}

fn agents(listed: &[(&str, Option<&str>)]) -> Option<TaskAgents> {
    let agents: Vec<TaskAgent> = (listed.iter())
        .map(|&(id, resets)| TaskAgent {
            id: id.to_string().into(),
            name: id.to_string().into(),
            efforts: vec![(String::new(), efforts_of(id).to_vec())],
            model: (id == "claude").then(|| "Haiku".into()),
            model_id: if id == "claude" { "haiku" } else { "" }.into(),
            models: match id {
                "claude" => vec![
                    ("haiku".into(), "Haiku".into()),
                    ("sonnet".into(), "Sonnet".into()),
                ],
                _ => Vec::new(),
            },
            resets: resets.map(|at| at.to_string().into()),
            ..TaskAgent::default()
        })
        .collect();
    let first = agents.first().map(|agent| agent.id.clone());
    Some(TaskAgents {
        agents,
        known: true,
        signed_out: Vec::new(),
        first,
    })
}

struct Bar {
    cx: VisualTestContext,
    window: WindowHandle<CommandBar>,
    host: Rc<Recorder>,
}

impl Bar {
    fn new(cx: &mut TestAppContext) -> Self {
        Bar::with_tabs(cx, Vec::new())
    }

    fn with_commands(cx: &mut TestAppContext) -> Self {
        Bar::open(
            cx,
            Vec::new(),
            Recorder {
                commands: true,
                ..Recorder::default()
            },
        )
    }

    fn with_commands_but(cx: &mut TestAppContext, idle: &[shell::Command]) -> Self {
        let host = Recorder {
            commands: true,
            idle: idle.to_vec(),
            ..Recorder::default()
        };
        Bar::open(cx, Vec::new(), host)
    }

    fn with_tabs(cx: &mut TestAppContext, tabs: Vec<shell::BarTab>) -> Self {
        Bar::open(cx, tabs, Recorder::default())
    }

    fn open(cx: &mut TestAppContext, tabs: Vec<shell::BarTab>, host: Recorder) -> Self {
        Bar::opened(cx, host, |cx| show(None, Vec::new(), tabs, None, cx))
    }

    fn search_tabs(cx: &mut TestAppContext, tabs: Vec<shell::BarTab>) -> Self {
        Bar::opened(cx, Recorder::default(), |cx| show_tabs(tabs, cx))
    }

    fn opened(cx: &mut TestAppContext, host: Recorder, show: impl FnOnce(&mut App)) -> Self {
        let host = Rc::new(host);
        cx.update(text_input::bind_keys);
        let window = cx
            .update(|cx| open(host.clone(), cx))
            .expect("no window for the bar");
        cx.update(show);
        let cx = VisualTestContext::from_window(window.into(), cx);
        cx.run_until_parked();
        Bar { cx, window, host }
    }

    fn type_text(&mut self, text: &str) {
        self.cx.simulate_input(text);
        self.cx.run_until_parked();
    }

    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.cx.run_until_parked();
    }

    fn input_method(
        &mut self,
        change: impl FnOnce(&mut TextInput, &mut Window, &mut Context<TextInput>),
    ) {
        (self.window)
            .update(&mut self.cx.cx, |bar, window, cx| {
                bar.input.update(cx, |input, cx| change(input, window, cx))
            })
            .unwrap();
        self.cx.run_until_parked();
    }

    fn compose(&mut self, text: &str) {
        self.input_method(|input, window, cx| {
            input.replace_and_mark_text_in_range(None, text, None, window, cx)
        });
    }

    fn composing(&mut self) -> bool {
        self.window
            .read_with(&self.cx.cx, |bar, cx| bar.input.read(cx).composing())
            .unwrap()
    }

    fn suggest(&mut self, text: &str, rows: Vec<Suggestion>) {
        self.cx.cx.update(|cx| suggested(text.into(), rows, cx));
        self.cx.run_until_parked();
    }

    fn listed(&mut self) -> Vec<String> {
        self.window
            .read_with(&self.cx.cx, |bar, _| {
                (bar.rows.iter())
                    .map(|row| match (&row.command, &row.shortcut) {
                        (Some(_), Some(key)) => format!("{} {key}", row.text),
                        (Some(_), None) => row.text.to_string(),
                        (None, _) if row.setting.is_some() => row.text.to_string(),
                        (None, _) => row.url.clone(),
                    })
                    .collect()
            })
            .unwrap()
    }

    fn input(&mut self) -> (String, Range<usize>) {
        self.window
            .read_with(&self.cx.cx, |bar, cx| {
                let input = bar.input.read(cx);
                (input.text().to_string(), input.selection())
            })
            .unwrap()
    }

    fn ends(&mut self) -> Vec<(String, Option<&'static str>)> {
        self.window
            .read_with(&self.cx.cx, |bar, _| {
                (bar.rows.iter())
                    .filter_map(|row| bar.end(row))
                    .map(|(said, glyph)| (said.to_string(), glyph))
                    .collect()
            })
            .unwrap()
    }

    fn icons(&mut self) -> Vec<Icon> {
        self.window
            .read_with(&self.cx.cx, |bar, _| {
                bar.rows.iter().map(Suggestion::icon).collect()
            })
            .unwrap()
    }

    fn rows(&mut self) -> Vec<(String, u64)> {
        self.window
            .read_with(&self.cx.cx, |bar, _| {
                bar.rows
                    .iter()
                    .map(|row| (row.url.clone(), row.tab))
                    .collect()
            })
            .unwrap()
    }

    fn activate(&mut self) {
        (self
            .window
            .update(&mut self.cx.cx, |_, window, _| window.activate_window()))
        .unwrap();
        self.cx.run_until_parked();
    }

    fn field_focused(&mut self) -> bool {
        (self.window)
            .update(&mut self.cx.cx, |bar, window, cx| {
                bar.input.read(cx).focus_handle(cx).is_focused(window)
            })
            .unwrap()
    }

    fn calls(&self) -> Vec<String> {
        self.host.calls.take()
    }

    fn page_keyboard(&self) -> Vec<String> {
        self.host.page_keyboard.take()
    }

    fn typed(&self) -> Vec<String> {
        self.host.typed.take()
    }

    fn tips(&self) -> Vec<String> {
        self.host.tips.take()
    }

    fn shown(&self) -> Vec<String> {
        self.host.shown.take()
    }

    fn edit(&mut self, url: &str, field: Option<Bounds<Pixels>>) {
        let editing = Some((1, SharedString::from(url.to_string())));
        self.cx
            .cx
            .update(|cx| show(editing, Vec::new(), Vec::new(), field, cx));
        self.cx.run_until_parked();
    }

    fn follow(&mut self, tabs: Vec<shell::BarTab>) -> bool {
        let opens = self.cx.cx.update(|cx| space_shown(tabs.clone(), tabs, cx));
        self.cx.run_until_parked();
        opens
    }

    fn show_tab(&mut self, tab: u64) -> bool {
        let opens = self.cx.cx.update(|cx| tab_shown(tab, cx));
        self.cx.run_until_parked();
        opens
    }

    fn run(&mut self, command: shell::Command) {
        self.cx.dispatch_action(shell::Run(command));
        self.cx.run_until_parked();
    }

    fn is_open(&mut self) -> bool {
        self.cx.cx.update(|cx| is_open(cx))
    }

    fn over_field(&mut self) -> bool {
        self.window
            .read_with(&self.cx.cx, |bar, _| bar.over_field)
            .unwrap()
    }

    fn asked_height(&self) -> f32 {
        *self
            .host
            .heights
            .borrow()
            .last()
            .expect("the bar asked for no height")
    }

    fn drawn_over_field(&mut self) -> f32 {
        let asked = self.asked_height();
        self.cx.simulate_resize(window(FIELD_WIDTH, asked));
        self.cx.run_until_parked();
        (self.window)
            .read_with(&self.cx.cx, |bar, _| match bar.rows.is_empty() {
                true => FIELD_INPUT,
                false => f32::from(bar.scroll.bounds().bottom()) - room().above + LIST_END,
            })
            .unwrap()
    }

    fn last_show(&self) -> (Level, Option<f32>) {
        *self
            .host
            .levels
            .borrow()
            .last()
            .expect("the bar didn't show")
    }

    fn right_click(&mut self) -> (Vec<String>, Chosen) {
        let shown: Rc<RefCell<Option<(Vec<String>, Chosen)>>> = Rc::default();
        let menu = shown.clone();
        self.cx.cx.update(|cx| {
            cx.set_global(FieldMenu(Rc::new(move |items, _, _, _, chosen, _| {
                let items = (items.into_iter())
                    .map(|(title, enabled)| match enabled || title.is_empty() {
                        true => title.to_string(),
                        false => format!("{title} (disabled)"),
                    })
                    .collect();
                *menu.borrow_mut() = Some((items, chosen));
            })))
        });
        let at = at(200., HEIGHT / 2.);
        self.cx
            .simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
        self.cx
            .simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
        self.cx.run_until_parked();
        shown
            .take()
            .expect("a right-click in the input showed no menu")
    }

    fn choose(&mut self, (items, chosen): (Vec<String>, Chosen), title: &str) {
        let index = items
            .iter()
            .position(|item| item == title)
            .expect("no such item");
        self.cx
            .update(|window, cx| chosen(crate::menu::Closed::Chose(index), window, cx));
        self.cx.run_until_parked();
    }

    fn copy_text(&mut self, text: &str) {
        self.cx
            .cx
            .write_to_clipboard(ClipboardItem::new_string(text.into()));
    }

    fn point_at(&mut self, index: usize) {
        self.cx.simulate_resize(window(WIDTH, height(ROWS_SHOWN)));
        let y = height(0) + LINE + LIST_TOP + (index as f32 + 0.5) * ROW_HEIGHT;
        self.cx
            .simulate_mouse_move(at(200., y), None, Modifiers::none());
        self.cx.run_until_parked();
    }

    fn click_row(&mut self, index: usize) {
        self.point_at(index);
        let y = height(0) + LINE + LIST_TOP + (index as f32 + 0.5) * ROW_HEIGHT;
        self.cx.simulate_click(at(200., y), Modifiers::none());
        self.cx.run_until_parked();
    }

    fn click_remove(&mut self, index: usize) {
        self.point_at(index);
        self.cx
            .simulate_click(remove_button(index), Modifiers::none());
        self.cx.run_until_parked();
    }

    fn point_at_remove(&mut self, index: usize) {
        self.point_at(index);
        self.cx
            .simulate_mouse_move(remove_button(index), None, Modifiers::none());
        self.cx.run_until_parked();
    }

    fn plates(&mut self) -> (usize, Option<usize>) {
        self.window
            .read_with(&self.cx.cx, |bar, _| {
                let hovered = bar.hovered.filter(|&index| index != bar.selected);
                (bar.selected, hovered)
            })
            .unwrap()
    }
}

fn remove_button(index: usize) -> gpui::Point<gpui::Pixels> {
    let x = WIDTH - LIST_X - PLATE_INSET - ROW_END - 3. - ICON_BOX / 2.;
    let y = height(0) + LINE + LIST_TOP + (index as f32 + 0.5) * ROW_HEIGHT;
    at(x, y)
}

fn room() -> crate::elevation::Reach {
    ROOM.panel_margin()
}

fn at(x: f32, y: f32) -> gpui::Point<gpui::Pixels> {
    point(px(x + room().sides), px(y + room().above))
}

fn window(width: f32, height: f32) -> gpui::Size<gpui::Pixels> {
    room().around(size(px(width), px(height)))
}

fn page(url: &str) -> Suggestion {
    Suggestion {
        url: url.into(),
        text: url.to_string().into(),
        detail: SharedString::default(),
        tab: 0,
        completion: String::new(),
        removable: true,
        ..Suggestion::default()
    }
}

fn completing(url: &str, completion: &str) -> Suggestion {
    Suggestion {
        completion: completion.into(),
        ..page(url)
    }
}

fn searching(text: &str) -> Suggestion {
    Suggestion {
        removable: false,
        ..page(&search(text))
    }
}

#[gpui::test]
fn return_goes_where_the_completion_goes(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    bar.type_text("example.c");
    let rows = vec![
        completing("https://example.com/", "om"),
        searching("example.c"),
    ];
    bar.suggest("example.c", rows);
    assert_eq!(bar.input(), ("example.com".into(), 9..11));
    bar.keys("enter");
    assert_eq!(bar.calls(), ["open https://example.com/", "hide"]);
}

#[gpui::test]
fn keys_held_from_the_page_go_in_as_typed(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    let shift = Modifiers {
        shift: true,
        ..Modifiers::none()
    };
    let held = [
        ("G", shift),
        ("o", Modifiers::none()),
        ("x", Modifiers::none()),
        ("Backspace", Modifiers::none()),
        (" ", Modifiers::none()),
        ("!", shift),
    ];
    for (key, modifiers) in held {
        let keystroke = shell::web_keystroke(key, modifiers);
        bar.cx
            .update(|window, cx| window.dispatch_keystroke(keystroke, cx));
    }
    bar.cx.run_until_parked();
    assert_eq!(bar.input().0, "Go !");
    assert_eq!(
        shell::web_keystroke("a", Modifiers::control()).key_char,
        None
    );
}

#[gpui::test]
fn backspace_takes_the_completion_back_until_the_next_key(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    bar.type_text("example.c");
    bar.suggest("example.c", vec![completing("https://example.com/", "om")]);
    bar.keys("backspace");
    assert_eq!(bar.input(), ("example.c".into(), 9..9));
    bar.suggest("example.c", vec![completing("https://example.com/", "om")]);
    assert_eq!(bar.input(), ("example.c".into(), 9..9));
    bar.type_text("o");
    bar.suggest("example.co", vec![completing("https://example.com/", "m")]);
    assert_eq!(bar.input(), ("example.com".into(), 10..11));
}

#[gpui::test]
fn right_keeps_the_completion_as_typed(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    bar.type_text("example.c");
    bar.suggest("example.c", vec![completing("https://example.com/", "om")]);
    bar.keys("right");
    assert_eq!(bar.input(), ("example.com".into(), 11..11));
    bar.keys("enter");
    assert_eq!(bar.calls(), ["open https://example.com/", "hide"]);
}

#[gpui::test]
fn a_typed_host_and_port_completes_only_as_the_core_says(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    bar.type_text("127.0.0.1:5835");
    let back = "http://127.0.0.1:58351/back.html";
    bar.suggest("127.0.0.1:5835", vec![completing(back, "1/back.html")]);
    assert_eq!(bar.input(), ("127.0.0.1:58351/back.html".into(), 14..25));
    bar.type_text("1");
    assert_eq!(bar.input(), ("127.0.0.1:58351/back.html".into(), 15..25));
    bar.suggest(
        "127.0.0.1:58351",
        vec![page("http://127.0.0.1:58351/"), page(back)],
    );
    assert_eq!(bar.input(), ("127.0.0.1:58351".into(), 15..15));
    bar.keys("enter");
    assert_eq!(bar.calls(), ["open http://127.0.0.1:58351/", "hide"]);
}

#[gpui::test]
fn return_before_the_suggestions_goes_where_the_text_names(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    bar.type_text("example.org");
    bar.keys("enter");
    assert_eq!(bar.calls(), ["open https://example.org/", "hide"]);
}

#[gpui::test]
fn older_suggestions_are_dropped(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    bar.type_text("ex");
    bar.type_text("a");
    bar.suggest("ex", vec![completing("https://example.com/", "ample.com")]);
    assert_eq!(bar.input(), ("exa".into(), 3..3));
    bar.keys("enter");
    assert_eq!(
        bar.calls(),
        [format!("open {}", search("exa")), "hide".into()]
    );
}

#[gpui::test]
fn arrows_wrap_at_the_ends(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    bar.type_text("ex");
    let rows = || {
        vec![
            searching("ex"),
            page("https://a.test/"),
            page("https://b.test/"),
        ]
    };
    bar.suggest("ex", rows());
    bar.keys("up enter");
    assert_eq!(bar.calls(), ["open https://b.test/", "hide"]);

    let mut bar = Bar::new(cx);
    bar.type_text("ex");
    bar.suggest("ex", rows());
    bar.keys("down down ctrl-n enter");
    assert_eq!(
        bar.calls(),
        [format!("open {}", search("ex")), "hide".into()]
    );
}

#[gpui::test]
fn return_on_a_tab_switches_to_it(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    bar.type_text("ex");
    bar.suggest(
        "ex",
        vec![
            searching("ex"),
            Suggestion {
                tab: 7,
                ..page("https://a.test/")
            },
        ],
    );
    bar.keys("down enter");
    assert_eq!(bar.calls(), ["select 7", "hide"]);
}

#[gpui::test]
fn cmd_return_opens_behind_and_keeps_the_bar_open(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    bar.type_text("exa");
    let rows = vec![
        completing("https://example.com/", "mple.com"),
        searching("exa"),
        page("https://example.org/"),
    ];
    bar.suggest("exa", rows);
    bar.keys("down down cmd-enter");
    assert_eq!(bar.calls(), ["open https://example.org/ behind"]);
    bar.keys("up up cmd-enter");
    assert_eq!(bar.calls(), ["open https://example.com/ behind"]);
}

#[gpui::test]
fn shift_cmd_return_searches_for_what_was_typed(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    bar.type_text("exa");
    bar.suggest("exa", vec![completing("https://example.com/", "mple.com")]);
    bar.keys("shift-cmd-enter");
    assert_eq!(
        bar.calls(),
        [format!("open {}", search("exa")), "hide".into()]
    );
}

#[gpui::test]
fn ctrl_return_puts_www_and_com_around_a_word(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    bar.type_text("exa");
    bar.suggest("exa", vec![completing("https://example.com/", "mple.com")]);
    bar.keys("ctrl-enter");
    assert_eq!(bar.calls(), ["open https://www.exa.com/", "hide"]);

    let mut bar = Bar::new(cx);
    bar.type_text("two words");
    bar.keys("ctrl-enter");
    assert_eq!(
        bar.calls(),
        [format!("open {}", search("two words")), "hide".into()]
    );
}

#[gpui::test]
fn shift_return_opens_where_return_goes_in_a_new_window(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    bar.type_text("exa");
    let rows = vec![
        completing("https://example.com/", "mple.com"),
        searching("exa"),
    ];
    bar.suggest("exa", rows);
    bar.keys("shift-enter");
    assert_eq!(bar.calls(), ["hide", "window https://example.com/"]);

    let mut bar = Bar::new(cx);
    bar.type_text("example.org");
    bar.keys("shift-enter");
    assert_eq!(bar.calls(), ["hide", "window https://example.org/"]);

    let mut bar = Bar::new(cx);
    bar.type_text("ex");
    bar.suggest(
        "ex",
        vec![
            searching("ex"),
            Suggestion {
                tab: 7,
                ..page("https://a.test/")
            },
        ],
    );
    bar.keys("down shift-enter");
    assert_eq!(bar.calls(), ["hide", "window https://a.test/"]);
}

#[gpui::test]
fn ctrl_shift_return_opens_www_and_com_around_a_word_in_a_new_window(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    bar.type_text("exa");
    bar.suggest("exa", vec![completing("https://example.com/", "mple.com")]);
    bar.keys("ctrl-shift-enter");
    assert_eq!(bar.calls(), ["hide", "window https://www.exa.com/"]);

    let mut bar = Bar::new(cx);
    bar.type_text("two words");
    bar.keys("ctrl-shift-enter");
    assert_eq!(
        bar.calls(),
        [
            "hide".to_string(),
            format!("window {}", search("two words"))
        ]
    );
}

#[gpui::test]
fn a_tab_another_window_shows_brings_that_window_forward(cx: &mut TestAppContext) {
    let tabs = vec![tab(4, "https://a.test/"), tab(2, "https://b.test/")];
    let mut bar = Bar::with_tabs(cx, tabs);
    bar.host.elsewhere.borrow_mut().insert(2, 9);
    bar.keys("down enter");
    assert_eq!(bar.calls(), ["hide", "activate 9 with 2"]);

    let mut bar = Bar::with_tabs(cx, vec![tab(4, "https://a.test/")]);
    bar.host.elsewhere.borrow_mut().insert(2, 9);
    bar.keys("enter");
    assert_eq!(bar.calls(), ["select 4", "hide"]);

    let mut bar = Bar::new(cx);
    bar.host.elsewhere.borrow_mut().insert(7, 3);
    bar.type_text("ex");
    bar.suggest(
        "ex",
        vec![
            searching("ex"),
            Suggestion {
                tab: 7,
                ..page("https://a.test/")
            },
        ],
    );
    bar.keys("down enter");
    assert_eq!(bar.calls(), ["hide", "activate 3 with 7"]);
}

#[gpui::test]
fn shift_delete_takes_a_page_out_of_history(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    bar.type_text("ex");
    bar.suggest(
        "ex",
        vec![
            searching("ex"),
            page("https://a.test/"),
            page("https://b.test/"),
        ],
    );
    bar.keys("shift-delete");
    assert_eq!(bar.calls(), Vec::<String>::new());
    bar.keys("down shift-delete");
    assert_eq!(bar.calls(), ["remove https://a.test/"]);
    bar.suggest("ex", vec![searching("ex"), page("https://b.test/")]);
    bar.keys("enter");
    assert_eq!(bar.calls(), ["open https://b.test/", "hide"]);
}

#[gpui::test]
fn the_pointer_shows_a_trash_that_takes_a_suggestion_out(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    bar.type_text("ex");
    let typed_before = Suggestion {
        removable: true,
        ..searching("example")
    };
    let site = Suggestion {
        removable: false,
        ..page("https://example.com/")
    };
    let rows = vec![searching("ex"), page("https://a.test/"), typed_before, site];
    bar.suggest("ex", rows);
    bar.click_remove(1);
    assert_eq!(bar.calls(), ["remove https://a.test/"]);
    bar.click_remove(2);
    assert_eq!(bar.calls(), [format!("remove {}", search("example"))]);
    bar.keys("down alt-cmd-backspace");
    assert_eq!(bar.calls(), ["remove https://a.test/"]);
    bar.click_remove(3);
    assert_eq!(bar.calls(), ["open https://example.com/", "hide"]);

    let mut bar = Bar::new(cx);
    bar.type_text("ex");
    bar.suggest("ex", vec![searching("ex"), page("https://a.test/")]);
    bar.click_remove(0);
    assert_eq!(
        bar.calls(),
        [format!("open {}", search("ex")), "hide".into()]
    );
}

#[gpui::test]
fn cmd_z_in_the_field_goes_to_the_windows_removal_from_history(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    bar.type_text("ex");
    bar.suggest("ex", vec![searching("ex"), page("https://a.test/")]);
    bar.click_remove(1);
    assert_eq!(bar.calls(), ["remove https://a.test/"]);
    bar.keys("cmd-z");
    assert_eq!(bar.calls(), ["undo removal"]);
    bar.keys("shift-cmd-z");
    assert_eq!(bar.calls(), ["redo removal"]);
}

#[gpui::test]
fn the_remove_button_names_itself_and_its_key(cx: &mut TestAppContext) {
    let keys = if shell::OFF_THE_MAC {
        "Shift Del"
    } else {
        "⌥ ⌘ ⌫"
    };
    let named = format!("tooltip Remove from History {keys}");
    let rows = || {
        vec![
            searching("ex"),
            page("https://a.test/"),
            page("https://b.test/"),
        ]
    };
    let mut bar = Bar::new(cx);
    bar.type_text("ex");
    bar.suggest("ex", rows());
    bar.point_at_remove(1);
    assert_eq!(bar.tips(), [named.clone()]);
    let anchor = bar.host.anchors.take().pop().expect("no tooltip asked for");
    let button = remove_button(1);
    let (middle, row) = (f32::from(button.x), f32::from(button.y));
    assert!(
        (anchor.x - middle).abs() < 1.,
        "it hangs from {}, not the button's middle",
        anchor.x
    );
    let (top, bottom) = (row - ICON_BOX / 2., row + ICON_BOX / 2.);
    assert!((anchor.top - top).abs() < 1. && (anchor.bottom - bottom).abs() < 1.);
    let shown = window(WIDTH, height(ROWS_SHOWN));
    assert_eq!(
        anchor.window,
        (f32::from(shown.width), f32::from(shown.height)),
        "it isn't kept inside the bar's window"
    );

    bar.point_at(1);
    assert_eq!(bar.tips(), ["no tooltip"]);

    bar.point_at_remove(1);
    bar.suggest("ex", rows());
    assert_eq!(bar.tips(), [named.clone()]);
    bar.suggest("ex", vec![searching("ex"), page("https://c.test/")]);
    assert_eq!(bar.tips(), ["no tooltip"]);

    bar.suggest("ex", rows());
    bar.point_at_remove(2);
    assert_eq!(bar.tips(), [named]);
    bar.cx.simulate_click(remove_button(2), Modifiers::none());
    bar.cx.run_until_parked();
    assert_eq!(bar.tips(), ["no tooltip"]);
    assert_eq!(bar.calls(), ["remove https://b.test/"]);
}

#[gpui::test]
fn a_sum_comes_after_the_first_row_and_return_on_it_copies_its_result(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    bar.type_text("12*7");
    bar.suggest("12*7", vec![searching("12*7"), page("https://a.test/12*7")]);
    bar.keys("down enter");
    assert_eq!(bar.calls(), ["hide", "copy 84"]);
}

fn hinting(keyword: &str) -> Suggestion {
    let url = format!("https://{keyword}/");
    Suggestion {
        keyword: keyword.into(),
        site: "Duck".into(),
        ..page(&url)
    }
}

#[gpui::test]
fn tab_on_a_hinted_row_searches_its_site_until_backspace_leaves(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    bar.type_text("duck.test");
    bar.suggest(
        "duck.test",
        vec![hinting("duck.test"), page("https://a.test/")],
    );
    bar.keys("tab");
    assert_eq!(bar.input(), (String::new(), 0..0));
    bar.type_text("cats");
    bar.keys("backspace");
    assert_eq!(bar.input(), ("cat".into(), 3..3));
    bar.keys("enter");
    assert_eq!(bar.calls(), ["open https://duck.test/?q=cat", "hide"]);

    let mut bar = Bar::new(cx);
    bar.type_text("duck.test");
    bar.suggest("duck.test", vec![hinting("duck.test")]);
    bar.keys("tab backspace");
    assert_eq!(bar.input(), ("duck.test".into(), 9..9));
    bar.keys("enter");
    assert_eq!(bar.calls(), ["open https://duck.test/", "hide"]);
}

#[gpui::test]
fn tab_on_a_row_without_a_hint_selects_the_next(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    bar.type_text("ex");
    bar.suggest(
        "ex",
        vec![
            searching("ex"),
            hinting("duck.test"),
            page("https://a.test/"),
        ],
    );
    bar.keys("tab");
    bar.keys("tab");
    assert_eq!(bar.input(), (String::new(), 0..0));

    let mut bar = Bar::new(cx);
    bar.type_text("duck.test cats");
    bar.suggest("duck.test cats", vec![hinting("duck.test")]);
    bar.keys("tab");
    assert_eq!(bar.input(), ("cats".into(), 4..4));
}

#[gpui::test]
fn a_space_after_the_hinted_keyword_is_only_a_space(cx: &mut TestAppContext) {
    for space in [" ", "\u{3000}"] {
        let mut bar = Bar::new(cx);
        bar.type_text("duck.test");
        bar.suggest("duck.test", vec![hinting("duck.test")]);
        bar.type_text(space);
        let typed = format!("duck.test{space}");
        assert_eq!(
            bar.input(),
            (typed.clone(), typed.len()..typed.len()),
            "{space:?}"
        );
    }

    let mut bar = Bar::new(cx);
    bar.type_text("duck");
    bar.suggest(
        "duck",
        vec![Suggestion {
            completion: ".test".into(),
            ..hinting("duck.test")
        }],
    );
    bar.type_text(" cats");
    assert_eq!(bar.input(), ("duck cats".into(), 9..9));
    bar.suggest("duck cats", vec![searching("duck cats")]);
    bar.keys("enter");
    assert_eq!(
        bar.calls(),
        [format!("open {}", search("duck cats")), "hide".into()]
    );
}

#[gpui::test]
fn a_site_search_lists_only_the_search_for_whats_typed(cx: &mut TestAppContext) {
    use gpui::accesskit::Role;
    let mut bar = Bar::new(cx);
    bar.cx.simulate_a11y_activation();
    bar.type_text("duck.test");
    bar.suggest("duck.test", vec![hinting("duck.test")]);
    bar.keys("tab");
    bar.type_text("cats");
    let searched = |text: &str| Suggestion {
        text: text.to_string().into(),
        removable: text != "cats",
        ..page(&format!("https://duck.test/?q={text}"))
    };
    bar.suggest(
        "duck.test cats",
        vec![
            searched("cats"),
            searched("cats videos"),
            page("https://duck.test/cats"),
        ],
    );
    assert_eq!(bar.rows(), [("https://duck.test/?q=cats".to_string(), 0)]);
    let label = |bar: &mut Bar| {
        let tree = bar.cx.a11y_tree().expect("GPUI built a tree");
        let field = tree
            .nodes
            .iter()
            .find(|(_, node)| node.role() == Role::TextInput);
        field.and_then(|(_, node)| node.label().map(str::to_owned))
    };
    assert_eq!(label(&mut bar).as_deref(), Some("Search Duck"));
    let placeholder = bar
        .window
        .read_with(&bar.cx.cx, |bar, cx| {
            bar.input.read(cx).placeholder().clone()
        })
        .unwrap();
    assert_eq!(placeholder, "Search…");
    bar.keys("escape");
    assert_eq!(label(&mut bar).as_deref(), Some("Search or enter address"));
}

#[gpui::test]
fn leaving_a_site_search_puts_back_what_was_there_before(cx: &mut TestAppContext) {
    let duck = || Suggestion {
        completion: ".test".into(),
        ..hinting("duck.test")
    };
    for leave in ["backspace", "shift-tab"] {
        let mut bar = Bar::new(cx);
        bar.type_text("duck");
        bar.suggest("duck", vec![duck()]);
        bar.keys("tab");
        bar.keys(leave);
        assert_eq!(bar.input(), ("duck".into(), 4..4), "{leave}");

        bar.suggest("duck", vec![duck()]);
        bar.keys("tab");
        bar.type_text("cats");
        bar.keys(&format!("home {leave}"));
        assert_eq!(bar.input(), ("duck cats".into(), 5..5), "{leave}");
    }

    let tabs = vec![tab(4, "https://a.test/")];
    let mut bar = Bar::with_tabs(cx, tabs);
    bar.type_text("duck");
    bar.suggest("duck", vec![duck()]);
    bar.keys("tab");
    bar.type_text("cats");
    bar.keys("escape");
    assert_eq!(bar.input(), (String::new(), 0..0));
    assert_eq!(bar.rows(), [("https://a.test/".to_string(), 4)]);
    assert!(
        bar.is_open(),
        "Esc closed the bar rather than leaving the site search"
    );
    bar.keys("escape");
    assert_eq!(bar.calls(), ["dismiss"]);

    let mut bar = Bar::new(cx);
    bar.edit("https://a.test/page", None);
    bar.type_text("duck");
    bar.suggest("duck", vec![duck()]);
    bar.keys("tab escape");
    assert_eq!(bar.input(), ("https://a.test/page".into(), 0..19));
    bar.keys("enter");
    assert_eq!(bar.calls(), ["hide", "reload 1"]);
}

#[test]
fn the_bar_draws_no_accent_and_its_selection_reads() {
    use crate::palette::{Palette, Tone, contrast, over};
    use crate::theme::Theme;
    const TELLS: f32 = 1.2;
    const TEXT: f32 = 7.;
    const TEXT_2: f32 = 4.5;
    for tone in [Tone::Dark, Tone::Light] {
        let [green, violet] =
            [0x2f9e5b, 0x5a2a9a].map(|color| Palette::of(Some(&Theme::of_color(color)), tone));
        assert_ne!(green.accent, violet.accent);
        assert_eq!(
            chosen(&green),
            chosen(&violet),
            "{tone:?}: the chosen row follows the Space"
        );
        assert_eq!(green.ink, violet.ink, "{tone:?}");
        let palette = Palette::of(None, tone);
        let overlay = palette.overlay;
        let selection = over(overlay, palette.ink, FIELD_SELECTION);
        assert!(
            contrast(selection, overlay) >= TELLS,
            "{tone:?}: the selection tells from the bar at {:.2}:1",
            contrast(selection, overlay)
        );
        assert!(
            contrast(palette.ink, selection) >= TEXT,
            "{tone:?}: text on the selection reads at {:.2}:1",
            contrast(palette.ink, selection)
        );
        let (plate, kind) = chosen(&palette);
        let plate = over(overlay, palette.ink, plate.a);
        let kind = over(plate, palette.ink, kind.a);
        assert!(
            contrast(kind, plate) >= TEXT_2,
            "{tone:?}: the chosen row's kind reads at {:.2}:1",
            contrast(kind, plate)
        );
    }
}

#[gpui::test]
fn the_input_method_composes_and_commits_in_the_bar(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    bar.compose("にほん");
    assert!(bar.composing());
    bar.suggest("にほん", vec![completing("https://にほんご.test/", "ご")]);
    assert_eq!(bar.input(), ("にほん".into(), 9..9));
    bar.input_method(|input, window, cx| input.replace_text_in_range(None, "日本", window, cx));
    assert!(!bar.composing());
    assert_eq!(bar.input(), ("日本".into(), 6..6));
    assert_eq!(bar.calls(), Vec::<String>::new());

    let mut bar = Bar::new(cx);
    bar.compose("ねこ");
    bar.input_method(|input, window, cx| input.unmark_text(window, cx));
    assert!(!bar.composing());
    assert_eq!(bar.input(), ("ねこ".into(), 6..6));
}

#[gpui::test]
fn return_committing_japanese_stays_in_the_bar(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    bar.edit("https://example.org/", None);
    bar.type_text("にほん");
    bar.calls();
    bar.compose("にほんご");
    bar.keys("enter");
    assert!(bar.is_open(), "↩ while composing closed the bar");
    assert_eq!(bar.calls(), Vec::<String>::new(), "↩ while composing went");
    assert!(
        bar.page_keyboard().is_empty(),
        "↩ while composing gave the page the keyboard"
    );
    bar.input_method(|input, window, cx| input.replace_text_in_range(None, "日本語", window, cx));
    assert!(bar.is_open());
    assert_eq!(bar.calls(), Vec::<String>::new());
    assert!(bar.page_keyboard().is_empty());
    bar.keys("enter");
    assert_eq!(
        bar.page_keyboard(),
        [format!("navigate 1 {}, hide", search("にほん日本語"))],
        "↩ after the commit"
    );
}

macro_rules! press {
    ($platform:expr, $key:expr) => {{
        use gpui::PlatformWindow as _;
        let keystroke = gpui::Keystroke::parse($key).unwrap().with_simulated_ime();
        let down = gpui::PlatformInput::KeyDown(gpui::KeyDownEvent {
            keystroke: keystroke.clone(),
            is_held: false,
            prefer_character_input: false,
        });
        if !$platform.simulate_input(down) {
            let mut field = $platform.take_input_handler().expect("no input handler");
            field.replace_text_in_range(None, keystroke.key_char.as_deref().unwrap());
            $platform.set_input_handler(field);
        }
        $platform.simulate_input(gpui::PlatformInput::KeyUp(gpui::KeyUpEvent { keystroke }));
    }};
}

#[gpui::test]
fn a_character_typed_mid_update_lands_in_the_bar(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    let mut platform = bar.cx.cx.test_window(bar.window.into());
    (bar.window)
        .update(&mut bar.cx.cx, |_, _, _| press!(platform, "a"))
        .unwrap();
    press!(platform, "b");
    bar.cx.run_until_parked();
    assert_eq!(bar.input(), ("ab".into(), 2..2));
}

#[gpui::test]
fn a_japanese_commit_mid_update_lands_in_the_bar(cx: &mut TestAppContext) {
    use gpui::PlatformWindow as _;
    let mut bar = Bar::new(cx);
    bar.compose("にほん");
    let mut platform = bar.cx.cx.test_window(bar.window.into());
    (bar.window)
        .update(&mut bar.cx.cx, |_, _, _| {
            let mut ime = platform.take_input_handler().expect("no input handler");
            ime.replace_and_mark_text_in_range(None, "にほんご", None);
            ime.replace_text_in_range(None, "日本語");
            platform.set_input_handler(ime);
        })
        .unwrap();
    bar.cx.run_until_parked();
    assert!(!bar.composing());
    assert_eq!(bar.input(), ("日本語".into(), 9..9));
    assert_eq!(bar.calls(), Vec::<String>::new());
}

#[gpui::test]
fn korean_composes_syllable_by_syllable_in_the_bar(cx: &mut TestAppContext) {
    let search = |word| format!("https://search.test/?q={word}");
    for (word, calls, url, went) in [
        (
            "한글",
            korean::HANGEUL,
            None,
            format!("open {}", search("한글")),
        ),
        (
            "안녕하세요",
            korean::ANNYEONG,
            None,
            format!("open {}", search("안녕하세요")),
        ),
        (
            "한글",
            korean::HANGEUL,
            Some("https://example.com/"),
            format!("navigate 1 {}", search("한글")),
        ),
    ] {
        let mut bar = Bar::new(cx);
        if let Some(url) = url {
            bar.edit(url, None);
        }
        bar.host.asked.take();
        for call in calls {
            bar.input_method(|input, window, cx| call.apply(input, window, cx));
        }
        assert!(bar.composing());
        let last = word.chars().last().unwrap().to_string();
        bar.input_method(|input, window, cx| input.replace_text_in_range(None, &last, window, cx));
        assert_eq!(bar.input(), (word.to_string(), word.len()..word.len()));
        let asked: Vec<String> = (bar.host.asked.take().into_iter())
            .map(|(text, _)| text)
            .collect();
        let mut syllables = String::new();
        let committed: Vec<String> = (word.chars())
            .map(|syllable| {
                syllables.push(syllable);
                syllables.clone()
            })
            .collect();
        assert_eq!(asked, committed, "{word} over {url:?}");
        bar.calls();
        bar.keys("enter");
        assert_eq!(bar.calls(), [went, "hide".into()], "{word} over {url:?}");
    }
}

#[gpui::test]
fn esc_cancels_the_composition_before_it_closes_the_bar(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    bar.type_text("cats ");
    bar.compose("ねこ");
    bar.input_method(|input, window, cx| input.replace_text_in_range(None, "", window, cx));
    assert!(!bar.composing());
    assert_eq!(bar.input(), ("cats ".into(), 5..5));
    assert_eq!(bar.calls(), Vec::<String>::new());
    bar.keys("escape");
    assert_eq!(bar.calls(), ["dismiss"]);

    let mut bar = Bar::new(cx);
    bar.type_text("cats ");
    bar.compose("ねこ");
    bar.compose("");
    assert!(!bar.composing());
    assert_eq!(bar.input(), ("cats ".into(), 5..5));
}

#[gpui::test]
fn the_inputs_menu_pastes_and_goes_where_return_would(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    bar.type_text("something else");
    let menu = bar.right_click();
    let items = [
        "Cut (disabled)",
        "Copy (disabled)",
        "Paste",
        "Paste and Go",
        "Paste and Search",
        "",
        "Select All",
    ];
    assert_eq!(menu.0, items);
    bar.copy_text("  example.org\n");
    bar.choose(menu, "Paste and Go");
    assert_eq!(bar.calls(), ["open https://example.org/", "hide"]);

    let mut bar = Bar::new(cx);
    bar.copy_text("example.org");
    let menu = bar.right_click();
    bar.choose(menu, "Paste and Search");
    assert_eq!(
        bar.calls(),
        [format!("open {}", search("example.org")), "hide".into()]
    );

    let mut bar = Bar::new(cx);
    bar.copy_text(" \n");
    let menu = bar.right_click();
    bar.choose(menu, "Paste and Go");
    assert_eq!(bar.calls(), Vec::<String>::new());
}

#[gpui::test]
fn a_pasted_javascript_url_loses_its_scheme(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    bar.copy_text(" \tJavaScript:javascript: alert(1)");
    bar.keys("cmd-v");
    assert_eq!(bar.input(), ("alert(1)".into(), 8..8));
    bar.keys("cmd-a");
    bar.type_text("javascript:alert(1)");
    assert_eq!(bar.input(), ("javascript:alert(1)".into(), 19..19));

    let mut bar = Bar::new(cx);
    bar.copy_text("javascript:alert(1)\n");
    let menu = bar.right_click();
    bar.choose(menu, "Paste and Go");
    assert_eq!(
        bar.calls(),
        [format!("open {}", search("alert(1)")), "hide".into()]
    );
}

#[test]
fn only_a_leading_javascript_scheme_goes() {
    assert_eq!(without_javascript("\u{1}javascript:\njavascript:x"), "x");
    assert_eq!(
        without_javascript(" example.org/javascript:x"),
        " example.org/javascript:x"
    );
    assert_eq!(without_javascript("javascript"), "javascript");
    assert_eq!(without_javascript("javascript:"), "");
}

#[gpui::test]
fn a_right_click_in_the_selection_keeps_it_for_copy(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    bar.type_text("example");
    bar.keys("cmd-a");
    let menu = bar.right_click();
    assert_eq!(menu.0[..2], ["Cut", "Copy"]);
    bar.choose(menu, "Copy");
    let copied = bar.cx.cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some("example"));
    assert_eq!(bar.input(), ("example".into(), 0..7));
}

#[test]
fn the_window_fits_up_to_five_rows_of_arcs_size() {
    assert_eq!(height(0), 64.);
    assert_eq!(height(1), 128.5);
    assert_eq!(height(5), 328.5);
    assert_eq!(height(11), 328.5);
    assert_eq!(field_height(0), 50.);
    assert_eq!(field_height(5), 310.);
    assert_eq!(field_height(11), 310.);
}

#[test]
fn the_centred_bar_hangs_a_fixed_distance_above_the_middle() {
    assert_eq!(centered_top(1130.), 396.);
    assert_eq!(centered_top(949.), 305.5);
}

#[gpui::test]
fn the_rows_that_go_to_a_search_are_marked_for_their_icon(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    bar.type_text("example");
    let typed = Suggestion {
        url: search("example"),
        text: "example".into(),
        ..Suggestion::default()
    };
    bar.suggest("example", vec![page("https://example.com/"), typed]);
    let kinds = bar
        .window
        .read_with(&bar.cx.cx, |bar, _| {
            bar.rows
                .iter()
                .map(|row| matches!(row.kind(), Kind::Search))
                .collect::<Vec<_>>()
        })
        .unwrap();
    assert_eq!(kinds, [false, true]);
}

fn tab(tab: u64, url: &str) -> shell::BarTab {
    shell::BarTab {
        tab,
        title: url.to_string().into(),
        url: url.to_string().into(),
        favicon: None,
        renamed: false,
        switched: 0.0,
    }
}

#[gpui::test]
fn before_anything_is_typed_it_lists_the_spaces_tabs(cx: &mut TestAppContext) {
    let tabs = vec![tab(4, "https://a.test/"), tab(2, "https://b.test/")];
    let mut bar = Bar::with_tabs(cx, tabs);
    let listed = vec![
        ("https://a.test/".to_string(), 4),
        ("https://b.test/".to_string(), 2),
    ];
    assert_eq!(bar.rows(), listed);
    bar.suggest("", Vec::new());
    assert_eq!(bar.rows(), listed);
    bar.keys("down enter");
    assert_eq!(bar.calls(), ["select 2", "hide"]);
}

#[gpui::test]
fn typing_lists_suggestions_and_emptying_the_input_lists_the_tabs_again(cx: &mut TestAppContext) {
    let mut bar = Bar::with_tabs(cx, vec![tab(4, "https://a.test/")]);
    bar.type_text("ex");
    bar.suggest("ex", vec![searching("ex")]);
    assert_eq!(bar.rows(), [(search("ex"), 0)]);
    bar.keys("backspace backspace");
    bar.suggest("", Vec::new());
    assert_eq!(bar.rows(), [("https://a.test/".to_string(), 4)]);
    bar.keys("enter");
    assert_eq!(bar.calls(), ["select 4", "hide"]);
}

#[gpui::test]
fn return_with_nothing_typed_and_no_tabs_does_nothing(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    bar.keys("enter");
    assert!(bar.calls().is_empty());
}

fn titled(id: u64, title: &str, url: &str) -> shell::BarTab {
    shell::BarTab {
        title: title.to_string().into(),
        ..tab(id, url)
    }
}

const CONVEX: &str = "https://dashboard.convex.dev/";

#[gpui::test]
fn the_start_of_an_open_tabs_name_puts_it_first_and_return_switches_to_it(cx: &mut TestAppContext) {
    let mut bar = Bar::with_tabs(cx, vec![titled(4, "Projects | Convex", CONVEX)]);
    bar.type_text("conv");
    bar.suggest("conv", vec![searching("conv")]);
    assert_eq!(bar.rows(), [(CONVEX.to_string(), 4), (search("conv"), 0)]);
    bar.keys("enter");
    assert_eq!(bar.calls(), ["select 4", "hide"]);

    let mut bar = Bar::with_tabs(cx, vec![titled(4, "Projects", CONVEX)]);
    bar.type_text("CONV");
    bar.suggest("CONV", vec![searching("CONV")]);
    assert_eq!(bar.rows()[0], (CONVEX.to_string(), 4));

    for typed in ["vex", "dev"] {
        let mut bar = Bar::with_tabs(cx, vec![titled(4, "Projects", CONVEX)]);
        bar.type_text(typed);
        bar.suggest(typed, vec![searching(typed)]);
        assert_eq!(bar.rows()[0], (search(typed), 0), "{typed}");
    }
}

#[gpui::test]
fn search_tabs_lists_the_tabs_named_and_return_switches(cx: &mut TestAppContext) {
    let tabs = vec![
        titled(4, "Projects | Convex", CONVEX),
        titled(2, "Inbox", "https://mail.test/"),
        titled(9, "Convex docs", "https://docs.convex.dev/"),
    ];
    let mut bar = Bar::search_tabs(cx, tabs);
    assert_eq!(
        bar.shown(),
        ["centred 169 above the middle, 765 wide, radius 20"]
    );
    let ids = |bar: &mut Bar| {
        bar.rows()
            .into_iter()
            .map(|(_, tab)| tab)
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(&mut bar), [4, 2, 9]);
    bar.type_text("conv");
    assert_eq!(ids(&mut bar), [4, 9]);
    bar.type_text("ex d");
    assert_eq!(ids(&mut bar), [9]);
    bar.keys(&["backspace"; 8].join(" "));
    assert_eq!(
        ids(&mut bar),
        [4, 2, 9],
        "with nothing typed it lists them all again"
    );
    bar.type_text("mail");
    bar.keys("enter");
    assert_eq!(bar.calls(), ["select 2", "hide"]);
}

#[gpui::test]
fn search_tabs_goes_only_to_its_tabs(cx: &mut TestAppContext) {
    let mut bar = Bar::search_tabs(cx, vec![titled(4, "Convex", CONVEX)]);
    bar.host.elsewhere.borrow_mut().insert(4, 9);
    bar.keys("cmd-enter");
    assert_eq!(bar.calls(), ["hide", "activate 9 with 4"]);
    let mut bar = Bar::search_tabs(cx, vec![titled(4, "Convex", CONVEX)]);
    bar.type_text("example.com");
    assert!(bar.rows().is_empty());
    bar.keys("enter shift-enter cmd-enter alt-enter shift-cmd-enter ctrl-enter");
    assert!(bar.calls().is_empty(), "{:?}", bar.calls());
}

#[gpui::test]
fn search_tabs_finds_tabs_past_the_rows_listed(cx: &mut TestAppContext) {
    let mut tabs: Vec<_> = (1..=20)
        .map(|id| tab(id, &format!("https://site{id}.test/")))
        .collect();
    tabs.push(titled(30, "Last of all", "https://last.test/"));
    let mut bar = Bar::search_tabs(cx, tabs);
    assert_eq!(bar.rows().len(), shell::BAR_ROWS);
    bar.type_text("last");
    assert_eq!(bar.rows(), [("https://last.test/".to_string(), 30)]);
}

#[gpui::test]
fn a_tab_the_core_lists_moves_up_rather_than_twice(cx: &mut TestAppContext) {
    let mut bar = Bar::with_tabs(cx, vec![titled(4, "Convex", CONVEX)]);
    bar.type_text("conv");
    let open = Suggestion {
        tab: 4,
        ..page(CONVEX)
    };
    bar.suggest(
        "conv",
        vec![searching("conv"), page("https://conv.test/"), open],
    );
    let rows = bar.rows();
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0], (CONVEX.to_string(), 4));
}

#[gpui::test]
fn a_single_letter_does_not_jump_to_a_tab(cx: &mut TestAppContext) {
    let mut bar = Bar::with_tabs(cx, vec![titled(4, "Convex", CONVEX)]);
    bar.type_text("c");
    bar.suggest("c", vec![searching("c")]);
    assert_eq!(bar.rows(), [(search("c"), 0)]);
    bar.keys("enter");
    assert_eq!(
        bar.calls(),
        [format!("open {}", search("c")), "hide".into()]
    );
}

#[gpui::test]
fn typing_that_reads_as_a_url_keeps_chromes_first_row(cx: &mut TestAppContext) {
    let mut bar = Bar::with_tabs(cx, vec![titled(4, "Convex", CONVEX)]);
    bar.type_text("convex.dev");
    bar.suggest(
        "convex.dev",
        vec![page("https://convex.dev/"), searching("convex.dev")],
    );
    assert_eq!(bar.rows()[0], ("https://convex.dev/".to_string(), 0));
    bar.keys("enter");
    assert_eq!(bar.calls(), ["open https://convex.dev/", "hide"]);

    for typed in ["localhost:3000", "https://conv", "conv/docs"] {
        let mut bar = Bar::with_tabs(cx, vec![titled(4, "Convex", CONVEX)]);
        bar.type_text(typed);
        bar.suggest(typed, vec![searching(typed)]);
        assert_eq!(bar.rows()[0], (search(typed), 0), "{typed}");
    }
}

#[gpui::test]
fn an_open_tab_first_takes_the_site_search_the_first_row_hints(cx: &mut TestAppContext) {
    let tabs = vec![titled(4, "Convex", CONVEX)];
    let mut bar = Bar::with_tabs(cx, tabs.clone());
    bar.type_text("conv");
    let hint = || Suggestion {
        keyword: "conv.test".into(),
        site: "Conv".into(),
        ..searching("conv")
    };
    bar.suggest("conv", vec![hint(), page("https://conv.test/")]);
    assert_eq!(bar.rows()[0], (CONVEX.to_string(), 4));
    bar.keys("enter");
    assert_eq!(bar.calls(), ["select 4", "hide"]);

    let mut bar = Bar::with_tabs(cx, tabs);
    bar.type_text("conv");
    bar.suggest("conv", vec![hint(), page("https://conv.test/")]);
    bar.keys("tab");
    assert_eq!(bar.input(), (String::new(), 0..0));
    bar.type_text("cats");
    bar.keys("enter");
    assert_eq!(bar.calls(), ["open https://conv.test/?q=cats", "hide"]);
}

#[gpui::test]
fn a_completion_to_another_page_keeps_chromes_first_row(cx: &mut TestAppContext) {
    let mut bar = Bar::with_tabs(cx, vec![titled(4, "Convex", CONVEX)]);
    bar.type_text("conv");
    bar.suggest(
        "conv",
        vec![
            completing("https://convoy.test/", "oy.test"),
            searching("conv"),
        ],
    );
    assert_eq!(bar.rows()[0], ("https://convoy.test/".to_string(), 0));
    assert_eq!(bar.input(), ("convoy.test".into(), 4..11));
}

#[gpui::test]
fn a_completion_to_an_open_tabs_page_is_that_tabs_row(cx: &mut TestAppContext) {
    let mut bar = Bar::with_tabs(cx, vec![titled(4, "Home", "https://convex.dev/")]);
    bar.type_text("conv");
    let rows = vec![
        completing("https://convex.dev/", "ex.dev"),
        searching("conv"),
    ];
    bar.suggest("conv", rows);
    assert_eq!(
        bar.rows(),
        [("https://convex.dev/".to_string(), 4), (search("conv"), 0)]
    );
    assert_eq!(bar.input(), ("convex.dev".into(), 4..10));
    bar.keys("enter");
    assert_eq!(bar.calls(), ["select 4", "hide"]);
}

#[gpui::test]
fn of_two_matching_tabs_the_one_shown_last_is_first(cx: &mut TestAppContext) {
    let docs = "https://docs.convex.dev/";
    let tabs = vec![titled(2, "Convex docs", docs), titled(4, "Convex", CONVEX)];
    let mut bar = Bar::with_tabs(cx, tabs);
    bar.type_text("conv");
    let other = Suggestion {
        tab: 4,
        ..page(CONVEX)
    };
    bar.suggest("conv", vec![searching("conv"), other]);
    assert_eq!(
        bar.rows(),
        [
            (docs.to_string(), 2),
            (search("conv"), 0),
            (CONVEX.to_string(), 4)
        ]
    );
    bar.keys("enter");
    assert_eq!(bar.calls(), ["select 2", "hide"]);
    let mut bar = Bar::with_tabs(cx, vec![titled(2, "Convex docs", docs)]);
    bar.type_text("conv");
    let other = Suggestion {
        tab: 4,
        ..page(CONVEX)
    };
    bar.suggest("conv", vec![searching("conv"), other]);
    bar.keys("down down enter");
    assert_eq!(bar.calls(), ["select 4", "hide"]);
}

fn renamed(id: u64, name: &str, url: &str) -> shell::BarTab {
    shell::BarTab {
        renamed: true,
        ..titled(id, name, url)
    }
}

#[gpui::test]
fn the_tabs_named_rise_a_renamed_one_starting_with_the_typing_first(cx: &mut TestAppContext) {
    let tabs = vec![
        titled(2, "Convex docs", "https://docs.convex.dev/"),
        renamed(3, "My convoy", "https://convoy.test/"),
        titled(4, "Projects | Convex", CONVEX),
        renamed(5, "Conv board", "https://board.test/"),
        titled(6, "Convert units", "https://units.test/"),
    ];
    let mut bar = Bar::with_tabs(cx, tabs);
    bar.type_text("conv");
    bar.suggest("conv", vec![searching("conv"), page("https://conv.test/")]);
    let rows = bar.rows();
    let ids: Vec<u64> = rows.iter().map(|(_, tab)| *tab).collect();
    assert_eq!(ids, [5, 0, 2, 3, 0], "{rows:?}");
    assert_eq!(rows[4].0, "https://conv.test/");
    bar.keys("enter");
    assert_eq!(bar.calls(), ["select 5", "hide"]);
}

#[gpui::test]
fn the_tabs_named_rise_by_how_often_they_were_switched_to(cx: &mut TestAppContext) {
    let switched = |tab: shell::BarTab, switched| shell::BarTab { switched, ..tab };
    let tabs = vec![
        titled(2, "Convex docs", "https://docs.convex.dev/"),
        switched(titled(4, "Projects | Convex", CONVEX), 3.0),
        renamed(5, "Conv board", "https://board.test/"),
        switched(titled(6, "Convert units", "https://units.test/"), 0.5),
    ];
    let mut bar = Bar::with_tabs(cx, tabs);
    bar.type_text("conv");
    bar.suggest("conv", vec![searching("conv")]);
    let ids: Vec<u64> = bar.rows().iter().map(|(_, tab)| *tab).collect();
    assert_eq!(ids, [5, 0, 4, 6]);
}

#[gpui::test]
fn a_typed_address_an_open_tab_shows_keeps_its_row_with_the_tab_second(cx: &mut TestAppContext) {
    let home = "https://convex.dev/";
    let mut bar = Bar::with_tabs(cx, vec![titled(4, "Convex", home)]);
    bar.type_text("convex.dev");
    let listed = Suggestion {
        tab: 4,
        ..page(home)
    };
    bar.suggest(
        "convex.dev",
        vec![page(home), searching("convex.dev"), listed],
    );
    let search = search("convex.dev");
    assert_eq!(
        bar.rows(),
        [(home.to_string(), 0), (home.to_string(), 4), (search, 0)]
    );
    bar.keys("down enter");
    assert_eq!(bar.calls(), ["select 4", "hide"]);
}

#[gpui::test]
fn rows_alike_on_a_one_title_web_app_list_once(cx: &mut TestAppContext) {
    let titled_page = |url: &str, title: &str| Suggestion {
        text: title.to_string().into(),
        ..page(url)
    };
    let figma = "https://www.figma.com/design/c";
    let mut bar = Bar::with_tabs(cx, vec![titled(7, "Untitled", figma)]);
    bar.type_text("pull");
    bar.suggest(
        "pull",
        vec![
            searching("pull"),
            Suggestion {
                tab: 7,
                ..titled_page(figma, "Untitled")
            },
            titled_page("https://github.com/a/b/pulls", "Pull requests"),
            titled_page("https://github.com/c/d/pulls", "Pull requests"),
            titled_page("https://gist.github.com/e", "Pull requests"),
            titled_page("https://gitlab.test/f/pulls", "Pull requests"),
            titled_page("https://gitlab.test/g/pulls", "Pull requests"),
            titled_page("https://www.figma.com/design/h", "Untitled"),
        ],
    );
    let urls: Vec<String> = bar.rows().into_iter().map(|(url, _)| url).collect();
    assert_eq!(
        urls,
        [
            search("pull"),
            figma.to_string(),
            "https://github.com/a/b/pulls".to_string(),
            "https://gitlab.test/f/pulls".to_string(),
            "https://gitlab.test/g/pulls".to_string(),
        ]
    );
}

#[gpui::test]
fn rows_for_the_page_shown_go_last(cx: &mut TestAppContext) {
    let shown = "https://notes.test/today";
    let open = |cx: &mut TestAppContext| {
        Bar::opened(cx, Recorder::default(), |cx| {
            show(None, vec![shown.into()], Vec::new(), None, cx)
        })
    };
    let mut bar = open(cx);
    bar.type_text("notes");
    let other_tab = Suggestion {
        tab: 8,
        ..page(shown)
    };
    let rows = vec![
        searching("notes"),
        page(shown),
        other_tab,
        page("https://notes.test/"),
    ];
    bar.suggest("notes", rows);
    let notes = "https://notes.test/".to_string();
    let expected = [
        (search("notes"), 0),
        (shown.to_string(), 8),
        (notes, 0),
        (shown.into(), 0),
    ];
    assert_eq!(bar.rows(), expected);

    let mut bar = open(cx);
    bar.type_text("notes");
    bar.suggest(
        "notes",
        vec![completing(shown, ".test/today"), searching("notes")],
    );
    assert_eq!(bar.rows()[0], (shown.to_string(), 0));
}

#[gpui::test]
fn the_tab_shown_is_never_offered(cx: &mut TestAppContext) {
    let mut bar = Bar::with_tabs(cx, Vec::new());
    let docs = titled(2, "Convex docs", "https://docs.convex.dev/");
    let tabs = vec![titled(4, "Convex", CONVEX), docs];
    let editing = Some((4, SharedString::from(CONVEX)));
    bar.cx
        .cx
        .update(|cx| show(editing, Vec::new(), tabs, None, cx));
    bar.cx.run_until_parked();
    bar.type_text("conv");
    bar.suggest("conv", vec![searching("conv")]);
    assert_eq!(bar.rows()[0], ("https://docs.convex.dev/".to_string(), 2));

    let editing = Some((4, SharedString::from(CONVEX)));
    bar.cx.cx.update(|cx| {
        show(
            editing,
            Vec::new(),
            vec![titled(4, "Convex", CONVEX)],
            None,
            cx,
        )
    });
    bar.cx.run_until_parked();
    bar.type_text("conv");
    bar.suggest("conv", vec![searching("conv")]);
    assert_eq!(bar.rows(), [(search("conv"), 0)]);
}

#[test]
fn a_tab_is_named_by_the_starts_of_its_titles_words_and_its_sites_labels() {
    let url = "https://www.my-team.dashboard.convex.dev:8080/x";
    let tab = titled(1, "Projects | Convex-Dashboard", url);
    for yes in ["pro", "convex", "dash", "my", "team", "dashboard", "conv"] {
        assert!(names_tab(&tab, yes), "{yes}");
    }
    for no in ["rojects", "ex", "dev", "www", "8080", "dashboard.c"] {
        assert!(!names_tab(&tab, no), "{no}");
    }
    assert!(!names_tab(&titled(2, "Home", "data:text/html,hi"), "dat"));
    assert!(names_tab(
        &titled(3, "Home", "http://localhost:3000/"),
        "local"
    ));
}

#[test]
fn a_page_only_in_history_has_a_clock_and_an_open_tab_or_a_site_its_favicon() {
    assert_eq!(
        page("https://a.test/").icon(),
        Icon::Glyph("icons/clock.svg")
    );
    let open = Suggestion {
        tab: 3,
        ..page("https://a.test/")
    };
    assert_eq!(open.icon(), Icon::Favicon);
    let site = Suggestion {
        removable: false,
        ..page("https://wikipedia.org/")
    };
    assert_eq!(site.icon(), Icon::Favicon);
    let typed = Suggestion {
        search: true,
        ..searching("a")
    };
    assert_eq!(typed.icon(), Icon::Glyph("icons/search.svg"));
    let sum = Suggestion {
        result: Some("2".into()),
        ..Suggestion::default()
    };
    assert_eq!(sum.icon(), Icon::None);
}

#[test]
fn a_command_has_its_own_glyph_where_lucide_names_it_and_each_is_built_in() {
    use gpui::AssetSource;
    use shell::Command;
    let glyph = |command| {
        Suggestion {
            command: Some(command),
            ..Suggestion::default()
        }
        .icon()
    };
    assert_eq!(
        glyph(Command::Clear),
        Icon::Glyph("icons/brush-cleaning.svg")
    );
    assert_eq!(
        glyph(Command::ClearArchive),
        Icon::Glyph("icons/archive.svg")
    );
    assert_eq!(
        glyph(Command::CollapseFolders),
        Icon::Glyph("icons/fold-vertical.svg")
    );
    assert_eq!(glyph(Command::SeparateSplit), Icon::Glyph(COMMAND_GLYPH));
    let commands = [
        Command::Clear,
        Command::ClearCacheAndRefresh,
        Command::ClearCookiesAndRefresh,
        Command::ClearArchive,
        Command::CollapseFolders,
        Command::NewFolder,
        Command::TogglePin,
        Command::ToggleMute,
        Command::CloseTab,
        Command::ReopenClosedTab,
        Command::CopyUrl,
        Command::Find,
        Command::Back,
        Command::Forward,
        Command::Reload,
        Command::Stop,
        Command::ZoomIn,
        Command::ZoomOut,
        Command::FlipSplit,
        Command::ToggleSidebar,
        Command::SavePage,
        Command::Print,
        Command::ViewSource,
        Command::InspectElements,
        Command::JavaScriptConsole,
        Command::ManageExtensions,
        Command::RenameSpace,
        Command::NextTab,
        Command::PreviousTab,
        Command::ViewLibrary,
        Command::ViewDownloads,
        Command::ViewHistory,
        Command::Settings,
        Command::KeyboardShortcuts,
        Command::About,
        Command::Import,
        Command::NewSpace,
        Command::SiteSearchSettings,
        Command::ClearBrowsingData,
        Command::HelpCenter,
        Command::WhatsNew,
        Command::ReportProblem,
        Command::CopyBuildInfo,
        Command::PrivacyPolicy,
        Command::RestoreEarlierSidebar,
    ];
    for command in commands {
        let Icon::Glyph(path) = glyph(command) else {
            panic!("{command:?} has no glyph");
        };
        assert!(
            shell::Assets.load(path).unwrap().is_some(),
            "{path} isn't built in"
        );
    }
}

#[gpui::test]
fn the_row_under_the_pointer_has_a_plate_as_the_keys_move_the_selection(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    bar.type_text("ex");
    let rows = vec![
        searching("ex"),
        page("https://a.test/"),
        page("https://b.test/"),
    ];
    bar.suggest("ex", rows);
    bar.point_at(2);
    assert_eq!(bar.plates(), (0, Some(2)));
    bar.keys("down");
    assert_eq!(bar.plates(), (1, Some(2)));
    bar.keys("up");
    assert_eq!(bar.plates(), (0, Some(2)));
    bar.keys("down down");
    assert_eq!(bar.plates(), (2, None));
    bar.keys("down");
    assert_eq!(bar.plates(), (0, Some(2)));
    bar.keys("enter");
    assert_eq!(
        bar.calls(),
        [format!("open {}", search("ex")), "hide".into()]
    );
}

#[gpui::test]
fn the_pointer_moving_takes_the_plate_with_it(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    bar.type_text("ex");
    bar.suggest(
        "ex",
        vec![
            searching("ex"),
            page("https://a.test/"),
            page("https://b.test/"),
        ],
    );
    bar.point_at(1);
    assert_eq!(bar.plates(), (0, Some(1)));
    bar.point_at(2);
    assert_eq!(bar.plates(), (0, Some(2)));
}

#[gpui::test]
fn a_click_on_the_url_field_opens_the_bar_over_it_and_cmd_l_centred(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    assert_eq!(
        bar.shown(),
        ["centred 169 above the middle, 765 wide, radius 20"]
    );
    let field = Bounds::new(point(px(8.), px(46.)), size(px(244.), px(36.)));
    bar.edit("https://example.com/", Some(field));
    assert_eq!(bar.shown(), ["at 8 44, 350 wide, radius 20"]);
    assert!(bar.over_field());
    assert_eq!(bar.input(), ("https://example.com/".into(), 0..20));
    bar.edit("https://example.com/", None);
    assert_eq!(
        bar.shown(),
        ["centred 169 above the middle, 765 wide, radius 20"]
    );
    assert!(!bar.over_field());
}

#[gpui::test]
fn over_the_field_the_window_is_as_tall_as_what_the_bar_draws(cx: &mut TestAppContext) {
    let tabs = vec![
        titled(4, "Projects", CONVEX),
        titled(2, "Inbox", "https://mail.test/"),
    ];
    let mut bar = Bar::with_tabs(cx, tabs);
    assert_eq!(
        bar.asked_height(),
        height(2),
        "centred, with the Space's tabs"
    );
    let field = Bounds::new(point(px(8.), px(46.)), size(px(244.), px(36.)));
    let url = "https://example.com/";
    bar.edit(url, Some(field));
    assert_eq!(
        bar.last_show(),
        (BAR_LEVEL, Some(FIELD_INPUT)),
        "the input row, before it shows"
    );
    assert_eq!(bar.drawn_over_field(), FIELD_INPUT);
    bar.type_text("ex");
    bar.suggest("ex", vec![searching("ex"), page("https://a.test/")]);
    assert_eq!(bar.drawn_over_field(), bar.asked_height());
    assert_eq!(bar.asked_height(), field_height(2));
    let many: Vec<_> = (0..7)
        .map(|at| page(&format!("https://{at}.test/")))
        .collect();
    bar.type_text("x");
    bar.suggest("exx", many);
    assert_eq!(bar.drawn_over_field(), bar.asked_height());
    assert_eq!(bar.asked_height(), field_height(ROWS_SHOWN));
    bar.type_text("q");
    bar.suggest("exxq", Vec::new());
    assert_eq!(bar.asked_height(), FIELD_INPUT, "no rows left");
    assert_eq!(bar.drawn_over_field(), FIELD_INPUT);
    bar.type_text("z");
    bar.suggest(
        "exxqz",
        (0..7)
            .map(|at| page(&format!("https://{at}.test/")))
            .collect(),
    );
    bar.keys("escape");
    bar.edit(url, Some(field));
    assert_eq!(
        bar.last_show(),
        (BAR_LEVEL, Some(FIELD_INPUT)),
        "after the taller panel"
    );
    bar.edit(url, None);
    assert_eq!(bar.last_show(), (Level::Popover, Some(height(0))));
    bar.edit(url, Some(field));
    assert_eq!(
        bar.last_show(),
        (BAR_LEVEL, Some(FIELD_INPUT)),
        "after the centred one"
    );
    assert_eq!(bar.drawn_over_field(), FIELD_INPUT);
}

#[gpui::test]
fn over_the_field_the_shadow_ends_within_a_row_below_the_panel(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    let field = Bounds::new(point(px(8.), px(46.)), size(px(244.), px(36.)));
    bar.edit("https://example.com/", Some(field));
    let (level, _) = bar.last_show();
    assert!(
        level.reach().below < FIELD_INPUT,
        "{level:?} reaches {:?}",
        level.reach()
    );
    bar.edit("https://example.com/", None);
    assert_eq!(
        bar.last_show().0,
        Level::Popover,
        "the centred bar floats as menus do (#4402)"
    );
}

#[gpui::test]
fn cmd_t_or_cmd_l_closes_the_open_bar(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    let browser: Rc<RefCell<Vec<shell::Command>>> = Rc::default();
    let ran = browser.clone();
    bar.cx.cx.update(|cx| {
        cx.on_action(move |run: &shell::Run, _| ran.borrow_mut().push(run.0));
    });
    bar.type_text("ex");
    bar.run(shell::Command::NewTab);
    assert_eq!(bar.calls(), ["dismiss"]);
    bar.edit("https://example.com/", None);
    bar.run(shell::Command::EditUrl);
    bar.run(shell::Command::NewTab);
    assert_eq!(bar.calls(), ["dismiss", "dismiss"]);
    bar.run(shell::Command::CopyUrl);
    assert_eq!(bar.calls(), Vec::<String>::new());
    assert_eq!(*browser.borrow(), [shell::Command::CopyUrl]);
}

#[gpui::test]
fn the_bar_is_closed_as_it_asks_to_go(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    bar.keys("escape");
    assert_eq!(bar.calls(), ["dismiss"]);
    assert!(!bar.is_open());
    assert!(
        !bar.follow(Vec::new()),
        "a Space shown since opens no new tab"
    );

    let mut bar = Bar::new(cx);
    assert!(
        bar.follow(Vec::new()),
        "the open bar opens a new tab in the Space shown"
    );
    bar.calls();
    bar.run(shell::Command::NewTab);
    assert_eq!(bar.calls(), ["dismiss"]);
    assert!(!bar.is_open());
    assert!(
        !bar.follow(Vec::new()),
        "a Space shown since opens no new tab"
    );
}

#[gpui::test]
fn each_load_says_what_was_typed(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    bar.edit("https://example.com/", None);
    bar.type_text("http://example.org");
    bar.keys("enter");
    assert_eq!(bar.typed(), ["http://example.org"], "↩ in the tab");
    let mut bar = Bar::new(cx);
    bar.type_text("http://example.net");
    bar.keys("enter");
    assert_eq!(bar.typed(), ["http://example.net"], "↩ in a new tab");
    let mut bar = Bar::new(cx);
    bar.type_text("http://example.net");
    bar.keys("cmd-enter");
    assert_eq!(bar.typed(), ["http://example.net"], "⌘↩'s tab behind");
    let mut bar = Bar::new(cx);
    bar.type_text("http://exa");
    bar.suggest(
        "http://exa",
        vec![completing("http://example.com/", "mple.com")],
    );
    bar.keys("enter");
    assert_eq!(bar.typed(), ["http://exa"], "↩ on a completion");
}

#[gpui::test]
fn a_choice_gives_the_keyboard_back_unless_it_took_it(cx: &mut TestAppContext) {
    let rows = || vec![searching("12*7"), page("https://a.test/12*7")];
    let mut bar = Bar::new(cx);
    bar.type_text("12*7");
    bar.suggest("12*7", rows());
    bar.calls();
    bar.click_row(1);
    assert_eq!(bar.calls(), ["hide", "copy 84"]);
    assert!(
        bar.page_keyboard().is_empty(),
        "a copy gave the page the keyboard"
    );

    let mut bar = Bar::new(cx);
    bar.type_text("12*7");
    bar.suggest("12*7", rows());
    bar.calls();
    bar.click_row(2);
    assert_eq!(
        bar.page_keyboard(),
        ["open https://a.test/12*7, hide"],
        "the page gone to didn't take the keyboard"
    );

    let mut bar = Bar::new(cx);
    bar.type_text("ex");
    bar.calls();
    bar.keys("escape");
    assert_eq!(bar.calls(), ["dismiss"]);
    assert!(bar.page_keyboard().is_empty());
}

#[gpui::test]
fn escape_while_composing_keeps_the_bar(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    bar.type_text("にほん");
    bar.calls();
    bar.compose("にほんご");
    bar.keys("escape");
    assert!(bar.is_open(), "Esc while composing closed the bar");
    assert_eq!(bar.calls(), Vec::<String>::new());
}

#[gpui::test]
fn return_gives_the_page_it_goes_to_the_keyboard(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    bar.edit("chrome://board/1", None);
    bar.type_text("example.org");
    bar.keys("enter");
    assert_eq!(
        bar.page_keyboard(),
        ["navigate 1 https://example.org/, hide"],
        "a page loaded in the tab shown"
    );
    bar.calls();
    bar.edit("https://example.org/", None);
    bar.keys("enter");
    assert_eq!(
        bar.page_keyboard(),
        ["hide, reload 1"],
        "the page loaded again"
    );
    bar.calls();
    let mut bar = Bar::new(cx);
    bar.type_text("example.com");
    bar.keys("enter");
    assert_eq!(
        bar.page_keyboard(),
        ["open https://example.com/, hide"],
        "a page in a new tab"
    );
    bar.calls();
    bar.edit("https://example.com/", None);
    bar.type_text("docs.new");
    bar.suggest("docs.new", vec![page("https://docs.new/")]);
    bar.keys("enter");
    assert_eq!(
        bar.page_keyboard(),
        ["open https://docs.new/, hide"],
        "a new document from a tab's URL, in a new tab"
    );
    bar.calls();
    let mut bar = Bar::with_tabs(cx, vec![tab(4, "https://a.test/")]);
    bar.keys("enter");
    assert_eq!(bar.calls(), ["select 4", "hide"]);
    assert!(bar.page_keyboard().is_empty(), "a tab already open");

    let mut bar = Bar::new(cx);
    bar.host.agents_page.set(true);
    bar.edit("https://agent.test/", None);
    bar.type_text("example.org");
    bar.keys("enter");
    assert_eq!(bar.calls(), ["navigate 1 https://example.org/", "hide"]);
    bar.edit("https://agent.test/", None);
    bar.keys("enter");
    assert_eq!(bar.calls(), ["hide", "reload 1"]);
    let mut bar = Bar::new(cx);
    bar.host.agents_page.set(true);
    bar.type_text("example.com");
    bar.keys("enter");
    assert_eq!(bar.calls(), ["open https://example.com/", "hide"]);
    assert!(bar.page_keyboard().is_empty(), "an agent's page");
}

#[gpui::test]
fn return_on_the_url_it_opened_on_reloads(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    bar.edit("https://example.com/", None);
    bar.keys("enter");
    assert_eq!(bar.calls(), ["hide", "reload 1"]);
    bar.edit("https://example.com/", None);
    bar.type_text("example.org");
    bar.keys("enter");
    assert_eq!(bar.calls(), ["navigate 1 https://example.org/", "hide"]);
    let mut bar = Bar::new(cx);
    bar.type_text("example.com");
    bar.keys("enter");
    assert_eq!(bar.calls(), ["open https://example.com/", "hide"]);
}

#[gpui::test]
fn a_copied_address_keeps_its_scheme(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    bar.edit("https://example.com/a?b=1", None);
    bar.cx.dispatch_action(text_input::Copy);
    let copied = bar.cx.read_from_clipboard().and_then(|item| item.text());
    assert_eq!(copied.as_deref(), Some("https://example.com/a?b=1"));
}

fn suggestions(text: &str, hosts: &[&str]) -> Vec<Suggestion> {
    let pages = hosts.iter().map(|host| page(&format!("https://{host}/")));
    std::iter::once(searching(text)).chain(pages).collect()
}

fn type_and_suggest(bar: &mut Bar, text: &str, rows: Vec<Suggestion>) {
    bar.type_text(text);
    bar.suggest(text, rows);
}

#[gpui::test]
fn one_letter_lists_quit_after_the_suggestions(cx: &mut TestAppContext) {
    let mut bar = Bar::with_commands_but(cx, &[shell::Command::FocusAgentQuestion]);
    type_and_suggest(&mut bar, "q", suggestions("q", &["quora.com"]));
    let quit = concat!("Quit ", env!("PRODUCT_NAME"), " ⌘Q");
    assert_eq!(
        bar.listed(),
        [search("q"), "https://quora.com/".into(), quit.into()]
    );
}

#[gpui::test]
fn copy_puts_copy_url_above_the_search_row(cx: &mut TestAppContext) {
    let mut bar = Bar::with_commands(cx);
    type_and_suggest(&mut bar, "copy", suggestions("copy", &["copy.com"]));
    let expected = [
        "Copy URL ⇧⌘C".to_string(),
        search("copy"),
        "Copy URL as Markdown ⌥⇧⌘C".into(),
        "Copy Build Info".into(),
        "New Window ⌘N".into(),
        "Duplicate Current Tab".into(),
        "Duplicate Board".into(),
        "https://copy.com/".into(),
    ];
    assert_eq!(bar.listed(), expected);
    bar.keys("enter");
    assert_eq!(bar.calls(), ["hide"]);
}

#[gpui::test]
fn clear_lists_clear_today_first_and_collapse_last(cx: &mut TestAppContext) {
    let mut bar = Bar::with_commands(cx);
    type_and_suggest(&mut bar, "clear", suggestions("clear", &["clearhaus.com"]));
    let expected = [
        "Clear Today ⇧⌘K".to_string(),
        search("clear"),
        "Clear Cache and Refresh".into(),
        "Clear Cookies and Refresh".into(),
        "Clear Archive".into(),
        "Clear History…".into(),
        "Clear Browsing Data… ⇧⌘⌫".into(),
        "https://clearhaus.com/".into(),
        "Collapse All Folders".into(),
    ];
    assert_eq!(bar.listed(), expected);
}

#[gpui::test]
fn a_word_of_the_name_puts_the_best_first_and_the_rest_after(cx: &mut TestAppContext) {
    let mut bar = Bar::with_commands(cx);
    type_and_suggest(&mut bar, "split", suggestions("split", &["splitwise.com"]));
    let expected = [
        "Add Split View ⌃+".to_string(),
        search("split"),
        "https://splitwise.com/".into(),
        "Close this Split Pane ⌃⇧-".into(),
        "Separate Page from Split View".into(),
        "Expand Current Split".into(),
        "Flip Split View".into(),
        "Convert to Vertical Split View".into(),
        "Convert to Horizontal Split View".into(),
        "New Note Split".into(),
    ];
    assert_eq!(bar.listed(), expected);
    bar.keys("cmd-a");
    type_and_suggest(&mut bar, "library", suggestions("library", &[]));
    assert_eq!(
        bar.listed(),
        ["Open Library… ⇧⌘L".to_string(), search("library")]
    );
}

#[gpui::test]
fn tab_in_an_empty_field_lists_only_the_commands(cx: &mut TestAppContext) {
    let mut bar = Bar::with_commands(cx);
    bar.keys("tab");
    let all = bar.listed();
    assert!(all.len() > shell::BAR_ROWS, "{all:?}");
    assert_eq!(all[0], "Pin Tab ⌘D");
    type_and_suggest(&mut bar, "split", suggestions("split", &["splitwise.com"]));
    let only = [
        "Add Split View ⌃+",
        "Close this Split Pane ⌃⇧-",
        "Separate Page from Split View",
        "Expand Current Split",
        "Flip Split View",
        "Convert to Vertical Split View",
        "Convert to Horizontal Split View",
        "New Note Split",
    ];
    assert_eq!(bar.listed(), only);
    bar.keys("shift-cmd-enter");
    assert!(bar.calls().is_empty());
    bar.keys("enter");
    assert_eq!(bar.calls(), ["hide"]);

    for leave in ["escape", "shift-tab", "home backspace"] {
        let mut bar = Bar::with_commands(cx);
        bar.keys("tab");
        bar.type_text("sp");
        bar.keys(leave);
        assert_eq!(bar.input().0, "sp", "{leave}");
        assert!(bar.calls().is_empty(), "{leave}");
        bar.suggest("sp", suggestions("sp", &["spotify.com"]));
        assert_eq!(
            bar.listed()[..2],
            [search("sp"), "https://spotify.com/".into()],
            "{leave}"
        );
    }
}

#[gpui::test]
fn slash_space_lists_only_the_commands(cx: &mut TestAppContext) {
    let mut bar = Bar::with_commands(cx);
    bar.type_text("/");
    bar.type_text(" ");
    assert_eq!(bar.input(), (String::new(), 0..0));
    bar.type_text("flip");
    assert_eq!(bar.listed(), ["Flip Split View"]);
    bar.keys("home backspace");
    assert_eq!(bar.input(), ("/ flip".into(), 2..2));
    bar.suggest("/ flip", vec![searching("/ flip")]);
    assert_eq!(bar.listed()[0], search("/ flip"));

    let mut bar = Bar::with_commands(cx);
    bar.type_text("a/");
    bar.type_text(" ");
    assert_eq!(bar.input(), ("a/ ".into(), 3..3));
}

#[gpui::test]
fn search_tabs_keeps_tab_for_the_next_row(cx: &mut TestAppContext) {
    let tabs = vec![tab(4, "https://a.test/"), tab(5, "https://b.test/")];
    let mut bar = Bar::search_tabs(cx, tabs);
    bar.keys("tab enter");
    assert_eq!(bar.calls(), ["select 5", "hide"]);
}

#[gpui::test]
fn another_space_shown_lists_its_tabs_and_asks_again(cx: &mut TestAppContext) {
    let mut bar = Bar::with_tabs(cx, vec![tab(4, "https://a.test/")]);
    assert!(bar.follow(vec![tab(9, "https://b.test/")]));
    assert_eq!(bar.rows(), [("https://b.test/".to_string(), 9)]);
    bar.type_text("exa");
    bar.suggest(
        "exa",
        vec![
            completing("https://example.com/", "mple.com"),
            searching("exa"),
        ],
    );
    bar.host.asked.take();
    assert!(bar.follow(Vec::new()));
    assert_eq!(bar.input(), ("exa".into(), 3..3));
    assert!(bar.rows().is_empty());
    assert_eq!(bar.host.asked.take(), [("exa".to_string(), false)]);
    bar.suggest("exa", vec![searching("exa"), page("https://exa.test/")]);
    bar.keys("down enter");
    assert_eq!(bar.calls(), ["open https://exa.test/", "hide"]);
    assert!(!bar.follow(vec![tab(4, "https://a.test/")]));
    assert!(bar.host.asked.take().is_empty());
}

#[gpui::test]
fn the_url_bar_of_the_space_before_opens_a_new_tab(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    bar.edit("https://example.com/", None);
    assert!(bar.follow(vec![tab(9, "https://b.test/")]));
    assert_eq!(bar.input(), (String::new(), 0..0));
    assert_eq!(bar.rows(), [("https://b.test/".to_string(), 9)]);
    bar.type_text("example.org");
    bar.keys("enter");
    assert_eq!(bar.calls(), ["open https://example.org/", "hide"]);

    let mut bar = Bar::new(cx);
    bar.edit("https://example.com/", None);
    bar.type_text("example.org");
    bar.follow(Vec::new());
    assert_eq!(bar.input().0, "example.org");
    bar.keys("enter");
    assert_eq!(bar.calls(), ["open https://example.org/", "hide"]);
}

#[gpui::test]
fn the_url_bar_of_a_tab_no_longer_shown_opens_a_new_tab(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    bar.edit("https://example.com/", None);
    assert!(bar.show_tab(2));
    assert_eq!(bar.input(), (String::new(), 0..0));
    bar.type_text("example.org");
    bar.keys("enter");
    assert_eq!(bar.calls(), ["open https://example.org/", "hide"]);

    let mut bar = Bar::new(cx);
    bar.edit("https://example.com/", None);
    bar.type_text("example.org");
    assert!(bar.show_tab(2));
    assert_eq!(bar.input().0, "example.org");
    bar.keys("enter");
    assert_eq!(bar.calls(), ["open https://example.org/", "hide"]);

    let mut bar = Bar::new(cx);
    bar.edit("https://example.com/", None);
    assert!(!bar.show_tab(1));
    bar.type_text("example.org");
    bar.keys("enter");
    assert_eq!(bar.calls(), ["navigate 1 https://example.org/", "hide"]);

    let mut bar = Bar::new(cx);
    assert!(!bar.show_tab(2));
    bar.type_text("example.org");
    bar.keys("enter");
    assert_eq!(bar.calls(), ["open https://example.org/", "hide"]);

    let mut bar = Bar::new(cx);
    let pane = Bounds::new(point(px(400.), px(10.)), size(px(400.), px(600.)));
    let card = Bounds::new(point(px(10.), px(10.)), size(px(800.), px(600.)));
    bar.cx.cx.update(|cx| show_split(3, pane, card, cx));
    assert!(!bar.show_tab(2));
    assert_eq!(bar.calls(), ["dismiss"]);
}

#[gpui::test]
fn the_other_bars_follow_another_space_as_they_can(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    bar.type_text("duck.test");
    bar.suggest("duck.test", vec![hinting("duck.test")]);
    bar.keys("tab");
    bar.type_text("cats");
    bar.follow(Vec::new());
    assert_eq!(bar.input().0, "duck.test cats");

    let mut bar = Bar::search_tabs(cx, vec![tab(4, "https://a.test/")]);
    assert!(!bar.follow(vec![tab(9, "https://b.test/"), tab(8, "https://c.test/")]));
    assert_eq!(
        bar.rows(),
        [
            ("https://b.test/".to_string(), 9),
            ("https://c.test/".into(), 8)
        ]
    );

    let mut bar = Bar::new(cx);
    let pane = Bounds::new(point(px(400.), px(10.)), size(px(400.), px(600.)));
    let card = Bounds::new(point(px(10.), px(10.)), size(px(800.), px(600.)));
    bar.cx.cx.update(|cx| show_split(3, pane, card, cx));
    assert!(!bar.follow(Vec::new()));
    assert_eq!(bar.calls(), ["dismiss"]);
}

#[gpui::test]
fn the_commands_only_list_follows_another_space(cx: &mut TestAppContext) {
    let mut bar = Bar::with_commands(cx);
    bar.keys("tab");
    bar.type_text("flip");
    bar.follow(Vec::new());
    assert_eq!(bar.input().0, "flip");
    assert_eq!(bar.listed(), ["Flip Split View"]);
}

#[gpui::test]
fn space_puts_new_space_first(cx: &mut TestAppContext) {
    let mut bar = Bar::with_commands(cx);
    type_and_suggest(&mut bar, "space", suggestions("space", &["spacex.com"]));
    let expected = [
        "New Space…".to_string(),
        search("space"),
        "https://spacex.com/".into(),
        "Rename Space".into(),
        "Export Space as Markdown…".into(),
        "Next Space ⌥⌘→".into(),
        "Previous Space ⌥⌘←".into(),
        "Stop Recording Trace".into(),
    ];
    assert_eq!(bar.listed(), expected);
}

#[gpui::test]
fn a_hidden_word_finds_its_command(cx: &mut TestAppContext) {
    let mut bar = Bar::with_commands(cx);
    type_and_suggest(&mut bar, "duplicate", suggestions("duplicate", &[]));
    let expected = [
        "Duplicate Current Tab".to_string(),
        search("duplicate"),
        "Duplicate Board".into(),
        "New Window ⌘N".into(),
    ];
    assert_eq!(bar.listed(), expected);
    bar.keys("cmd-a");
    type_and_suggest(&mut bar, "hide", suggestions("hide", &[]));
    let expected = [
        "Hide Sidebar ⌘S".to_string(),
        search("hide"),
        "Collapse Pinned Tabs".into(),
        "Toggle Sidebar ⌘S".into(),
    ];
    assert_eq!(bar.listed(), expected);
}

#[gpui::test]
fn close_archives_the_tab_until_the_window_is_named(cx: &mut TestAppContext) {
    let mut bar = Bar::with_commands_but(cx, &[shell::Command::CloseSplitPane]);
    for typed in ["close", "clos"] {
        type_and_suggest(&mut bar, typed, suggestions(typed, &[]));
        let listed = bar.listed();
        assert_eq!(
            listed[..2],
            ["Archive Tab ⌘W".to_string(), search(typed)],
            "{typed}"
        );
        assert!(
            listed[2..].contains(&"Close Window ⇧⌘W".to_string()),
            "{typed}: {listed:?}"
        );
        bar.keys("cmd-a");
    }
    type_and_suggest(&mut bar, "close", suggestions("close", &[]));
    bar.keys("enter");
    assert_eq!(bar.calls(), ["hide"]);

    let mut bar = Bar::with_commands_but(cx, &[shell::Command::CloseSplitPane]);
    type_and_suggest(&mut bar, "close w", suggestions("close w", &[]));
    assert_eq!(
        bar.listed(),
        ["Close Window ⇧⌘W".to_string(), search("close w")]
    );
}

#[gpui::test]
fn a_site_completing_puts_every_command_after_the_suggestions(cx: &mut TestAppContext) {
    let mut bar = Bar::with_commands(cx);
    bar.type_text("tab");
    let hosts = [
        "tabs.test",
        "tablet.test",
        "table.test",
        "tableau.test",
        "tabel.test",
    ];
    let mut rows = vec![
        completing("https://tabelog.com/", "elog.com"),
        searching("tab"),
    ];
    rows.extend(
        hosts
            .iter()
            .chain(&["a.test", "b.test", "c.test"])
            .map(|host| page(&format!("https://{host}/"))),
    );
    bar.suggest("tab", rows);
    let listed = bar.listed();
    assert_eq!(listed.len(), shell::BAR_ROWS);
    assert_eq!(listed[0], "https://tabelog.com/");
    let commands = [
        "Pin Tab ⌘D",
        "Next Tab ⌥⌘↓",
        "Search Tabs… ⇧⌘A",
        "Archive Tab ⌘W",
        "Clear Today ⇧⌘K",
    ];
    assert_eq!(listed[10..], commands);
}

#[gpui::test]
fn the_list_scrolls_to_keep_the_selection_in_view(cx: &mut TestAppContext) {
    let mut bar = Bar::with_commands(cx);
    bar.cx.simulate_resize(window(WIDTH, height(ROWS_SHOWN)));
    type_and_suggest(
        &mut bar,
        "c",
        suggestions("c", &["c1.test", "c2.test", "c3.test"]),
    );
    assert_eq!(bar.listed().len(), shell::BAR_ROWS);
    let in_view = |bar: &mut Bar, index: usize| {
        bar.window
            .read_with(&bar.cx.cx, |bar, _| {
                let (list, offset) = (bar.scroll.bounds(), bar.scroll.offset().y);
                let row = bar.scroll.bounds_for_item(index).expect("no such row");
                list.top() <= row.top() + offset && row.bottom() + offset <= list.bottom()
            })
            .unwrap()
    };
    assert!(!in_view(&mut bar, 8));
    for _ in 0..8 {
        bar.keys("down");
    }
    assert_eq!(bar.plates().0, 8);
    bar.cx
        .simulate_resize(window(WIDTH, height(ROWS_SHOWN) + 1.));
    bar.cx.run_until_parked();
    assert!(in_view(&mut bar, 8));
    assert!(!in_view(&mut bar, 0));
}

#[gpui::test]
fn the_bars_window_is_called_the_command_bar(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    bar.cx.simulate_a11y_activation();
    let tree = bar.cx.a11y_tree().expect("GPUI built a tree");
    let root = tree
        .tree
        .as_ref()
        .expect("the first tree has its root")
        .root;
    let window = (tree.nodes.iter())
        .find(|(id, _)| *id == root)
        .map(|(_, node)| (node.role(), node.label()));
    assert_eq!(window, Some((Role::Window, Some("Command Bar"))));
}

#[gpui::test]
fn a_screen_reader_hears_the_selected_row_as_the_keys_move_it(cx: &mut TestAppContext) {
    use gpui::accesskit::{Live, Role};
    let mut bar = Bar::new(cx);
    bar.cx.simulate_a11y_activation();
    bar.type_text("do");
    let docs = page("https://docs.test/");
    let docs = Suggestion {
        text: "Docs".into(),
        detail: "docs.test".into(),
        tab: 7,
        ..docs
    };
    bar.suggest(
        "do",
        vec![
            Suggestion {
                text: "do".into(),
                ..searching("do")
            },
            docs,
        ],
    );
    let tree = bar.cx.a11y_tree().expect("GPUI built a tree");
    let nodes = |role: Role| -> Vec<_> {
        tree.nodes
            .iter()
            .filter(|(_, node)| node.role() == role)
            .cloned()
            .collect()
    };

    let field = &nodes(Role::TextInput)[0];
    assert_eq!(field.1.label(), Some("Search or enter address"));
    assert_eq!(field.1.value(), Some("do"));
    assert_eq!(tree.focus, field.0);
    let list = &nodes(Role::ListBox)[0];
    assert_eq!(list.1.label(), Some("Suggestions"));
    let options: Vec<_> = (nodes(Role::ListBoxOption).iter())
        .map(|(_, node)| (node.label().unwrap().to_owned(), node.is_selected()))
        .collect();
    assert_eq!(
        options,
        [
            ("do".into(), Some(true)),
            ("Docs, docs.test, Switch to Tab".into(), Some(false))
        ]
    );
    let status = &nodes(Role::Status)[0].1;
    assert_eq!(
        (status.live(), status.value(), status.label()),
        (Some(Live::Polite), Some("do, 1 of 2"), Some("do, 1 of 2"))
    );

    bar.keys("down");
    let tree = bar.cx.a11y_tree().expect("GPUI built a tree");
    let status = tree
        .nodes
        .iter()
        .find(|(_, node)| node.role() == Role::Status)
        .unwrap();
    let said = Some("Docs, docs.test, Switch to Tab, 2 of 2");
    assert_eq!((status.1.value(), status.1.label()), (said, said));
}

struct MenuWindow;

impl crate::menu::Host for MenuWindow {
    fn show(&self, _: gpui::Bounds<gpui::Pixels>, _: &[gpui::Bounds<gpui::Pixels>]) {}
    fn hide(&self) {}
}

#[gpui::test]
fn the_inputs_menu_is_ilos_and_pastes_and_goes(cx: &mut TestAppContext) {
    use crate::menu;
    cx.update(|cx| menu::open(Rc::new(MenuWindow), cx))
        .expect("no window for the menu");
    cx.update(|cx| {
        cx.set_global(menu::field_menu(Rc::new(|_, request, cx| {
            let area = gpui::Bounds::new(point(px(0.), px(0.)), gpui::size(px(2000.), px(2000.)));
            menu::show(menu::Request { area, ..request }, cx);
        })))
    });
    let mut bar = Bar::new(cx);
    bar.type_text("something else");
    let right_click = |bar: &mut Bar| {
        let at = at(200., HEIGHT / 2.);
        bar.cx
            .simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
        bar.cx
            .simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
        bar.cx.run_until_parked();
    };
    let choose = |bar: &mut Bar, title: &str| {
        let chosen = bar.cx.cx.update(|cx| menu::choose(title, cx));
        bar.cx.run_until_parked();
        chosen
    };
    right_click(&mut bar);
    assert!(!choose(&mut bar, "Cut"), "Cut with nothing selected");
    assert!(!choose(&mut bar, "Copy"), "Copy with nothing selected");
    assert!(choose(&mut bar, "Select All"));
    let focused = bar.window.update(&mut bar.cx.cx, |bar, window, cx| {
        bar.input.read(cx).focus_handle(cx).is_focused(window)
    });
    assert!(focused.unwrap(), "the field lost the keyboard to its menu");
    right_click(&mut bar);
    bar.copy_text("  example.org\n");
    assert!(choose(&mut bar, "Paste and Go"));
    assert_eq!(bar.calls(), ["open https://example.org/", "hide"]);
}

#[gpui::test]
fn shift_f10_opens_the_fields_menu_on_its_first_item(cx: &mut TestAppContext) {
    use crate::menu;
    let window = cx
        .update(|cx| menu::open(Rc::new(MenuWindow), cx))
        .expect("no window for the menu");
    let mut in_menu = VisualTestContext::from_window(window.into(), cx);
    in_menu.simulate_a11y_activation();
    cx.update(|cx| {
        cx.set_global(menu::field_menu(Rc::new(|_, request, cx| {
            let area = gpui::Bounds::new(point(px(0.), px(0.)), gpui::size(px(2000.), px(2000.)));
            menu::show(menu::Request { area, ..request }, cx);
        })))
    });
    let mut bar = Bar::new(cx);
    bar.type_text("docs");
    bar.copy_text(".test");
    bar.keys("shift-f10");
    in_menu.run_until_parked();
    let tree = in_menu.a11y_tree().expect("GPUI built a tree");
    let focused = tree
        .nodes
        .iter()
        .find(|(id, _)| *id == tree.focus)
        .map(|(_, node)| node);
    assert_eq!(
        focused.and_then(|node| node.label()),
        Some("Paste"),
        "Cut and Copy are dimmed"
    );
    in_menu.simulate_keystrokes("enter");
    bar.cx.run_until_parked();
    let text = bar.window.update(&mut bar.cx.cx, |bar, _, cx| {
        bar.input.read(cx).text().to_owned()
    });
    assert_eq!(text.unwrap(), "docs.test");
}

#[gpui::test]
fn a_typed_new_address_opens_its_new_document_in_a_new_tab(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    bar.type_text("meet");
    bar.suggest("meet", vec![searching("meet")]);
    assert_eq!(bar.listed(), [search("meet")]);
    bar.type_text(".");
    bar.suggest("meet.", vec![page("https://meet./"), searching("meet.")]);
    assert_eq!(
        bar.listed(),
        ["https://meet.new/", "https://meet./", &search("meet.")]
    );
    let named = bar
        .window
        .read_with(&bar.cx.cx, |bar, _| bar.rows[0].text.clone())
        .unwrap();
    assert_eq!(named, "New Google Meet");
    bar.keys("enter");
    assert_eq!(bar.calls(), ["open https://meet.new/", "hide"]);

    bar.edit("https://example.com/", None);
    bar.type_text("docs.new");
    bar.suggest(
        "docs.new",
        vec![page("https://docs.new/"), searching("docs.new")],
    );
    assert_eq!(bar.listed(), ["https://docs.new/", &search("docs.new")]);
    bar.keys("enter");
    assert_eq!(bar.calls(), ["open https://docs.new/", "hide"]);
}

#[gpui::test]
fn cmd_and_option_backspace_ask_again_and_leave_a_site_search(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    bar.type_text("cats and dogs");
    bar.host.asked.take();
    bar.keys("alt-backspace");
    assert_eq!(bar.input(), ("cats and ".into(), 9..9));
    assert_eq!(
        bar.host.asked.take().last().map(|(text, _)| text.as_str()),
        Some("cats and ")
    );
    bar.keys("left left left left cmd-backspace");
    assert_eq!(bar.input(), ("and ".into(), 0..0));
    assert_eq!(
        bar.host.asked.take().last().map(|(text, _)| text.as_str()),
        Some("and ")
    );

    for key in ["cmd-backspace", "alt-backspace"] {
        let mut bar = Bar::new(cx);
        bar.type_text("duck.test");
        bar.suggest("duck.test", vec![hinting("duck.test")]);
        bar.keys("tab");
        bar.keys(key);
        assert_eq!(bar.input(), ("duck.test".into(), 9..9), "{key}");
    }
}

#[gpui::test]
fn the_bar_takes_the_keyboard_back_while_it_shows(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    bar.activate();
    assert_eq!(bar.calls(), Vec::<String>::new());
    bar.cx.deactivate_window();
    assert_eq!(bar.calls(), ["take keyboard"]);
    bar.activate();
    assert!(bar.field_focused());
    bar.type_text("cats");
    assert_eq!(bar.input(), ("cats".into(), 4..4));
    assert_eq!(bar.calls(), Vec::<String>::new());

    bar.keys("escape");
    assert_eq!(bar.calls(), ["dismiss"]);
    bar.cx.cx.update(dismissed);
    bar.cx.deactivate_window();
    assert_eq!(bar.calls(), Vec::<String>::new());
}

#[gpui::test]
fn the_bar_keeps_the_focus_in_its_field(cx: &mut TestAppContext) {
    let mut bar = Bar::new(cx);
    bar.activate();
    let blur = |bar: &mut Bar| {
        (bar.window
            .update(&mut bar.cx.cx, |_, window, cx| window.blur(cx)))
        .unwrap();
        bar.cx.run_until_parked();
    };
    blur(&mut bar);
    assert!(bar.field_focused());
    bar.type_text("cats");
    assert_eq!(bar.input(), ("cats".into(), 4..4));

    bar.keys("escape");
    bar.cx.cx.update(dismissed);
    blur(&mut bar);
    assert!(!bar.field_focused(), "a closed bar leaves the focus be");
    bar.edit("https://cats.test/", None);
    assert!(bar.field_focused());
    bar.type_text("dogs");
    assert_eq!(bar.input(), ("dogs".into(), 4..4));
}

impl Bar {
    fn with_agents(cx: &mut TestAppContext, listed: &[(&str, Option<&str>)]) -> Self {
        let host = Recorder {
            agents: RefCell::new(agents(listed)),
            ..Recorder::default()
        };
        Bar::open(cx, Vec::new(), host)
    }

    fn threads(&mut self) -> Vec<bool> {
        self.window
            .read_with(&self.cx.cx, |bar, _| {
                bar.rows.iter().map(Suggestion::starts_thread).collect()
            })
            .unwrap()
    }

    fn composer(&mut self) -> (bool, String) {
        self.window
            .read_with(&self.cx.cx, |bar, cx| {
                (bar.ask.is_some(), bar.input.read(cx).text().to_string())
            })
            .unwrap()
    }

    fn choices(&mut self) -> (String, String) {
        self.window
            .read_with(&self.cx.cx, |bar, _| {
                let tier = bar.ask.as_ref().map(|ask| ask.tier).unwrap_or_default();
                (tier.label().to_string(), bar.model_chip().1)
            })
            .unwrap()
    }

    fn choice_menu(&mut self, model: bool) -> (Vec<String>, Chosen) {
        self.shown_menu(match model {
            true => CommandBar::model_menu,
            false => CommandBar::level_menu,
        })
        .expect("no menu showed")
    }

    fn effort_menu(&mut self) -> Option<(Vec<String>, Chosen)> {
        self.shown_menu(CommandBar::effort_menu)
    }

    fn effort_said(&mut self) -> Option<String> {
        (self.window)
            .read_with(&self.cx.cx, |bar, _| bar.effort_words().map(String::from))
            .unwrap()
    }

    fn menu_of(&mut self, id: &'static str) -> Option<(Vec<String>, Chosen)> {
        self.shown_menu(match id {
            PLUS_ID => CommandBar::open_add_menu_for_test,
            FILES => CommandBar::files_menu,
            FOLDER => CommandBar::folder_menu,
            MODEL => CommandBar::model_menu,
            _ => CommandBar::level_menu,
        })
    }

    fn shown_menu(
        &mut self,
        open: fn(&mut CommandBar, &mut Window, &mut Context<CommandBar>),
    ) -> Option<(Vec<String>, Chosen)> {
        self.menu_after(|bar| {
            (bar.window)
                .update(&mut bar.cx.cx, |bar, window, cx| open(bar, window, cx))
                .unwrap();
        })
    }

    fn menu_after(&mut self, act: impl FnOnce(&mut Self)) -> Option<(Vec<String>, Chosen)> {
        let shown: Rc<RefCell<Option<(Vec<MenuEntry>, Chosen)>>> = Rc::default();
        let into = shown.clone();
        self.cx.update(|_, cx| {
            cx.set_global(crate::menu::EntriesMenu(Rc::new(
                move |items, _, _, _, chosen, _| *into.borrow_mut() = Some((items, chosen)),
            )))
        });
        self.cx.run_until_parked();
        act(self);
        let (items, chosen) = shown.borrow_mut().take()?;
        let rows = (items.iter())
            .map(|item| {
                let mark = match (item.header, item.checked, item.enabled) {
                    _ if item.field => "? ",
                    _ if item.offer => "~ ",
                    (true, _, _) => "# ",
                    (_, true, _) => "✓ ",
                    (_, _, false) => "- ",
                    _ => "",
                };
                let out = if item.out { " ↗" } else { "" };
                match &item.detail {
                    Some(detail) => format!("{mark}{} ({detail}){out}", item.title),
                    None => format!("{mark}{}{out}", item.title),
                }
            })
            .collect();
        Some((rows, chosen))
    }

    fn drawn(&mut self, at: impl Fn(&CommandBar) -> Option<Bounds<Pixels>>) -> bool {
        self.cx.run_until_parked();
        (self.window)
            .update(&mut self.cx.cx, |bar, window, _| {
                window.refresh();
                bar.plus.forget();
                bar.files_at.set(None);
                bar.folder_at.set(None);
            })
            .unwrap();
        self.cx.run_until_parked();
        (self.window)
            .read_with(&self.cx.cx, |bar, _| at(bar).is_some())
            .unwrap()
    }

    fn add(&mut self, paths: Vec<std::path::PathBuf>) {
        let (rows, chosen) = self.menu_of(PLUS_ID).expect("the plus showed no menu");
        let last = [crate::plus::FILE, crate::plus::FOLDER].map(|row| MenuEntry::label(row));
        assert!(rows.ends_with(&last.map(String::from)), "{rows:?}");
        let folder = paths.iter().all(|path| path.is_dir());
        self.pick(chosen, rows.len() - 2 + usize::from(folder));
        assert!(self.cx.did_prompt_for_paths(), "no panel opened");
        self.cx.simulate_path_prompt_response(|asked| {
            let offers = match folder {
                true => asked.directories && !asked.files && !asked.multiple,
                false => asked.files && !asked.directories && asked.multiple,
            };
            assert!(offers, "the panel offers what its row doesn't say");
            Some(paths)
        });
        self.cx.run_until_parked();
        assert_eq!(
            self.calls(),
            ["take keyboard"],
            "the bar didn't take the keyboard back as the panel answered"
        );
    }

    fn pick(&mut self, chosen: Chosen, at: usize) {
        self.cx
            .update(|window, cx| chosen(crate::menu::Closed::Chose(at), window, cx));
        self.cx.run_until_parked();
    }

    fn switch(&mut self) -> Option<(bool, String)> {
        let placeholder = self.placeholder();
        self.window
            .read_with(&self.cx.cx, |bar, _| {
                bar.shows_switch().then(|| bar.ask.is_some())
            })
            .unwrap()
            .map(|thread| (thread, placeholder))
    }

    fn placeholder(&mut self) -> String {
        self.window
            .read_with(&self.cx.cx, |bar, cx| {
                bar.input.read(cx).placeholder().to_string()
            })
            .unwrap()
    }

    fn click_half(&mut self, half: usize) {
        (self.cx).simulate_resize(window(WIDTH, height(ROWS_SHOWN)));
        self.cx.run_until_parked();
        let drawn = (self.window)
            .read_with(&self.cx.cx, |bar, _| bar.switch_drawn.borrow()[half])
            .unwrap()
            .expect("no switch drawn");
        (self.cx).simulate_click(drawn.center(), Modifiers::none());
        self.cx.run_until_parked();
    }

    fn commands_only(&mut self) -> bool {
        self.window
            .read_with(&self.cx.cx, |bar, _| bar.commands.is_some())
            .unwrap()
    }

    fn chip_and_hint(&mut self) -> (Option<String>, bool, bool) {
        self.window
            .update(&mut self.cx.cx, |bar, _, cx| {
                let chip = bar.mode_name().map(String::from);
                (chip, bar.ask.is_some(), bar.offers_ask(cx))
            })
            .unwrap()
    }
}

#[gpui::test]
fn tab_makes_what_is_typed_a_task(cx: &mut TestAppContext) {
    let mut bar = Bar::with_agents(cx, &[("claude", None), ("codex", None)]);
    bar.type_text("flight here next friday");
    assert_eq!(bar.chip_and_hint(), (None, false, true), "⇥ isn't offered");
    let asked = bar.host.asked.borrow().len();
    bar.keys("tab");
    assert_eq!(bar.chip_and_hint(), (None, true, false));
    assert_eq!(bar.plates().0, 0, "the composer lists rows");
    assert_eq!(
        bar.choices(),
        ("Work on pages".into(), "claude · Haiku".into())
    );
    assert_eq!(bar.calls(), ["asking true"]);
    bar.type_text(" under 150");
    assert_eq!(bar.host.asked.borrow().len(), asked);
    assert_eq!(bar.input().0, "flight here next friday under 150");
    bar.keys("enter");
    assert_eq!(
        bar.calls(),
        ["task claude flight here next friday under 150"]
    );
    assert!(!bar.is_open());
}

#[gpui::test]
fn shift_enter_in_the_composer_starts_a_line_and_the_bar_grows(cx: &mut TestAppContext) {
    let mut bar = Bar::with_agents(cx, &[("claude", None)]);
    bar.type_text("flights to Lisbon");
    bar.keys("tab");
    bar.calls();
    let one_line = bar.asked_height();
    bar.keys("shift-enter");
    bar.type_text("under 150");
    assert!(bar.calls().is_empty(), "⇧↩ sent nothing");
    assert_eq!(bar.input().0, "flights to Lisbon\nunder 150");
    assert!(bar.asked_height() > one_line, "the bar grew a row");
    bar.keys("enter");
    assert_eq!(bar.calls(), ["task claude flights to Lisbon\nunder 150"]);
}

#[gpui::test]
fn the_composers_menus_pick_its_level_and_model(cx: &mut TestAppContext) {
    let mut bar = Bar::with_agents(cx, &[("claude", None), ("codex", None)]);
    bar.type_text("compare the two");
    bar.keys("tab");
    let (rows, chosen) = bar.choice_menu(false);
    assert_eq!(
        rows,
        [
            "Look only",
            "✓ Work on pages",
            "Full access",
            "- ",
            &format!("- {}", super::choices::NEVER_GETS),
        ]
    );
    bar.pick(chosen, 2);
    let (rows, chosen) = bar.choice_menu(true);
    assert_eq!(
        rows,
        [
            "? Search models",
            &settings_heading(Cli::Claude),
            "✓ Haiku",
            "Sonnet",
            &settings_heading(Cli::Codex),
            "Codex",
            "- ",
            "Settings ↗",
        ]
    );
    bar.pick(chosen, 5);
    assert_eq!(bar.choices(), ("Full access".into(), "Codex".into()));
    bar.calls();
    bar.keys("enter");
    assert_eq!(
        bar.calls(),
        ["task codex compare the two at full with \"\""]
    );
}

#[gpui::test]
fn a_trigger_wears_its_plate_while_its_menu_is_open(cx: &mut TestAppContext) {
    let mut bar = Bar::with_agents(cx, &[("claude", None)]);
    bar.type_text("plan the week");
    bar.keys("tab");
    let open = |bar: &mut Bar| {
        (bar.window)
            .read_with(&bar.cx.cx, |bar, _| bar.menu_open)
            .unwrap()
    };
    assert_eq!(open(&mut bar), None, "a trigger has a plate at rest");
    let (_, chosen) = bar.choice_menu(true);
    assert_eq!(open(&mut bar), Some("composer-model"));
    bar.cx
        .update(|window, cx| chosen(crate::menu::Closed::Otherwise, window, cx));
    bar.cx.run_until_parked();
    assert_eq!(
        open(&mut bar),
        None,
        "the plate stayed after the menu closed"
    );
    assert_eq!(
        bar.choices(),
        ("Work on pages".into(), "claude · Haiku".into())
    );
    let (_, chosen) = bar.choice_menu(false);
    assert_eq!(open(&mut bar), Some("composer-level"));
    bar.pick(chosen, 0);
    assert_eq!(open(&mut bar), None);
    assert_eq!(bar.choices().0, "Look only");
}

#[gpui::test]
fn the_model_menus_search_picks_only_from_its_list(cx: &mut TestAppContext) {
    use crate::menu;
    let window = cx
        .update(|cx| menu::open(Rc::new(MenuWindow), cx))
        .expect("no window for the menu");
    let mut in_menu = VisualTestContext::from_window(window.into(), cx);
    cx.update(|cx| {
        cx.set_global(menu::entries_menu(Rc::new(|_, request, cx| {
            let area = gpui::Bounds::new(point(px(0.), px(0.)), gpui::size(px(2000.), px(2000.)));
            menu::show(menu::Request { area, ..request }, cx);
        })))
    });
    let mut bar = Bar::with_agents(cx, &[("claude", None)]);
    bar.type_text("plan the week");
    bar.keys("tab");
    let open = |bar: &mut Bar| {
        (bar.window)
            .update(&mut bar.cx.cx, |bar, window, cx| {
                bar.model_menu(window, cx);
            })
            .unwrap();
        bar.cx.run_until_parked();
    };
    open(&mut bar);
    in_menu.simulate_keystrokes("s o n enter");
    bar.cx.run_until_parked();
    assert_eq!(bar.choices().1, "claude · Sonnet");

    open(&mut bar);
    in_menu.simulate_keystrokes("o p u s enter");
    bar.cx.run_until_parked();
    assert_eq!(
        bar.choices().1,
        "claude · Sonnet",
        "a model named by what was typed"
    );
    in_menu.simulate_keystrokes("escape");
    bar.cx.run_until_parked();
    let (plate, focused) = bar
        .window
        .update(&mut bar.cx.cx, |bar, window, cx| {
            (
                bar.menu_open,
                bar.input.read(cx).focus_handle(cx).is_focused(window),
            )
        })
        .unwrap();
    assert_eq!(plate, None, "the trigger kept its plate after esc");
    assert!(focused, "the composer lost the keyboard to the menu");
    assert_eq!(bar.choices().1, "claude · Sonnet");
    assert!(!bar.calls().iter().any(|call| call.contains("opus")));
}

#[gpui::test]
fn the_effort_trigger_reads_its_pick(cx: &mut TestAppContext) {
    let mut bar = Bar::with_agents(cx, &[("claude", None)]);
    bar.type_text("plan the week");
    bar.keys("tab");
    assert_eq!(bar.effort_said().as_deref(), Some("Effort"));
    let (rows, chosen) = bar.effort_menu().expect("no effort menu for Claude");
    assert_eq!(rows, ["Low", "Medium", "High", "Extra high", "Max"]);
    bar.pick(chosen, 2);
    assert_eq!(bar.effort_said().as_deref(), Some("High"));
    let (rows, chosen) = bar.effort_menu().unwrap();
    assert_eq!(rows, ["Low", "Medium", "✓ High", "Extra high", "Max"]);
    bar.pick(chosen, 2);
    assert_eq!(bar.effort_said().as_deref(), Some("Effort"));
    let (rows, chosen) = bar.effort_menu().unwrap();
    assert_eq!(rows, ["Low", "Medium", "High", "Extra high", "Max"]);
    bar.pick(chosen, 2);
    bar.calls();
    bar.keys("enter");
    assert_eq!(bar.calls(), ["task claude plan the week effort high"]);
}

#[gpui::test]
fn the_effort_menu_checks_the_models_own_default_and_passes_none_for_it(cx: &mut TestAppContext) {
    let claude = TaskAgent {
        id: "claude".into(),
        name: "claude".into(),
        default_id: Some("opus".into()),
        efforts: vec![(String::new(), efforts_of("claude").to_vec())],
        models: [
            ("opus", "Opus 5.5"),
            ("legacy", "Opus 4.7"),
            ("old", "Haiku 4.5"),
        ]
        .map(|(id, name)| (id.to_string(), name.to_string()))
        .to_vec(),
        ..TaskAgent::default()
    };
    assert_eq!(effort_default_on(&claude, ""), Some("medium"));
    assert_eq!(effort_default_on(&claude, "legacy"), Some("xhigh"));
    assert_eq!(effort_default_on(&claude, "old"), None);
    let host = Recorder {
        agents: RefCell::new(Some(TaskAgents {
            agents: vec![claude],
            known: true,
            signed_out: Vec::new(),
            first: Some("claude".into()),
        })),
        ..Recorder::default()
    };
    let mut bar = Bar::open(cx, Vec::new(), host);
    bar.type_text("plan the week");
    bar.keys("tab");
    assert_eq!(bar.effort_said().as_deref(), Some("Medium"));
    let (rows, chosen) = bar.effort_menu().unwrap();
    assert_eq!(rows, ["Low", "✓ Medium", "High", "Extra high", "Max"]);
    bar.pick(chosen, 2);
    assert_eq!(bar.effort_said().as_deref(), Some("High"));
    let (rows, chosen) = bar.effort_menu().unwrap();
    assert_eq!(rows, ["Low", "Medium", "✓ High", "Extra high", "Max"]);
    bar.pick(chosen, 1);
    assert_eq!(bar.effort_said().as_deref(), Some("Medium"));
    bar.calls();
    bar.keys("enter");
    assert_eq!(
        bar.calls(),
        ["task claude plan the week"],
        "the default row passes no level"
    );
}

#[gpui::test]
fn the_composer_opens_on_settings_effort(cx: &mut TestAppContext) {
    let mut bar = Bar::with_agents(cx, &[("claude", None)]);
    bar.host.last.borrow_mut().effort = Some("high");
    bar.type_text("plan the week");
    bar.keys("tab");
    assert_eq!(bar.effort_said().as_deref(), Some("High"));
    let (rows, _) = bar.effort_menu().unwrap();
    assert_eq!(rows, ["Low", "Medium", "✓ High", "Extra high", "Max"]);
    bar.calls();
    bar.keys("enter");
    assert_eq!(bar.calls(), ["task claude plan the week effort high"]);
}

#[test]
fn settings_effort_is_the_composers_effort_menu() {
    let levels = Cli::Claude.efforts();
    let (picks, items) = effort_choices(levels, None, Some("max"));
    assert_eq!(
        picks,
        levels
            .iter()
            .map(|level| Some(*level).filter(|level| *level != "max"))
            .collect::<Vec<_>>()
    );
    assert_eq!(items[0].title.as_ref(), "Low");
    let checked: Vec<_> = (picks.iter().zip(&items))
        .filter(|(_, item)| item.checked)
        .map(|(pick, _)| *pick)
        .collect();
    assert_eq!(checked, [None]);
    let (picks, items) = effort_choices(levels, Some("medium"), Some("max"));
    assert_eq!(picks[1], None);
    assert!(items[4].checked && !items[1].checked);
    assert_eq!(picks[4], Some("max"));
    assert!(
        effort_choices(Cli::Codex.efforts(), None, Some("max"))
            .0
            .is_empty()
    );
}

#[gpui::test]
fn every_effort_row_passes_a_level_from_the_programs_list(cx: &mut TestAppContext) {
    let listed = crate::agents::runner::Cli::Claude.efforts();
    let mut passed = Vec::new();
    for row in 0..listed.len() {
        let mut bar = Bar::with_agents(cx, &[("claude", None)]);
        bar.type_text("plan the week");
        bar.keys("tab");
        let (rows, chosen) = bar.effort_menu().unwrap();
        assert_eq!(rows.len(), listed.len(), "a row with no level: {rows:?}");
        bar.pick(chosen, row);
        bar.calls();
        bar.keys("enter");
        let call = bar.calls().concat();
        passed.push(
            call.split_once(" effort ")
                .map(|(_, level)| level.to_string()),
        );
    }
    let levels: Vec<_> = passed.iter().flatten().map(String::as_str).collect();
    assert_eq!(levels, listed);
}

#[gpui::test]
fn codex_has_no_effort_trigger(cx: &mut TestAppContext) {
    let mut bar = Bar::with_agents(cx, &[("codex", None)]);
    bar.type_text("plan the week");
    bar.keys("tab");
    assert_eq!(bar.effort_said(), None);
    assert!(bar.effort_menu().is_none(), "Codex takes no effort");
}

#[test]
fn a_level_with_no_word_is_the_programs_own_capitalised() {
    assert_eq!(effort_name("xhigh"), "Extra high");
    assert_eq!(effort_name("ultra"), "Ultra");
}

#[gpui::test]
fn the_composer_opens_as_it_last_started_a_thread(cx: &mut TestAppContext) {
    let host = Recorder {
        agents: RefCell::new(agents(&[("claude", None), ("codex", None)])),
        last: RefCell::new(Opens {
            tier: Tier::Look,
            model: Some(("claude".into(), "sonnet".into())),
            effort: None,
        }),
        ..Recorder::default()
    };
    let mut bar = Bar::open(cx, Vec::new(), host);
    bar.type_text("read the menu");
    bar.keys("tab");
    assert_eq!(
        bar.choices(),
        ("Look only".into(), "claude · Sonnet".into())
    );
    bar.calls();
    bar.keys("enter");
    assert_eq!(
        bar.calls(),
        ["task claude read the menu at look with \"sonnet\""]
    );
}

#[gpui::test]
fn the_ask_is_left_as_site_search_is(cx: &mut TestAppContext) {
    let mut bar = Bar::with_agents(cx, &[("claude", None)]);
    bar.type_text("book it");
    bar.keys("tab");
    bar.calls();
    bar.keys("shift-tab");
    assert_eq!(bar.chip_and_hint(), (None, false, true));
    assert_eq!(bar.calls(), ["asking false"]);
    assert_eq!(bar.input().0, "book it");

    bar.keys("tab");
    bar.keys("home backspace");
    assert_eq!(bar.chip_and_hint().1, false);
    assert_eq!(bar.input().0, "book it");

    let mut bar = Bar::with_agents(cx, &[("claude", None)]);
    bar.type_text("book it");
    bar.keys("tab");
    bar.calls();
    bar.keys("escape");
    assert!(
        !bar.is_open(),
        "Esc left the composer rather than closing it"
    );
    assert_eq!(bar.calls(), ["asking false", "dismiss"]);
}

#[gpui::test]
fn an_ask_from_a_page_takes_no_tab_of_the_users(cx: &mut TestAppContext) {
    let url = "https://lisbon.example/guide";
    let host = Recorder {
        agents: RefCell::new(agents(&[("claude", None)])),
        ..Recorder::default()
    };
    let mut bar = Bar::opened(cx, host, |cx| {
        show(None, vec![url.into()], vec![tab(7, url)], None, cx)
    });
    bar.type_text("book it");
    bar.keys("tab");
    assert_eq!(bar.chip_and_hint(), (None, true, false));
    bar.calls();
    bar.keys("enter");
    assert_eq!(bar.calls(), ["task claude book it"]);
}

#[gpui::test]
fn leaving_the_composer_asks_nothing_for_the_kept_words(cx: &mut TestAppContext) {
    let asked = |bar: &mut Bar| -> Vec<String> {
        (bar.host.asked.take().into_iter())
            .map(|(text, _)| text)
            .collect()
    };
    for back in ["tab", "shift-tab", "escape"] {
        let mut bar = Bar::with_agents(cx, &[("claude", None)]);
        bar.type_text("book");
        bar.keys("tab");
        bar.type_text(" a table for two");
        asked(&mut bar);
        bar.keys(back);
        assert_eq!(
            asked(&mut bar),
            Vec::<String>::new(),
            "{back} sent the words"
        );
        if back == "escape" {
            continue;
        }
        assert_eq!(
            bar.input().0,
            "book a table for two",
            "{back} lost the words"
        );
        bar.type_text("!");
        assert_eq!(asked(&mut bar), ["book a table for two!"]);
    }
}

#[gpui::test]
fn the_bar_says_e1_and_the_composer_ask_anything(cx: &mut TestAppContext) {
    let mut bar = Bar::with_agents(cx, &[("claude", None)]);
    assert_eq!(bar.placeholder(), "Search or enter address");
    bar.keys("tab");
    assert_eq!(bar.placeholder(), "Ask anything");
    bar.keys("tab");
    assert_eq!(bar.placeholder(), "Search or enter address");

    *bar.host.agents.borrow_mut() = agents(&[]);
    bar.cx.cx.update(task_agents_changed);
    bar.cx.run_until_parked();
    assert_eq!(bar.placeholder(), "Search or enter address");
}

#[gpui::test]
fn tab_and_the_switch_go_between_search_and_ask_in_the_new_tab_bar(cx: &mut TestAppContext) {
    let mut bar = Bar::with_agents(cx, &[("claude", None)]);
    assert_eq!(
        bar.switch(),
        Some((false, "Search or enter address".into()))
    );
    assert!(
        !bar.threads().contains(&true),
        "an empty bar offered New Thread"
    );

    bar.keys("tab");
    assert_eq!(bar.composer(), (true, String::new()));
    assert_eq!(bar.switch(), Some((true, "Ask anything".into())));
    assert_eq!(bar.calls(), ["asking true"]);
    bar.keys("tab");
    assert_eq!(bar.composer(), (false, String::new()));
    assert_eq!(
        bar.switch(),
        Some((false, "Search or enter address".into()))
    );

    bar.type_text("book a table");
    bar.keys("tab");
    assert_eq!(bar.composer(), (true, "book a table".into()));
    bar.keys("tab");
    assert_eq!(bar.composer(), (false, "book a table".into()));

    bar.click_half(0);
    assert_eq!(
        bar.composer(),
        (false, "book a table".into()),
        "a click on Search, the half it's in, moved it"
    );
    bar.click_half(1);
    assert_eq!(
        bar.composer(),
        (true, "book a table".into()),
        "a click on Ask didn't"
    );
    bar.click_half(1);
    assert_eq!(
        bar.composer(),
        (true, "book a table".into()),
        "a click on Ask, the half it's in, moved it"
    );
    bar.click_half(0);
    assert_eq!(
        bar.composer(),
        (false, "book a table".into()),
        "a click on Search didn't go back"
    );
    assert!(bar.is_open(), "a click on the switch closed the bar");
}

#[gpui::test]
fn with_no_assistant_ready_the_new_tab_bar_shows_no_switch(cx: &mut TestAppContext) {
    let mut bar = Bar::with_agents(cx, &[]);
    if let Some(offered) = bar.host.agents.borrow_mut().as_mut() {
        offered.signed_out = vec![("codex".into(), "Codex".into())];
        offered.first = Some("codex".into());
    }
    bar.cx.cx.update(task_agents_changed);
    bar.cx.run_until_parked();
    assert_eq!(bar.switch(), None);
    assert_eq!(bar.placeholder(), "Search or enter address");
    bar.keys("tab");
    assert_eq!(bar.composer(), (true, String::new()));
    assert_eq!(
        bar.choices().1,
        "Sign In to Codex",
        "⇥ didn't offer setting one up"
    );
    assert_eq!(bar.switch(), None, "the composer showed the switch");
    assert_eq!(bar.placeholder(), "Ask anything");

    let mut off = Bar::new(cx);
    assert_eq!(off.switch(), None, "threads off showed the switch");
    off.keys("tab");
    assert_eq!(off.composer(), (false, String::new()));
    assert!(
        off.commands_only(),
        "⇥ with threads off didn't list the commands"
    );
}

#[gpui::test]
fn only_tab_grows_the_bar_into_the_composer_and_back(cx: &mut TestAppContext) {
    let typed = "flights to lisbon";
    let rows = || vec![searching(typed), page("https://flights.test/")];
    let opened = |cx: &mut TestAppContext| {
        let mut bar = Bar::with_agents(cx, &[("claude", None)]);
        bar.type_text(typed);
        bar.suggest(typed, rows());
        bar
    };
    let mut bar = opened(cx);
    assert_eq!(bar.threads(), [false, false], "a row offers a thread");
    bar.calls();
    bar.keys("enter");
    assert!(!bar.is_open(), "↩ on the first row didn't go");
    assert!(
        !bar.calls().iter().any(|call| call.starts_with("asking")),
        "↩ on the first row started a thread"
    );

    let mut bar = opened(cx);
    bar.keys("tab");
    assert_eq!(
        bar.composer(),
        (true, typed.into()),
        "⇥ didn't grow the bar"
    );
    assert!(
        !bar.threads().contains(&true),
        "the composer lists New Thread"
    );
    bar.keys("tab");
    assert_eq!(bar.composer(), (false, typed.into()), "⇥ didn't go back");
    assert!(bar.is_open());
}

#[gpui::test]
fn return_committing_japanese_in_the_composer_starts_nothing(cx: &mut TestAppContext) {
    let mut bar = Bar::with_agents(cx, &[("claude", None)]);
    bar.type_text("東京の");
    bar.keys("tab");
    bar.calls();
    bar.compose("ほてる");
    bar.keys("enter");
    assert!(bar.is_open(), "↩ while composing closed the composer");
    assert_eq!(
        bar.calls(),
        Vec::<String>::new(),
        "↩ while composing started"
    );
    bar.input_method(|input, window, cx| input.replace_text_in_range(None, "ホテル", window, cx));
    assert!(bar.is_open());
    assert_eq!(bar.calls(), Vec::<String>::new());
    bar.keys("enter");
    assert_eq!(bar.calls(), ["task claude 東京のホテル"]);
}

#[gpui::test]
fn a_level_picked_while_composing_japanese_keeps_the_words(cx: &mut TestAppContext) {
    let mut bar = Bar::with_agents(cx, &[("claude", None)]);
    bar.type_text("東京の");
    bar.keys("tab");
    bar.compose("ほてる");
    bar.calls();
    let (_, chosen) = bar.choice_menu(false);
    bar.pick(chosen, 2);
    assert!(bar.composing(), "the pick ended the composition");
    assert_eq!(bar.calls(), Vec::<String>::new(), "the pick started");
    assert_eq!(bar.choices().0, "Full access");
    bar.input_method(|input, window, cx| input.replace_text_in_range(None, "ホテル", window, cx));
    bar.keys("enter");
    assert_eq!(bar.calls(), ["task claude 東京のホテル at full"]);
}

#[gpui::test]
fn agents_at_their_limit_or_none_ready(cx: &mut TestAppContext) {
    let mut bar = Bar::with_agents(cx, &[("claude", Some("18:00")), ("codex", None)]);
    bar.type_text("summarise this");
    bar.keys("tab");
    assert_eq!(bar.choices().1, "Codex");
    let (rows, _) = bar.choice_menu(true);
    assert_eq!(
        rows[1..5],
        [
            &settings_heading(Cli::Claude),
            "- Haiku (Limit resets 18:00)",
            "- Sonnet (Limit resets 18:00)",
            &settings_heading(Cli::Codex),
        ]
    );

    let mut bar = Bar::with_agents(cx, &[]);
    bar.host.agents.borrow_mut().as_mut().unwrap().signed_out =
        vec![("codex".into(), "Codex".into())];
    bar.edit("", None);
    bar.type_text("summarise this");
    assert_eq!(bar.chip_and_hint(), (None, false, false));
    bar.keys("tab");
    assert_eq!(bar.choices().1, SIGN_IN);
    let opened = bar.shown_menu(|bar, window, cx| bar.go(&Go, window, cx));
    assert!(opened.is_some(), "↩ did nothing");
    assert!(!bar.calls().iter().any(|call| call.starts_with("task")));
    assert!(bar.is_open());
    let (rows, chosen) = bar.choice_menu(true);
    assert_eq!(
        rows,
        [
            "? Search models",
            &settings_heading(Cli::Codex),
            "~ Sign In ↗",
            "- ",
            "Settings ↗"
        ]
    );
    bar.pick(chosen, 2);
    assert_eq!(bar.calls(), ["sign in codex"]);
    assert!(bar.is_open());
    let (_, chosen) = bar.choice_menu(true);
    bar.pick(chosen, 4);
    assert_eq!(bar.calls(), ["asking false", "hide", "set up agents"]);
    bar.cx
        .update(|_, cx| show(None, Vec::new(), Vec::new(), None, cx));
    bar.cx.run_until_parked();
    assert!(
        !bar.calls().iter().any(|call| call.starts_with("asking")),
        "the bar opened again ended an ask"
    );

    let mut bar = Bar::new(cx);
    bar.type_text("summarise this");
    bar.suggest(
        "summarise this",
        vec![searching("summarise this"), page("https://a.test/")],
    );
    bar.keys("tab");
    assert_eq!(bar.chip_and_hint(), (None, false, false));
    assert_eq!(bar.plates().0, 1);
}

#[gpui::test]
fn a_private_window_offers_no_task(cx: &mut TestAppContext) {
    let host = Recorder {
        agents: RefCell::new(agents(&[("claude", None), ("codex", None)])),
        private: true,
        ..Recorder::default()
    };
    let mut bar = Bar::open(cx, Vec::new(), host);
    let asked = "when does the rijksmuseum open";
    bar.type_text(asked);
    bar.suggest(
        asked,
        vec![
            searching(asked),
            page("https://www.rijksmuseum.nl/en/visit"),
        ],
    );
    assert_eq!(
        bar.chip_and_hint(),
        (None, false, false),
        "Ask ⇥ is offered"
    );
    bar.keys("tab");
    bar.cx.cx.update(task_agents_changed);
    bar.cx.run_until_parked();
    assert_eq!(
        bar.chip_and_hint(),
        (None, false, false),
        "⇥ asked an agent"
    );
    let tasks = bar.window.read_with(&bar.cx.cx, |bar, _| {
        bar.rows.iter().any(|row| row.task.is_some())
    });
    assert!(!tasks.unwrap(), "a row is a task's");
    assert_eq!(bar.plates().0, 1);
    bar.keys("enter");
    assert_eq!(
        bar.calls(),
        ["open https://www.rijksmuseum.nl/en/visit", "hide"]
    );
}

#[gpui::test]
fn the_ask_lists_the_agents_as_the_browser_learns(cx: &mut TestAppContext) {
    let mut bar = Bar::with_agents(cx, &[]);
    *bar.host.agents.borrow_mut() = Some(TaskAgents::default());
    bar.edit("", None);
    bar.type_text("book a table");
    assert_eq!(
        bar.chip_and_hint(),
        (None, false, true),
        "Ask ⇥ isn't offered while unknown"
    );
    bar.keys("tab");
    assert_eq!(bar.choices().1, SIGN_IN);
    *bar.host.agents.borrow_mut() = agents(&[("codex", None)]);
    bar.cx.cx.update(task_agents_changed);
    bar.cx.run_until_parked();
    assert_eq!(bar.choices().1, "Codex");
    bar.keys("enter");
    assert!(bar.calls().contains(&"task codex book a table".to_string()));
}

#[gpui::test]
fn the_last_started_stays_named_while_signed_out(cx: &mut TestAppContext) {
    let mut bar = Bar::with_agents(cx, &[("claude", None)]);
    *bar.host.last.borrow_mut() = Opens {
        model: Some(("codex".into(), String::new())),
        ..Opens::default()
    };
    if let Some(offered) = bar.host.agents.borrow_mut().as_mut() {
        offered.signed_out = vec![("codex".into(), "Codex".into())];
    }
    bar.cx.cx.update(task_agents_changed);
    bar.cx.run_until_parked();
    bar.type_text("pick a seat");
    bar.keys("tab");
    assert_eq!(bar.choices().1, "Sign In to Codex");
    bar.host.calls.borrow_mut().clear();
    bar.keys("enter");
    assert_eq!(bar.calls(), ["sign in codex"], "↩ on one signed out");
    assert_eq!(bar.composer(), (true, "pick a seat".to_string()));
    let (rows, chosen) = (bar.shown_menu(CommandBar::model_menu)).expect("the chip opened no menu");
    assert_eq!(rows[1], "~ Sign In to Codex ↗", "{rows:?}");
    assert_eq!(
        rows[2],
        settings_heading(Cli::Claude),
        "the others after it"
    );
    let sign_ins = rows.iter().filter(|row| row.contains("Sign In")).count();
    assert_eq!(sign_ins, 1, "Codex was offered twice: {rows:?}");
    assert!(bar.calls().is_empty(), "the click signed in");
    bar.pick(chosen, 1);
    assert_eq!(bar.calls(), ["sign in codex"], "its first row");
    assert_eq!(bar.composer(), (true, "pick a seat".to_string()));
    *bar.host.agents.borrow_mut() = agents(&[("claude", None), ("codex", None)]);
    bar.cx.cx.update(task_agents_changed);
    bar.cx.run_until_parked();
    assert_eq!(bar.calls(), [] as [&str; 0], "it sent by itself");
    assert_eq!(bar.choices().1, "Codex");
    bar.keys("enter");
    let calls = bar.calls();
    assert_eq!(calls, [r#"task codex pick a seat with """#]);
}

#[gpui::test]
fn enter_before_the_agents_are_learned_starts_the_thread_once_they_are(cx: &mut TestAppContext) {
    let mut bar = Bar::with_agents(cx, &[]);
    *bar.host.agents.borrow_mut() = Some(TaskAgents::default());
    bar.edit("", None);
    bar.type_text("pick a seat");
    bar.keys("tab");
    bar.keys("enter");
    let started = |bar: &Bar| (bar.calls().iter()).any(|call| call.starts_with("task "));
    assert!(!started(&bar), "a thread started with no agent learned");
    *bar.host.agents.borrow_mut() = agents(&[("claude", None)]);
    bar.cx.cx.update(task_agents_changed);
    bar.cx.run_until_parked();
    assert!(
        bar.calls().contains(&"task claude pick a seat".to_string()),
        "the ↩ was lost: {:?}",
        bar.calls()
    );
}

#[gpui::test]
fn a_held_enter_goes_with_the_ask(cx: &mut TestAppContext) {
    let started = |bar: &Bar| (bar.calls().iter()).any(|call| call.starts_with("task "));
    let mut bar = Bar::with_agents(cx, &[]);
    *bar.host.agents.borrow_mut() = Some(TaskAgents::default());
    bar.edit("", None);
    bar.type_text("pick a seat");
    bar.keys("tab");
    bar.keys("enter");
    bar.keys("escape");
    *bar.host.agents.borrow_mut() = agents(&[("claude", None)]);
    bar.cx.cx.update(task_agents_changed);
    bar.cx.run_until_parked();
    assert!(!started(&bar), "a left ask started: {:?}", bar.calls());

    let mut bar = Bar::with_agents(cx, &[]);
    *bar.host.agents.borrow_mut() = Some(TaskAgents::default());
    bar.edit("", None);
    bar.type_text("pick a seat");
    bar.keys("tab");
    bar.keys("enter");
    *bar.host.agents.borrow_mut() = agents(&[]);
    bar.cx.cx.update(task_agents_changed);
    bar.cx.run_until_parked();
    assert!(
        !started(&bar),
        "none ready, yet one started: {:?}",
        bar.calls()
    );
    *bar.host.agents.borrow_mut() = agents(&[("claude", None)]);
    bar.cx.cx.update(task_agents_changed);
    bar.cx.run_until_parked();
    assert!(!started(&bar), "a spent ↩ started later: {:?}", bar.calls());
}

#[gpui::test]
fn the_spaces_menu_lists_its_spaces_and_filters_them(cx: &mut TestAppContext) {
    use shell::Command::MoveToSpace;

    let swatch = crate::menu::Swatch {
        from: 0x3f9d5b,
        to: 0x7fcf9b,
    };
    let space = |space, name: &str| shell::BarSpace {
        space,
        name: name.into(),
        swatch,
    };
    let spaces = vec![space(1, "Home"), space(2, "Side Project"), space(4, "Work")];
    let at = Bounds::new(point(px(516.), px(43.5)), gpui::size(px(240.), px(50.)));
    let mut bar = Bar::opened(cx, Recorder::default(), |cx| show_spaces(spaces, at, cx));
    assert_eq!(bar.shown(), ["at 516 43.5, 240 wide, radius 20"]);
    let listed = |bar: &mut Bar| {
        (bar.window)
            .read_with(&bar.cx.cx, |bar, _| {
                let rows = bar
                    .rows
                    .iter()
                    .map(|row| (row.text.to_string(), row.command, row.icon()));
                rows.collect::<Vec<_>>()
            })
            .unwrap()
    };
    let row = |name: &str, space| {
        (
            name.to_string(),
            Some(MoveToSpace(space)),
            Icon::Swatch(swatch),
        )
    };
    assert_eq!(
        listed(&mut bar),
        [row("Home", 1), row("Side Project", 2), row("Work", 4)]
    );
    bar.type_text("pro");
    assert_eq!(listed(&mut bar), [row("Side Project", 2)]);
    bar.keys("backspace backspace backspace");
    bar.type_text("o");
    assert!(
        listed(&mut bar).is_empty(),
        "no Space has a word starting with o"
    );
    bar.keys("enter shift-enter cmd-enter alt-enter shift-cmd-enter ctrl-enter");
    assert!(bar.calls().is_empty(), "{:?}", bar.calls());
    assert!(
        bar.host.asked.borrow().is_empty(),
        "it asked the core for {:?}",
        bar.host.asked
    );
    bar.keys("backspace");
    bar.type_text("w");
    bar.keys("enter");
    assert_eq!(bar.calls(), ["hide"]);
}

fn settings_rows() -> Vec<settings_search::Entry> {
    let row = |section, name: &str| settings_search::Entry {
        section,
        group: None,
        under: None,
        name: name.to_string().into(),
        line: Some("Links open in a preview.".into()),
        keys: None,
    };
    vec![
        row(Section::General, "Peek"),
        row(Section::General, "Mini Player"),
        row(Section::Shortcuts, "Peek Link"),
    ]
}

#[gpui::test]
fn a_setting_named_opens_settings_at_its_row(cx: &mut TestAppContext) {
    let host = Recorder {
        settings: RefCell::new(Some(Rc::new(settings_rows()))),
        ..Recorder::default()
    };
    let mut bar = Bar::open(cx, Vec::new(), host);
    bar.type_text("pe");
    bar.suggest("pe", vec![searching("pe")]);
    assert_eq!(bar.listed(), [search("pe")]);
    bar.type_text("ek");
    bar.suggest("peek", vec![searching("peek"), page("https://peek.test/")]);
    assert_eq!(
        bar.listed(),
        [
            search("peek"),
            "Peek — Settings".into(),
            "https://peek.test/".into()
        ]
    );
    bar.keys("down enter");
    let calls = bar.calls();
    assert_eq!(
        bar.host.settings_read.get(),
        1,
        "the index was read more than once a time the bar opened"
    );
    assert!(
        calls.contains(&"show setting General › Peek".to_string()),
        "{calls:?}"
    );
    assert!(
        !calls
            .iter()
            .any(|call| call.starts_with("open") || call.starts_with("navigate"))
    );
    assert!(!bar.is_open());

    let host = Recorder {
        settings: RefCell::new(Some(Rc::new(settings_rows()))),
        ..Recorder::default()
    };
    let mut bar = Bar::open(cx, Vec::new(), host);
    bar.type_text("picture in");
    bar.suggest("picture in", vec![searching("picture in")]);
    assert_eq!(
        bar.listed(),
        [search("picture in"), "Mini Player — Settings".into()]
    );
}

#[gpui::test]
fn settings_rows_wait_for_nothing(cx: &mut TestAppContext) {
    let mut bar = Bar::open(cx, Vec::new(), Recorder::default());
    bar.type_text("peek");
    bar.suggest("peek", vec![searching("peek")]);
    assert_eq!(bar.listed(), [search("peek")]);
    bar.host.settings.replace(Some(Rc::new(settings_rows())));
    bar.type_text(" ");
    bar.suggest("peek ", vec![searching("peek ")]);
    assert_eq!(bar.listed(), [search("peek "), "Peek — Settings".into()]);
    assert_eq!(
        bar.host.settings_read.get(),
        2,
        "the bar didn't ask again, or asked once it had it"
    );
}

fn other(url: &str, title: &str, computer: &str) -> OtherTab {
    OtherTab {
        url: url.to_string().into(),
        title: title.to_string().into(),
        computer: computer.to_string().into(),
    }
}

const RISOTTO: &str = "https://www.seriouseats.com/risotto";
const LINUX: &str = "ilo on Linux (ThinkPad X1)";

impl Bar {
    fn with_others(
        cx: &mut TestAppContext,
        tabs: Vec<shell::BarTab>,
        others: Vec<OtherTab>,
    ) -> Self {
        let host = Recorder {
            others,
            ..Recorder::default()
        };
        Bar::open(cx, tabs, host)
    }

    fn computers(&mut self) -> Vec<String> {
        self.window
            .read_with(&self.cx.cx, |bar, _| {
                bar.rows
                    .iter()
                    .map(|row| row.computer.to_string())
                    .collect()
            })
            .unwrap()
    }
}

#[gpui::test]
fn a_tab_open_on_another_computer_is_listed_by_name_and_opens_here(cx: &mut TestAppContext) {
    let others = vec![other(RISOTTO, "Mushroom Risotto", LINUX)];
    let mut bar = Bar::with_others(cx, Vec::new(), others.clone());
    bar.type_text("risotto");
    bar.suggest(
        "risotto",
        vec![searching("risotto"), page("https://risotto.test/")],
    );
    assert_eq!(
        bar.rows(),
        [
            (search("risotto"), 0),
            (RISOTTO.to_string(), 0),
            ("https://risotto.test/".to_string(), 0),
        ]
    );
    assert_eq!(bar.computers(), ["", LINUX, ""]);
    bar.keys("down enter");
    assert_eq!(bar.calls(), [format!("open {RISOTTO}"), "hide".into()]);

    let mut bar = Bar::with_others(cx, Vec::new(), others);
    bar.type_text("serious");
    bar.suggest("serious", vec![searching("serious")]);
    assert_eq!(bar.computers(), ["", LINUX]);
}

#[gpui::test]
fn another_computers_tabs_list_each_page_once_and_never_first(cx: &mut TestAppContext) {
    let others = vec![
        other(RISOTTO, "Mushroom Risotto", LINUX),
        other("https://a.test/risotto", "Risotto A", "ilo on Mac"),
        other(RISOTTO, "Mushroom Risotto", "ilo on Windows"),
        other("https://b.test/risotto", "Risotto B", "ilo on Mac"),
        other("https://c.test/risotto", "Risotto C", "ilo on Mac"),
    ];
    let mut bar = Bar::with_others(cx, Vec::new(), others.clone());
    bar.type_text("risotto");
    bar.suggest("risotto", vec![searching("risotto"), page(RISOTTO)]);
    assert_eq!(
        bar.rows(),
        [
            (search("risotto"), 0),
            (RISOTTO.to_string(), 0),
            ("https://a.test/risotto".to_string(), 0),
        ]
    );
    assert_eq!(bar.computers(), ["", LINUX, "ilo on Mac"]);

    let mut bar = Bar::with_others(cx, Vec::new(), others.clone());
    bar.type_text("risotto");
    bar.suggest("risotto", vec![page(RISOTTO), searching("risotto")]);
    assert_eq!(bar.rows()[0], (RISOTTO.to_string(), 0));
    assert_eq!(bar.computers(), ["", "ilo on Mac", "ilo on Mac", ""]);

    let tabs = vec![titled(4, "Mushroom Risotto", RISOTTO)];
    let mut bar = Bar::with_others(cx, tabs, others);
    bar.type_text("risotto");
    bar.suggest("risotto", vec![searching("risotto")]);
    assert_eq!(bar.rows()[0], (RISOTTO.to_string(), 4));
    assert!(!bar.rows().iter().skip(1).any(|(url, _)| url == RISOTTO));
}

#[gpui::test]
fn another_computers_tabs_wait_for_two_letters_of_a_name(cx: &mut TestAppContext) {
    for typed in ["r", "risotto.", "seriouseats.com/"] {
        let others = vec![other(RISOTTO, "Mushroom Risotto", LINUX)];
        let mut bar = Bar::with_others(cx, Vec::new(), others);
        bar.type_text(typed);
        bar.suggest(typed, vec![searching(typed)]);
        assert_eq!(bar.rows(), [(search(typed), 0)], "{typed}");
    }
}

fn november(day: u32) -> f64 {
    use chrono::{Local, TimeZone};
    let midnight = Local.with_ymd_and_hms(2026, 11, day, 0, 0, 0).earliest();
    midnight
        .expect("a time zone with that midnight")
        .timestamp_millis() as f64
}

const HOUR: f64 = 3_600_000.;

fn visited(url: &str, at: f64) -> Suggestion {
    Suggestion {
        last_visit: (at * 1000.) as i64,
        ..page(url)
    }
}

fn with_archive(
    cx: &mut TestAppContext,
    tabs: Vec<shell::BarTab>,
    archive: &[(u64, &str, f64)],
) -> Bar {
    let archive = (archive.iter())
        .map(|&(id, url, closed)| (id, url.to_string(), closed))
        .collect();
    let host = Recorder {
        archive: RefCell::new(archive),
        now: november(10) + 12. * HOUR,
        ..Recorder::default()
    };
    Bar::open(cx, tabs, host)
}

#[gpui::test]
fn each_row_says_where_its_result_is(cx: &mut TestAppContext) {
    let now = november(10) + 12. * HOUR;
    let mut bar = with_archive(cx, Vec::new(), &[(5, "https://closed.test/", now - HOUR)]);
    bar.type_text("pa");
    let rows = vec![
        searching("pa"),
        Suggestion {
            tab: 7,
            ..page("https://open.test/")
        },
        visited("https://closed.test/", now - 2. * HOUR),
        visited("https://visited.test/", november(9) + 8. * HOUR),
        page("https://unknown.test/"),
    ];
    bar.suggest("pa", rows);
    assert_eq!(
        bar.ends(),
        [
            ("Switch to Tab".into(), Some("icons/arrow-right.svg")),
            ("Closed today · Reopen".into(), Some("icons/rotate-ccw.svg")),
            ("Visited yesterday".into(), None),
        ]
    );
    assert_eq!(
        bar.icons()[1..],
        [
            Icon::Favicon,
            Icon::Favicon,
            Icon::Glyph("icons/clock.svg"),
            Icon::Glyph("icons/clock.svg"),
        ]
    );
}

#[gpui::test]
fn return_on_a_closed_row_reopens_its_tab(cx: &mut TestAppContext) {
    let now = november(10) + 12. * HOUR;
    let mut bar = with_archive(cx, Vec::new(), &[(5, "https://closed.test/", now - HOUR)]);
    bar.type_text("pa");
    bar.suggest("pa", vec![searching("pa"), page("https://closed.test/")]);
    bar.keys("down enter");
    assert_eq!(bar.calls(), ["restore archived 5", "hide"]);
}

#[gpui::test]
fn a_closed_row_gone_from_the_archive_loads_its_page(cx: &mut TestAppContext) {
    let now = november(10) + 12. * HOUR;
    let mut bar = with_archive(cx, Vec::new(), &[(5, "https://closed.test/", now - HOUR)]);
    bar.type_text("pa");
    bar.suggest("pa", vec![searching("pa"), page("https://closed.test/")]);
    bar.host.archive.borrow_mut().clear();
    bar.keys("down enter");
    assert_eq!(bar.calls(), ["open https://closed.test/", "hide"]);
}

#[gpui::test]
fn a_row_says_its_day_in_words_at_each_boundary(cx: &mut TestAppContext) {
    let mut bar = with_archive(cx, Vec::new(), &[(5, "https://closed.test/", november(8))]);
    let days = [
        (november(10) + 13. * HOUR, "today"),
        (november(10), "today"),
        (november(10) - 1., "yesterday"),
        (november(9), "yesterday"),
        (november(9) - 1., "Sunday"),
        (november(4), "Wednesday"),
        (november(4) - 1., "3 Nov"),
        (november(1), "1 Nov"),
    ];
    bar.type_text("pa");
    for (at, day) in days {
        bar.suggest(
            "pa",
            vec![searching("pa"), visited("https://visited.test/", at)],
        );
        assert_eq!(bar.ends(), [(format!("Visited {day}"), None)], "{day}");
    }
    bar.suggest("pa", vec![searching("pa"), page("https://closed.test/")]);
    assert_eq!(
        bar.ends(),
        [(
            "Closed Sunday · Reopen".into(),
            Some("icons/rotate-ccw.svg")
        )]
    );
}

#[gpui::test]
fn a_page_both_open_and_closed_shows_as_open(cx: &mut TestAppContext) {
    let now = november(10) + 12. * HOUR;
    let archive = [
        (5, "https://elsewhere.test/", now - HOUR),
        (6, "https://here.test/", now - HOUR),
    ];
    let mut bar = with_archive(cx, vec![tab(3, "https://here.test/")], &archive);
    bar.type_text("pa");
    let rows = vec![
        searching("pa"),
        Suggestion {
            tab: 7,
            ..page("https://elsewhere.test/")
        },
        visited("https://here.test/", now - HOUR),
    ];
    bar.suggest("pa", rows);
    assert_eq!(
        bar.ends(),
        [
            ("Switch to Tab".into(), Some("icons/arrow-right.svg")),
            ("Visited today".into(), None),
        ]
    );
    bar.keys("down enter");
    assert_eq!(bar.calls(), ["select 7", "hide"]);
}

#[gpui::test]
fn an_address_typed_loads_though_its_tab_closed(cx: &mut TestAppContext) {
    let now = november(10) + 12. * HOUR;
    let mut bar = with_archive(cx, Vec::new(), &[(5, "https://closed.test/", now - HOUR)]);
    bar.type_text("closed.test");
    bar.suggest("closed.test", vec![page("https://closed.test/")]);
    assert_eq!(bar.ends(), []);
    bar.keys("enter");
    assert_eq!(bar.calls(), ["open https://closed.test/", "hide"]);
}

#[gpui::test]
fn a_completion_to_a_closed_tab_reopens_it(cx: &mut TestAppContext) {
    let now = november(10) + 12. * HOUR;
    let mut bar = with_archive(cx, Vec::new(), &[(5, "https://closed.test/", now - HOUR)]);
    bar.type_text("closed.t");
    bar.suggest("closed.t", vec![completing("https://closed.test/", "est")]);
    assert_eq!(
        bar.ends(),
        [("Closed today · Reopen".into(), Some("icons/rotate-ccw.svg"))]
    );
    bar.keys("enter");
    assert_eq!(bar.calls(), ["restore archived 5", "hide"]);
}

#[test]
fn a_day_alone_ends_where_the_tiles_glyph_does() {
    let end = super::bare_end();
    let plate = (super::END_TILE_RIGHT, super::END_TILE_RIGHT + ICON_BOX);
    assert!(
        plate.0 < end && end < plate.1,
        "the day ends {end} from the row's end, outside the tile's plate, {plate:?}"
    );
    assert_eq!(end - plate.0, plate.1 - (end + super::END_GLYPH));
}

struct Rest {
    bar: Entity<CommandBar>,
    other: gpui::FocusHandle,
}

impl Render for Rest {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(div().id("other").track_focus(&self.other).size(px(20.)))
            .child(self.bar.clone())
    }
}

struct Resting {
    cx: VisualTestContext,
    window: WindowHandle<Rest>,
    host: Rc<Recorder>,
}

impl Resting {
    fn new(cx: &mut TestAppContext) -> Self {
        let host = Rc::new(Recorder::default());
        cx.update(text_input::bind_keys);
        let resting_host = host.clone();
        let window = cx
            .update(|cx| {
                cx.open_window(WindowOptions::default(), |window, cx| {
                    let bar = in_place(resting_host, window, cx);
                    cx.new(|cx| {
                        cx.observe(&bar, |_, _, cx| cx.notify()).detach();
                        Rest {
                            bar,
                            other: cx.focus_handle(),
                        }
                    })
                })
            })
            .expect("no window for the page");
        let mut cx = VisualTestContext::from_window(window.into(), cx);
        (window)
            .update(&mut cx, |rest, window, cx| {
                window.focus(&rest.bar.read(cx).field_focus(cx), cx)
            })
            .unwrap();
        cx.run_until_parked();
        Resting { cx, window, host }
    }

    fn with_claude(cx: &mut TestAppContext) -> Self {
        Self::with_agents(cx, &[("claude", None)])
    }

    fn with_agents(cx: &mut TestAppContext, listed: &[(&str, Option<&str>)]) -> Self {
        let mut rest = Self::new(cx);
        *rest.host.agents.borrow_mut() = agents(listed);
        (rest.window)
            .update(&mut rest.cx, |rest, _, cx| {
                rest.bar.update(cx, |bar, cx| bar.agents_changed(cx))
            })
            .unwrap();
        rest.cx.run_until_parked();
        rest
    }

    fn type_text(&mut self, text: &str) {
        self.cx.simulate_input(text);
        self.cx.run_until_parked();
    }

    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.cx.run_until_parked();
    }

    fn compose(&mut self, text: &str) {
        (self.window)
            .update(&mut self.cx, |rest, window, cx| {
                let input = rest.bar.read(cx).input.clone();
                input.update(cx, |input, cx| {
                    input.replace_and_mark_text_in_range(None, text, None, window, cx)
                })
            })
            .unwrap();
        self.cx.run_until_parked();
    }

    fn commit(&mut self, text: &str) {
        (self.window)
            .update(&mut self.cx, |rest, window, cx| {
                let input = rest.bar.read(cx).input.clone();
                input.update(cx, |input, cx| {
                    input.replace_text_in_range(None, text, window, cx)
                })
            })
            .unwrap();
        self.cx.run_until_parked();
    }

    fn focus_other(&mut self) {
        (self.window)
            .update(&mut self.cx, |rest, window, cx| {
                window.focus(&rest.other, cx)
            })
            .unwrap();
        self.cx.run_until_parked();
    }

    fn focused(&mut self) -> (bool, bool) {
        (self.window)
            .update(&mut self.cx, |rest, window, cx| {
                let field = rest.bar.read(cx).field_focus(cx).is_focused(window);
                (field, rest.other.is_focused(window))
            })
            .unwrap()
    }

    fn rows(&mut self) -> Vec<String> {
        (self.window)
            .read_with(&self.cx, |rest, cx| {
                (rest.bar.read(cx).rows.iter())
                    .map(|row| row.url.clone())
                    .collect()
            })
            .unwrap()
    }

    fn switch(&mut self) -> Option<(bool, String)> {
        (self.window)
            .read_with(&self.cx, |rest, cx| {
                let bar = rest.bar.read(cx);
                let placeholder = bar.input.read(cx).placeholder().to_string();
                (bar.shows_switch()).then(|| (bar.ask.is_some(), placeholder))
            })
            .unwrap()
    }

    fn click_half(&mut self, half: usize) {
        let drawn = (self.window)
            .read_with(&self.cx, |rest, cx| {
                rest.bar.read(cx).switch_drawn.borrow()[half]
            })
            .unwrap()
            .expect("no switch drawn");
        (self.cx).simulate_click(drawn.center(), Modifiers::none());
        self.cx.run_until_parked();
    }

    fn composer(&mut self) -> (bool, String) {
        (self.window)
            .read_with(&self.cx, |rest, cx| {
                let bar = rest.bar.read(cx);
                (bar.ask.is_some(), bar.input.read(cx).text().to_string())
            })
            .unwrap()
    }

    fn pick_level(&mut self, at: usize) {
        let shown: Rc<RefCell<Option<Chosen>>> = Rc::default();
        let into = shown.clone();
        self.cx.update(|_, cx| {
            cx.set_global(crate::menu::EntriesMenu(Rc::new(
                move |_, _, _, _, chosen, _| *into.borrow_mut() = Some(chosen),
            )))
        });
        (self.window)
            .update(&mut self.cx, |rest, window, cx| {
                rest.bar.update(cx, |bar, cx| bar.level_menu(window, cx))
            })
            .unwrap();
        let chosen = shown.borrow_mut().take().expect("no level menu showed");
        self.cx
            .update(|window, cx| chosen(crate::menu::Closed::Chose(at), window, cx));
        self.cx.run_until_parked();
    }

    fn asked(&self) -> Vec<String> {
        (self.host.asked.take().into_iter())
            .map(|(text, _)| text)
            .collect()
    }

    fn pick_model(&mut self, at: usize) {
        let shown: Rc<RefCell<Option<Chosen>>> = Rc::default();
        let into = shown.clone();
        self.cx.update(|_, cx| {
            cx.set_global(crate::menu::EntriesMenu(Rc::new(
                move |_, _, _, _, chosen, _| *into.borrow_mut() = Some(chosen),
            )))
        });
        (self.window)
            .update(&mut self.cx, |rest, window, cx| {
                rest.bar.update(cx, |bar, cx| bar.model_menu(window, cx))
            })
            .unwrap();
        let chosen = shown.borrow_mut().take().expect("no model menu showed");
        self.cx
            .update(|window, cx| chosen(crate::menu::Closed::Chose(at), window, cx));
        self.cx.run_until_parked();
    }

    fn picks(&mut self) -> Option<(Tier, bool)> {
        (self.window)
            .read_with(&self.cx, |rest, cx| {
                (rest.bar.read(cx).ask.as_ref()).map(|ask| (ask.tier, ask.model.is_some()))
            })
            .unwrap()
    }

    fn change_space(&mut self) {
        (self.window)
            .update(&mut self.cx, |rest, window, cx| {
                rest.bar.update(cx, |bar, cx| bar.space_changed(window, cx))
            })
            .unwrap();
        self.cx.run_until_parked();
    }

    fn pick_effort(&mut self, at: usize) {
        let shown: Rc<RefCell<Option<Chosen>>> = Rc::default();
        let into = shown.clone();
        self.cx.update(|_, cx| {
            cx.set_global(crate::menu::EntriesMenu(Rc::new(
                move |_, _, _, _, chosen, _| *into.borrow_mut() = Some(chosen),
            )))
        });
        (self.window)
            .update(&mut self.cx, |rest, window, cx| {
                rest.bar.update(cx, |bar, cx| bar.effort_menu(window, cx))
            })
            .unwrap();
        let chosen = shown.borrow_mut().take().expect("no effort menu showed");
        self.cx
            .update(|window, cx| chosen(crate::menu::Closed::Chose(at), window, cx));
        self.cx.run_until_parked();
    }
}

#[gpui::test]
fn leaving_a_resting_composer_asks_nothing_for_the_kept_words(cx: &mut TestAppContext) {
    for back in ["tab", "shift-tab", "escape", "another Space"] {
        let mut rest = Resting::with_claude(cx);
        rest.type_text("book");
        rest.keys("tab");
        rest.type_text(" a table");
        rest.asked();
        match back {
            "another Space" => rest.change_space(),
            keys => rest.keys(keys),
        }
        assert_eq!(rest.composer(), (false, "book a table".into()), "{back}");
        assert_eq!(rest.asked(), Vec::<String>::new(), "{back} sent the words");
        rest.type_text("!");
        assert_eq!(rest.asked(), ["book a table!"], "{back}");
    }
}

#[gpui::test]
fn a_composer_at_rest_doesnt_carry_into_another_space(cx: &mut TestAppContext) {
    let mut rest = Resting::with_claude(cx);
    rest.type_text("book a table");
    rest.keys("tab");
    rest.pick_level(2);
    rest.pick_model(3);
    assert_eq!(
        rest.picks(),
        Some((Tier::Full, true)),
        "the picks didn't take"
    );

    rest.change_space();
    assert_eq!(rest.composer(), (false, "book a table".into()));
    rest.keys("tab");
    assert_eq!(rest.picks(), Some((Tier::Work, false)), "a pick came along");
    rest.host.calls.take();
    rest.keys("enter");
    assert_eq!(
        rest.host.calls.take(),
        ["task claude book a table", "at rest"]
    );
}

#[gpui::test]
fn the_composer_at_rest_starts_the_thread_with_its_effort(cx: &mut TestAppContext) {
    let mut rest = Resting::with_claude(cx);
    rest.type_text("book a table");
    rest.keys("tab");
    rest.pick_effort(2);
    rest.host.calls.take();
    rest.keys("enter");
    assert_eq!(
        rest.host.calls.take(),
        ["task claude book a table effort high", "at rest"]
    );
}

#[gpui::test]
fn a_resting_bar_asks_nothing_until_typed_in(cx: &mut TestAppContext) {
    let mut rest = Resting::new(cx);
    assert_eq!(rest.asked(), Vec::<String>::new());
    assert_eq!(rest.host.calls.take(), Vec::<String>::new());
    rest.type_text("ex");
    assert_eq!(rest.asked(), ["e", "ex"]);
    rest.cx
        .cx
        .update(|cx| suggested("ex".into(), vec![page("https://example.com/")], cx));
    rest.cx.run_until_parked();
    assert_eq!(rest.rows(), ["https://example.com/"]);
    rest.keys("escape");
    assert_eq!(rest.host.calls.take(), Vec::<String>::new());
    assert!(rest.host.heights.take().is_empty() && rest.host.shown.take().is_empty());
}

#[gpui::test]
fn tab_grows_a_resting_bar_into_the_composer_and_back_keeps_the_words(cx: &mut TestAppContext) {
    let mut rest = Resting::with_claude(cx);
    rest.type_text("book a table");
    rest.keys("tab");
    assert_eq!(rest.composer(), (true, "book a table".into()));
    assert_eq!(rest.rows(), Vec::<String>::new(), "the composer lists rows");
    rest.keys("shift-tab");
    assert_eq!(rest.composer(), (false, "book a table".into()));
    rest.keys("tab tab");
    assert_eq!(rest.composer(), (false, "book a table".into()));
    rest.keys("tab escape");
    assert_eq!(rest.composer(), (false, "book a table".into()));
    assert_eq!(
        rest.focused(),
        (true, false),
        "the field let the keyboard go"
    );
    let calls = rest.host.calls.take();
    assert!(
        calls.iter().all(|call| call == "look for agents"),
        "a resting composer asked its host for more than the assistants: {calls:?}"
    );
}

#[gpui::test]
fn tab_and_the_switch_go_between_search_and_ask_at_rest(cx: &mut TestAppContext) {
    let mut rest = Resting::with_claude(cx);
    assert_eq!(
        rest.switch(),
        Some((false, "Search or enter address".into()))
    );
    rest.keys("tab");
    assert_eq!(rest.composer(), (true, String::new()));
    assert_eq!(rest.switch(), Some((true, "Ask anything".into())));
    rest.keys("tab");
    assert_eq!(rest.composer(), (false, String::new()));
    rest.click_half(1);
    assert_eq!(
        rest.composer(),
        (true, String::new()),
        "a click on Ask didn't"
    );
    rest.click_half(0);
    assert_eq!(
        rest.composer(),
        (false, String::new()),
        "a click on Search didn't go back"
    );
    rest.type_text("book a table");
    rest.click_half(1);
    assert_eq!(rest.composer(), (true, "book a table".into()));
    rest.click_half(0);
    assert_eq!(rest.composer(), (false, "book a table".into()));
    assert_eq!(
        rest.switch(),
        Some((false, "Search or enter address".into()))
    );

    let mut none = Resting::with_agents(cx, &[]);
    assert_eq!(none.switch(), None);
    none.keys("tab");
    assert_eq!(none.composer(), (true, String::new()));
    assert_eq!(none.switch(), None, "the composer showed the switch");

    let mut off = Resting::new(cx);
    assert_eq!(off.switch(), None, "threads off showed the switch");
    off.keys("tab");
    assert_eq!(
        off.composer(),
        (false, String::new()),
        "⇥ with threads off grew the bar"
    );
    off.type_text("book");
    off.keys("tab");
    assert_eq!(
        off.composer(),
        (false, "book".into()),
        "⇥ with threads off and words did"
    );
}

#[gpui::test]
fn return_in_a_resting_composer_starts_the_thread_where_it_rests(cx: &mut TestAppContext) {
    let mut rest = Resting::with_claude(cx);
    rest.type_text("book");
    rest.keys("tab");
    rest.asked();
    rest.type_text(" a table");
    assert_eq!(
        rest.asked(),
        Vec::<String>::new(),
        "the thread went for suggestions"
    );
    rest.pick_level(2);
    rest.host.calls.take();
    rest.keys("enter");
    assert_eq!(
        rest.host.calls.take(),
        ["task claude book a table at full", "at rest"]
    );
    assert_eq!(rest.composer(), (false, String::new()));
    rest.type_text("next");
    rest.keys("tab enter");
    assert_eq!(
        rest.host.calls.take(),
        ["look for agents", "task claude next", "at rest"]
    );
}

#[gpui::test]
fn a_choice_at_rest_leaves_the_keyboard_unless_a_page_takes_it(cx: &mut TestAppContext) {
    let mut rest = Resting::new(cx);
    rest.type_text("12*7");
    rest.cx.cx.update(|cx| {
        suggested(
            "12*7".into(),
            vec![searching("12*7"), page("https://a.test/12*7")],
            cx,
        )
    });
    rest.cx.run_until_parked();
    rest.asked();
    rest.keys("down enter");
    assert_eq!(rest.host.calls.take(), ["copy 84"]);
    assert!(rest.host.page_keyboard.take().is_empty());
    assert_eq!(
        rest.focused(),
        (true, false),
        "the copy took the keyboard from the field"
    );
    rest.type_text("0");
    assert_eq!(
        rest.asked(),
        ["12*70"],
        "the field stopped asking after the copy"
    );
}

#[gpui::test]
fn return_committing_japanese_in_a_resting_composer_runs_nothing(cx: &mut TestAppContext) {
    let mut rest = Resting::with_claude(cx);
    rest.type_text("東京の");
    rest.keys("tab");
    rest.host.calls.take();
    rest.compose("ほてる");
    rest.keys("enter");
    assert_eq!(
        rest.host.calls.take(),
        Vec::<String>::new(),
        "↩ while composing ran"
    );
    assert!(rest.composer().0, "↩ while composing left the composer");
    rest.commit("ホテル");
    rest.keys("enter");
    assert_eq!(
        rest.host.calls.take(),
        ["task claude 東京のホテル", "at rest"]
    );
}

#[gpui::test]
fn escape_while_composing_in_a_resting_composer_stays_in_it(cx: &mut TestAppContext) {
    let mut rest = Resting::with_claude(cx);
    rest.type_text("東京の");
    rest.keys("tab");
    rest.compose("ほてる");
    rest.keys("escape");
    assert!(rest.composer().0, "Esc while composing left the composer");
    rest.compose("");
    rest.keys("escape");
    assert!(!rest.composer().0, "Esc after the composition stayed");
}

#[gpui::test]
fn a_resting_bar_lets_the_keyboard_go(cx: &mut TestAppContext) {
    let mut rest = Resting::new(cx);
    assert_eq!(rest.focused(), (true, false));
    rest.focus_other();
    assert_eq!(rest.focused(), (false, true));
    rest.type_text("x");
    assert_eq!(rest.asked(), Vec::<String>::new());
}

#[gpui::test]
fn answers_go_to_the_resting_bar_that_asked_last(cx: &mut TestAppContext) {
    let mut first = Resting::new(cx);
    let mut second = Resting::new(cx);
    first.type_text("ab");
    second.type_text("cd");
    cx.update(|cx| suggested("ab".into(), vec![page("https://ab.test/")], cx));
    cx.run_until_parked();
    assert_eq!(first.rows(), Vec::<String>::new());
    assert_eq!(second.rows(), Vec::<String>::new());
    cx.update(|cx| suggested("cd".into(), vec![page("https://cd.test/")], cx));
    cx.run_until_parked();
    assert_eq!(second.rows(), ["https://cd.test/"]);
    assert_eq!(first.rows(), Vec::<String>::new());
}

#[gpui::test]
fn the_windows_bar_takes_answers_while_open(cx: &mut TestAppContext) {
    let mut rest = Resting::new(cx);
    rest.type_text("ab");
    let mut bar = Bar::new(cx);
    bar.type_text("ab");
    bar.suggest("ab", vec![page("https://ab.test/")]);
    assert_eq!(bar.listed(), ["https://ab.test/"]);
    assert_eq!(rest.rows(), Vec::<String>::new());
}

#[gpui::test]
fn the_open_is_timed_as_its_drawn_frame_comes_on_screen(cx: &mut TestAppContext) {
    let host = Rc::new(Recorder::default());
    cx.update(text_input::bind_keys);
    let window = cx
        .update(|cx| open(host.clone(), cx))
        .expect("no window for the bar");
    let screen = cx.test_window(window.into());
    screen.simulate_visibility_change(WindowVisibility::Hidden);
    cx.update(|cx| show(None, Vec::new(), Vec::new(), None, cx));
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    let waits = |cx: &mut VisualTestContext| {
        (window.read_with(cx, |bar, _| (bar.opened_at.is_some(), bar.opened_drawn))).unwrap()
    };
    assert_eq!(
        waits(&mut visual),
        (true, true),
        "the bar drawn off screen didn't wait for its window to come on: (waits, drawn)"
    );
    let wakes = screen.frame_wake_count();
    screen.simulate_visibility_change(WindowVisibility::Visible);
    assert_eq!(
        waits(&mut visual),
        (false, false),
        "the bar's window came on screen with its frame drawn, and the open wasn't timed"
    );
    assert_eq!(
        screen.frame_wake_count(),
        wakes,
        "timing the first frame asked for a frame"
    );
}

#[gpui::test]
fn an_open_logs_its_frame_drawn_then_its_window_on_screen_once(cx: &mut TestAppContext) {
    let host = Rc::new(Recorder::default());
    cx.update(text_input::bind_keys);
    let window = cx
        .update(|cx| open(host.clone(), cx))
        .expect("no window for the bar");
    let screen = cx.test_window(window.into());
    screen.simulate_visibility_change(WindowVisibility::Hidden);
    crate::heard::listen();
    cx.update(|cx| show(None, Vec::new(), Vec::new(), None, cx));
    let mut visual = VisualTestContext::from_window(window.into(), cx);
    visual.run_until_parked();
    screen.simulate_visibility_change(WindowVisibility::Visible);
    window.update(&mut visual, |_, _, cx| cx.notify()).unwrap();
    visual.run_until_parked();
    let points: Vec<String> = crate::heard::take()
        .into_iter()
        .filter(|line| {
            line.starts_with("browser: command bar frame drawn in ")
                || line.starts_with("browser: command bar first frame in ")
        })
        .map(|line| line.split(" in ").next().unwrap_or_default().to_owned())
        .collect();
    assert_eq!(
        points,
        [
            "browser: command bar frame drawn",
            "browser: command bar first frame"
        ],
        "an open didn't log its frame drawn and then its window on screen, once each"
    );
}

fn made(name: &str, files: &[&str]) -> std::path::PathBuf {
    static MADE: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let made = MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let folder = (crate::agents::files::test_folders())
        .join(format!("{name}-{}-{made}", std::process::id()))
        .join(name);
    _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    for file in files {
        std::fs::write(folder.join(file), "made").unwrap();
    }
    folder.canonicalize().unwrap()
}

fn composing(cx: &mut TestAppContext, files: bool) -> Bar {
    let bar = Bar::with_agents(cx, &[("claude", None)]);
    bar.host.files.set(files);
    let mut bar = bar;
    bar.type_text("pack for the trip");
    bar.keys("tab");
    bar.calls();
    bar
}

#[gpui::test]
fn the_plus_is_disabled_where_nothing_can_be_added(cx: &mut TestAppContext) {
    let mut bar = composing(cx, false);
    assert!(bar.drawn(|bar| bar.plus.drawn()), "the plus left its place");
    assert!(bar.menu_of(PLUS_ID).is_none(), "a menu with nothing to add");
    bar.host.files.set(true);
    assert!(bar.drawn(|bar| bar.plus.drawn()), "no plus");
    assert!(bar.menu_of(PLUS_ID).is_some(), "no menu with files to add");
}

#[gpui::test]
fn files_and_a_folder_added_on_the_plus_go_with_the_thread(cx: &mut TestAppContext) {
    let trip = made("trip", &["seats.pdf", "hotel.txt"]);
    let (seats, hotel) = (trip.join("seats.pdf"), trip.join("hotel.txt"));
    let mut bar = composing(cx, true);
    bar.add(vec![seats.clone(), hotel, trip.clone(), seats]);
    assert!(
        bar.drawn(|bar| bar.files_at.get()),
        "no trigger for the files"
    );
    assert!(
        bar.drawn(|bar| bar.folder_at.get()),
        "no trigger for the folder"
    );
    bar.keys("enter");
    assert_eq!(
        bar.calls(),
        ["task claude pack for the trip files seats.pdf hotel.txt folder trip"]
    );
}

#[gpui::test]
fn a_folder_ilo_never_gives_isnt_added(cx: &mut TestAppContext) {
    let mut bar = composing(cx, true);
    let root = std::path::PathBuf::from(if cfg!(windows) { "C:\\" } else { "/" });
    bar.add(vec![root]);
    assert!(
        !bar.drawn(|bar| bar.folder_at.get()),
        "a folder ilo never gives"
    );
    bar.keys("enter");
    assert_eq!(bar.calls(), ["task claude pack for the trip"]);
}

#[gpui::test]
fn what_the_plus_added_comes_out_on_its_triggers(cx: &mut TestAppContext) {
    let trip = made("trip", &["seats.pdf", "hotel.txt"]);
    let home = made("home", &[]);
    let mut bar = composing(cx, true);
    bar.add(vec![trip.join("seats.pdf"), trip.join("hotel.txt"), home]);
    bar.add(vec![trip.clone()]);
    let (rows, chosen) = bar.menu_of(FILES).expect("the files showed no menu");
    assert_eq!(rows, ["✓ seats.pdf", "✓ hotel.txt"]);
    bar.pick(chosen, 0);
    let (rows, _) = bar.menu_of(FOLDER).expect("the folder showed no menu");
    assert_eq!(rows, [MenuEntry::label(files_words::REVOKE).to_string()]);
    bar.keys("enter");
    assert_eq!(
        bar.calls(),
        ["task claude pack for the trip files hotel.txt folder trip"]
    );
    let mut bar = composing(cx, true);
    bar.add(vec![trip.clone()]);
    let (_, chosen) = bar.menu_of(FOLDER).unwrap();
    bar.pick(chosen, 0);
    assert!(!bar.drawn(|bar| bar.folder_at.get()), "the folder stayed");
    bar.keys("enter");
    assert_eq!(bar.calls(), ["task claude pack for the trip"]);
}

#[gpui::test]
fn what_the_plus_added_goes_with_the_composer(cx: &mut TestAppContext) {
    let trip = made("trip", &["seats.pdf"]);
    let mut bar = composing(cx, true);
    bar.add(vec![trip.join("seats.pdf"), trip.clone()]);
    bar.keys("tab tab");
    assert!(!bar.drawn(|bar| bar.files_at.get()), "the files stayed");
    let (rows, chosen) = bar.menu_of(PLUS_ID).unwrap();
    bar.pick(chosen, rows.len() - 1);
    bar.keys("tab");
    bar.cx
        .simulate_path_prompt_response(|_| Some(vec![trip.clone()]));
    bar.cx.run_until_parked();
    bar.keys("tab");
    bar.calls();
    bar.keys("enter");
    assert_eq!(bar.calls(), ["task claude pack for the trip"]);
}

fn said(items: &[MenuEntry]) -> Vec<(String, bool, bool, bool, bool)> {
    (items.iter())
        .map(|item| {
            let title = item.title.to_string();
            (title, item.checked, item.enabled, item.header, item.out)
        })
        .collect()
}

#[test]
fn settings_access_is_the_composers_level_menu() {
    for current in [Tier::Look, Tier::default(), Tier::Full] {
        let (offered, items) = level_choices(current);
        assert_eq!(offered, Tier::ALL);
        for (at, tier) in offered.iter().enumerate() {
            assert_eq!(items[at].title.as_ref(), tier.label());
            assert_eq!(items[at].checked, *tier == current);
        }
    }
}

#[test]
fn settings_model_is_the_composers_model_menu() {
    let mut offered = agents(&[("claude", None), ("codex", None)]).unwrap();
    offered.signed_out = vec![("gemini".into(), "Gemini".into())];
    let picked: (SharedString, String) = ("claude".into(), "sonnet".into());
    for picked in [None, Some(&picked)] {
        let (composer, composer_picks) = model_choices(&offered, picked, true);
        let (settings, settings_picks) = model_choices(&offered, picked, false);
        let kept = settings.len();
        assert_eq!(said(&settings), said(&composer[..kept]));
        assert_eq!(settings_picks, composer_picks[..kept]);
        assert_eq!(
            composer_picks[kept..],
            [ModelPick::Nothing, ModelPick::Settings]
        );
        assert!(settings_picks.contains(&ModelPick::SignIn("gemini".into())));
        let checked: Vec<&ModelPick> = (settings.iter().zip(&settings_picks))
            .filter(|(item, _)| item.checked)
            .map(|(_, pick)| pick)
            .collect();
        let starts = match picked {
            Some(_) => ModelPick::Model("claude".into(), "sonnet".into()),
            None => ModelPick::Model("claude".into(), "haiku".into()),
        };
        assert_eq!(checked, [&starts]);
    }
}

#[gpui::test]
fn the_bars_model_trigger_says_its_assistant_and_its_model(cx: &mut TestAppContext) {
    use crate::tokens::command_bar::{
        MODEL_GAP, MODEL_LEFT, MODEL_MARK, TRIGGER_CHEVRON, TRIGGER_GAP, TRIGGER_TEXT, TRIGGER_X,
    };
    let host = Recorder {
        agents: RefCell::new(agents(&[("claude", None)])),
        last: RefCell::new(Opens {
            tier: Tier::Look,
            model: Some(("claude".into(), "sonnet".into())),
            effort: None,
        }),
        ..Recorder::default()
    };
    let mut bar = Bar::open(cx, Vec::new(), host);
    bar.type_text("read the menu");
    bar.keys("tab");
    let (_, said) = bar.choices();
    assert_eq!(said, "claude \u{b7} Sonnet");
    bar.cx.run_until_parked();
    let model = bar
        .window
        .read_with(&bar.cx.cx, |bar, _| bar.model_at.get())
        .unwrap();
    let model = model.expect("no model trigger");
    let drawn = f32::from(model.size.width)
        - MODEL_LEFT
        - MODEL_MARK
        - MODEL_GAP
        - TRIGGER_GAP
        - TRIGGER_CHEVRON
        - TRIGGER_X;
    let width = bar.cx.update(|_, cx| {
        let system = gpui::WindowTextSystem::new(cx.text_system().clone());
        let measure = |text: &str| {
            let text = gpui::SharedString::from(text.to_string());
            crate::tooltip::text_width(&text, TRIGGER_TEXT, gpui::FontWeight::NORMAL, &system)
        };
        (measure(&said), measure("Sonnet"))
    });
    assert!(
        (drawn - width.0).abs() <= 1.,
        "the bar's model is {drawn} wide: both words are {}, Sonnet alone {}",
        width.0,
        width.1
    );
}

fn bar_read_out(bar: &mut Bar) -> (Vec<(String, String)>, Option<String>) {
    use gpui::accesskit::Role;
    bar.cx.run_until_parked();
    let tree = bar.cx.a11y_tree().expect("GPUI built a tree");
    let named = (tree.nodes.iter())
        .filter(|(_, node)| node.role() == Role::Button)
        .filter_map(|(_, node)| Some((format!("{:?}", node.role()), node.label()?.to_string())))
        .collect();
    let told = (tree.nodes.iter())
        .find(|(_, node)| node.role() == Role::Status)
        .and_then(|(_, node)| node.value().map(String::from));
    (named, told)
}

fn bar_paste(bar: &mut Bar, item: gpui::ClipboardItem) {
    bar.cx.write_to_clipboard(item);
    bar.cx.dispatch_action(text_input::Paste);
    bar.cx.run_until_parked();
}

#[gpui::test]
fn the_composer_holds_a_long_paste_and_an_image_for_the_start(cx: &mut TestAppContext) {
    let mut bar = composing(cx, false);
    bar.cx.simulate_a11y_activation();
    let long = (1..=12)
        .map(|row| format!("row {row}"))
        .collect::<Vec<_>>()
        .join("\n");
    bar_paste(&mut bar, gpui::ClipboardItem::new_string(long.clone()));
    assert_eq!(
        bar.input().0,
        "pack for the trip",
        "the field keeps its words alone"
    );
    let (named, told) = bar_read_out(&mut bar);
    assert!(
        named.contains(&("Button".into(), "Pasted text, 12 lines".into())),
        "{named:?}"
    );
    assert!(named.contains(&("Button".into(), "Remove pasted text".into())));
    assert_eq!(told.as_deref(), Some("Pasted text added, 12 lines"));
    let image = gpui::Image::from_bytes(gpui::ImageFormat::Png, crate::pastes::tests::png());
    let image = gpui::ClipboardItem {
        entries: vec![gpui::ClipboardEntry::Image(image)],
    };
    bar_paste(&mut bar, image);
    let (named, told) = bar_read_out(&mut bar);
    assert!(
        named.contains(&("Button".into(), "Remove image".into())),
        "{named:?}"
    );
    assert_eq!(told.as_deref(), Some("Image added"));
    bar.keys("enter");
    assert_eq!(
        bar.calls(),
        [format!("task claude pack for the trip\n\n{long} images 1")]
    );
}

#[gpui::test]
fn the_composer_says_why_an_image_was_not_added(cx: &mut TestAppContext) {
    let mut bar = composing(cx, false);
    bar.cx.simulate_a11y_activation();
    let tiff = gpui::Image::from_bytes(gpui::ImageFormat::Tiff, vec![0; 8]);
    let tiff = gpui::ClipboardItem {
        entries: vec![gpui::ClipboardEntry::Image(tiff)],
    };
    bar_paste(&mut bar, tiff);
    let (named, told) = bar_read_out(&mut bar);
    assert!(
        !named.iter().any(|(_, label)| label.contains("image")),
        "{named:?}"
    );
    assert_eq!(told.as_deref(), Some("TIFF images aren't supported"));
    let hint = |bar: &mut Bar| {
        bar.window
            .read_with(&bar.cx.cx, |bar, _| bar.ask.as_ref().unwrap().pastes.hint())
            .unwrap()
    };
    assert_eq!(
        hint(&mut bar).as_deref(),
        Some("TIFF images aren't supported")
    );
    bar.type_text("!");
    assert_eq!(hint(&mut bar), None, "the next key takes it away");
    bar.keys("enter");
    assert_eq!(bar.calls(), ["task claude pack for the trip!"]);
}

fn composing_over(cx: &mut TestAppContext, tabs: Vec<shell::BarTab>) -> Bar {
    let host = Recorder {
        agents: RefCell::new(agents(&[("claude", None)])),
        ..Recorder::default()
    };
    host.files.set(true);
    let mut bar = Bar::open(cx, tabs, host);
    bar.type_text("pack for the trip");
    bar.keys("tab");
    bar.calls();
    bar
}

fn trip_tabs() -> Vec<shell::BarTab> {
    vec![
        titled(4, "Seats", "https://www.airline.test/seats"),
        titled(2, "Lisbon stay", "https://hotel.test/lisbon"),
    ]
}

impl Bar {
    fn chips(&mut self) -> Vec<(String, String, String)> {
        (self.window)
            .read_with(&self.cx.cx, |bar, _| {
                (bar.ask.as_ref().unwrap().pastes.chips().into_iter())
                    .map(|chip| (chip.title.into(), chip.spoken.into(), chip.remove.into()))
                    .collect()
            })
            .unwrap()
    }
}

#[gpui::test]
fn a_tab_picked_on_the_plus_goes_with_the_thread_by_its_address(cx: &mut TestAppContext) {
    let mut bar = composing_over(cx, trip_tabs());
    let (rows, chosen) = bar.menu_of(PLUS_ID).expect("the plus showed no menu");
    assert_eq!(
        rows,
        [
            "Seats (airline.test)",
            "Lisbon stay (hotel.test)",
            "- ",
            "File\u{2026}",
            "Folder\u{2026}"
        ]
    );
    bar.pick(chosen, 0);
    let (_, chosen) = bar.menu_of(PLUS_ID).unwrap();
    bar.pick(chosen, 0);
    let seats = (
        "Seats".to_string(),
        "Seats, airline.test, tab".to_string(),
        "Remove Seats".to_string(),
    );
    assert_eq!(bar.chips(), [seats]);
    assert_eq!(bar.composer(), (true, "pack for the trip".to_string()));
    bar.keys("enter");
    let calls = bar.calls();
    assert!(
        calls
            .contains(&"task claude pack for the trip pages https://www.airline.test/seats".into()),
        "{calls:?}"
    );
}

#[gpui::test]
fn an_at_in_the_composer_opens_the_add_menu_on_its_search(cx: &mut TestAppContext) {
    let mut bar = composing_over(cx, trip_tabs());
    assert!(
        bar.menu_after(|bar| bar.type_text(" me@")).is_none(),
        "an address opened it"
    );
    bar.keys("backspace backspace backspace");
    let (rows, chosen) = (bar.menu_after(|bar| bar.type_text("@"))).expect("the @ opened nothing");
    assert_eq!(
        rows,
        [
            "? Add to thread",
            "- No tabs match \u{201c}{query}\u{201d}",
            "Seats (airline.test)",
            "Lisbon stay (hotel.test)",
            "- ",
            "File\u{2026}",
            "Folder\u{2026}"
        ]
    );
    assert_eq!(bar.composer().1, "pack for the trip @");
    bar.pick(chosen, 3);
    assert_eq!(bar.composer().1, "pack for the trip ");
    assert_eq!(bar.chips()[0].0, "Lisbon stay");
    let (_, chosen) = (bar.menu_after(|bar| bar.type_text("@"))).unwrap();
    bar.cx
        .update(|window, cx| chosen(crate::menu::Closed::Otherwise, window, cx));
    bar.cx.run_until_parked();
    assert_eq!(bar.composer().1, "pack for the trip @");
    assert_eq!(bar.chips().len(), 1);
}

#[gpui::test]
fn the_bar_follows_its_fields_rows_in_the_same_frame(cx: &mut TestAppContext) {
    let mut bar = Bar::with_agents(cx, &[("claude", None)]);
    bar.type_text("flights to Lisbon");
    bar.keys("tab");
    let one_line = bar.asked_height();
    bar.keys("shift-enter");
    assert!(
        bar.asked_height() > one_line,
        "the bar waited for another event to grow"
    );
    bar.keys("backspace");
    assert_eq!(
        bar.asked_height(),
        one_line,
        "the bar waited for another event to shrink"
    );
}

#[gpui::test]
fn a_thread_sent_at_rest_leaves_the_bar_saying_e1(cx: &mut TestAppContext) {
    let mut rest = Resting::with_claude(cx);
    rest.type_text("book a table");
    rest.keys("tab");
    rest.host.calls.take();
    rest.keys("enter");
    assert_eq!(
        rest.host.calls.take(),
        ["task claude book a table", "at rest"]
    );
    assert_eq!(rest.composer(), (false, String::new()));
    let placeholder = (rest.window)
        .read_with(&rest.cx, |rest, cx| {
            let bar = rest.bar.read(cx);
            bar.input.read(cx).placeholder().to_string()
        })
        .unwrap();
    assert_eq!(placeholder, "Search or enter address");
}

#[gpui::test]
fn a_full_width_at_committed_opens_the_add_menu_as_an_at_does(cx: &mut TestAppContext) {
    let mut bar = composing_over(cx, trip_tabs());
    let commit = |bar: &mut Bar| {
        bar.input_method(|input, window, cx| {
            input.replace_text_in_range(None, "\u{ff20}", window, cx)
        })
    };
    let inside = bar.menu_after(|bar| {
        bar.compose("\u{ff20}");
        commit(bar);
    });
    assert!(inside.is_none(), "inside a word, as in an address");
    assert_eq!(bar.composer().1, "pack for the trip\u{ff20}");
    bar.keys("backspace");
    bar.type_text(" ");
    let composing = bar.menu_after(|bar| bar.compose("\u{ff20}"));
    assert!(composing.is_none(), "opened while composing");
    assert!(bar.composing());
    let (rows, chosen) = bar.menu_after(commit).expect("the ＠ opened nothing");
    assert_eq!(rows[0], "? Add to thread");
    assert_eq!(rows[2], "Seats (airline.test)");
    bar.pick(chosen, 2);
    assert_eq!(bar.composer().1, "pack for the trip ");
    assert_eq!(bar.chips()[0].0, "Seats");
}
