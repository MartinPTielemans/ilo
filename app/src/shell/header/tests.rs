use std::rc::Rc;

use gpui::{
    AppContext, Bounds, Entity, Modifiers, MouseButton, NavigationDirection, TestAppContext,
    VisualTestContext, point, px, size,
};

use crate::{
    shell::{Command, Folders, Page, Shell, recorder::Recorder},
    site_controls::Place,
};

fn shell_with(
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

#[gpui::test]
fn site_controls_open_under_the_url_field(cx: &mut TestAppContext) {
    let (shell, host) = shell_with(cx, &[], &[1, 2], Folders::default());
    shell.update(cx, |shell, cx| {
        shell.set_selected(2, cx);
        shell.run(Command::SiteControls, "ui", cx);
    });
    let button = Bounds::new(point(px(191.), px(47.)), size(px(30.), px(30.)));
    let field = Bounds::new(point(px(8.), px(44.)), size(px(212.), px(36.)));
    assert_eq!(
        host.site_controls.take(),
        [(2, Place::Button { field, button })]
    );
}

#[gpui::test]
fn site_controls_open_at_the_corner_with_the_sidebar_hidden(cx: &mut TestAppContext) {
    let (shell, host) = shell_with(cx, &[], &[1], Folders::default());
    shell.update(cx, |shell, cx| {
        shell.set_selected(1, cx);
        shell.sidebar_hidden = true;
        shell.run(Command::SiteControls, "ui", cx);
    });
    let corner = point(px(8.), px(8.));
    assert_eq!(host.site_controls.take(), [(1, Place::Corner(corner))]);
}

#[gpui::test]
fn site_controls_need_a_tab(cx: &mut TestAppContext) {
    let (shell, host) = shell_with(cx, &[], &[1], Folders::default());
    shell.update(cx, |shell, cx| shell.run(Command::SiteControls, "ui", cx));
    assert!(host.site_controls.take().is_empty());
}

fn drawn_shell(cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext, Rc<Recorder>) {
    let host = Rc::new(Recorder::default());
    let browser = host.clone();
    let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
    shell.update(cx, |shell, cx| {
        let space = (1, "Space".into(), None, 1, "".into(), "".into(), "".into());
        shell.set_spaces(vec![space], cx);
        shell.set_space(1, cx);
    });
    cx.run_until_parked();
    (shell, cx, host)
}

fn two_spaces(cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext, Rc<Recorder>) {
    let (shell, cx, host) = drawn_shell(cx);
    let page = Page {
        url: "https://example.org/".into(),
        can_go_back: true,
        can_go_forward: true,
        ..Page::default()
    };
    shell.update(cx, |shell, cx| {
        let space = |id, name: &str| (id, name.into(), None, 0, "".into(), "".into(), "".into());
        shell.set_spaces(vec![space(1, "One"), space(2, "Two")], cx);
        shell.set_space(1, cx);
        shell.set_tabs(1, Vec::new(), vec![10], Vec::new(), Folders::default(), cx);
        shell.set_selected(10, cx);
        shell.set_page(10, page, cx);
    });
    cx.run_until_parked();
    host.take();
    host.shown.take();
    (shell, cx, host)
}

fn navigate(back: bool, cx: &mut VisualTestContext, host: &Recorder) -> (Vec<u64>, Vec<String>) {
    let direction = match back {
        true => NavigationDirection::Back,
        false => NavigationDirection::Forward,
    };
    let button = MouseButton::Navigate(direction);
    cx.simulate_mouse_down(point(px(100.), px(300.)), button, Modifiers::none());
    cx.run_until_parked();
    let calls = host.take();
    assert!(calls.iter().all(|call| !call.ends_with(" 10")), "{calls:?}");
    (host.shown.take(), calls)
}

fn library_open(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> bool {
    shell.read_with(cx, |shell, _| shell.library_open)
}

#[gpui::test]
fn mouse_back_on_the_first_space_shows_the_library(cx: &mut TestAppContext) {
    let (shell, cx, host) = two_spaces(cx);
    assert_eq!(navigate(false, cx, &host).0, [2]);
    shell.update(cx, |shell, cx| shell.set_space(2, cx));
    assert_eq!(navigate(true, cx, &host).0, [1]);
    shell.update(cx, |shell, cx| shell.set_space(1, cx));
    assert!(!library_open(&shell, cx));
    assert!(navigate(true, cx, &host).0.is_empty());
    assert!(library_open(&shell, cx));
}

#[gpui::test]
fn mouse_forward_on_the_last_space_starts_a_new_space(cx: &mut TestAppContext) {
    let (shell, cx, host) = two_spaces(cx);
    shell.update(cx, |shell, cx| shell.set_space(2, cx));
    let (_, calls) = navigate(false, cx, &host);
    assert!(
        calls.contains(&"create space Space 3 after 2".to_string()),
        "{calls:?}"
    );
}

#[gpui::test]
fn mouse_buttons_in_the_library_leave_the_space_behind_it(cx: &mut TestAppContext) {
    let (shell, cx, host) = two_spaces(cx);
    shell.update(cx, |shell, cx| {
        shell.set_space(2, cx);
        shell.run(Command::ViewLibrary, "test", cx);
    });
    cx.run_until_parked();
    assert!(library_open(&shell, cx));
    host.take();
    host.shown.take();
    assert!(navigate(true, cx, &host).0.is_empty());
    assert!(library_open(&shell, cx));
    assert_eq!(navigate(false, cx, &host).0, [1]);
    assert!(!library_open(&shell, cx));
}

#[gpui::test]
fn copy_url_s_toast_shares_the_page(cx: &mut TestAppContext) {
    let (shell, cx, host) = drawn_shell(cx);
    host.share_sheet.set(true);
    shell.update(cx, |shell, cx| {
        shell.set_tabs(1, Vec::new(), vec![1], Vec::new(), Folders::default(), cx);
        shell.set_selected(1, cx);
        shell.set_title(1, "Example".into(), cx);
        let page = Page {
            url: "https://example.org/?utm_source=x".into(),
            ..Page::default()
        };
        shell.set_page(1, page, cx);
        shell.run(Command::CopyUrl, "ui", cx);
    });
    assert_eq!(host.toasts.take(), ["Copied Current URL [share]"]);
    let share = host
        .toast_share
        .take()
        .expect("the toast has no Share button");
    host.take();
    cx.update(|_, cx| share(point(px(240.), px(23.)), cx));
    assert_eq!(
        host.take(),
        ["share from toast https://example.org/ Example at 240 23"]
    );
    shell.update(cx, |shell, cx| {
        shell.run(Command::CopyMarkdownLink, "ui", cx)
    });
    assert_eq!(host.toasts.take(), ["Copied URL as Markdown"]);
    assert!(host.toast_share.take().is_none());
    shell.update(cx, |shell, cx| shell.copy_url_from_button(cx));
    assert_eq!(host.toasts.take(), ["Copied Current URL [share]"]);
}
