use std::{
    rc::Rc,
    time::{Duration, Instant},
};

use gpui::{
    Entity, EntityInputHandler, Modifiers, Pixels, Point, SharedString, TestAppContext,
    VisualTestContext, point, px,
};

use crate::agents::task::{ArchivedTask, Card, Dot};
use crate::command_bar::PLACEHOLDER_TEXT;
use crate::shell::{
    Command, Folders, Page, ROW_HEIGHT, SECONDARY, Shell, Slot,
    empty::{
        FADE,
        composer::group_top,
        recents::{Recent, recents},
    },
    library::Archived,
    recorder::{Recorder, shell_main_while_active},
    task_cards::tests::card,
};

fn window_with_no_tab(
    cx: &mut TestAppContext,
) -> (Entity<Shell>, &mut VisualTestContext, Rc<Recorder>) {
    let host = Rc::new(Recorder::default());
    let browser = host.clone();
    let (shell, cx) = shell_main_while_active(browser, cx);
    shell.update(cx, |shell, cx| {
        shell.set_spaces(
            vec![(1, "Space".into(), None, 0, "".into(), "".into(), "".into())],
            cx,
        );
        shell.set_space(1, cx);
        shell.set_tabs(
            1,
            Vec::new(),
            vec![1, 2],
            Vec::new(),
            Folders::default(),
            cx,
        );
    });
    cx.run_until_parked();
    (shell, cx, host)
}

fn middle(shell: &Entity<Shell>, cx: &VisualTestContext) -> Point<Pixels> {
    shell.read_with(cx, |shell, _| shell.page_frame(shell.viewport).0.center())
}

#[gpui::test]
fn the_line_shows_only_while_no_tab_is_selected(cx: &mut TestAppContext) {
    let (shell, cx, _) = window_with_no_tab(cx);
    let start = Instant::now() - Duration::from_secs(10);
    shell.update(cx, |shell, _| shell.empty_since = Some(start));
    let opacity =
        |cx: &VisualTestContext, at| shell.read_with(cx, |shell, _| shell.empty_opacity(at));
    let fade = Duration::from_secs_f32(FADE);
    assert!(opacity(cx, start) < 1e-3, "it starts from nothing");
    let halfway = opacity(cx, start + fade / 2);
    assert!(
        halfway > 0. && halfway < 1.,
        "halfway through the fade it's at {halfway}"
    );
    assert!(opacity(cx, start + fade) > 0.999);

    shell.update(cx, |shell, cx| shell.set_selected(1, cx));
    cx.run_until_parked();
    assert!(shell.read_with(cx, |shell, _| shell.empty_since.is_none()));
    assert_eq!(
        opacity(cx, Instant::now()),
        0.,
        "a page shown has no line, not a fading one"
    );

    shell.update(cx, |shell, cx| shell.set_selected(0, cx));
    cx.run_until_parked();
    assert!(shell.read_with(cx, |shell, _| shell.empty_since.is_some()));
}

fn field_focused(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| {
        let shell = shell.read(cx);
        let resting = shell.resting.as_ref().expect("no field on the empty card");
        resting.bar.read(cx).field_focus(cx).is_focused(window)
    })
}

#[gpui::test]
fn a_click_on_the_empty_card_gives_its_field_the_keyboard(cx: &mut TestAppContext) {
    let (shell, cx, host) = window_with_no_tab(cx);
    let frame = shell.read_with(cx, |shell, _| shell.page_frame(shell.viewport).0);
    let corner = Point::new(
        frame.right() - gpui::px(20.),
        frame.bottom() - gpui::px(20.),
    );
    for at in [middle(&shell, cx), corner] {
        cx.update(|window, cx| window.blur(cx));
        assert!(!field_focused(&shell, cx));
        cx.simulate_click(at, Modifiers::none());
        assert!(field_focused(&shell, cx), "a click at {at:?}");
        assert!(
            host.command_bars.take().is_empty(),
            "a click at {at:?} opened the bar"
        );
    }
}

#[gpui::test]
fn a_page_shown_takes_the_card_away(cx: &mut TestAppContext) {
    let (shell, cx, host) = window_with_no_tab(cx);
    shell.update(cx, |shell, cx| shell.set_selected(1, cx));
    cx.run_until_parked();
    cx.simulate_click(middle(&shell, cx), Modifiers::none());
    assert!(host.command_bars.take().is_empty());
}

#[gpui::test]
fn the_other_targets_that_open_the_bar_only_close_it_too(cx: &mut TestAppContext) {
    let (shell, cx, host) = window_with_no_tab(cx);
    shell.update(cx, |shell, cx| shell.set_selected(1, cx));
    cx.run_until_parked();
    let (new_tab, field) = shell.read_with(cx, |shell, _| {
        let row = shell.list_top_with(0) + shell.layout()[&Slot::NewTab] + ROW_HEIGHT / 2.;
        let field = shell
            .url_field_bounds()
            .expect("the URL field is drawn")
            .center();
        (point(px(100.), px(row)), field)
    });
    for at in [new_tab, field] {
        host.bar_open.set(false);
        cx.simulate_click(at, Modifiers::none());
        assert_eq!(
            host.command_bars.take().len(),
            1,
            "a click at {at:?} opens it"
        );
        cx.simulate_click(at, Modifiers::none());
        assert!(
            host.command_bars.take().is_empty(),
            "a second click at {at:?} opened it again"
        );
    }
}

#[gpui::test]
fn the_url_field_says_what_to_type_only_with_no_page(cx: &mut TestAppContext) {
    let (shell, cx, _) = window_with_no_tab(cx);
    shell.update(cx, |shell, cx| {
        let page = Page {
            url: "https://www.iana.org/domains".into(),
            ..Page::default()
        };
        shell.set_page(1, page, cx);
    });
    let words = |cx: &VisualTestContext| {
        shell.read_with(cx, |shell, cx| {
            let (words, color) = shell.url_field_words(&shell.url(shell.selected), cx);
            (words.to_string(), color.a)
        })
    };
    let now = cx.executor().now();
    shell.update(cx, |shell, _| shell.empty_since = Some(now));
    let (said, alpha) = words(cx);
    assert_eq!(said, PLACEHOLDER_TEXT);
    assert!(
        alpha < 0.1,
        "it starts from nothing with the mark, at {alpha}"
    );
    shell.update(cx, |shell, _| {
        shell.empty_since = Some(now - Duration::from_secs(1))
    });
    let (_, faded_in) = words(cx);
    let (floor, host) = shell.read_with(cx, |shell, _| {
        (shell.palette.gray_floor, shell.palette.text(SECONDARY).a)
    });
    assert!(
        faded_in > floor.max(0.3) - 0.01 && faded_in <= host,
        "reads, no brighter than a host, at {faded_in}"
    );

    shell.update(cx, |shell, cx| shell.set_selected(1, cx));
    cx.run_until_parked();
    let (said, alpha) = words(cx);
    assert_eq!(said, "iana.org");
    assert!(
        alpha > faded_in,
        "the host is brighter than the placeholder"
    );

    shell.update(cx, |shell, cx| shell.set_selected(0, cx));
    cx.run_until_parked();
    assert_eq!(words(cx).0, PLACEHOLDER_TEXT);
}

