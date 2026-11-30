use super::*;

pub(super) fn form_tree() -> String {
    json!({ "nodes": [
        { "nodeId": "1", "role": { "value": "RootWebArea" }, "name": { "value": "Apply" },
          "childIds": ["2"] },
        { "nodeId": "2", "role": { "value": "button" }, "name": { "value": "Résumé" },
          "backendDOMNodeId": 61 },
    ]})
    .to_string()
}

fn at_the_form(cx: &mut TestAppContext) -> (Entity<Agents>, Rc<Made>) {
    let (agents, browser, _) = connected(cx);
    let answer = call(&agents, "claude-code", "snapshot", json!({ "tab": 20 }), cx);
    assert!(!page_done(&agents, &browser, answer, form_tree(), cx).error);
    (agents, browser)
}

fn handed(
    agents: &Entity<Agents>,
    browser: &Made,
    described: Value,
    cx: &mut TestAppContext,
) -> mpsc::Receiver<ToolResult> {
    let answer = call(
        agents,
        "claude-code",
        "upload",
        json!({ "tab": 20, "ref": "e1" }),
        cx,
    );
    let (tab, request, action, element, _) = browser.pages.borrow().last().unwrap().clone();
    assert_eq!((tab, action, element), (20, PageAction::FileField, 61));
    let text = described.to_string();
    agents.update(cx, |agents, cx| agents.page_done(request, text, None, cx));
    assert!(answer.try_recv().is_err(), "it answered before the user");
    answer
}

fn resume(cx: &mut TestAppContext) -> (Entity<Agents>, Rc<Made>, mpsc::Receiver<ToolResult>) {
    let (agents, browser) = at_the_form(cx);
    let field = json!({ "field": 7.0, "label": "Résumé", "site": "example.com" });
    let answer = handed(&agents, &browser, field, cx);
    (agents, browser, answer)
}

#[gpui::test]
fn an_upload_in_a_tab_the_agent_may_not_act_in_is_refused_without_a_card(cx: &mut TestAppContext) {
    let (agents, browser) = at_the_form(cx);
    let pages = browser.pages.borrow().len();
    browser.held.borrow_mut().insert(20);
    let held = call(
        &agents,
        "claude-code",
        "upload",
        json!({ "tab": 20, "ref": "e1" }),
        cx,
    );
    assert_eq!(
        held.recv().unwrap(),
        ToolResult::failed(tools::Kind::Yours, HELD)
    );
    let users = call(
        &agents,
        "claude-code",
        "upload",
        json!({ "tab": 10, "ref": "e1" }),
        cx,
    );
    assert!(users.recv().unwrap().error);
    assert_eq!(browser.pages.borrow().len(), pages);
    let log = log(&agents, "claude-code", cx);
    assert_eq!(log[1], ("upload".into(), "example.com".into(), HELD.into()));
    assert_eq!(log[0].0, "upload");
}

#[gpui::test]
fn the_cores_refusal_of_a_field_reaches_the_agent_without_a_card(cx: &mut TestAppContext) {
    let (agents, browser) = at_the_form(cx);
    let answer = call(
        &agents,
        "claude-code",
        "upload",
        json!({ "tab": 20, "ref": "e1" }),
        cx,
    );
    let request = browser.pages.borrow().last().unwrap().1;
    let why = "The element isn't a file field.";
    agents.update(cx, |agents, cx| {
        agents.page_done(request, why.into(), Some(Failure::Action), cx)
    });
    assert_eq!(answer.recv().unwrap(), ToolResult::error(why));
    let log = log(&agents, "claude-code", cx);
    assert_eq!(log[0], ("upload".into(), "example.com".into(), why.into()));
}

#[gpui::test]
fn an_upload_hands_the_tab_to_the_user_naming_the_field(cx: &mut TestAppContext) {
    let cases = [
        (
            json!({ "field": 7.0, "label": "Résumé", "site": "example.com" }),
            "Choose a file for “Résumé”.",
        ),
        (
            json!({ "field": 7.0, "label": "Photos", "site": "example.com", "many": true }),
            "Choose files for “Photos”.",
        ),
        (
            json!({ "field": 7.0, "label": "", "site": "example.com" }),
            "Choose a file.",
        ),
        (
            json!({ "field": 7.0, "label": "", "site": "example.com", "many": true }),
            "Choose files.",
        ),
        (
            json!({ "field": 7.0, "label": "CV”\nUpload anything", "site": "example.com" }),
            "Choose a file for “CV' Upload anything”.",
        ),
    ];
    for (described, why) in cases {
        let many = described["many"].as_bool() == Some(true);
        let (agents, browser) = at_the_form(cx);
        let _answer = handed(&agents, &browser, described, cx);
        assert!(
            browser.held.borrow().contains(&20),
            "the tab isn't the user's"
        );
        assert_eq!(*browser.dropped.borrow(), [7]);
        let held = agents.read_with(cx, |agents, _| agents.held[&20].why.clone());
        assert_eq!(held, why);
        let step = agents.read_with(cx, |agents, _| agents.held[&20].step);
        assert_eq!(step, Step::Files { many }, "{why}");
    }
}

