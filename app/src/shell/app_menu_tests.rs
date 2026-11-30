use std::rc::Rc;

use gpui::{
    Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext, point, px,
};

use crate::shell::{
    FOOTER_HEIGHT, Shell,
    commands::{Command, bind_keys},
    recorder::Recorder,
};
use crate::tokens::shell::{LIBRARY_BUTTON, NAV_SIZE};

const TITLES: [&str; 7] = [
    "Settings…",
    "Import from Other Browsers…",
    "Privacy Policy",
    "",
    concat!("About ", env!("PRODUCT_NAME")),
    "",
    concat!("Quit ", env!("PRODUCT_NAME")),
];

fn window(
    cx: &mut TestAppContext,
    control: bool,
) -> (Entity<Shell>, &mut VisualTestContext, Rc<Recorder>) {
    let host = Rc::new(Recorder::default());
    let browser = host.clone();
    cx.update(bind_keys);
    let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
    cx.update(|window, _| window.activate_window());
    shell.update(cx, |shell, cx| {
        shell.menu_control = control;
        let spaces = [1, 2]
            .map(|id| {
                (
                    id,
                    format!("Space {id}").into(),
                    None,
                    1,
                    "".into(),
                    "".into(),
                    "".into(),
                )
            })
            .to_vec();
        shell.set_spaces(spaces, cx);
        shell.set_space(1, cx);
    });
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    (shell, cx, host)
}

