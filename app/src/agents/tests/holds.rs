use super::*;

fn handed_off(cx: &mut TestAppContext) -> (Entity<Agents>, Rc<Made>, mpsc::Receiver<ToolResult>) {
    let (agents, browser, _) = connected(cx);
    let reason = json!({ "tab": 20, "reason": "Sign in to example.com" });
    let handed = call(&agents, "claude-code", "hand_off", reason, cx);
    assert!(shown(&agents, cx).is_some(), "the handoff didn't ask");
    (agents, browser, handed)
}

fn held_tabs(agents: &Entity<Agents>, cx: &mut TestAppContext) -> Vec<u64> {
    let status = agents.read_with(cx, |agents, _| agents.status());
    (status.iter())
        .flat_map(|status| status.held.iter().map(|(tab, _)| *tab))
        .collect()
}

#[gpui::test]
fn the_user_handing_a_tab_back_answers_the_handoff_and_logs_it(cx: &mut TestAppContext) {
    let (agents, browser, handed) = handed_off(cx);
    assert_eq!(held_tabs(&agents, cx), [20]);
    agents.update(cx, |agents, cx| agents.hand_back(20, cx));

    let answer = handed.try_recv().expect("the handoff still waits");
    assert!(!answer.error && answer.text.starts_with("The user handed tab 20 back"));
    assert!(held_tabs(&agents, cx).is_empty(), "the bar still lists it");
    assert!(browser.held.borrow().is_empty(), "the core still holds it");
    assert_eq!(log(&agents, "claude-code", cx)[0].0, "handed back");

    let entries = log(&agents, "claude-code", cx).len();
    agents.update(cx, |agents, cx| agents.hand_back(20, cx));
    assert_eq!(
        log(&agents, "claude-code", cx).len(),
        entries,
        "a free tab handed back twice"
    );
}

#[gpui::test]
fn a_handed_off_tab_that_closes_answers_the_handoff(cx: &mut TestAppContext) {
    let (agents, browser, handed) = handed_off(cx);
    browser.tabs.borrow_mut().retain(|tab| tab.0 != 20);
    agents.update(cx, |agents, cx| agents.tab_closed(20, cx));

    let answer = handed
        .try_recv()
        .expect("the handoff still waits on a closed tab");
    assert!(answer.error && answer.text.starts_with("Tab 20 closed"));
    assert!(held_tabs(&agents, cx).is_empty(), "the bar still lists it");
    assert!(browser.held.borrow().is_empty(), "the core still holds it");
    assert_eq!(log(&agents, "claude-code", cx)[0].0, "closed");

    let entries = log(&agents, "claude-code", cx).len();
    agents.update(cx, |agents, cx| agents.space_changed(2, cx));
    agents.update(cx, |agents, cx| agents.tab_closed(20, cx));
    assert_eq!(log(&agents, "claude-code", cx).len(), entries);
}

#[gpui::test]
fn a_held_tab_in_no_space_closed(cx: &mut TestAppContext) {
    let (agents, browser, handed) = handed_off(cx);
    browser.tabs.borrow_mut().retain(|tab| tab.0 != 20);
    agents.update(cx, |agents, cx| agents.space_changed(2, cx));

    let answer = handed
        .try_recv()
        .expect("the handoff still waits on a closed tab");
    assert!(answer.text.starts_with("Tab 20 closed"));
    assert_eq!(log(&agents, "claude-code", cx)[0].0, "closed");
}

#[gpui::test]
fn a_kept_tab_moved_to_the_users_space_answers_the_agents_ask(cx: &mut TestAppContext) {
    let (agents, browser, _) = connected(cx);
    put_off(&agents, "claude-code", 20, cx);
    let reason = json!({ "tab": 20, "reason": "To finish the order" });
    let asked = call(&agents, "claude-code", "ask_for_tab", reason, cx);
    assert!(
        asked.try_recv().is_err(),
        "the ask didn't wait for the user"
    );
    assert!(shown(&agents, cx).is_some(), "the ask didn't show");

    for tab in browser
        .tabs
        .borrow_mut()
        .iter_mut()
        .filter(|tab| tab.0 == 20)
    {
        tab.1 = 1;
    }
    agents.update(cx, |agents, cx| agents.space_changed(2, cx));

    let answer = asked
        .try_recv()
        .expect("the ask still waits on a tab that moved");
    assert!(answer.error && answer.text.starts_with("The user moved tab 20"));
    assert!(held_tabs(&agents, cx).is_empty(), "the bar still lists it");
    assert_eq!(log(&agents, "claude-code", cx)[0].0, "moved");
}

