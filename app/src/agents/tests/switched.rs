use std::path::{Path, PathBuf};
use std::sync::Arc;

use super::*;
use crate::agents::model::http;
use crate::agents::model::tests::{Answer, FAKE, Stand, endpoint, events, stand};
use crate::agents::ready::{Found, Ready};
use crate::agents::runner::Cli;
use crate::agents::task::ilo::IloKind;
use crate::agents::task::{Line, Road, State, TaskAction};
use crate::agents::tier::Tier;
use crate::agents::turns::run::Account;
use crate::model_menu::ModelPick;

const SECRET: &str = "stand-in-vault-secret-4410";

pub(super) fn listing(prefix: &str, name: &str) -> Answer {
    let listing = json!({ "models": [
        { "key": format!("{prefix}-1"), "title": format!("{name} One"), "window": 64000 },
        { "key": format!("{prefix}-2"), "title": format!("{name} Two"), "window": 32000 },
    ] })
    .to_string();
    Answer::Send(format!(
        "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{listing}",
        listing.len()
    ))
}

pub(super) fn account(stand: &Stand, id: &str, maker: &str) -> Account {
    let endpoint = Arc::new(endpoint(stand));
    let models = http::list(&FAKE, &endpoint).expect("its listing");
    Account {
        id: id.into(),
        maker: maker.into(),
        wire: &FAKE,
        endpoint,
        models,
    }
}

