use std::rc::Rc;

use gpui::{AppContext, Entity, TestAppContext};

use crate::shell::{BLANK_ICON, BLANK_WINDOW, Command, Folders, Shell, recorder::Recorder};
use crate::space_icon::SpaceIcon;

fn blank(cx: &mut TestAppContext) -> (Entity<Shell>, Rc<Recorder>) {
    let host = Rc::new(Recorder::default());
    let browser = host.clone();
    let shell = cx.new(|cx| Shell::blank_window(browser, 9, 1, None, cx));
    shell.update(cx, |shell, cx| {
        let work = (1, "Work".into(), None, 1, "".into(), "".into(), "".into());
        let other = (
            2,
            "Other profile".into(),
            None,
            2,
            "".into(),
            "".into(),
            "".into(),
        );
        let agent = (
            3,
            "Agent".into(),
            None,
            1,
            "".into(),
            "claude".into(),
            "".into(),
        );
        let themed = (
            4,
            "Themed".into(),
            None,
            1,
            "".into(),
            "".into(),
            "x=0.2 y=0.3".into(),
        );
        shell.set_spaces(vec![work, other, agent, themed], cx);
        shell.set_tabs(
            9,
            Vec::new(),
            vec![90, 91],
            Vec::new(),
            Folders::default(),
            cx,
        );
        shell.set_selected(90, cx);
    });
    (shell, host)
}

#[gpui::test]
fn a_blank_window_shows_its_own_space_alone(cx: &mut TestAppContext) {
    let (shell, host) = blank(cx);
    shell.read_with(cx, |shell, _| {
        assert_eq!(
            shell.spaces.len(),
            1,
            "the user's Spaces came into the Blank Window"
        );
        let space = &shell.spaces[0];
        assert_eq!((space.id, space.name.as_ref()), (9, BLANK_WINDOW));
        assert_eq!(space.icon.as_ref(), BLANK_ICON);
        assert!(matches!(SpaceIcon::parse(&space.icon), SpaceIcon::Glyph(_)));
        assert!(shell.one_space() && !shell.private());
    });
    assert!(
        host.menu_bar.borrow().spaces.is_empty(),
        "the Spaces menu lists the user's Spaces"
    );
    shell.update(cx, |shell, cx| shell.run(Command::ViewLibrary, "ui", cx));
    assert!(
        !shell.read_with(cx, |shell, _| shell.library_open),
        "the Library opened"
    );
    shell.update(cx, |shell, cx| shell.set_favorites(vec![(90, 1)], cx));
    assert!(
        shell.read_with(cx, |shell, _| shell.favorites.is_empty()),
        "it took favorites"
    );
}

#[gpui::test]
fn ctrl_cmd_n_is_the_macs_blank_window(cx: &mut TestAppContext) {
    let keys = crate::shell::UserKeys::default();
    let command = keys.command_for("ctrl-cmd-n", true);
    match crate::shell::OFF_THE_MAC {
        false => assert_eq!(command, Some(Command::NewBlankWindow)),
        true => assert_ne!(command, Some(Command::NewBlankWindow)),
    }
    let (shell, host) = blank(cx);
    host.take();
    shell.update(cx, |shell, cx| shell.run(Command::NewBlankWindow, "ui", cx));
    assert!(host.take().contains(&"new blank window".to_string()));
}
