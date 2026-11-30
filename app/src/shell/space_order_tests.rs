use std::rc::Rc;

use gpui::{
    Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext, point, px,
};

use crate::shell::{Command, Section, Shell, SpaceEntry, recorder::Recorder};
use crate::tokens::shell::library::{
    CARD_GAP, CARD_MORE_X, CARD_MORE_Y, CARD_WIDTH, COLUMN_WIDTH, SPACES_INSET,
};

fn entry(id: u64) -> SpaceEntry {
    (
        id,
        format!("Space {id}").into(),
        None,
        1,
        "".into(),
        "".into(),
        "".into(),
    )
}

fn window(cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext, Rc<Recorder>) {
    let host = Rc::new(Recorder::default());
    let browser = host.clone();
    let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
    cx.update(|window, _| window.activate_window());
    report(&shell, cx, &[1, 2, 3]);
    shell.update(cx, |shell, cx| shell.set_space(1, cx));
    cx.run_until_parked();
    host.take_edits();
    host.shown.take();
    (shell, cx, host)
}

fn report_gliding(shell: &Entity<Shell>, cx: &mut VisualTestContext, order: &[u64]) {
    let spaces = order.iter().map(|&id| entry(id)).collect();
    shell.update(cx, |shell, cx| shell.set_spaces(spaces, cx));
    cx.run_until_parked();
}