#[gpui::test]
fn another_spaces_change_leaves_a_hold(cx: &mut TestAppContext) {
    let (agents, _, handed) = handed_off(cx);
    agents.update(cx, |agents, cx| agents.space_changed(1, cx));
    agents.update(cx, |agents, cx| agents.space_changed(2, cx));
    assert!(
        handed.try_recv().is_err(),
        "the handoff answered with its tab still there"
    );
    assert_eq!(held_tabs(&agents, cx), [20]);
}

#[gpui::test]
fn an_agent_gone_during_a_handoff_leaves_the_tab_the_users(cx: &mut TestAppContext) {
    let (agents, browser, handed) = handed_off(cx);
    agents.update(cx, |agents, cx| agents.disconnect(Client::ClaudeCode, cx));

    assert!(
        matches!(handed.try_recv(), Err(mpsc::TryRecvError::Disconnected)),
        "the call of an agent gone was kept or answered"
    );
    assert!(browser.held.borrow().contains(&20));
    assert_eq!(held_tabs(&agents, cx), [20]);
}

fn read(agents: &Entity<Agents>, page: HeldPage, cx: &mut TestAppContext) {
    agents.update(cx, |agents, cx| agents.held_page(20, page, cx));
    cx.run_until_parked();
}

#[gpui::test]
fn a_handoff_ends_once_its_page_moves_past_the_sign_in(cx: &mut TestAppContext) {
    let (agents, browser, handed) = handed_off(cx);
    let password = HeldPage {
        document: 2,
        password: true,
        ..HeldPage::default()
    };
    read(&agents, password, cx);
    let code = HeldPage {
        document: 3,
        one_time_code: true,
        ..HeldPage::default()
    };
    read(&agents, code, cx);
    assert!(handed.try_recv().is_err(), "a sign-in's next step ended it");
    assert!(browser.held.borrow().contains(&20));
    assert_eq!(held_tabs(&agents, cx), [20]);

    let done = HeldPage {
        document: 4,
        ..HeldPage::default()
    };
    read(&agents, done, cx);
    let answer = handed.try_recv().expect("the handoff still waits");
    assert!(!answer.error);
    assert_eq!(
        answer.text,
        "The user handed tab 20 back. Take a snapshot to see where it is now."
    );
    assert!(browser.held.borrow().is_empty(), "the core still holds it");
    assert!(held_tabs(&agents, cx).is_empty(), "the bar still lists it");
    assert_eq!(
        log(&agents, "claude-code", cx)[0].0,
        crate::agents::tools::MOVED_ON
    );
}

#[gpui::test]
fn a_captcha_keeps_a_handoff(cx: &mut TestAppContext) {
    let (agents, browser, handed) = handed_off(cx);
    let captcha = HeldPage {
        document: 2,
        captcha: true,
        ..HeldPage::default()
    };
    read(&agents, captcha, cx);
    assert!(handed.try_recv().is_err(), "a CAPTCHA ended it");
    assert!(browser.held.borrow().contains(&20));
    assert_eq!(held_tabs(&agents, cx), [20]);
}

#[gpui::test]
fn a_kept_tab_stays_the_users_as_its_page_moves_on(cx: &mut TestAppContext) {
    let (agents, browser, _) = connected(cx);
    put_off(&agents, "claude-code", 20, cx);
    let entries = log(&agents, "claude-code", cx).len();
    read(&agents, HeldPage::default(), cx);
    assert!(browser.held.borrow().contains(&20));
    assert_eq!(held_tabs(&agents, cx), [20]);
    assert_eq!(log(&agents, "claude-code", cx).len(), entries);
}

pub(super) fn core_read(
    agents: &Entity<Agents>,
    tab: u64,
    page: HeldPage,
    cx: &mut TestAppContext,
) {
    cx.update(|cx| {
        cx.set_global(GlobalAgents(agents.clone()));
        crate::agents::held_page(tab, page, cx);
    });
    cx.run_until_parked();
}

