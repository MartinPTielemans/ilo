use std::sync::Arc;

use super::*;
use crate::agents::model::http;
use crate::agents::model::tests::{FAKE, Stand, endpoint, events, stand};
use crate::agents::ready::{Found, Ready};
use crate::agents::runner::{self, Failure, Out};
use crate::agents::task::{Road, Start, State};
use crate::agents::turns::run::Account;

fn at_work(road: Road, cx: &mut TestAppContext) -> (Entity<Agents>, Rc<Made>, String) {
    let (browser, configs) = (Made::with_agent_space(), Arc::new(Configs::default()));
    let agents = agents(&browser, &configs, None, cx);
    agents.update(cx, |agents, cx| {
        agents.set_threads(true, cx);
        for cli in [Cli::Claude, Cli::Codex] {
            let found = Found {
                ready: Ready::SignedIn,
                ..Default::default()
            };
            agents.tasks.found.insert(cli, found);
        }
    });
    let agent = agents
        .update(cx, |agents, cx| {
            agents.start_task(
                road,
                "Find the band's newest video",
                None,
                1,
                Tier::default(),
                cx,
            )
        })
        .expect("started");
    agents.update(cx, |agents, _| {
        agents.task_mut(&agent).unwrap().state = State::Working
    });
    browser.paused.borrow_mut().clear();
    (agents, browser, agent)
}

fn said(agents: &Entity<Agents>, agent: &str, out: Out, cx: &mut TestAppContext) {
    let event = runner::Event {
        agent: agent.into(),
        run: agents.read_with(cx, |agents, _| agents.run_of(agent)),
        out,
    };
    agents.update(cx, |agents, cx| agents.task_said(event, cx));
}

fn paused(browser: &Made) -> Vec<String> {
    browser.paused.borrow().clone()
}

const CLI_ROADS: [Cli; 2] = [Cli::Claude, Cli::Codex];

#[gpui::test]
fn a_threads_media_pauses_as_its_turn_ends_done(cx: &mut TestAppContext) {
    for cli in CLI_ROADS {
        let (agents, browser, agent) = at_work(cli.into(), cx);
        assert_eq!(paused(&browser), Vec::<String>::new(), "{cli:?}: at work");
        said(&agents, &agent, Out::Ended(None), cx);
        assert_eq!(paused(&browser), [agent.clone()], "{cli:?}");
    }
}

#[gpui::test]
fn a_threads_media_pauses_once_as_it_finishes(cx: &mut TestAppContext) {
    for cli in CLI_ROADS {
        let (agents, browser, agent) = at_work(cli.into(), cx);
        let done = json!({ "result": "It's the one from Friday." });
        assert!(
            !call(&agents, &agent, "finish", done, cx)
                .recv()
                .unwrap()
                .error
        );
        assert_eq!(paused(&browser), [agent.clone()], "{cli:?}");
        said(&agents, &agent, Out::Ended(None), cx);
        assert_eq!(paused(&browser), [agent.clone()], "{cli:?}: paused again");
    }
}

#[gpui::test]
fn a_threads_media_pauses_as_the_user_stops_it(cx: &mut TestAppContext) {
    for cli in CLI_ROADS {
        let (agents, browser, agent) = at_work(cli.into(), cx);
        agents.update(cx, |agents, cx| agents.stop_task(&agent, cx));
        assert_eq!(paused(&browser), [agent.clone()], "{cli:?}");
    }
}

#[gpui::test]
fn a_threads_media_pauses_as_it_hands_back_with_a_question(cx: &mut TestAppContext) {
    for cli in CLI_ROADS {
        let (agents, browser, agent) = at_work(cli.into(), cx);
        let ask = json!({ "question": "Which of the two?", "answers": ["Live", "Studio"] });
        let _asked = call(&agents, &agent, "ask", ask, cx);
        assert_eq!(paused(&browser), [agent.clone()], "{cli:?}");
    }
}

#[gpui::test]
fn a_threads_media_pauses_as_it_fails(cx: &mut TestAppContext) {
    for cli in CLI_ROADS {
        let (agents, browser, agent) = at_work(cli.into(), cx);
        let failure = Failure::Other("It ran into an error.".into());
        said(&agents, &agent, Out::Ended(Some(failure)), cx);
        assert_eq!(paused(&browser), [agent.clone()], "{cli:?}");
    }
}

