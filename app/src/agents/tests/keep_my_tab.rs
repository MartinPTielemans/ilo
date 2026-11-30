use super::kept::Run;
use super::*;
use crate::agents::keep::{GIVE_TO_USER, KEPT_THEIRS, ONLY_THE_USER};
use crate::agents::runner::Cli;
use crate::agents::task::ilo::IloKind;
use crate::agents::task::{Card, Line, TaskAction};

const SPACE: u64 = 100;
const SEATS: u64 = 41;
const MAP: u64 = 43;

fn started(name: &str, cx: &mut TestAppContext) -> (Run, String) {
    let run = Run::new(name, cx);
    let thread = run.start(Cli::Claude, cx);
    let mut tabs = run.browser.tabs.borrow_mut();
    tabs.retain(|(_, space, ..)| *space != SPACE);
    tabs.extend([
        (SEATS, SPACE, "Seats", "https://tickets.example/seats"),
        (MAP, SPACE, "Seat map", "https://seatmap.example/"),
    ]);
    drop(tabs);
    (run, thread)
}

fn act(agents: &Entity<Agents>, key: &str, action: TaskAction, cx: &mut TestAppContext) {
    agents.update(cx, |agents, cx| _ = agents.task_action(key, action, cx));
    cx.run_until_parked();
}

fn space_of(browser: &Made, tab: u64) -> u64 {
    (browser.tabs.borrow().iter())
        .find(|each| each.0 == tab)
        .map_or(0, |each| each.1)
}

fn refusal(
    agents: &Entity<Agents>,
    agent: &str,
    tool: &str,
    tab: u64,
    cx: &mut TestAppContext,
) -> Option<String> {
    let answer = call(agents, agent, tool, json!({ "tab": tab }), cx);
    cx.run_until_parked();
    (answer.try_recv().ok())
        .filter(|answer| answer.error)
        .map(|answer| answer.text)
}

fn card(agents: &Entity<Agents>, key: &str, cx: &mut TestAppContext) -> Card {
    let cards = agents.read_with(cx, |agents, cx| agents.shown_cards(cx));
    (cards.into_iter().find(|card| card.agent == key)).expect("its card")
}

#[gpui::test]
fn keep_as_my_tab_moves_the_page_to_the_users_tabs_and_says_so(cx: &mut TestAppContext) {
    let (run, thread) = started("keep-moves", cx);
    run.browser.user.set(Some(7));
    act(&run.agents, &thread, TaskAction::KeepAsMyTab(SEATS), cx);
    assert_eq!(space_of(&run.browser, SEATS), 7);
    assert_eq!(run.browser.tabs.borrow()[0].0, SEATS, "at the top of Today");
    assert!(run.browser.muted.borrow().contains(&(SEATS, false)));
    assert_eq!(space_of(&run.browser, MAP), SPACE);
    let kept: Vec<_> = (run.talk(&thread, cx).lines.into_iter())
        .filter_map(|line| match line {
            Line::Ilo(line) if matches!(line.kind, IloKind::KeptTab { .. }) => Some(line),
            _ => None,
        })
        .collect();
    let [line] = &kept[..] else {
        panic!("one line of the keep: {kept:?}");
    };
    assert_eq!(
        line.kind,
        IloKind::KeptTab {
            title: "Seats".into()
        }
    );
    assert!(crate::agents::task::ilo::buttons(line).is_empty());
    assert!(
        log(&run.agents, &thread, cx).contains(&(
            "kept".into(),
            "tickets.example".into(),
            "".into()
        )),
        "{:?}",
        log(&run.agents, &thread, cx)
    );
    assert_eq!(card(&run.agents, &thread, cx).kept, [SEATS]);
}

