use std::rc::Rc;

use gpui::{Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext, point, px};

use crate::shell::{
    Folders, NAME_HEIGHT, ROW_PITCH, Shell, Slot, SpaceEntry, recorder::Recorder, rows::given_name,
};
use crate::tokens::shell::BLOCK_GAP;

fn space(id: u64, name: &str, icon: &str) -> SpaceEntry {
    (
        id,
        name.to_string().into(),
        None,
        1,
        icon.to_string().into(),
        "".into(),
        "".into(),
    )
}

fn window(
    cx: &mut TestAppContext,
    spaces: Vec<SpaceEntry>,
) -> (Entity<Shell>, &mut VisualTestContext, Rc<Recorder>) {
    let host = Rc::new(Recorder::default());
    let browser = host.clone();
    let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
    shell.update(cx, |shell, cx| {
        let first = spaces[0].0;
        shell.set_spaces(spaces, cx);
        shell.set_space(first, cx);
        shell.set_tabs(
            first,
            vec![10],
            vec![11],
            Vec::new(),
            Folders::default(),
            cx,
        );
        shell.set_selected(10, cx);
    });
    cx.run_until_parked();
    host.take();
    (shell, cx, host)
}

fn first_row(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> f32 {
    shell.read_with(cx, |shell, _| shell.layout()[&Slot::Tab(10)])
}

fn empty_space_menu(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    host: &Recorder,
) -> Vec<String> {
    let y = shell.read_with(cx, |shell, _| {
        let last = shell.layout().into_values().fold(0., f32::max);
        shell.drawn_list_top() + last + ROW_PITCH + 40.
    });
    host.menus.borrow_mut().clear();
    cx.simulate_mouse_down(
        point(px(100.), px(y)),
        MouseButton::Right,
        Modifiers::none(),
    );
    cx.simulate_mouse_up(
        point(px(100.), px(y)),
        MouseButton::Right,
        Modifiers::none(),
    );
    cx.run_until_parked();
    let menus = host.menus.borrow();
    let Some(menu) = menus.last() else {
        return Vec::new();
    };
    menu.iter().map(|(title, _)| title.to_string()).collect()
}

#[gpui::test]
fn under_the_favorites_the_rows_rise_less(cx: &mut TestAppContext) {
    let (shell, cx, _) = window(cx, vec![space(1, "Space 1", "")]);
    shell.update(cx, |shell, cx| shell.set_favorites(vec![(30, 1)], cx));
    cx.run_until_parked();
    assert_eq!(first_row(&shell, cx), BLOCK_GAP);
}

#[gpui::test]
fn a_named_space_or_one_of_two_keeps_its_name_row(cx: &mut TestAppContext) {
    let cases = [
        vec![space(1, "Work", "")],
        vec![space(1, "Space 1", "glyph:star")],
        vec![space(1, "Space 1", ""), space(2, "Space 2", "")],
    ];
    for spaces in cases {
        let what = format!("{spaces:?}");
        let (shell, cx, host) = window(cx, spaces);
        assert_eq!(
            first_row(&shell, cx),
            NAME_HEIGHT,
            "{what} hid its name row"
        );
        let menu = empty_space_menu(&shell, cx, &host);
        assert!(
            !menu.iter().any(|title| title.ends_with("Space Header")),
            "{what}: {menu:?}"
        );
    }
}

#[gpui::test]
fn renaming_shows_the_name_row_for_its_field(cx: &mut TestAppContext) {
    let (shell, cx, _) = window(cx, vec![space(1, "Space 1", "")]);
    shell.update(cx, |shell, cx| shell.rename_space(1, cx));
    cx.run_until_parked();
    assert_eq!(first_row(&shell, cx), NAME_HEIGHT, "the field has no row");
    shell.update_in(cx, |shell, window, cx| shell.cancel_name(window, cx));
    cx.run_until_parked();
    assert_eq!(first_row(&shell, cx), BLOCK_GAP);
}

#[test]
fn only_the_names_ilo_gives_count_as_none() {
    assert!(given_name("Space 1") && given_name("Space 12"));
    for name in ["Space", "Space ", "Space 1a", "Work", "", "space 1"] {
        assert!(!given_name(name), "{name:?}");
    }
}
