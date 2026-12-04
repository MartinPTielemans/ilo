use gpui::{TestAppContext, VisualTestContext};

use super::*;
use gpui::{Modifiers, PlatformInput};

struct Composes {
    input: Entity<TextInput>,
    sent: usize,
}

actions!(lines_tests, [Send]);

impl Render for Composes {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .key_context("Composes")
            .on_action(cx.listener(|this, _: &Send, _, _| this.sent += 1))
            .w(px(240.))
            .child(self.input.clone())
    }
}

fn composer(rows: Option<usize>, cx: &mut TestAppContext) -> (Entity<Composes>, VisualTestContext) {
    cx.update(|cx| {
        bind_keys(cx);
        cx.bind_keys([KeyBinding::new("enter", Send, Some("Composes"))]);
    });
    let (shows, cx) = cx.add_window_view(|window, cx| {
        let input = cx.new(|cx| {
            let input = TextInput::new("Reply", cx);
            match rows {
                Some(rows) => input.multi_line(rows),
                None => input,
            }
        });
        window.focus(&input.focus_handle(cx), cx);
        Composes { input, sent: 0 }
    });
    cx.run_until_parked();
    (shows, cx.clone())
}

fn text(shows: &Entity<Composes>, cx: &mut VisualTestContext) -> String {
    let input = cx.read(|cx| shows.read(cx).input.clone());
    input.read_with(cx, |input, _| input.text().to_string())
}

fn sent(shows: &Entity<Composes>, cx: &mut VisualTestContext) -> usize {
    cx.read(|cx| shows.read(cx).sent)
}

#[gpui::test]
fn shift_enter_starts_a_line_without_sending(cx: &mut TestAppContext) {
    let (shows, mut cx) = composer(Some(8), cx);
    cx.simulate_input("first");
    cx.simulate_keystrokes("shift-enter");
    cx.simulate_input("second");
    cx.run_until_parked();
    assert_eq!(text(&shows, &mut cx), "first\nsecond");
    assert_eq!(sent(&shows, &mut cx), 0);
    cx.simulate_keystrokes("enter");
    assert_eq!(sent(&shows, &mut cx), 1, "↩ stays the owner's");
}

#[gpui::test]
fn a_field_of_one_line_leaves_shift_enter_to_its_owner(cx: &mut TestAppContext) {
    let (shows, mut cx) = composer(None, cx);
    cx.simulate_input("one");
    cx.simulate_keystrokes("shift-enter");
    assert_eq!(text(&shows, &mut cx), "one");
}

#[gpui::test]
fn enter_while_composing_commits_without_sending(cx: &mut TestAppContext) {
    let (shows, mut cx) = composer(Some(8), cx);
    let input = cx.read(|cx| shows.read(cx).input.clone());
    input.update_in(&mut cx, |input, window, cx| {
        input.replace_and_mark_text_in_range(None, "にほん", None, window, cx)
    });
    cx.simulate_keystrokes("shift-enter");
    assert_eq!(text(&shows, &mut cx), "にほん");
    input.update_in(&mut cx, |input, window, cx| {
        input.replace_text_in_range(None, "日本", window, cx)
    });
    assert!(!input.read_with(&cx, |input, _| input.composing()));
    assert_eq!(text(&shows, &mut cx), "日本");
    assert_eq!(sent(&shows, &mut cx), 0);
}

#[gpui::test]
fn a_paste_keeps_its_lines(cx: &mut TestAppContext) {
    let (shows, mut cx) = composer(Some(8), cx);
    cx.write_to_clipboard(ClipboardItem::new_string("a\r\nb\rc\nd".into()));
    cx.simulate_keystrokes("cmd-v");
    cx.run_until_parked();
    assert_eq!(text(&shows, &mut cx), "a\nb\nc\nd");

    let (shows, mut cx) = composer(None, &mut cx.cx);
    cx.write_to_clipboard(ClipboardItem::new_string("a\nb".into()));
    cx.simulate_keystrokes("cmd-v");
    cx.run_until_parked();
    assert_eq!(text(&shows, &mut cx), "a b");
}

#[gpui::test]
fn the_field_grows_to_its_rows_then_scrolls(cx: &mut TestAppContext) {
    let (shows, mut cx) = composer(Some(3), cx);
    let input = cx.read(|cx| shows.read(cx).input.clone());
    let drawn = |cx: &mut VisualTestContext| {
        input.read_with(cx, |input, _| (input.rows_drawn(), input.grown()))
    };
    assert_eq!(drawn(&mut cx), (1, 0.));
    cx.simulate_input("one");
    cx.simulate_keystrokes("shift-enter");
    cx.simulate_input("two");
    cx.run_until_parked();
    let (rows, grown) = drawn(&mut cx);
    assert_eq!(rows, 2);
    assert!(grown > 0.);
    let row = grown;
    for line in ["three", "four", "five"] {
        cx.simulate_keystrokes("shift-enter");
        cx.simulate_input(line);
    }
    cx.run_until_parked();
    assert_eq!(drawn(&mut cx), (3, row * 2.), "no taller than its rows");
}

