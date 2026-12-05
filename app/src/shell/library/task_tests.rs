use std::rc::Rc;

use gpui::{AppContext as _, TestAppContext};

use crate::agents::task::{ArchivedTask, Dot};
use crate::product::PRODUCT;
use crate::shell::Shell;
use crate::shell::recorder::Recorder;

fn task(n: u64, ended: f64) -> ArchivedTask {
    ArchivedTask {
        agent: format!("task-{n}").into(),
        title: "Lisbon museum hours".into(),
        asked: "Which museums in Lisbon open on Monday?".into(),
        dot: Dot::Done,
        about: PRODUCT.into(),
        ended,
        pages: "1 page".into(),
        home: 0,
    }
}

#[gpui::test]
fn a_private_window_keeps_no_archived_task(cx: &mut TestAppContext) {
    let host = Rc::new(Recorder::default());
    let private = cx.new(|cx| Shell::private_window(host.clone(), 9, "Private".into(), 1, cx));
    private.update(cx, |shell, cx| {
        shell.set_archived_tasks(vec![task(1, 2000.)], cx)
    });
    assert!(private.read_with(cx, |shell, _| shell.archived_tasks.is_empty()));
}
