use std::rc::Rc;

use gpui::{TestAppContext, VisualTestContext};

use crate::shell::{Folders, Shell, TILE_HEIGHT, recorder::Recorder};

fn with_tiles(
    cx: &mut TestAppContext,
) -> (gpui::Entity<Shell>, &mut VisualTestContext, Rc<Recorder>) {
    let host = Rc::new(Recorder::default());
    let browser = host.clone();
    let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
    shell.update(cx, |shell, cx| {
        shell.set_spaces(
            vec![(1, "Space".into(), None, 1, "".into(), "".into(), "".into())],
            cx,
        );
        shell.set_space(1, cx);
        shell.set_favorites(vec![(10, 1), (11, 1), (12, 1)], cx);
        for (tab, title) in [(10, "YouTube"), (11, "X"), (12, "Proton Mail: Sign-in")] {
            shell.set_title(tab, title.into(), cx);
        }
    });
    cx.run_until_parked();
    (shell, cx, host)
}

#[gpui::test]
fn the_tiles_take_arcs_rows(cx: &mut TestAppContext) {
    let (shell, cx, _) = with_tiles(cx);
    let rows = |width: f32, count: usize, cx: &mut VisualTestContext| {
        shell.update(cx, |shell, _| shell.sidebar_width = width);
        let places = shell.read_with(cx, |shell, _| shell.tile_places(count));
        let mut rows: Vec<usize> = Vec::new();
        let mut top = None;
        for [_, place_top, _] in &places {
            match top == Some(*place_top) {
                true => *rows.last_mut().unwrap() += 1,
                false => rows.push(1),
            }
            top = Some(*place_top);
        }
        rows
    };
    for (count, want) in [
        (1, vec![1]),
        (2, vec![2]),
        (3, vec![3]),
        (4, vec![4]),
        (5, vec![3, 2]),
        (6, vec![3, 3]),
        (7, vec![4, 3]),
        (8, vec![4, 4]),
        (9, vec![3, 3, 3]),
    ] {
        assert_eq!(rows(347., count, cx), want, "{count} at 347");
    }
    for (width, count, want) in [
        (230., 4, vec![4]),
        (227., 4, vec![2, 2]),
        (200., 3, vec![3]),
        (200., 4, vec![2, 2]),
        (200., 5, vec![3, 2]),
        (140., 3, vec![2, 1]),
        (100., 2, vec![1, 1]),
    ] {
        assert_eq!(rows(width, count, cx), want, "{count} at {width}");
    }

    shell.update(cx, |shell, _| shell.sidebar_width = 228.);
    let places = shell.read_with(cx, |shell, _| shell.tile_places(5));
    assert!(
        places.iter().all(|place| place[2] == places[0][2]),
        "{places:?}"
    );
    assert_eq!(places[3][0], places[0][0]);
    assert!(
        places.iter().all(|place| (place[0] * 2.).fract() == 0.),
        "{places:?}"
    );
    assert_eq!(places[1][1] - places[0][1], 0.);
    assert_eq!(places[3][1], TILE_HEIGHT + crate::shell::TILE_GAP);
}

fn with_split_tile(
    cx: &mut TestAppContext,
) -> (gpui::Entity<Shell>, &mut VisualTestContext, Rc<Recorder>) {
    let host = Rc::new(Recorder::default());
    let browser = host.clone();
    let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
    shell.update(cx, |shell, cx| {
        shell.set_spaces(
            vec![(1, "Space".into(), None, 1, "".into(), "".into(), "".into())],
            cx,
        );
        shell.set_space(1, cx);
        shell.set_tabs(1, Vec::new(), vec![1], Vec::new(), Folders::default(), cx);
        let split = crate::shell::Split {
            tabs: vec![10, 11],
            ..Default::default()
        };
        shell.set_split_favorites(
            vec![(10, 1), (11, 1), (12, 1)],
            vec![split],
            [(10, 11)].into(),
            cx,
        );
        for (tab, title) in [(10, "Q4 plan"), (11, "Standup notes"), (12, "Inbox")] {
            shell.set_title(tab, title.into(), cx);
        }
        shell.set_selected(1, cx);
    });
    cx.run_until_parked();
    (shell, cx, host)
}

#[gpui::test]
fn closing_a_favorite_split_closes_its_pages_and_keeps_its_tile(cx: &mut TestAppContext) {
    let (shell, cx, host) = with_split_tile(cx);
    shell.update(cx, |shell, cx| {
        shell.set_selected(11, cx);
        shell.run(crate::shell::Command::CloseTab, "ui", cx);
    });
    assert_eq!(host.split_closes.take(), [11]);
}