#[gpui::test]
fn the_welcome_shows_once(cx: &mut TestAppContext) {
    let (shell, cx, _) = window_with_no_tab(cx);
    shell.update(cx, |shell, cx| shell.set_welcome(cx));
    cx.run_until_parked();
    assert!(
        shell.read_with(cx, |shell, _| shell.welcome),
        "the empty card has the welcome"
    );

    shell.update(cx, |shell, cx| shell.set_selected(1, cx));
    cx.run_until_parked();
    shell.update(cx, |shell, cx| shell.set_selected(0, cx));
    cx.run_until_parked();
    assert!(
        !shell.read_with(cx, |shell, _| shell.welcome),
        "once a page showed, it's gone"
    );
}

#[gpui::test]
fn the_welcome_opens_a_new_tab(cx: &mut TestAppContext) {
    let (shell, cx, host) = window_with_no_tab(cx);
    shell.update(cx, |shell, cx| shell.set_welcome(cx));
    cx.run_until_parked();
    cx.simulate_click(middle(&shell, cx), Modifiers::none());
    assert_eq!(host.command_bars.take(), [None]);
}

#[gpui::test]
fn the_welcomes_hint_shows_only_under_the_bar(cx: &mut TestAppContext) {
    let (shell, cx, _) = window_with_no_tab(cx);
    shell.update(cx, |shell, cx| {
        shell.set_welcome(cx);
        shell.show_hint(cx);
    });
    let drawn = |cx: &mut VisualTestContext| {
        shell.update(cx, |shell, cx| shell.welcome_hint(0., 600., cx).is_some())
    };
    assert!(!drawn(cx), "drawn with no bar over the card");
    shell.update(cx, |shell, cx| shell.set_bar_over_card(true, cx));
    assert!(drawn(cx), "not drawn under the bar");
}

#[gpui::test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "GPUI records debug selectors only in debug builds"
)]
fn the_welcome_has_no_line_under_its_title(cx: &mut TestAppContext) {
    use crate::tokens::shell::empty::BUTTON_GAP;
    let (shell, cx, _) = window_with_no_tab(cx);
    shell.update(cx, |shell, cx| shell.set_welcome(cx));
    cx.run_until_parked();
    let title = cx.debug_bounds("welcome-title").expect("no welcome");
    let button = cx.debug_bounds("welcome-button").expect("no button");
    let gap = f32::from(button.top() - title.bottom());
    assert!(
        (gap - BUTTON_GAP).abs() < 0.5,
        "the button is {gap} under the title: something stands between them"
    );
    assert_eq!(cx.debug_bounds("resting-bar"), None);
}

fn composer(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> (bool, String) {
    cx.update(|_, cx| {
        let resting = shell
            .read(cx)
            .resting
            .as_ref()
            .expect("no bar on the empty page");
        let bar = resting.bar.read(cx);
        (bar.composing_thread(), bar.placeholder(cx).to_string())
    })
}

fn rested(host: &Recorder) -> Vec<String> {
    (host.resting.take().into_iter())
        .filter(|call| call != "task agents" && call != "look for agents")
        .collect()
}

#[gpui::test]
fn the_empty_card_rests_on_a_field_that_asks_nothing(cx: &mut TestAppContext) {
    let (shell, cx, host) = window_with_no_tab(cx);
    assert!(host.take().contains(&"command bar in place".to_string()));
    assert_eq!(*host.resting.borrow(), ["task agents"]);
    assert_eq!(
        composer(&shell, cx),
        (false, "Search or enter address".into())
    );
}

#[gpui::test]
fn a_page_shown_drops_the_field(cx: &mut TestAppContext) {
    let (shell, cx, host) = window_with_no_tab(cx);
    cx.simulate_click(middle(&shell, cx), Modifiers::none());
    shell.update(cx, |shell, cx| shell.set_selected(1, cx));
    cx.run_until_parked();
    assert!(shell.read_with(cx, |shell, _| shell.resting.is_none()));
    host.resting.take();
    cx.simulate_input("ex");
    assert_eq!(
        *host.resting.borrow(),
        Vec::<String>::new(),
        "a key reached the dropped field"
    );
    host.take();
    shell.update(cx, |shell, cx| shell.set_selected(0, cx));
    cx.run_until_parked();
    assert!(shell.read_with(cx, |shell, _| shell.resting.is_some()));
    assert!(host.take().contains(&"command bar in place".to_string()));
}

#[gpui::test]
fn tab_grows_the_bar_in_place_and_back_keeps_the_words(cx: &mut TestAppContext) {
    let (shell, cx, host) = window_with_no_tab(cx);
    cx.simulate_click(middle(&shell, cx), Modifiers::none());
    cx.simulate_input("book a table");
    host.resting.take();
    cx.simulate_keystrokes("tab");
    assert!(composer(&shell, cx).0, "⇥ didn't grow the bar");
    for back in ["tab", "shift-tab", "escape"] {
        cx.simulate_keystrokes(back);
        let typed = cx.update(|_, cx| {
            let resting = shell.read(cx).resting.as_ref().unwrap();
            resting.bar.read(cx).typed_text(cx)
        });
        assert_eq!(
            (composer(&shell, cx).0, typed.as_str()),
            (false, "book a table"),
            "{back} back lost the words"
        );
        cx.simulate_keystrokes("tab");
    }
    cx.simulate_keystrokes("escape escape");
    assert!(!composer(&shell, cx).0);
    assert!(
        field_focused(&shell, cx),
        "Esc in search let the keyboard go"
    );
    assert!(shell.read_with(cx, |shell, _| shell.resting.is_some()));
    assert!(
        !rested(&host).iter().any(|call| call.starts_with("asking")),
        "the composer at rest opened Today's slot"
    );
}

#[gpui::test]
fn another_space_takes_the_bar_at_rest_back_to_search(cx: &mut TestAppContext) {
    let (shell, cx, _) = window_with_no_tab(cx);
    shell.update(cx, |shell, cx| {
        shell.set_spaces(
            vec![
                (1, "Space".into(), None, 0, "".into(), "".into(), "".into()),
                (2, "Other".into(), None, 0, "".into(), "".into(), "".into()),
            ],
            cx,
        )
    });
    cx.simulate_click(middle(&shell, cx), Modifiers::none());
    cx.simulate_input("book a table");
    cx.simulate_keystrokes("tab");
    assert!(composer(&shell, cx).0, "⇥ didn't grow the bar");
    shell.update(cx, |shell, cx| {
        shell.set_space(2, cx);
        shell.set_tabs(
            2,
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Folders::default(),
            cx,
        );
    });
    cx.run_until_parked();
    let typed = cx.update(|_, cx| {
        let resting = shell.read(cx).resting.as_ref().unwrap();
        resting.bar.read(cx).typed_text(cx)
    });
    assert_eq!(
        (composer(&shell, cx).0, typed.as_str()),
        (false, "book a table"),
        "the composer came into the other Space"
    );
}

fn closed(id: u64, space: u64, at: f64) -> Archived {
    Archived {
        id,
        url: format!("https://site{id}.example/").into(),
        title: format!("Tab {id}").into(),
        archived: at,
        little: false,
        space,
    }
}

fn left(n: u64, home: u64, at: f64) -> ArchivedTask {
    ArchivedTask {
        agent: format!("task-{n}").into(),
        home,
        title: format!("Thread {n}").into(),
        asked: "".into(),
        dot: Dot::Done,
        about: "".into(),
        ended: at,
        pages: "".into(),
    }
}

fn profile_of(space: u64) -> Option<u64> {
    match space {
        1 | 2 => Some(7),
        3 => Some(8),
        _ => None,
    }
}

fn names(recents: &[Recent]) -> Vec<String> {
    (recents.iter())
        .map(|recent| match recent {
            Recent::Tab { id, .. } => format!("tab {id}"),
            Recent::Thread { agent, .. } => agent.to_string(),
        })
        .collect()
}

#[test]
fn the_recents_are_the_profiles_closed_tabs_and_threads_newest_first_five_at_most() {
    let archive = vec![
        closed(1, 1, 50.),
        closed(2, 3, 90.),
        closed(3, 2, 30.),
        Archived {
            little: true,
            ..closed(4, 1, 95.)
        },
        closed(5, 0, 99.),
        closed(6, 1, 10.),
        closed(7, 2, 5.),
    ];
    let tasks = vec![left(1, 2, 70.), left(2, 3, 80.), left(3, 1, 20.)];
    let listed = recents(&archive, &tasks, profile_of, 7, true);
    assert_eq!(
        names(&listed),
        ["task-1", "tab 1", "tab 3", "task-3", "tab 6"]
    );
    let tabs = recents(&archive, &tasks, profile_of, 7, false);
    assert_eq!(names(&tabs), ["tab 1", "tab 3", "tab 6", "tab 7"]);
    let other = recents(&archive, &tasks, profile_of, 8, true);
    assert_eq!(names(&other), ["tab 2", "task-2"]);
    assert!(recents(&[], &[], profile_of, 7, true).is_empty());
}

#[test]
fn a_tab_the_timer_archived_is_listed_as_a_closed_one_until_4408() {
    let closed_by_the_user = closed(1, 1, 100.);
    let taken_by_the_timer = closed(2, 1, 200.);
    let archive = [taken_by_the_timer, closed_by_the_user];
    let listed = recents(&archive, &[], profile_of, 7, true);
    assert_eq!(names(&listed), ["tab 2", "tab 1"]);
}

fn resting_with_recents(
    threads: bool,
    cx: &mut TestAppContext,
) -> (Entity<Shell>, &mut VisualTestContext, Rc<Recorder>) {
    cx.update(crate::shell::bind_keys);
    let (shell, cx, host) = window_with_no_tab(cx);
    host.threads.set(Some(threads));
    shell.update(cx, |shell, cx| {
        let archive = vec![closed(5, 1, 300.), closed(6, 1, 100.), closed(7, 9, 400.)];
        shell.set_archive(archive, cx);
        shell.set_archived_tasks(vec![left(1, 1, 200.)], cx);
    });
    key_window(cx);
    cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
    assert!(field_focused(&shell, cx), "the field hasn't the keyboard");
    (shell, cx, host)
}

fn listed(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|_, cx| names(&shell.read(cx).recents(cx)))
}

