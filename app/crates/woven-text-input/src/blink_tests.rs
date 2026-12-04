use gpui::{TestAppContext, VisualTestContext};

use super::*;

struct Root {
    field: Entity<TextInput>,
    shows_field: bool,
}

impl Render for Root {
    fn render(&mut self, window: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        drawing(window);
        div().size_full().when(self.shows_field, |root| {
            root.child(div().h(px(30.)).w(px(200.)).child(self.field.clone()))
        })
    }
}

fn root(cx: &mut TestAppContext) -> (Entity<Root>, &mut VisualTestContext) {
    let (root, cx) = cx.add_window_view(|_, cx| Root {
        field: cx.new(|cx| TextInput::new("Name", cx)),
        shows_field: true,
    });
    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    (root, cx)
}

fn focus(root: &Entity<Root>, cx: &mut VisualTestContext) {
    root.update_in(cx, |root, window, cx| {
        window.focus(&root.field.focus_handle(cx), cx)
    });
    cx.run_until_parked();
}

fn wait(ms: u64, cx: &mut VisualTestContext) {
    cx.executor().advance_clock(Duration::from_millis(ms));
    cx.run_until_parked();
}

fn hidden(root: &Entity<Root>, cx: &mut VisualTestContext) -> bool {
    root.read_with(cx, |root, cx| root.field.read(cx).caret_hidden())
}

fn blinking(root: &Entity<Root>, cx: &mut VisualTestContext) -> bool {
    root.read_with(cx, |root, cx| root.field.read(cx).blinking())
}

fn ever_blinks(root: &Entity<Root>, cx: &mut VisualTestContext) -> bool {
    let mut blinked = blinking(root, cx);
    for _ in 0..6 {
        wait(250, cx);
        blinked |= hidden(root, cx) || blinking(root, cx);
    }
    blinked
}

#[gpui::test]
fn the_caret_blinks_while_its_field_is_focused_in_the_key_window(cx: &mut TestAppContext) {
    let (root, cx) = root(cx);
    focus(&root, cx);
    assert!(!hidden(&root, cx), "the caret starts shown");
    wait(499, cx);
    assert!(
        !hidden(&root, cx),
        "the caret hid before its spell shown was over"
    );
    wait(1, cx);
    assert!(hidden(&root, cx), "the caret didn't blink");
    wait(500, cx);
    assert!(!hidden(&root, cx), "the caret didn't come back");

    wait(500, cx);
    assert!(hidden(&root, cx));
    cx.deactivate_window();
    wait(500, cx);
    assert!(
        !hidden(&root, cx),
        "the caret stayed hidden with its window not key"
    );
    assert!(
        !ever_blinks(&root, cx),
        "the caret blinked with its window not key"
    );

    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    wait(500, cx);
    assert!(
        hidden(&root, cx),
        "the caret didn't blink with its window key again"
    );
}

#[gpui::test]
fn the_caret_shows_solid_for_a_spell_after_a_keystroke(cx: &mut TestAppContext) {
    let (root, cx) = root(cx);
    focus(&root, cx);
    wait(500, cx);
    assert!(hidden(&root, cx));
    cx.simulate_input("a");
    assert!(!hidden(&root, cx), "a keystroke left the caret hidden");
    wait(400, cx);
    cx.simulate_input("b");
    wait(400, cx);
    assert!(!hidden(&root, cx), "the caret blinked while the user typed");
    wait(100, cx);
    assert!(
        hidden(&root, cx),
        "the caret didn't blink again once typing stopped"
    );

    root.update_in(cx, |root, window, cx| {
        root.field
            .update(cx, |field, cx| field.left(&Left, window, cx))
    });
    cx.run_until_parked();
    assert!(!hidden(&root, cx), "a caret move left the caret hidden");
    wait(500, cx);
    assert!(hidden(&root, cx));
    root.update_in(cx, |root, window, cx| {
        root.field.update(cx, |field, cx| {
            field.replace_and_mark_text_in_range(None, "に", None, window, cx)
        })
    });
    cx.run_until_parked();
    assert!(!hidden(&root, cx), "composing left the caret hidden");
    assert_eq!(
        root.read_with(cx, |root, cx| root.field.read(cx).text().to_owned()),
        "aにb"
    );
}

#[gpui::test]
fn the_caret_stops_blinking_once_its_field_loses_the_keyboard(cx: &mut TestAppContext) {
    let (root, cx) = root(cx);
    focus(&root, cx);
    wait(500, cx);
    assert!(hidden(&root, cx));
    root.update_in(cx, |_, window, cx| window.blur(cx));
    cx.run_until_parked();
    assert!(!hidden(&root, cx), "a field left kept its caret hidden");
    assert!(!blinking(&root, cx), "a field left still waits to blink");
    assert!(!ever_blinks(&root, cx));
}

#[gpui::test]
fn under_reduce_motion_the_caret_never_blinks(cx: &mut TestAppContext) {
    let (root, cx) = root(cx);
    cx.update(|_, cx| cx.set_reduce_motion(true));
    focus(&root, cx);
    assert!(
        !ever_blinks(&root, cx),
        "the caret blinked under Reduce Motion"
    );
    cx.simulate_input("a");
    assert!(
        !ever_blinks(&root, cx),
        "the caret blinked under Reduce Motion"
    );
}

#[gpui::test]
fn nothing_waits_to_blink_an_unfocused_or_unseen_field(cx: &mut TestAppContext) {
    let (root, cx) = root(cx);
    assert!(!ever_blinks(&root, cx), "an unfocused field blinked");

    cx.deactivate_window();
    focus(&root, cx);
    assert!(
        !ever_blinks(&root, cx),
        "a field in a window not key blinked"
    );

    cx.update(|window, _| window.activate_window());
    cx.run_until_parked();
    assert!(blinking(&root, cx));
    root.update(cx, |root, cx| {
        root.shows_field = false;
        cx.notify()
    });
    cx.run_until_parked();
    wait(500, cx);
    wait(500, cx);
    assert!(!blinking(&root, cx), "a field no longer drawn still blinks");
    assert!(!hidden(&root, cx));
}
