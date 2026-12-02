use std::{collections::HashMap, time::Duration};

use gpui::{AppContext, TestAppContext};

use super::detents::{X, drag_to, press, row_y};
use super::{EDGE_WAIT, SPLIT_REST};
use crate::shell::{Folders, Place, Shell, Slot, recorder::Recorder};

fn shell(cx: &mut TestAppContext) -> (gpui::Entity<Shell>, std::rc::Rc<Recorder>) {
    let host = std::rc::Rc::new(Recorder::default());
    let shell = cx.new(|cx| Shell::new(host.clone(), cx));
    shell.update(cx, |shell, cx| {
        let space = |id, name: &str, agent: &str| {
            (id, name.into(), None, 0, "".into(), agent.into(), "".into())
        };
        let spaces = vec![
            space(1, "One", ""),
            space(2, "Two", ""),
            space(9, "Agent", "claude"),
        ];
        shell.set_spaces(spaces, cx);
        shell.set_space(1, cx);
        shell.set_tabs(
            1,
            Vec::new(),
            vec![3, 4],
            Vec::new(),
            Folders::default(),
            cx,
        );
        shell.set_tabs(2, vec![5], vec![6], Vec::new(), Folders::default(), cx);
    });
    (shell, host)
}

fn wait(cx: &mut TestAppContext) {
    cx.executor().advance_clock(EDGE_WAIT);
    cx.run_until_parked();
}

#[gpui::test]
fn a_row_held_at_the_edge_pages_to_the_next_space_and_drops_there(cx: &mut TestAppContext) {
    let (shell, host) = shell(cx);
    let y = press(&shell, cx, 4);
    let width = shell.read_with(cx, |shell, _| shell.width());
    drag_to(&shell, cx, X, y + 10.);
    drag_to(&shell, cx, width - 10., y + 10.);
    cx.run_until_parked();
    assert!(host.shown.take().is_empty(), "paged at once");
    wait(cx);
    assert_eq!(host.shown.take(), [2]);
    shell.update(cx, |shell, cx| shell.set_space(2, cx));
    assert!(shell.read_with(cx, |shell, _| shell.dragging() == Some(Slot::Tab(4))));
    let today = shell.read_with(cx, |shell, _| row_y(shell, 6));
    drag_to(&shell, cx, X, today);
    wait(cx);
    assert!(host.shown.take().is_empty());
    let to = shell.read_with(cx, |shell, _| shell.drag.as_ref().map(|drag| drag.to));
    assert!(to == Some(Place::List(false, 0)), "not at the top of Today");
    host.take_edits();
    shell.update(cx, |shell, cx| shell.drop_row(cx));
    assert_eq!(host.take_edits(), ["space 4 2"]);
    assert!(shell.read_with(cx, |shell, _| shell.drag.is_none()));
}

#[gpui::test]
fn a_row_held_at_the_edge_over_another_rests_on_no_split(cx: &mut TestAppContext) {
    let (shell, host) = shell(cx);
    let y = press(&shell, cx, 4);
    let width = shell.read_with(cx, |shell, _| shell.width());
    let three = shell.read_with(cx, |shell, _| row_y(shell, 3));
    let onto = |cx: &mut TestAppContext| {
        shell.read_with(cx, |shell, _| {
            shell.drag.as_ref().and_then(|drag| drag.onto)
        })
    };
    drag_to(&shell, cx, X, y + 10.);
    drag_to(&shell, cx, X, three);
    cx.executor().advance_clock(SPLIT_REST / 2);
    drag_to(&shell, cx, width - 10., three);
    cx.executor()
        .advance_clock(EDGE_WAIT - Duration::from_millis(1));
    cx.run_until_parked();
    assert_eq!(onto(cx), None, "joined 3 at the edge");
    wait(cx);
    assert_eq!(host.shown.take(), [2]);
    assert_eq!(onto(cx), None, "joined 3 as it paged");
}

#[gpui::test]
fn the_edge_pages_either_way_but_not_into_an_agents_space(cx: &mut TestAppContext) {
    let (shell, host) = shell(cx);
    let y = press(&shell, cx, 3);
    let width = shell.read_with(cx, |shell, _| shell.width());
    drag_to(&shell, cx, X, y + 10.);
    drag_to(&shell, cx, width - 10., y + 10.);
    wait(cx);
    assert_eq!(host.shown.take(), [2]);
    shell.update(cx, |shell, cx| shell.set_space(2, cx));
    wait(cx);
    assert!(host.shown.take().is_empty());
    drag_to(&shell, cx, 10., y + 10.);
    wait(cx);
    assert_eq!(host.shown.take(), [1]);
    shell.update(cx, |shell, cx| shell.set_space(1, cx));
    drag_to(&shell, cx, X, y);
    drag_to(&shell, cx, width - 10., y);
    wait(cx);
    shell.update(cx, |shell, cx| shell.set_space(2, cx));
    let pinned = shell.read_with(cx, |shell, _| row_y(shell, 5));
    drag_to(&shell, cx, X, pinned);
    host.take_edits();
    shell.update(cx, |shell, cx| shell.drop_row(cx));
    let edits = host.take_edits();
    assert!(edits.contains(&"space 3 2".to_string()), "{edits:?}");
    assert!(edits.contains(&"pinned 3 true".to_string()), "{edits:?}");
}

