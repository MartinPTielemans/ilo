use super::*;
use crate::agents::ready::{Found, Ready};
use crate::agents::runner::Cli;
use crate::agents::task::Last;
use crate::model_menu::{TaskAgents, starts_on};

fn offered(agents: &Agents) -> TaskAgents {
    crate::model_menu::offered(agents)
}

fn found(cli: Cli, ready: Ready) -> (Cli, Found) {
    let found = Found {
        ready,
        program: Some(format!("/usr/local/bin/{}", cli.id()).into()),
        ..Default::default()
    };
    (cli, found)
}

fn named_as_they_sign_in(
    (first, then): (Cli, Cli),
    before: impl Fn(&mut Agents),
    cx: &mut TestAppContext,
) -> Vec<Option<SharedString>> {
    let (browser, configs) = (Made::with_agent_space(), Arc::new(Configs::default()));
    let agents = agents(&browser, &configs, None, cx);
    agents.update(cx, |agents, cx| {
        agents.set_threads(true, cx);
        before(agents);
    });
    let mut seen = Vec::new();
    for looked in [
        vec![found(first, Ready::SignedIn), found(then, Ready::SignedOut)],
        vec![found(first, Ready::SignedIn), found(then, Ready::SignedIn)],
    ] {
        *configs.looked.lock().unwrap() = looked;
        agents.update(cx, |agents, cx| agents.look_for_task_agents(cx));
        cx.run_until_parked();
        seen.push(agents.read_with(cx, |agents, _| {
            let picked = (agents.composer_last(1).model().cloned())
                .map(|(cli, model)| (SharedString::from(cli.id()), model));
            crate::model_menu::named(&offered(agents), picked.as_ref())
        }));
    }
    seen
}

fn same_in_either_order(
    rule: &str,
    before: impl Fn(&mut Agents) + Copy,
    expected: Cli,
    cx: &mut TestAppContext,
) {
    let expected = Some(SharedString::from(expected.id()));
    for order in [(Cli::Claude, Cli::Codex), (Cli::Codex, Cli::Claude)] {
        let seen = named_as_they_sign_in(order, before, cx);
        assert_eq!(
            seen,
            [expected.clone(), expected.clone()],
            "{rule}: {:?} signed in first",
            order.0
        );
    }
}

#[gpui::test]
fn settings_pick_is_the_default_whoever_signs_in_first(cx: &mut TestAppContext) {
    let settings = |agents: &mut Agents| {
        agents.remember_composer(1, Tier::default(), Some((Cli::Codex, String::new())))
    };
    same_in_either_order("Settings' pick", settings, Cli::Codex, cx);
}

#[gpui::test]
fn the_last_started_is_the_default_whoever_signs_in_first(cx: &mut TestAppContext) {
    let started = |agents: &mut Agents| {
        agents.remember_start(1, Cli::Codex, Tier::default(), Some(String::new()), None)
    };
    same_in_either_order("the last started", started, Cli::Codex, cx);
}

#[gpui::test]
fn the_lists_first_is_the_default_whoever_signs_in_first(cx: &mut TestAppContext) {
    same_in_either_order("the list's first", |_| {}, Cli::Claude, cx);
}

#[gpui::test]
fn one_signed_out_starts_nothing_and_one_at_its_limit_gives_way(cx: &mut TestAppContext) {
    let (browser, configs) = (Made::with_agent_space(), Arc::new(Configs::default()));
    let agents = agents(&browser, &configs, None, cx);
    agents.update(cx, |agents, cx| agents.set_threads(true, cx));
    *configs.looked.lock().unwrap() = vec![
        found(Cli::Claude, Ready::SignedOut),
        found(Cli::Codex, Ready::SignedIn),
    ];
    agents.update(cx, |agents, cx| agents.look_for_task_agents(cx));
    cx.run_until_parked();
    agents.read_with(cx, |agents, _| {
        let offered = offered(agents);
        assert_eq!(
            crate::model_menu::named(&offered, None).as_deref(),
            Some("claude")
        );
        assert!(
            starts_on(&offered, None).is_none(),
            "a thread on one signed out"
        );
        assert_eq!(agents.composer_last(1), Last::default());
    });
    *configs.looked.lock().unwrap() = vec![
        found(Cli::Claude, Ready::SignedIn),
        found(Cli::Codex, Ready::SignedIn),
    ];
    agents.update(cx, |agents, cx| {
        agents.look_for_task_agents(cx);
    });
    cx.run_until_parked();
    agents.update(cx, |agents, _| {
        agents
            .tasks
            .limits
            .insert(Cli::Claude, Some("at 4 PM".into()));
        let offered = offered(agents);
        let on = starts_on(&offered, None).map(|agent| agent.id.as_ref());
        assert_eq!(on, Some("codex"), "one at its limit didn't give way");
    });
}