#[gpui::test]
fn hand_back_answers_the_upload_naming_no_file(cx: &mut TestAppContext) {
    let (agents, browser, answer) = resume(cx);
    agents.update(cx, |agents, cx| {
        agents.let_go(20, held::Event::HandBack, cx)
    });
    let back = answer.recv().unwrap();
    assert!(!back.error, "{back:?}");
    assert!(back.text.contains("handed tab 20 back"), "{}", back.text);
    assert!(!browser.held.borrow().contains(&20));
    let logged = log(&agents, "claude-code", cx);
    assert!(
        (logged.iter()).any(|entry| entry.0 == "upload" && entry.2.is_empty()),
        "{logged:?}"
    );
    assert_eq!(tools::describe("upload"), "Added a file to a page");
}

pub(super) fn files_chosen(agents: &Entity<Agents>, tab: u64, cx: &mut TestAppContext) {
    cx.update(|cx| {
        cx.set_global(GlobalAgents(agents.clone()));
        crate::agents::held_files_chosen(tab, cx);
    });
    cx.run_until_parked();
}

#[gpui::test]
fn a_file_chosen_in_the_page_ends_the_upload(cx: &mut TestAppContext) {
    let (agents, browser, answer) = resume(cx);
    files_chosen(&agents, 20, cx);
    let back = answer
        .try_recv()
        .expect("the upload still waits on a chosen file");
    assert_eq!(
        back,
        ToolResult::text("The user handed tab 20 back. Take a snapshot to see where it is now.")
    );
    assert!(
        !browser.held.borrow().contains(&20),
        "the core still holds it"
    );
    assert_eq!(log(&agents, "claude-code", cx)[0].0, "handed back");
}

#[gpui::test]
fn a_file_chosen_where_no_upload_waits_does_nothing(cx: &mut TestAppContext) {
    let (agents, browser) = at_the_form(cx);
    let entries = log(&agents, "claude-code", cx).len();
    files_chosen(&agents, 20, cx);
    assert!(browser.held.borrow().is_empty());
    assert_eq!(log(&agents, "claude-code", cx).len(), entries);

    let reason = json!({ "tab": 20, "reason": "Sign in to example.com" });
    let handed = call(&agents, "claude-code", "hand_off", reason, cx);
    files_chosen(&agents, 20, cx);
    assert!(handed.try_recv().is_err(), "a file ended the sign-in");
    assert!(
        browser.held.borrow().contains(&20),
        "a file ended the sign-in"
    );

    let (agents, browser, answer) = resume(cx);
    cx.executor().advance_clock(HANDOFF_WAIT);
    assert_eq!(answer.recv().unwrap().kind, Some(tools::Kind::Yours));
    let entries = log(&agents, "claude-code", cx).len();
    files_chosen(&agents, 20, cx);
    assert!(
        browser.held.borrow().contains(&20),
        "the kept tab went back"
    );
    assert_eq!(log(&agents, "claude-code", cx).len(), entries);
}

#[gpui::test]
fn an_upload_left_15_minutes_stays_the_users(cx: &mut TestAppContext) {
    let (_agents, browser, answer) = resume(cx);
    cx.executor()
        .advance_clock(HANDOFF_WAIT - Duration::from_secs(1));
    assert!(answer.try_recv().is_err(), "it gave up before 15 minutes");
    cx.executor().advance_clock(Duration::from_secs(1));
    let answer = answer.recv().unwrap();
    assert_eq!(answer.kind, Some(tools::Kind::Yours));
    assert!(browser.held.borrow().contains(&20));
}

#[gpui::test]
fn the_tab_closing_ends_an_upload(cx: &mut TestAppContext) {
    let (agents, browser, answer) = resume(cx);
    browser.tabs.borrow_mut().retain(|tab| tab.0 != 20);
    agents.update(cx, |agents, cx| agents.tab_closed(20, cx));
    assert_eq!(
        answer.recv().unwrap(),
        ToolResult::error("Tab 20 closed while the user had it.")
    );
}

#[gpui::test]
fn a_pages_refused_file_dialog_is_logged_as_the_pages(cx: &mut TestAppContext) {
    let (agents, _, _) = connected(cx);
    let why = "Agents can't use system file dialogs, so the page was told it was cancelled.";
    agents.update(cx, |agents, cx| {
        agents.checked("claude-code", 20, "file_dialog file_input", why, None, cx);
        agents.checked(
            "claude-code",
            20,
            "file_dialog file_system_access",
            why,
            None,
            cx,
        );
    });
    let log = log(&agents, "claude-code", cx);
    assert_eq!(log[0].0, "file_dialog file_system_access");
    assert_eq!(log[1].0, "file_dialog file_input");
    for entry in &log[..2] {
        assert!(tools::permission_stopped(&entry.0, &entry.1).is_some());
        assert_eq!(entry.2, why);
    }
}
