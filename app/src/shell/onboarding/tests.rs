use std::{
    rc::Rc,
    time::{Duration, Instant},
};

use gpui::{
    Entity, Focusable, Modifiers, TestAppContext, VisualTestContext,
    accesskit::{Role, Toggled},
    point, px,
};

use super::{END_FADE, FirstRun, Onboarding, STEPS, Step, Switch};
use crate::account::{self, State, Status};
use crate::agents::runner::Cli;
use crate::agents::sign_in::{Offer, Shown};
use crate::import::ImportEvent;
use crate::settings_rows::spoken::{press, stops};
use crate::shell::{Folders, Shell, commands::Command, recorder::Recorder};
use crate::tokens::shell::onboarding::card as t;
use crate::tokens::theme_panel::PALETTE_NAMES;
use crate::transparency;

const SERVER: &str = "https://sync.example.org";

fn first_window(cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext, Rc<Recorder>) {
    let dir = std::env::temp_dir().join(format!(
        "ilo-onboarding-{}-{}",
        std::process::id(),
        cx.test_function_name().unwrap_or("test")
    ));
    _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    cx.update(|cx| transparency::kept_in(dir.to_string_lossy().into_owned(), cx));
    cx.update(|cx| super::resume::kept_in(dir.to_string_lossy().into_owned(), cx));
    let host = Rc::new(Recorder::default());
    let browser = host.clone();
    let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
    shell.update(cx, |shell, cx| {
        shell.set_spaces(
            vec![(
                1,
                "Space 1".into(),
                None,
                0,
                "".into(),
                "".into(),
                "".into(),
            )],
            cx,
        );
        shell.set_space(1, cx);
        shell.set_tabs(1, Vec::new(), vec![1], Vec::new(), Folders::default(), cx);
        shell.blurred = false;
    });
    cx.update(|window, cx| window.focus(&shell.focus_handle(cx), cx));
    cx.run_until_parked();
    let first_run = cx
        .update(|_, cx| FirstRun::open(shell.clone(), cx))
        .expect("first run's window");
    shell.update(cx, |shell, _| shell.first_run = Some(first_run));
    let cx = VisualTestContext::from_window(first_run.into(), cx).into_mut();
    cx.run_until_parked();
    (shell, cx, host)
}

fn step(shell: &Entity<Shell>, cx: &VisualTestContext) -> Option<Step> {
    shell.read_with(cx, |shell, _| {
        shell.onboarding.as_ref().map(|onboarding| onboarding.step)
    })
}

fn steps(shell: &Entity<Shell>, cx: &VisualTestContext) -> Vec<Step> {
    shell
        .read_with(cx, |shell, _| {
            shell.onboarding.as_ref().map(|o| o.steps.clone())
        })
        .unwrap_or_default()
}

fn card<R>(
    shell: &Entity<Shell>,
    cx: &VisualTestContext,
    read: impl FnOnce(&Onboarding) -> R,
) -> R {
    shell.read_with(cx, |shell, _| {
        read(shell.onboarding.as_ref().expect("the card shows"))
    })
}

fn begun(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    shell.update(cx, |shell, cx| {
        shell.set_welcome(cx);
        shell.start_onboarding(None, cx);
    });
    cx.run_until_parked();
}

fn started(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    begun(shell, cx);
    shell.update(cx, |shell, cx| {
        shell.onboarding.as_mut().unwrap().end_entry();
        cx.notify();
    });
    settle(shell, cx);
}

