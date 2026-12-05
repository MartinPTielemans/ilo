use std::rc::Rc;

use crate::shell::{Folders, Page, Shell, recorder::Recorder};
use gpui::{Entity, TestAppContext, VisualTestContext};

fn calls(host: &Recorder) -> Vec<String> {
    host.take()
        .into_iter()
        .filter(|call| !call.starts_with("tooltip"))
        .collect()
}

fn opened_on_a_page(
    cx: &mut TestAppContext,
) -> (Entity<Shell>, &mut VisualTestContext, Rc<Recorder>) {
    let host = Rc::new(Recorder::default());
    let browser = host.clone();
    let (shell, cx) = crate::shell::recorder::shell_main_while_active(browser, cx);
    cx.update(|_, cx| crate::shell::bind_keys(cx));
    shell.update(cx, |shell, cx| {
        let space = (1, "Space".into(), None, 1, "".into(), "".into(), "".into());
        shell.set_spaces(vec![space], cx);
        shell.set_space(1, cx);
        shell.set_tabs(1, Vec::new(), vec![10], Vec::new(), Folders::default(), cx);
    });
    cx.update(|window, cx| {
        let root = shell.read(cx).focus_handle.clone();
        window.focus(&root, cx)
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (shell, cx, host)
}

fn page_heard(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    shell.update(cx, |shell, cx| {
        shell.set_selected(10, cx);
        let page = Page {
            url: "https://example.org/".into(),
            can_go_back: true,
            can_go_forward: true,
            ..Page::default()
        };
        shell.set_page(10, page, cx);
    });
    cx.run_until_parked();
}

#[gpui::test]
fn the_field_going_leaves_the_page_its_keyboard(cx: &mut TestAppContext) {
    let (shell, cx, host) = opened_on_a_page(cx);
    shell.update_in(cx, |shell, window, cx| shell.page_took_keyboard(window, cx));
    host.take();
    page_heard(&shell, cx);
    let moves = calls(&host);
    let moves: Vec<&String> = (moves.iter())
        .filter(|call| call.starts_with("focus") || call.contains("keyboard"))
        .collect();
    assert!(moves.is_empty(), "the shell moved the keyboard: {moves:?}");
    let page = cx.update(|window, cx| shell.read(cx).page_has_keyboard(window, cx));
    assert!(page, "the page lost the keyboard as the field went");
}