#[gpui::test]
fn a_call_on_a_kept_tab_is_refused_as_the_users(cx: &mut TestAppContext) {
    let (run, thread) = started("keep-refuses", cx);
    assert_eq!(refusal(&run.agents, &thread, "read_page", SEATS, cx), None);
    act(&run.agents, &thread, TaskAction::KeepAsMyTab(SEATS), cx);
    for tool in ["read_page", "snapshot", "close_tab"] {
        assert_eq!(
            refusal(&run.agents, &thread, tool, SEATS, cx).as_deref(),
            Some(KEPT_THEIRS),
            "{tool}"
        );
    }
    assert_eq!(
        space_of(&run.browser, SEATS),
        1,
        "closed or moved by a refused call"
    );
    assert_eq!(refusal(&run.agents, &thread, "read_page", MAP, cx), None);
}

#[gpui::test]
fn only_the_user_takes_a_tab_out_of_a_thread(cx: &mut TestAppContext) {
    let (run, thread) = started("keep-only-user", cx);
    assert_eq!(
        refusal(&run.agents, &thread, GIVE_TO_USER, SEATS, cx).as_deref(),
        Some(ONLY_THE_USER)
    );
    assert_eq!(space_of(&run.browser, SEATS), SPACE);
    assert!(
        log(&run.agents, &thread, cx).contains(&(
            GIVE_TO_USER.into(),
            "".into(),
            ONLY_THE_USER.into()
        )),
        "{:?}",
        log(&run.agents, &thread, cx)
    );
    let did = crate::agents::tools::Did {
        tool: GIVE_TO_USER.into(),
        ..Default::default()
    };
    assert_eq!(
        crate::agents::tools::entry_title(&did, true, None),
        ONLY_THE_USER
    );
    assert_eq!(
        crate::agents::tools::refusal_shown(GIVE_TO_USER, ONLY_THE_USER),
        ""
    );
    for agent in [thread.as_str(), "claude-code"] {
        assert!(
            crate::agents::tools::names(agent).contains(&GIVE_TO_USER.to_string()),
            "{agent} has no {GIVE_TO_USER}"
        );
    }
}

#[gpui::test]
fn a_kept_tab_given_back_is_the_threads_again(cx: &mut TestAppContext) {
    let (run, thread) = started("keep-back", cx);
    act(&run.agents, &thread, TaskAction::KeepAsMyTab(SEATS), cx);
    act(&run.agents, &thread, TaskAction::GiveBack(10), cx);
    assert_eq!(space_of(&run.browser, 10), 1, "a tab it never had");
    act(&run.agents, &thread, TaskAction::GiveBack(SEATS), cx);
    assert_eq!(space_of(&run.browser, SEATS), SPACE);
    assert_eq!(refusal(&run.agents, &thread, "read_page", SEATS, cx), None);
    assert!(card(&run.agents, &thread, cx).kept.is_empty());
    assert!(
        (log(&run.agents, &thread, cx).iter()).any(|entry| entry.0 == "given"),
        "{:?}",
        log(&run.agents, &thread, cx)
    );
}

#[gpui::test]
fn an_outside_apps_tab_is_kept_and_given_back_the_same(cx: &mut TestAppContext) {
    let (agents, browser, _) = connected(cx);
    let hello = Event::Hello {
        agent: "claude-code".into(),
        connection: 1,
        client: "claude-code".into(),
    };
    agents.update(cx, |agents, cx| agents.handle(hello, cx));
    assert_eq!(refusal(&agents, "claude-code", "read_page", 20, cx), None);
    let key = agents.read_with(cx, |agents, cx| agents.shown_cards(cx)[0].agent.to_string());
    let space = browser.agent_space("claude-code");
    act(&agents, &key, TaskAction::KeepAsMyTab(20), cx);
    assert_eq!(space_of(&browser, 20), 1);
    assert_eq!(
        refusal(&agents, "claude-code", "read_page", 20, cx).as_deref(),
        Some(KEPT_THEIRS)
    );
    let lines = agents.read_with(cx, |agents, cx| agents.conversation(&key, cx));
    assert!(
        (lines.expect("its conversation").lines.iter()).any(|line| matches!(
            line,
            Line::Ilo(line) if matches!(line.kind, IloKind::KeptTab { .. })
        )),
        "no line of the keep"
    );
    assert_eq!(card(&agents, &key, cx).kept, [20]);
    act(&agents, &key, TaskAction::GiveBack(20), cx);
    assert_eq!(space_of(&browser, 20), space);
    assert_eq!(refusal(&agents, "claude-code", "read_page", 20, cx), None);
    assert_eq!(
        refusal(&agents, "claude-code", GIVE_TO_USER, 20, cx).as_deref(),
        Some(ONLY_THE_USER)
    );
}