fn later(shell: &Entity<Shell>, cx: &mut VisualTestContext, seconds: f32) {
    shell.update(cx, |shell, cx| {
        let onboarding = shell.onboarding.as_mut().expect("the card shows");
        let back = |at: Instant| at - Duration::from_secs_f32(seconds);
        onboarding.since = back(onboarding.since);
        onboarding.progress.2 = back(onboarding.progress.2);
        onboarding.entry = onboarding.entry.map(back);
        onboarding.ending = onboarding.ending.map(back);
        cx.notify();
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
}

fn settle(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    later(shell, cx, t::PROGRESS_MOTION.max(t::STEP_FADE));
}

fn asks_for_frames(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> bool {
    cx.run_until_parked();
    cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
    shell.read_with(cx, |shell, _| {
        shell.onboarding.as_ref().is_some_and(|o| o.drawing)
    })
}

fn placed(name: &str, cx: &mut VisualTestContext) -> Option<gpui::Bounds<gpui::Pixels>> {
    cx.run_until_parked();
    let first_run = cx
        .update(|window, _| window.root::<FirstRun>().flatten())
        .expect("first run's window");
    let shell = first_run.read_with(cx, |first_run, _| first_run.shell());
    shell.read_with(cx, |shell, _| {
        let onboarding = shell.onboarding.as_ref()?;
        onboarding.places.borrow().get(name).copied()
    })
}

fn click(name: &str, cx: &mut VisualTestContext) {
    let at = placed(name, cx).unwrap_or_else(|| panic!("{name} is drawn"));
    cx.simulate_click(at.center(), Modifiers::none());
}

fn on_to(shell: &Entity<Shell>, cx: &mut VisualTestContext, to: Step) {
    for _ in 0..16 {
        let Some(at) = step(shell, cx).filter(|&step| step != to) else {
            break;
        };
        match at {
            Step::Account => click("not-now", cx),
            Step::Assistant => click("just-the-browser", cx),
            Step::Import if placed("skip", cx).is_some() => click("skip", cx),
            _ => cx.simulate_keystrokes("enter"),
        }
        settle(shell, cx);
    }
    assert_eq!(step(shell, cx), Some(to));
}

fn synced(cx: &mut VisualTestContext, status: Status) {
    let state = State {
        status,
        server: SERVER.into(),
        default_server: true,
        ..State::default()
    };
    cx.update(|_, cx| cx.set_global(account::Synced(state)));
    cx.run_until_parked();
}

fn synced_with(cx: &mut VisualTestContext, status: Status, problem: Option<account::Problem>) {
    let state = State {
        status,
        problem,
        server: SERVER.into(),
        default_server: true,
        ..State::default()
    };
    cx.update(|_, cx| cx.set_global(account::Synced(state)));
    cx.run_until_parked();
}

fn welcome(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> super::Welcome {
    cx.run_until_parked();
    shell.read_with(cx, |shell, cx| shell.welcome_shows(cx))
}

fn syncing_held(cx: &mut VisualTestContext) {
    cx.executor()
        .advance_clock(Duration::from_secs_f32(t::SYNCING_HOLD));
    cx.run_until_parked();
}

fn account_calls(host: &Recorder) -> Vec<String> {
    host.account.calls.take()
}

fn keyed(cx: &mut VisualTestContext) -> Option<(Role, String)> {
    let tree = cx.a11y_tree().expect("GPUI built a tree");
    let (_, node) = tree.nodes.iter().find(|(id, _)| *id == tree.focus)?;
    Some((node.role(), node.label().unwrap_or_default().to_string()))
}

#[gpui::test]
fn a_normal_window_has_no_card(cx: &mut TestAppContext) {
    let (shell, cx, _) = first_window(cx);
    assert_eq!(step(&shell, cx), None);
}

#[gpui::test]
fn the_steps_are_those_with_something_to_ask(cx: &mut TestAppContext) {
    let (shell, cx, host) = first_window(cx);
    started(&shell, cx);
    assert_eq!(
        steps(&shell, cx),
        [Step::Import, Step::Space, Step::Done],
        "a browser to import from, and nothing else to ask"
    );
    shell.update(cx, |shell, _| shell.onboarding = None);

    host.sync_server.set(true);
    host.threads.set(Some(false));
    synced(cx, Status::SignedOut);
    started(&shell, cx);
    assert_eq!(
        steps(&shell, cx),
        [
            Step::Account,
            Step::Assistant,
            Step::Import,
            Step::Space,
            Step::Done
        ]
    );
    let order = |step| STEPS.iter().position(|&each| each == step);
    let shown = steps(&shell, cx);
    assert!(
        shown.windows(2).all(|two| order(two[0]) < order(two[1])),
        "in the design's order"
    );
    shell.update(cx, |shell, _| shell.onboarding = None);

    synced(cx, Status::On);
    host.no_browsers.set(true);
    shell.update(cx, |shell, _| shell.importing = None);
    started(&shell, cx);
    let shown = steps(&shell, cx);
    assert!(!shown.contains(&Step::Account), "signed in already");
    assert!(!shown.contains(&Step::Import), "no browser found");
    assert!(!shown.contains(&Step::OtherApps), "no agent program found");
    assert_eq!(shown.last(), Some(&Step::Done));
}

fn moved(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    shell.update(cx, |shell, cx| {
        shell.start_first_run(super::Flow::Moved, None, cx)
    });
    cx.run_until_parked();
    shell.update(cx, |shell, cx| {
        shell.onboarding.as_mut().unwrap().end_entry();
        cx.notify();
    });
    settle(shell, cx);
}

#[gpui::test]
fn a_moved_profile_is_asked_only_whats_new_to_it(cx: &mut TestAppContext) {
    use crate::agents::Client;
    let under_ilo =
        |client: Client| format!(r#"{{ "client": "{}", "token": "before" }}"#, client.id());
    let under_ours = |client: Client| {
        format!(
            r#"{{ "client": "{}", "token": "now", "name": "{}" }}"#,
            client.id(),
            crate::product::PRODUCT
        )
    };
    for (saved, threads, shown) in [
        (vec![], true, vec![Step::Moved, Step::Assistant]),
        (
            vec![under_ilo(Client::Codex)],
            true,
            vec![Step::Moved, Step::Assistant, Step::Reconnect],
        ),
        (
            vec![under_ilo(Client::Command)],
            true,
            vec![Step::Moved, Step::Assistant, Step::Reconnect],
        ),
        (
            vec![under_ours(Client::ClaudeCode), under_ours(Client::Command)],
            true,
            vec![Step::Moved, Step::Assistant],
        ),
        (vec![], false, vec![Step::Moved]),
        (
            vec![under_ilo(Client::ClaudeCode)],
            false,
            vec![Step::Moved, Step::Reconnect],
        ),
    ] {
        let (shell, cx, host) = first_window(cx);
        host.sync_server.set(true);
        synced(cx, Status::SignedOut);
        host.threads.set(threads.then_some(false));
        host.default_browser.set(false);
        let (agents, _) = cx.update(|_, cx| {
            crate::agents::tests::stand_in_with(Vec::new(), vec![Client::ClaudeCode], cx)
        });
        let file = format!(r#"{{ "agents": [{}] }}"#, saved.join(", "));
        agents.update(cx, |agents, cx| agents.load(&file, cx));
        moved(&shell, cx);
        assert_eq!(
            steps(&shell, cx),
            shown,
            "saved {saved:?}, threads {threads}"
        );
        assert_eq!(
            step(&shell, cx),
            Some(Step::Moved),
            "it starts at the move's Welcome"
        );
    }
}

#[gpui::test]
fn a_launch_plays_the_move_once_on_a_profile_ilo_last_opened(cx: &mut TestAppContext) {
    use super::{Flow, first_run_due as due};
    let dir = kept_dir(cx);
    let (shell, cx, _host) = first_window(cx);
    let at = dir.to_string_lossy().into_owned();
    assert_eq!(
        due(&at, true),
        Some(Flow::Moved),
        "Spaces ilo kept, no mark"
    );
    moved(&shell, cx);
    assert_eq!(
        due(&at, true),
        Some(Flow::Moved),
        "left under way, it resumes"
    );
    on_to(&shell, cx, Step::Moved);
    cx.simulate_keystrokes("enter");
    later(&shell, cx, END_FADE);
    assert_eq!(step(&shell, cx), None);
    assert_eq!(due(&at, true), None, "once ended, never again");
    assert_eq!(
        due(&at, false),
        Some(Flow::New),
        "no Spaces at all is a new profile's"
    );

    let new = dir.join("new");
    std::fs::create_dir_all(&new).unwrap();
    let new = new.to_string_lossy().into_owned();
    assert_eq!(due(&new, false), Some(Flow::New));
    assert_eq!(
        due(&new, true),
        None,
        "a new profile is never taken for ilo's"
    );
    std::fs::write(std::path::Path::new(&new).join("first-run-step"), "4").unwrap();
    assert_eq!(
        due(&new, true),
        Some(Flow::New),
        "left under way, its own resumes"
    );
}

#[gpui::test]
fn the_move_lands_on_the_users_own_tabs_and_connects_only_on_a_press(cx: &mut TestAppContext) {
    use crate::agents::Client;
    let (shell, cx, host) = first_window(cx);
    let (agents, heard, _) = cx
        .update(|_, cx| crate::agents::tests::stand_in_failing(vec![Client::ClaudeCode], None, cx));
    let file = format!(
        r#"{{ "agents": [{{ "client": "{}", "token": "before" }}, {{ "client": "{}", "token": "before" }}] }}"#,
        Client::Codex.id(),
        Client::Command.id()
    );
    agents.update(cx, |agents, cx| agents.load(&file, cx));
    moved(&shell, cx);
    assert_eq!(steps(&shell, cx), [Step::Moved, Step::Reconnect]);
    cx.simulate_keystrokes("enter");
    settle(&shell, cx);
    assert_eq!(step(&shell, cx), Some(Step::Reconnect));
    assert_eq!(
        heard(),
        (vec![], vec![]),
        "the step connected something itself"
    );
    click(Client::Codex.id(), cx);
    settle(&shell, cx);
    assert_eq!(
        heard().0,
        [Client::Codex],
        "Connect Again connects its app alone"
    );
    agents.read_with(cx, |agents, _| {
        assert_eq!(
            super::reconnect::progress(agents, Client::Codex),
            super::other_apps::Progress::Done
        );
        assert!(
            agents.is_stale(Client::Command),
            "the command waits for its own press"
        );
    });
    host.take();
    cx.simulate_keystrokes("enter");
    assert!(
        card(&shell, cx, |o| o.ending.is_some()),
        "Start Browsing ends it"
    );
    later(&shell, cx, END_FADE);
    assert_eq!(step(&shell, cx), None);
    assert!(host.take().contains(&"first run ended".to_string()));
    assert!(
        host.command_bars.borrow().is_empty(),
        "no bar over the user's tabs"
    );
    assert!(
        !shell.read_with(cx, |shell, _| shell.in_hint),
        "no hint either"
    );
    assert!(
        !shell.read_with(cx, |shell, _| shell.welcome),
        "nor the empty card's welcome"
    );
}

#[test]
fn each_step_is_named_by_its_number() {
    let numbers: Vec<&str> = STEPS.iter().map(|step| step.number()).collect();
    assert_eq!(numbers, ["1", "2", "3", "3b", "4", "5", "6"]);
}

#[gpui::test]
fn the_entry_plays_and_a_key_or_click_ends_it_alone(cx: &mut TestAppContext) {
    let (shell, cx, host) = first_window(cx);
    let entering =
        |shell: &Entity<Shell>, cx: &VisualTestContext| card(shell, cx, |o| o.entry.is_some());
    host.sync_server.set(true);
    synced(cx, Status::SignedOut);
    begun(&shell, cx);
    assert!(entering(&shell, cx));
    assert!(asks_for_frames(&shell, cx), "it moves");
    cx.simulate_keystrokes("enter");
    assert!(!entering(&shell, cx), "a key ends it");
    assert_eq!(step(&shell, cx), Some(Step::Account), "and only ends it");
    assert!(account_calls(&host).is_empty(), "↩ didn't sign in");
    shell.update(cx, |shell, _| shell.onboarding = None);

    begun(&shell, cx);
    cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.simulate_click(
        point(px(t::WIDTH / 2.), px(t::HEIGHT / 2.)),
        Modifiers::none(),
    );
    assert!(!entering(&shell, cx), "a click ends it");
    assert!(account_calls(&host).is_empty(), "and presses nothing");
    shell.update(cx, |shell, _| shell.onboarding = None);

    begun(&shell, cx);
    later(&shell, cx, Onboarding::entry_length(false));
    assert!(!entering(&shell, cx), "played, it ends by itself");
    settle(&shell, cx);
    assert!(!asks_for_frames(&shell, cx), "and the card stands still");
}

#[gpui::test]
fn reduce_motion_makes_the_entry_a_fade(cx: &mut TestAppContext) {
    let (shell, cx, _) = first_window(cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    begun(&shell, cx);
    later(&shell, cx, t::STILL_FADE);
    assert!(
        card(&shell, cx, |o| o.entry.is_none()),
        "faded in, it's over"
    );
    assert!(card(&shell, cx, |o| o.settled));
    assert!(
        !asks_for_frames(&shell, cx),
        "a still card draws no more frames"
    );
    cx.simulate_keystrokes("enter");
    later(&shell, cx, t::STILL_FADE);
    assert!(
        !asks_for_frames(&shell, cx),
        "the next step faded in, and its progress jumped"
    );
}

#[gpui::test]
fn the_progress_counts_only_the_steps_shown(cx: &mut TestAppContext) {
    let (shell, cx, _) = first_window(cx);
    started(&shell, cx);
    let fraction =
        |step, shell: &Entity<Shell>, cx: &VisualTestContext| card(shell, cx, |o| o.fraction(step));
    assert_eq!(steps(&shell, cx), [Step::Import, Step::Space, Step::Done]);
    assert_eq!(fraction(Step::Import, &shell, cx), 0.);
    assert_eq!(fraction(Step::Space, &shell, cx), 0.5);
    assert_eq!(fraction(Step::Done, &shell, cx), 1.);
    shell.update(cx, |shell, cx| {
        shell.import_event(&ImportEvent::Started, cx)
    });
    assert_eq!(
        steps(&shell, cx),
        [Step::Import, Step::Favorites, Step::Space, Step::Done],
        "an import begun brings the favorites after it"
    );
    assert_eq!(
        fraction(Step::Favorites, &shell, cx),
        fraction(Step::Import, &shell, cx),
        "in the import's place"
    );
    assert_eq!(
        fraction(Step::Space, &shell, cx),
        0.5,
        "counting no more steps"
    );

    shell.update(cx, |shell, cx| shell.onboarding_next(cx));
    assert!(
        asks_for_frames(&shell, cx),
        "the step changed: it fades and the knot moves"
    );
    settle(&shell, cx);
    assert!(!asks_for_frames(&shell, cx));
    let now = shell.read_with(cx, |shell, cx| {
        let still = crate::motion::still(cx);
        shell.onboarding.as_ref().unwrap().progress_now(still)
    });
    assert_eq!(
        steps(&shell, cx),
        [Step::Import, Step::Space, Step::Done],
        "an import that offers no favorites leaves their step out as the import is left"
    );
    assert_eq!(now, fraction(Step::Space, &shell, cx));
}

#[gpui::test]
fn escape_never_passes_or_backs_a_step(cx: &mut TestAppContext) {
    let (shell, cx, host) = first_window(cx);
    host.daily_count.set(Some(false));
    started(&shell, cx);
    for at in [Step::Space, Step::Done] {
        on_to(&shell, cx, at);
        host.take();
        cx.simulate_keystrokes("escape");
        settle(&shell, cx);
        assert_eq!(step(&shell, cx), Some(at), "Esc at {at:?}");
        assert!(card(&shell, cx, |o| o.ending.is_none()));
        assert!(host.take().is_empty(), "Esc set nothing at {at:?}");
    }
}

#[gpui::test]
fn the_card_has_no_close(cx: &mut TestAppContext) {
    let (shell, cx, host) = first_window(cx);
    started(&shell, cx);
    on_to(&shell, cx, Step::Space);
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    host.take();
    assert!(!cx.simulate_close(), "the window stays");
    cx.simulate_keystrokes("secondary-w shift-secondary-w");
    for command in [Command::CloseTab, Command::CloseWindow, Command::Back] {
        shell.update(cx, |shell, cx| shell.run(command, "ui", cx));
        cx.run_until_parked();
    }
    assert_eq!(step(&shell, cx), Some(Step::Space));
    assert!(card(&shell, cx, |o| o.ending.is_none()));
    let calls = host.take();
    assert!(
        !calls
            .iter()
            .any(|asked| asked.starts_with("close") || asked.starts_with("back")),
        "{calls:?}"
    );
}

#[gpui::test]
fn back_goes_to_the_step_before_and_keeps_picks(cx: &mut TestAppContext) {
    let (shell, cx, _) = first_window(cx);
    started(&shell, cx);
    assert!(placed("back", cx).is_none(), "the first step has no Back");
    on_to(&shell, cx, Step::Space);
    cx.simulate_keystrokes("right right");
    type_name("Lisbon", &shell, cx);
    assert_eq!(space_shown(&shell, cx), (Some(3), "Lisbon".into()));
    cx.simulate_keystrokes("enter");
    settle(&shell, cx);
    assert_eq!(step(&shell, cx), Some(Step::Done));
    cx.simulate_keystrokes("secondary-[");
    settle(&shell, cx);
    assert_eq!(step(&shell, cx), Some(Step::Space), "⌘[ went back");
    assert_eq!(
        space_shown(&shell, cx),
        (Some(3), "Lisbon".into()),
        "the palette and the name stay"
    );
    click("back", cx);
    settle(&shell, cx);
    assert_eq!(step(&shell, cx), Some(Step::Import), "Back went back");
}

fn space_shown(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> (Option<usize>, String) {
    shell.read_with(cx, |shell, cx| {
        let editor = (shell.onboarding.as_ref())
            .and_then(|onboarding| onboarding.space.as_ref())
            .expect("the Space step's editor");
        (
            editor.picker.read(cx).palette_shown(),
            editor.name.read(cx).text().to_string(),
        )
    })
}

fn type_name(name: &str, shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    use gpui::EntityInputHandler as _;
    let field = shell.read_with(cx, |shell, _| {
        let editor = (shell.onboarding.as_ref()).and_then(|onboarding| onboarding.space.as_ref());
        editor.expect("the Space step's editor").name.clone()
    });
    cx.update(|window, cx| {
        field.update(cx, |field, cx| {
            let all = field.text().encode_utf16().count();
            field.replace_text_in_range(Some(0..all), name, window, cx)
        })
    });
    cx.run_until_parked();
}

#[gpui::test]
fn the_space_step_is_the_theme_panels_parts_for_the_first_space(cx: &mut TestAppContext) {
    let (shell, cx, host) = first_window(cx);
    started(&shell, cx);
    on_to(&shell, cx, Step::Space);
    host.take();
    cx.run_until_parked();
    assert!(
        shell.read_with(cx, |shell, _| shell.theme_preview.is_some()),
        "the mock's look shows on the window"
    );
    assert_eq!(
        space_shown(&shell, cx),
        (Some(t::SPACE_START[0] as usize), "Home".into()),
        "the mock's palette, and Home"
    );
    assert!(
        settings_set(host.take()).is_empty(),
        "shown on the window, kept by nothing yet"
    );
    cx.simulate_keystrokes("right");
    assert_eq!(space_shown(&shell, cx).0, Some(2));
    let calls = host.take();
    assert!(
        calls.iter().any(|call| call.starts_with("space color 1 ")),
        "the pick is kept as it's made: {calls:?}"
    );
    cx.simulate_keystrokes("left left left");
    assert_eq!(space_shown(&shell, cx).0, Some(0), "← stops at None");
    let calls = host.take();
    assert!(
        calls.iter().any(|call| call.starts_with("space color 1 ")),
        "← to none took the colours away, as the panel's first palette does: {calls:?}"
    );
    cx.simulate_keystrokes("right");
    host.take_edits();
    cx.simulate_keystrokes("enter");
    settle(&shell, cx);
    let edits = host.take_edits();
    assert!(
        edits.contains(&"rename space 1 Home".to_string()),
        "{edits:?}"
    );
    assert_eq!(step(&shell, cx), Some(Step::Done));
}

#[gpui::test]
fn leaving_the_space_step_untouched_keeps_no_look(cx: &mut TestAppContext) {
    for how in ["back", "next"] {
        let (shell, cx, host) = first_window(cx);
        started(&shell, cx);
        on_to(&shell, cx, Step::Space);
        host.take();
        match how {
            "back" => click("back", cx),
            _ => cx.simulate_keystrokes("enter"),
        }
        settle(&shell, cx);
        let to = if how == "back" {
            Step::Import
        } else {
            Step::Done
        };
        assert_eq!(step(&shell, cx), Some(to), "{how}");
        assert_eq!(settings_set(host.take()), Vec::<String>::new(), "{how}");
        assert!(
            shell.read_with(cx, |shell, _| shell.theme_preview.is_none()
                && shell.glass_preview.is_none()),
            "{how}: the window shows the Space's own look again"
        );
    }
}

#[gpui::test]
fn the_space_steps_name_is_home_when_empty_and_cut_to_the_fields_most(cx: &mut TestAppContext) {
    let (shell, cx, host) = first_window(cx);
    started(&shell, cx);
    on_to(&shell, cx, Step::Space);
    type_name("   ", &shell, cx);
    host.take_edits();
    cx.simulate_keystrokes("enter");
    settle(&shell, cx);
    assert!(
        host.take_edits()
            .contains(&"rename space 1 Home".to_string())
    );
    cx.simulate_keystrokes("secondary-[");
    settle(&shell, cx);
    let long = "Lisbon trip, the long one";
    type_name(long, &shell, cx);
    cx.simulate_keystrokes("enter");
    settle(&shell, cx);
    let most: String = long.chars().take(t::SPACE_NAME as usize).collect();
    assert!(
        host.take_edits()
            .contains(&format!("rename space 1 {most}")),
        "cut to {most:?}"
    );
}

fn piece(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> crate::shell::sidebar_piece::Drawn {
    crate::shell::sidebar_piece::DRAWN.set(None);
    settle(shell, cx);
    (crate::shell::sidebar_piece::DRAWN.with_borrow(|drawn| drawn.clone()))
        .expect("the piece is drawn")
}

fn on_editor(x: f32, y: f32, cx: &mut VisualTestContext) -> gpui::Point<gpui::Pixels> {
    let editor = placed("editor", cx).expect("the editor is drawn");
    editor.origin + point(px(x), px(y))
}

#[gpui::test]
fn the_space_steps_sidebar_piece_follows_each_control(cx: &mut TestAppContext) {
    use crate::theme_picker::Bar;
    use crate::tokens::theme_panel::{SEGMENT_HEIGHT, SEGMENT_WIDTH};
    use gpui::MouseButton;
    let (shell, cx, _host) = first_window(cx);
    started(&shell, cx);
    on_to(&shell, cx, Step::Space);
    shell.update(cx, |shell, _| shell.blurred = true);
    let form = super::space::FORM;
    let (editor, plane) = (placed("editor", cx).unwrap(), placed("plane", cx).unwrap());
    let shown_row = placed("piece-shown", cx).expect("a Today tab is the one shown");
    let drawn_at = placed("piece", cx).expect("the piece is drawn");
    assert!(
        drawn_at.left() >= editor.right(),
        "{drawn_at:?} is right of {editor:?}"
    );
    assert_eq!(drawn_at, plane, "the piece fills the plane");
    let heading = placed("heading", cx).expect("the heading is drawn");
    assert_eq!(
        heading.top(),
        plane.top() - px(t::PLANE[1]),
        "the plane leaves the heading at the card's top"
    );
    assert!(
        plane.contains(&shown_row.center()),
        "its shown row is in it"
    );
    let mut before = piece(&shell, cx);
    assert_eq!(before.name, "Home");
    type_name("Lisbon", &shell, cx);
    let drawn = piece(&shell, cx);
    assert_eq!(drawn.name, "Lisbon", "the name as it's typed");
    before = drawn;

    cx.simulate_keystrokes("right");
    let drawn = piece(&shell, cx);
    assert_ne!(drawn.space_tint, before.space_tint, "a palette: its tint");
    assert_ne!(drawn.selected, before.selected, "a palette: its shown row");
    before = drawn;

    let theme = shell.read_with(cx, |shell, cx| {
        let editor = shell
            .onboarding
            .as_ref()
            .and_then(|o| o.space.as_ref())
            .unwrap();
        editor
            .picker
            .read(cx)
            .editing()
            .and_then(|(_, theme)| theme)
    });
    let (hx, hy) = form.handle(&theme.expect("a palette's theme"), 0);
    let (pad_x, pad_y) = form.pad();
    let to = (pad_x + form.inner() * 0.15, pad_y + form.pad_height * 0.8);
    let (from, to) = (on_editor(hx, hy, cx), on_editor(to.0, to.1, cx));
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    let drawn = piece(&shell, cx);
    assert_ne!(
        drawn.space_tint, before.space_tint,
        "the pad, as it's dragged"
    );
    assert_ne!(drawn.selected, before.selected, "the pad: its shown row");
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    before = piece(&shell, cx);

    for (bar, value) in [
        (Bar::Intensity, 0.1),
        (Bar::Transparency, 0.95),
        (Bar::Grain, 0.9),
    ] {
        let at = on_editor(form.thumb_x(value), form.track_y(bar), cx);
        cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
        let drawn = piece(&shell, cx);
        cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
        let changed = match bar {
            Bar::Intensity => drawn.space_tint != before.space_tint,
            Bar::Transparency => drawn.ground != before.ground,
            Bar::Grain => drawn.grain != before.grain,
        };
        assert!(changed, "{}: {before:?} to {drawn:?}", bar.name());
        before = piece(&shell, cx);
    }

    let mut grounds = Vec::new();
    for index in [1, 2, 0] {
        let (left, top) = form.segment(index);
        let at = on_editor(left + SEGMENT_WIDTH / 2., top + SEGMENT_HEIGHT / 2., cx);
        cx.simulate_click(at, Modifiers::none());
        grounds.push(piece(&shell, cx).ground);
    }
    let [light, dark, auto] = grounds[..] else {
        unreachable!()
    };
    assert_ne!(light, dark, "Light and Dark: the glass's tint");
    let system = shell.read_with(cx, |shell, _| shell.system_tone);
    let expected = match system {
        crate::palette::Tone::Light => light,
        crate::palette::Tone::Dark => dark,
    };
    assert_eq!(auto, expected, "Auto: the system's, {system:?}");
}

#[gpui::test]
fn return_ending_a_composition_in_the_spaces_name_passes_no_step(cx: &mut TestAppContext) {
    use gpui::EntityInputHandler as _;
    let (shell, cx, host) = first_window(cx);
    started(&shell, cx);
    on_to(&shell, cx, Step::Space);
    let field = shell.read_with(cx, |shell, _| {
        let editor = (shell.onboarding.as_ref()).and_then(|onboarding| onboarding.space.as_ref());
        editor.expect("the Space step's editor").name.clone()
    });
    cx.update(|window, cx| {
        window.focus(&field.focus_handle(cx), cx);
        field.update(cx, |field, cx| {
            field.replace_and_mark_text_in_range(None, "いえ", None, window, cx)
        })
    });
    cx.run_until_parked();
    host.take_edits();
    cx.simulate_keystrokes("enter");
    settle(&shell, cx);
    assert_eq!(
        step(&shell, cx),
        Some(Step::Space),
        "↩ was the composition's"
    );
    assert!(
        !host
            .take_edits()
            .iter()
            .any(|call| call.starts_with("rename space")),
        "the name waits for Next"
    );
}

#[gpui::test]
fn the_welcome_signs_in_or_goes_on_without(cx: &mut TestAppContext) {
    let (shell, cx, host) = first_window(cx);
    host.sync_server.set(true);
    synced(cx, Status::SignedOut);
    started(&shell, cx);
    assert_eq!(step(&shell, cx), Some(Step::Account), "it comes first");
    click("not-now", cx);
    assert_eq!(step(&shell, cx), Some(Step::Import));
    assert!(account_calls(&host).is_empty(), "Not Now didn't sign in");
    shell.update(cx, |shell, _| shell.onboarding = None);

    started(&shell, cx);
    cx.simulate_keystrokes("enter");
    assert_eq!(account_calls(&host), ["sign in"]);
    assert_eq!(
        step(&shell, cx),
        Some(Step::Account),
        "it waits for the sign-in"
    );
    synced(cx, Status::SigningIn);
    cx.simulate_keystrokes("enter");
    assert!(account_calls(&host).is_empty(), "↩ doesn't sign in twice");
    synced(cx, Status::On);
    assert_eq!(
        step(&shell, cx),
        Some(Step::Import),
        "signed in, it went on"
    );
}

#[gpui::test]
fn a_returning_account_leaves_out_the_new_profiles_steps(cx: &mut TestAppContext) {
    let (shell, cx, host) = first_window(cx);
    host.sync_server.set(true);
    synced(cx, Status::SignedOut);
    started(&shell, cx);
    cx.simulate_keystrokes("enter");
    synced(cx, Status::Pairing);
    assert_eq!(step(&shell, cx), Some(Step::Account));
    synced(cx, Status::On);
    assert_eq!(welcome(&shell, cx), super::Welcome::Syncing);
    assert_eq!(step(&shell, cx), Some(Step::Account), "it says so first");
    syncing_held(cx);
    assert_eq!(
        step(&shell, cx),
        Some(Step::Done),
        "past the import and the Space"
    );
}

#[gpui::test]
fn signed_in_by_then_the_welcome_is_left_out(cx: &mut TestAppContext) {
    let (shell, cx, host) = first_window(cx);
    host.sync_server.set(true);
    synced(cx, Status::SignedOut);
    started(&shell, cx);
    click("not-now", cx);
    settle(&shell, cx);
    assert!(
        placed("back", cx).is_some(),
        "the Welcome is before the import"
    );
    synced(cx, Status::On);
    cx.simulate_keystrokes("secondary-[");
    settle(&shell, cx);
    assert_eq!(
        step(&shell, cx),
        Some(Step::Import),
        "nothing before it now"
    );
    assert!(!steps(&shell, cx).contains(&Step::Account));
    assert!(placed("back", cx).is_none());
}

#[gpui::test]
fn just_the_browser_turns_threads_off_alone(cx: &mut TestAppContext) {
    let (shell, cx, host) = first_window(cx);
    host.reads_shell(shell.downgrade());
    host.threads.set(Some(true));
    started(&shell, cx);
    assert_eq!(step(&shell, cx), Some(Step::Assistant));
    assert!(placed("main", cx).is_none(), "no main button");
    host.take();
    cx.simulate_keystrokes("enter");
    assert_eq!(step(&shell, cx), Some(Step::Assistant), "↩ does nothing");
    assert!(host.take().is_empty());
    click("just-the-browser", cx);
    cx.run_until_parked();
    assert_eq!(host.take(), ["threads false"], "and nothing else");
    assert_eq!(step(&shell, cx), Some(Step::Import));

    shell.update(cx, |shell, _| shell.onboarding = None);
    host.threads.set(Some(true));
    started(&shell, cx);
    let signed_in = Shown {
        line: String::new(),
        offer: Offer::SignedIn,
    };
    shell.update(cx, |shell, cx| {
        shell.onboarding_show_assistants(vec![(Cli::Claude, signed_in)], cx)
    });
    settle(&shell, cx);
    assert!(placed("just-the-browser", cx).is_none());
    assert!(placed("main", cx).is_some(), "Next");
    host.take();
    cx.simulate_keystrokes("enter");
    assert_eq!(step(&shell, cx), Some(Step::Import));
    assert!(host.take().is_empty(), "Next sets nothing");
}

#[gpui::test]
fn a_step_without_its_picture_draws_no_plane(cx: &mut TestAppContext) {
    for light in [false, true] {
        let (shell, cx, host) = first_window(cx);
        host.threads.set(Some(true));
        started(&shell, cx);
        shell.update(cx, |shell, cx| {
            shell.onboarding.as_mut().unwrap().light = Some(light);
            cx.notify();
        });
        for to in [Step::Assistant] {
            on_to(&shell, cx, to);
            assert!(!to.split(), "{to:?}'s picture isn't in");
            assert_eq!(placed("plane", cx), None, "{to:?}, light {light}: no plane");
            let column = placed("column", cx).expect("the column is drawn");
            assert!(
                (f32::from(column.center().x) - t::WIDTH / 2.).abs() < 0.5,
                "{to:?}, light {light}: the column is centred, at {column:?}"
            );
        }
    }
}

fn strength(ink: gpui::Rgba, inks: super::card::Inks) -> f32 {
    let sheet = inks.fill(false);
    let over = |ink: gpui::Rgba| {
        [ink.r, ink.g, ink.b]
            .into_iter()
            .zip([sheet.r, sheet.g, sheet.b])
            .map(|(ink_, sheet)| (ink_ * ink.a + sheet * (1. - ink.a) - sheet).abs())
            .fold(0., f32::max)
    };
    over(ink) / over(inks.text(1.))
}

#[gpui::test]
fn no_text_on_the_card_reads_under_text_3(_: &mut TestAppContext) {
    for light in [false, true] {
        let inks = super::card::Inks::of(light);
        let look = super::switch_look(inks);
        for (what, ink) in [
            ("a row's name", look.ink),
            ("a row's second line", look.detail),
            ("the card's second ink", inks.text_2()),
            ("the card's third ink", inks.text(t::TEXT_3)),
        ] {
            assert!(
                strength(ink, inks) >= t::TEXT_3 - 0.01,
                "{what}, light {light}: reads at {}",
                strength(ink, inks)
            );
        }
        assert_eq!(
            look.detail,
            inks.text_2(),
            "light {light}: text-2, one of the three"
        );
    }
}

#[gpui::test]
fn the_main_button_goes_toward_its_label_under_the_pointer(_: &mut TestAppContext) {
    use crate::tokens::palette::{INK_HOVER_MIX, INK_PRESSED_MIX};
    for light in [false, true] {
        let inks = super::card::Inks::of(light);
        let [rest, hovered, pressed] = super::card::main_fills(inks);
        let label = inks.on_main();
        assert_eq!(
            rest,
            inks.text(1.),
            "light {light}: at rest, the text's ink"
        );
        for (what, fill, mix) in [
            ("hovered", hovered, INK_HOVER_MIX),
            ("pressed", pressed, INK_PRESSED_MIX),
        ] {
            assert_eq!(fill.a, 1., "light {light}: {what} is opaque");
            for (fill, rest, label) in [
                (fill.r, rest.r, label.r),
                (fill.g, rest.g, label.g),
                (fill.b, rest.b, label.b),
            ] {
                assert!(
                    (fill - (rest + (label - rest) * mix)).abs() < 1e-4,
                    "light {light}: {what} is {mix} of the way to its label"
                );
            }
        }
    }
}

#[gpui::test]
fn the_accounts_dot_is_the_cards_ink(_: &mut TestAppContext) {
    for light in [false, true] {
        let inks = super::card::Inks::of(light);
        let look = super::switch_look(inks);
        assert_eq!(
            look.primary, look.ink,
            "light {light}: the dot is the look's ink"
        );
        assert_eq!(look.ink, inks.text(1.), "light {light}: the text's own");
    }
}

#[gpui::test]
fn first_run_leaves_the_put_away_time_to_settings(cx: &mut TestAppContext) {
    let (shell, cx, host) = first_window(cx);
    host.threads.set(Some(true));
    host.daily_count.set(Some(false));
    host.crash_reports.set(Some(false));
    started(&shell, cx);
    let mut calls = Vec::new();
    for _ in 0..16 {
        let Some(at) = step(&shell, cx) else { break };
        if card(&shell, cx, |o| o.ending.is_some()) {
            break;
        }
        match at {
            Step::Account => click("not-now", cx),
            Step::Assistant => click("just-the-browser", cx),
            Step::Import if placed("skip", cx).is_some() => click("skip", cx),
            _ => cx.simulate_keystrokes("right enter"),
        }
        settle(&shell, cx);
        calls.extend(host.take());
    }
    cx.run_until_parked();
    calls.extend(host.take());
    assert_eq!(step(&shell, cx), None, "the card ended");
    assert!(
        !calls.iter().any(|call| call.starts_with("archive after ")),
        "first run set the put-away time: {calls:?}"
    );
}

#[gpui::test]
fn help_improve_is_set_as_the_last_step_is_left(cx: &mut TestAppContext) {
    for (turns, set) in [
        (1, vec!["daily count true", "crash reports true"]),
        (2, vec![]),
        (0, vec![]),
    ] {
        let (shell, cx, host) = first_window(cx);
        host.daily_count.set(Some(false));
        host.crash_reports.set(Some(false));
        started(&shell, cx);
        on_to(&shell, cx, Step::Done);
        let offered = shell.update(cx, |shell, cx| shell.switches(Step::Done, cx));
        assert_eq!(offered, [(Switch::Help, false)], "off to begin with");
        host.take();
        for _ in 0..turns {
            shell.update(cx, |shell, cx| shell.onboarding_switch(Switch::Help, cx));
        }
        assert!(host.take().is_empty(), "nothing while the step shows");
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(host.take(), set, "turned {turns} times");
    }
}

#[gpui::test]
fn no_help_improve_without_its_settings(cx: &mut TestAppContext) {
    let (shell, cx, _) = first_window(cx);
    started(&shell, cx);
    on_to(&shell, cx, Step::Done);
    let offered = shell.update(cx, |shell, cx| shell.switches(Step::Done, cx));
    assert!(offered.is_empty());
}

#[gpui::test]
fn the_default_browser_row_asks_the_system_only_when_pressed(cx: &mut TestAppContext) {
    let (shell, cx, host) = first_window(cx);
    started(&shell, cx);
    on_to(&shell, cx, Step::Done);
    host.take();
    click("make-default", cx);
    assert_eq!(host.take(), ["make default browser"]);
    assert_eq!(step(&shell, cx), Some(Step::Done), "it stays");
    cx.simulate_keystrokes("enter");
    assert!(!host.take().contains(&"make default browser".to_string()));
    later(&shell, cx, END_FADE);
    assert_eq!(step(&shell, cx), None);

    host.default_browser.set(true);
    started(&shell, cx);
    on_to(&shell, cx, Step::Done);
    assert!(placed("make-default", cx).is_none(), "no row");
}

#[gpui::test]
fn it_ends_with_the_command_bar_up(cx: &mut TestAppContext) {
    let (shell, cx, host) = first_window(cx);
    started(&shell, cx);
    on_to(&shell, cx, Step::Done);
    cx.simulate_keystrokes("enter");
    assert!(
        card(&shell, cx, |o| o.ending.is_some()),
        "Start Browsing ends it"
    );
    assert!(
        host.command_bars.borrow().is_empty(),
        "not while the card fades"
    );
    later(&shell, cx, END_FADE);
    assert_eq!(step(&shell, cx), None);
    assert_eq!(host.command_bars.borrow().len(), 1, "the bar is up");
    assert!(host.take().contains(&"first run ended".to_string()));
    assert!(shell.read_with(cx, |shell, _| shell.in_hint));
}

#[gpui::test]
fn first_runs_window_going_ends_it_and_shows_the_browser_window(cx: &mut TestAppContext) {
    let (shell, cx, host) = first_window(cx);
    started(&shell, cx);
    on_to(&shell, cx, Step::Space);
    let window = shell
        .read_with(cx, |shell, _| shell.first_run)
        .expect("its window");
    host.take();
    use gpui::AppContext as _;
    cx.update_window(window.into(), |_, window, _| window.remove_window())
        .unwrap();
    cx.run_until_parked();
    assert_eq!(step(&shell, cx), None, "first run ended with its window");
    assert_eq!(host.take(), ["first run ended"]);
    assert!(host.command_bars.borrow().is_empty(), "no exit, so no bar");
}

#[gpui::test]
fn a_quit_under_way_brings_no_command_bar_as_the_card_ends(cx: &mut TestAppContext) {
    let (shell, cx, host) = first_window(cx);
    started(&shell, cx);
    on_to(&shell, cx, Step::Done);
    cx.simulate_keystrokes("enter");
    crate::shell::quit_goes_ahead();
    later(&shell, cx, END_FADE);
    assert_eq!(step(&shell, cx), None);
    assert!(host.command_bars.borrow().is_empty());
}

#[gpui::test]
fn welcome_plays_it_again(cx: &mut TestAppContext) {
    let (shell, cx, host) = first_window(cx);
    host.take();
    shell.update(cx, |shell, cx| shell.run(Command::Welcome, "menu", cx));
    cx.run_until_parked();
    assert_eq!(step(&shell, cx), Some(Step::Import));
    assert!(host.take().contains(&"first run shown".to_string()));
}

#[gpui::test]
fn a_replay_keeps_no_step_to_resume(cx: &mut TestAppContext) {
    let dir = kept_dir(cx);
    let (shell, cx, host) = first_window(cx);
    shell.update(cx, |shell, cx| shell.run(Command::Welcome, "menu", cx));
    shell.update(cx, |shell, cx| {
        shell.onboarding.as_mut().unwrap().end_entry();
        cx.notify();
    });
    settle(&shell, cx);
    assert_eq!(step(&shell, cx), Some(Step::Import));
    on_to(&shell, cx, Step::Done);
    cx.simulate_keystrokes("secondary-[");
    assert_eq!(step(&shell, cx), Some(Step::Space));
    assert_eq!(kept(&dir), None, "the replay kept no step");
    assert!(!super::first_run_waiting(&dir.to_string_lossy()));
}

fn settings_set(calls: Vec<String>) -> Vec<String> {
    const SET: [&str; 10] = [
        "threads ",
        "other apps ",
        "daily count ",
        "crash reports ",
        "archive after ",
        "space color ",
        "space theme ",
        "theme ",
        "search engine ",
        "passwords ",
    ];
    (calls.into_iter())
        .filter(|call| SET.iter().any(|set| call.starts_with(set)))
        .collect()
}

#[gpui::test]
fn passing_each_step_sets_no_switch(cx: &mut TestAppContext) {
    let (shell, cx, host) = first_window(cx);
    host.sync_server.set(true);
    synced(cx, Status::SignedOut);
    host.threads.set(Some(true));
    host.daily_count.set(Some(false));
    host.crash_reports.set(Some(false));
    started(&shell, cx);
    let signed_in = Shown {
        line: String::new(),
        offer: Offer::SignedIn,
    };
    shell.update(cx, |shell, cx| {
        shell.onboarding_show_assistants(vec![(Cli::Claude, signed_in)], cx)
    });
    host.take();
    let mut passed = Vec::new();
    for _ in 0..16 {
        let Some(at) = step(&shell, cx) else { break };
        if card(&shell, cx, |o| o.ending.is_some()) {
            break;
        }
        passed.push(at);
        match at {
            Step::Account => click("not-now", cx),
            Step::Import if placed("skip", cx).is_some() => click("skip", cx),
            _ => cx.simulate_keystrokes("enter"),
        }
        settle(&shell, cx);
    }
    assert_eq!(
        passed,
        [
            Step::Account,
            Step::Assistant,
            Step::Import,
            Step::Space,
            Step::Done
        ]
    );
    cx.run_until_parked();
    assert_eq!(step(&shell, cx), None, "Start Browsing ended the card");
    assert_eq!(settings_set(host.take()), Vec::<String>::new());
}

#[gpui::test]
fn a_quit_sets_nothing_turned_at_its_step(cx: &mut TestAppContext) {
    for at in [Step::Space, Step::Done] {
        let (shell, cx, host) = first_window(cx);
        host.daily_count.set(Some(false));
        host.crash_reports.set(Some(false));
        started(&shell, cx);
        on_to(&shell, cx, at);
        host.take();
        match at {
            Step::Space => cx.simulate_keystrokes("right"),
            _ => shell.update(cx, |shell, cx| shell.onboarding_switch(Switch::Help, cx)),
        }
        let picked = settings_set(host.take());
        shell.update(cx, |shell, cx| shell.run(Command::Quit, "keys", cx));
        cx.run_until_parked();
        assert_eq!(settings_set(host.take()), Vec::<String>::new(), "{at:?}");
        let kept = picked.iter().any(|call| call.starts_with("space color 1 "));
        assert_eq!(kept, at == Step::Space, "{at:?}: {picked:?}");
        assert_eq!(
            step(&shell, cx),
            Some(at),
            "{at:?}: the step stands for the quit"
        );
    }
}

#[gpui::test]
fn return_ending_a_composition_passes_no_step(cx: &mut TestAppContext) {
    use gpui::EntityInputHandler as _;
    let (shell, cx, host) = first_window(cx);
    host.sync_server.set(true);
    synced(cx, Status::SignedOut);
    cx.simulate_a11y_activation();
    started(&shell, cx);
    cx.simulate_keystrokes("enter");
    synced(cx, Status::Pairing);
    settle(&shell, cx);
    assert_eq!(step(&shell, cx), Some(Step::Account));
    let scale = cx.update(|window, _| window.scale_factor());
    let tree = cx.a11y_tree().expect("GPUI built a tree");
    let words = (tree.nodes.iter())
        .map(|(_, node)| node)
        .find(|node| node.role() == Role::Button && node.label() == Some("Use Recovery Words"))
        .and_then(|node| node.bounds())
        .expect("Use Recovery Words");
    let at = gpui::point(
        px(((words.x0 + words.x1) / 2.) as f32 / scale),
        px(((words.y0 + words.y1) / 2.) as f32 / scale),
    );
    cx.simulate_click(at, Modifiers::none());
    settle(&shell, cx);
    let view = shell.read_with(cx, |shell, _| {
        shell.account_view().expect("the account's view")
    });
    let field = view.read_with(cx, |view, _| view.open_field().expect("the words' field"));
    cx.update(|window, cx| {
        field.update(cx, |field, cx| {
            field.replace_and_mark_text_in_range(None, "ことば", None, window, cx)
        })
    });
    cx.run_until_parked();
    host.take();
    cx.simulate_keystrokes("enter");
    assert_eq!(
        step(&shell, cx),
        Some(Step::Account),
        "↩ was the composition's"
    );
    assert!(
        field.read_with(cx, |field, _| field.composing()),
        "the marked text is the method's"
    );
    assert!(host.take().is_empty(), "nothing was asked of the core");
}

#[gpui::test]
fn the_preview_opens_the_card_at_a_step_by_number(cx: &mut TestAppContext) {
    let (shell, cx, host) = first_window(cx);
    let at = |number: &str, cx: &mut VisualTestContext| {
        shell.update(cx, |shell, cx| {
            shell.onboarding = None;
            shell.onboarding_at(Some("dark"), number, cx);
            shell.onboarding.as_ref().map(|onboarding| onboarding.step)
        })
    };
    assert_eq!(at("4", cx), Some(Step::Space));
    assert_eq!(at("6", cx), Some(Step::Done));
    assert_eq!(at("m1", cx), Some(Step::Moved), "the move's card");
    let numbers = ["1", "2", "3", "3b", "4", "5", "6", "m1", "m3"];
    for number in numbers {
        let step = at(number, cx);
        assert_eq!(step.map(Step::number), Some(number), "{number}");
        let ending = shell.read_with(cx, |shell, _| {
            shell
                .onboarding
                .as_ref()
                .map(|onboarding| onboarding.ending)
        });
        assert_eq!(ending, Some(None), "{number} isn't the card ending");
    }
    at("5", cx);
    shell.read_with(cx, |shell, _| {
        let steps = &shell.onboarding.as_ref().unwrap().steps;
        assert!(steps.ends_with(&[Step::OtherApps, Step::Done]), "{steps:?}");
    });
    at("m3", cx);
    shell.read_with(cx, |shell, _| {
        assert!(!shell.onboarding.as_ref().unwrap().reconnect.is_empty());
    });
    let _ = host;
}

#[test]
fn an_off_switch_on_the_card_uses_the_off_tokens() {
    use crate::tokens::settings::{SWITCH_OFF, SWITCH_OFF_LIGHT};
    for (light, off) in [(true, SWITCH_OFF_LIGHT), (false, SWITCH_OFF)] {
        let inks = super::card::Inks::of(light);
        let look = super::switch_look(inks);
        assert_eq!(look.knob, inks.text(1.), "the knob is the ink");
        assert_eq!(
            look.switch_off,
            inks.group().blend(inks.text(1.).opacity(off))
        );
        assert_eq!(look.knob_on, inks.fill(true));
    }
    let ground = crate::settings_rows::Look::on(
        gpui::rgb(0x202020),
        gpui::white().into(),
        gpui::rgb(0x3366cc),
    );
    assert_eq!(ground.knob_on, gpui::rgb(0xffffff));
    assert_eq!(ground.on_primary, gpui::rgb(0xffffff));
}

#[gpui::test]
fn each_step_rests_where_the_design_says(cx: &mut TestAppContext) {
    let (shell, cx, host) = first_window(cx);
    host.sync_server.set(true);
    host.threads.set(Some(true));
    synced(cx, Status::SignedOut);
    cx.simulate_a11y_activation();
    started(&shell, cx);
    let button = |name: &str| Some((Role::Button, name.to_string()));
    assert_eq!(keyed(cx), button("Continue"), "the Welcome");
    click("not-now", cx);
    settle(&shell, cx);
    assert_eq!(
        keyed(cx),
        Some((Role::Dialog, "Your assistants".into())),
        "nothing to press"
    );
    click("just-the-browser", cx);
    settle(&shell, cx);
    on_to(&shell, cx, Step::Space);
    assert_eq!(
        keyed(cx),
        button("Next"),
        "the Space's parts are the pointer's and the arrows'"
    );
    cx.simulate_keystrokes("enter");
    settle(&shell, cx);
    assert_eq!(step(&shell, cx), Some(Step::Done), "↩ on Next went on");
    assert_eq!(keyed(cx), button("Start Browsing"));
}

#[gpui::test]
fn a_launch_after_first_run_makes_nothing_of_it(cx: &mut TestAppContext) {
    let host = Rc::new(Recorder::default());
    let browser = host.clone();
    let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
    cx.run_until_parked();
    shell.read_with(cx, |shell, _| {
        assert!(shell.onboarding.is_none());
        assert!(shell.first_run.is_none());
        assert!(shell.importing.is_none());
    });
    assert!(!host.take().iter().any(|call| call.contains("first run")));
}

fn waited(cx: &mut VisualTestContext, seconds: f32) {
    cx.executor()
        .advance_clock(Duration::from_secs_f32(seconds));
    cx.run_until_parked();
}

fn import_view(shell: &Entity<Shell>, cx: &VisualTestContext) -> Entity<crate::import::ImportView> {
    shell
        .read_with(cx, |shell, _| {
            shell.importing.as_ref().map(|i| i.view.clone())
        })
        .expect("the import view")
}

fn brought(
    view: &Entity<crate::import::ImportView>,
    cx: &mut VisualTestContext,
) -> crate::import::Bring {
    view.update(cx, |view, _| view.card_state(0))
}

fn chips(
    view: &Entity<crate::import::ImportView>,
    cx: &mut VisualTestContext,
) -> Vec<crate::import::Chip> {
    use crate::import::Bringing;
    match brought(view, cx).state {
        Bringing::Kinds(chips) | Bringing::Running { chips, .. } => chips,
        state => panic!("no chips: {state:?}"),
    }
}

fn brought_in(browser: &crate::import::tests::Browser, cx: &mut VisualTestContext) {
    cx.update(|_, cx| browser.load(cx));
    cx.run_until_parked();
    cx.update(|_, cx| browser.added(cx));
    cx.run_until_parked();
}

#[gpui::test]
fn the_import_step_keeps_its_view(cx: &mut TestAppContext) {
    let (shell, cx, _) = first_window(cx);
    started(&shell, cx);
    assert_eq!(step(&shell, cx), Some(Step::Import));
    let shown = import_view(&shell, cx);
    assert!(
        !shown.read_with(cx, |view, _| view.is_empty()),
        "it found the made-up Arc"
    );
    shell.update(cx, |shell, _| shell.onboarding = None);
    started(&shell, cx);
    assert_eq!(
        import_view(&shell, cx).entity_id(),
        shown.entity_id(),
        "played again, the same view"
    );
}

#[gpui::test]
fn an_import_offers_its_most_visited_sites_as_favorites(cx: &mut TestAppContext) {
    use crate::import::tests::Browser;
    let tab = |url: &str| crate::import::found::Tab {
        url: url.into(),
        name: String::new(),
    };
    for leave in ["enter", "skip", "none"] {
        let browser = Rc::new(Browser::new(None));
        let (shell, cx, view) = importing_from(browser.clone(), cx);
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        brought_in(&browser, cx);
        let offered = vec![
            tab("https://example.com/"),
            tab("https://news.example.org/"),
        ];
        view.update(cx, |view, _| view.offer(offered));
        waited(cx, 10.);
        settle(&shell, cx);
        assert_eq!(step(&shell, cx), Some(Step::Favorites), "{leave}");
        assert!(
            placed("back", cx).is_none(),
            "no going back over the import"
        );
        assert!(placed("skip", cx).is_some(), "Skip, as some are ticked");
        assert!(placed("tile 1", cx).is_some() && placed("tile 2", cx).is_none());
        click("tile 0", cx);
        let ticked = shell.read_with(cx, |shell, cx| shell.favorites_ticked(cx).len());
        assert_eq!(ticked, 1, "the click left one out");
        match leave {
            "skip" => click("skip", cx),
            "none" => {
                click("tile 1", cx);
                assert!(placed("skip", cx).is_none(), "none ticked, no Skip");
                assert!(read(cx).contains(&(Role::Button, "Next".into(), None)));
                cx.simulate_keystrokes("enter");
            }
            key => cx.simulate_keystrokes(key),
        }
        assert_eq!(step(&shell, cx), Some(Step::Space), "{leave}");
        if leave == "enter" {
            let left = view.read_with(cx, |view, _| view.suggested().map(<[_]>::len));
            assert_eq!(left, Some(0), "the button took the offer");
        }
    }
}

fn kept_dir(cx: &mut TestAppContext) -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "ilo-onboarding-{}-{}",
        std::process::id(),
        cx.test_function_name().unwrap_or("test")
    ))
}

fn relaunch(shell: &Entity<Shell>, cx: &mut VisualTestContext, dir: &std::path::Path) {
    let dir = dir.to_string_lossy().into_owned();
    cx.update(|_, cx| super::resume::kept_in(dir, cx));
    shell.update(cx, |shell, _| shell.onboarding = None);
    started(shell, cx);
}

fn kept(dir: &std::path::Path) -> Option<String> {
    std::fs::read_to_string(dir.join("first-run-step")).ok()
}

#[gpui::test]
fn the_step_is_kept_as_its_number_alone_until_the_end(cx: &mut TestAppContext) {
    let dir = kept_dir(cx);
    let (shell, cx, host) = first_window(cx);
    started(&shell, cx);
    assert_eq!(kept(&dir).as_deref(), Some("3"), "the import's");
    on_to(&shell, cx, Step::Space);
    cx.simulate_keystrokes("right right");
    assert_eq!(kept(&dir).as_deref(), Some("4"), "the pick isn't kept");
    cx.simulate_keystrokes("enter");
    assert_eq!(kept(&dir).as_deref(), Some("6"), "the next step shown");
    cx.simulate_keystrokes("secondary-[");
    assert_eq!(
        kept(&dir).as_deref(),
        Some("4"),
        "Back keeps the step it comes to"
    );
    on_to(&shell, cx, Step::Done);
    assert_eq!(kept(&dir).as_deref(), Some("6"));
    cx.simulate_keystrokes("enter");
    assert_eq!(kept(&dir), None, "ended, there's nothing to resume");
    later(&shell, cx, END_FADE);
    assert_eq!(step(&shell, cx), None);
    assert!(!super::first_run_waiting(&dir.to_string_lossy()));
}

#[gpui::test]
fn a_launch_resumes_at_the_step_kept(cx: &mut TestAppContext) {
    let dir = kept_dir(cx);
    let (shell, cx, host) = first_window(cx);
    for (written, at) in [
        ("5", Step::Done),
        ("4", Step::Space),
        ("9", Step::Done),
        ("0", Step::Import),
        ("x", Step::Import),
        ("", Step::Import),
    ] {
        std::fs::write(dir.join("first-run-step"), written).unwrap();
        assert!(
            super::first_run_waiting(&dir.to_string_lossy()),
            "{written:?}"
        );
        relaunch(&shell, cx, &dir);
        assert_eq!(step(&shell, cx), Some(at), "{written:?}");
    }
    host.sync_server.set(true);
    synced(cx, Status::On);
    std::fs::write(dir.join("first-run-step"), "1").unwrap();
    relaunch(&shell, cx, &dir);
    assert_eq!(step(&shell, cx), Some(Step::Import));
    std::fs::write(dir.join("first-run-step"), "5").unwrap();
    shell.update(cx, |shell, _| shell.onboarding = None);
    started(&shell, cx);
    assert_eq!(step(&shell, cx), Some(Step::Import));
}

#[gpui::test]
fn no_line_names_a_pick(cx: &mut TestAppContext) {
    let (shell, cx, host) = first_window(cx);
    host.daily_count.set(Some(false));
    host.crash_reports.set(Some(false));
    crate::heard::listen();
    started(&shell, cx);
    on_to(&shell, cx, Step::Space);
    cx.simulate_keystrokes("right right right");
    cx.simulate_keystrokes("enter");
    settle(&shell, cx);
    shell.update(cx, |shell, cx| shell.onboarding_switch(Switch::Help, cx));
    settle(&shell, cx);
    cx.simulate_keystrokes("enter");
    later(&shell, cx, END_FADE);
    let lines = crate::heard::take();
    let ours: Vec<&String> = (lines.iter())
        .filter(|line| line.starts_with("browser: onboarding"))
        .collect();
    assert!(
        ours.iter().any(|line| *line == "browser: onboarding done"),
        "{ours:?}"
    );
    let words = ["on", "off", "true", "false", "Standard"];
    assert!(
        !(lines.iter()).any(|line| line.starts_with("browser: theme picker")),
        "the Space's editor says nothing of its picks"
    );
    for line in ours {
        for name in PALETTE_NAMES {
            assert!(!line.contains(name), "{line:?} names {name:?}");
        }
        for word in line.split_whitespace() {
            assert!(!words.contains(&word), "{line:?} names {word:?}");
        }
    }
}

#[gpui::test]
fn the_window_is_shaped_by_the_entrys_frames_alone(cx: &mut TestAppContext) {
    let (shell, cx, host) = first_window(cx);
    let shaped = |host: &Recorder| -> Vec<String> {
        (host.take().into_iter())
            .filter(|call| call.starts_with("first run shaped"))
            .collect()
    };
    begun(&shell, cx);
    let length = Onboarding::entry_length(false);
    for _ in 0..5 {
        later(&shell, cx, length / 5.);
    }
    settle(&shell, cx);
    let calls = shaped(&host);
    assert!(calls.len() > 2, "it grows: {calls:?}");
    let whole = format!("first run shaped {} {} {}", t::WIDTH, t::HEIGHT, t::RADIUS);
    assert_eq!(calls.last(), Some(&whole), "{calls:?}");
    assert_eq!(
        calls.iter().filter(|call| **call == whole).count(),
        1,
        "{calls:?}"
    );
    cx.simulate_keystrokes("enter");
    settle(&shell, cx);
    cx.simulate_keystrokes("secondary-[");
    settle(&shell, cx);
    assert_eq!(
        shaped(&host),
        Vec::<String>::new(),
        "a step's change shapes nothing"
    );
}

fn read(cx: &mut VisualTestContext) -> Vec<(Role, String, Option<Toggled>)> {
    let tree = cx.a11y_tree().expect("GPUI built a tree");
    let named = tree.nodes.iter().filter_map(|(_, node)| {
        let label = node.label()?.to_string();
        Some((node.role(), label, node.toggled()))
    });
    named.collect()
}

fn dialogs(said: &[(Role, String, Option<Toggled>)]) -> Vec<String> {
    let dialogs = said.iter().filter(|(role, ..)| *role == Role::Dialog);
    dialogs.map(|(_, name, _)| name.clone()).collect()
}

fn dialog_line(cx: &mut VisualTestContext) -> Option<Option<String>> {
    let tree = cx.a11y_tree().expect("GPUI built a tree");
    tree.nodes.into_iter().find_map(|(_, node)| {
        (node.role() == Role::Dialog).then(|| node.description().map(str::to_string))
    })
}

fn tabbed_to(role: Role, name: &str, cx: &mut VisualTestContext) {
    for _ in 0..8 {
        if keyed(cx) == Some((role, name.to_string())) {
            return;
        }
        cx.simulate_keystrokes("tab");
    }
    panic!(
        "⇥ never came to {role:?} {name}, it ended on {:?}",
        keyed(cx)
    );
}

fn importing_from(
    browser: Rc<crate::import::tests::Browser>,
    cx: &mut TestAppContext,
) -> (
    Entity<Shell>,
    &mut VisualTestContext,
    Entity<crate::import::ImportView>,
) {
    let (shell, cx, view) = at_import(browser, cx);
    click("browser 0", cx);
    cx.run_until_parked();
    settle(&shell, cx);
    (shell, cx, view)
}

fn at_import(
    browser: Rc<crate::import::tests::Browser>,
    cx: &mut TestAppContext,
) -> (
    Entity<Shell>,
    &mut VisualTestContext,
    Entity<crate::import::ImportView>,
) {
    let (shell, cx, host) = first_window(cx);
    *host.import.borrow_mut() = Some(browser);
    host.sync_server.set(true);
    synced(cx, Status::SignedOut);
    cx.simulate_a11y_activation();
    started(&shell, cx);
    click("not-now", cx);
    settle(&shell, cx);
    assert_eq!(step(&shell, cx), Some(Step::Import));
    let view = import_view(&shell, cx);
    (shell, cx, view)
}

#[gpui::test]
fn a_finished_sign_in_goes_on(cx: &mut TestAppContext) {
    let (shell, cx, host) = first_window(cx);
    host.sync_server.set(true);
    synced(cx, Status::SignedOut);
    started(&shell, cx);
    cx.simulate_keystrokes("enter");
    assert_eq!(account_calls(&host), ["sign in"]);
    assert_eq!(
        step(&shell, cx),
        Some(Step::Account),
        "it waits for the sign-in"
    );

    synced(cx, Status::SigningIn);
    cx.simulate_keystrokes("enter");
    assert!(account_calls(&host).is_empty(), "↩ doesn't sign in twice");
    synced(cx, Status::NeedsSecret);
    settle(&shell, cx);
    assert_eq!(
        account_calls(&host),
        ["request pairing"],
        "it asks the other devices, as Settings does"
    );
    synced(cx, Status::Pairing);
    assert_eq!(step(&shell, cx), Some(Step::Account));
    synced(cx, Status::On);
    syncing_held(cx);
    assert_eq!(
        step(&shell, cx),
        Some(Step::Done),
        "signed in, it went on, past what the account's Spaces bring"
    );
}

#[gpui::test]
fn the_first_devices_words_go_on_with_ive_saved_them(cx: &mut TestAppContext) {
    let (shell, cx, host) = first_window(cx);
    host.sync_server.set(true);
    synced(cx, Status::SignedOut);
    cx.simulate_a11y_activation();
    started(&shell, cx);
    synced(cx, Status::FirstDevice);
    settle(&shell, cx);
    assert!(account_calls(&host).contains(&"recovery words".to_string()));
    synced(cx, Status::On);
    settle(&shell, cx);
    assert_eq!(welcome(&shell, cx), super::Welcome::Words);
    cx.simulate_keystrokes("escape");
    assert_eq!(step(&shell, cx), Some(Step::Account), "Esc keeps the words");
    assert!(account_calls(&host).is_empty(), "and asks nothing");
    assert!(
        placed("not-now", cx).is_none(),
        "no Not Now while they show"
    );
    let shown = shell.read_with(cx, |shell, cx| {
        (shell.account_view()).and_then(|view| view.read(cx).shown_words().map(<[String]>::len))
    });
    assert_eq!(shown, Some(24));
    click("copy", cx);
    assert_eq!(account_calls(&host), ["copy secret"]);
    let (copied, noted) = shell.read_with(cx, |shell, cx| {
        let now = cx.background_executor().now();
        (shell.account_view()).map_or((false, false), |view| view.read(cx).copied(now))
    });
    assert!(
        copied && noted,
        "Copied, with the note on where the copy went"
    );
    let saved = cx.a11y_tree().expect("GPUI built a tree").nodes;
    assert!(
        (saved.iter()).any(|(_, node)| {
            node.role() == Role::Button && node.label() == Some("I've Saved Them")
        }),
        "I've Saved Them is in the tree"
    );
    cx.simulate_keystrokes("enter");
    assert_eq!(
        step(&shell, cx),
        Some(Step::Import),
        "↩ goes on, as the button does"
    );
}

#[gpui::test]
fn esc_stops_a_wait_and_never_passes_the_welcome(cx: &mut TestAppContext) {
    let (shell, cx, host) = first_window(cx);
    host.sync_server.set(true);
    synced(cx, Status::SignedOut);
    started(&shell, cx);
    cx.simulate_keystrokes("escape");
    assert!(
        account_calls(&host).is_empty(),
        "nothing to stop in the form"
    );
    assert_eq!(step(&shell, cx), Some(Step::Account));

    cx.simulate_keystrokes("enter");
    synced(cx, Status::SigningIn);
    account_calls(&host);
    cx.simulate_keystrokes("escape");
    assert_eq!(
        account_calls(&host),
        ["cancel"],
        "the sign-in window closes"
    );
    assert_eq!(step(&shell, cx), Some(Step::Account));

    synced(cx, Status::NeedsSecret);
    settle(&shell, cx);
    assert_eq!(account_calls(&host), ["request pairing"]);
    synced(cx, Status::Pairing);
    assert_eq!(welcome(&shell, cx), super::Welcome::Approve);
    assert!(placed("not-now", cx).is_none(), "no Not Now while it waits");
    cx.simulate_keystrokes("escape");
    assert_eq!(account_calls(&host), ["cancel"], "the request stops");
    assert_eq!(step(&shell, cx), Some(Step::Account));
    synced(cx, Status::NeedsSecret);
    assert_eq!(welcome(&shell, cx), super::Welcome::Again);
    cx.simulate_keystrokes("escape");
    assert!(account_calls(&host).is_empty(), "nothing more to stop");
    assert_eq!(step(&shell, cx), Some(Step::Account));
    shell.update(cx, |shell, _| shell.onboarding = None);

    synced(cx, Status::SignedOut);
    started(&shell, cx);
    cx.simulate_keystrokes("enter");
    synced(cx, Status::SigningIn);
    account_calls(&host);
    click("not-now", cx);
    assert_eq!(
        account_calls(&host),
        ["cancel"],
        "Not Now closes the window"
    );
    assert_eq!(step(&shell, cx), Some(Step::Import));
}

#[gpui::test]
fn a_new_device_asks_again_or_restores_with_its_words(cx: &mut TestAppContext) {
    use gpui::EntityInputHandler as _;
    let (shell, cx, host) = first_window(cx);
    host.sync_server.set(true);
    synced(cx, Status::SignedOut);
    started(&shell, cx);
    cx.simulate_keystrokes("enter");
    synced(cx, Status::NeedsSecret);
    settle(&shell, cx);
    synced_with(cx, Status::NeedsSecret, Some(account::Problem::Declined));
    assert_eq!(welcome(&shell, cx), super::Welcome::Again);
    assert!(placed("not-now", cx).is_some(), "Not Now goes on from here");
    account_calls(&host);
    cx.simulate_keystrokes("enter");
    assert!(account_calls(&host).is_empty(), "↩ has no button here");
    click("ask-again", cx);
    assert_eq!(account_calls(&host), ["request pairing"]);

    click("use-words", cx);
    assert_eq!(welcome(&shell, cx), super::Welcome::Restore);
    settle(&shell, cx);
    let field = shell.read_with(cx, |shell, cx| {
        (shell.account_view()).and_then(|view| view.read(cx).open_field())
    });
    let field = field.expect("the words' field");
    assert!(
        cx.update(|window, cx| field.focus_handle(cx).is_focused(window)),
        "it takes the keyboard"
    );
    cx.update(|window, cx| {
        field.update(cx, |field, cx| {
            field.replace_text_in_range(None, "made up words", window, cx)
        })
    });
    account_calls(&host);
    cx.simulate_keystrokes("enter");
    assert_eq!(account_calls(&host), ["words"], "↩ in the field is Restore");
    assert_eq!(
        step(&shell, cx),
        Some(Step::Account),
        "and doesn't pass the step"
    );
    cx.simulate_keystrokes("escape");
    assert_eq!(
        welcome(&shell, cx),
        super::Welcome::Again,
        "Esc leaves the field"
    );
    assert_eq!(step(&shell, cx), Some(Step::Account));
    click("use-words", cx);
    click("main", cx);
    assert_eq!(account_calls(&host), ["words"], "Restore, clicked");
    synced(cx, Status::On);
    assert_eq!(welcome(&shell, cx), super::Welcome::Syncing);
    syncing_held(cx);
    assert_eq!(
        step(&shell, cx),
        Some(Step::Done),
        "a returning account's steps"
    );
}

#[gpui::test]
fn a_quit_while_the_account_waits_resumes_at_the_welcome(cx: &mut TestAppContext) {
    let dir = kept_dir(cx);
    let (shell, cx, host) = first_window(cx);
    host.sync_server.set(true);
    synced(cx, Status::SignedOut);
    started(&shell, cx);
    assert_eq!(kept(&dir).as_deref(), Some("1"));
    assert!(
        placed("sign-up", cx).is_none(),
        "one sign-in window, no Sign Up"
    );
    cx.simulate_keystrokes("enter");
    synced(cx, Status::NeedsSecret);
    settle(&shell, cx);
    assert_eq!(kept(&dir).as_deref(), Some("1"));
    synced(cx, Status::Pairing);
    relaunch(&shell, cx, &dir);
    assert_eq!(step(&shell, cx), Some(Step::Account));
    assert_eq!(welcome(&shell, cx), super::Welcome::Approve);
    synced(cx, Status::On);
    syncing_held(cx);
    assert_eq!(
        step(&shell, cx),
        Some(Step::Done),
        "a returning account, past what its Spaces bring"
    );
}

#[gpui::test]
fn the_space_steps_look_shows_on_the_window_at_once(cx: &mut TestAppContext) {
    let (shell, cx, _) = first_window(cx);
    let shown = |shell: &Entity<Shell>, cx: &VisualTestContext| {
        shell.read_with(cx, |shell, _| {
            shell.theme_of(1).map(|theme| theme.main_color())
        })
    };
    let main = |index: usize| {
        crate::theme_picker::palette_theme(index, None).map(|theme| theme.main_color())
    };
    started(&shell, cx);
    on_to(&shell, cx, Step::Space);
    assert_eq!(
        shown(&shell, cx),
        main(t::SPACE_START[0] as usize),
        "as it comes"
    );
    cx.simulate_keystrokes("right");
    assert_eq!(
        shown(&shell, cx),
        main(t::SPACE_START[0] as usize + 1),
        "picked"
    );
}

#[gpui::test]
fn a_screen_reader_reads_each_steps_title_and_controls(cx: &mut TestAppContext) {
    let (shell, cx, host) = first_window(cx);
    host.sync_server.set(true);
    host.daily_count.set(Some(false));
    host.crash_reports.set(Some(false));
    synced(cx, Status::SignedOut);
    cx.simulate_a11y_activation();
    started(&shell, cx);
    let os = crate::default_browser::Os::Mac;
    let button = |said: &[(Role, String, Option<Toggled>)], name: &str| {
        said.contains(&(Role::Button, name.into(), None))
    };

    let (title, line) = Step::Account.message(os);
    let said = read(cx);
    assert_eq!(
        dialogs(&said),
        [title.to_string()],
        "the Welcome, by its title"
    );
    assert_eq!(dialog_line(cx), Some(Some(line.to_string())));
    assert!(
        button(&said, "Continue") && button(&said, "Not Now"),
        "{said:?}"
    );

    click("not-now", cx);
    settle(&shell, cx);
    let (title, line) = Step::Import.message(card(&shell, cx, |o| o.os));
    assert_eq!(
        dialogs(&read(cx)),
        [title.to_string()],
        "the step it went on to only"
    );
    assert_eq!(dialog_line(cx), Some(Some(line.to_string())));

    on_to(&shell, cx, Step::Space);
    let said = read(cx);
    assert_eq!(dialogs(&said), [Step::Space.message(os).0.to_string()]);
    assert!(button(&said, "Back") && button(&said, "Next"), "{said:?}");
    let palettes = |said: &[(Role, String, Option<Toggled>)]| {
        (said.iter())
            .filter(|(role, name, _)| {
                *role == Role::RadioButton && PALETTE_NAMES.contains(&name.as_str())
            })
            .map(|(_, name, on)| (name.clone(), *on))
            .collect::<Vec<_>>()
    };
    let shown = palettes(&said);
    assert_eq!(shown.len(), PALETTE_NAMES.len(), "a radio button a palette");
    let chosen = |shown: &[(String, Option<Toggled>)]| {
        (shown.iter())
            .filter(|(_, on)| *on == Some(Toggled::True))
            .map(|(name, _)| name.clone())
            .collect::<Vec<_>>()
    };
    let first = PALETTE_NAMES[t::SPACE_START[0] as usize].to_string();
    assert_eq!(chosen(&shown), [first], "the mock's palette");
    cx.simulate_keystrokes("right");
    let next = PALETTE_NAMES[t::SPACE_START[0] as usize + 1].to_string();
    assert_eq!(chosen(&palettes(&read(cx))), [next], "→ picks the next");

    cx.simulate_keystrokes("enter");
    settle(&shell, cx);
    let said = read(cx);
    assert_eq!(dialogs(&said), [Step::Done.message(os).0.to_string()]);
    assert!(button(&said, "Start Browsing") && button(&said, "Make Default"));
    let help = Switch::Help.words().0.to_string();
    let said = read(cx);
    assert!(
        (said.iter()).any(|(role, name, _)| *role == Role::Switch && *name == help),
        "{said:?}"
    );
}

#[gpui::test]
fn a_screen_reader_follows_the_keyboard_through_each_step(cx: &mut TestAppContext) {
    let (shell, cx, host) = first_window(cx);
    host.daily_count.set(Some(false));
    host.crash_reports.set(Some(false));
    cx.simulate_a11y_activation();
    started(&shell, cx);
    assert_eq!(
        keyed(cx),
        Some((Role::Button, "Import".into())),
        "the import rests on its button"
    );

    on_to(&shell, cx, Step::Space);
    assert_eq!(
        keyed(cx),
        Some((Role::Button, "Next".into())),
        "the step rests on Next, the arrows going along the palettes"
    );
    cx.simulate_keystrokes("shift-tab");
    assert_eq!(keyed(cx), Some((Role::Button, "Back".into())));
    host.take();
    press("enter", cx);
    assert_eq!(
        step(&shell, cx),
        Some(Step::Import),
        "↩ on Back went back, once"
    );
    let kept = (host.take().iter()).any(|call| call.starts_with("space"));
    assert!(!kept, "as Back, keeping nothing of the look shown");

    on_to(&shell, cx, Step::Done);
    let mut names: Vec<String> = stops(cx).into_iter().map(|(_, name, _)| name).collect();
    names.sort();
    let mut expected = vec![
        "Make Default".to_string(),
        Switch::Help.words().0.to_string(),
        "Start Browsing".to_string(),
        "Back".to_string(),
    ];
    expected.sort();
    assert_eq!(names, expected, "the stops ⇥ goes along");
}

#[gpui::test]
fn return_presses_the_welcomes_button_once(cx: &mut TestAppContext) {
    let (shell, cx, host) = first_window(cx);
    host.sync_server.set(true);
    synced(cx, Status::SignedOut);
    cx.simulate_a11y_activation();
    started(&shell, cx);
    assert_eq!(keyed(cx), Some((Role::Button, "Continue".into())));
    account_calls(&host);
    press("enter", cx);
    let signed_in = account_calls(&host);
    let signed_in = signed_in.iter().filter(|call| *call == "sign in").count();
    assert_eq!(signed_in, 1, "↩ on Continue signed in once");
}

#[gpui::test]
fn tab_from_continue_comes_to_not_now_whose_return_signs_nothing_in(cx: &mut TestAppContext) {
    let (shell, cx, host) = first_window(cx);
    host.sync_server.set(true);
    synced(cx, Status::SignedOut);
    cx.simulate_a11y_activation();
    started(&shell, cx);
    assert_eq!(welcome(&shell, cx), super::Welcome::Form);
    assert_eq!(keyed(cx), Some((Role::Button, "Continue".into())));
    cx.simulate_keystrokes("tab");
    assert_eq!(
        keyed(cx),
        Some((Role::Button, "Not Now".into())),
        "⇥ from Continue"
    );
    account_calls(&host);
    crate::heard::listen();
    press("enter", cx);
    let lines = crate::heard::take();
    assert!(
        account_calls(&host).is_empty(),
        "↩ on Not Now signed nothing in"
    );
    let signed = lines
        .iter()
        .any(|line| line.contains("onboarding sign in via"));
    assert!(!signed, "{lines:?}");
    assert_eq!(step(&shell, cx), Some(Step::Import), "Not Now went on");
}

#[gpui::test]
fn return_on_a_row_button_presses_it_and_not_the_main_button(cx: &mut TestAppContext) {
    let (shell, cx, host) = first_window(cx);
    cx.simulate_a11y_activation();
    started(&shell, cx);
    on_to(&shell, cx, Step::Done);
    assert_eq!(keyed(cx), Some((Role::Button, "Start Browsing".into())));
    tabbed_to(Role::Button, "Make Default", cx);
    host.take();
    press("enter", cx);
    assert_eq!(host.take(), ["make default browser"], "asked once");
    settle(&shell, cx);
    assert_eq!(step(&shell, cx), Some(Step::Done), "it stays");
    assert!(card(&shell, cx, |o| o.ending.is_none()));
}

fn at_help(cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext, Rc<Recorder>) {
    let (shell, cx, host) = first_window(cx);
    host.daily_count.set(Some(false));
    host.crash_reports.set(Some(false));
    cx.simulate_a11y_activation();
    started(&shell, cx);
    on_to(&shell, cx, Step::Done);
    (shell, cx, host)
}

#[gpui::test]
fn return_and_escape_leave_from_a_focused_switch(cx: &mut TestAppContext) {
    for (leave, turned) in [
        ("enter", true),
        ("escape", true),
        ("enter", false),
        ("escape", false),
    ] {
        let (shell, cx, host) = at_help(cx);
        host.take();
        let help = Switch::Help.words().0.to_string();
        tabbed_to(Role::Switch, &help, cx);
        if turned {
            press("space", cx);
        }
        let offered = |shell: &Entity<Shell>, cx: &mut VisualTestContext| {
            shell.update(cx, |shell, cx| shell.switches(Step::Done, cx))
        };
        assert_eq!(offered(&shell, cx), [(Switch::Help, turned)], "{leave}");
        assert!(
            host.take().is_empty(),
            "nothing is set while the step shows"
        );
        press(leave, cx);
        let ending = card(&shell, cx, |o| o.ending.is_some());
        if leave == "escape" {
            settle(&shell, cx);
            assert!(!ending, "Esc left the step");
            assert_eq!(step(&shell, cx), Some(Step::Done));
            assert!(host.take().is_empty(), "Esc set nothing, turned {turned}");
            assert_eq!(offered(&shell, cx), [(Switch::Help, turned)]);
            continue;
        }
        assert!(ending, "↩ on the switch is the main button's");
        let said = if turned {
            vec!["daily count true", "crash reports true"]
        } else {
            vec![]
        };
        let set: Vec<String> = (host.take().into_iter())
            .filter(|call| call.starts_with("daily count") || call.starts_with("crash reports"))
            .collect();
        assert_eq!(set, said, "{leave} with Help improve turned {turned}");
    }
}

#[gpui::test]
fn a_click_on_the_help_switch_or_its_row_turns_it(cx: &mut TestAppContext) {
    let (shell, cx, host) = first_window(cx);
    host.daily_count.set(Some(false));
    host.crash_reports.set(Some(false));
    started(&shell, cx);
    on_to(&shell, cx, Step::Done);
    let frame = |part, shell: &Entity<Shell>, cx: &VisualTestContext| {
        shell.read_with(cx, |shell, _| {
            let onboarding = shell.onboarding.as_ref().expect("the card shows");
            onboarding
                .frames
                .borrow()
                .get(&(Switch::Help, part))
                .copied()
        })
    };
    let row = frame("row", &shell, cx).expect("its row is drawn");
    let switch = frame("switch", &shell, cx).expect("its switch is drawn");
    let inside = switch.left() >= row.left()
        && switch.right() <= row.right()
        && switch.top() >= row.top()
        && switch.bottom() <= row.bottom();
    assert!(
        inside,
        "the switch at {switch:?} is outside its row at {row:?}"
    );
    let offered = |shell: &Entity<Shell>, cx: &mut VisualTestContext| {
        shell.update(cx, |shell, cx| shell.switches(Step::Done, cx))
    };
    host.take();
    cx.simulate_click(switch.center(), Modifiers::none());
    assert_eq!(offered(&shell, cx), [(Switch::Help, true)], "its switch");
    cx.simulate_click(
        point(row.left() + px(4.), row.center().y),
        Modifiers::none(),
    );
    assert_eq!(offered(&shell, cx), [(Switch::Help, false)], "its row");
    cx.simulate_click(switch.center(), Modifiers::none());
    assert_eq!(offered(&shell, cx), [(Switch::Help, true)]);
    assert!(
        host.take().is_empty(),
        "nothing is set while the step shows"
    );
}

#[gpui::test]
fn help_improve_follows_the_settings_the_build_has(cx: &mut TestAppContext) {
    for (count, crashes, shown, set) in [
        (None, Some(false), false, vec!["crash reports true"]),
        (Some(true), Some(false), false, vec!["crash reports true"]),
        (
            Some(true),
            Some(true),
            true,
            vec!["daily count false", "crash reports false"],
        ),
    ] {
        let (shell, cx, host) = first_window(cx);
        host.daily_count.set(count);
        host.crash_reports.set(crashes);
        started(&shell, cx);
        on_to(&shell, cx, Step::Done);
        let offered = shell.update(cx, |shell, cx| shell.switches(Step::Done, cx));
        assert_eq!(offered, [(Switch::Help, shown)], "{count:?} {crashes:?}");
        host.take();
        shell.update(cx, |shell, cx| shell.onboarding_switch(Switch::Help, cx));
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(host.take(), set, "{count:?} {crashes:?} turned");
    }
}

#[gpui::test]
fn a_found_agent_program_brings_other_apps(cx: &mut TestAppContext) {
    use crate::agents::Client;
    for (found, shown) in [
        (vec![Client::ClaudeCode], true),
        (vec![Client::Codex], true),
        (vec![], false),
    ] {
        let (shell, cx, _host) = first_window(cx);
        let (_agents, looks) =
            cx.update(|_, cx| crate::agents::tests::stand_in_with(Vec::new(), found.clone(), cx));
        started(&shell, cx);
        assert_eq!(
            steps(&shell, cx).contains(&Step::OtherApps),
            shown,
            "{found:?}"
        );
        assert_eq!(looks(), 0, "{found:?}: no program looked for");
    }
}

#[gpui::test]
fn a_found_agent_program_brings_other_apps_before_the_launch_makes_the_agents(
    cx: &mut TestAppContext,
) {
    let (shell, cx, host) = first_window(cx);
    host.agents_found
        .replace(Some(vec![crate::agents::Client::ClaudeCode]));
    started(&shell, cx);
    assert!(steps(&shell, cx).contains(&Step::OtherApps));
}

#[gpui::test]
fn other_apps_two_ways_are_buttons_and_either_turns_the_outside_switch_on(cx: &mut TestAppContext) {
    use super::other_apps::{self, Progress};
    use crate::agents::Client;
    let (shell, cx, host) = first_window(cx);
    let found = vec![Client::ClaudeCode, Client::Codex];
    let (agents, heard, _) =
        cx.update(|_, cx| crate::agents::tests::stand_in_failing(found.clone(), None, cx));
    let outside =
        |cx: &mut VisualTestContext| agents.read_with(cx, |agents, _| agents.other_apps());
    let ways = |cx: &mut VisualTestContext| {
        agents.read_with(cx, |agents, _| {
            (
                other_apps::command(agents).progress,
                other_apps::mcp(agents).progress,
            )
        })
    };
    cx.simulate_a11y_activation();
    started(&shell, cx);
    assert!(steps(&shell, cx).contains(&Step::OtherApps));
    let others = shell.update(cx, |shell, cx| {
        (STEPS.iter())
            .filter(|&&step| step != Step::OtherApps)
            .any(|&step| {
                (shell.switches(step, cx).iter())
                    .any(|(each, _)| matches!(each, Switch::Command | Switch::Mcp))
            })
    });
    assert!(!others, "no other step has a way in");
    on_to(&shell, cx, Step::OtherApps);
    assert_eq!(
        ways(cx),
        (Progress::Off, Progress::Off),
        "both off as it shows"
    );
    let said = read(cx);
    for label in ["Install", "Connect"] {
        assert!(
            said.contains(&(Role::Button, label.into(), None)),
            "{label} in {said:?}"
        );
    }
    let frame = |switch, part, shell: &Entity<Shell>, cx: &VisualTestContext| {
        shell.read_with(cx, |shell, _| {
            let onboarding = shell.onboarding.as_ref().expect("the card shows");
            (onboarding.frames.borrow()).get(&(switch, part)).copied()
        })
    };
    let command = frame(Switch::Command, "button", &shell, cx).expect("Install is drawn");
    let mcp = frame(Switch::Mcp, "button", &shell, cx).expect("Connect is drawn");
    host.take();

    assert!(!outside(cx));
    cx.simulate_click(command.center(), Modifiers::none());
    cx.run_until_parked();
    assert!(outside(cx), "on as the command landed");
    assert_eq!(ways(cx), (Progress::Done, Progress::Off));
    assert!(agents.read_with(cx, |agents, _| agents.is_connected(Client::Command)));
    assert_eq!(
        heard().0,
        [Client::Command],
        "no app connected by the command"
    );
    settle(&shell, cx);
    let said = read(cx);
    assert!(
        said.contains(&(Role::Label, "Installed".into(), None)),
        "Installed, not a button, in {said:?}"
    );

    cx.simulate_click(mcp.center(), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(
        heard().0,
        [Client::Command, Client::ClaudeCode, Client::Codex]
    );
    assert_eq!(ways(cx), (Progress::Done, Progress::Done));
    settle(&shell, cx);
    assert!(read(cx).contains(&(Role::Label, "Connected".into(), None)));

    let command = frame(Switch::Command, "button", &shell, cx).expect("Installed is drawn");
    let card_of = frame(Switch::Mcp, "row", &shell, cx).expect("MCP's card");
    cx.simulate_click(command.center(), Modifiers::none());
    cx.simulate_click(card_of.center(), Modifiers::none());
    cx.run_until_parked();
    assert!(heard().1.is_empty(), "nothing undone in first run");
    assert_eq!(ways(cx), (Progress::Done, Progress::Done));
    assert!(outside(cx));
    assert_eq!(
        host.threads.get(),
        None,
        "the assistants' switch is as it was"
    );
    cx.simulate_keystrokes("enter");
    assert_eq!(step(&shell, cx), Some(Step::Done));
    assert!(host.take().is_empty(), "Next sets nothing more");
}

#[gpui::test]
fn a_way_undone_in_settings_offers_its_button_again(cx: &mut TestAppContext) {
    use super::other_apps::{self, Progress};
    use crate::agents::Client;
    let (shell, cx, _host) = first_window(cx);
    let found = vec![Client::ClaudeCode];
    let (agents, heard, _) =
        cx.update(|_, cx| crate::agents::tests::stand_in_failing(found.clone(), None, cx));
    let ways = |cx: &mut VisualTestContext| {
        agents.read_with(cx, |agents, _| {
            (
                other_apps::command(agents).progress,
                other_apps::mcp(agents).progress,
            )
        })
    };
    cx.simulate_a11y_activation();
    started(&shell, cx);
    on_to(&shell, cx, Step::OtherApps);
    for switch in [Switch::Command, Switch::Mcp] {
        shell.update(cx, |shell, cx| shell.onboarding_switch(switch, cx));
        cx.run_until_parked();
    }
    assert_eq!(ways(cx), (Progress::Done, Progress::Done));
    for client in [Client::Command, Client::ClaudeCode] {
        agents.update(cx, |agents, cx| agents.disconnect(client, cx));
        cx.run_until_parked();
    }
    assert_eq!(heard().1, [Client::Command, Client::ClaudeCode]);
    assert_eq!(
        ways(cx),
        (Progress::Off, Progress::Off),
        "both offered again"
    );
    settle(&shell, cx);
    let said = read(cx);
    for label in ["Install", "Connect"] {
        assert!(
            said.contains(&(Role::Button, label.into(), None)),
            "{label} in {said:?}"
        );
    }
    shell.update(cx, |shell, cx| shell.onboarding_switch(Switch::Command, cx));
    cx.run_until_parked();
    assert_eq!(ways(cx).0, Progress::Done, "and installed again");
}

#[gpui::test]
fn a_finished_way_ties_its_cord_and_brings_the_sidebar_card(cx: &mut TestAppContext) {
    use super::other_apps::{Arrival, Cord};
    use crate::agents::Client;
    let (shell, cx, _host) = first_window(cx);
    let found = vec![Client::ClaudeCode, Client::Codex];
    let (agents, _, _) =
        cx.update(|_, cx| crate::agents::tests::stand_in_failing(found.clone(), None, cx));
    cx.simulate_a11y_activation();
    started(&shell, cx);
    on_to(&shell, cx, Step::OtherApps);
    let picture = |cx: &mut VisualTestContext| card(&shell, cx, |o| (o.ways.cords, o.ways.card));
    let next = |cx: &mut VisualTestContext| {
        shell.update(cx, |_, cx| cx.notify());
        cx.update(|window, cx| window.simulate_next_frame(cx));
    };
    next(cx);
    assert_eq!(
        picture(cx),
        ([Cord::Faint; 2], Arrival::Outline),
        "both off"
    );
    for at in ["ways-knot", "ways-card"] {
        assert!(placed(at, cx).is_some(), "{at} is drawn before a press");
    }
    assert!(placed("bead", cx).is_none(), "no bead");
    let said = read(cx);
    assert!(
        said.iter()
            .any(|(_, name, _)| name.as_str() == other_apps_appears()),
        "the line under the card in {said:?}"
    );

    shell.update(cx, |shell, cx| shell.onboarding_switch(Switch::Command, cx));
    cx.run_until_parked();
    next(cx);
    let (cords, arrival) = picture(cx);
    assert!(matches!(cords[0], Cord::Tying(_)), "{cords:?}");
    assert_eq!(cords[1], Cord::Faint);
    assert!(matches!(arrival, Arrival::Coming(_)), "{arrival:?}");
    assert!(asks_for_frames(&shell, cx), "it plays");
    let mut beads = Vec::new();
    let mut card_tops = Vec::new();
    let play = t::WAYS_DRAW + t::WAYS_BEAD[1] + t::WAYS_DONE;
    for _ in 0..(play / 0.05).ceil() as usize + 2 {
        waited(cx, 0.05);
        next(cx);
        if let Some(bead) = placed("bead", cx) {
            beads.push(f32::from(bead.center().y));
        }
        card_tops.push(f32::from(placed("ways-card", cx).expect("the card").top()));
        if picture(cx).1 == Arrival::Here {
            break;
        }
    }
    assert!(beads.len() >= 3, "the bead ran over frames: {beads:?}");
    assert!(
        beads.windows(2).all(|two| two[1] > two[0]),
        "it runs down and on: {beads:?}"
    );
    let low = (card_tops.iter().enumerate())
        .max_by(|a, b| a.1.total_cmp(b.1))
        .map_or(0, |(at, _)| at);
    assert!(
        card_tops[low..]
            .windows(2)
            .all(|two| two[1] <= two[0] + 0.01),
        "the card rises into its place and never falls: {card_tops:?}"
    );
    assert!(
        (card_tops.last().unwrap() - card_tops[0]).abs() < 0.01,
        "and rests where its outline was: {card_tops:?}"
    );
    assert_eq!(picture(cx).1, Arrival::Here, "the card arrived");
    waited(cx, 3.);
    next(cx);
    assert_eq!(picture(cx), ([Cord::Tied, Cord::Faint], Arrival::Here));
    assert!(!asks_for_frames(&shell, cx), "still once it has played");

    shell.update(cx, |shell, cx| shell.onboarding_switch(Switch::Mcp, cx));
    cx.run_until_parked();
    next(cx);
    let (cords, arrival) = picture(cx);
    assert!(matches!(cords[1], Cord::Tying(_)), "{cords:?}");
    assert_eq!(arrival, Arrival::Here, "the card stays");
    waited(cx, 3.);
    next(cx);
    assert_eq!(picture(cx), ([Cord::Tied; 2], Arrival::Here));

    agents.update(cx, |agents, cx| agents.disconnect(Client::Command, cx));
    cx.run_until_parked();
    next(cx);
    let (cords, arrival) = picture(cx);
    assert!(matches!(cords[0], Cord::Falling(_)), "{cords:?}");
    assert_eq!(arrival, Arrival::Here, "MCP's still tied");
    for client in [Client::ClaudeCode, Client::Codex] {
        agents.update(cx, |agents, cx| agents.disconnect(client, cx));
    }
    cx.run_until_parked();
    next(cx);
    assert!(matches!(picture(cx).1, Arrival::Going(_)));
    waited(cx, 1.);
    next(cx);
    assert_eq!(picture(cx), ([Cord::Faint; 2], Arrival::Outline));
}

#[gpui::test]
fn the_other_apps_sample_is_the_sidebars_own_line(cx: &mut TestAppContext) {
    use crate::agents::Client;
    use crate::shell::task_cards::{Form, LINES};
    use crate::tokens::shell::{PLATE_INSET, SIDEBAR_WIDTH, task_card};
    let (shell, cx, _host) = first_window(cx);
    let (_agents, _, _) = cx
        .update(|_, cx| crate::agents::tests::stand_in_failing(vec![Client::ClaudeCode], None, cx));
    started(&shell, cx);
    on_to(&shell, cx, Step::OtherApps);
    let drawn = |cx: &mut VisualTestContext| {
        LINES.take();
        shell.update(cx, |_, cx| cx.notify());
        cx.update(|window, cx| window.simulate_next_frame(cx));
        LINES.take()
    };
    let name = gpui::SharedString::from(crate::agents::named(&[Client::ClaudeCode]));
    assert_eq!(
        drawn(cx),
        vec![(name.clone(), Form::Working)],
        "the line to come is the sidebar's, at work"
    );
    let line = placed("ways-card", cx).expect("the line");
    assert_eq!(f32::from(line.size.width), SIDEBAR_WIDTH - 2. * PLATE_INSET);
    assert_eq!(f32::from(line.size.height), task_card::LINE);

    shell.update(cx, |shell, cx| shell.onboarding_switch(Switch::Command, cx));
    cx.run_until_parked();
    for _ in 0..3 {
        waited(cx, 3.);
        drawn(cx);
    }
    assert_eq!(
        drawn(cx),
        vec![(name, Form::Unseen)],
        "come, it's the sidebar's line for a session done and not yet seen"
    );
}

#[gpui::test]
fn a_way_done_before_its_step_draws_still(cx: &mut TestAppContext) {
    use super::other_apps::{Arrival, Cord};
    use crate::agents::Client;
    let (shell, cx, _host) = first_window(cx);
    let (agents, _, _) = cx
        .update(|_, cx| crate::agents::tests::stand_in_failing(vec![Client::ClaudeCode], None, cx));
    agents.update(cx, |agents, cx| {
        agents.look_for_clients(cx);
        agents.connect_for_outside(&[Client::Command], cx)
    });
    cx.run_until_parked();
    started(&shell, cx);
    on_to(&shell, cx, Step::OtherApps);
    let picture = card(&shell, cx, |o| (o.ways.cords, o.ways.card));
    assert_eq!(picture, ([Cord::Tied, Cord::Faint], Arrival::Here));
    assert!(placed("bead", cx).is_none());
}

fn other_apps_appears() -> &'static str {
    super::other_apps::APPEARS
}

#[gpui::test]
fn a_way_that_fails_turns_back_off_and_says_so(cx: &mut TestAppContext) {
    use super::other_apps;
    use crate::agents::Client;
    let found = vec![Client::ClaudeCode, Client::Codex];
    let failed = |switch| match switch {
        Switch::Command => "Couldn't install the command.",
        _ => "Couldn't connect Claude Code and Codex.",
    };
    for (switch, other) in [
        (Switch::Command, Switch::Mcp),
        (Switch::Mcp, Switch::Command),
    ] {
        for other_on in [false, true] {
            let (shell, cx, _host) = first_window(cx);
            let (agents, _, fail_next) =
                cx.update(|_, cx| crate::agents::tests::stand_in_failing(found.clone(), None, cx));
            let outside =
                |cx: &mut VisualTestContext| agents.read_with(cx, |agents, _| agents.other_apps());
            started(&shell, cx);
            on_to(&shell, cx, Step::OtherApps);
            if other_on {
                shell.update(cx, |shell, cx| shell.onboarding_switch(other, cx));
                cx.run_until_parked();
                assert!(outside(cx));
            }
            fail_next(2);
            shell.update(cx, |shell, cx| shell.onboarding_switch(switch, cx));
            cx.run_until_parked();
            let way = agents.read_with(cx, |agents, _| match switch {
                Switch::Command => other_apps::command(agents),
                _ => other_apps::mcp(agents),
            });
            assert!(!way.on, "{switch:?} {other_on}");
            assert_eq!(way.progress, super::other_apps::Progress::Off);
            assert_eq!(way.small.as_ref(), failed(switch), "{switch:?} {other_on}");
            assert_eq!(outside(cx), other_on, "{switch:?}: as before the click");
        }
    }
}

#[gpui::test]
fn a_way_that_lands_for_one_app_turns_the_outside_switch_on(cx: &mut TestAppContext) {
    use super::other_apps;
    use crate::agents::Client;
    let found = vec![Client::ClaudeCode, Client::Codex];
    let (shell, cx, _host) = first_window(cx);
    let (agents, _, _) = cx.update(|_, cx| {
        crate::agents::tests::stand_in_failing(found.clone(), Some("not installed"), cx)
    });
    started(&shell, cx);
    on_to(&shell, cx, Step::OtherApps);
    shell.update(cx, |shell, cx| shell.onboarding_switch(Switch::Mcp, cx));
    cx.run_until_parked();
    let (way, outside) = agents.read_with(cx, |agents, _| {
        (other_apps::mcp(agents), agents.other_apps())
    });
    assert_eq!(way.progress, super::other_apps::Progress::Done, "Connected");
    assert_eq!(way.small.as_ref(), "Connected Codex. Claude Code failed.");
    assert!(outside);
}

#[cfg(unix)]
#[gpui::test]
fn an_import_that_needs_full_disk_access_keeps_its_step(cx: &mut TestAppContext) {
    use crate::import::Bringing;
    use crate::import::sources::{Os, Roots};
    use crate::import::tests::{Browser, let_read, safari};
    let Some(home) = safari("onboarding-access") else {
        return;
    };
    let browser = Rc::new(Browser::new(Some(Roots::under(&home, Os::Mac))));
    let (shell, cx, view) = importing_from(browser.clone(), cx);
    assert_eq!(brought(&view, cx).state, Bringing::NoAccess);
    assert!(
        read(cx).contains(&(Role::Button, "Open System Settings".into(), None)),
        "the way to System Settings"
    );
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(step(&shell, cx), Some(Step::Import), "Esc kept the step");
    assert_eq!(brought(&view, cx).state, Bringing::NoAccess, "and the wait");

    let_read(&home);
    cx.update(|_, cx| browser.activate(cx));
    cx.run_until_parked();
    assert!(matches!(brought(&view, cx).state, Bringing::Kinds(_)));
    assert_eq!(step(&shell, cx), Some(Step::Import), "it waits for Import");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(view.read_with(cx, |view, _| view.running()).is_some());
    std::fs::remove_dir_all(&home).unwrap();
}

#[cfg(unix)]
#[gpui::test]
fn skip_goes_on_from_full_disk_access(cx: &mut TestAppContext) {
    use crate::import::Bringing;
    use crate::import::sources::{Os, Roots};
    use crate::import::tests::{Browser, safari};
    let Some(home) = safari("onboarding-access-skip") else {
        return;
    };
    let browser = Rc::new(Browser::new(Some(Roots::under(&home, Os::Mac))));
    let (shell, cx, view) = importing_from(browser, cx);
    assert_eq!(brought(&view, cx).state, Bringing::NoAccess);
    click("skip", cx);
    assert_eq!(step(&shell, cx), Some(Step::Space), "Skip went on");
    std::fs::remove_dir_all(&home).unwrap();
}

#[gpui::test]
fn the_import_step_reads_the_browser_used_last_and_shows_its_kinds(cx: &mut TestAppContext) {
    use crate::import::Bringing;
    use crate::import::tests::Browser;
    let (shell, cx, view) = importing_from(Rc::new(Browser::new(None)), cx);
    let bring = brought(&view, cx);
    assert_eq!(bring.picked, Some(0), "the browser used last");
    let Bringing::Kinds(kinds) = bring.state else {
        panic!("its kinds: {:?}", bring.state);
    };
    assert!(
        !kinds.is_empty() && kinds.iter().all(|chip| chip.on && chip.count > 0),
        "{kinds:?}"
    );
    let os = card(&shell, cx, |o| o.os);
    let (title, line) = Step::Import.message(os);
    let said = read(cx);
    assert_eq!(dialogs(&said), [title.to_string()], "read by its title");
    assert_eq!(dialog_line(cx), Some(Some(line.to_string())));
    for name in ["Import", "Skip", "Back"] {
        assert!(
            said.contains(&(Role::Button, name.into(), None)),
            "{name}: {said:?}"
        );
    }
    for chip in &kinds {
        let named = (
            Role::CheckBox,
            chip.kind.label().to_string(),
            Some(Toggled::True),
        );
        assert!(said.contains(&named), "{named:?}: {said:?}");
    }
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert_eq!(step(&shell, cx), Some(Step::Import), "Esc kept the step");
    assert_eq!(chips(&view, cx), kinds, "and its kinds");
}

#[gpui::test]
fn a_chip_leaves_its_kind_out_and_with_none_on_import_does_nothing(cx: &mut TestAppContext) {
    use crate::import::tests::Browser;
    let (shell, cx, view) = importing_from(Rc::new(Browser::new(None)), cx);
    let kinds = chips(&view, cx);
    click("chip 0", cx);
    assert!(!chips(&view, cx)[0].on, "the click left it out");
    for chip in &kinds[1..] {
        view.update(cx, |view, cx| view.toggle_kind(chip.kind, cx));
    }
    assert!(chips(&view, cx).iter().all(|chip| !chip.on));
    cx.simulate_keystrokes("enter");
    click("main", cx);
    cx.run_until_parked();
    assert!(
        view.read_with(cx, |view, _| view.running()).is_none(),
        "nothing to import"
    );
    assert_eq!(step(&shell, cx), Some(Step::Import));
    click("chip 0", cx);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(view.read_with(cx, |view, _| view.running()).is_some());
}

#[gpui::test]
fn an_import_draws_each_kind_in_and_goes_on_once_all_are_here(cx: &mut TestAppContext) {
    use crate::import::Bringing;
    use crate::import::tests::Browser;
    let browser = Rc::new(Browser::new(None));
    let (shell, cx, view) = importing_from(browser.clone(), cx);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(matches!(brought(&view, cx).state, Bringing::Running { .. }));
    assert!(placed("back", cx).is_none() && placed("skip", cx).is_none());
    assert!(placed("cancel", cx).is_some(), "Cancel, while it can stop");
    cx.update(|_, cx| browser.load(cx));
    cx.run_until_parked();
    assert!(placed("cancel", cx).is_none(), "Spaces in, it can't");
    cx.update(|_, cx| browser.added(cx));
    cx.run_until_parked();
    assert_eq!(step(&shell, cx), Some(Step::Import), "the kinds draw in");
    let all_here = card(&shell, cx, |o| o.bring.all_here).expect("All here. is timed");
    let now = cx.executor().now();
    waited(
        cx,
        all_here.saturating_duration_since(now).as_secs_f32() + 0.01,
    );
    let bring = brought(&view, cx);
    let line = shell.read_with(cx, |shell, _| shell.bring_words(Some(&bring)));
    assert_eq!(line.as_deref(), Some("All here."));
    assert_eq!(
        step(&shell, cx),
        Some(Step::Import),
        "it holds on All here."
    );
    waited(cx, t::BRING_ON);
    assert_eq!(
        step(&shell, cx),
        Some(Step::Space),
        "then goes on, no favorites"
    );
}

#[gpui::test]
fn esc_or_cancel_stops_an_import_back_at_its_kinds(cx: &mut TestAppContext) {
    use crate::import::Bringing;
    use crate::import::tests::Browser;
    for how in ["escape", "cancel", "stalled"] {
        let (shell, cx, view) = importing_from(Rc::new(Browser::new(None)), cx);
        let last = chips(&view, cx).last().map(|chip| chip.kind).unwrap();
        view.update(cx, |view, cx| view.toggle_kind(last, cx));
        let picked = chips(&view, cx);
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert!(view.read_with(cx, |view, _| view.running()).is_some());
        match how {
            "cancel" => click("cancel", cx),
            "stalled" => {
                waited(cx, crate::import::STALL.as_secs_f32());
                assert!(placed("cancel", cx).is_some(), "stalled, it can stop");
                cx.simulate_keystrokes("escape");
            }
            key => cx.simulate_keystrokes(key),
        }
        cx.run_until_parked();
        assert_eq!(step(&shell, cx), Some(Step::Import), "{how}: kept the step");
        assert_eq!(
            brought(&view, cx).state,
            Bringing::Kinds(picked),
            "{how}: back at the kinds as picked"
        );
    }
}

#[gpui::test]
fn a_stalled_import_names_its_profile_on_the_step(cx: &mut TestAppContext) {
    use crate::import::Bringing;
    use crate::import::tests::Browser;
    let (shell, cx, view) = importing_from(Rc::new(Browser::new(None)), cx);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    waited(cx, crate::import::STALL.as_secs_f32());
    let bring = brought(&view, cx);
    assert!(
        matches!(
            bring.state,
            Bringing::Running {
                stalled: Some(_),
                ..
            }
        ),
        "still running, stalled"
    );
    let name = bring.browsers[bring.picked.unwrap()].0.clone();
    assert_eq!(
        super::bring::bring_held(&bring),
        Some(format!("{name} is taking too long.")),
        "in the failure's place"
    );
    assert!(!asks_for_frames(&shell, cx), "the knot stopped its lap");
    assert!(
        read(cx).contains(&(Role::Button, "Try Again".into(), None)),
        "Try Again, for a screen reader too"
    );
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |view, _| view.guide().title),
        "Here it comes.",
        "↩ tried again"
    );
    waited(cx, crate::import::STALL.as_secs_f32());
    click("try-again", cx);
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |view, _| view.guide().title),
        "Here it comes.",
        "and so did a click"
    );
    assert!(placed("cancel", cx).is_some(), "Cancel still stops it");
    assert_eq!(step(&shell, cx), Some(Step::Import));
}

#[gpui::test]
fn the_import_step_opens_with_nothing_picked(cx: &mut TestAppContext) {
    use crate::import::tests::Browser;
    let (shell, cx, view) = at_import(Rc::new(Browser::new(None)), cx);
    assert_eq!(brought(&view, cx).picked, None, "nothing is picked");
    assert!(
        placed("icon 0", cx).is_some(),
        "the browser's icon is in its cell"
    );
    assert!(
        placed("pick-a-browser", cx).is_some(),
        "the line asks for a pick in the flow's place"
    );
    assert!(
        placed("copy", cx).is_none() && placed("chip 0", cx).is_none(),
        "no flow before a pick"
    );
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert!(
        view.read_with(cx, |view, _| view.running()).is_none(),
        "Import waits for a pick"
    );
    assert_eq!(step(&shell, cx), Some(Step::Import));
    click("browser 0", cx);
    cx.run_until_parked();
    settle(&shell, cx);
    assert_eq!(brought(&view, cx).picked, Some(0), "the click picked it");
    assert!(
        placed("pick-a-browser", cx).is_none(),
        "the flow takes the line's place"
    );
    assert!(
        placed("copy", cx).is_some(),
        "its copy at the flow's left end"
    );
    assert!(placed("icon 0", cx).is_some(), "and the row keeps its own");
    assert!(placed("chip 0", cx).is_some(), "with what comes from it");
}

#[gpui::test]
fn a_browser_clicked_is_read_and_lifts_in_its_cell(cx: &mut TestAppContext) {
    use crate::import::Bringing;
    use crate::import::sources::{Os, Roots};
    use crate::import::tests::{Browser, chrome, firefox_dir, places_file, used};
    let home = chrome(
        "onboarding-two",
        &[("Default", "Me")],
        std::time::SystemTime::now(),
    );
    let firefox = home.join(".mozilla/firefox");
    firefox_dir(firefox.clone(), 60 * 60);
    let places = firefox.join("p.default/places.sqlite");
    drop(places_file(&places));
    used(&places, 60 * 60);
    let browser = Rc::new(Browser::new(Some(Roots::under(&home, Os::Linux))));
    let (shell, cx, view) = importing_from(browser, cx);
    let bring = brought(&view, cx);
    let names: Vec<&str> = (bring.browsers.iter())
        .map(|(name, _)| name.as_str())
        .collect();
    assert_eq!(names, ["Chrome", "Firefox"]);
    assert_eq!(bring.picked, Some(0));
    click("browser 1", cx);
    cx.run_until_parked();
    let bring = brought(&view, cx);
    assert_eq!(bring.picked, Some(1), "the click picked Firefox");
    assert!(
        matches!(bring.state, Bringing::Kinds(_)),
        "and read it, not {:?}",
        bring.state
    );
    let lift = card(&shell, cx, |o| o.bring.lift.map(|(at, _)| at));
    assert_eq!(lift, Some(1), "Firefox lifts");
    let [rise, height] = t::BRING_LIFT;
    let mut tops = Vec::new();
    for _ in 0..5 {
        for at in ["icon 0", "icon 1", "copy"] {
            assert!(placed(at, cx).is_some(), "{at} is drawn at every frame");
        }
        let top = |at: &str, cx: &mut VisualTestContext| f32::from(placed(at, cx).unwrap().top());
        tops.push(top("icon 0", cx) - top("icon 1", cx));
        waited(cx, rise / 4.);
        shell.update(cx, |_, cx| cx.notify());
        cx.update(|window, cx| window.simulate_next_frame(cx));
    }
    assert!(
        tops.windows(2).all(|two| two[1] >= two[0] - 0.01),
        "it rises and never falls: {tops:?}"
    );
    assert!(
        (tops.last().unwrap() - height).abs() < 0.5,
        "it rests {height} over the others: {tops:?}"
    );
    std::fs::remove_dir_all(home).unwrap();
}

#[gpui::test]
fn return_at_the_import_presses_its_button_once(cx: &mut TestAppContext) {
    use crate::import::tests::Browser;
    let (shell, cx, view) = importing_from(Rc::new(Browser::new(None)), cx);
    assert_eq!(keyed(cx), Some((Role::Button, "Import".into())));
    press("enter", cx);
    assert!(
        view.read_with(cx, |view, _| view.running()).is_some(),
        "↩ imports"
    );
    assert!(placed("main", cx).is_none(), "nothing left for ↩ to press");
    assert_eq!(step(&shell, cx), Some(Step::Import));
}

#[derive(Clone, Copy)]
enum Press {
    Return,
    Click,
}

fn imports_open_tabs_on(press: Press, cx: &mut TestAppContext) {
    use crate::import::sources::{Os, Roots};
    use crate::import::tests::{Browser, chrome};
    let name = match press {
        Press::Return => "onboarding-tabs-return",
        Press::Click => "onboarding-tabs-click",
    };
    let home = chrome(name, &[("Default", "Me")], std::time::SystemTime::now());
    let browser = Rc::new(Browser::new(Some(Roots::under(&home, Os::Linux))));
    let (shell, cx, _) = importing_from(browser.clone(), cx);
    let weak = shell.downgrade();
    browser.reads_shell(move |cx| {
        if let Some(shell) = weak.upgrade() {
            shell.read(cx);
        }
    });
    match press {
        Press::Return => cx.simulate_keystrokes("enter"),
        Press::Click => click("main", cx),
    }
    cx.run_until_parked();
    assert_eq!(
        browser.today(),
        ["https://open.example.com/"],
        "the open tab wasn't placed"
    );
    brought_in(&browser, cx);
    waited(cx, 10.);
    assert_ne!(step(&shell, cx), Some(Step::Import), "all here, it went on");
    std::fs::remove_dir_all(home).unwrap();
}

#[gpui::test]
fn return_imports_open_tabs(cx: &mut TestAppContext) {
    imports_open_tabs_on(Press::Return, cx);
}

#[gpui::test]
fn the_button_imports_open_tabs(cx: &mut TestAppContext) {
    imports_open_tabs_on(Press::Click, cx);
}

#[gpui::test]
fn back_leaves_the_import_keeping_its_picks(cx: &mut TestAppContext) {
    use crate::import::tests::Browser;
    let (shell, cx, view) = importing_from(Rc::new(Browser::new(None)), cx);
    click("chip 0", cx);
    let picked = chips(&view, cx);
    click("back", cx);
    assert_eq!(step(&shell, cx), Some(Step::Account), "the step before");
    settle(&shell, cx);
    click("not-now", cx);
    settle(&shell, cx);
    assert_eq!(step(&shell, cx), Some(Step::Import));
    assert_eq!(chips(&view, cx), picked, "Back kept the picks");
}

fn card_lines(
    shell: &Entity<Shell>,
    agents: &Entity<crate::agents::Agents>,
    cx: &mut VisualTestContext,
) -> [String; 2] {
    use crate::agents::runner::Cli;
    let pressed = shell.read_with(cx, |shell, _| {
        (shell.onboarding.as_ref()).map_or(Vec::new(), |o| o.pressed.clone())
    });
    agents.read_with(cx, |agents, _| {
        Cli::ALL.map(|cli| super::card_row(agents, cli, pressed.contains(&cli)).line)
    })
}

#[gpui::test]
fn the_assistant_step_runs_nothing_as_it_shows(cx: &mut TestAppContext) {
    use crate::agents::ready::{Found, Ready};
    use crate::agents::runner::Cli;
    let (shell, cx, host) = first_window(cx);
    host.threads.set(Some(true));
    let signed_out = Found {
        ready: Ready::SignedOut,
        ..Default::default()
    };
    let (agents, looks) =
        cx.update(|_, cx| crate::agents::tests::stand_in(vec![(Cli::Claude, signed_out)], cx));
    agents.update(cx, |agents, cx| agents.set_threads(true, cx));
    let found =
        |cx: &mut VisualTestContext| agents.read_with(cx, |agents, _| agents.found(Cli::Claude));

    started(&shell, cx);
    assert_eq!(step(&shell, cx), Some(Step::Assistant));
    later(&shell, cx, 5.);
    assert_eq!(looks(), 0, "nothing looked as the step showed or stood");
    assert_eq!(found(cx), Ready::Unknown);
    assert_eq!(
        card_lines(&shell, &agents, cx),
        ["Your Claude plan", "Your ChatGPT plan"]
    );
    shell.update(cx, |shell, _| shell.onboarding = None);
    started(&shell, cx);
    later(&shell, cx, 5.);
    assert_eq!(looks(), 0, "nor as it showed again");
    assert_eq!(found(cx), Ready::Unknown);

    shell.update(cx, |shell, cx| shell.onboarding_sign_in(Cli::Claude, cx));
    cx.run_until_parked();
    assert_eq!(found(cx), Ready::SignedOut, "the press looked for Claude");
    let lines = card_lines(&shell, &agents, cx);
    assert_ne!(
        lines[0], "Your Claude plan",
        "Claude's row says what the press learned"
    );
    assert_eq!(lines[1], "Your ChatGPT plan", "ChatGPT's row is as it was");
}

#[gpui::test]
fn a_new_profiles_assistants_are_not_checking(cx: &mut TestAppContext) {
    let (shell, cx, host) = first_window(cx);
    host.threads.set(Some(false));
    let (agents, looks) = cx.update(|_, cx| crate::agents::tests::stand_in(Vec::new(), cx));
    cx.simulate_a11y_activation();
    started(&shell, cx);
    assert_eq!(step(&shell, cx), Some(Step::Assistant));
    settle(&shell, cx);
    assert_eq!(
        card_lines(&shell, &agents, cx),
        ["Your Claude plan", "Your ChatGPT plan"]
    );
    let said = read(cx);
    let sign_ins =
        (said.iter()).filter(|(role, name, _)| *role == Role::Button && name == "Sign In");
    assert_eq!(sign_ins.count(), 2, "a Sign In on each row in {said:?}");
    assert!(!said.iter().any(|(_, name, _)| name == "Checking…"));
    assert_eq!(looks(), 0, "nothing looked");
}

#[gpui::test]
fn the_assistants_names_are_whole_beside_or_over_their_buttons(cx: &mut TestAppContext) {
    use crate::agents::ready::{Found, Ready};
    use crate::agents::runner::Cli;
    use crate::tokens::settings::{
        CONTROL_GAP, END_GAP, GLYPH_PLATE, GLYPH_PLATE_GAP, PADDING, ROW_X,
    };
    let (shell, cx, host) = first_window(cx);
    host.threads.set(Some(true));
    let signed_out = Found {
        ready: Ready::SignedOut,
        ..Default::default()
    };
    let (agents, _) =
        cx.update(|_, cx| crate::agents::tests::stand_in(vec![(Cli::Claude, signed_out)], cx));
    agents.update(cx, |agents, cx| agents.set_threads(true, cx));
    cx.simulate_a11y_activation();
    started(&shell, cx);
    assert_eq!(step(&shell, cx), Some(Step::Assistant));
    settle(&shell, cx);
    assert_eq!(
        card_lines(&shell, &agents, cx),
        ["Your Claude plan", "Your ChatGPT plan"]
    );

    let scale = cx.update(|window, _| window.scale_factor());
    let tree = cx.a11y_tree().expect("GPUI built a tree");
    let button = |label: &str, row: &gpui::Bounds<gpui::Pixels>| {
        let (top, bottom) = (f32::from(row.top()), f32::from(row.bottom()));
        let bounds = (tree.nodes.iter())
            .map(|(_, node)| node)
            .filter(|node| node.role() == Role::Button && node.label() == Some(label))
            .filter_map(|node| node.bounds())
            .find(|bounds| (top..bottom).contains(&(bounds.y0 as f32 / scale)))
            .unwrap_or_else(|| panic!("no {label} button in {row:?}"));
        (bounds.x0 as f32 / scale, bounds.y0 as f32 / scale)
    };
    let system = cx.update(|_, cx| gpui::WindowTextSystem::new(cx.text_system().clone()));
    for (row, name, offer) in [
        ("claude", "Claude", "Sign In"),
        ("codex", "ChatGPT", "Sign In"),
    ] {
        let row = placed(row, cx).unwrap_or_else(|| panic!("{name}'s row wasn't drawn"));
        let whole = crate::tooltip::text_width(
            &name.into(),
            crate::tokens::text::BODY,
            gpui::FontWeight::MEDIUM,
            &system,
        );
        let name_left = f32::from(row.left()) + ROW_X + GLYPH_PLATE + GLYPH_PLATE_GAP;
        let (left, top) = button(offer, &row);
        let beside = left + 0.5 >= name_left + whole + END_GAP;
        let under = top + 0.5 >= f32::from(row.top()) + PADDING + GLYPH_PLATE + CONTROL_GAP;
        assert!(
            beside || under,
            "{offer} at ({left}, {top}) cuts {name}, {whole} wide from {name_left}, in its row at \
             {row:?}"
        );
    }
}

#[test]
fn the_assistants_rows_say_the_cards_words_in_each_state() {
    use crate::agents::ready::Ready;
    use crate::agents::sign_in::{Row, shown};
    let card = |cli, ready, plan, row: Row, learned| {
        let said = super::card_words(cli, shown(cli, ready, plan, &row), learned);
        (said.line, said.offer)
    };
    let said = |line: &str, offer| (line.to_string(), offer);
    for (cli, plan) in [
        (Cli::Claude, "Your Claude plan"),
        (Cli::Codex, "Your ChatGPT plan"),
    ] {
        for ready in [Ready::Unknown, Ready::NotFound, Ready::SignedOut] {
            let before = card(cli, ready, None, Row::Idle, false);
            assert_eq!(before, said(plan, Offer::SignIn), "{cli:?} before a press");
        }
        let missing = card(cli, Ready::NotFound, None, Row::Idle, true);
        match cli {
            Cli::Claude => assert_eq!(
                missing,
                said("Installs Anthropic's Claude Code", Offer::Install)
            ),
            Cli::Codex => assert_eq!(missing, said(plan, Offer::Get), "Codex missing"),
        }
        let signed_in = card(cli, Ready::SignedIn, Some("Plus"), Row::Idle, true);
        assert_eq!(signed_in, said(plan, Offer::SignedIn), "{cli:?} signed in");
        for row in [Row::Failed(None), Row::Failed(Some("said".into()))] {
            let failed = card(cli, Ready::SignedOut, None, row, true);
            assert_eq!(failed, said("Sign-in didn't finish.", Offer::TryAgain));
        }
    }
    assert_eq!(
        card(Cli::Claude, Ready::SignedOut, None, Row::SigningIn, true),
        said("Finish in your browser.", Offer::Cancel),
        "Claude's sign-in is in the computer's browser"
    );
    assert_eq!(
        card(Cli::Codex, Ready::SignedOut, None, Row::SigningIn, true),
        said("Finish in the new window.", Offer::Cancel),
        "ChatGPT's is in a window here"
    );
    let claude = Cli::Claude;
    assert_eq!(
        card(claude, Ready::NotFound, None, Row::Installing, true),
        said("Installing Claude Code", Offer::Cancel)
    );
    let offline = Row::InstallFailed(Some(crate::agents::install::OFFLINE.into()));
    assert_eq!(
        card(claude, Ready::NotFound, None, offline, true),
        said("You're offline.", Offer::TryInstall)
    );
    let failed = card(
        claude,
        Ready::NotFound,
        None,
        Row::InstallFailed(None),
        true,
    );
    assert_eq!(
        failed,
        said("Couldn't install Claude Code.", Offer::TryInstall)
    );
}

#[gpui::test]
fn a_missing_claude_code_installs_only_on_its_own_press(cx: &mut TestAppContext) {
    use crate::agents::ready::Ready;
    let (shell, cx, host) = first_window(cx);
    host.threads.set(Some(true));
    let (agents, installs) =
        cx.update(|_, cx| crate::agents::tests::stand_in_installs(Vec::new(), cx));
    agents.update(cx, |agents, cx| agents.set_threads(true, cx));
    started(&shell, cx);
    assert_eq!(step(&shell, cx), Some(Step::Assistant));

    shell.update(cx, |shell, cx| shell.onboarding_sign_in(Cli::Claude, cx));
    cx.run_until_parked();
    let found = agents.read_with(cx, |agents, _| agents.found(Cli::Claude));
    assert_eq!(found, Ready::NotFound, "the press looked for Claude");
    assert!(installs().is_empty(), "the look installed nothing");
    assert_eq!(
        card_lines(&shell, &agents, cx)[0],
        "Installs Anthropic's Claude Code"
    );

    shell.update(cx, |shell, cx| shell.onboarding_sign_in(Cli::Claude, cx));
    cx.run_until_parked();
    assert_eq!(installs(), [Cli::Claude]);
    assert_eq!(card_lines(&shell, &agents, cx)[0], "Installing Claude Code");
}

#[gpui::test]
fn an_assistants_row_is_as_tall_in_each_state(cx: &mut TestAppContext) {
    use crate::agents::ready::Ready;
    use crate::agents::sign_in::{Row, shown};
    let (shell, cx, host) = first_window(cx);
    host.threads.set(Some(true));
    started(&shell, cx);
    assert_eq!(step(&shell, cx), Some(Step::Assistant));
    let states = [
        ("at the start", Ready::SignedOut, None, Row::Idle),
        ("waiting", Ready::SignedOut, None, Row::SigningIn),
        ("signed in", Ready::SignedIn, Some("Plus"), Row::Idle),
        ("failed", Ready::SignedOut, None, Row::Failed(None)),
    ];
    for cli in Cli::ALL {
        let mut heights = Vec::new();
        for (state, ready, plan, row) in &states {
            let rows = vec![(cli, shown(cli, *ready, *plan, row))];
            shell.update(cx, |shell, cx| shell.onboarding_show_assistants(rows, cx));
            settle(&shell, cx);
            let drawn = placed(cli.id(), cx)
                .unwrap_or_else(|| panic!("{cli:?}'s row wasn't drawn {state}"));
            heights.push((*state, f32::from(drawn.size.height)));
        }
        let first = heights[0].1;
        assert!(
            heights
                .iter()
                .all(|&(_, height)| (height - first).abs() < 0.5),
            "{cli:?}'s row changes height between its states: {heights:?}"
        );
    }
}

#[gpui::test]
fn a_cut_line_keeps_the_rows_height_and_is_read_whole(cx: &mut TestAppContext) {
    let (shell, cx, host) = first_window(cx);
    host.threads.set(Some(true));
    cx.simulate_a11y_activation();
    started(&shell, cx);
    assert_eq!(step(&shell, cx), Some(Step::Assistant));
    let show = |shell: &Entity<Shell>, cx: &mut VisualTestContext, line: &str, offer| {
        let rows = vec![(
            Cli::Claude,
            Shown {
                line: line.into(),
                offer,
            },
        )];
        shell.update(cx, |shell, cx| shell.onboarding_show_assistants(rows, cx));
        settle(shell, cx);
        placed("claude", cx)
            .expect("Claude's row is drawn")
            .size
            .height
    };
    let rest = show(&shell, cx, "", Offer::SignIn);
    let long = "Finish signing in to your Claude plan in the browser window that opened just now.";
    assert_eq!(
        show(&shell, cx, long, Offer::Cancel),
        rest,
        "the cut row's height"
    );
    let read = |cx: &mut VisualTestContext| {
        let said = read(cx).into_iter();
        let labels = said.filter(|(role, ..)| *role == Role::Label);
        labels.map(|(_, name, _)| name).collect::<Vec<_>>()
    };
    let said = read(cx);
    assert!(
        said.iter().any(|name| name == long),
        "the whole line in {said:?}"
    );

    let rows = Cli::ALL.map(|cli| {
        let waiting = crate::agents::sign_in::Row::SigningIn;
        let ready = crate::agents::ready::Ready::SignedOut;
        (
            cli,
            crate::agents::sign_in::shown(cli, ready, None, &waiting),
        )
    });
    shell.update(cx, |shell, cx| {
        shell.onboarding_show_assistants(rows.to_vec(), cx)
    });
    settle(&shell, cx);
    let said = read(cx);
    for line in [
        crate::agents::sign_in::CLAUDE_WAITING,
        crate::agents::sign_in::CHATGPT_WAITING,
    ] {
        assert!(said.iter().any(|name| name == line), "{line} in {said:?}");
    }
}

#[gpui::test]
fn a_signed_in_row_has_its_disc_alone(cx: &mut TestAppContext) {
    use crate::agents::ready::{Found, Ready};
    let (shell, cx, host) = first_window(cx);
    host.threads.set(Some(true));
    let signed_in = Found {
        ready: Ready::SignedIn,
        ..Default::default()
    };
    let (agents, _) =
        cx.update(|_, cx| crate::agents::tests::stand_in(vec![(Cli::Claude, signed_in)], cx));
    agents.update(cx, |agents, cx| agents.set_threads(true, cx));
    cx.simulate_a11y_activation();
    started(&shell, cx);
    assert_eq!(step(&shell, cx), Some(Step::Assistant));
    settle(&shell, cx);
    assert!(
        placed("just-the-browser", cx).is_some(),
        "nobody is signed in yet"
    );

    shell.update(cx, |shell, cx| shell.onboarding_sign_in(Cli::Claude, cx));
    cx.run_until_parked();
    settle(&shell, cx);
    let found = agents.read_with(cx, |agents, _| agents.found(Cli::Claude));
    assert_eq!(found, Ready::SignedIn, "the press looked for Claude");
    assert_eq!(
        card_lines(&shell, &agents, cx),
        ["Your Claude plan", "Your ChatGPT plan"]
    );
    let said = read(cx);
    let named = |name: &str| said.iter().any(|(_, said, _)| said == name);
    assert!(!named("Claude options"), "no ⋯ in {said:?}");
    assert!(
        !said.iter().any(|(_, name, _)| name.ends_with(" options")),
        "no row has a ⋯ in {said:?}"
    );
    assert!(
        !said
            .iter()
            .any(|(_, name, _)| name.starts_with("Run threads with")),
        "no mark in {said:?}"
    );
    assert!(placed("just-the-browser", cx).is_none());
    assert!(placed("main", cx).is_some(), "Next");
    host.take();
    cx.simulate_keystrokes("enter");
    settle(&shell, cx);
    assert!(
        !host.take().iter().any(|call| call == "agents settings"),
        "first run opened Settings"
    );
}

mod exit;

fn synced_google(cx: &mut VisualTestContext, status: Status, google: bool) {
    let state = State {
        status,
        server: SERVER.into(),
        default_server: true,
        google,
        ..State::default()
    };
    cx.update(|_, cx| cx.set_global(account::Synced(state)));
    cx.run_until_parked();
}

#[gpui::test]
fn the_welcome_offers_google_only_when_the_server_does(cx: &mut TestAppContext) {
    let (shell, cx, host) = first_window(cx);
    host.sync_server.set(true);
    synced_google(cx, Status::SignedOut, false);
    started(&shell, cx);
    assert!(placed("main", cx).is_some());
    assert!(placed("google", cx).is_none(), "no Google from this server");
    shell.update(cx, |shell, _| shell.onboarding = None);

    synced_google(cx, Status::SignedOut, true);
    cx.simulate_a11y_activation();
    started(&shell, cx);
    let (main, google) = (placed("main", cx).unwrap(), placed("google", cx).unwrap());
    assert!(google.top() > main.bottom(), "under Continue");
    assert_eq!(google.size, main.size, "the same size");
    tabbed_to(Role::Button, "Continue", cx);
    cx.simulate_keystrokes("tab");
    assert_eq!(keyed(cx), Some((Role::Button, account::GOOGLE.to_string())));
    cx.simulate_keystrokes("tab");
    assert_eq!(keyed(cx), Some((Role::Button, "Not Now".to_string())));

    account_calls(&host);
    click("google", cx);
    assert_eq!(account_calls(&host), ["sign in google"]);
    synced_google(cx, Status::SigningIn, true);
    assert_eq!(welcome(&shell, cx), super::Welcome::SigningIn);
    assert!(
        placed("google", cx).is_none(),
        "Cancel alone while it waits"
    );
}

#[gpui::test]
fn a_google_sign_in_that_didnt_finish_brings_the_form_back(cx: &mut TestAppContext) {
    let (shell, cx, host) = first_window(cx);
    host.sync_server.set(true);
    synced_google(cx, Status::SignedOut, true);
    cx.simulate_a11y_activation();
    started(&shell, cx);
    click("google", cx);
    synced_google(cx, Status::SigningIn, true);
    synced_google(cx, Status::SignedOut, true);
    assert_eq!(welcome(&shell, cx), super::Welcome::Form);
    let unfinished = shell.read_with(cx, |shell, cx| {
        (shell.account_view()).is_some_and(|view| view.read(cx).google_unfinished())
    });
    assert!(unfinished, "the form says Google's sign-in didn't finish");
    assert!(placed("google", cx).is_some(), "it can be tried again");
    account_calls(&host);
    click("not-now", cx);
    assert!(account_calls(&host).is_empty(), "nothing to stop");
    assert_eq!(step(&shell, cx), Some(Step::Import));
}

#[gpui::test]
fn the_moves_welcome_counts_only_what_the_user_kept(cx: &mut TestAppContext) {
    let (shell, cx, _host) = first_window(cx);
    let extension = |id: &str, removable: bool| crate::shell::Extension {
        id: id.to_string().into(),
        name: id.to_string().into(),
        enabled: true,
        pinned: false,
        options: "".into(),
        commands: Vec::new(),
        removable,
        incognito: false,
        crashed: false,
    };
    shell.update(cx, |shell, cx| {
        let space = |id: u64, agent: &str| {
            let name = format!("Space {id}");
            (
                id,
                name.into(),
                None,
                0,
                "".into(),
                agent.to_string().into(),
                "".into(),
            )
        };
        shell.set_spaces(
            vec![space(1, ""), space(2, ""), space(3, "Claude Code")],
            cx,
        );
        let mut folders = Folders::default();
        folders.folders.insert(20, ("Work".into(), true));
        folders.parents.insert(11, 20);
        shell.set_tabs(1, vec![10, 20, 11], vec![1], Vec::new(), folders, cx);
        shell.set_tabs(2, vec![12], Vec::new(), Vec::new(), Folders::default(), cx);
        shell.set_tabs(3, vec![13], Vec::new(), Vec::new(), Folders::default(), cx);
        let profile = vec![extension("a", true), extension("blocker", false)];
        shell.set_extensions(0, profile, cx);
        shell.set_extensions(1, vec![extension("a", true)], cx);
    });
    let kept = shell.update(cx, |shell, cx| shell.kept(cx));
    let words = super::moved::chips(kept);
    assert_eq!(
        words,
        ["2 Spaces", "3 pinned tabs", "1 extension", "History"],
        "signed out, so no Sync; {kept:?}"
    );
    cx.update(|_, cx| {
        cx.set_global(account::Synced(State {
            status: Status::On,
            ..State::default()
        }))
    });
    let kept = shell.update(cx, |shell, cx| shell.kept(cx));
    assert!(kept.sync, "sync is on, so its chip shows");
}

fn foot_ends(
    cx: &mut VisualTestContext,
) -> Option<(
    gpui::Bounds<gpui::Pixels>,
    gpui::Bounds<gpui::Pixels>,
    gpui::Bounds<gpui::Pixels>,
)> {
    let back = placed("back", cx)?;
    let across = ["just-the-browser", "main", "cancel"]
        .into_iter()
        .find_map(|name| placed(name, cx))?;
    Some((back, across, placed("progress", cx)?))
}

#[gpui::test]
fn the_foots_plates_sit_alike_and_the_knot_between_them(cx: &mut TestAppContext) {
    let near = |a: f32, b: f32, what: &str| assert!((a - b).abs() <= 1., "{what}: {a} against {b}");
    let (shell, cx, host) = first_window(cx);
    host.threads.set(Some(false));
    cx.update(|_, cx| crate::agents::tests::stand_in(Vec::new(), cx));
    started(&shell, cx);
    let viewport = cx.update(|window, _| window.viewport_size());
    let card = placed("card", cx).expect("the card is drawn");
    near(
        f32::from(card.center().x),
        f32::from(viewport.width) / 2.,
        "the card across its window",
    );
    near(
        f32::from(card.center().y),
        f32::from(viewport.height) / 2.,
        "the card down its window",
    );
    let mut measured = Vec::new();
    for _ in 0..8 {
        let Some(at) = step(&shell, cx).filter(|&step| step != Step::Done) else {
            break;
        };
        if let Some((back, across, knot)) = foot_ends(cx) {
            let (start, end) = super::card::foot_span(at);
            let left = f32::from(back.left()) - f32::from(card.left());
            let right = f32::from(across.right()) - f32::from(card.left());
            near(left, start, &format!("{at:?}'s Back from its edge"));
            near(end, right, &format!("{at:?}'s button from its edge"));
            if !at.split() {
                near(left, t::WIDTH - right, &format!("{at:?}'s two insets"));
                near(
                    left,
                    t::FOOT_SIDE,
                    &format!("{at:?}'s inset is the padding"),
                );
            }
            near(
                f32::from(back.size.height),
                f32::from(across.size.height),
                &format!("{at:?}'s plates' heights"),
            );
            near(
                f32::from(knot.center().x),
                (f32::from(back.left()) + f32::from(across.right())) / 2.,
                &format!("{at:?}'s knot between them"),
            );
            measured.push(at);
        }
        match at {
            Step::Assistant => click("just-the-browser", cx),
            Step::Import if placed("skip", cx).is_some() => click("skip", cx),
            _ => cx.simulate_keystrokes("enter"),
        }
        settle(&shell, cx);
    }
    assert!(
        measured.contains(&Step::Import) && measured.contains(&Step::Space),
        "a centred step and a split one were measured: {measured:?}"
    );
    shell.update(cx, |shell, _| shell.onboarding = None);
    moved(&shell, cx);
    click("main", cx);
    settle(&shell, cx);
    assert_eq!(step(&shell, cx), Some(Step::Assistant));
    let (back, across, knot) = foot_ends(cx).expect("Back and Just the Browser");
    let card = placed("card", cx).expect("the card is drawn");
    let left = f32::from(back.left()) - f32::from(card.left());
    let right = f32::from(card.right()) - f32::from(across.right());
    near(left, t::FOOT_SIDE, "Back's inset");
    near(right, t::FOOT_SIDE, "Just the Browser's inset");
    near(
        f32::from(back.size.height),
        f32::from(across.size.height),
        "their heights",
    );
    near(
        f32::from(knot.center().x),
        f32::from(card.center().x),
        "the knot between them",
    );
}

#[gpui::test]
fn the_main_button_sits_in_one_place_on_every_step(cx: &mut TestAppContext) {
    use crate::agents::Client;
    let near = |a: f32, b: f32, what: &str| assert!((a - b).abs() <= 1., "{what}: {a} against {b}");
    let mut frames: Vec<(Step, gpui::Bounds<gpui::Pixels>)> = Vec::new();
    let mut measure = |shell: &Entity<Shell>, cx: &mut VisualTestContext| {
        for _ in 0..12 {
            let Some(at) = step(shell, cx) else {
                break;
            };
            let card = placed("card", cx).expect("the card is drawn");
            if let Some(main) = placed("main", cx) {
                let mut main = main;
                main.origin -= card.origin;
                frames.push((at, main));
            }
            if at == Step::Done {
                break;
            }
            match at {
                Step::Account => click("not-now", cx),
                Step::Assistant => click("just-the-browser", cx),
                Step::Import if placed("skip", cx).is_some() => click("skip", cx),
                Step::Reconnect => click("main", cx),
                _ => cx.simulate_keystrokes("enter"),
            }
            settle(shell, cx);
        }
    };
    let (shell, cx, host) = first_window(cx);
    host.threads.set(Some(false));
    cx.update(|_, cx| crate::agents::tests::stand_in(Vec::new(), cx));
    started(&shell, cx);
    measure(&shell, cx);
    let (shell, cx, host) = first_window(cx);
    host.threads.set(Some(false));
    let (agents, _) = cx.update(|_, cx| {
        crate::agents::tests::stand_in_with(Vec::new(), vec![Client::ClaudeCode], cx)
    });
    let saved = format!(
        r#"{{ "agents": [{{ "client": "{}", "token": "before" }}] }}"#,
        Client::ClaudeCode.id()
    );
    agents.update(cx, |agents, cx| agents.load(&saved, cx));
    moved(&shell, cx);
    measure(&shell, cx);
    let steps: Vec<Step> = frames.iter().map(|(step, _)| *step).collect();
    for needed in [Step::Moved, Step::Reconnect, Step::Done, Step::Space] {
        assert!(
            steps.contains(&needed),
            "{needed:?} was measured: {steps:?}"
        );
    }
    let line = f32::from(frames[0].1.center().y);
    for (step, main) in &frames {
        let (_, end) = super::card::foot_span(*step);
        near(
            f32::from(main.right()),
            end,
            &format!("{step:?}'s button at its foot's end"),
        );
        near(
            f32::from(main.center().y),
            line,
            &format!("{step:?}'s button on the foot's line"),
        );
    }
    let of = |wanted: Step| frames.iter().find(|(step, _)| *step == wanted).unwrap().1;
    assert_eq!(
        of(Step::Done),
        of(Step::Reconnect),
        "Start Browsing, the same frame"
    );
}

fn picture_at(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    seconds: f32,
) -> super::moved::Drawn {
    shell.update(cx, |shell, cx| {
        let onboarding = shell.onboarding.as_mut().expect("the card shows");
        let now = onboarding.clock.now();
        onboarding.since = now - Duration::from_secs_f32(t::STEP_FADE + seconds);
        cx.notify();
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.simulate_next_frame(cx));
    cx.run_until_parked();
    super::moved::DRAWN.with_borrow(Clone::clone)
}

fn rich(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    shell.update(cx, |shell, cx| {
        let space = |id: u64, agent: &str| {
            let name = format!("Space {id}");
            let agent = agent.to_string();
            (
                id,
                name.into(),
                Some(0x3366cc * id as u32 % 0xffffff),
                0,
                "".into(),
                agent.into(),
                "".into(),
            )
        };
        shell.set_spaces(
            vec![
                space(1, ""),
                space(2, ""),
                space(3, ""),
                space(4, "Claude Code"),
            ],
            cx,
        );
        shell.set_tabs(1, Vec::new(), vec![1], Vec::new(), Folders::default(), cx);
        shell.set_tabs(
            2,
            vec![10, 11],
            vec![12, 13],
            Vec::new(),
            Folders::default(),
            cx,
        );
        shell.set_tabs(4, vec![14], Vec::new(), Vec::new(), Folders::default(), cx);
        for (tab, title) in [(10, "Mail"), (11, "Calendar"), (12, "Notes"), (13, "Plans")] {
            shell.set_title(tab, title.into(), cx);
        }
    });
}

#[gpui::test]
fn the_moves_chips_count_every_space_and_its_picture_the_front_one(cx: &mut TestAppContext) {
    let (shell, cx, _host) = first_window(cx);
    rich(&shell, cx);
    shell.update(cx, |shell, cx| {
        let folders = Folders {
            folders: [(20, ("Docs".into(), true))].into(),
            parents: [(21, 20)].into(),
            ..Default::default()
        };
        shell.set_tabs(
            2,
            vec![10, 20, 21, 11],
            vec![12, 13],
            Vec::new(),
            folders,
            cx,
        );
        shell.set_tabs(3, vec![15], Vec::new(), Vec::new(), Folders::default(), cx);
        shell.set_title(21, "Hacker News".into(), cx);
        shell.set_favorites(vec![(30, 0), (31, 0), (32, 0)], cx);
    });
    moved(&shell, cx);
    let drawn = picture_at(&shell, cx, 0.);
    let words: Vec<&str> = drawn
        .chips
        .iter()
        .map(|(words, _)| words.as_str())
        .collect();
    assert_eq!(
        words[..2],
        ["3 Spaces", "4 pinned tabs"],
        "every Space of the user's, not the agent's"
    );
    let spaces: Vec<u64> = drawn.spaces.iter().map(|(space, _)| *space).collect();
    assert_eq!(spaces, [1, 2], "the next Space behind the front one");
    assert_eq!(drawn.pinned, 3, "the front Space's pinned tabs only");
    assert_eq!(drawn.folders, ["Docs"], "the folder they're in");
    let favorites = shell.read_with(cx, |shell, _| shell.favorites.len());
    assert_eq!(drawn.tiles.len(), favorites, "every favourite");
    let rows: Vec<&str> = drawn.rows.iter().map(|(title, _)| title.as_ref()).collect();
    assert_eq!(
        rows[..3],
        ["Mail", "Hacker News", "Calendar"],
        "in the sidebar's order"
    );
}

#[gpui::test]
fn the_moves_back_sheet_is_a_strip_above_the_front_window(cx: &mut TestAppContext) {
    let (shell, cx, _host) = first_window(cx);
    moved(&shell, cx);
    assert!(picture_at(&shell, cx, 0.).sheets.is_empty(), "one Space");
    shell.update(cx, |shell, _| shell.onboarding = None);
    rich(&shell, cx);
    moved(&shell, cx);
    let drawn = picture_at(&shell, cx, 0.);
    let [inset, _, _] = t::SPACE_PIECE;
    let [_, side, rise] = t::MOVED_SHEETS;
    assert_eq!([side, rise], [8., 8.]);
    let [left, top, right] = match drawn.sheets[..] {
        [(1, frame)] => frame,
        ref other => panic!("exactly one sheet, the next Space's: {other:?}"),
    };
    assert_eq!(left, inset + 8., "8 pt in at the left");
    assert_eq!(right, 8., "8 pt in at the right");
    assert_eq!(top, inset - 8., "8 pt above the front's top");
    assert!(left > inset, "nothing of it shows left of the front");
    let colour = |space| shell.read_with(cx, |shell, _| shell.space_swatch(space).from);
    assert_ne!(colour(1), colour(2), "its own colour, not the front's");
}

#[gpui::test]
fn the_moves_picture_plays_once_and_holds(cx: &mut TestAppContext) {
    let (shell, cx, _host) = first_window(cx);
    rich(&shell, cx);
    moved(&shell, cx);
    let finished = shell.read_with(cx, |shell, _| {
        shell.moved_picture_parts().unwrap().finished_at()
    });
    let level = |drawn: &super::moved::Drawn| {
        let parts = drawn.spaces.iter().chain(&drawn.tiles).map(|(_, at)| *at);
        let rows = drawn.rows.iter().map(|(_, at)| *at);
        parts.chain(rows).chain([drawn.knot]).collect::<Vec<f32>>()
    };
    picture_at(&shell, cx, finished / 2.);
    assert!(
        asks_for_frames(&shell, cx),
        "it plays on frames as it arrives"
    );
    let mut last = level(&picture_at(&shell, cx, 0.));
    for index in 1..=80 {
        let at = 4. * finished * index as f32 / 80.;
        let now = level(&picture_at(&shell, cx, at));
        assert!(
            now.iter().zip(&last).all(|(now, before)| now >= before),
            "nothing goes back, at {at}: {now:?} after {last:?}"
        );
        if at >= finished {
            assert!(now.iter().all(|&at| at == 1.), "finished at {at}: {now:?}");
        }
        last = now;
    }
    picture_at(&shell, cx, finished + 60.);
    assert!(
        !asks_for_frames(&shell, cx),
        "finished, it holds without a frame"
    );
    assert!(
        level(&picture_at(&shell, cx, finished + 600.))
            .iter()
            .all(|&at| at == 1.)
    );
}

#[gpui::test]
fn the_moves_picture_names_its_space_only_where_the_sidebar_does(cx: &mut TestAppContext) {
    let (shell, cx, _host) = first_window(cx);
    moved(&shell, cx);
    let lone = picture_at(&shell, cx, 0.);
    assert!(shell.read_with(cx, |shell, _| shell.name_row_hidden()));
    assert_eq!(lone.name, None, "one Space: no name, as the sidebar");
    shell.update(cx, |shell, _| shell.onboarding = None);
    rich(&shell, cx);
    moved(&shell, cx);
    let many = picture_at(&shell, cx, 0.);
    assert!(!shell.read_with(cx, |shell, _| shell.name_row_hidden()));
    assert_eq!(many.name.as_deref(), Some("Space 2"));
}

#[gpui::test]
fn the_moves_welcome_fills_its_picture_even_for_an_almost_empty_profile(cx: &mut TestAppContext) {
    let (shell, cx, _host) = first_window(cx);
    shell.update(cx, |shell, cx| {
        shell.set_title(1, "Island Ferries".into(), cx)
    });
    moved(&shell, cx);
    assert_eq!(step(&shell, cx), Some(Step::Moved));
    let at_start = picture_at(&shell, cx, 0.);
    assert_eq!(at_start.spaces, [(1, 0.)], "its Space is about to arrive");
    let [arrive, stagger, _] = t::MOVED_ARRIVE;
    let drawn = picture_at(&shell, cx, stagger + arrive);
    assert_eq!(drawn.spaces, [(1, 1.)], "its Space is there");
    assert_eq!(
        drawn.rows,
        [("Island Ferries".into(), 1.)],
        "and its Today tab"
    );
    assert_eq!(
        drawn
            .chips
            .iter()
            .map(|(words, _)| words.as_str())
            .collect::<Vec<_>>(),
        ["1 Space", "History"]
    );
    let (column, plane) = (placed("words", cx).unwrap(), placed("plane", cx).unwrap());
    assert!(
        column.right() <= plane.left(),
        "the words are left of the picture"
    );
    let card = placed("card", cx).unwrap();
    let middle = |bounds: gpui::Bounds<gpui::Pixels>| f32::from(bounds.center().y);
    assert!(
        (middle(column) - middle(card)).abs() <= 1.,
        "the column is centred down the card"
    );
    assert!(
        f32::from(plane.right()) > f32::from(card.center().x) + t::WIDTH / 4.,
        "the picture is at the right"
    );
}

#[gpui::test]
fn the_moves_chips_come_up_as_their_parts_arrive(cx: &mut TestAppContext) {
    let (shell, cx, _host) = first_window(cx);
    rich(&shell, cx);
    moved(&shell, cx);
    let chip = |drawn: &super::moved::Drawn, words: &str| {
        (drawn.chips.iter().find(|(each, _)| each == words)).map(|(_, lit)| *lit)
    };
    let [arrive, stagger, _] = t::MOVED_ARRIVE;
    let first = picture_at(&shell, cx, 0.);
    assert_eq!(
        first
            .spaces
            .iter()
            .map(|(space, _)| *space)
            .collect::<Vec<_>>(),
        [1, 2]
    );
    let mut checked = 0;
    for step in 0..24 {
        let drawn = picture_at(&shell, cx, step as f32 * stagger / 2.);
        assert_eq!(
            chip(&drawn, "3 Spaces"),
            Some(drawn.spaces[0].1),
            "with the first Space"
        );
        let pinned = drawn
            .rows
            .iter()
            .find(|(title, _)| title == "Mail")
            .unwrap()
            .1;
        assert_eq!(
            chip(&drawn, "2 pinned tabs"),
            Some(pinned),
            "with the first pinned tab"
        );
        if drawn.knot == 0. {
            assert_eq!(
                chip(&drawn, "History"),
                Some(0.),
                "History waits for the knot"
            );
        }
        checked += usize::from(pinned > 0. && pinned < 1.);
    }
    assert!(checked > 0, "a chip was seen coming up");
    let tie = 6. * stagger + arrive;
    let tied = picture_at(&shell, cx, tie + arrive);
    assert_eq!(
        chip(&tied, "History"),
        Some(1.),
        "History is up once the knot ties"
    );
    assert!(tied.knot > 0.);
    let held = picture_at(&shell, cx, tie + t::MOVED_TIE + 30.);
    assert!(held.spaces.iter().all(|(_, at)| *at == 1.));
    assert!(
        held.chips.iter().all(|(_, lit)| *lit == 1.),
        "{:?}",
        held.chips
    );
}

#[gpui::test]
fn with_reduce_motion_the_moves_welcome_is_the_finished_sidebar_still(cx: &mut TestAppContext) {
    let (shell, cx, host) = first_window(cx);
    host.threads.set(Some(false));
    cx.update(|_, cx| crate::agents::tests::stand_in(Vec::new(), cx));
    rich(&shell, cx);
    moved(&shell, cx);
    assert!(asks_for_frames(&shell, cx), "the picture plays on frames");
    cx.update(|_, cx| cx.set_reduce_motion(true));
    for seconds in [0., 1., 3.] {
        let drawn = picture_at(&shell, cx, seconds);
        assert!(
            drawn.spaces.iter().all(|(_, shown)| *shown == 1.),
            "{drawn:?}"
        );
        assert!(
            drawn.rows.iter().all(|(_, shown)| *shown == 1.),
            "{drawn:?}"
        );
        assert_eq!(drawn.knot, 1.);
        assert!(drawn.chips.iter().all(|(_, lit)| *lit == 1.));
    }
    assert!(
        !asks_for_frames(&shell, cx),
        "nothing moves, so no frame is asked for"
    );
    cx.update(|_, cx| cx.set_reduce_motion(false));
    click("main", cx);
    later(&shell, cx, 5.);
    assert_eq!(step(&shell, cx), Some(Step::Assistant));
    assert!(
        !asks_for_frames(&shell, cx),
        "once the Welcome has gone, its picture asks for no frame"
    );
}
