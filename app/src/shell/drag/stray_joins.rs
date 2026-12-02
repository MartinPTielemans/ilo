use std::time::Instant;

use gpui::{Entity, TestAppContext};

use super::SPLIT_REST;
use super::detents::{X, drag_to, press, row_y, shell_with};
use crate::shell::{Folders, Shell};

fn onto(shell: &Entity<Shell>, cx: &mut TestAppContext) -> Option<u64> {
    shell.read_with(cx, |shell, _| {
        shell
            .drag
            .as_ref()
            .and_then(|drag| drag.onto)
            .map(|(row, _)| row)
    })
}

fn rest(cx: &mut TestAppContext, times: u32) {
    cx.executor().advance_clock(SPLIT_REST * times / 2);
    cx.run_until_parked();
}

#[gpui::test]
fn a_rest_carried_over_the_page_starts_again_on_return(cx: &mut TestAppContext) {
    let (shell, _) = shell_with(cx, &[], &[2, 3, 4], Folders::default());
    shell.update(cx, |shell, cx| {
        shell.viewport = gpui::size(gpui::px(1200.), gpui::px(800.));
        shell.set_selected(2, cx);
    });
    let width = shell.read_with(cx, |shell, _| shell.width());
    let y = press(&shell, cx, 4);
    let three = shell.read_with(cx, |shell, _| row_y(shell, 3));
    drag_to(&shell, cx, X, y - 10.);
    drag_to(&shell, cx, X, three);
    rest(cx, 1);
    drag_to(&shell, cx, width + 300., three);
    let over_page = shell.read_with(cx, |shell, _| {
        shell
            .drag
            .as_ref()
            .is_some_and(|drag| drag.over_page.is_some())
    });
    assert!(over_page);
    rest(cx, 2);
    assert_eq!(onto(&shell, cx), None, "joined 3 over the page");
    drag_to(&shell, cx, X, three);
    rest(cx, 1);
    assert_eq!(onto(&shell, cx), None, "joined 3 on return");
    rest(cx, 2);
    assert_eq!(onto(&shell, cx), Some(3));
}

#[gpui::test]
fn a_rest_outside_the_visible_rows_joins_none(cx: &mut TestAppContext) {
    let today: Vec<u64> = (2..60).collect();
    let (shell, _) = shell_with(cx, &[], &today, Folders::default());
    let width = shell.read_with(cx, |shell, _| shell.width());
    let y = press(&shell, cx, 2);
    let three = shell.read_with(cx, |shell, _| row_y(shell, 3));
    drag_to(&shell, cx, X, y + 10.);
    drag_to(&shell, cx, width + 10., three);
    rest(cx, 4);
    assert_eq!(onto(&shell, cx), None, "joined 3 from right of the sidebar");

    let hidden = shell.read_with(cx, |shell, _| {
        let foot = f32::from(shell.viewport.height) - shell.list_bottom();
        let tab = today
            .iter()
            .copied()
            .find(|&tab| row_y(shell, tab) > foot + 2.);
        tab.map(|tab| (tab, row_y(shell, tab)))
    });
    let (tab, under_footer) = hidden.expect("no row under the footer");
    drag_to(&shell, cx, X, under_footer);
    rest(cx, 4);
    assert_eq!(onto(&shell, cx), None, "joined {tab} under the footer");

    shell.update(cx, |shell, _| {
        if let Some(drag) = &mut shell.drag {
            drag.space_menu = true;
        }
    });
    drag_to(&shell, cx, X, three);
    rest(cx, 4);
    assert_eq!(onto(&shell, cx), None, "joined 3 with the Space menu open");
}

#[gpui::test]
fn a_row_let_go_while_it_morphs_reorders(cx: &mut TestAppContext) {
    let (shell, host) = shell_with(cx, &[], &[2, 3, 4], Folders::default());
    let y = press(&shell, cx, 4);
    let three = shell.read_with(cx, |shell, _| row_y(shell, 3));
    drag_to(&shell, cx, X, y - 10.);
    drag_to(&shell, cx, X, three);
    rest(cx, 1);
    shell.update(cx, |shell, cx| {
        if let Some(drag) = &mut shell.drag {
            drag.shape.start = Some(Instant::now());
        }
        shell.drop_row(cx);
    });
    rest(cx, 4);
    assert_eq!(onto(&shell, cx), None, "joined 3 after it was let go");
    host.take_edits();
    shell.update(cx, |shell, cx| {
        if let Some(drag) = &mut shell.drag {
            drag.shape.start = None;
            drag.held = false;
        }
        shell.drop_row(cx);
    });
    let edits = host.take_edits();
    assert!(
        !edits.iter().any(|edit| edit.starts_with("split")),
        "{edits:?}"
    );
}