#[gpui::test]
fn a_folder_held_at_the_edge_goes_under_the_next_spaces_pinned_tabs(cx: &mut TestAppContext) {
    let (shell, host) = shell(cx);
    let folders = Folders {
        folders: HashMap::from([(7, ("Docs".into(), true))]),
        parents: HashMap::from([(8, 7)]),
        ..Default::default()
    };
    shell.update(cx, |shell, cx| {
        shell.set_tabs(1, vec![7, 8], vec![3, 4], Vec::new(), folders, cx)
    });
    let y = press(&shell, cx, 7);
    let width = shell.read_with(cx, |shell, _| shell.width());
    drag_to(&shell, cx, X, y + 10.);
    drag_to(&shell, cx, width - 10., y + 10.);
    wait(cx);
    assert_eq!(host.shown.take(), [2]);
    shell.update(cx, |shell, cx| shell.set_space(2, cx));
    assert!(shell.read_with(cx, |shell, _| shell.dragging() == Some(Slot::Tab(7))));
    let today = shell.read_with(cx, |shell, _| row_y(shell, 6));
    drag_to(&shell, cx, X, today);
    let to = shell.read_with(cx, |shell, _| shell.drag.as_ref().map(|drag| drag.to));
    assert!(
        to == Some(Place::List(true, 1)),
        "not under the pinned tabs"
    );
    host.take_edits();
    shell.update(cx, |shell, cx| shell.drop_row(cx));
    assert_eq!(host.take_edits(), ["space folder 7 2"]);
}

#[gpui::test]
fn a_row_dragged_over_the_page_pages_nowhere(cx: &mut TestAppContext) {
    let (shell, host) = shell(cx);
    let width = shell.read_with(cx, |shell, _| shell.width());
    let over_page = |cx: &mut TestAppContext| {
        shell.read_with(cx, |shell, _| {
            shell.drag.as_ref().map(|drag| drag.over_page.is_some())
        })
    };
    let y = press(&shell, cx, 4);
    drag_to(&shell, cx, X, y + 10.);
    drag_to(&shell, cx, width - 10., y + 10.);
    drag_to(&shell, cx, width + 300., y + 10.);
    assert_eq!(over_page(cx), Some(false));
    wait(cx);
    wait(cx);
    assert!(host.shown.take().is_empty(), "paged from over the page");
    drag_to(&shell, cx, width - 10., y + 10.);
    wait(cx);
    assert_eq!(host.shown.take(), [2]);
    shell.update(cx, |shell, cx| {
        shell.cancel_drag(cx);
        shell.set_space(1, cx);
        shell.set_selected(3, cx);
        shell.viewport = gpui::size(gpui::px(1200.), gpui::px(800.));
    });
    cx.run_until_parked();
    host.take();
    let y = press(&shell, cx, 4);
    drag_to(&shell, cx, X, y + 10.);
    drag_to(&shell, cx, width - 10., y + 10.);
    drag_to(&shell, cx, width + 300., y + 10.);
    assert_eq!(over_page(cx), Some(true));
    wait(cx);
    wait(cx);
    assert!(host.shown.take().is_empty(), "paged from the targets");
    drag_to(&shell, cx, width - 10., y + 10.);
    assert_eq!(over_page(cx), Some(false));
    wait(cx);
    assert_eq!(host.shown.take(), [2]);
}

#[gpui::test]
fn a_row_off_the_edge_before_its_page_comes_still_drops_there(cx: &mut TestAppContext) {
    let (shell, host) = shell(cx);
    let y = press(&shell, cx, 4);
    let width = shell.read_with(cx, |shell, _| shell.width());
    drag_to(&shell, cx, X, y + 10.);
    drag_to(&shell, cx, width - 10., y + 10.);
    wait(cx);
    assert_eq!(host.shown.take(), [2]);
    drag_to(&shell, cx, X, y);
    shell.update(cx, |shell, cx| shell.set_space(2, cx));
    assert!(shell.read_with(cx, |shell, _| shell.dragging() == Some(Slot::Tab(4))));
    host.take_edits();
    shell.update(cx, |shell, cx| shell.drop_row(cx));
    assert_eq!(host.take_edits(), ["space 4 2"]);
}

#[gpui::test]
fn a_drag_another_space_ends_is_put_back(cx: &mut TestAppContext) {
    let (shell, host) = shell(cx);
    let y = press(&shell, cx, 4);
    drag_to(&shell, cx, X, y + 10.);
    drag_to(&shell, cx, X, y + 40.);
    shell.update(cx, |shell, cx| shell.set_space(2, cx));
    let (dragging, putting_back) =
        shell.read_with(cx, |shell, _| (shell.drag.is_some(), shell.putting_back));
    assert!(
        !dragging && putting_back,
        "the drag stopped without going back"
    );
    host.take_edits();
    shell.update(cx, |shell, cx| shell.drop_row(cx));
    assert!(host.take_edits().is_empty());
}

#[gpui::test]
fn a_row_paged_to_another_space_rests_on_no_split(cx: &mut TestAppContext) {
    let (shell, host) = shell(cx);
    let y = press(&shell, cx, 4);
    let width = shell.read_with(cx, |shell, _| shell.width());
    drag_to(&shell, cx, X, y + 10.);
    drag_to(&shell, cx, width - 10., y + 10.);
    wait(cx);
    assert_eq!(host.shown.take(), [2]);
    shell.update(cx, |shell, cx| shell.set_space(2, cx));
    let six = shell.read_with(cx, |shell, _| row_y(shell, 6));
    drag_to(&shell, cx, X, six);
    cx.executor().advance_clock(SPLIT_REST * 2);
    cx.run_until_parked();
    let onto = shell.read_with(cx, |shell, _| {
        shell.drag.as_ref().and_then(|drag| drag.onto)
    });
    assert_eq!(onto, None, "joined 6 in the Space it was paged to");
}
