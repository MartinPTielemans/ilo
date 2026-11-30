use std::{rc::Rc, time::Duration};

use gpui::{
    AppContext, Bounds, Entity, Modifiers, MouseButton, NavigationDirection, TestAppContext,
    VisualTestContext, point, px, size,
};

use crate::{
    palette::TEXT_TERTIARY,
    passwords::Key,
    shell::{
        CONTROLS_PLATE, CONTROLS_TOP, Command, FOOTER_HEIGHT, Folders, NAV_PRESS_SCALE, NAV_SIZE,
        PRESS_TIME, Page, Shell, WINDOW_BUTTONS, beside::AtRest, header::nav_places, history::HOLD,
        library::LIBRARY_BACK_INSET, recorder::Recorder,
    },
    site_controls::Place,
    tokens::shell::{
        CONTROLS_GAP, CONTROLS_GLYPH, CONTROLS_INSET, CONTROLS_SIDEBAR_GLYPH, ICON_INK,
        PLATE_INSET, WINDOW_BUTTON_SIZE,
    },
};

const BACK_X: f32 = 146.;
const FORWARD_X: f32 = 170.;
const RELOAD_X: f32 = 194.;

fn sidebar_x() -> f32 {
    let (last, _) = WINDOW_BUTTONS[2];
    last + WINDOW_BUTTON_SIZE / 2. + CONTROLS_GAP - (CONTROLS_PLATE - CONTROLS_SIDEBAR_GLYPH) / 2.
}

const GLYPH_IN: f32 = (CONTROLS_PLATE - CONTROLS_GLYPH) / 2.;
const EDGE: f32 = PLATE_INSET + CONTROLS_INSET;

#[test]
fn back_forward_and_reload_keep_to_the_sidebars_right_edge() {
    let at = |width| nav_places(width, false, false);
    assert_eq!(
        at(228.),
        [
            Some(sidebar_x()),
            Some(BACK_X),
            Some(FORWARD_X),
            Some(RELOAD_X)
        ]
    );
    assert_eq!(
        at(347.),
        [Some(sidebar_x()), Some(265.), Some(289.), Some(313.)]
    );
    let [_, _, forward, reload] = at(500.);
    assert_eq!(
        (forward.unwrap() + 24., reload.unwrap() + 4. + 16.),
        (reload.unwrap(), 500. - 14.)
    );
}

#[test]
fn a_narrow_sidebar_loses_reload_then_forward() {
    let at = |width| nav_places(width, false, false);
    let glyph_end = sidebar_x() + (CONTROLS_PLATE + CONTROLS_SIDEBAR_GLYPH) / 2.;
    let narrowest = |count: f32| glyph_end + count * (CONTROLS_GAP + CONTROLS_GLYPH) + EDGE;
    let gap = |width: f32| at(width)[1].unwrap() + GLYPH_IN - glyph_end;
    let end = |width: f32| {
        let last = at(width).into_iter().flatten().last().unwrap();
        width - (last + GLYPH_IN + CONTROLS_GLYPH)
    };
    for (count, shown) in [(3., 4), (2., 3)] {
        let width = narrowest(count);
        let places = at(width);
        assert_eq!(places[0], Some(sidebar_x()));
        assert_eq!(places.iter().flatten().count(), shown, "at {width}");
        assert_eq!((gap(width), end(width)), (CONTROLS_GAP, EDGE), "at {width}");
        let places = at(width - 1.);
        assert_eq!(places.iter().flatten().count(), shown - 1, "under {width}");
        assert_eq!(end(width - 1.), EDGE, "under {width}");
        assert!(gap(width - 1.) > CONTROLS_GAP, "under {width}");
    }
}

#[test]
fn in_full_screen_the_sidebar_button_moves_left() {
    let [sidebar, back, ..] = nav_places(228., true, false);
    assert_eq!(
        (sidebar.unwrap() + (CONTROLS_PLATE - 18.) / 2., back),
        (14., Some(BACK_X))
    );
    assert_eq!(nav_places(165., true, false).iter().flatten().count(), 4);
}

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

