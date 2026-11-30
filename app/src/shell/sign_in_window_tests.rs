use std::rc::Rc;

use gpui::{Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext, point, px};

use crate::shell::{Command, Folders, Page, Shell, recorder::Recorder};
use crate::tokens::shell::SIGN_IN_BAR;

const PAGE: &str = "https://claude.example.test/oauth/authorize?code=true&state=made-up-state-0003";

fn sign_in_window(
    cx: &mut TestAppContext,
) -> (Entity<Shell>, &mut VisualTestContext, Rc<Recorder>) {
    let host = Rc::new(Recorder::default());
    let browser = host.clone();
    let (shell, cx) = cx.add_window_view(|_, cx| Shell::sign_in_window(browser, 9, 1, cx));
    shell.update(cx, |shell, cx| {
        shell.set_sign_in_title("Sign in to Claude".into(), cx);
        shell.set_tabs(9, Vec::new(), vec![10], Vec::new(), Folders::default(), cx);
        shell.set_selected(10, cx);
        let page = Page {
            url: PAGE.into(),
            ..Page::default()
        };
        shell.set_page(10, page, cx);
        shell.set_title(10, PAGE.into(), cx);
    });
    cx.run_until_parked();
    host.take();
    (shell, cx, host)
}

#[gpui::test]
fn it_is_one_page_under_its_title_and_address(cx: &mut TestAppContext) {
    let (shell, cx, host) = sign_in_window(cx);
    shell.update(cx, |shell, _| {
        assert!(shell.sidebar_hidden);
        assert_eq!(shell.sign_in_title().as_deref(), Some("Sign in to Claude"));
        let viewport = shell.viewport;
        assert_eq!(shell.card_frames(viewport).0.top(), px(SIGN_IN_BAR));
    });
    assert_eq!(*host.window_title.borrow(), "Sign in to Claude");
    assert!(!host.take().iter().any(|asked| asked == "little drawn"));
}

#[gpui::test]
fn nothing_edits_its_address(cx: &mut TestAppContext) {
    let (shell, cx, host) = sign_in_window(cx);
    for command in [
        Command::EditUrl,
        Command::NewTab,
        Command::OpenInMainWindow,
        Command::NewLittleWindow,
        Command::ToggleDeveloperMode,
        Command::SiteControls,
    ] {
        shell.update(cx, |shell, cx| shell.run(command, "key", cx));
        cx.run_until_parked();
        assert_eq!(host.take(), Vec::<String>::new(), "{command:?}");
        assert!(
            shell.read_with(cx, |shell, _| !shell.offers(command)),
            "{command:?}"
        );
    }
    assert!(shell.read_with(cx, |shell, _| shell.offers(Command::Reload)));
}

#[gpui::test]
fn command_w_closes_it_and_escape_doesnt(cx: &mut TestAppContext) {
    let (shell, cx, host) = sign_in_window(cx);
    let closed = shell.update(cx, |shell, cx| shell.escape_unused(cx));
    assert!(!closed);
    assert_eq!(host.take(), Vec::<String>::new());
    shell.update(cx, |shell, cx| shell.run(Command::CloseTab, "key", cx));
    assert_eq!(host.take(), ["close window"]);
}

#[gpui::test]
fn it_takes_no_spaces_look(cx: &mut TestAppContext) {
    let (shell, cx, _) = sign_in_window(cx);
    shell.update(cx, |shell, cx| {
        let space = (1, "One".into(), Some(7), 1, "".into(), "".into(), "".into());
        shell.set_spaces(vec![space], cx);
    });
    shell.read_with(cx, |shell, _| {
        let own: Vec<_> = (shell.spaces.iter())
            .map(|space| (space.id, space.name.to_string(), space.color))
            .collect();
        assert_eq!(own, [(9, String::new(), None)]);
    });
}

#[gpui::test]
fn no_line_names_its_address(cx: &mut TestAppContext) {
    crate::heard::listen();
    crate::agents::sign_in::set_quiet_for_test(10, true);
    let (shell, cx, _) = sign_in_window(cx);
    for loading in [true, false] {
        shell.update(cx, |shell, cx| {
            let page = Page {
                url: PAGE.into(),
                loading,
                ..Page::default()
            };
            shell.set_page(10, page, cx);
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
    }
    cx.simulate_resize(gpui::size(px(600.), px(800.)));
    cx.update(|window, cx| window.draw(cx).clear(cx));
    crate::agents::sign_in::set_quiet_for_test(10, false);
    let lines = crate::heard::take();
    for part in [
        "claude.example.test",
        "example.test",
        "oauth/authorize",
        "made-up-state",
    ] {
        let named = lines.iter().find(|line| line.contains(part));
        assert_eq!(named, None, "{part}");
    }
}

#[gpui::test]
fn its_address_is_whole_and_selectable(cx: &mut TestAppContext) {
    let (shell, cx, _) = sign_in_window(cx);
    let selection = shell.read_with(cx, |shell, _| {
        let little = shell.little.as_ref().unwrap();
        little.sign_in.as_ref().unwrap().selection.clone()
    });
    let at = |index: usize| {
        let layout = selection.drawn(0, 0).expect("the address drawn");
        let place = layout.position_for_index(index).expect("laid out");
        point(place.x + px(1.), place.y + layout.line_height() / 2.)
    };
    let host_end = "https://claude.example.test".len();
    let (from, to) = (at(0), at(host_end));
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(
        selection.copied().as_deref(),
        Some("https://claude.example.test")
    );
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.url(10).to_string()),
        PAGE
    );
}