#[gpui::test]
fn an_outside_agents_session_pauses_nothing(cx: &mut TestAppContext) {
    let (agents, browser, _) = connected(cx);
    let answer = call(
        &agents,
        "claude-code",
        "open_tab",
        json!({ "url": "https://video.example/watch" }),
        cx,
    );
    let opened = page_done(&agents, &browser, answer, shop_tree(), cx);
    assert!(opened.text.starts_with("Opened tab"), "{}", opened.text);
    let closed = Event::Closed {
        agent: "claude-code".into(),
        connection: 1,
    };
    agents.update(cx, |agents, cx| agents.handle(closed, cx));
    assert_eq!(paused(&browser), Vec::<String>::new());
}

fn listing() -> crate::agents::model::tests::Answer {
    let listing = json!({ "models": [{ "key": "fake-1", "title": "Fake One", "window": 64000 }] })
        .to_string();
    crate::agents::model::tests::Answer::Send(format!(
        "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{listing}",
        listing.len()
    ))
}

fn account(stand: &Stand) -> Account {
    let endpoint = Arc::new(endpoint(stand));
    let models = http::list(&FAKE, &endpoint).expect("its listing");
    Account {
        id: "fake-key".into(),
        maker: "Fake Maker".into(),
        wire: &FAKE,
        endpoint,
        models,
    }
}

fn looped(
    mut turns: Vec<crate::agents::model::tests::Answer>,
    cx: &mut TestAppContext,
) -> (Entity<Agents>, Rc<Made>, String, Stand) {
    cx.executor().allow_parking();
    turns.insert(0, listing());
    let stand = stand(turns);
    let (browser, configs) = (Made::with_agent_space(), Arc::new(Configs::default()));
    let agents = agents(&browser, &configs, None, cx);
    let account = account(&stand);
    agents.update(cx, |agents, cx| {
        agents.set_threads(true, cx);
        agents.tasks.accounts.push(account);
    });
    let road = agents.read_with(cx, |agents, _| agents.loop_road("fake-key", None));
    let start = Start::from(Tier::default());
    let agent = agents
        .update(cx, |agents, cx| {
            agents.start_task(
                road.unwrap(),
                "Find the band's newest video",
                None,
                1,
                start,
                cx,
            )
        })
        .expect("started");
    (agents, browser, agent, stand)
}

fn until(cx: &mut TestAppContext, mut done: impl FnMut(&mut TestAppContext) -> bool) {
    for _ in 0..500 {
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("it never happened");
}

fn state(agents: &Entity<Agents>, agent: &str, cx: &mut TestAppContext) -> State {
    agents.read_with(cx, |agents, _| agents.task(agent).unwrap().state.clone())
}

#[gpui::test]
fn a_looped_threads_media_pauses_as_its_turn_ends_done(cx: &mut TestAppContext) {
    let turn = events(&[
        json!({ "say": "It's the one from Friday." }),
        json!({ "done": "stop" }),
    ]);
    let (agents, browser, agent, _stand) = looped(vec![turn], cx);
    until(cx, |cx| {
        matches!(state(&agents, &agent, cx), State::Done { .. })
    });
    assert_eq!(paused(&browser), [agent]);
}

#[gpui::test]
fn a_looped_threads_media_pauses_as_it_hands_back_with_a_question(cx: &mut TestAppContext) {
    let ask = json!({ "question": "Which of the two?", "answers": ["Live", "Studio"] });
    let turn = events(&[
        json!({ "use": { "id": "u1", "tool": "ask", "with": ask } }),
        json!({ "done": "calls" }),
    ]);
    let (agents, browser, agent, _stand) = looped(vec![turn], cx);
    until(cx, |cx| {
        matches!(state(&agents, &agent, cx), State::Asking { .. })
    });
    assert_eq!(paused(&browser), [agent.clone()]);
    agents.update(cx, |agents, cx| agents.stop_task(&agent, cx));
    assert_eq!(
        paused(&browser),
        [agent.clone(), agent],
        "stopped as it asked"
    );
}