pub(super) fn until(cx: &mut TestAppContext, mut done: impl FnMut(&mut TestAppContext) -> bool) {
    for _ in 0..500 {
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    panic!("it never happened");
}

pub(super) fn done(agents: &Entity<Agents>, agent: &str, cx: &mut TestAppContext) {
    until(cx, |cx| {
        agents.read_with(cx, |agents, _| {
            matches!(agents.task(agent).unwrap().state, State::Done { .. })
        })
    });
}

pub(super) fn browser_with(
    profile: Option<&Path>,
    accounts: Vec<Account>,
    cx: &mut TestAppContext,
) -> (Rc<Made>, Entity<Agents>) {
    cx.executor().allow_parking();
    let (browser, configs) = (Made::with_agent_space(), Arc::new(Configs::default()));
    let settings = profile.map(|profile| profile.join("agents.json"));
    let agents = agents(&browser, &configs, settings, cx);
    agents.update(cx, |agents, cx| {
        agents.set_threads(true, cx);
        agents.tasks.accounts.extend(accounts);
    });
    (browser, agents)
}

pub(super) fn profile(name: &str) -> PathBuf {
    let profile = std::env::temp_dir().join(format!("switched-{name}-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&profile);
    std::fs::create_dir_all(&profile).unwrap();
    profile
}

#[cfg(unix)]
fn fake_program(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("switched-cli-{}-{name}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let program = dir.join("claude");
    std::fs::write(&program, "#!/bin/sh\nexec cat >> \"$0.in\"\n").unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    for _ in 0..100 {
        match crate::child::command(&program)
            .stdin(std::process::Stdio::null())
            .status()
        {
            Err(error) if error.kind() == std::io::ErrorKind::ExecutableFileBusy => {
                std::thread::sleep(std::time::Duration::from_millis(10))
            }
            ran => {
                ran.expect("the fake program didn't run");
                _ = std::fs::remove_file(program.with_extension("in"));
                return program;
            }
        }
    }
    panic!("the fake program stayed busy for a second");
}

pub(super) fn files_holding(dir: &Path, text: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return found;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(files_holding(&path, text));
        } else if std::fs::read(&path)
            .is_ok_and(|bytes| String::from_utf8_lossy(&bytes).contains(text))
        {
            found.push(path);
        }
    }
    found
}

fn pick(agents: &Entity<Agents>, agent: &str, on: &str, model: &str, cx: &mut TestAppContext) {
    agents.update(cx, |agents, cx| {
        agents.task_action(agent, TaskAction::PickModel(on.into(), model.into()), cx)
    });
}

fn says_switched(agents: &Entity<Agents>, agent: &str, model: &str, cx: &mut TestAppContext) {
    let lines = agents.read_with(cx, |agents, cx| {
        agents.conversation(agent, cx).unwrap().lines
    });
    let switched = (lines.iter()).filter(|line| {
        matches!(line, Line::Ilo(line) if line.kind == IloKind::Switched { model: model.into() })
    });
    assert_eq!(switched.count(), 1, "{lines:?}");
}

#[gpui::test]
fn a_switch_to_another_account_carries_the_conversation_to_its_model(cx: &mut TestAppContext) {
    let stand = stand(vec![
        listing("first", "First"),
        listing("other", "Other"),
        events(&[
            json!({ "say": "The flight is at nine." }),
            json!({ "done": "stop" }),
        ]),
        events(&[json!({ "say": "It's on time." }), json!({ "done": "stop" })]),
    ]);
    let accounts = vec![
        account(&stand, "first-key", "First Maker"),
        account(&stand, "other-key", "Other Maker"),
    ];
    let (_, agents) = browser_with(None, accounts, cx);
    let road = agents.read_with(cx, |agents, _| agents.loop_road("first-key", None));
    let agent = agents
        .update(cx, |agents, cx| {
            agents.start_task(road?, "When is my flight?", None, 1, Tier::default(), cx)
        })
        .expect("started");
    done(&agents, &agent, cx);

    pick(&agents, &agent, "other-key", "other-2", cx);
    let road = agents.read_with(cx, |agents, _| agents.task(&agent).unwrap().road.clone());
    assert_eq!(
        road,
        Some(Road::Loop {
            account: "other-key".into(),
            model: "other-2".into()
        })
    );
    says_switched(&agents, &agent, "Other Two", cx);
    agents.update(cx, |agents, cx| agents.reply(&agent, "Is it on time?", cx));
    done(&agents, &agent, cx);
    let seen = stand.seen.lock().unwrap();
    assert_eq!(seen.len(), 4, "two listings and a turn on each");
    assert!(seen[3].head.contains("/talk/other-2"), "{}", seen[3].head);
    let log = serde_json::from_str::<Value>(&seen[3].body).unwrap()["log"].to_string();
    for said in [
        "When is my flight?",
        "The flight is at nine.",
        "Is it on time?",
    ] {
        assert!(log.contains(said), "{said}: {log}");
    }
}

#[cfg(unix)]
#[gpui::test]
fn a_switch_off_a_program_carries_its_conversation_to_the_accounts_model(cx: &mut TestAppContext) {
    let stand = stand(vec![
        listing("other", "Other"),
        events(&[json!({ "say": "Booked." }), json!({ "done": "stop" })]),
    ]);
    let (_, agents) = browser_with(None, vec![account(&stand, "other-key", "Other Maker")], cx);
    let program = fake_program("off");
    agents.update(cx, |agents, _| {
        let found = Found {
            ready: Ready::SignedIn,
            program: Some(program.clone()),
            ..Default::default()
        };
        agents.tasks.found.insert(Cli::Claude, found);
        agents.tasks.default = Some(Cli::Claude);
    });
    let agent = agents
        .update(cx, |agents, cx| {
            agents.start_task(Cli::Claude, "Book the table", None, 1, Tier::default(), cx)
        })
        .expect("started");
    agents.update(cx, |agents, cx| {
        let run = agents.run_of(&agent);
        for out in [
            runner::Out::Said("The table at eight is free.".into()),
            runner::Out::Ended(None),
        ] {
            let agent = agent.clone();
            agents.task_said(runner::Event { agent, run, out }, cx);
        }
    });
    pick(&agents, &agent, "other-key", "", cx);
    says_switched(&agents, &agent, "Other One", cx);
    agents.update(cx, |agents, cx| agents.reply(&agent, "Book it.", cx));
    done(&agents, &agent, cx);
    let seen = stand.seen.lock().unwrap();
    assert!(seen[1].head.contains("/talk/other-1"), "{}", seen[1].head);
    let log = serde_json::from_str::<Value>(&seen[1].body).unwrap()["log"].to_string();
    for said in ["Book the table", "The table at eight is free.", "Book it."] {
        assert!(log.contains(said), "{said}: {log}");
    }
}

#[cfg(unix)]
#[gpui::test]
fn a_held_pages_words_never_go_through_a_switch_into_any_file(cx: &mut TestAppContext) {
    let stand = stand(vec![
        listing("first", "First"),
        listing("other", "Other"),
        events(&[
            json!({ "use": { "id": "u1", "tool": "list_tabs", "with": {} } }),
            json!({ "done": "calls" }),
        ]),
        events(&[
            json!({ "say": "Your vault is open." }),
            json!({ "done": "stop" }),
        ]),
        events(&[json!({ "say": "It is." }), json!({ "done": "stop" })]),
    ]);
    let profile = profile("held");
    let accounts = vec![
        account(&stand, "first-key", "First Maker"),
        account(&stand, "other-key", "Other Maker"),
    ];
    let (browser, agents) = browser_with(Some(&profile), accounts, cx);
    let program = fake_program("held");
    agents.update(cx, |agents, _| {
        let found = Found {
            ready: Ready::SignedIn,
            program: Some(program.clone()),
            ..Default::default()
        };
        agents.tasks.found.insert(Cli::Claude, found);
    });
    let road = agents.read_with(cx, |agents, _| agents.loop_road("first-key", None));
    let agent = agents
        .update(cx, |agents, cx| {
            let agent = agents.start_task(road?, "What's open?", None, 1, Tier::default(), cx)?;
            let space = agents.task(&agent).unwrap().space;
            browser
                .tabs
                .borrow_mut()
                .push((900, space, SECRET, "https://vault.example/"));
            agents.unkept.mark(900);
            Some(agent)
        })
        .expect("started");
    done(&agents, &agent, cx);
    assert!(stand.seen.lock().unwrap()[3].body.contains(SECRET));

    pick(&agents, &agent, "other-key", "", cx);
    agents.update(cx, |agents, cx| agents.reply(&agent, "Still open?", cx));
    done(&agents, &agent, cx);
    let handed = stand.seen.lock().unwrap()[4].body.clone();
    assert!(!handed.contains(SECRET), "{handed}");
    assert!(handed.contains(crate::agents::turns::WITHHELD), "{handed}");
    assert!(handed.contains("Your vault is open."), "{handed}");

    pick(&agents, &agent, Cli::Claude.id(), "", cx);
    let named = crate::agents::provider::caps(Cli::Claude.id())
        .unwrap()
        .assistant;
    says_switched(&agents, &agent, named, cx);
    agents.update(cx, |agents, cx| agents.reply(&agent, "And now?", cx));
    let sent = program.with_extension("in");
    until(cx, |_| {
        std::fs::read_to_string(&sent).is_ok_and(|sent| sent.contains("And now?"))
    });
    let sent = std::fs::read_to_string(&sent).unwrap();
    assert!(!sent.contains(SECRET), "{sent}");
    for said in ["What's open?", "Your vault is open.", "It is.", "And now?"] {
        assert!(sent.contains(said), "{said}: {sent}");
    }
    cx.run_until_parked();
    let leaked = files_holding(&profile, SECRET);
    assert!(leaked.is_empty(), "{leaked:?}");
    agents.update(cx, |agents, cx| {
        agents.task_action(&agent, TaskAction::Stop, cx);
    });
    _ = std::fs::remove_dir_all(&profile);
}

#[gpui::test]
fn the_threads_chip_offers_the_users_other_ready_assistants_by_their_own_names(
    cx: &mut TestAppContext,
) {
    let stand = stand(vec![listing("q", "Q"), listing("r", "R")]);
    let accounts = vec![
        account(&stand, "q-key", "Maker Q"),
        account(&stand, "r-key", "Maker R"),
    ];
    let (_, agents) = browser_with(None, accounts, cx);
    agents.update(cx, |agents, _| {
        let ready = Found {
            ready: Ready::SignedIn,
            ..Default::default()
        };
        agents.tasks.found.insert(Cli::Claude, ready);
        let out = Found {
            ready: Ready::SignedOut,
            ..Default::default()
        };
        agents.tasks.found.insert(Cli::Codex, out);
    });
    let road = agents.read_with(cx, |agents, _| agents.loop_road("q-key", None));
    let agent = agents
        .update(cx, |agents, cx| {
            agents.start_task(road?, "Find a flight", None, 1, Tier::default(), cx)
        })
        .expect("started");
    let (picks, items) = agents
        .read_with(cx, |agents, _| agents.thread_model_menu(&agent))
        .expect("a menu");
    let titles: Vec<String> = items.iter().map(|item| item.title.to_string()).collect();
    let headings: Vec<&str> = (items.iter())
        .filter(|item| item.header)
        .map(|item| item.title.as_ref())
        .collect();
    assert_eq!(
        headings,
        [Cli::Claude.account_name(), "Maker Q", "Maker R"],
        "{titles:?}"
    );
    let checked: Vec<&str> = (items.iter())
        .filter(|item| item.checked)
        .map(|item| item.title.as_ref())
        .collect();
    assert_eq!(checked, ["Q One"], "{titles:?}");
    assert!(picks.contains(&ModelPick::Model("r-key".into(), "r-2".into())));
    assert!(picks.contains(&ModelPick::Model(Cli::Claude.id().into(), String::new())));
    assert!(
        !picks
            .iter()
            .any(|pick| matches!(pick, ModelPick::SignIn(_)))
    );
    for caps in crate::agents::provider::PROVIDERS {
        for title in &titles {
            assert!(!title.contains(caps.maker), "{title}");
        }
    }
    let codex = Cli::Codex.account_name();
    assert!(!titles.iter().any(|title| title == codex), "{titles:?}");
    let chip = agents.read_with(cx, |agents, cx| {
        agents.conversation(&agent, cx).unwrap().model
    });
    let (mark, .., switches) = chip.expect("its chip");
    assert!(mark.is_none() && switches);
}