fn move_to(cx: &mut VisualTestContext, host: &Recorder, x: f32, y: f32) -> Vec<String> {
    host.take();
    cx.simulate_mouse_move(point(px(x), px(y)), None, Modifiers::none());
    cx.run_until_parked();
    host.take()
        .into_iter()
        .filter(|call| call.starts_with("tooltip"))
        .collect()
}

#[gpui::test]
fn sidebar_buttons_name_themselves(cx: &mut TestAppContext) {
    let (shell, cx, host) = drawn_shell(cx);
    shell.update(cx, |shell, cx| shell.set_favorites(vec![(10, 1)], cx));
    cx.run_until_parked();
    let (tile, height) = shell.read_with(cx, |shell, _| {
        let tile = shell.tip_frames.borrow()[&10].center();
        (tile, f32::from(shell.viewport.height))
    });
    move_to(cx, &host, tile.x.into(), tile.y.into());
    let library = (
        LIBRARY_BACK_INSET + NAV_SIZE / 2.,
        height - FOOTER_HEIGHT / 2.,
    );
    let asked = move_to(cx, &host, library.0, library.1);
    assert_eq!(
        asked.last().map(String::as_str),
        Some("tooltip View Library ⇧⌘L")
    );
    assert_eq!(move_to(cx, &host, 100., 300.), ["tooltip none"]);
    let sidebar = move_to(
        cx,
        &host,
        sidebar_x() + CONTROLS_PLATE / 2.,
        CONTROLS_TOP + CONTROLS_PLATE / 2.,
    );
    assert_eq!(sidebar, ["tooltip Hide Sidebar ⌘S"]);
    assert_eq!(move_to(cx, &host, 100., 300.), ["tooltip none"]);
}