#[gpui::test]
fn up_and_down_go_a_line_and_past_the_ends_are_the_owners(cx: &mut TestAppContext) {
    let (shows, mut cx) = composer(Some(8), cx);
    let input = cx.read(|cx| shows.read(cx).input.clone());
    cx.simulate_input("abc");
    cx.simulate_keystrokes("shift-enter");
    cx.simulate_input("def");
    cx.run_until_parked();
    let caret = |cx: &mut VisualTestContext| input.read_with(cx, |input, _| input.cursor_offset());
    assert_eq!(caret(&mut cx), 7);
    cx.simulate_keystrokes("up");
    assert_eq!(caret(&mut cx), 3, "the same place a line up");
    cx.simulate_keystrokes("up");
    assert_eq!(caret(&mut cx), 3, "the first line's up isn't the field's");
    cx.simulate_keystrokes("shift-down");
    let selected = input.read_with(&cx, |input, _| input.selected_range.clone());
    assert_eq!(selected, 3..7);
}

#[gpui::test]
fn back_to_one_line_its_lines_join(cx: &mut TestAppContext) {
    let (shows, mut cx) = composer(Some(8), cx);
    let input = cx.read(|cx| shows.read(cx).input.clone());
    cx.simulate_input("a");
    cx.simulate_keystrokes("shift-enter");
    cx.simulate_input("b");
    input.update(&mut cx, |input, cx| input.set_multi_line(None, cx));
    cx.run_until_parked();
    assert_eq!(text(&shows, &mut cx), "a b");
    assert_eq!(input.read_with(&cx, |input, _| input.rows_drawn()), 1);
}

#[gpui::test]
fn up_and_down_while_composing_are_the_input_methods(cx: &mut TestAppContext) {
    let (shows, mut cx) = composer(Some(8), cx);
    let input = cx.read(|cx| shows.read(cx).input.clone());
    cx.simulate_input("abc");
    cx.simulate_keystrokes("shift-enter");
    cx.simulate_input("def");
    input.update_in(&mut cx, |input, window, cx| {
        input.replace_and_mark_text_in_range(None, "にほん", None, window, cx)
    });
    cx.run_until_parked();
    let selected = |cx: &mut VisualTestContext| {
        input.read_with(cx, |input, _| {
            (input.selected_range.clone(), input.composing())
        })
    };
    let before = selected(&mut cx);
    assert_eq!(before, (16..16, true));
    for keys in ["up", "shift-up", "down", "shift-down"] {
        cx.simulate_keystrokes(keys);
        assert_eq!(
            selected(&mut cx),
            before,
            "{keys} moved out of the composition"
        );
    }
}

#[gpui::test]
fn a_press_right_after_an_edit_lands_in_the_lines(cx: &mut TestAppContext) {
    let (shows, mut cx) = composer(Some(8), cx);
    let input = cx.read(|cx| shows.read(cx).input.clone());
    cx.simulate_input("aaaaaaaa");
    cx.simulate_keystrokes("shift-enter");
    cx.simulate_input("bbbbbbbb");
    cx.run_until_parked();
    let field = input.read_with(&cx, |input, _| input.last_bounds.expect("drawn"));
    let row = input.read_with(&cx, |input, _| input.lines.as_ref().unwrap().line_height);
    cx.update(|window, cx| {
        input.update(cx, |input, cx| input.set_text("日本".into(), 0, window, cx));
        let mut x = field.left();
        while x < field.right() {
            for y in [field.top() + row / 2., field.top() + row * 1.5] {
                let down = MouseDownEvent {
                    button: MouseButton::Left,
                    position: point(x, y),
                    modifiers: Modifiers::none(),
                    click_count: 1,
                    first_mouse: false,
                };
                window.dispatch_event(PlatformInput::MouseDown(down), cx);
                let landed = input.read(cx).selected_range.clone();
                let text = input.read(cx).text();
                assert!(
                    landed.end <= text.len()
                        && text.is_char_boundary(landed.start)
                        && text.is_char_boundary(landed.end),
                    "a press landed at {landed:?} in {text:?}"
                );
            }
            x += px(3.);
        }
    });
    cx.run_until_parked();
}
