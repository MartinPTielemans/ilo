use std::rc::Rc;

use gpui::{AppContext, Entity, TestAppContext};

use crate::shell::{Command, FavoritesScope, Folders, Shell, change_keys, recorder::Recorder};

fn shell_with_spaces(cx: &mut TestAppContext) -> (Entity<Shell>, Rc<Recorder>) {
    let host = Rc::new(Recorder::default());
    let shell = cx.new(|cx| Shell::new(host.clone(), cx));
    shell.update(cx, |shell, cx| {
        shell.set_spaces(
            vec![
                (
                    1,
                    "Space 1".into(),
                    None,
                    7,
                    "".into(),
                    "".into(),
                    "".into(),
                ),
                (
                    2,
                    "Space 2".into(),
                    None,
                    7,
                    "".into(),
                    "".into(),
                    "".into(),
                ),
                (
                    3,
                    "Space 3".into(),
                    None,
                    8,
                    "".into(),
                    "".into(),
                    "".into(),
                ),
            ],
            cx,
        );
        for (space, tab) in [(1, 11), (2, 12), (3, 13)] {
            shell.set_tabs(
                space,
                Vec::new(),
                vec![tab],
                Vec::new(),
                Folders::default(),
                cx,
            );
        }
        shell.set_space(1, cx);
    });
    (shell, host)
}

fn favorites(shell: &Entity<Shell>, cx: &mut TestAppContext) -> Vec<u64> {
    shell.read_with(cx, |shell, _| shell.favorites().to_vec())
}

fn first_tab(
    shell: &Entity<Shell>,
    host: &Recorder,
    cx: &mut TestAppContext,
    space: u64,
) -> String {
    shell.update(cx, |shell, cx| shell.set_space(space, cx));
    host.take();
    shell.update(cx, |shell, cx| shell.run(Command::SelectTab(0), "ui", cx));
    host.take().join(", ")
}

#[test]
fn the_choices_are_listed_as_the_core_numbers_them() {
    let titles: Vec<_> = FavoritesScope::ALL
        .iter()
        .map(|scope| scope.title())
        .collect();
    assert_eq!(
        titles,
        [
            "In Every Space",
            "In Each Profile's Spaces",
            "In Each Space"
        ]
    );
    for (number, scope) in FavoritesScope::ALL.into_iter().enumerate() {
        assert_eq!(scope.to_core(), number as i32);
        assert_eq!(FavoritesScope::from_core(number as i32), scope);
    }
    assert_eq!(FavoritesScope::default(), FavoritesScope::Profile);
    assert_eq!(FavoritesScope::from_core(9), FavoritesScope::Profile);
    assert_eq!(FavoritesScope::from_core(-1), FavoritesScope::Profile);
}

#[gpui::test]
fn a_profiles_spaces_share_its_favorites(cx: &mut TestAppContext) {
    let (shell, host) = shell_with_spaces(cx);
    shell.update(cx, |shell, cx| {
        shell.set_favorites(vec![(40, 7), (41, 7), (42, 8)], cx)
    });
    assert_eq!(favorites(&shell, cx), [40, 41]);
    assert_eq!(first_tab(&shell, &host, cx, 2), "select 40");
    assert_eq!(favorites(&shell, cx), [40, 41]);
    assert_eq!(first_tab(&shell, &host, cx, 3), "select 42");
    assert_eq!(favorites(&shell, cx), [42]);
}

#[gpui::test]
fn each_space_shows_its_own_favorites(cx: &mut TestAppContext) {
    let (shell, host) = shell_with_spaces(cx);
    shell.update(cx, |shell, cx| {
        shell.set_favorites(vec![(50, 1), (51, 1), (52, 2), (53, 3)], cx)
    });
    assert_eq!(favorites(&shell, cx), [50, 51]);
    assert_eq!(first_tab(&shell, &host, cx, 1), "select 50");
    assert_eq!(first_tab(&shell, &host, cx, 2), "select 52");
    assert_eq!(favorites(&shell, cx), [52]);
    assert_eq!(first_tab(&shell, &host, cx, 3), "select 53");
}

