use gpui::TestAppContext;

use super::detents::{X, drag_to, press, row_y, shell_with};
use crate::shell::{Folders, ROW_PITCH};
use crate::tokens::shell::FOLDER_INDENT;

fn today_folder(open: bool) -> Folders {
    Folders {
        folders: [(20, ("Trips".into(), open))].into(),
        parents: [(5, 20), (6, 20)].into(),
        ..Default::default()
    }
}

#[test]
fn this_header_makes_todays_folders() {
    const { assert!(cfg!(today_folders)) };
}

#[gpui::test]
fn a_todays_folder_is_a_line_above_its_tabs(cx: &mut TestAppContext) {
    let (shell, _) = shell_with(cx, &[1], &[4, 5, 6, 7], today_folder(true));
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.rows().1),
        [4, 20, 5, 6, 7]
    );
    let numbered = shell.read_with(cx, |shell, _| shell.sidebar_rows());
    assert_eq!(numbered, [1, 4, 5, 6, 7]);
    let (shell, _) = shell_with(cx, &[1], &[4, 5, 6, 7], today_folder(false));
    assert_eq!(shell.read_with(cx, |shell, _| shell.rows().1), [4, 20, 7]);
    let numbered = shell.read_with(cx, |shell, _| shell.sidebar_rows());
    assert_eq!(numbered, [1, 4, 7]);
}

#[gpui::test]
fn a_tab_goes_into_a_todays_folder_and_out(cx: &mut TestAppContext) {
    let (shell, host) = shell_with(cx, &[1], &[4, 5, 6, 7], today_folder(true));
    let y = press(&shell, cx, 7);
    drag_to(&shell, cx, X, y - ROW_PITCH);
    shell.update(cx, |shell, cx| shell.drop_row(cx));
    assert_eq!(host.take_edits(), ["move 7 false 20 1"]);

    let (shell, host) = shell_with(cx, &[1], &[4, 5, 6, 7], today_folder(true));
    let y = press(&shell, cx, 5);
    drag_to(&shell, cx, X - FOLDER_INDENT, y + 2. * ROW_PITCH);
    shell.update(cx, |shell, cx| shell.drop_row(cx));
    assert_eq!(host.take_edits(), ["move 5 false 0 3"]);
    shell.update(cx, |shell, cx| assert!(shell.undo(cx)));
    assert_eq!(host.take_edits(), ["move 5 false 20 0"]);
}

#[gpui::test]
fn a_folder_crosses_the_divider_both_ways(cx: &mut TestAppContext) {
    let (shell, host) = shell_with(cx, &[1], &[4, 5, 6, 7], today_folder(true));
    press(&shell, cx, 20);
    let y = shell.read_with(cx, |shell, _| row_y(shell, 1));
    drag_to(&shell, cx, X, y);
    shell.update(cx, |shell, cx| shell.drop_row(cx));
    assert_eq!(host.take_edits(), ["move folder 20 0 0"]);
    shell.update(cx, |shell, cx| assert!(shell.undo(cx)));
    assert_eq!(host.take_edits(), ["today folder 20 1"]);

    let pinned = Folders {
        folders: [(10, ("Work".into(), true))].into(),
        parents: [(2, 10)].into(),
        ..Default::default()
    };
    let (shell, host) = shell_with(cx, &[10, 2], &[4, 7], pinned);
    press(&shell, cx, 10);
    let y = shell.read_with(cx, |shell, _| row_y(shell, 4));
    drag_to(&shell, cx, X, y - ROW_PITCH);
    shell.update(cx, |shell, cx| shell.drop_row(cx));
    assert_eq!(host.take_edits(), ["today folder 10 0"]);
    shell.update(cx, |shell, cx| assert!(shell.undo(cx)));
    assert_eq!(host.take_edits(), ["move folder 10 0 0"]);
}

#[gpui::test]
fn a_folder_goes_into_today_only_whole_and_only_with_tabs(cx: &mut TestAppContext) {
    let empty = Folders {
        folders: [(11, ("Empty".into(), true))].into(),
        ..Default::default()
    };
    let (shell, host) = shell_with(cx, &[1, 11], &[4, 7], empty);
    press(&shell, cx, 11);
    let y = shell.read_with(cx, |shell, _| row_y(shell, 7));
    drag_to(&shell, cx, X, y);
    shell.update(cx, |shell, cx| shell.drop_row(cx));
    let edits = host.take_edits();
    assert!(
        edits.iter().all(|edit| !edit.starts_with("today")),
        "{edits:?}"
    );

    let (shell, host) = shell_with(cx, &[1], &[4, 5, 6, 7], today_folder(true));
    press(&shell, cx, 20);
    let y = shell.read_with(cx, |shell, _| row_y(shell, 7));
    drag_to(&shell, cx, X, y + ROW_PITCH);
    shell.update(cx, |shell, cx| shell.drop_row(cx));
    assert_eq!(host.take_edits(), ["today folder 20 2"]);
}

#[gpui::test]
fn a_todays_folder_menu_renames_and_deletes(cx: &mut TestAppContext) {
    let (shell, _) = shell_with(cx, &[1], &[4, 5, 6, 7], today_folder(true));
    let items = shell.read_with(cx, |shell, _| {
        (shell.folder_menu(20).into_iter())
            .map(|(_, id, _)| id)
            .filter(|id| !id.is_empty())
            .collect::<Vec<_>>()
    });
    assert_eq!(items, ["rename-folder", "delete-folder"]);
}

#[gpui::test]
fn undo_puts_a_deleted_todays_folder_back_around_its_tabs(cx: &mut TestAppContext) {
    let (shell, host) = shell_with(cx, &[1], &[4, 5, 6, 7], today_folder(true));
    shell.update(cx, |shell, cx| shell.delete_folder_now(20, cx));
    assert_eq!(host.take_edits(), ["delete folder 20"]);
    shell.update(cx, |shell, cx| assert!(shell.undo(cx)));
    assert_eq!(host.take_edits(), ["today folder 1001 1 Trips [5, 6]"]);
}