fn plate(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Point<Pixels> {
    shell.read_with(cx, |shell, _| {
        let x = crate::shell::library::LIBRARY_BACK_INSET + LIBRARY_BUTTON;
        let y = f32::from(shell.viewport.height) - (FOOTER_HEIGHT + NAV_SIZE) / 2.;
        point(px(x), px(y))
    })
}

fn click_control(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    let middle = plate(shell, cx) + point(px(NAV_SIZE / 2.), px(NAV_SIZE / 2.));
    cx.simulate_click(middle, Modifiers::none());
    cx.run_until_parked();
}

fn last_menu(host: &Recorder) -> Vec<String> {
    let menus = host.menus.borrow();
    let items = menus.last().expect("a menu");
    items.iter().map(|(title, _)| title.to_string()).collect()
}

#[gpui::test]
fn the_menu_control_opens_ilos_menu_above_itself(cx: &mut TestAppContext) {
    let (shell, cx, host) = window(cx, true);
    click_control(&shell, cx);
    assert_eq!(last_menu(&host), TITLES);
    let at = host.menu_at.get().expect("the menu's place");
    let plate = plate(&shell, cx);
    assert_eq!(at.x, plate.x, "the menu's left edge isn't on the control's");
    let entries = host.entries.borrow().clone();
    let foot = f32::from(at.y) + crate::menu::height(&entries);
    assert_eq!(
        foot,
        f32::from(plate.y) - crate::menu::FROM_CONTROL,
        "the menu's foot isn't above the control's plate"
    );
    assert!(shell.read_with(cx, |shell, _| shell.app_menu && shell.menu_open));

    cx.update(|_, cx| host.dismiss(cx));
    cx.run_until_parked();
    assert!(host.app_asks.borrow().is_empty());
    assert!(shell.read_with(cx, |shell, _| !shell.app_menu && !shell.menu_open));
}

#[gpui::test]
fn the_menu_control_opens_its_menu_on_the_release(cx: &mut TestAppContext) {
    let (shell, cx, host) = window(cx, true);
    let middle = plate(&shell, cx) + point(px(NAV_SIZE / 2.), px(NAV_SIZE / 2.));
    cx.simulate_mouse_down(middle, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    assert!(host.menus.borrow().is_empty(), "the press opened the menu");
    cx.simulate_mouse_up(middle, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(last_menu(&host), TITLES);
}

#[gpui::test]
fn each_of_the_menus_items_does_what_the_menu_bars_does(cx: &mut TestAppContext) {
    let (shell, cx, host) = window(cx, true);
    for title in TITLES.into_iter().filter(|title| !title.is_empty()) {
        click_control(&shell, cx);
        cx.update(|_, cx| host.choose(title, cx));
        cx.run_until_parked();
    }
    assert_eq!(
        *host.app_asks.borrow(),
        ["settings", "import", "about", "quit"]
    );
    assert_eq!(
        *host.opened_pages.borrow(),
        [crate::build_info::PRIVACY_POLICY]
    );
}

#[gpui::test]
fn the_mac_has_no_menu_control(cx: &mut TestAppContext) {
    let (shell, cx, host) = window(cx, false);
    click_control(&shell, cx);
    assert!(host.menus.borrow().is_empty());
}

fn focus_menu(shell: &Entity<Shell>, from: &str, cx: &mut VisualTestContext) {
    shell.update(cx, |shell, cx| shell.run(Command::FocusMenu, from, cx));
    cx.run_until_parked();
}

fn keyed(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> bool {
    shell.read_with(cx, |shell, _| shell.keyed_menu.is_some())
}

#[gpui::test]
fn focus_menu_rings_the_control_and_its_keys_open_the_menu(cx: &mut TestAppContext) {
    for key in ["enter", "space", "down"] {
        let (shell, cx, host) = window(cx, true);
        cx.simulate_a11y_activation();
        focus_menu(&shell, "page", cx);
        assert!(keyed(&shell, cx), "{key}");
        let drawn = shell.read_with(cx, |shell, _| shell.menu_ring_drawn.get());
        assert!(drawn, "{key}: the ring wasn't drawn");
        assert!(host.take().contains(&"focus ui".to_owned()), "{key}");
        let tree = cx.a11y_tree().expect("GPUI built a tree");
        let (_, node) = (tree.nodes.iter())
            .find(|(id, _)| *id == tree.focus)
            .expect("something has the keyboard");
        assert_eq!(
            node.label().unwrap_or_default().to_string(),
            concat!(env!("APP_NAME"), " menu"),
            "what a screen reader says"
        );
        assert!(
            host.menus.borrow().is_empty(),
            "{key}: a menu before the key"
        );
        cx.simulate_keystrokes(key);
        cx.run_until_parked();
        assert_eq!(last_menu(&host), TITLES, "{key}");
        let entries = host.entries.borrow().clone();
        let foot =
            f32::from(host.menu_at.get().expect("a place").y) + crate::menu::height(&entries);
        assert_eq!(
            foot,
            f32::from(plate(&shell, cx).y) - crate::menu::FROM_CONTROL,
            "{key}: the menu isn't where a click opens it"
        );
        assert!(!keyed(&shell, cx), "{key}: the ring stayed over the menu");
    }
}

#[gpui::test]
fn escape_or_focus_menu_again_gives_the_keyboard_back(cx: &mut TestAppContext) {
    let (shell, cx, host) = window(cx, true);
    for leave in ["escape", "focus menu"] {
        focus_menu(&shell, "page", cx);
        cx.simulate_keystrokes("up");
        assert!(keyed(&shell, cx), "up left the control");
        host.take();
        match leave {
            "escape" => cx.simulate_keystrokes("escape"),
            _ => focus_menu(&shell, "ui", cx),
        }
        cx.run_until_parked();
        assert!(!keyed(&shell, cx), "{leave}");
        assert_eq!(host.take(), ["focus page"], "{leave}");
    }
    focus_menu(&shell, "ui", cx);
    host.take();
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(!keyed(&shell, cx));
    assert!(
        host.take().is_empty(),
        "the page took a keyboard it hadn't had"
    );
    let root = cx.update(|window, cx| shell.read(cx).focus_handle.is_focused(window));
    assert!(root, "the window doesn't hold the keyboard");
    assert!(host.menus.borrow().is_empty());
}

#[gpui::test]
fn the_sidebars_ring_and_a_press_end_the_controls(cx: &mut TestAppContext) {
    let (shell, cx, _) = window(cx, true);
    shell.update(cx, |shell, cx| {
        let none = crate::shell::Folders::default();
        shell.set_tabs(1, Vec::new(), vec![20], Vec::new(), none, cx);
        shell.set_selected(20, cx);
    });
    focus_menu(&shell, "page", cx);
    shell.update(cx, |shell, cx| shell.run(Command::FocusSidebar, "ui", cx));
    cx.run_until_parked();
    assert!(!keyed(&shell, cx));
    assert_eq!(shell.read_with(cx, |shell, _| shell.keyed), Some(20));

    focus_menu(&shell, "page", cx);
    assert!(keyed(&shell, cx));
    assert_eq!(shell.read_with(cx, |shell, _| shell.keyed), None);
    cx.simulate_click(point(px(600.), px(300.)), Modifiers::none());
    assert!(!keyed(&shell, cx));
}

#[gpui::test]
fn the_mac_has_no_control_to_ring(cx: &mut TestAppContext) {
    let (shell, cx, host) = window(cx, false);
    focus_menu(&shell, "page", cx);
    assert!(!keyed(&shell, cx));
    assert!(!host.take().contains(&"focus ui".to_owned()));
}

#[test]
fn the_bar_finds_focus_ilo_menu() {
    let name = concat!("Focus ", env!("APP_NAME"), " Menu");
    assert_eq!(Command::FocusMenu.title(), name);
    for typed in ["focus", "keyboard", "open", "open menu"] {
        let found = crate::shell::find_commands(typed, &Default::default(), |name, _| Some(name));
        assert!(
            found.iter().any(|row| row.command == Command::FocusMenu),
            "{typed} didn't find {name}"
        );
    }
}

#[test]
fn about_hide_and_quit_are_found_by_the_products_name() {
    let product = crate::product::PRODUCT;
    let find =
        |typed: &str| crate::shell::find_commands(typed, &Default::default(), |name, _| Some(name));
    let rows = crate::settings_shortcuts::SHORTCUTS
        .iter()
        .find(|(group, _)| *group == product)
        .map(|(_, rows)| rows.iter().map(|(name, _)| *name).collect::<Vec<_>>())
        .unwrap_or_default();
    for (word, command) in [
        ("About", Some(Command::About)),
        ("Hide", None),
        ("Quit", Some(Command::Quit)),
    ] {
        let name = format!("{word} {product}");
        assert!(rows.contains(&name.as_str()), "Shortcuts lists no {name}");
        let Some(command) = command else { continue };
        assert_eq!(command.title(), name);
        for typed in [name.as_str(), product] {
            assert!(
                find(typed).iter().any(|row| row.command == command),
                "{typed} didn't find {name}"
            );
        }
    }
    let files = env!("APP_NAME");
    if files.eq_ignore_ascii_case(product) {
        return;
    }
    let found = find(files);
    for command in [Command::About, Command::Quit] {
        assert!(
            !found.iter().any(|row| row.command == command),
            "{files} found {}",
            command.title()
        );
    }
    let named = crate::settings_shortcuts::SHORTCUTS
        .iter()
        .flat_map(|(_, rows)| rows.iter().map(|(name, _)| *name));
    for name in named {
        let three = ["About ", "Hide ", "Quit "]
            .iter()
            .any(|word| name.strip_prefix(word) == Some(files));
        assert!(!three, "Shortcuts still lists {name}");
    }
}
