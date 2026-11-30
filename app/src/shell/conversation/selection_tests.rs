use std::rc::Rc;
use std::time::Instant;

use gpui::{
    ElementId, Entity, Focusable as _, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent,
    Pixels, Point, TestAppContext, VisualTestContext, point, px,
};

use super::tests::{conversation, shown};
use super::{Fold, TalkView, group};
use crate::agents::task::{Line, Opens, Trace, TraceItem, TraceStep};
use crate::selectable::Spot;
use crate::shell::{Shell, recorder::Recorder};

const ANSWER: &str = "Both museums open at ten.\n\nThe **Gulbenkian** closes at six.";

pub(super) fn answered<'a>(
    answer: &str,
    cx: &'a mut TestAppContext,
) -> (
    Entity<Shell>,
    Rc<Recorder>,
    Entity<TalkView>,
    &'a mut VisualTestContext,
) {
    let (shell, host, cx) = shown(cx);
    let mut talk = conversation(1);
    talk.lines.push(Line::Said(answer.to_string().into()));
    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    draw(&view, cx);
    (shell, host, view, cx)
}

pub(super) fn draw(view: &Entity<TalkView>, cx: &mut VisualTestContext) {
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
}

pub(super) fn answer_group() -> u64 {
    group(&("said", 1usize))
}

pub(super) fn at(
    view: &Entity<TalkView>,
    group: u64,
    piece: usize,
    index: usize,
    cx: &mut VisualTestContext,
) -> Point<Pixels> {
    view.read_with(cx, |view, _| {
        let layout = view.selection.drawn(group, piece).expect("its words drawn");
        let place = layout.position_for_index(index).expect("laid out");
        point(place.x + px(1.), place.y + layout.line_height() / 2.)
    })
}

pub(super) fn drag(
    view: &Entity<TalkView>,
    from: Point<Pixels>,
    to: Point<Pixels>,
    cx: &mut VisualTestContext,
) {
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    draw(view, cx);
    cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    draw(view, cx);
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    draw(view, cx);
}

pub(super) fn clipboard(cx: &mut VisualTestContext) -> Option<String> {
    cx.read(|cx| cx.read_from_clipboard().and_then(|item| item.text()))
}

pub(super) fn selected(
    view: &Entity<TalkView>,
    cx: &mut VisualTestContext,
) -> Option<(u64, Spot, Spot)> {
    view.read_with(cx, |view, _| view.selection.selected())
}

#[gpui::test]
fn a_drag_selects_across_paragraphs_and_cmd_c_copies_it(cx: &mut TestAppContext) {
    let (_, host, view, cx) = answered(ANSWER, cx);
    let reply = view.read_with(cx, |view, cx| view.reply.focus_handle(cx));
    cx.update(|window, cx| window.focus(&reply, cx));
    host.take();

    let words = answer_group();
    let from = at(&view, words, 0, 5, cx);
    let to = at(&view, words, 1, "The Gulbenkian".len(), cx);
    drag(&view, from, to, cx);
    assert_eq!(
        selected(&view, cx),
        Some((
            words,
            Spot { piece: 0, at: 5 },
            Spot {
                piece: 1,
                at: "The Gulbenkian".len()
            }
        ))
    );
    let focus = view.read_with(cx, |view, _| view.selection.focus_handle().clone());
    assert!(
        cx.update(|window, _| focus.is_focused(window)),
        "the selection has the keyboard"
    );
    assert!(host.take().contains(&"focus ui".to_string()));

    cx.simulate_keystrokes("cmd-c");
    assert_eq!(
        clipboard(cx).as_deref(),
        Some("museums open at ten.\nThe Gulbenkian")
    );
}

#[gpui::test]
fn with_the_page_focused_a_drag_takes_the_keyboard_and_cmd_c_copies(cx: &mut TestAppContext) {
    let (_, host, view, cx) = answered(ANSWER, cx);
    host.page_keys.set(Some(true));
    host.take();

    let words = answer_group();
    let from = at(&view, words, 1, 0, cx);
    let to = at(&view, words, 1, "The".len(), cx);
    drag(&view, from, to, cx);
    assert!(host.take().contains(&"focus ui".to_string()));
    assert_eq!(
        host.page_keys.get(),
        Some(false),
        "the page kept the keyboard"
    );
    cx.simulate_keystrokes("cmd-c");
    assert_eq!(clipboard(cx).as_deref(), Some("The"));
}

#[gpui::test]
fn clicks_select_a_word_a_paragraph_and_cmd_a_the_message(cx: &mut TestAppContext) {
    let (_, _, view, cx) = answered(ANSWER, cx);
    let words = answer_group();
    let museums = at(&view, words, 0, 7, cx);
    for clicks in [2, 3] {
        cx.simulate_event(MouseDownEvent {
            position: museums,
            modifiers: Modifiers::none(),
            button: MouseButton::Left,
            click_count: clicks,
            first_mouse: false,
        });
        cx.simulate_event(MouseUpEvent {
            position: museums,
            modifiers: Modifiers::none(),
            button: MouseButton::Left,
            click_count: clicks,
        });
        draw(&view, cx);
        cx.simulate_keystrokes("cmd-c");
        let expected = match clicks {
            2 => "museums",
            _ => "Both museums open at ten.",
        };
        assert_eq!(clipboard(cx).as_deref(), Some(expected), "{clicks} clicks");
    }
    cx.simulate_keystrokes("cmd-a");
    draw(&view, cx);
    cx.simulate_keystrokes("cmd-c");
    assert_eq!(
        clipboard(cx).as_deref(),
        Some("Both museums open at ten.\nThe Gulbenkian closes at six.")
    );
}

