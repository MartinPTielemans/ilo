use std::rc::Rc;

use gpui::{Entity, Modifiers, Pixels, Point, TestAppContext, VisualTestContext, point, px};

use super::{
    CARD_FIELD_INSET, CARD_MORE_X, CARD_MORE_Y, CARD_NAME_GAP, CARD_NAME_HEIGHT, CARD_NAME_TOP,
    CARD_SLOT, CARD_SLOT_X, CARD_WIDTH, SPACES_INSET, card_x,
};
use crate::shell::{Naming, Section, Shell, recorder::Recorder};

fn library(cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext, Rc<Recorder>) {
    cx.update(|cx| {
        crate::shell::commands::bind_keys(cx);
        crate::text_input::bind_keys(cx);
    });
    let host = Rc::new(Recorder::default());
    let browser = host.clone();
    let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
    cx.update(|window, _| window.activate_window());
    shell.update(cx, |shell, cx| {
        let space = |id: u64, name: &str| {
            (
                id,
                name.to_string().into(),
                None,
                1,
                "".into(),
                "".into(),
                "".into(),
            )
        };
        shell.set_spaces(vec![space(1, "Home"), space(2, "Work")], cx);
        shell.set_space(1, cx);
        shell.section = Section::Spaces;
        shell.set_library(true, cx);
        shell.library_motion = None;
        shell.sidebar_fade = None;
    });
    cx.run_until_parked();
    host.take();
    (shell, cx, host)
}

fn in_field(index: usize, x: f32) -> Point<Pixels> {
    let y = SPACES_INSET + CARD_NAME_TOP + CARD_NAME_HEIGHT / 2.;
    point(px(card_x(index) + CARD_FIELD_INSET + x), px(y))
}

fn name(index: usize) -> Point<Pixels> {
    in_field(index, CARD_SLOT_X + CARD_SLOT + CARD_NAME_GAP + 8.)
}

fn slot(index: usize) -> Point<Pixels> {
    in_field(index, CARD_SLOT_X + CARD_SLOT / 2.)
}

fn click(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_click(at, Modifiers::none());
    cx.run_until_parked();
}

