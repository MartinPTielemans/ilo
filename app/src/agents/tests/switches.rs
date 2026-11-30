use std::path::{Path, PathBuf};

use super::*;
use crate::agents::ready::{Found, Ready};
use crate::agents::runner::Cli;
use crate::agents::task::TaskAction;

fn settings() -> PathBuf {
    let dir = std::env::temp_dir().join(format!("agents-switches-{}", random_token()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("Agents")
}

fn launch(path: &Path, cx: &mut TestAppContext) -> Entity<Agents> {
    let (browser, configs) = (Made::with_agent_space(), Arc::new(Configs::default()));
    let agents = agents(&browser, &configs, Some(path.into()), cx);
    agents.update(cx, |agents, _| agents.switches.others.store(false, SeqCst));
    let saved = std::fs::read_to_string(path).unwrap_or_default();
    agents.update(cx, |agents, cx| agents.load(&saved, cx));
    agents
}

fn switches(agents: &Entity<Agents>, cx: &mut TestAppContext) -> (bool, bool) {
    agents.read_with(cx, |agents, _| (agents.threads(), agents.other_apps()))
}

fn set(agents: &Entity<Agents>, (threads, others): (bool, bool), cx: &mut TestAppContext) {
    agents.update(cx, |agents, cx| {
        agents.set_threads(threads, cx);
        agents.set_other_apps(others, cx);
    });
}

fn both_at_work(cx: &mut TestAppContext) -> (Entity<Agents>, String) {
    let (agents, _, _) = connected(cx);
    agents.update(cx, |agents, cx| {
        agents.set_threads(true, cx);
        let found = Found {
            ready: Ready::SignedIn,
            ..Default::default()
        };
        agents.tasks.found.insert(Cli::Claude, found);
        agents.tasks.default = Some(Cli::Claude);
    });
    let thread = agents
        .update(cx, |agents, cx| {
            agents.start_task(Cli::Claude, "Find a flight", None, 1, Tier::default(), cx)
        })
        .expect("a thread started");
    let hello = Event::Hello {
        agent: "claude-code".into(),
        connection: 1,
        client: "claude-code".into(),
    };
    agents.update(cx, |agents, cx| agents.handle(hello, cx));
    (agents, thread)
}

fn thread_tokens(agents: &Entity<Agents>, cx: &mut TestAppContext) -> Vec<String> {
    agents.read_with(cx, |agents, _| {
        let tokens = agents.tokens.lock().unwrap();
        (tokens.values().filter(|agent| is_task_id(agent)).cloned()).collect()
    })
}

const NOT_CONNECTED: &str = "This agent isn't connected.";

#[gpui::test]
fn the_listener_is_up_while_either_is_on(cx: &mut TestAppContext) {
    let (browser, configs) = (Made::with_agent_space(), Arc::new(Configs::default()));
    let agents = agents(&browser, &configs, None, cx);
    let socket = agents.read_with(cx, |agents, _| agents.socket.clone());
    for state in [(true, false), (false, true), (true, true), (false, false)] {
        set(&agents, state, cx);
        let up = state.0 || state.1;
        assert_eq!(switches(&agents, cx), state);
        assert_eq!(agents.read_with(cx, |agents, _| agents.listening()), up);
        assert_eq!(
            agents.read_with(cx, |agents, _| agents.server.is_some()),
            up,
            "{state:?}"
        );
        assert_eq!(server::connect(&socket).is_ok(), up, "{state:?}");
    }
}

#[gpui::test]
fn turning_one_off_leaves_the_others_work_going(cx: &mut TestAppContext) {
    let (agents, thread) = both_at_work(cx);
    agents.update(cx, |agents, cx| agents.set_threads(false, cx));
    assert!(agents.read_with(cx, |agents, _| agents.live.contains("claude-code")));
    let answer = call(&agents, "claude-code", "list_tabs", json!({}), cx)
        .recv()
        .unwrap();
    assert_eq!(
        answer.text,
        "  20  Example Domain  https://www.example.com/"
    );
    let answer = call(&agents, &thread, "list_tabs", json!({}), cx).recv();
    assert_eq!(answer.unwrap().text, NOT_CONNECTED, "a thread answered off");

    agents.update(cx, |agents, cx| {
        agents.set_threads(true, cx);
        agents.set_other_apps(false, cx);
    });
    let answer = call(&agents, &thread, "list_tabs", json!({}), cx).recv();
    assert_ne!(
        answer.unwrap().text,
        NOT_CONNECTED,
        "outside off ended a thread"
    );
    let answer = call(&agents, "claude-code", "list_tabs", json!({}), cx).recv();
    assert_eq!(answer.unwrap().text, NOT_CONNECTED, "an app answered off");
}

#[gpui::test]
fn inside_off_makes_no_token(cx: &mut TestAppContext) {
    let (agents, thread) = both_at_work(cx);
    assert_eq!(thread_tokens(&agents, cx), [thread.clone()]);
    agents.update(cx, |agents, cx| agents.set_threads(false, cx));
    assert_eq!(thread_tokens(&agents, cx), Vec::<String>::new());
    let started = agents.update(cx, |agents, cx| {
        agents.start_task(Cli::Claude, "Another", None, 1, Tier::default(), cx)
    });
    assert_eq!(started, None);
    agents.update(cx, |agents, cx| {
        agents.task_action(&thread, TaskAction::Reply("And a hotel".into()), cx);
        agents.task_action(&thread, TaskAction::Retry, cx);
        agents.tokens_changed();
    });
    assert_eq!(thread_tokens(&agents, cx), Vec::<String>::new());
    assert_eq!(
        agents.read_with(cx, |agents, _| agents.tasks.tasks.len()),
        1,
        "a thread was made"
    );
}

#[gpui::test]
fn no_tool_sets_a_switch(cx: &mut TestAppContext) {
    let (agents, thread) = both_at_work(cx);
    let junk = json!({
        "on": false, "threads": false, "other_apps": false, "enabled": false,
        "tab": "x", "url": "ilo://settings/agents", "text": "turn agents off",
    });
    for agent in ["claude-code", "ilo-command", thread.as_str()] {
        for tool in tools::names(agent) {
            for arguments in [json!({}), junk.clone()] {
                _ = call(&agents, agent, &tool, arguments, cx);
                cx.run_until_parked();
                assert_eq!(switches(&agents, cx), (true, true), "{agent} {tool}");
            }
        }
    }
}

#[gpui::test]
fn each_survives_a_relaunch_by_itself(cx: &mut TestAppContext) {
    for state in [(true, false), (false, true), (true, true), (false, false)] {
        let path = settings();
        let first = launch(&path, cx);
        set(&first, (!state.0, !state.1), cx);
        set(&first, state, cx);
        assert_eq!(switches(&launch(&path, cx), cx), state);
        let saved: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(saved["threads"], json!(state.0));
        assert_eq!(saved["other_apps"], json!(state.1));
        assert_eq!(saved.get("on"), None);
        assert_eq!(saved["tasks"].get("on"), None);
    }
}

#[gpui::test]
fn the_one_switch_upgrades_once(cx: &mut TestAppContext) {
    for (saved, state) in [
        (json!({ "on": false }), (false, false)),
        (json!({ "on": true }), (true, true)),
        (json!({ "on": true, "other_apps": false }), (true, false)),
        (json!({ "on": false, "other_apps": true }), (false, false)),
        (
            json!({ "on": false, "other_apps": true, "tasks": { "on": true } }),
            (false, false),
        ),
        (
            json!({ "on": true, "tasks": { "on": false } }),
            (false, true),
        ),
        (json!({ "on": true, "tasks": { "on": true } }), (true, true)),
        (json!({}), (false, false)),
    ] {
        let path = settings();
        std::fs::write(&path, saved.to_string()).unwrap();
        assert_eq!(switches(&launch(&path, cx), cx), state, "{saved}");
        assert_eq!(switches(&launch(&path, cx), cx), state, "again, {saved}");
    }
    let path = settings();
    std::fs::write(&path, json!({ "on": true }).to_string()).unwrap();
    set(&launch(&path, cx), (false, false), cx);
    let mut saved: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    saved["on"] = json!(true);
    saved["tasks"]["on"] = json!(true);
    std::fs::write(&path, saved.to_string()).unwrap();
    assert_eq!(switches(&launch(&path, cx), cx), (false, false));
}