#[gpui::test]
fn a_link_opens_on_a_click_and_a_drag_from_it_selects(cx: &mut TestAppContext) {
    let (_, host, view, cx) = answered("Tickets at [the MAAT](https://maat.pt/en) today.", cx);
    let words = answer_group();
    let link = at(&view, words, 0, "Tickets at the ".len(), cx);
    let end = at(&view, words, 0, "Tickets at the MAAT today".len(), cx);
    drag(&view, link, end, cx);
    assert!(
        host.opened_pages.borrow().is_empty(),
        "a drag opened the link"
    );
    cx.simulate_keystrokes("cmd-c");
    assert_eq!(clipboard(cx).as_deref(), Some("MAAT today"));

    cx.simulate_click(link, Modifiers::none());
    assert_eq!(*host.opened_pages.borrow(), ["https://maat.pt/en"]);
    assert_eq!(selected(&view, cx), None, "the click kept the selection");
}

#[gpui::test]
fn a_selection_holds_while_its_words_stay_and_ends_as_they_change(cx: &mut TestAppContext) {
    let (shell, _, view, cx) = answered(ANSWER, cx);
    let words = answer_group();
    let from = at(&view, words, 0, 0, cx);
    let to = at(&view, words, 0, "Both".len(), cx);
    drag(&view, from, to, cx);
    let parses = view.read_with(cx, |view, _| view.parses.get());
    let held = selected(&view, cx);
    assert!(held.is_some());
    for _ in 0..3 {
        draw(&view, cx);
    }
    assert_eq!(
        selected(&view, cx),
        held,
        "drawing again lost the selection"
    );
    assert_eq!(
        view.read_with(cx, |view, _| view.parses.get()),
        parses,
        "the same words were parsed again"
    );

    let mut talk = conversation(1);
    talk.lines
        .push(Line::Said(format!("{ANSWER} It's free on Sundays.").into()));
    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
    draw(&view, cx);
    assert_eq!(selected(&view, cx), None);
}

#[gpui::test]
fn the_question_is_selectable_on_its_own(cx: &mut TestAppContext) {
    let (_, _, view, cx) = answered(ANSWER, cx);
    let asked = group(&ElementId::from("conversation-asked"));
    let from = at(&view, asked, 0, 2, cx);
    let into_answer = at(&view, answer_group(), 1, 4, cx);
    drag(&view, from, into_answer, cx);
    cx.simulate_keystrokes("cmd-c");
    assert_eq!(
        clipboard(cx).as_deref(),
        Some("flight to Lisbon next Friday")
    );
}

#[gpui::test]
fn a_steps_title_selects_on_a_drag_and_opens_on_a_click(cx: &mut TestAppContext) {
    let (shell, _, cx) = shown(cx);
    let mut talk = conversation(0);
    talk.lines = vec![Line::Step(TraceStep {
        key: 4,
        glyph: "icons/globe.svg",
        title: "Read the opening hours".into(),
        description: "".into(),
        running: false,
        failed: false,
        opens: Opens::Text("Mon–Sun 10:00–18:00".into()),
        ..step_defaults()
    })];
    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    draw(&view, cx);
    let words = group(&("step", 4usize));
    let open = |cx: &mut VisualTestContext| {
        view.read_with(cx, |view, _| view.is_open(Fold::Step(4), false))
    };
    let was = open(cx);
    let from = at(&view, words, 0, 0, cx);
    let to = at(&view, words, 0, "Read the".len(), cx);
    drag(&view, from, to, cx);
    assert_eq!(open(cx), was, "a drag over the title opened or folded it");
    cx.simulate_keystrokes("cmd-c");
    assert_eq!(clipboard(cx).as_deref(), Some("Read the"));

    let middle = at(&view, words, 0, 3, cx);
    cx.simulate_click(middle, Modifiers::none());
    draw(&view, cx);
    assert_ne!(open(cx), was, "a click on the title didn't open it");
}

#[gpui::test]
fn a_long_answer_is_parsed_once_as_it_draws(cx: &mut TestAppContext) {
    let answer: Vec<String> = (0..400)
        .map(|n| format!("Paragraph {n} says **something** with [a link](https://maat.pt/{n})."))
        .collect();
    let (_, _, view, cx) = answered(&answer.join("\n\n"), cx);
    let parses = view.read_with(cx, |view, _| view.parses.get());
    let start = Instant::now();
    for _ in 0..10 {
        view.update(cx, |view, cx| {
            view.scroll.set_offset(point(px(0.), px(-500.)));
            cx.notify()
        });
        cx.run_until_parked();
    }
    eprintln!("400 paragraphs: {:?} a frame", start.elapsed() / 10);
    assert_eq!(view.read_with(cx, |view, _| view.parses.get()), parses);
}

fn step_defaults() -> TraceStep {
    match conversation(1).lines.remove(0) {
        Line::Trace(Trace { mut items, .. }) => match items.remove(0) {
            TraceItem::Step(step) => step,
            _ => unreachable!(),
        },
        _ => unreachable!(),
    }
}