#[gpui::test]
fn clear_says_what_it_does(cx: &mut TestAppContext) {
    let (shell, cx, host) = drawn_shell(cx);
    shell.update(cx, |shell, cx| {
        shell.set_tabs(
            1,
            Vec::new(),
            vec![10, 11],
            Vec::new(),
            Folders::default(),
            cx,
        )
    });
    move_to(cx, &host, 100., 300.);
    shell.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    let clear = shell.read_with(cx, |shell, _| {
        shell.button_frames.borrow()["clear"].center()
    });
    let (x, y) = (f32::from(clear.x), f32::from(clear.y));
    assert_eq!(
        move_to(cx, &host, x, y),
        ["tooltip Clear unpinned tabs in this space "]
    );
    assert_eq!(move_to(cx, &host, 100., 300.), ["tooltip none"]);
    move_to(cx, &host, x, y);
    host.take();
    cx.simulate_mouse_down(clear, gpui::MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    assert!(host.take().iter().any(|call| call == "tooltip none"));
}

#[gpui::test]
fn a_press_with_no_move_before_it_puts_the_pointer_over_the_sidebar(cx: &mut TestAppContext) {
    let (shell, cx, _host) = drawn_shell(cx);
    let tools = |shell: &Entity<Shell>, cx: &mut VisualTestContext| {
        cx.run_until_parked();
        shell.read_with(cx, |shell, _| (shell.sidebar_hovered, shell.tools_shown()))
    };
    assert_eq!(tools(&shell, cx), (false, false));
    cx.simulate_click(point(px(100.), px(300.)), Modifiers::none());
    assert_eq!(tools(&shell, cx), (true, true));
    cx.simulate_mouse_move(point(px(600.), px(400.)), None, Modifiers::none());
    assert!(!tools(&shell, cx).0);
    cx.simulate_click(point(px(600.), px(400.)), Modifiers::none());
    assert!(!tools(&shell, cx).0);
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
    shell.update(cx, |shell, cx| {
        let space = |id, name: &str| (id, name.into(), None, 0, "".into(), "".into(), "".into());
        let spaces = vec![space(1, "One"), space(2, "Two"), space(7, "Space 3")];
        shell.set_spaces(spaces, cx);
        shell.set_space(7, cx);
    });
    cx.run_until_parked();
    let form = |shell: &Entity<Shell>, cx: &mut VisualTestContext| {
        shell.read_with(cx, |shell, _| shell.form().map(|form| form.space))
    };
    assert_eq!(form(&shell, cx), Some(7));
    let (_, calls) = navigate(false, cx, &host);
    assert!(
        calls.iter().all(|call| !call.starts_with("create space")),
        "{calls:?}"
    );
    assert_eq!(form(&shell, cx), Some(7));
    host.take_edits();
    navigate(true, cx, &host);
    assert_eq!(host.take_edits(), ["delete space 7"]);
    assert_eq!(form(&shell, cx), None);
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

struct Reveal(Entity<Shell>);

impl gpui::Render for Reveal {
    fn render(
        &mut self,
        window: &mut gpui::Window,
        cx: &mut gpui::Context<Self>,
    ) -> impl gpui::IntoElement {
        self.0
            .update(cx, |shell, cx| shell.render_reveal(window, cx))
    }
}

#[gpui::test]
fn mouse_buttons_on_the_revealed_sidebar_page_the_spaces(cx: &mut TestAppContext) {
    let (shell, cx, host) = two_spaces(cx);
    let reveal = shell.clone();
    let window = cx.update(|_, cx| {
        let bounds = Bounds::new(point(px(0.), px(0.)), size(px(260.), px(600.)));
        let options = gpui::WindowOptions {
            window_bounds: Some(gpui::WindowBounds::Windowed(bounds)),
            ..Default::default()
        };
        cx.open_window(options, |_, cx| cx.new(|_| Reveal(reveal)))
            .unwrap()
    });
    let mut panel = VisualTestContext::from_window(window.into(), cx);
    shell.update(&mut panel, |shell, cx| {
        shell.toggle_sidebar(cx);
        shell.set_revealed(true, cx);
        shell.reveal_motion = None;
    });
    panel.run_until_parked();
    host.take();
    host.shown.take();
    assert_eq!(navigate(false, &mut panel, &host).0, [2]);
    shell.update(&mut panel, |shell, cx| shell.set_space(2, cx));
    assert_eq!(navigate(true, &mut panel, &host).0, [1]);
    assert!(shell.read_with(&panel, |shell, _| shell.revealed));
    shell.update(&mut panel, |shell, cx| shell.set_space(1, cx));
    assert_eq!(navigate(false, &mut panel, &host).0, [2]);
    shell.update(&mut panel, |shell, cx| shell.set_space(2, cx));
    panel.simulate_event(gpui::ScrollWheelEvent {
        position: point(px(100.), px(300.)),
        delta: gpui::ScrollDelta::Lines(point(1., 0.)),
        ..Default::default()
    });
    panel.run_until_parked();
    assert_eq!(host.shown.take(), [1]);
    assert!(shell.read_with(&panel, |shell, _| shell.revealed));
}

fn tools(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> (bool, bool) {
    shell.update(cx, |shell, cx| {
        shell.sidebar_motion = None;
        cx.notify();
    });
    cx.run_until_parked();
    shell.read_with(cx, |shell, _| (shell.sidebar_hovered, shell.tools_shown()))
}

#[gpui::test]
fn the_sidebar_comes_back_with_its_tools_only_under_the_pointer(cx: &mut TestAppContext) {
    let (shell, cx, _host) = drawn_shell(cx);
    cx.simulate_mouse_move(point(px(100.), px(300.)), None, Modifiers::none());
    assert_eq!(tools(&shell, cx), (true, true));
    shell.update(cx, |shell, cx| shell.toggle_sidebar(cx));
    assert!(!tools(&shell, cx).0);
    cx.simulate_mouse_move(point(px(600.), px(400.)), None, Modifiers::none());
    shell.update(cx, |shell, cx| shell.toggle_sidebar(cx));
    assert_eq!(tools(&shell, cx), (false, false));
    cx.simulate_mouse_move(point(px(100.), px(300.)), None, Modifiers::none());
    assert_eq!(tools(&shell, cx), (true, true));
}

#[gpui::test]
fn the_revealed_sidebar_keeps_its_tools_as_it_docks(cx: &mut TestAppContext) {
    let (shell, cx, _host) = drawn_shell(cx);
    shell.update(cx, |shell, cx| shell.toggle_sidebar(cx));
    assert_eq!(tools(&shell, cx), (false, true));
    shell.update(cx, |shell, cx| shell.set_revealed(true, cx));
    assert_eq!(tools(&shell, cx), (false, true));
    shell.update(cx, |shell, cx| shell.toggle_sidebar(cx));
    assert_eq!(tools(&shell, cx), (true, true));
    assert_eq!(shell.read_with(cx, |shell, _| shell.tools_opacity()), 1.);
}

#[gpui::test]
fn a_click_on_the_url_field_opens_the_command_bar_over_it(cx: &mut TestAppContext) {
    let host = Rc::new(Recorder::default());
    let browser = host.clone();
    let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
    shell.update(cx, |shell, cx| {
        let space = (1, "Work".into(), None, 0, "".into(), "".into(), "".into());
        shell.set_spaces(vec![space], cx);
        shell.set_space(1, cx);
        shell.set_tabs(
            1,
            Vec::new(),
            vec![1, 2],
            Vec::new(),
            Folders::default(),
            cx,
        );
        shell.set_selected(2, cx);
    });
    cx.run_until_parked();
    cx.simulate_click(point(px(100.), px(64.)), Modifiers::none());
    let field = Bounds::new(point(px(8.), px(44.)), size(px(212.), px(36.)));
    assert_eq!(host.command_bars.take(), [Some(field)]);
    shell.update(cx, |shell, cx| shell.run(Command::EditUrl, "ui", cx));
    assert_eq!(host.command_bars.take(), [None]);
    shell.update(cx, |shell, cx| {
        shell.sidebar_hidden = true;
        shell.run(Command::EditUrl, "sidebar", cx);
    });
    assert_eq!(host.command_bars.take(), [None]);
}

#[gpui::test]
fn copy_url_shows_the_toast_and_the_checkmark(cx: &mut TestAppContext) {
    let (shell, cx, host) = drawn_shell(cx);
    shell.update(cx, |shell, cx| {
        shell.set_tabs(1, Vec::new(), vec![1], Vec::new(), Folders::default(), cx);
        shell.set_selected(1, cx);
        let page = Page {
            url: "https://example.org/?utm_source=x".into(),
            ..Page::default()
        };
        shell.set_page(1, page, cx);
    });
    move_to(cx, &host, 100., 300.);
    shell.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    cx.simulate_click(point(px(178.), px(64.)), Modifiers::none());
    assert_eq!(host.toasts.take(), ["Copied Current URL"]);
    assert!(host.command_bars.take().is_empty());
    assert!(shell.read_with(cx, |shell, _| shell.url_copied.is_some()));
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

#[gpui::test]
fn the_key_brings_the_offer_back_or_opens_the_site_controls(cx: &mut TestAppContext) {
    let (shell, cx, host) = drawn_shell(cx);
    let page = Page {
        url: "https://example.com/".into(),
        ..Page::default()
    };
    shell.update(cx, |shell, cx| {
        shell.set_tabs(
            1,
            Vec::new(),
            vec![1, 2],
            Vec::new(),
            Folders::default(),
            cx,
        );
        shell.set_selected(1, cx);
        shell.set_page(1, page, cx);
        shell.set_key(2, Some(Key::Offer), cx);
    });
    cx.run_until_parked();
    let key = |shell: &Entity<Shell>, cx: &mut VisualTestContext| {
        shell.read_with(cx, |shell, _| {
            shell.button_frames.borrow().get("key").copied()
        })
    };
    assert_eq!(key(&shell, cx), None, "another tab's key showed");
    let press = |at: Bounds<gpui::Pixels>, cx: &mut VisualTestContext| {
        cx.simulate_mouse_down(at.center(), gpui::MouseButton::Left, Modifiers::none());
        cx.simulate_mouse_up(at.center(), gpui::MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
    };

    shell.update(cx, |shell, cx| shell.set_key(1, Some(Key::Offer), cx));
    cx.run_until_parked();
    let at = key(&shell, cx).expect("the tab's key didn't show");
    host.take();
    press(at, cx);
    assert_eq!(host.take(), ["show offer 1"]);

    shell.update(cx, |shell, cx| shell.set_key(1, Some(Key::Saved), cx));
    cx.run_until_parked();
    press(at, cx);
    assert_eq!(
        host.site_controls
            .take()
            .iter()
            .map(|(tab, _)| *tab)
            .collect::<Vec<_>>(),
        [1]
    );
    assert!(
        !host
            .take()
            .iter()
            .any(|call| call.starts_with("show offer"))
    );

    shell.update(cx, |shell, cx| shell.set_key(1, None, cx));
    cx.run_until_parked();
    press(at, cx);
    assert!(
        host.site_controls.take().is_empty(),
        "a press where the key was opened them"
    );
    assert!(
        !host
            .take()
            .iter()
            .any(|call| call.starts_with("show offer"))
    );
}

#[gpui::test]
fn back_forward_and_reload_shrink_a_little_while_held(cx: &mut TestAppContext) {
    let (shell, cx, host) = drawn_shell(cx);
    let page = Page {
        url: "https://example.org/".into(),
        can_go_back: true,
        ..Page::default()
    };
    shell.update(cx, |shell, cx| {
        shell.set_tabs(1, Vec::new(), vec![10], Vec::new(), Folders::default(), cx);
        shell.set_selected(10, cx);
        shell.set_page(10, page.clone(), cx);
    });
    cx.run_until_parked();
    host.take();
    let at = |x: f32| {
        point(
            px(x + CONTROLS_PLATE / 2.),
            px(CONTROLS_TOP + CONTROLS_PLATE / 2.),
        )
    };
    let scale = |cx: &mut VisualTestContext, x| {
        shell.read_with(cx, |shell, cx| {
            shell.nav_scale(x, cx.background_executor().now())
        })
    };
    let back = |cx: &mut VisualTestContext, ago: f32, let_go: f32| {
        shell.update(cx, |shell, cx| {
            let held = shell.held_nav.as_mut().unwrap();
            let now = cx.background_executor().now();
            held.pressed = now - Duration::from_secs_f32(ago);
            held.let_go = held.let_go.map(|_| now - Duration::from_secs_f32(let_go));
        })
    };
    let between = |scale: f32| scale < 1. && scale > NAV_PRESS_SCALE;
    assert_eq!(CONTROLS_PLATE * NAV_PRESS_SCALE, CONTROLS_PLATE - 2.);

    cx.simulate_mouse_down(at(BACK_X), MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    back(cx, PRESS_TIME / 2., 0.);
    assert!(between(scale(cx, BACK_X)), "half way in");
    back(cx, PRESS_TIME * 2., 0.);
    assert_eq!(scale(cx, BACK_X), NAV_PRESS_SCALE);
    assert_eq!(
        (scale(cx, FORWARD_X), scale(cx, RELOAD_X)),
        (1., 1.),
        "only the one held"
    );
    assert!(
        !host.take().contains(&"back 10".to_string()),
        "not before the release"
    );

    cx.simulate_mouse_up(at(BACK_X), MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    assert!(host.take().contains(&"back 10".to_string()));
    back(cx, PRESS_TIME * 3., PRESS_TIME / 2.);
    assert!(between(scale(cx, BACK_X)), "half way out");
    back(cx, PRESS_TIME * 3., PRESS_TIME);
    assert_eq!(scale(cx, BACK_X), 1.);
    shell.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    assert!(
        shell.read_with(cx, |shell, _| shell.held_nav.is_none()),
        "let go once grown back"
    );

    cx.simulate_mouse_down(at(RELOAD_X), MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    shell.update(cx, |shell, cx| {
        shell.set_page(
            10,
            Page {
                loading: true,
                ..page.clone()
            },
            cx,
        )
    });
    cx.run_until_parked();
    back(cx, PRESS_TIME * 2., 0.);
    assert_eq!(
        scale(cx, RELOAD_X),
        NAV_PRESS_SCALE,
        "reload, turned into stop"
    );
    cx.simulate_mouse_up(at(RELOAD_X), MouseButton::Left, Modifiers::none());
    cx.run_until_parked();

    shell.update(cx, |shell, cx| shell.set_page(10, page.clone(), cx));
    cx.simulate_mouse_down(at(BACK_X), MouseButton::Left, Modifiers::none());
    cx.executor().advance_clock(HOLD);
    cx.run_until_parked();
    assert!(host.take().contains(&"history 10 back".to_string()));
    let let_go = shell.read_with(cx, |shell, _| {
        shell.held_nav.as_ref().map(|held| held.let_go)
    });
    assert!(
        matches!(let_go, Some(Some(_))),
        "its menu took the press over"
    );
    cx.simulate_mouse_up(at(BACK_X), MouseButton::Left, Modifiers::none());
    cx.run_until_parked();

    shell.update(cx, |shell, _| shell.held_nav = None);
    cx.simulate_mouse_down(at(sidebar_x()), MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    assert!(
        shell.read_with(cx, |shell, _| shell.held_nav.is_none()),
        "the sidebar button"
    );
}

#[gpui::test]
fn the_url_field_shows_the_whole_url_in_developer_mode(cx: &mut TestAppContext) {
    let (shell, _) = shell_with(cx, &[], &[1], Folders::default());
    let url = "http://localhost:3000/app?tab=2#top";
    let mut words = |developer_mode| {
        shell.update(cx, |shell, cx| {
            let page = Page {
                url: url.into(),
                developer_mode,
                ..Page::default()
            };
            shell.set_page(1, page, cx);
            shell.set_selected(1, cx);
            shell.url_field_words(url, cx).0.to_string()
        })
    };
    assert_eq!(words(false), "localhost");
    assert_eq!(words(true), url);
}

#[gpui::test]
fn developer_mode_puts_devtools_in_the_url_field(cx: &mut TestAppContext) {
    let (shell, cx, host) = drawn_shell(cx);
    let url = "http://localhost:3000/";
    let set = |developer_mode, shell: &Entity<Shell>, cx: &mut VisualTestContext| {
        shell.update(cx, |shell, cx| {
            let page = Page {
                url: url.into(),
                developer_mode,
                ..Page::default()
            };
            shell.set_page(1, page, cx);
        });
        cx.run_until_parked();
    };
    shell.update(cx, |shell, cx| {
        shell.set_tabs(1, Vec::new(), vec![1], Vec::new(), Folders::default(), cx);
        shell.set_selected(1, cx);
    });
    set(true, &shell, cx);
    move_to(cx, &host, 100., 300.);
    shell.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    let named = move_to(cx, &host, 150., 64.);
    assert!(
        (named.iter()).any(|call| call == "tooltip Developer Tools ⌥⌘I"),
        "{named:?}"
    );
    host.take();
    cx.simulate_click(point(px(150.), px(64.)), Modifiers::none());
    let calls = host.take();
    assert!(
        !(calls.iter()).any(|call| call == "tooltip Developer Tools ⌥⌘I"),
        "{calls:?}"
    );
    let calls: Vec<_> = calls
        .into_iter()
        .filter(|call| !call.starts_with("tooltip"))
        .collect();
    assert_eq!(calls, ["devtools 1 0"]);
    assert!(host.command_bars.take().is_empty());
    set(false, &shell, cx);
    cx.simulate_click(point(px(150.), px(64.)), Modifiers::none());
    assert!(host.take().iter().all(|call| !call.starts_with("devtools")));
    assert_eq!(host.command_bars.take().len(), 1);
}

#[gpui::test]
fn devtools_rests_in_the_url_field_in_developer_mode(cx: &mut TestAppContext) {
    let (shell, _) = shell_with(cx, &[], &[1], Folders::default());
    let at = |developer_mode, cx: &mut TestAppContext| {
        shell.update(cx, |shell, cx| {
            let page = Page {
                url: "http://localhost/".into(),
                developer_mode,
                ..Page::default()
            };
            shell.set_page(1, page, cx);
            shell.set_selected(1, cx);
            shell.sidebar_hovered = true;
            shell.tools_on = true;
            shell.field_part_at(150. - 8.)
        })
    };
    assert_eq!(at(true, cx), AtRest::DevTools);
    assert_eq!(at(false, cx), AtRest::Field);
}

#[gpui::test]
fn the_header_glyphs_dim_while_the_window_is_not_the_users(cx: &mut TestAppContext) {
    let (shell, cx, host) = drawn_shell(cx);
    let round = |alpha: f32| (alpha * 100.).round() / 100.;
    let alphas = |cx: &mut VisualTestContext| {
        shell.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        shell.read_with(cx, |shell, _| {
            let [lit, disabled] = [true, false].map(|enabled| round(shell.nav_glyph(enabled).a));
            (shell.nav_dimmed_drawn.get(), lit, disabled)
        })
    };
    let set_main = |main: bool, cx: &mut VisualTestContext| {
        shell.update(cx, |shell, cx| shell.set_window_main(main, cx));
    };
    let floor = round(shell.read_with(cx, |shell, _| shell.palette.glyph_floor));
    assert!(
        floor > 0.26,
        "the test's Space needs a floor over 0.26, not {floor}"
    );
    let lit = (Some(false), ICON_INK.max(floor), TEXT_TERTIARY.max(floor));
    cx.update(|window, _| window.activate_window());
    assert_eq!(alphas(cx), lit, "not lit in the user's window");
    cx.deactivate_window();
    assert_eq!(
        alphas(cx),
        lit,
        "dimmed as the page or an overlay took the keys"
    );
    host.bar_open.set(true);
    assert_eq!(alphas(cx), lit, "dimmed under the window's command bar");
    host.bar_open.set(false);
    set_main(false, cx);
    assert_eq!(
        alphas(cx),
        (Some(true), 0.26, 0.26),
        "not 0.26 behind another window"
    );
    set_main(true, cx);
    assert_eq!(alphas(cx), lit, "not lit once it's the user's again");
}

#[gpui::test]
fn a_press_ends_a_buttons_tooltip_until_the_pointer_has_left(cx: &mut TestAppContext) {
    let (shell, cx, host) = drawn_shell(cx);
    let height = shell.read_with(cx, |shell, _| f32::from(shell.viewport.height));
    let (x, y) = (
        LIBRARY_BACK_INSET + NAV_SIZE / 2.,
        height - FOOTER_HEIGHT / 2.,
    );
    let named = |calls: &[String]| {
        calls
            .iter()
            .any(|call| call.starts_with("tooltip View Library"))
    };
    assert!(named(&move_to(cx, &host, x, y)));

    host.take();
    cx.simulate_mouse_down(point(px(x), px(y)), MouseButton::Left, Modifiers::none());
    let held = point(px(x + 1.), px(y));
    cx.simulate_mouse_move(held, Some(MouseButton::Left), Modifiers::none());
    cx.simulate_mouse_up(held, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    let calls = host.take();
    assert!(calls.iter().any(|call| call == "tooltip none"), "{calls:?}");
    assert!(!named(&calls), "{calls:?}");
    cx.executor()
        .advance_clock(crate::tooltip::DELAY + crate::tooltip::GRACE);
    cx.run_until_parked();
    assert!(!named(&move_to(cx, &host, x + 2., y)));

    move_to(cx, &host, 120., 300.);
    shell.update(cx, |shell, cx| {
        shell.close_library_now();
        cx.notify();
    });
    cx.run_until_parked();
    assert!(named(&move_to(cx, &host, x, y)));
}

#[gpui::test]
fn a_press_under_the_library_is_forgotten_once_the_pointer_leaves(cx: &mut TestAppContext) {
    let (shell, cx, host) = drawn_shell(cx);
    let height = shell.read_with(cx, |shell, _| f32::from(shell.viewport.height));
    let (x, y) = (
        LIBRARY_BACK_INSET + NAV_SIZE / 2.,
        height - FOOTER_HEIGHT / 2.,
    );
    let named = |calls: &[String]| {
        calls
            .iter()
            .any(|call| call.starts_with("tooltip View Library"))
    };
    let pressed =
        |cx: &mut VisualTestContext| shell.read_with(cx, |shell, _| shell.tip_pressed.get());
    assert!(named(&move_to(cx, &host, x, y)));
    cx.simulate_mouse_down(point(px(x), px(y)), MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(point(px(x), px(y)), MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    assert!(
        shell.read_with(cx, |shell, _| shell.library.is_some()),
        "the click opened no Library"
    );
    assert!(pressed(cx).is_some());

    assert!(!named(&move_to(cx, &host, x + 2., y)));
    assert!(
        pressed(cx).is_some(),
        "a move on the frame forgot the press"
    );
    move_to(cx, &host, 120., 300.);
    assert_eq!(
        pressed(cx),
        None,
        "the press outlived the pointer leaving the frame"
    );
    move_to(cx, &host, 140., 320.);

    shell.update(cx, |shell, cx| {
        shell.close_library_now();
        cx.notify();
    });
    cx.run_until_parked();
    assert!(named(&move_to(cx, &host, x, y)));
}
