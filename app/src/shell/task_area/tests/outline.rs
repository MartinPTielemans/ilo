use gpui::{Hsla, rgba};

use super::*;
use crate::palette::Tone;
use crate::tokens::shell::{PAGE_OUTLINE, PAGE_OUTLINE_LIGHT, PAGE_OUTLINE_WIDTH};

fn toned(shell: &Entity<Shell>, tone: Tone, cx: &mut VisualTestContext) {
    shell.update(cx, |shell, _| shell.force_tone(Some(tone)));
    draw(shell, cx);
    draw(shell, cx);
    assert_eq!(shell.read_with(cx, |shell, _| shell.palette.tone), tone);
}

fn page_card(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    shell.read_with(cx, |shell, _| {
        let (card, _) = shell.page_frame(shell.viewport);
        watched(shell.page_part(card))
    })
}

fn line(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
    shell.read_with(cx, |shell, _| {
        shell.task_area.as_ref().unwrap().outlined.get()
    })
}

fn outlined(shell: &Entity<Shell>, card: Bounds<Pixels>, tone: Tone, cx: &mut VisualTestContext) {
    let width = px(PAGE_OUTLINE_WIDTH);
    assert_eq!(line(shell, cx), Some(card), "{tone:?}: no outline round it");
    let mut line = shell.read_with(cx, |shell, _| shell.watched_outline(card));
    let style = line.style();
    let at = |edge: Pixels| Some(gpui::Length::from(edge));
    assert!(
        style.inset.left == at(card.left() - width)
            && style.inset.top == at(card.top() - width)
            && style.size.width == at(card.size.width + 2. * width)
            && style.size.height == at(card.size.height + 2. * width),
        "{tone:?}: not outside the card on all four sides"
    );
    let sides = &style.border_widths;
    for side in [sides.left, sides.top, sides.right, sides.bottom] {
        assert!(side == Some(width.into()), "{tone:?}: a side with no line");
    }
    let ink = match tone {
        Tone::Dark => PAGE_OUTLINE,
        Tone::Light => PAGE_OUTLINE_LIGHT,
    };
    assert_eq!(style.border_color, Some(Hsla::from(rgba(ink))), "{tone:?}");
}

#[gpui::test]
fn a_watched_page_has_the_pages_own_outline_in_both_tones(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    watching(&shell, &host, cx);
    for tone in [Tone::Dark, Tone::Light] {
        toned(&shell, tone, cx);
        let card = page_card(&shell, cx);
        outlined(&shell, card, tone, cx);
    }
}

#[gpui::test]
fn a_page_watched_in_its_tile_has_the_pages_own_outline_in_both_tones(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    watching_tile(&shell, &host, cx);
    for tone in [Tone::Dark, Tone::Light] {
        toned(&shell, tone, cx);
        let card = page_card(&shell, cx);
        outlined(&shell, card, tone, cx);
    }
}

#[gpui::test]
fn a_driven_page_has_its_own_outline_alone(cx: &mut TestAppContext) {
    let (shell, _, cx) = shell_with_task(cx);
    watching_working(&shell, cx);
    for tone in [Tone::Dark, Tone::Light] {
        toned(&shell, tone, cx);
        let card = page_card(&shell, cx);
        outlined(&shell, card, tone, cx);
    }
}

#[gpui::test]
fn a_page_driven_in_its_tile_has_its_own_outline_alone(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    host.shows_tiles.set(Some(true));
    watching_working(&shell, cx);
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.watch_tile_shown()),
        Some(30)
    );
    for tone in [Tone::Dark, Tone::Light] {
        toned(&shell, tone, cx);
        let card = page_card(&shell, cx);
        outlined(&shell, card, tone, cx);
    }
}