fn renaming_in_card(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Option<u64> {
    shell.read_with(cx, |shell, _| match shell.renaming.as_ref() {
        Some(renaming) if renaming.in_library => match renaming.naming {
            Naming::Space(space) => Some(space),
            _ => None,
        },
        _ => None,
    })
}

fn library_open(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> bool {
    shell.read_with(cx, |shell, _| shell.library_open)
}

#[gpui::test]
fn a_click_on_a_card_s_name_edits_it_in_place(cx: &mut TestAppContext) {
    let (shell, cx, host) = library(cx);
    click(cx, name(1));
    assert_eq!(
        renaming_in_card(&shell, cx),
        Some(2),
        "the name isn't a field"
    );
    assert!(host.shown.borrow().is_empty(), "the click showed the Space");
    assert!(library_open(&shell, cx), "the Library closed");
    cx.simulate_input("Play");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    assert_eq!(host.take_edits(), ["rename space 2 Play"]);
    assert_eq!(renaming_in_card(&shell, cx), None, "the field stayed");
    assert!(library_open(&shell, cx), "return closed the Library");
}

#[gpui::test]
fn escape_puts_back_the_card_s_old_name(cx: &mut TestAppContext) {
    let (shell, cx, host) = library(cx);
    click(cx, name(1));
    cx.simulate_input("Play");
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(host.take_edits().is_empty(), "the Space was renamed");
    assert_eq!(renaming_in_card(&shell, cx), None, "the field stayed");
    assert!(library_open(&shell, cx), "escape closed the Library");
}

#[gpui::test]
fn an_empty_name_puts_back_the_old_one(cx: &mut TestAppContext) {
    let (shell, cx, host) = library(cx);
    click(cx, name(1));
    cx.simulate_keystrokes("backspace enter");
    cx.run_until_parked();
    assert!(host.take_edits().is_empty(), "the Space was renamed");
    assert_eq!(renaming_in_card(&shell, cx), None, "the field stayed");
}

#[gpui::test]
fn a_click_outside_the_field_keeps_the_name(cx: &mut TestAppContext) {
    let (shell, cx, host) = library(cx);
    click(cx, name(1));
    cx.simulate_input("Play");
    click(
        cx,
        point(px(card_x(1) + CARD_WIDTH / 2.), px(SPACES_INSET / 2.)),
    );
    assert_eq!(host.take_edits(), ["rename space 2 Play"]);
    assert_eq!(renaming_in_card(&shell, cx), None, "the field stayed");
    assert!(library_open(&shell, cx), "the click closed the Library");

    click(cx, name(0));
    cx.simulate_input("Rest");
    let height = cx.update(|window, _| f32::from(window.viewport_size().height));
    click(cx, point(px(card_x(1) + CARD_WIDTH / 2.), px(height / 2.)));
    assert_eq!(host.take_edits(), ["rename space 1 Rest"]);
    assert_eq!(*host.shown.borrow(), [2], "the card's Space isn't shown");
    assert!(!library_open(&shell, cx), "the Library stayed open");
}

#[gpui::test]
fn clicks_in_the_field_stay_in_it(cx: &mut TestAppContext) {
    let (shell, cx, host) = library(cx);
    click(cx, name(1));
    cx.simulate_input("Play");
    click(cx, name(1));
    assert_eq!(renaming_in_card(&shell, cx), Some(2), "the field closed");
    assert!(host.shown.borrow().is_empty(), "the click showed the Space");
    assert!(library_open(&shell, cx), "the Library closed");
    click(cx, name(0));
    assert_eq!(host.take_edits(), ["rename space 2 Play"]);
    assert_eq!(
        renaming_in_card(&shell, cx),
        Some(1),
        "the other name isn't a field"
    );
}

#[gpui::test]
fn closing_the_library_keeps_the_name(cx: &mut TestAppContext) {
    let (shell, cx, host) = library(cx);
    click(cx, name(1));
    cx.simulate_input("Play");
    shell.update(cx, |shell, cx| shell.set_library(false, cx));
    cx.run_until_parked();
    assert_eq!(host.take_edits(), ["rename space 2 Play"]);
    assert_eq!(renaming_in_card(&shell, cx), None, "the field stayed");
}

fn fields_shown(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> (bool, bool) {
    shell.read_with(cx, |shell, _| {
        let drawn = shell.fields_drawn.borrow();
        (drawn[&1], drawn[&2])
    })
}

fn move_to(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.run_until_parked();
}

#[gpui::test]
fn a_card_s_field_shows_its_plate_under_the_pointer_or_while_renamed(cx: &mut TestAppContext) {
    let (shell, cx, _) = library(cx);
    assert_eq!(fields_shown(&shell, cx), (false, false), "at rest");
    move_to(cx, name(1));
    assert_eq!(
        fields_shown(&shell, cx),
        (false, true),
        "the pointer on the second's name"
    );
    move_to(cx, slot(1));
    assert_eq!(
        fields_shown(&shell, cx),
        (false, true),
        "the pointer on the second's slot"
    );
    move_to(
        cx,
        point(px(card_x(1) + CARD_WIDTH / 2.), px(SPACES_INSET + 150.)),
    );
    assert_eq!(
        fields_shown(&shell, cx),
        (false, false),
        "the pointer on the card, off its field"
    );
    click(cx, name(0));
    move_to(
        cx,
        point(px(card_x(1) + CARD_WIDTH / 2.), px(SPACES_INSET + 150.)),
    );
    assert_eq!(
        fields_shown(&shell, cx),
        (true, false),
        "the first's name typed over"
    );
}

#[gpui::test]
fn a_card_s_parts_are_where_they_say_they_are_drawn(cx: &mut TestAppContext) {
    let (shell, cx, _) = library(cx);
    let height = cx.update(|window, _| window.viewport_size().height);
    let place = |what: &'static str, space: u64, cx: &mut VisualTestContext| {
        shell.read_with(cx, |shell, _| {
            let places = shell.card_places.borrow();
            places.get(&(what, space)).copied()
        })
    };
    let foot = height - px(SPACES_INSET + CARD_MORE_Y);
    for (index, space) in [(0, 1), (1, 2)] {
        let left = card_x(index);
        let expected = [
            (
                "card",
                point(px(left + CARD_WIDTH / 2.), px(SPACES_INSET + 150.)),
            ),
            ("field", name(index)),
            ("name", name(index)),
            ("slot", slot(index)),
            ("more", point(px(left + CARD_WIDTH - CARD_MORE_X), foot)),
            ("handle", point(px(left + CARD_MORE_X), foot)),
        ];
        for (what, at) in expected {
            let Some(bounds) = place(what, space, cx) else {
                panic!("card {index} didn't say where its {what} is drawn")
            };
            assert!(
                bounds.contains(&at),
                "card {index}'s {what} {bounds:?} isn't over {at:?}"
            );
        }
    }
    let field = place("field", 2, cx).unwrap();
    move_to(cx, field.center());
    assert_eq!(
        fields_shown(&shell, cx),
        (false, true),
        "the pointer at the logged middle"
    );
}

fn more(index: usize, cx: &mut VisualTestContext) -> Point<Pixels> {
    let height = cx.update(|window, _| window.viewport_size().height);
    let foot = height - px(SPACES_INSET + CARD_MORE_Y);
    point(px(card_x(index) + CARD_WIDTH - CARD_MORE_X), foot)
}

#[gpui::test]
fn a_card_s_more_button_opens_its_space_s_menu(cx: &mut TestAppContext) {
    let (shell, cx, host) = library(cx);
    let at = more(1, cx);
    move_to(cx, at);
    click(cx, at);
    {
        let menus = host.menus.borrow();
        assert_eq!(menus.len(), 1, "no menu, or more than one");
        assert!(
            menus[0]
                .iter()
                .any(|(title, _)| title.as_ref() == "Rename Space…"),
            "not the Space's"
        );
    }
    assert_eq!(
        host.menu_at.get(),
        Some(at),
        "the menu isn't at the pointer"
    );
    assert!(host.shown.borrow().is_empty(), "the ••• showed the Space");
    assert!(library_open(&shell, cx), "the Library closed");
    cx.update(|_, cx| host.choose("Rename Space…", cx));
    cx.run_until_parked();
    let renamed = shell.read_with(cx, |shell, _| {
        shell.renaming.as_ref().map(|renaming| renaming.naming)
    });
    assert!(matches!(renamed, Some(Naming::Space(2))), "not Work's menu");
}