fn recents_focused(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| {
        (shell.read(cx).resting.as_ref()).is_some_and(|resting| resting.recents.is_focused(window))
    })
}

#[gpui::test]
fn down_moves_into_the_recents_and_return_opens_the_row(cx: &mut TestAppContext) {
    let (shell, cx, host) = resting_with_recents(true, cx);
    assert_eq!(listed(&shell, cx), ["tab 5", "task-1", "tab 6"]);
    host.take();
    cx.simulate_keystrokes("down");
    assert!(
        recents_focused(&shell, cx),
        "↓ didn't move into the recents"
    );
    cx.simulate_keystrokes("enter");
    let calls = host.take();
    assert!(
        calls.contains(&"restore archived 5".to_string()),
        "↩ didn't reopen the first row's tab: {calls:?}"
    );
    cx.simulate_keystrokes("down enter");
    assert!(
        host.take().contains(&"task task-1 Restore".to_string()),
        "↩ didn't bring the thread back"
    );
    cx.simulate_keystrokes("down down down enter");
    assert!(
        host.take().contains(&"restore archived 6".to_string()),
        "↓ went past the last row"
    );
    cx.simulate_keystrokes("up up up");
    assert!(field_focused(&shell, cx), "↑ from the first row stayed");
    cx.simulate_keystrokes("down escape");
    assert!(field_focused(&shell, cx), "Esc didn't go back to the field");
}

#[gpui::test]
fn a_recent_thread_has_the_knot_where_a_recent_tab_has_its_favicon(cx: &mut TestAppContext) {
    use crate::tokens::shell::FAVICON_DRAWN;
    let (shell, cx, _) = resting_with_recents(true, cx);
    assert_eq!(listed(&shell, cx), ["tab 5", "task-1", "tab 6"]);
    let knot = crate::shell::noted::drawn("knot recent-1").expect("a recent thread has no knot");
    assert_eq!(
        crate::shell::noted::drawn("knot recent-0"),
        None,
        "a recent tab has the knot"
    );
    let (thread, tab) = (
        crate::shell::noted::drawn("recent-icon 1"),
        crate::shell::noted::drawn("recent-icon 0"),
    );
    let (thread, tab) = (thread.expect("no thread icon"), tab.expect("no tab icon"));
    assert_eq!(knot, thread, "the knot isn't in the favicon's place");
    assert_eq!(f32::from(knot.size.width), FAVICON_DRAWN);
    assert_eq!(thread.left(), tab.left(), "off the favicons' column");
    let (thread, tab) = (
        crate::shell::noted::drawn("recent-title 1"),
        crate::shell::noted::drawn("recent-title 0"),
    );
    assert_eq!(
        thread.expect("no thread title").left(),
        tab.expect("no tab title").left(),
        "the titles don't line up"
    );
}

#[gpui::test]
fn with_agents_off_the_recents_are_closed_tabs_alone(cx: &mut TestAppContext) {
    let (shell, cx, _) = resting_with_recents(false, cx);
    assert_eq!(listed(&shell, cx), ["tab 5", "tab 6"]);
}

#[gpui::test]
fn a_private_window_lists_no_recents(cx: &mut TestAppContext) {
    let (shell, cx, _) = resting_with_recents(true, cx);
    shell.update(cx, |shell, cx| {
        shell.private = true;
        cx.notify();
    });
    assert_eq!(listed(&shell, cx), Vec::<String>::new());
    cx.simulate_keystrokes("down");
    assert!(field_focused(&shell, cx), "↓ left a private window's field");
}

#[gpui::test]
fn with_nothing_recent_the_field_stands_alone(cx: &mut TestAppContext) {
    cx.update(crate::shell::bind_keys);
    let (shell, cx, _) = window_with_no_tab(cx);
    key_window(cx);
    cx.run_until_parked();
    assert_eq!(cx.debug_bounds("resting-recents"), None);
    cx.simulate_keystrokes("down");
    assert!(
        field_focused(&shell, cx),
        "↓ left the field with nothing recent"
    );
}

