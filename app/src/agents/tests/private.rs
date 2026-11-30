use super::switched::{account, browser_with, done, listing};
use super::*;
use crate::agents::model::tests::{events, stand};
use crate::agents::tier::Tier;
#[cfg(header_space_private)]
use {
    super::switched::{files_holding, profile},
    crate::agents::kept::{self, cards},
    crate::agents::runner::Cli,
};

const PRIVATE: u64 = 9;
const ASKED: &str = "Find a quiet hotel near the clinic";
const FIRST: &str = "The Harbour Inn has rooms.";
#[cfg(header_space_private)]
const REPLY: &str = "Any with parking?";
#[cfg(header_space_private)]
const SECOND: &str = "It has six spaces.";

#[cfg(header_space_private)]
#[gpui::test]
fn a_private_windows_thread_in_the_loop_goes_on_from_memory_and_writes_nothing(
    cx: &mut TestAppContext,
) {
    let stand = stand(vec![
        listing("p", "P"),
        events(&[
            json!({ "use": { "id": "u1", "tool": "list_tabs", "with": {} } }),
            json!({ "use": { "id": "u2", "tool": "your_tabs", "with": {} } }),
            json!({ "done": "calls" }),
        ]),
        events(&[json!({ "say": FIRST }), json!({ "done": "stop" })]),
        events(&[json!({ "say": SECOND }), json!({ "done": "stop" })]),
    ]);
    let profile = profile("private-loop");
    let accounts = vec![account(&stand, "p-key", "Maker P")];
    let (browser, agents) = browser_with(Some(&profile), accounts, cx);
    browser.private.borrow_mut().push(PRIVATE);
    (browser.tabs.borrow_mut()).push((95, PRIVATE, "Private stay", "https://private.example/"));
    agents.update(cx, |agents, cx| agents.set_your_tabs(true, cx));
    let road = agents.read_with(cx, |agents, _| agents.loop_road("p-key", None));
    let agent = agents
        .update(cx, |agents, cx| {
            agents.start_task(road?, ASKED, None, PRIVATE, Tier::default(), cx)
        })
        .expect("started");
    let space = agents.read_with(cx, |agents, _| agents.task(&agent).unwrap().space);
    assert!(space != 0 && space != PRIVATE, "{space}");
    assert_eq!(
        *browser.task_from.borrow(),
        [TaskSpace::PrivateSessionOf(PRIVATE)]
    );
    done(&agents, &agent, cx);
    agents.update(cx, |agents, cx| agents.reply(&agent, REPLY, cx));
    done(&agents, &agent, cx);

    let seen = stand.seen.lock().unwrap();
    assert_eq!(seen.len(), 4, "a listing, a turn of two calls and a turn");
    assert!(seen[2].body.contains("wikipedia.org"), "{}", seen[2].body);
    for each in &seen[2..] {
        assert!(!each.body.contains("private.example"), "{}", each.body);
        assert!(!each.body.contains("Private stay"), "{}", each.body);
    }
    for said in [ASKED, FIRST, REPLY] {
        assert!(seen[3].body.contains(said), "{said}: {}", seen[3].body);
    }
    let ended = agents.update(cx, |agents, cx| agents.take_ended(cx));
    assert!(ended.is_empty(), "Library › Agents was given it");
    cx.run_until_parked();
    assert!(!profile.join(kept::FOLDER).exists());
    assert!(!profile.join(cards::FOLDER).exists());
    for said in [ASKED, FIRST, REPLY, SECOND] {
        let found = files_holding(&profile, said);
        assert!(found.is_empty(), "{said} in {found:?}");
    }
    _ = std::fs::remove_dir_all(&profile);
}

#[cfg(all(unix, header_space_private))]
#[gpui::test]
fn a_private_windows_thread_on_a_program_keeps_no_session_and_writes_nothing(
    cx: &mut TestAppContext,
) {
    use super::kept::{Run, beside};
    use crate::agents::runner::Out;
    let run = Run::new("private-program", cx);
    run.browser.private.borrow_mut().push(PRIVATE);
    let agent = (run.agents)
        .update(cx, |agents, cx| {
            agents.start_task(Cli::Claude, ASKED, None, PRIVATE, Tier::default(), cx)
        })
        .expect("started");
    let (args, first) = run.ran(1);
    assert!(
        args.iter().any(|arg| arg == "--no-session-persistence"),
        "{args:?}"
    );
    assert!(
        !(args.iter()).any(|arg| arg == "--session-id" || arg == "--resume"),
        "{args:?}"
    );
    assert!(first.starts_with(ASKED), "{first}");
    assert_eq!(
        *run.browser.task_from.borrow(),
        [TaskSpace::PrivateSessionOf(PRIVATE)]
    );
    run.said(&agent, Out::Said(FIRST.into()), cx);
    run.said(&agent, Out::Ended(None), cx);
    (run.agents).update(cx, |agents, cx| agents.reply(&agent, REPLY, cx));
    let input = beside(&run.program, "in.1");
    super::switched::until(cx, |_| {
        std::fs::read_to_string(&input).is_ok_and(|sent| sent.lines().count() >= 2)
    });
    let sent = std::fs::read_to_string(&input).unwrap();
    let second: Value = serde_json::from_str(sent.lines().nth(1).unwrap()).unwrap();
    assert_eq!(second["message"]["content"], json!(REPLY));
    assert!(!beside(&run.program, "args.2").exists(), "another run");
    run.said(&agent, Out::Said(SECOND.into()), cx);
    run.said(&agent, Out::Ended(None), cx);

    let ended = (run.agents).update(cx, |agents, cx| agents.take_ended(cx));
    assert!(ended.is_empty(), "Library › Agents was given it");
    cx.run_until_parked();
    assert_eq!(run.kept(cx), (0, 0));
    assert!(!run.profile.join(kept::FOLDER).exists());
    assert!(!run.profile.join(cards::FOLDER).exists());
    for (path, text) in run.files() {
        for said in [ASKED, FIRST, REPLY, SECOND] {
            assert!(!text.contains(said), "{said} in {}", path.display());
        }
    }
}

