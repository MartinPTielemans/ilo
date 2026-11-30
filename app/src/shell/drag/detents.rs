use std::rc::Rc;

use gpui::{AppContext, Pixels, Point, TestAppContext, point, px};

use crate::shell::{Folders, ROW_HEIGHT, ROW_PITCH, Shell, Slot, TILE_HEIGHT, recorder::Recorder};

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

pub(in crate::shell) fn press(
    shell: &gpui::Entity<Shell>,
    cx: &mut TestAppContext,
    tab: u64,
) -> f32 {
    shell.update(cx, |shell, _| {
        let y = row_y(shell, tab);
        shell.press_row(tab, at(X, y));
        y
    })
}

pub(in crate::shell) fn drag_to(
    shell: &gpui::Entity<Shell>,
    cx: &mut TestAppContext,
    x: f32,
    y: f32,
) {
    shell.update(cx, |shell, cx| shell.drag_to(at(x, y), cx));
}

#[gpui::test]
fn each_row_passed_gives_a_click(cx: &mut TestAppContext) {
    let (shell, host) = shell_with(cx, &[], &[1, 2, 3, 4, 5], Folders::default());
    let y = press(&shell, cx, 1);
    drag_to(&shell, cx, X, y + 6.);
    drag_to(&shell, cx, X, y + 9.);
    assert_eq!(host.detents.get(), 0);
    drag_to(&shell, cx, X, y + ROW_PITCH);
    assert_eq!(host.detents.get(), 1);
    drag_to(&shell, cx, X, y + ROW_PITCH);
    drag_to(&shell, cx, X, y + ROW_PITCH + 5.);
    drag_to(&shell, cx, X + 30., y + ROW_PITCH - 5.);
    assert_eq!(host.detents.get(), 1);
    drag_to(&shell, cx, X, y + 2. * ROW_PITCH);
    assert_eq!(host.detents.get(), 2);
    drag_to(&shell, cx, X, y + ROW_PITCH);
    assert_eq!(host.detents.get(), 3);
    shell.update(cx, |shell, cx| shell.drop_row(cx));
    assert_eq!(host.moves.get(), 1);
    assert_eq!(host.detents.get(), 3);
}

#[gpui::test]
fn cancelling_a_drag_gives_no_click(cx: &mut TestAppContext) {
    let (shell, host) = shell_with(cx, &[], &[1, 2, 3], Folders::default());
    let y = press(&shell, cx, 1);
    drag_to(&shell, cx, X, y + 8.);
    shell.update(cx, |shell, cx| assert!(shell.cancel_drag(cx)));
    assert_eq!(host.detents.get(), 0);
    let y = press(&shell, cx, 2);
    drag_to(&shell, cx, X, y + ROW_PITCH);
    assert_eq!(host.detents.get(), 1);
    shell.update(cx, |shell, cx| assert!(shell.cancel_drag(cx)));
    assert_eq!(host.detents.get(), 1);
    assert_eq!(host.moves.get(), 0);
}

#[gpui::test]
fn crossing_the_pinned_line_gives_a_click(cx: &mut TestAppContext) {
    let (shell, host) = shell_with(cx, &[1], &[2, 3], Folders::default());
    let y = press(&shell, cx, 1);
    drag_to(&shell, cx, X, y + 3. * ROW_PITCH);
    let down = host.detents.get();
    assert!(down >= 1, "no click crossing into Today");
    drag_to(&shell, cx, X, y + 3. * ROW_PITCH + 3.);
    assert_eq!(host.detents.get(), down);
    drag_to(&shell, cx, X, y);
    assert!(
        host.detents.get() > down,
        "no click crossing back to the pinned tabs"
    );
}

#[gpui::test]
fn going_into_a_folder_gives_a_click(cx: &mut TestAppContext) {
    let docs = [(20, ("Docs".into(), true))];
    let folders = Folders {
        folders: docs.into(),
        ..Default::default()
    };
    let (shell, host) = shell_with(cx, &[20, 21, 22], &[4], folders);
    let y = press(&shell, cx, 22);
    drag_to(&shell, cx, X, y - ROW_PITCH);
    assert_eq!(host.detents.get(), 1);
    drag_to(&shell, cx, X + 20., y - ROW_PITCH);
    assert_eq!(host.detents.get(), 2);
    drag_to(&shell, cx, X + 40., y - ROW_PITCH);
    assert_eq!(host.detents.get(), 2);
    drag_to(&shell, cx, X - 10., y - ROW_PITCH);
    assert_eq!(host.detents.get(), 3);
}

#[gpui::test]
fn each_tile_passed_gives_a_click(cx: &mut TestAppContext) {
    let (shell, host) = shell_with(cx, &[], &[1, 2], Folders::default());
    shell.update(cx, |shell, cx| {
        shell.set_favorites(vec![(10, 0), (11, 0), (12, 0)], cx)
    });
    let middle = |shell: &gpui::Entity<Shell>, cx: &mut TestAppContext, index: usize| {
        shell.update(cx, |shell, _| {
            let [left, top, width] = shell.tile_places(3)[index];
            (
                left + width / 2.,
                shell.tiles_top() + top + TILE_HEIGHT / 2.,
            )
        })
    };
    let (x, y) = middle(&shell, cx, 0);
    shell.update(cx, |shell, _| shell.press_tile(10, at(x, y)));
    let (x, y) = middle(&shell, cx, 1);
    drag_to(&shell, cx, x, y);
    assert_eq!(host.detents.get(), 1);
    drag_to(&shell, cx, x + 3., y + 2.);
    assert_eq!(host.detents.get(), 1);
    let (x, y) = middle(&shell, cx, 2);
    drag_to(&shell, cx, x, y);
    assert_eq!(host.detents.get(), 2);
    let y = shell.update(cx, |shell, _| row_y(shell, 2));
    drag_to(&shell, cx, X, y);
    assert_eq!(host.detents.get(), 3);
}