fn report(shell: &Entity<Shell>, cx: &mut VisualTestContext, order: &[u64]) {
    report_gliding(shell, cx, order);
    shell.update(cx, |shell, cx| {
        shell.space_sent.slides.clear();
        cx.notify();
    });
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

fn glide_from(shell: &Entity<Shell>, cx: &mut VisualTestContext, space: u64) -> f32 {
    shell.read_with(cx, |shell, _| {
        shell
            .space_sent
            .slides
            .get(&space)
            .map_or(0., |&(from, _)| from)
    })
}

fn hold(cx: &mut VisualTestContext, from: Point<Pixels>, to: Point<Pixels>) {
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(
        from + point(px(6.), px(0.)),
        MouseButton::Left,
        Modifiers::none(),
    );
    cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
}

fn let_go(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
}

fn library(cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext, Rc<Recorder>) {
    let (shell, cx, host) = window(cx);
    shell.update(cx, |shell, cx| {
        shell.section = Section::Spaces;
        shell.set_library(true, cx);
        shell.library_motion = None;
        shell.sidebar_fade = None;
    });
    cx.run_until_parked();
    host.take_edits();
    host.shown.take();
    (shell, cx, host)
}

fn handle(shell: &Entity<Shell>, cx: &mut VisualTestContext, space: u64) -> Point<Pixels> {
    shell.read_with(cx, |shell, _| {
        let middle = shell.space_places()[&space] - shell.cards_at();
        let x = COLUMN_WIDTH + middle - CARD_WIDTH / 2. + CARD_MORE_X;
        point(
            px(x),
            shell.viewport.height - px(SPACES_INSET + CARD_MORE_Y),
        )
    })
}

#[allow(dead_code)]
fn frame(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

const PITCH: f32 = CARD_WIDTH + CARD_GAP;

fn moved(
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
    space: u64,
    cells: f32,
    extra: f32,
) -> Point<Pixels> {
    handle(shell, cx, space) + point(px(cells * PITCH + extra), px(0.))
}

fn aside(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<(u64, f32)> {
    let mut aside: Vec<_> = shell.read_with(cx, |shell, _| {
        shell
            .space_sent
            .to
            .iter()
            .map(|(&id, &by)| (id, by))
            .collect()
    });
    aside.sort_by(|a, b| a.0.cmp(&b.0));
    aside
}

#[gpui::test]
fn a_card_passing_one_neighbour_moves_only_that_one(cx: &mut TestAppContext) {
    let (shell, cx, host) = library(cx);
    let from = handle(&shell, cx, 1);
    let to = moved(&shell, cx, 1, 1., 20.);
    hold(cx, from, to);
    assert!(shell.read_with(cx, |shell, _| shell.space_dragged(1)));
    assert_eq!(aside(&shell, cx), [(2, -PITCH)]);
    let at = shell.read_with(cx, |shell, _| shell.space_shift(1));
    assert!(
        (at - (PITCH + 20.)).abs() < 1.,
        "the card follows the pointer: {at}"
    );
    assert!(
        host.take_edits().is_empty(),
        "nothing reaches the core mid-drag"
    );
}

#[gpui::test]
fn a_card_passing_two_neighbours_moves_two(cx: &mut TestAppContext) {
    let (shell, cx, _) = library(cx);
    let from = handle(&shell, cx, 1);
    let to = moved(&shell, cx, 1, 2., 20.);
    hold(cx, from, to);
    assert_eq!(aside(&shell, cx), [(2, -PITCH), (3, -PITCH)]);
}

fn freeze(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    shell.update(cx, |shell, _| {
        let later = std::time::Instant::now() + std::time::Duration::from_secs(3600);
        for (_, start) in shell.space_sent.slides.values_mut() {
            *start = later;
        }
    });
}

#[gpui::test]
fn the_release_lands_in_the_open_slot(cx: &mut TestAppContext) {
    let (shell, cx, host) = library(cx);
    let from = handle(&shell, cx, 1);
    let to = moved(&shell, cx, 1, 1., 20.);
    hold(cx, from, to);
    freeze(&shell, cx);
    let_go(cx, to);
    assert_eq!(host.take_edits(), ["move space 1 after 2"]);
    assert!(!shell.read_with(cx, |shell, _| shell.space_dragged(1)));
    assert_eq!(aside(&shell, cx), [(1, PITCH), (2, -PITCH)]);
    assert!(
        host.shown.take().is_empty(),
        "the drag was a click on the card"
    );

    freeze(&shell, cx);
    report_gliding(&shell, cx, &[2, 1, 3]);
    let from = glide_from(&shell, cx, 2);
    assert!(
        (from - PITCH).abs() < 1.,
        "the card passed starts where it was drawn: {from}"
    );
    assert!(aside(&shell, cx).is_empty());
    assert!(shell.update(cx, |shell, cx| shell.undo(cx)));
    assert_eq!(host.take_edits(), ["move space 1 after 0"]);
}

#[gpui::test]
fn escape_puts_every_card_back(cx: &mut TestAppContext) {
    let (shell, cx, host) = library(cx);
    let from = handle(&shell, cx, 1);
    let to = moved(&shell, cx, 1, 1., 20.);
    hold(cx, from, to);
    freeze(&shell, cx);
    let before = shell.read_with(cx, |shell, _| shell.space_shift(2));
    shell.update(cx, |shell, cx| shell.run(Command::Stop, "key", cx));
    assert!(aside(&shell, cx).is_empty());
    let after = shell.read_with(cx, |shell, _| shell.space_shift(2));
    assert!(
        (after - before).abs() < 1.,
        "the card passed springs back from where it is drawn: {before} {after}"
    );
    assert!(glide_from(&shell, cx, 1) > 0., "the card springs home");
    let_go(cx, to);
    assert!(host.take_edits().is_empty());
    assert!(host.shown.take().is_empty());
    assert!(shell.read_with(cx, |shell, _| shell.library_open));
}

#[gpui::test]
fn a_card_back_where_it_started_moves_nothing(cx: &mut TestAppContext) {
    let (shell, cx, host) = library(cx);
    let from = handle(&shell, cx, 1);
    let out = moved(&shell, cx, 1, 1., 20.);
    hold(cx, from, out);
    assert_eq!(aside(&shell, cx).len(), 1);
    cx.simulate_mouse_move(from, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    assert!(aside(&shell, cx).is_empty());
    let_go(cx, from);
    assert!(host.take_edits().is_empty());

    let column = point(px(COLUMN_WIDTH / 2.), from.y);
    hold(cx, from, out);
    cx.simulate_mouse_move(column, MouseButton::Left, Modifiers::none());
    let_go(cx, column);
    assert!(host.take_edits().is_empty());
    assert!(aside(&shell, cx).is_empty());

    let third = handle(&shell, cx, 3);
    cx.simulate_click(third, Modifiers::none());
    cx.run_until_parked();
    assert!(host.take_edits().is_empty());
    assert!(shell.read_with(cx, |shell, _| shell.library_open));
}

#[gpui::test]
fn a_card_held_at_the_row_s_end_scrolls_the_row(cx: &mut TestAppContext) {
    let (shell, cx, _) = library(cx);
    let order: Vec<u64> = (1..=12).collect();
    report(&shell, cx, &order);
    let (from, width) = (
        handle(&shell, cx, 1),
        shell.read_with(cx, |shell, _| shell.library_width()),
    );
    assert!(shell.read_with(cx, |shell, _| shell.cards_room()) > 0.);
    let end = point(px(COLUMN_WIDTH + width - 10.), from.y);
    hold(cx, from, end);
    shell.update(cx, |shell, _| {
        if let Some(drag) = shell.space_drag.as_mut() {
            drag.last = None;
        }
    });
    let base = std::time::Instant::now();
    let step = |cx: &mut VisualTestContext, after: u64| {
        let now = base + std::time::Duration::from_millis(after);
        shell.update(cx, |shell, cx| shell.scroll_cards_under_drag(now, cx));
    };
    let before = shell.read_with(cx, |shell, _| shell.cards_at());
    step(cx, 0);
    step(cx, 50);
    let after = shell.read_with(cx, |shell, _| shell.cards_at());
    assert!(
        (after - before - 24.).abs() < 1.,
        "50 ms at the end scrolls 24: {before} to {after}"
    );
    let now = shell.read_with(cx, |shell, _| shell.space_dragged(1));
    assert!(now, "the drag goes on");

    let middle = point(px(COLUMN_WIDTH + width / 2.), from.y);
    cx.simulate_mouse_move(middle, MouseButton::Left, Modifiers::none());
    step(cx, 100);
    step(cx, 150);
    let held = shell.read_with(cx, |shell, _| shell.cards_at());
    assert_eq!(held, after, "in the middle it doesn't");
}

#[gpui::test]
fn a_flick_with_one_move_still_moves_the_space(cx: &mut TestAppContext) {
    let (shell, cx, host) = library(cx);
    let from = handle(&shell, cx, 1);
    let to = moved(&shell, cx, 1, 1., 20.);
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::none());
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(host.take_edits(), ["move space 1 after 2"]);
}
