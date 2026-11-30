use gpui::{FontWeight, Pixels, TestAppContext, VisualTestContext, WindowTextSystem, px, size};

use super::{its_trace, redraw, shown, stepping};
use crate::agents::task::TraceItem;
use crate::shell::Shell;
use crate::tokens::shell::conversation::{TRACE_HANG, TRACE_TEXT};
use crate::tooltip::text_width;
use gpui::Entity;

fn drawn(
    view: &Entity<super::super::TalkView>,
    name: &str,
    cx: &mut VisualTestContext,
) -> Option<gpui::Bounds<Pixels>> {
    view.read_with(cx, |view, _| view.rows_drawn.borrow().get(name).copied())
}

fn column(view: &Entity<super::super::TalkView>, cx: &mut VisualTestContext) -> (Pixels, Pixels) {
    let lines = drawn(view, "conversation-lines", cx).expect("no lines");
    (
        lines.origin.x + px(TRACE_HANG),
        lines.size.width - px(2. * TRACE_HANG),
    )
}

fn fitted(
    row: &str,
    words: &str,
    shell: &Entity<Shell>,
    view: &Entity<super::super::TalkView>,
    cx: &mut VisualTestContext,
) -> Pixels {
    let width = px(cx.update(|_, cx| {
        let system = WindowTextSystem::new(cx.text_system().clone());
        text_width(
            &words.to_string().into(),
            TRACE_TEXT,
            FontWeight::NORMAL,
            &system,
        )
    }));
    let mut window = px(1400.);
    cx.simulate_resize(size(window, px(900.)));
    redraw(shell, view, cx);
    let (left, mut wide) = column(view, cx);
    let line = drawn(view, row, cx).unwrap_or_else(|| panic!("no {row}"));
    let title = drawn(view, &format!("{row}-words"), cx).expect("no words");
    let after = (line.right() - px(TRACE_HANG)) - title.right();
    let needs = (title.left() - left) + width + after;
    for _ in 0..4 {
        window -= wide - needs;
        cx.simulate_resize(size(window, px(900.)));
        redraw(shell, view, cx);
        wide = column(view, cx).1;
    }
    assert!(
        f32::from(wide - needs).abs() < 0.5,
        "the column is {wide:?}, not {needs:?}"
    );
    width
}

#[gpui::test]
fn a_traces_rows_use_the_columns_whole_width(cx: &mut TestAppContext) {
    let (shell, _, cx) = shown(cx);
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    for live in [
        "Sending 2 requests to api.github.com",
        "Clicking “Vegetarian lasagne”",
    ] {
        let mut talk = stepping(7, true);
        if let TraceItem::Step(step) = &mut its_trace(&mut talk).items[6] {
            step.title = live.into();
        }
        shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
        for (row, words) in [
            ("trace-earlier-0", "2 earlier steps"),
            ("trace-step-6", live),
        ] {
            let width = fitted(row, words, &shell, &view, cx);
            let title = drawn(&view, &format!("{row}-words"), cx).expect("no words");
            assert!(
                title.size.width >= width - px(0.5),
                "“{words}” cut short: {:?} of the {width:?} it takes",
                title.size.width
            );
        }
    }
}

#[gpui::test]
fn a_folded_step_takes_its_note_with_it(cx: &mut TestAppContext) {
    let (shell, _, cx) = shown(cx);
    let mut talk = stepping(7, true);
    let trace = its_trace(&mut talk);
    trace
        .items
        .insert(1, TraceItem::Said("Reading the first page".into()));
    trace
        .items
        .insert(4, TraceItem::Said("Reading the next".into()));
    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let shown = |cx: &mut VisualTestContext| {
        redraw(&shell, &view, cx);
        (
            drawn(&view, "trace-step-1", cx).is_some(),
            drawn(&view, "trace-said-1", cx).is_some(),
            drawn(&view, "trace-said-4", cx).is_some(),
        )
    };
    assert_eq!(
        shown(cx),
        (false, false, true),
        "folded: step, its note, a shown one's"
    );
    view.update(cx, |view, cx| {
        view.toggle(super::Fold::Earlier(0), false, cx)
    });
    assert_eq!(
        shown(cx),
        (true, true, true),
        "unfolded: step, its note, a shown one's"
    );
    view.update(cx, |view, cx| {
        view.toggle(super::Fold::Earlier(0), false, cx)
    });
    assert_eq!(shown(cx), (false, false, true), "folded again");
}

fn skilled() -> crate::agents::task::Conversation {
    let mut talk = stepping(3, true);
    if let TraceItem::Step(step) = &mut its_trace(&mut talk).items[1] {
        step.skill = Some("GitHub");
    }
    talk
}

fn heard(
    shell: &Entity<Shell>,
    view: &Entity<super::super::TalkView>,
    cx: &mut VisualTestContext,
) -> Vec<(gpui::accesskit::Role, String, String)> {
    use gpui::accesskit::Role;
    cx.simulate_a11y_activation();
    redraw(shell, view, cx);
    let tree = cx.a11y_tree().expect("GPUI built a tree");
    (tree.nodes.iter())
        .filter(|(_, node)| matches!(node.role(), Role::Label | Role::Link))
        .filter_map(|(_, node)| {
            let hint = node.description().unwrap_or_default().to_string();
            Some((node.role(), node.label()?.to_string(), hint))
        })
        .collect()
}

#[gpui::test]
fn a_skill_read_has_its_own_row_before_its_step(cx: &mut TestAppContext) {
    use gpui::accesskit::Role;
    let (shell, _, cx) = shown(cx);
    shell.update(cx, |shell, cx| shell.set_conversation(Some(skilled()), cx));
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let lines = heard(&shell, &view, cx);
    let at = |words: &str| {
        (lines.iter().position(|(_, each, _)| each == words))
            .unwrap_or_else(|| panic!("no “{words}” among {lines:?}"))
    };
    let row = at("Read the GitHub skill");
    assert_eq!(
        row + 1,
        at("Read page 1"),
        "not just before its step: {lines:?}"
    );
    assert_eq!(
        lines[row],
        (
            Role::Link,
            "Read the GitHub skill".into(),
            "Opens in Settings".into()
        )
    );
    let rows = (lines.iter()).filter(|(_, words, _)| words.contains("skill"));
    assert_eq!(rows.count(), 1, "{lines:?}");
}

#[gpui::test]
fn a_skills_row_opens_it_in_settings(cx: &mut TestAppContext) {
    let (shell, host, cx) = shown(cx);
    shell.update(cx, |shell, cx| shell.set_conversation(Some(skilled()), cx));
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    redraw(&shell, &view, cx);
    let row = drawn(&view, "trace-skill-1", cx).expect("no skill row");
    host.take();
    cx.simulate_click(row.center(), gpui::Modifiers::none());
    cx.run_until_parked();
    assert_eq!(host.take(), ["skill GitHub"]);
}

#[gpui::test]
fn a_skills_row_uses_the_columns_whole_width(cx: &mut TestAppContext) {
    let (shell, _, cx) = shown(cx);
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    shell.update(cx, |shell, cx| shell.set_conversation(Some(skilled()), cx));
    let words = "Read the GitHub skill";
    let width = fitted("trace-skill-1", words, &shell, &view, cx);
    let title = drawn(&view, "trace-skill-1-words", cx).expect("no words");
    assert!(
        title.size.width >= width - px(0.5),
        "“{words}” cut short: {:?} of the {width:?} it takes",
        title.size.width
    );
}