#[gpui::test]
fn a_private_window_starts_no_thread_where_it_would_have_no_private_space(cx: &mut TestAppContext) {
    let stand = stand(vec![
        listing("p", "P"),
        events(&[json!({ "say": FIRST }), json!({ "done": "stop" })]),
    ]);
    let accounts = vec![account(&stand, "p-key", "Maker P")];
    let (browser, agents) = browser_with(None, accounts, cx);
    browser.private.borrow_mut().push(PRIVATE);
    browser.session_ended.set(true);
    let road = agents
        .read_with(cx, |agents, _| agents.loop_road("p-key", None))
        .expect("a road");
    let from_private = agents.update(cx, |agents, cx| {
        agents.start_task(road.clone(), ASKED, None, PRIVATE, Tier::default(), cx)
    });
    cx.run_until_parked();
    assert_eq!(from_private, None);
    assert!(agents.read_with(cx, |agents, _| agents.tasks.tasks.is_empty()));
    assert!(browser.made.borrow().is_empty());
    assert_eq!(
        *browser.task_from.borrow(),
        [TaskSpace::PrivateSessionOf(PRIVATE)]
    );
    assert_eq!(stand.seen.lock().unwrap().len(), 1, "a turn ran");

    let agent = agents
        .update(cx, |agents, cx| {
            agents.start_task(road, ASKED, None, 1, Tier::default(), cx)
        })
        .expect("started");
    done(&agents, &agent, cx);
    assert_eq!(browser.made.borrow().len(), 1);
}

#[cfg(header_space_private)]
#[gpui::test]
fn a_private_windows_thread_asks_its_session_again_and_never_the_profile(cx: &mut TestAppContext) {
    let stand = stand(vec![
        listing("p", "P"),
        events(&[json!({ "say": FIRST }), json!({ "done": "stop" })]),
    ]);
    let accounts = vec![account(&stand, "p-key", "Maker P")];
    let (browser, agents) = browser_with(None, accounts, cx);
    browser.private.borrow_mut().push(PRIVATE);
    let road = agents.read_with(cx, |agents, _| agents.loop_road("p-key", None));
    let agent = agents
        .update(cx, |agents, cx| {
            agents.start_task(road?, ASKED, None, PRIVATE, Tier::default(), cx)
        })
        .expect("started");
    done(&agents, &agent, cx);
    assert_eq!(
        *browser.task_from.borrow(),
        [TaskSpace::PrivateSessionOf(PRIVATE)]
    );

    browser.private.borrow_mut().clear();
    browser.agent_spaces.borrow_mut().remove(&agent);
    let tabs = browser.tabs.borrow().len();
    let opened = call(
        &agents,
        &agent,
        "open_tab",
        json!({ "url": "https://example.com/" }),
        cx,
    );
    cx.run_until_parked();
    assert_eq!(
        *browser.task_from.borrow(),
        [TaskSpace::PrivateSessionOf(PRIVATE); 2]
    );
    assert_eq!(
        browser.made.borrow().len(),
        1,
        "a Space made in the profile"
    );
    assert_eq!(browser.tabs.borrow().len(), tabs, "a tab opened");
    let answer = opened.try_recv().expect("an answer");
    assert!(answer.error, "{}", answer.text);
}

#[cfg(not(header_space_private))]
#[gpui::test]
fn a_private_window_starts_no_thread_where_the_core_has_no_private_space(cx: &mut TestAppContext) {
    let stand = stand(vec![listing("p", "P")]);
    let accounts = vec![account(&stand, "p-key", "Maker P")];
    let (browser, agents) = browser_with(None, accounts, cx);
    browser.private.borrow_mut().push(PRIVATE);
    let road = agents.read_with(cx, |agents, _| agents.loop_road("p-key", None));
    let started = agents.update(cx, |agents, cx| {
        agents.start_task(road?, ASKED, None, PRIVATE, Tier::default(), cx)
    });
    cx.run_until_parked();
    assert_eq!(started, None);
    assert!(agents.read_with(cx, |agents, _| agents.tasks.tasks.is_empty()));
    assert!(
        browser.made.borrow().is_empty(),
        "a Space made in the profile"
    );
    assert_eq!(
        *browser.task_from.borrow(),
        [TaskSpace::PrivateSessionOf(PRIVATE)]
    );
}
