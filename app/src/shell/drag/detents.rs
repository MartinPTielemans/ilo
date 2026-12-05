use std::rc::Rc;

use gpui::{AppContext, Pixels, Point, TestAppContext, point, px};

use crate::shell::{Folders, ROW_HEIGHT, Shell, Slot, recorder::Recorder};

pub(in crate::shell) fn shell_with(
    cx: &mut TestAppContext,
    pinned: &[u64],
    today: &[u64],
    folders: Folders,
) -> (gpui::Entity<Shell>, Rc<Recorder>) {
    let host = Rc::new(Recorder::default());
    let shell = cx.new(|cx| Shell::new(host.clone(), cx));
    shell.update(cx, |shell, cx| {
        let space = (1, "Work".into(), None, 0, "".into(), "".into(), "".into());
        shell.set_spaces(vec![space], cx);
        shell.set_space(1, cx);
        shell.set_tabs(1, pinned.to_vec(), today.to_vec(), Vec::new(), folders, cx);
    });
    (shell, host)
}

pub(in crate::shell) fn row_y(shell: &Shell, tab: u64) -> f32 {
    shell.drawn_list_top() + shell.layout()[&Slot::Tab(tab)] + ROW_HEIGHT / 2.
}

pub(super) fn at(x: f32, y: f32) -> Point<Pixels> {
    point(px(x), px(y))
}

pub(in crate::shell) const X: f32 = 80.;