#[gpui::test]
fn every_space_shows_the_same_sites_in_each_profiles_tabs(cx: &mut TestAppContext) {
    let (shell, host) = shell_with_spaces(cx);
    shell.update(cx, |shell, cx| {
        shell.set_favorites(vec![(60, 7), (61, 8), (62, 7), (63, 8)], cx)
    });
    assert_eq!(favorites(&shell, cx), [60, 62]);
    assert_eq!(first_tab(&shell, &host, cx, 3), "select 61");
    assert_eq!(favorites(&shell, cx), [61, 63]);
}

#[gpui::test]
fn a_change_of_scope_swaps_the_tiles_of_the_space_shown(cx: &mut TestAppContext) {
    let (shell, host) = shell_with_spaces(cx);
    shell.update(cx, |shell, cx| {
        shell.set_favorites(vec![(40, 7), (41, 7)], cx)
    });
    assert_eq!(favorites(&shell, cx), [40, 41]);
    shell.update(cx, |shell, cx| {
        shell.set_favorites(vec![(40, 1), (41, 1), (70, 2), (71, 2)], cx)
    });
    assert_eq!(favorites(&shell, cx), [40, 41]);
    assert_eq!(first_tab(&shell, &host, cx, 2), "select 70");
    shell.update(cx, |shell, cx| {
        shell.set_favorites(vec![(40, 7), (41, 7)], cx)
    });
    assert_eq!(favorites(&shell, cx), [40, 41]);
    assert_eq!(first_tab(&shell, &host, cx, 2), "select 40");
}

#[gpui::test]
fn the_numbers_can_leave_the_favorites_out(cx: &mut TestAppContext) {
    let (shell, host) = shell_with_spaces(cx);
    shell.update(cx, |shell, cx| {
        shell.set_favorites(vec![(40, 7), (41, 7)], cx)
    });
    assert_eq!(first_tab(&shell, &host, cx, 1), "select 40");
    cx.update(|cx| change_keys(cx, |keys| keys.set_favorites_numbered(false)));
    assert_eq!(first_tab(&shell, &host, cx, 1), "select 11");
    shell.update(cx, |shell, cx| shell.run(Command::SelectTab(1), "ui", cx));
    assert!(host.take().is_empty());
    cx.update(|cx| change_keys(cx, |keys| keys.set_favorites_numbered(true)));
    assert_eq!(first_tab(&shell, &host, cx, 1), "select 40");
}

#[gpui::test]
fn the_last_tab_can_be_the_ninth(cx: &mut TestAppContext) {
    let (shell, host) = shell_with_spaces(cx);
    let today = |count: u64| (100..100 + count).collect::<Vec<u64>>();
    let ninth = |shell: &Entity<Shell>, cx: &mut TestAppContext| {
        host.take();
        shell.update(cx, |shell, cx| {
            shell.run(Command::SelectLastTab, "page", cx)
        });
        host.take().join(", ")
    };
    shell.update(cx, |shell, cx| {
        shell.set_favorites(vec![(40, 7), (41, 7)], cx);
        shell.set_tabs(1, Vec::new(), today(10), Vec::new(), Folders::default(), cx);
    });
    assert_eq!(ninth(&shell, cx), "select 109");
    cx.update(|cx| change_keys(cx, |keys| keys.set_last_tab_ninth(true)));
    assert_eq!(ninth(&shell, cx), "select 106");
    cx.update(|cx| change_keys(cx, |keys| keys.set_favorites_numbered(false)));
    assert_eq!(ninth(&shell, cx), "select 108");
    shell.update(cx, |shell, cx| {
        shell.set_tabs(1, Vec::new(), today(5), Vec::new(), Folders::default(), cx);
    });
    assert_eq!(ninth(&shell, cx), "");
    cx.update(|cx| change_keys(cx, |keys| keys.reset_all()));
    assert_eq!(ninth(&shell, cx), "select 104");
}