#[gpui::test]
#[cfg_attr(
    not(debug_assertions),
    ignore = "GPUI records debug selectors only in debug builds"
)]
fn the_recents_stand_under_the_bar_and_give_way_to_words(cx: &mut TestAppContext) {
    let (_, cx, host) = resting_with_recents(true, cx);
    let bar = cx.debug_bounds("resting-bar").expect("no bar at rest");
    let plate = cx.debug_bounds("resting-recents").expect("no recents");
    assert!(
        plate.top() >= bar.bottom(),
        "the recents aren't under the bar"
    );
    let off = f32::from(plate.center().x - bar.center().x);
    assert!(
        off.abs() < 0.5,
        "the recents are {off} off the bar's column"
    );
    let row = cx.debug_bounds("recent-2").expect("no third row");
    host.take();
    cx.simulate_click(row.center(), Modifiers::none());
    assert!(host.take().contains(&"restore archived 6".to_string()));
    cx.simulate_input("bo");
    cx.run_until_parked();
    assert_eq!(cx.debug_bounds("resting-recents"), None, "words left them");
}

fn resting_by_a_pinned_tab(
    cx: &mut TestAppContext,
) -> (Entity<Shell>, &mut VisualTestContext, Rc<Recorder>) {
    cx.update(crate::shell::bind_keys);
    cx.update(crate::text_input::bind_keys);
    let host = Rc::new(Recorder::default());
    let browser = host.clone();
    let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
    cx.update(|window, _| window.activate_window());
    shell.update(cx, |shell, cx| {
        let space = (1, "Space".into(), None, 0, "".into(), "".into(), "".into());
        shell.set_spaces(vec![space], cx);
        shell.set_space(1, cx);
        let folders = Folders::default();
        shell.set_tabs(1, vec![20], Vec::new(), Vec::new(), folders, cx);
    });
    cx.run_until_parked();
    assert!(
        field_focused(&shell, cx),
        "the field didn't take the keyboard"
    );
    (shell, cx, host)
}

fn remove_the_pinned_tab(shell: &Entity<Shell>, cx: &mut VisualTestContext, host: &Recorder) {
    shell.update(cx, |shell, cx| {
        shell.remove_pinned(20, cx);
        let folders = Folders::default();
        shell.set_tabs(1, Vec::new(), Vec::new(), Vec::new(), folders, cx);
    });
    cx.run_until_parked();
    host.take_edits();
}

