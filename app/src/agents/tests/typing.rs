use super::*;
use crate::agents::task::Line;

fn reading(cx: &mut TestAppContext) -> (Entity<Agents>, Rc<Made>) {
    let (agents, browser, _) = connected(cx);
    (browser.tabs.borrow_mut()).push((21, 2, "Shop", "https://shop.example/"));
    let answer = call(&agents, "claude-code", "snapshot", json!({ "tab": 20 }), cx);
    page_done(&agents, &browser, answer, shop_tree(), cx);
    (agents, browser)
}

fn in_field(agents: &Entity<Agents>, tab: u64, typing: bool, cx: &mut TestAppContext) {
    agents.update(cx, |agents, cx| agents.page_in_field(tab, typing, cx));
}

fn last_step(agents: &Entity<Agents>, cx: &mut TestAppContext) -> (String, bool) {
    let key = session_key(agents, "claude-code", cx);
    agents.read_with(cx, |agents, cx| {
        let lines = agents.conversation(&key, cx).unwrap().lines;
        let step = (lines.iter().rev())
            .find_map(|line| match line {
                Line::Step(step) => Some(step.clone()),
                _ => None,
            })
            .expect("no step");
        (step.title.to_string(), step.running)
    })
}

fn click(agents: &Entity<Agents>, tab: u64, cx: &mut TestAppContext) -> mpsc::Receiver<ToolResult> {
    let at = json!({ "tab": tab, "ref": "e1" });
    call(agents, "claude-code", "click", at, cx)
}

#[gpui::test]
fn a_step_waits_while_a_field_of_its_page_has_the_keyboard(cx: &mut TestAppContext) {
    let (agents, browser) = reading(cx);
    in_field(&agents, 20, true, cx);
    let pages = browser.pages.borrow().len();
    let entries = log(&agents, "claude-code", cx).len();
    let clicked = click(&agents, 20, cx);
    cx.run_until_parked();
    assert_eq!(
        browser.pages.borrow().len(),
        pages,
        "it clicked under the user"
    );
    assert!(clicked.try_recv().is_err(), "the agent was answered");
    assert_eq!(
        last_step(&agents, cx),
        ("Waiting while you type".to_string(), false)
    );
    assert_eq!(log(&agents, "claude-code", cx).len(), entries);

    in_field(&agents, 20, false, cx);
    assert_eq!(browser.pages.borrow().len(), pages + 1, "it didn't go on");
    let log = log(&agents, "claude-code", cx);
    let waited = (
        "waited while typing".into(),
        "example.com".into(),
        "".into(),
    );
    assert_eq!(log.len(), entries + 2, "{log:?}");
    assert_eq!(log[0].0, "click", "{log:?}");
    assert_eq!(log[1], waited, "{log:?}");
    assert!(!page_done(&agents, &browser, clicked, shop_tree(), cx).error);
    assert_ne!(last_step(&agents, cx).0, "Waiting while you type");
}

#[gpui::test]
fn a_step_on_another_tab_goes_on_while_the_user_types(cx: &mut TestAppContext) {
    let (agents, browser) = reading(cx);
    in_field(&agents, 21, true, cx);
    let pages = browser.pages.borrow().len();
    let clicked = click(&agents, 20, cx);
    assert_eq!(browser.pages.borrow().len(), pages + 1);
    assert!(!page_done(&agents, &browser, clicked, shop_tree(), cx).error);
}

#[gpui::test]
fn a_step_on_the_tab_used_last_waits_too(cx: &mut TestAppContext) {
    let (agents, browser) = reading(cx);
    in_field(&agents, 20, true, cx);
    let pages = browser.pages.borrow().len();
    let at = json!({ "ref": "e1" });
    let _clicked = call(&agents, "claude-code", "click", at, cx);
    assert_eq!(browser.pages.borrow().len(), pages);
    in_field(&agents, 20, false, cx);
    assert_eq!(browser.pages.borrow().len(), pages + 1);
}

#[gpui::test]
fn stop_ends_a_step_waiting_while_the_user_types(cx: &mut TestAppContext) {
    let (agents, browser) = reading(cx);
    in_field(&agents, 20, true, cx);
    let pages = browser.pages.borrow().len();
    let clicked = click(&agents, 20, cx);
    agents.update(cx, |agents, cx| agents.stop_agent("claude-code", cx));
    let answer = clicked.try_recv().expect("the stop left it waiting");
    assert_eq!(answer.kind, Some(tools::Kind::Stopped));
    in_field(&agents, 20, false, cx);
    assert_eq!(browser.pages.borrow().len(), pages, "it ran after the stop");
}