#[gpui::test]
fn an_outside_apps_hand_off_ends_as_the_user_signs_in(cx: &mut TestAppContext) {
    let (agents, browser, handed) = handed_off(cx);
    let password = HeldPage {
        document: 2,
        password: true,
        ..HeldPage::default()
    };
    core_read(&agents, 20, password, cx);
    let code = HeldPage {
        one_time_code: true,
        ..password
    };
    core_read(&agents, 20, code, cx);
    assert!(handed.try_recv().is_err(), "the sign-in's steps ended it");
    assert!(browser.held.borrow().contains(&20));
    assert_eq!(held_tabs(&agents, cx), [20]);
    let moved_on = |agents: &Entity<Agents>, cx: &mut TestAppContext| {
        (log(agents, "claude-code", cx).iter())
            .any(|(action, ..)| action == crate::agents::tools::MOVED_ON)
    };
    assert!(
        !moved_on(&agents, cx),
        "the log says the sign-in's page moved on"
    );

    let signed_in = HeldPage {
        document: 3,
        ..HeldPage::default()
    };
    core_read(&agents, 20, signed_in, cx);
    let answer = handed.try_recv().expect("the app's call still waits");
    assert!(!answer.error);
    assert_eq!(
        answer.text,
        "The user handed tab 20 back. Take a snapshot to see where it is now."
    );
    assert!(browser.held.borrow().is_empty(), "the core still holds it");
    assert!(held_tabs(&agents, cx).is_empty(), "the bar still lists it");
    assert_eq!(
        log(&agents, "claude-code", cx)[0].0,
        crate::agents::tools::MOVED_ON
    );
}

#[gpui::test]
fn an_outside_apps_kept_tab_comes_back_when_it_asks_and_the_user_allows(cx: &mut TestAppContext) {
    let (agents, browser, _) = connected(cx);
    put_off(&agents, "claude-code", 20, cx);
    let refused = call(
        &agents,
        "claude-code",
        "read_page",
        json!({ "tab": 20 }),
        cx,
    )
    .recv()
    .unwrap();
    assert!(refused.error, "a kept tab answered the app");

    let reason = json!({ "tab": 20, "reason": "To finish the order" });
    let asked = call(&agents, "claude-code", "ask_for_tab", reason, cx);
    assert!(
        asked.try_recv().is_err(),
        "the ask didn't wait for the user"
    );
    let question = shown(&agents, cx).expect("the ask didn't show its card");
    assert_eq!(question.tab, 20);

    agents.update(cx, |agents, cx| agents.hand_back(20, cx));
    let answer = asked.try_recv().expect("the ask still waits after Allow");
    assert_eq!(
        answer,
        ToolResult::text("The user handed tab 20 back. Take a snapshot to see where it is now.")
    );
    assert!(browser.held.borrow().is_empty(), "the core still holds it");
    assert!(held_tabs(&agents, cx).is_empty(), "the bar still lists it");
    assert_eq!(log(&agents, "claude-code", cx)[0].0, "handed back");
    let read = call(
        &agents,
        "claude-code",
        "read_page",
        json!({ "tab": 20 }),
        cx,
    );
    cx.run_until_parked();
    assert!(
        read.try_recv()
            .ok()
            .is_none_or(|read| read.text != refused.text),
        "the tab given back still refuses the app"
    );
}

#[gpui::test]
fn a_kept_tab_is_not_given_back_by_its_page_alone(cx: &mut TestAppContext) {
    let (agents, browser, _) = connected(cx);
    put_off(&agents, "claude-code", 20, cx);
    let reason = json!({ "tab": 20, "reason": "To finish the order" });
    let asked = call(&agents, "claude-code", "ask_for_tab", reason, cx);
    core_read(
        &agents,
        20,
        HeldPage {
            document: 5,
            ..HeldPage::default()
        },
        cx,
    );
    assert!(
        asked.try_recv().is_err(),
        "the page moving on answered an ask"
    );
    assert!(
        browser.held.borrow().contains(&20),
        "the page gave the tab away"
    );
    assert_eq!(held_tabs(&agents, cx), [20]);
}
