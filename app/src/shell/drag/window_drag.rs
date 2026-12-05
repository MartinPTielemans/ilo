use gpui::{TestAppContext, px};

use super::detents::{X, at, row_y, shell_with};
use crate::shell::Folders;

#[gpui::test]
fn a_private_windows_list_takes_no_tab(cx: &mut TestAppContext) {
    let (shell, host) = shell_with(cx, &[], &[3], Folders::default());
    shell.update(cx, |shell, _| {
        shell.viewport = gpui::size(px(1000.), px(700.));
        shell.private = true;
    });
    let y = shell.read_with(cx, |shell, _| row_y(shell, 3));
    host.take_edits();
    assert!(!shell.update(cx, |shell, cx| shell.drop_tab_in(at(X, y), 9, cx)));
    assert!(host.take_edits().is_empty());
}

#[gpui::test]
fn undo_in_the_window_a_drag_opened_sends_the_tab_back_and_closes_it(cx: &mut TestAppContext) {
    let (shell, host) = shell_with(cx, &[], &[3, 4], Folders::default());
    shell.update(cx, |shell, cx| shell.came_by_window_drag(4, 1, cx));
    host.take();
    assert!(shell.update(cx, |shell, cx| shell.undo(cx)));
    let asked = host.take();
    assert!(
        asked.contains(&"show 4 in window 1".to_string()),
        "{asked:?}"
    );
    assert!(asked.contains(&"close window".to_string()), "{asked:?}");
}
