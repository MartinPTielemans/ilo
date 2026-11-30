use std::rc::Rc;

use gpui::{Entity, TestAppContext, VisualTestContext, px};

use super::Item;
use crate::agent_history::{Past, Step, read, write};
use crate::shell::commands::ShellHandle;
use crate::shell::recorder::Recorder;
use crate::shell::{Command, Folders, HistoryDeleted, Section, Shell, history_deleted};

const DAY: u64 = 24 * 60 * 60;

fn past(id: &str, ended: u64) -> Past {
    Past {
        id: id.into(),
        title: format!("Task {id}"),
        agent: "Claude Code".into(),
        started: ended - 60,
        ended,
        pages: vec![("Booking".into(), "https://taberna.example/booking".into())],
        orders: 1,
        messages: 0,
        steps: vec![Step {
            at: ended - 30,
            action: "click".into(),
            site: "taberna.example".into(),
            refused: String::new(),
            ..Default::default()
        }],
        answers: "claude-code".into(),
        end: Some(crate::agents::kept::End::Done),
        sorted: None,
    }
}

fn agents(cx: &mut TestAppContext) -> (Entity<Shell>, Rc<Recorder>, &mut VisualTestContext) {
    let now = crate::usage::now();
    let kept = [
        past("2", now - 60),
        past("1", now - DAY),
        past("0", now - 30 * DAY),
    ];
    keeping(&kept, cx)
}

fn keeping<'a>(
    kept: &[Past],
    cx: &'a mut TestAppContext,
) -> (Entity<Shell>, Rc<Recorder>, &'a mut VisualTestContext) {
    let host = Rc::new(Recorder::default());
    host.agent_history.borrow_mut().insert(0, write(kept));
    let browser = host.clone();
    let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
    shell.update(cx, |shell, cx| {
        let space = (
            1,
            "Space 1".into(),
            None,
            0,
            "".into(),
            "".into(),
            "".into(),
        );
        shell.set_spaces(vec![space], cx);
        shell.set_tabs(1, Vec::new(), vec![10], Vec::new(), Folders::default(), cx);
        shell.set_space(1, cx);
        shell.set_selected(10, cx);
        shell.section = Section::Agents;
        shell.set_library(true, cx);
        shell.library_motion = None;
        shell.sidebar_fade = None;
    });
    cx.run_until_parked();
    (shell, host, cx)
}

