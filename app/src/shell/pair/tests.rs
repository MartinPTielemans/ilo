use std::rc::Rc;

use gpui::{Entity, TestAppContext, VisualTestContext};

use super::{Pair, PairKind};
use crate::shell::{Folders, Shell, recorder::Recorder};

fn shell(cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext, Rc<Recorder>) {
    cx.update(|cx| {
        crate::shell::commands::bind_keys(cx);
        crate::text_input::bind_keys(cx);
    });
    let host = Rc::new(Recorder::default());
    let browser = host.clone();
    let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
    cx.update(|window, _| window.activate_window());
    shell.update(cx, |shell, cx| {
        let space = (1, "Space".into(), None, 1, "".into(), "".into(), "".into());
        shell.set_spaces(vec![space], cx);
        shell.set_space(1, cx);
        shell.set_tabs(
            1,
            Vec::new(),
            vec![10, 11],
            Vec::new(),
            Folders::default(),
            cx,
        );
        shell.set_selected(10, cx);
    });
    host.take();
    (shell, cx, host)
}

fn pair(kind: PairKind) -> Option<Pair> {
    Some(Pair {
        device: "Polar H10".into(),
        kind,
    })
}

#[gpui::test]
fn another_tabs_prompt_waits_for_it(cx: &mut TestAppContext) {
    let (shell, cx, _) = shell(cx);
    shell.update(cx, |shell, cx| {
        shell.set_pair(11, pair(PairKind::Confirm), cx)
    });
    cx.run_until_parked();
    shell.read_with(cx, |shell, _| assert!(shell.pairing().is_none()));
    shell.update(cx, |shell, cx| shell.set_selected(11, cx));
    cx.run_until_parked();
    shell.read_with(cx, |shell, _| assert!(shell.pairing().is_some()));
    shell.update(cx, |shell, cx| shell.set_pair(11, None, cx));
    cx.run_until_parked();
    shell.read_with(cx, |shell, _| assert!(shell.pairing().is_none()));
}