#[cfg(header_space_private)]
const PRIVATE: u64 = 9;

#[cfg(header_space_private)]
fn started_private(name: &str, cx: &mut TestAppContext) -> (Run, String) {
    let run = Run::new(name, cx);
    run.browser.private.borrow_mut().push(PRIVATE);
    let thread = (run.agents)
        .update(cx, |agents, cx| {
            let tier = crate::agents::tier::Tier::default();
            agents.start_task(Cli::Claude, "Find seats", None, PRIVATE, tier, cx)
        })
        .expect("started");
    let mut tabs = run.browser.tabs.borrow_mut();
    tabs.extend([
        (SEATS, SPACE, "Seats", "https://tickets.example/seats"),
        (MAP, SPACE, "Seat map", "https://seatmap.example/"),
    ]);
    drop(tabs);
    (run, thread)
}

#[cfg(header_space_private)]
fn keeps(run: &Run, thread: &str, cx: &mut TestAppContext) -> usize {
    (run.talk(thread, cx).lines.iter())
        .filter(
            |line| matches!(line, Line::Ilo(line) if matches!(line.kind, IloKind::KeptTab { .. })),
        )
        .count()
}

#[cfg(header_space_private)]
#[gpui::test]
fn a_private_threads_tab_is_kept_in_its_own_private_window(cx: &mut TestAppContext) {
    let (run, thread) = started_private("keep-private", cx);
    run.browser.user.set(Some(7));
    act(&run.agents, &thread, TaskAction::KeepAsMyTab(SEATS), cx);
    assert_eq!(*run.browser.moves.borrow(), [(SEATS, PRIVATE)]);
    assert_eq!(space_of(&run.browser, SEATS), PRIVATE);
    assert_eq!(space_of(&run.browser, MAP), SPACE);
    assert_eq!(keeps(&run, &thread, cx), 1);
    assert!(
        log(&run.agents, &thread, cx).contains(&(
            "kept".into(),
            "tickets.example".into(),
            "".into()
        )),
        "{:?}",
        log(&run.agents, &thread, cx)
    );
    assert_eq!(
        refusal(&run.agents, &thread, "read_page", SEATS, cx).as_deref(),
        Some(KEPT_THEIRS)
    );
    assert_eq!(
        refusal(&run.agents, &thread, GIVE_TO_USER, MAP, cx).as_deref(),
        Some(ONLY_THE_USER)
    );
    assert_eq!(space_of(&run.browser, MAP), SPACE);
    assert!(card(&run.agents, &thread, cx).kept.is_empty(), "a way back");
    act(&run.agents, &thread, TaskAction::GiveBack(SEATS), cx);
    assert_eq!(space_of(&run.browser, SEATS), PRIVATE);
}

#[cfg(header_space_private)]
#[gpui::test]
fn a_refused_keep_leaves_the_tab_with_the_private_thread(cx: &mut TestAppContext) {
    let (run, thread) = started_private("keep-private-refused", cx);
    run.browser.session_ended.set(true);
    act(&run.agents, &thread, TaskAction::KeepAsMyTab(SEATS), cx);
    assert_eq!(space_of(&run.browser, SEATS), SPACE);
    assert!(!run.browser.muted.borrow().contains(&(SEATS, false)));
    assert_eq!(keeps(&run, &thread, cx), 0);
    assert_eq!(refusal(&run.agents, &thread, "read_page", SEATS, cx), None);
    let logged = log(&run.agents, &thread, cx);
    assert!(
        (logged.iter()).any(|entry| entry.0 == "kept" && !entry.2.is_empty()),
        "{logged:?}"
    );
    assert!(card(&run.agents, &thread, cx).kept.is_empty());
}