fn listed(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<String> {
    shell.read_with(cx, |shell, _| {
        let items = &shell.library.as_ref().unwrap().items;
        (items.iter())
            .filter_map(|item| match item {
                Item::Past(index) => Some(shell.agent_history[*index].id.clone()),
                Item::Clear => Some("clear".into()),
                _ => None,
            })
            .collect()
    })
}

fn file(host: &Recorder) -> Vec<String> {
    let text = host
        .agent_history
        .borrow()
        .get(&0)
        .cloned()
        .unwrap_or_default();
    read(&text).into_iter().map(|past| past.id).collect()
}

#[gpui::test]
fn agents_lists_the_profiles_past_tasks_for_30_days(cx: &mut TestAppContext) {
    let (shell, host, cx) = agents(cx);
    assert_eq!(listed(&shell, cx), ["clear", "2", "1"]);
    assert_eq!(
        file(&host),
        ["2", "1"],
        "the 30-day-old task stayed in the file"
    );
}

#[gpui::test]
fn a_past_thread_has_the_knot_where_a_past_session_has_its_mark(cx: &mut TestAppContext) {
    use crate::tokens::shell::FAVICON_DRAWN;
    let now = crate::usage::now();
    let kept = [
        past("task-3-100", now - 60),
        past("session-1-100", now - 120),
    ];
    let (_, _, _) = keeping(&kept, cx);
    let drawn = |name: &str| crate::shell::noted::drawn(name);
    let knot = drawn("knot past task-3-100").expect("a past thread has no knot");
    let mark = drawn("mark past session-1-100").expect("a past session has no mark");
    assert!(
        drawn("knot past session-1-100").is_none(),
        "a session has the knot"
    );
    assert!(
        drawn("mark past task-3-100").is_none(),
        "a thread kept the session's mark"
    );
    assert_eq!(knot.size.width, px(FAVICON_DRAWN));
    assert_eq!(knot.size.height, px(FAVICON_DRAWN));
    assert_eq!(knot.center().x, mark.center().x, "off the marks' column");
    let title = drawn("title past task-3-100").expect("no thread title");
    let other = drawn("title past session-1-100").expect("no session title");
    assert_eq!(title.left(), other.left(), "the titles don't line up");
    assert_eq!(
        knot.center().y,
        (title.top() + drawn("about past task-3-100").unwrap().bottom()) / 2.,
        "off its row's middle"
    );
}

#[gpui::test]
fn one_deletes_alone_and_clear_takes_them_all(cx: &mut TestAppContext) {
    let (shell, host, cx) = agents(cx);
    shell.update(cx, |shell, cx| shell.delete_past_task("2", cx));
    assert!(host.confirming.take().is_none(), "a thread's ✕ asked first");
    assert_eq!(listed(&shell, cx), ["clear", "1"]);
    assert_eq!(file(&host), ["1"]);
    assert_eq!(host.undo_toasts.borrow().as_slice(), ["Thread Deleted"]);
    shell.update(cx, |shell, cx| shell.undo(cx));
    assert_eq!(
        listed(&shell, cx),
        ["clear", "2", "1"],
        "⌘Z didn't bring it back"
    );
    assert_eq!(file(&host), ["2", "1"]);

    shell.update(cx, |shell, cx| shell.clear_agent_history(cx));
    assert_eq!(file(&host), ["2", "1"], "Clear went before it asked");
    let (message, _, confirmed) = host.confirming.take().expect("Clear didn't ask");
    assert_eq!(message, "Remove 2 threads?");
    cx.update(|_, cx| confirmed(cx));
    assert!(listed(&shell, cx).is_empty());
    assert!(file(&host).is_empty());
}

#[gpui::test]
fn clear_counts_what_it_shows_and_removes_their_conversations(cx: &mut TestAppContext) {
    let (shell, host, cx) = agents(cx);
    let now = crate::usage::now();
    let sorted = crate::agent_history::Sorted {
        handed: 3,
        moved: 3,
        folders: 1,
    };
    let sort = Past::sort("claude", now - 120, now - 100, sorted);
    let text = host.agent_history.borrow().get(&0).cloned().unwrap();
    let with_sort = write(&[sort.clone()]) + &text;
    host.agent_history.borrow_mut().insert(0, with_sort);
    shell.update(cx, |shell, cx| shell.clear_agent_history(cx));
    let (message, detail, confirmed) = host.confirming.take().expect("Clear didn't ask");
    assert_eq!(
        message, "Remove 2 threads?",
        "it counted what it doesn't show"
    );
    assert_eq!(
        detail,
        "Their conversations are removed from this computer."
    );
    assert!(
        host.kept_removed.borrow().is_empty(),
        "it went before it asked"
    );
    cx.update(|_, cx| confirmed(cx));
    assert_eq!(
        file(&host),
        [sort.id],
        "the sort's entry went with the threads"
    );
    assert_eq!(
        host.kept_removed.borrow().as_slice(),
        [0],
        "the conversations stayed"
    );
}

#[gpui::test]
fn undoing_a_threads_delete_puts_back_it_alone(cx: &mut TestAppContext) {
    let (shell, host, cx) = agents(cx);
    shell.update(cx, |shell, cx| shell.delete_past_task("2", cx));
    let now = crate::usage::now();
    let text = host.agent_history.borrow().get(&0).cloned().unwrap();
    let newer = write(&[past("3", now - 5)]) + &text;
    host.agent_history.borrow_mut().insert(0, newer);
    shell.update(cx, |shell, cx| shell.undo(cx));
    assert_eq!(file(&host), ["3", "2", "1"], "⌘Z wrote over a newer thread");
    shell.update(cx, |shell, cx| shell.redo(cx));
    assert_eq!(file(&host), ["3", "1"]);

    shell.update(cx, |shell, cx| shell.clear_agent_history(cx));
    let (_, _, confirmed) = host.confirming.take().expect("Clear didn't ask");
    cx.update(|_, cx| confirmed(cx));
    assert!(file(&host).is_empty());
    shell.update(cx, |shell, cx| shell.undo(cx));
    assert_eq!(file(&host), ["2"], "⌘Z brought back what Clear removed");
}

#[gpui::test]
fn deleting_history_deletes_them(cx: &mut TestAppContext) {
    let (shell, host, cx) = agents(cx);
    cx.update(|_, cx| cx.set_global(ShellHandle(shell.downgrade())));
    shell.update(cx, |shell, cx| {
        shell.run(Command::ClearBrowsingData, "ui", cx)
    });
    assert_eq!(file(&host), ["2", "1"]);
    let now = crate::usage::now();
    let hour = HistoryDeleted::Some {
        begin: now - 3600,
        end: u64::MAX,
        urls: Vec::new(),
    };
    cx.update(|_, cx| history_deleted(0, hour, cx));
    assert_eq!(file(&host), ["1"]);
    cx.update(|_, cx| history_deleted(1, HistoryDeleted::All, cx));
    assert_eq!(file(&host), ["1"]);
    cx.update(|_, cx| history_deleted(0, HistoryDeleted::All, cx));
    assert!(file(&host).is_empty());
}

#[gpui::test]
fn a_private_window_lists_no_past_tasks(cx: &mut TestAppContext) {
    let host = Rc::new(Recorder::default());
    host.agent_history
        .borrow_mut()
        .insert(0, write(&[past("1", crate::usage::now())]));
    let browser = host.clone();
    let (shell, cx) =
        cx.add_window_view(|_, cx| Shell::private_window(browser, 1, "Private".into(), 0, cx));
    shell.update(cx, |shell, cx| {
        shell.section = Section::Agents;
        shell.set_library(true, cx);
    });
    cx.run_until_parked();
    assert!(shell.read_with(cx, |shell, _| shell.agent_history.is_empty()));
}

fn page(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<String> {
    shell.read_with(cx, |shell, _| {
        let library = shell.library.as_ref().unwrap();
        (library.items.iter())
            .map(|item| match *item {
                Item::PastHead(index) => format!("head {}", shell.agent_history[index].id),
                Item::Heading(heading) => heading.to_string(),
                Item::Day(day) => super::day_heading(day),
                Item::PastSite(index) => {
                    let (site, answer) = &library.sites[index];
                    format!("{site} {answer:?}")
                }
                Item::PastStep(index, step) => {
                    format!("step {}", shell.agent_history[index].steps[step].action)
                }
                _ => "list".to_string(),
            })
            .collect()
    })
}

#[gpui::test]
fn a_past_tasks_page_lists_its_steps_and_sites_with_revoke(cx: &mut TestAppContext) {
    let (shell, host, cx) = agents(cx);
    host.agent_answers.borrow_mut().insert(
        "claude-code".into(),
        vec![
            ("taberna.example".into(), true),
            ("elsewhere.example".into(), false),
        ],
    );
    shell.update(cx, |shell, cx| {
        let past = &mut shell.agent_history[0];
        past.steps.push(Step {
            at: past.ended - 10,
            action: "read_page".into(),
            site: "menu.example".into(),
            refused: String::new(),
            ..Default::default()
        });
        let entries = shell.agent_history.clone();
        shell.browser.set_agent_history(0, &write(&entries));
        shell.open_past_task("2", cx);
    });
    assert_eq!(
        page(&shell, cx),
        [
            "head 2",
            "Sites",
            "taberna.example Some(true)",
            "menu.example None",
            "Steps",
            "step read_page",
            "step click",
        ],
        "a site it didn't go to was listed, or its steps weren't newest first"
    );
    shell.update(cx, |shell, cx| shell.revoke_past_site(0, cx));
    assert_eq!(
        host.agent_answers.borrow()["claude-code"],
        [("elsewhere.example".to_string(), false)]
    );
    assert_eq!(page(&shell, cx)[2], "taberna.example None");
    shell.update(cx, |shell, cx| shell.revoke_past_site(1, cx));
    assert_eq!(host.agent_answers.borrow()["claude-code"].len(), 1);
    shell.update(cx, |shell, cx| shell.close_past_task(cx));
    assert_eq!(listed(&shell, cx), ["clear", "2", "1"]);
    shell.update(cx, |shell, cx| shell.open_past_task("1", cx));
    assert_eq!(page(&shell, cx)[0], "head 1");
    let search = shell.read_with(cx, |shell, _| {
        shell.library.as_ref().unwrap().search.clone()
    });
    cx.update(|window, cx| {
        search.update(cx, |search, cx| {
            search.set_text("Task".into(), 4, window, cx)
        })
    });
    cx.run_until_parked();
    assert_eq!(listed(&shell, cx), ["clear", "2", "1"]);
}

#[gpui::test]
fn a_past_tasks_failed_step_says_why_as_its_trace_does(cx: &mut TestAppContext) {
    let (shell, _, cx) = agents(cx);
    let titles = shell.update(cx, |shell, _| {
        let past = &mut shell.agent_history[0];
        let at = past.ended - 10;
        let failed = |action: &str, why: &str| Step {
            at,
            action: action.into(),
            site: "taberna.example".into(),
            failed: Some(why.into()),
            ..Default::default()
        };
        let steps = [failed("type", "not found"), failed("read_page", "")];
        past.steps.extend(steps);
        (0..3)
            .map(|step| shell.past_step_title(0, step).unwrap())
            .collect::<Vec<_>>()
    });
    assert_eq!(titles[1..], ["Couldn't type: not found", "Couldn't read"]);
    assert!(!titles[0].starts_with("Couldn't"), "{titles:?}");
}

fn named(
    cx: &mut VisualTestContext,
    role: gpui::accesskit::Role,
    label: &str,
) -> Option<(gpui::accesskit::NodeId, gpui::accesskit::Node)> {
    let tree = cx.a11y_tree().expect("GPUI built a tree");
    (tree.nodes.into_iter()).find(|(_, node)| node.role() == role && node.label() == Some(label))
}

#[gpui::test]
fn a_past_request_opens_to_what_it_sent(cx: &mut TestAppContext) {
    use crate::agents::request::Sent;
    use gpui::accesskit::{Action, Role};
    let (shell, _, cx) = agents(cx);
    let sent = (1..=10).map(|n| Sent {
        depth: 0,
        name: format!("field{n}"),
        value: n.to_string(),
    });
    shell.update(cx, |shell, cx| {
        let past = &mut shell.agent_history[0];
        past.steps.push(Step {
            at: past.ended - 10,
            action: "request".into(),
            site: "httpbin.org".into(),
            target: "POST /anything".into(),
            url: "https://httpbin.org/anything".into(),
            sent: sent.collect(),
            ..Default::default()
        });
        let entries = shell.agent_history.clone();
        shell.browser.set_agent_history(0, &write(&entries));
        shell.open_past_task("2", cx);
    });
    cx.simulate_a11y_activation();
    cx.run_until_parked();
    let title = "Sent POST /anything to httpbin.org";
    let (request, node) =
        named(cx, Role::ListBoxOption, title).expect("the request is a row of the list");
    assert_eq!(node.is_expanded(), Some(false));
    let tree = cx.a11y_tree().expect("GPUI built a tree");
    let opens = tree
        .nodes
        .iter()
        .filter(|(_, node)| node.is_expanded().is_some());
    assert_eq!(opens.count(), 1, "a step that sent nothing opens");
    cx.simulate_a11y_action(request, Action::Click);
    cx.run_until_parked();
    let (_, node) =
        named(cx, Role::ListBoxOption, title).expect("the request is a row of the list");
    assert_eq!(node.is_expanded(), Some(true));
    let (all, _) = named(cx, Role::Button, "Show all 10 lines").expect("ten lines take Show all");
    cx.simulate_a11y_action(all, Action::Click);
    cx.run_until_parked();
    assert!(named(cx, Role::Button, "Show all 10 lines").is_none());
    let (request, _) =
        named(cx, Role::ListBoxOption, title).expect("the request is a row of the list");
    cx.simulate_a11y_action(request, Action::Click);
    cx.run_until_parked();
    let (_, node) =
        named(cx, Role::ListBoxOption, title).expect("the request is a row of the list");
    assert_eq!(node.is_expanded(), Some(false));
}

#[cfg(unix)]
#[gpui::test]
fn a_thread_with_no_title_reads_the_same_in_every_row(cx: &mut TestAppContext) {
    use crate::agents::task::handed::NEW_THREAD;
    use crate::agents::tests::handed::an_unnamed_thread_ended;

    let (threads, agent, tab, relaunch) = an_unnamed_thread_ended(cx);
    let (card, panel) = threads.read_with(cx, |threads, cx| {
        let mut cards = threads.shown_cards(cx).into_iter();
        let card = cards.find(|card| *card.agent == *agent);
        let panel = threads.conversation(&agent, cx).expect("its conversation");
        (card.expect("its card").title, panel.title)
    });
    let mut ended = threads.update(cx, |threads, cx| threads.take_ended(cx));
    let (_, record) = ended.pop().expect("its record");
    assert_eq!(record.title, "");
    threads.update(cx, |threads, cx| threads.dismiss_task(&agent, cx));
    let (archived, stood) = threads.read_with(cx, |threads, cx| {
        (threads.archived_tasks(cx), threads.past_stand_ins())
    });

    let (shell, host, cx) = agents(cx);
    let kept = write(&[record]);
    assert!(!kept.contains(tab), "the file has the tab's title");
    host.agent_history.borrow_mut().insert(0, kept);
    let shells = [shell.downgrade()];
    let rows = |archived, stood: &[_], cx: &mut VisualTestContext| {
        cx.update(|_, cx| crate::shell::send_past_stand_ins(stood, &shells, cx));
        shell.update(cx, |shell, cx| shell.set_archived_tasks(archived, cx));
        shell.read_with(cx, |shell, _| {
            assert_eq!(shell.agent_history.len(), 1);
            let archive = shell.row_name(Item::Task(0), 0);
            (archive, shell.row_name(Item::Past(0), 0))
        })
    };
    let (archive, history) = rows(archived, &stood, cx);
    for title in [card, panel, archive, history] {
        assert_eq!(title, tab);
    }

    let threads = relaunch(cx);
    let (card, panel, archived, stood) = threads.read_with(cx, |threads, cx| {
        let archived = threads.archived_tasks(cx);
        let mut cards = threads.kept_cards(cx).into_iter();
        let card = cards.find(|card| card.agent == archived[0].agent);
        let panel = threads.conversation(&archived[0].agent, cx);
        let panel = panel.expect("its conversation").title;
        let stood = threads.past_stand_ins();
        (card.expect("its card").title, panel, archived, stood)
    });
    assert!(stood.is_empty());
    let (archive, history) = rows(archived, &stood, cx);
    for title in [card, panel, archive, history] {
        assert_eq!(title, NEW_THREAD);
    }
}