fn both_signed_in(cx: &mut TestAppContext) -> (Rc<Made>, Arc<Configs>, Entity<Agents>) {
    let (browser, configs) = (Made::with_agent_space(), Arc::new(Configs::default()));
    let agents = agents(&browser, &configs, None, cx);
    agents.update(cx, |agents, cx| agents.set_threads(true, cx));
    *configs.looked.lock().unwrap() = vec![
        found(Cli::Claude, Ready::SignedIn),
        found(Cli::Codex, Ready::SignedIn),
    ];
    agents.update(cx, |agents, cx| agents.look_for_task_agents(cx));
    cx.run_until_parked();
    (browser, configs, agents)
}

fn named_now(agents: &Agents) -> Option<SharedString> {
    let picked = (agents.composer_last(1).model().cloned())
        .map(|(cli, model)| (SharedString::from(cli.id()), model));
    crate::model_menu::named(&offered(agents), picked.as_ref())
}

#[gpui::test]
fn a_start_on_another_never_moves_settings_pick(cx: &mut TestAppContext) {
    let (_browser, _configs, agents) = both_signed_in(cx);
    agents.update(cx, |agents, _| {
        agents.remember_start(1, Cli::Codex, Tier::default(), Some(String::new()), None);
        assert_eq!(
            named_now(agents).as_deref(),
            Some("codex"),
            "no pick: the last started"
        );
        agents.remember_composer(1, Tier::default(), Some((Cli::Claude, String::new())));
        agents.remember_start(1, Cli::Codex, Tier::default(), Some(String::new()), None);
        assert_eq!(
            named_now(agents).as_deref(),
            Some("claude"),
            "the start moved the pick"
        );
        agents.remember_composer(1, Tier::Look, Some((Cli::Claude, String::new())));
        agents.remember_start(1, Cli::Codex, Tier::Look, Some(String::new()), None);
        assert_eq!(named_now(agents).as_deref(), Some("claude"));
    });
}

#[gpui::test]
fn the_pick_and_the_last_started_are_saved_apart(cx: &mut TestAppContext) {
    let folder = std::env::temp_dir().join(format!("ilo-composer-pick-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join("Agents");
    let (browser, configs) = (Made::with_agent_space(), Arc::new(Configs::default()));
    let agents = agents(&browser, &configs, Some(path.clone()), cx);
    agents.update(cx, |agents, _| {
        agents.remember_composer(1, Tier::default(), Some((Cli::Claude, "haiku".into())));
        agents.remember_start(1, Cli::Codex, Tier::default(), Some(String::new()), None);
    });
    let saved = std::fs::read_to_string(&path).unwrap();
    let again = super::agents(&browser, &configs, Some(path.clone()), cx);
    again.update(cx, |agents, cx| agents.load(&saved, cx));
    again.read_with(cx, |agents, _| {
        let last = agents.composer_last(1);
        assert_eq!(last.pick, Some((Cli::Claude, "haiku".into())));
        assert_eq!(last.started, Some((Cli::Codex, String::new())));
    });
    let old = json!({ "tasks": { "last": { "Default": {
        "level": "look", "model": ["codex", ""], "effort": null
    } } } })
    .to_string();
    let before = super::agents(&browser, &configs, None, cx);
    before.update(cx, |agents, cx| agents.load(&old, cx));
    before.read_with(cx, |agents, _| {
        let last = agents.composer_last(1);
        assert_eq!(last.pick, None, "an old profile's model read as a pick");
        assert_eq!(last.started, Some((Cli::Codex, String::new())));
        assert_eq!(last.model(), Some(&(Cli::Codex, String::new())));
    });
    std::fs::remove_dir_all(folder).unwrap();
}