#[gpui::test]
fn command_z_in_the_empty_field_at_rest_undoes_the_windows_last_step(cx: &mut TestAppContext) {
    let (shell, cx, host) = resting_by_a_pinned_tab(cx);
    remove_the_pinned_tab(&shell, cx, &host);
    assert!(field_focused(&shell, cx));
    cx.simulate_keystrokes("cmd-z");
    assert_eq!(
        host.take_edits(),
        ["reopen 20 as 1001", "move 1001 true 0 0"],
        "⌘Z stopped in the field"
    );
    shell.update(cx, |shell, cx| {
        let folders = Folders::default();
        shell.set_tabs(1, vec![1001], Vec::new(), Vec::new(), folders, cx);
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("shift-cmd-z");
    assert!(!host.take_edits().is_empty(), "⇧⌘Z stopped in the field");
}

#[gpui::test]
fn command_z_after_typing_in_the_field_at_rest_is_the_fields(cx: &mut TestAppContext) {
    let (shell, cx, host) = resting_by_a_pinned_tab(cx);
    remove_the_pinned_tab(&shell, cx, &host);
    cx.simulate_input("book");
    cx.simulate_keystrokes("cmd-z");
    assert_eq!(
        host.take_edits(),
        Vec::<String>::new(),
        "⌘Z undid the window's"
    );
    let typed = cx.update(|_, cx| {
        let resting = shell.read(cx).resting.as_ref().unwrap();
        resting.bar.read(cx).typed_text(cx)
    });
    assert_eq!(typed, "book", "⌘Z changed what was typed");
    cx.simulate_keystrokes("backspace backspace backspace backspace cmd-z");
    assert_eq!(
        host.take_edits(),
        Vec::<String>::new(),
        "⌘Z undid the window's"
    );
}

#[gpui::test]
fn command_z_while_composing_in_the_field_at_rest_is_the_fields(cx: &mut TestAppContext) {
    let (shell, cx, host) = resting_by_a_pinned_tab(cx);
    remove_the_pinned_tab(&shell, cx, &host);
    let field = cx.update(|_, cx| {
        let resting = shell.read(cx).resting.as_ref().unwrap();
        resting.bar.read(cx).field()
    });
    cx.update(|window, cx| {
        field.update(cx, |field, cx| {
            field.replace_and_mark_text_in_range(None, "に", None, window, cx)
        })
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("cmd-z");
    assert_eq!(
        host.take_edits(),
        Vec::<String>::new(),
        "⌘Z undid the window's"
    );
    assert!(
        field.read_with(cx, |field, _| field.composing()),
        "the composition went"
    );
}

#[gpui::test]
fn an_assistant_found_later_shows_at_rest(cx: &mut TestAppContext) {
    let (shell, cx, host) = window_with_no_tab(cx);
    host.unlearned.set(true);
    shell.update(cx, |shell, cx| shell.assistants_learned(cx));
    cx.simulate_click(middle(&shell, cx), Modifiers::none());
    cx.simulate_input("book a table");
    host.resting.take();
    cx.simulate_keystrokes("tab");
    cx.run_until_parked();
    assert!(composer(&shell, cx).0, "⇥ didn't grow the bar");
    let asked = host.resting.take();
    assert_eq!(
        (asked.iter())
            .filter(|call| *call == "look for agents")
            .count(),
        1,
        "⇥ looks for the assistants, once: {asked:?}"
    );
    let agent = |shell: &Entity<Shell>, cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            let resting = shell.read(cx).resting.as_ref().unwrap();
            resting.bar.read(cx).composer_agent().map(String::from)
        })
    };
    assert_eq!(agent(&shell, cx), None, "none found yet");
    cx.simulate_keystrokes("enter");
    assert!(
        !rested(&host)
            .iter()
            .any(|call| call.starts_with("run task")),
        "a thread started with no assistant"
    );

    host.unlearned.set(false);
    shell.update(cx, |shell, cx| shell.assistants_learned(cx));
    cx.run_until_parked();
    assert_eq!(agent(&shell, cx).as_deref(), Some("claude"));
    cx.simulate_keystrokes("enter");
    assert_eq!(
        rested(&host),
        ["run task at rest claude book a table at work"]
    );
}

#[gpui::test]
fn return_in_the_composer_at_rest_starts_the_thread(cx: &mut TestAppContext) {
    let (shell, cx, host) = window_with_no_tab(cx);
    cx.simulate_click(middle(&shell, cx), Modifiers::none());
    cx.simulate_input("book a table");
    host.resting.take();
    cx.simulate_keystrokes("tab");
    assert_eq!(
        host.resting.take(),
        ["look for agents"],
        "⇥ asked the core for more than the assistants"
    );
    cx.simulate_keystrokes("enter");
    assert_eq!(
        rested(&host),
        ["run task at rest claude book a table at work"]
    );
    let typed = cx.update(|_, cx| {
        let resting = shell.read(cx).resting.as_ref().unwrap();
        resting.bar.read(cx).typed_text(cx)
    });
    assert_eq!(typed, "");
}

#[gpui::test]
fn the_composer_at_rest_starts_its_thread_with_what_the_plus_added(cx: &mut TestAppContext) {
    let (shell, cx, host) = window_with_no_tab(cx);
    host.files.set(true);
    cx.simulate_click(middle(&shell, cx), Modifiers::none());
    cx.simulate_input("book a table");
    cx.simulate_keystrokes("tab");
    let bar = cx.update(|_, cx| shell.read(cx).resting.as_ref().unwrap().bar.clone());
    type Shown = Option<(Vec<crate::shell::MenuEntry>, crate::text_input::Chosen)>;
    let menu: Rc<std::cell::RefCell<Shown>> = Rc::default();
    let into = menu.clone();
    cx.update(|_, cx| {
        cx.set_global(crate::menu::EntriesMenu(Rc::new(
            move |items, _, _, _, chosen, _| *into.borrow_mut() = Some((items, chosen)),
        )))
    });
    bar.update_in(cx, |bar, window, cx| bar.open_add_menu_for_test(window, cx));
    let (items, chosen) = menu.take().expect("the plus showed no menu");
    let file = crate::shell::MenuEntry::label(crate::plus::FILE);
    let file = (items.iter().position(|item| item.title == file)).expect("no File…");
    cx.update(|window, cx| chosen(crate::menu::Closed::Chose(file), window, cx));
    cx.run_until_parked();
    let menu = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    cx.simulate_path_prompt_response(|_| Some(vec![menu]));
    cx.run_until_parked();
    host.resting.take();
    cx.simulate_keystrokes("enter");
    assert_eq!(
        rested(&host),
        ["run task at rest claude book a table at work files 1 folder false"]
    );
}

fn composed(cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext, Rc<Recorder>) {
    let (shell, cx, host) = window_with_no_tab(cx);
    cx.simulate_click(middle(&shell, cx), Modifiers::none());
    cx.simulate_input("book a table");
    cx.simulate_keystrokes("tab enter");
    assert!(
        (host.resting.borrow().iter()).any(|call| call.starts_with("run task at rest")),
        "↩ started nothing"
    );
    shell.update(cx, |shell, _| shell.bar_starting());
    (shell, cx, host)
}

fn made(cards: &[Card], shell: &Entity<Shell>, host: &Recorder, cx: &mut VisualTestContext) {
    let space = |id: u64, name: &str, agent: &str| {
        let (name, agent) = (name.to_string().into(), agent.to_string().into());
        (id, name, None, 0, "".into(), agent, "".into())
    };
    let mut spaces = vec![space(1, "Space", "")];
    for made in cards {
        host.space_agents
            .borrow_mut()
            .insert(made.space, made.agent.clone());
        spaces.push(space(made.space, &made.title, "Claude"));
    }
    shell.update(cx, |shell, cx| {
        shell.set_spaces(spaces, cx);
        for made in cards {
            shell.set_tabs(
                made.space,
                Vec::new(),
                vec![made.space * 10],
                Vec::new(),
                Folders::default(),
                cx,
            );
        }
    });
}

fn opened(
    shell: &Entity<Shell>,
    cards: Vec<Card>,
    cx: &mut VisualTestContext,
) -> Option<SharedString> {
    shell.update(cx, |shell, cx| shell.set_task_cards(cards, cx));
    cx.run_until_parked();
    shell.read_with(cx, |shell, _| shell.talk_agent())
}

#[gpui::test]
fn return_in_ask_opens_the_started_task(cx: &mut TestAppContext) {
    let (shell, cx, host) = composed(cx);
    let started = card(2, Dot::Working);
    made(std::slice::from_ref(&started), &shell, &host, cx);
    let elsewhere = Card {
        home: 2,
        ..card(1, Dot::Working)
    };
    let cards = vec![elsewhere.clone()];
    assert_eq!(
        opened(&shell, cards, cx),
        None,
        "another Space's task opened"
    );
    assert_eq!(
        opened(&shell, vec![started, elsewhere], cx),
        Some("task-2".into()),
        "the started task's view didn't open"
    );
}

fn thread_from_empty_space(
    started: Card,
    cx: &mut TestAppContext,
) -> (Entity<Shell>, &mut VisualTestContext, Rc<Recorder>) {
    let (shell, cx, host) = composed(cx);
    cx.update(|_, cx| {
        crate::shell::commands::bind_keys(cx);
        cx.set_reduce_motion(true);
    });
    made(std::slice::from_ref(&started), &shell, &host, cx);
    let agent = started.agent.clone();
    assert_eq!(opened(&shell, vec![started], cx), Some(agent));
    host.bar_open.set(false);
    (shell, cx, host)
}

#[gpui::test]
fn cmd_t_and_cmd_l_open_the_bar_over_a_thread_asked_from_an_empty_space(cx: &mut TestAppContext) {
    for key in ["cmd-t", "cmd-l"] {
        for composer in [true, false] {
            let (shell, cx, host) = thread_from_empty_space(card(2, Dot::Working), &mut *cx);
            crate::shell::conversation::tests::thread_focused(composer, &shell, cx);
            cx.simulate_keystrokes(key);
            cx.run_until_parked();
            let route = format!("{key}, composer {composer}");
            assert!(
                host.bar_open.take(),
                "{route}: no bar opened over the thread"
            );
            assert_eq!(
                host.bar_edits.borrow().last().cloned().flatten(),
                None,
                "{route}: the bar edits the thread in place of a new tab"
            );
            let agent = shell.read_with(&*cx, |shell, _| shell.talk_agent());
            assert_eq!(agent.as_deref(), Some("task-2"), "{route}: the thread went");
        }
    }
}

#[gpui::test]
fn cmd_t_and_cmd_l_from_a_watched_page_over_a_thread_asked_from_an_empty_space(
    cx: &mut TestAppContext,
) {
    for (command, edits) in [(Command::NewTab, None), (Command::EditUrl, Some(1020))] {
        let started = card(2, Dot::Working);
        let (shell, cx, host) = thread_from_empty_space(started.clone(), &mut *cx);
        let thumb = gpui::Bounds::new(point(px(400.), px(300.)), gpui::size(px(160.), px(100.)));
        shell.update(cx, |shell, cx| {
            assert!(shell.watch_task_page(1020, thumb, None, false, cx));
            shell.set_space(started.space, cx);
            shell.set_selected(1020, cx);
        });
        cx.run_until_parked();
        let live = shell.read_with(&*cx, |shell, _| shell.task_page_live());
        assert_eq!(live, Some(1020), "the watched page isn't live");
        shell.update(cx, |shell, cx| shell.run_for_page(command, cx));
        cx.run_until_parked();
        let route = command.name();
        assert!(host.bar_open.take(), "{route}: no bar opened over the page");
        assert_eq!(
            host.bar_edits.borrow().last().cloned().flatten(),
            edits,
            "{route}: the bar edits the wrong tab"
        );
        let (agent, watched) = shell.read_with(&*cx, |shell, _| {
            (
                shell.talk_agent(),
                shell.watched_task_page().map(|(_, tab)| tab),
            )
        });
        assert_eq!(agent.as_deref(), Some("task-2"), "{route}: the thread went");
        let kept = (command == Command::EditUrl).then_some(1020);
        assert_eq!(watched, kept, "{route}: the watched page");
    }
}

#[gpui::test]
fn cmd_t_opens_the_bar_over_the_library_on_an_empty_space(cx: &mut TestAppContext) {
    let (shell, cx, host) = window_with_no_tab(cx);
    cx.update(|window, cx| {
        crate::shell::commands::bind_keys(cx);
        cx.set_reduce_motion(true);
        window.activate_window();
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("cmd-shift-l");
    cx.run_until_parked();
    host.bar_open.set(false);
    cx.simulate_keystrokes("cmd-t");
    cx.run_until_parked();
    assert!(host.bar_open.take(), "⌘T opened no bar over the Library");
    shell.update(cx, |shell, cx| shell.set_library(false, cx));
    cx.run_until_parked();
    let asked = cx.update(|window, cx| shell.read(cx).field_asked(window, cx));
    assert!(
        !asked,
        "the resting field took the keyboard as the Library closed"
    );
}

#[gpui::test]
fn a_thread_with_no_reply_keeps_the_keyboard_from_the_resting_field(cx: &mut TestAppContext) {
    let (shell, cx, host) = window_with_no_tab(cx);
    let started = Card {
        replies: false,
        ..card(2, Dot::Working)
    };
    made(std::slice::from_ref(&started), &shell, &host, cx);
    shell.update(cx, |shell, cx| {
        shell.set_task_cards(vec![started.clone()], cx);
        shell.show_task(started.agent.clone(), cx);
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    let agent = shell.read_with(&*cx, |shell, _| shell.talk_agent());
    assert_eq!(agent.as_deref(), Some("task-2"), "the thread didn't show");
    let asked = cx.update(|window, cx| shell.read(cx).field_asked(window, cx));
    assert!(
        !asked,
        "the resting field under the thread took the keyboard"
    );
}

#[gpui::test]
fn return_in_ask_opens_its_task_when_its_space_comes_after_its_card(cx: &mut TestAppContext) {
    let (shell, cx, host) = composed(cx);
    let started = card(2, Dot::Working);
    shell.update(cx, |shell, cx| {
        shell.composed_started(Some("task-2".into()));
        shell.set_task_cards(vec![started.clone()], cx);
    });
    cx.run_until_parked();
    let area = |cx: &mut VisualTestContext| {
        shell.read_with(cx, |shell, _| {
            (shell.talk_agent(), shell.task_area.is_some())
        })
    };
    assert_eq!(
        area(cx),
        (None, false),
        "it opened with no Space to open in"
    );
    made(std::slice::from_ref(&started), &shell, &host, cx);
    cx.run_until_parked();
    assert_eq!(
        area(cx),
        (Some("task-2".into()), true),
        "the started task's conversation didn't take the page's place once its Space came"
    );
}

#[gpui::test]
fn return_in_the_bars_composer_opens_its_task_over_the_tab(cx: &mut TestAppContext) {
    for (another_shown, opened) in [(false, Some("task-2")), (true, None)] {
        let (shell, cx, host) = window_with_no_tab(cx);
        let started = card(2, Dot::Working);
        shell.update(cx, |shell, cx| {
            shell.set_selected(1, cx);
            shell.bar_starting();
            shell.composed_started(Some("task-2".into()));
            shell.set_task_cards(vec![started.clone()], cx);
            if another_shown {
                shell.set_selected(2, cx);
            }
        });
        made(std::slice::from_ref(&started), &shell, &host, cx);
        cx.run_until_parked();
        let shown = shell.read_with(cx, |shell, _| {
            (shell.talk_agent(), shell.task_area.is_some())
        });
        assert_eq!(
            shown,
            (opened.map(SharedString::from), opened.is_some()),
            "with another tab shown first: {another_shown}"
        );
    }
}

#[gpui::test]
fn return_in_ask_opens_the_task_it_started_alone(cx: &mut TestAppContext) {
    let (shell, cx, host) = composed(cx);
    let (other, started) = (card(3, Dot::Working), card(2, Dot::Working));
    made(&[other.clone(), started.clone()], &shell, &host, cx);
    shell.update(cx, |shell, _| shell.composed_started(Some("task-2".into())));
    assert_eq!(opened(&shell, vec![other.clone()], cx), None);
    assert_eq!(
        opened(&shell, vec![other, started], cx),
        Some("task-2".into())
    );
}

#[gpui::test]
fn a_start_that_made_no_task_opens_no_later_one(cx: &mut TestAppContext) {
    let (shell, cx, host) = composed(cx);
    let later = card(2, Dot::Working);
    made(std::slice::from_ref(&later), &shell, &host, cx);
    shell.update(cx, |shell, _| shell.composed_started(None));
    assert_eq!(
        opened(&shell, vec![later], cx),
        None,
        "a stale mark opened it"
    );
}

#[gpui::test]
fn leaving_the_empty_page_forgets_the_start(cx: &mut TestAppContext) {
    let (shell, cx, host) = window_with_no_tab(cx);
    let (seen, later) = (card(3, Dot::Working), card(2, Dot::Working));
    made(&[seen.clone(), later.clone()], &shell, &host, cx);
    assert_eq!(opened(&shell, vec![seen.clone()], cx), None);
    cx.simulate_click(middle(&shell, cx), Modifiers::none());
    cx.simulate_input("book a table");
    cx.simulate_keystrokes("tab enter");
    shell.update(cx, |shell, _| shell.bar_starting());
    shell.update(cx, |shell, cx| shell.show_task("task-3".into(), cx));
    cx.run_until_parked();
    shell.update(cx, |shell, cx| shell.close_task(cx));
    cx.run_until_parked();
    assert_eq!(shell.read_with(cx, |shell, _| shell.talk_agent()), None);
    assert_eq!(
        opened(&shell, vec![seen, later], cx),
        None,
        "a mark left from before opened it"
    );
}

#[test]
fn the_bar_rests_a_quarter_of_the_way_down() {
    use crate::tokens::shell::composer::TOP;
    assert_eq!(group_top(720.), 180.);
    assert_eq!(group_top(100.), TOP, "it went above TOP");
}

fn key_window(cx: &mut VisualTestContext) {
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
}

#[gpui::test]
fn an_empty_space_gives_its_field_the_keyboard_once_the_window_is_key(cx: &mut TestAppContext) {
    let (shell, cx, host) = window_with_no_tab(cx);
    assert!(
        !field_focused(&shell, cx),
        "the field took the keyboard of a window that isn't key"
    );
    key_window(cx);
    assert!(
        field_focused(&shell, cx),
        "the key window's field has no keyboard"
    );
    assert!(host.command_bars.take().is_empty());

    cx.update(|window, cx| window.blur(cx));
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert!(
        !field_focused(&shell, cx),
        "the field took the keyboard back from where the user put it"
    );
}

#[gpui::test]
fn a_fresh_windows_field_takes_tab_without_a_click(cx: &mut TestAppContext) {
    let (shell, cx, host) = window_with_no_tab(cx);
    host.take();
    key_window(cx);
    assert!(
        field_focused(&shell, cx),
        "the key window's field has no keyboard"
    );
    assert_eq!(
        host.take(),
        ["hold keyboard for page"],
        "the field took GPUI's focus, but the window's keys weren't given to the UI"
    );
    cx.simulate_input("book");
    cx.simulate_keystrokes("tab");
    assert!(
        composer(&shell, cx).0,
        "⇥ with no click didn't reach the field"
    );
}

#[gpui::test]
fn the_field_takes_no_window_keys_from_a_page_the_core_already_shows(cx: &mut TestAppContext) {
    let (_, cx, host) = window_with_no_tab(cx);
    host.shown_now.set(1);
    host.take();
    key_window(cx);
    assert!(
        !host.take().contains(&"hold keyboard for page".to_string()),
        "the field took the window's keys from the page the core shows"
    );
}

#[gpui::test]
fn the_page_shown_after_the_field_takes_the_keys_it_held(app: &mut TestAppContext) {
    let (shell, cx, host) = window_with_no_tab(app);
    host.take();
    key_window(cx);
    assert_eq!(host.take(), ["hold keyboard for page"]);
    shell.update(cx, |shell, cx| shell.set_selected(1, cx));
    cx.run_until_parked();
    assert!(
        host.take().contains(&"focus page".to_string()),
        "the page shown after the field never had the keys the field held for it"
    );

    for asked in ["click", "cmd-t"] {
        let (shell, cx, host) = window_with_no_tab(app);
        key_window(cx);
        match asked {
            "click" => cx.simulate_click(middle(&shell, cx), Modifiers::none()),
            _ => shell.update(cx, |shell, cx| {
                shell.run(crate::shell::Command::NewTab, "ui", cx)
            }),
        }
        cx.run_until_parked();
        assert!(field_focused(&shell, cx), "{asked}");
        host.take();
        shell.update(cx, |shell, cx| shell.set_selected(1, cx));
        cx.run_until_parked();
        assert!(
            !host.take().contains(&"focus page".to_string()),
            "a page took the keys from the field the user asked for by {asked}"
        );
    }
}

#[gpui::test]
fn cmd_t_and_cmd_l_give_the_field_the_keyboard_and_open_no_bar(cx: &mut TestAppContext) {
    use crate::shell::Command;
    let (shell, cx, host) = window_with_no_tab(cx);
    key_window(cx);
    for command in [Command::NewTab, Command::EditUrl] {
        for from in ["ui", "page", "sidebar", "sidebar keys"] {
            cx.update(|window, cx| window.blur(cx));
            shell.update(cx, |shell, cx| shell.run(command, from, cx));
            cx.run_until_parked();
            assert!(
                field_focused(&shell, cx),
                "{command:?} via {from} left the field without the keyboard"
            );
            assert!(
                host.command_bars.take().is_empty(),
                "{command:?} via {from} opened the bar over the field"
            );
        }
    }
    shell.update(cx, |shell, cx| {
        shell.ask_again("Find two tickets".into(), cx)
    });
    assert_eq!(
        host.command_bars.take().len(),
        1,
        "Start Again opened no bar"
    );
}

#[gpui::test]
fn cmd_n_puts_the_caret_in_the_new_windows_field_and_opens_no_bar(cx: &mut TestAppContext) {
    let (shell, cx, host) = window_with_no_tab(cx);
    key_window(cx);
    cx.update(|window, cx| window.blur(cx));
    shell.update(cx, |shell, _| {
        shell.open_bar_when_shown(Instant::now(), false, false)
    });
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert!(
        host.command_bars.take().is_empty(),
        "⌘N's window opened the floating bar over its field"
    );
    assert!(
        field_focused(&shell, cx),
        "⌘N's window left its field without the caret"
    );
    assert!(
        shell.read_with(cx, |shell, _| shell.opening.is_none() && !shell.new_tab),
        "the window still owes a bar, or gave New Tab the bar's plate"
    );
}

#[gpui::test]
fn cmd_t_over_a_page_opens_the_floating_bar(cx: &mut TestAppContext) {
    use crate::shell::Command;
    let (shell, cx, host) = window_with_no_tab(cx);
    key_window(cx);
    shell.update(cx, |shell, cx| shell.set_selected(1, cx));
    cx.run_until_parked();
    for (command, from) in [(Command::NewTab, "ui"), (Command::EditUrl, "page")] {
        shell.update(cx, |shell, cx| shell.run(command, from, cx));
        cx.run_until_parked();
        assert_eq!(
            host.command_bars.take().len(),
            1,
            "{command:?} via {from} over a page opened no bar"
        );
        host.bar_open.set(false);
        shell.update(cx, |shell, cx| shell.command_bar_dismissed(cx));
    }
}

fn typed_at_rest(cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext, Rc<Recorder>) {
    use crate::command_bar::{Suggestion, suggested};
    let (shell, cx, host) = window_with_no_tab(cx);
    key_window(cx);
    shell.update(cx, |shell, cx| {
        shell.run(crate::shell::Command::NewTab, "ui", cx)
    });
    cx.run_until_parked();
    cx.simulate_input("ex");
    let row = Suggestion {
        url: "https://example.com/".into(),
        text: "https://example.com/".into(),
        ..Suggestion::default()
    };
    cx.cx.update(|cx| suggested("ex".into(), vec![row], cx));
    cx.run_until_parked();
    (shell, cx, host)
}

fn resting_rows(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<String> {
    cx.update(|_, cx| {
        let resting = shell.read(cx).resting.as_ref().expect("no field");
        resting.bar.read(cx).row_urls()
    })
}

#[gpui::test]
fn typing_in_the_field_drops_its_suggestions_under_it(cx: &mut TestAppContext) {
    let (shell, cx, host) = typed_at_rest(cx);
    assert!(
        (host.resting.borrow().iter()).any(|call| call.starts_with("suggest")),
        "the field asked the core for nothing: {:?}",
        host.resting.borrow()
    );
    let rows = resting_rows(&shell, cx);
    assert_eq!(
        rows.first().map(String::as_str),
        Some("https://example.com/")
    );
    assert!(
        host.command_bars.take().is_empty(),
        "typing opened the floating bar"
    );
    assert!(field_focused(&shell, cx), "the rows took the caret");
    #[cfg(debug_assertions)]
    {
        let top = shell.read_with(cx, |shell, _| {
            let frame = shell.page_frame(shell.viewport).0;
            frame.top() + px(group_top(f32::from(frame.size.height)))
        });
        let bar = cx.debug_bounds("resting-bar").expect("no bar at rest");
        assert_eq!(bar.top(), top, "the field moved for its rows");
        assert!(
            bar.size.height > px(crate::tokens::command_bar::REST_HEIGHT),
            "the rows didn't drop under the field"
        );
    }
}

#[gpui::test]
fn escape_in_the_field_empties_it_and_keeps_the_caret(cx: &mut TestAppContext) {
    let (shell, cx, host) = typed_at_rest(cx);
    for _ in 0..2 {
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        let typed = cx.update(|_, cx| {
            let resting = shell
                .read(cx)
                .resting
                .as_ref()
                .expect("Esc dropped the field");
            resting.bar.read(cx).typed_text(cx)
        });
        assert_eq!(typed, "", "Esc left the words in the field");
        assert!(
            !resting_rows(&shell, cx).contains(&"https://example.com/".to_string()),
            "Esc left the rows for the words"
        );
        assert!(field_focused(&shell, cx), "Esc took the caret out");
        assert!(host.command_bars.take().is_empty());
    }
}

#[gpui::test]
fn cmd_t_before_the_shown_page_is_heard_of_opens_the_bar(cx: &mut TestAppContext) {
    use crate::shell::Command;
    let (shell, cx, host) = window_with_no_tab(cx);
    key_window(cx);
    host.shown_now.set(1);
    for from in ["ui", "page"] {
        shell.update(cx, |shell, cx| shell.run(Command::NewTab, from, cx));
        cx.run_until_parked();
        assert_eq!(
            host.command_bars.take().len(),
            1,
            "⌘T via {from}, with the core showing a page the shell hadn't heard of, opened no bar"
        );
        host.bar_open.set(false);
        shell.update(cx, |shell, cx| shell.command_bar_dismissed(cx));
    }
}

#[gpui::test]
fn the_field_takes_no_keyboard_from_an_overlay(cx: &mut TestAppContext) {
    use crate::shell::Command;
    let (shell, cx, host) = window_with_no_tab(cx);
    key_window(cx);
    cx.update(|window, cx| window.blur(cx));
    host.bar_open.set(true);
    shell.update(cx, |shell, cx| shell.run(Command::NewTab, "ui", cx));
    cx.run_until_parked();
    assert!(
        !field_focused(&shell, cx),
        "the field took the keyboard from the open bar"
    );
    host.bar_open.set(false);
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert!(
        field_focused(&shell, cx),
        "the field didn't take it once the bar closed"
    );
}

#[gpui::test]
fn another_empty_space_takes_the_keyboard_when_its_page_settles(cx: &mut TestAppContext) {
    let (shell, cx, _) = window_with_no_tab(cx);
    shell.update(cx, |shell, cx| {
        shell.set_spaces(
            vec![
                (1, "Space".into(), None, 0, "".into(), "".into(), "".into()),
                (2, "Other".into(), None, 0, "".into(), "".into(), "".into()),
            ],
            cx,
        );
        shell.set_tabs(2, Vec::new(), vec![3], Vec::new(), Folders::default(), cx);
    });
    key_window(cx);
    assert!(field_focused(&shell, cx));
    cx.update(|window, cx| window.blur(cx));
    shell.update(cx, |shell, cx| shell.set_space(2, cx));
    cx.update(|window, _| window.refresh());
    cx.run_until_parked();
    assert!(
        shell.read_with(cx, |shell, _| shell.settle.is_some()),
        "the page didn't slide in"
    );
    assert!(
        !field_focused(&shell, cx),
        "the field took the keyboard while the pages moved"
    );
    shell.update(cx, |shell, _| {
        if let Some(settle) = &mut shell.settle {
            settle.start -= Duration::from_secs(5);
        }
    });
    while shell.read_with(cx, |shell, _| shell.settle.is_some()) {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
    }
    assert!(
        field_focused(&shell, cx),
        "the settled Space's field has no keyboard"
    );
}

#[gpui::test]
fn closing_the_last_tab_returns_to_the_field_in_search(cx: &mut TestAppContext) {
    let (shell, cx, _) = window_with_no_tab(cx);
    key_window(cx);
    cx.simulate_input("book");
    cx.simulate_keystrokes("tab");
    assert!(composer(&shell, cx).0, "⇥ didn't grow the bar");
    shell.update(cx, |shell, cx| shell.set_selected(1, cx));
    cx.run_until_parked();
    cx.update(|window, cx| window.blur(cx));
    shell.update(cx, |shell, cx| {
        shell.set_tabs(1, Vec::new(), vec![2], Vec::new(), Folders::default(), cx);
        shell.set_selected(0, cx);
    });
    cx.run_until_parked();
    assert_eq!(
        composer(&shell, cx),
        (false, "Search or enter address".into())
    );
    assert!(
        field_focused(&shell, cx),
        "the field came back without the keyboard"
    );
}

#[gpui::test]
fn a_private_windows_bar_composes_no_thread(cx: &mut TestAppContext) {
    for private in [true, false] {
        let (shell, cx, host) = window_with_no_tab(cx);
        host.private_bar.set(private);
        shell.update(cx, |shell, cx| {
            shell.private = private;
            shell.assistants_learned(cx);
        });
        cx.simulate_click(middle(&shell, cx), Modifiers::none());
        cx.simulate_input("book a table");
        cx.simulate_keystrokes("tab");
        assert_eq!(
            composer(&shell, cx).0,
            !private,
            "⇥ grew the bar, private: {private}"
        );
        cx.simulate_keystrokes("enter");
        let ran = rested(&host).iter().any(|c| c.starts_with("run task"));
        assert_eq!(ran, !private, "↩ started a thread, private: {private}");
    }
}

#[gpui::test]
fn each_bar_at_rest_follows_its_own_windows_private_state(cx: &mut TestAppContext) {
    let front_private = Rc::new(std::cell::Cell::new(false));
    let window = |private: bool, cx: &mut TestAppContext| {
        let mut host = Recorder::default();
        host.private_bar = front_private.clone();
        let browser: Rc<Recorder> = Rc::new(host);
        let shell = cx.add_window(|_, cx| Shell::new(browser, cx));
        let entity = shell.root(cx).unwrap();
        shell
            .update(cx, |shell, _, cx| {
                shell.private = private;
                shell.set_spaces(
                    vec![(1, "Space".into(), None, 0, "".into(), "".into(), "".into())],
                    cx,
                );
                shell.set_space(1, cx);
                shell.set_tabs(
                    1,
                    Vec::new(),
                    vec![1, 2],
                    Vec::new(),
                    Folders::default(),
                    cx,
                );
            })
            .unwrap();
        gpui::VisualTestContext::from_window(*shell, cx).run_until_parked();
        entity
    };
    let (regular, private) = (window(false, cx), window(true, cx));
    let offered = |shell: &Entity<Shell>, cx: &mut TestAppContext| {
        shell.update(cx, |shell, cx| shell.assistants_learned(cx));
        cx.update(|cx| {
            let resting = shell.read(cx).resting.as_ref().expect("a bar at rest");
            resting.bar.read(cx).composer_agent().map(String::from)
        })
    };
    front_private.set(true);
    assert_eq!(
        offered(&regular, cx).as_deref(),
        Some("claude"),
        "a regular window behind a private one took its state"
    );
    front_private.set(false);
    assert_eq!(
        offered(&private, cx),
        None,
        "a private window behind a regular one offered threads"
    );
}
