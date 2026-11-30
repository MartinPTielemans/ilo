use std::{rc::Rc, sync::Arc, time::Duration};

use gpui::{
    Bounds, Entity, Modifiers, Pixels, RenderImage, TestAppContext, VisualTestContext, point, px,
};

use super::{PagePicture, REST};
use crate::shell::{Folders, Shell, recorder::Recorder};

fn window(cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext, Rc<Recorder>) {
    let host = Rc::new(Recorder::default());
    let browser = host.clone();
    let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
    shell.update(cx, |shell, cx| {
        shell.set_spaces(
            vec![(1, "Space".into(), None, 1, "".into(), "".into(), "".into())],
            cx,
        );
        shell.set_space(1, cx);
        shell.set_tabs(
            1,
            Vec::new(),
            vec![10, 20],
            Vec::new(),
            Folders::default(),
            cx,
        );
        shell.set_selected(10, cx);
    });
    cx.run_until_parked();
    host.take();
    (shell, cx, host)
}

fn page() -> PagePicture {
    PagePicture::from_bgra(vec![0; 400 * 200 * 4], 400, 200).unwrap()
}

fn answer(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    let request = shell.read_with(cx, |shell, _| shell.picture.as_ref().unwrap().request);
    shell.update(cx, |shell, cx| {
        shell.page_pictured(request, Some(page()), cx)
    });
    cx.run_until_parked();
}

fn picture_arrives(shell: &Entity<Shell>, cx: &mut VisualTestContext, tab: u64) {
    shell.update(cx, |shell, cx| shell.page_elsewhere(tab, cx));
    answer(shell, cx);
}

fn card(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    shell.read_with(cx, |shell, _| shell.picture_card())
}

fn picture_at(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
    let now = cx.executor().now();
    shell.read_with(cx, |shell, _| shell.picture_bounds(now))
}

fn after(time: Duration, shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    cx.executor().advance_clock(time);
    shell.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
}

fn moving(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> bool {
    shell.read_with(cx, |shell, _| {
        shell
            .picture
            .as_ref()
            .is_some_and(|picture| picture.motion.is_some())
    })
}

fn asked(host: &Recorder) -> Vec<String> {
    host.take()
        .into_iter()
        .filter(|call| call.starts_with("picture"))
        .collect()
}

fn image(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Option<Arc<RenderImage>> {
    shell.read_with(cx, |shell, _| {
        Some(shell.picture.as_ref()?.image.as_ref()?.image.clone())
    })
}

fn pictured(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> bool {
    shell.read_with(cx, |shell, _| shell.picture.is_some())
}

#[gpui::test]
fn a_page_elsewhere_is_asked_for_once(cx: &mut TestAppContext) {
    let (shell, cx, host) = window(cx);
    shell.update(cx, |shell, cx| shell.page_elsewhere(10, cx));
    assert_eq!(asked(&host), ["picture 10"]);
    shell.update(cx, |shell, cx| shell.page_elsewhere(10, cx));
    assert!(asked(&host).is_empty());
    shell.update(cx, |shell, cx| shell.page_elsewhere(20, cx));
    assert!(asked(&host).is_empty());
    assert!(shell.read_with(cx, |shell, _| shell.pictured(10) && !shell.pictured(20)));
}

#[gpui::test]
fn a_picture_answered_inside_the_ask_comes_after_it(cx: &mut TestAppContext) {
    let (shell, cx, host) = window(cx);
    host.pictures.replace(Some((shell.downgrade(), page())));
    shell.update(cx, |shell, cx| shell.page_elsewhere(10, cx));
    assert_eq!(asked(&host), ["picture 10"]);
    cx.run_until_parked();
    assert!(asked(&host).is_empty());
    assert!(picture_at(&shell, cx).is_some());

    shell.update(cx, |shell, cx| shell.became_key(cx));
    assert_eq!(asked(&host), ["picture 10"]);
    cx.run_until_parked();
    assert!(asked(&host).is_empty());
    assert!(picture_at(&shell, cx).is_some());
}

#[gpui::test]
fn the_picture_rests_at_four_fifths_of_the_card(cx: &mut TestAppContext) {
    let (shell, cx, host) = window(cx);
    shell.update(cx, |shell, cx| shell.page_elsewhere(10, cx));
    assert!(picture_at(&shell, cx).is_none());
    answer(&shell, cx);
    assert_eq!(asked(&host), ["picture 10"]);

    let first = picture_at(&shell, cx).unwrap();
    after(Duration::from_millis(60), &shell, cx);
    let middle = picture_at(&shell, cx).unwrap();
    assert!(moving(&shell, cx));
    after(Duration::from_millis(300), &shell, cx);
    assert!(!moving(&shell, cx));
    let rest = picture_at(&shell, cx).unwrap();
    assert!(first.size.width > middle.size.width && middle.size.width > rest.size.width);

    let card = card(&shell, cx);
    let (card_width, card_height) = (f32::from(card.size.width), f32::from(card.size.height));
    let (width, height) = (f32::from(rest.size.width), f32::from(rest.size.height));
    assert!(width <= REST * card_width + 0.01 && height <= REST * card_height + 0.01);
    assert!(
        (width - REST * card_width).abs() < 0.01 || (height - REST * card_height).abs() < 0.01,
        "{width}x{height} touches neither 0.8 side of {card_width}x{card_height}"
    );
    assert!(
        (width / height - 2.).abs() < 0.01,
        "it keeps the page's shape: {width}x{height}"
    );
    let (centre, card_centre) = (rest.center(), card.center());
    assert!((f32::from(centre.x) - f32::from(card_centre.x)).abs() < 0.01);
    assert!((f32::from(centre.y) - f32::from(card_centre.y)).abs() < 0.01);
}

#[gpui::test]
fn a_click_on_the_picture_takes_the_page_back(cx: &mut TestAppContext) {
    let (shell, cx, host) = window(cx);
    shell.update(cx, |shell, cx| shell.select(10, cx));
    assert!(host.take().is_empty());
    picture_arrives(&shell, cx, 10);
    host.take();

    let card = card(&shell, cx);
    let corner = card.origin + point(px(3.), px(3.));
    cx.simulate_click(corner, Modifiers::none());
    cx.executor().advance_clock(Duration::from_millis(300));
    cx.run_until_parked();
    assert!(
        host.take().is_empty(),
        "a click beside the picture took the page"
    );

    shell.update(cx, |shell, cx| shell.select(10, cx));
    assert_eq!(host.take(), ["select 10"]);

    cx.simulate_click(card.center(), Modifiers::none());
    assert_eq!(host.take(), ["select 10"]);
    cx.simulate_click(card.center(), Modifiers::none());
    shell.update(cx, |shell, cx| shell.became_key(cx));
    cx.executor().advance_clock(Duration::from_millis(300));
    cx.run_until_parked();
    assert_eq!(host.take(), ["page dialog none"]);
}

#[gpui::test]
fn the_window_a_page_leaves_shows_the_taker_s_picture_at_once(cx: &mut TestAppContext) {
    let (taker, cx, _) = window(cx);
    picture_arrives(&taker, cx, 10);
    let shown = image(&taker, cx).unwrap();
    let (giver, cx, host) = window(cx);
    giver.update(cx, |shell, cx| shell.page_elsewhere(10, cx));
    assert_eq!(asked(&host), ["picture 10"]);
    assert!(Arc::ptr_eq(&image(&giver, cx).unwrap(), &shown));
    let card = card(&giver, cx);
    let first = picture_at(&giver, cx).unwrap();
    assert!(
        (first.size.width - card.size.width).abs() < px(2.)
            || (first.size.height - card.size.height).abs() < px(2.),
        "it starts at the card's size: {:?} in {:?}",
        first.size,
        card.size
    );
    after(Duration::from_millis(300), &giver, cx);
    let rest = picture_at(&giver, cx).unwrap();
    assert!(first.size.width > rest.size.width);

    answer(&giver, cx);
    assert!(!Arc::ptr_eq(&image(&giver, cx).unwrap(), &shown));
    assert_eq!(
        picture_at(&giver, cx),
        Some(rest),
        "it replaces it without stepping back"
    );

    drop(shown);
    giver.update(cx, |shell, cx| shell.page_elsewhere(0, cx));
    taker.update(cx, |shell, cx| shell.page_elsewhere(0, cx));
    cx.run_until_parked();
    giver.update(cx, |shell, cx| shell.page_elsewhere(10, cx));
    assert!(image(&giver, cx).is_none());
}

#[gpui::test]
fn the_window_coming_to_the_front_takes_the_picture_again(cx: &mut TestAppContext) {
    let (shell, cx, host) = window(cx);
    picture_arrives(&shell, cx, 10);
    host.take();

    shell.update(cx, |shell, cx| shell.became_key(cx));
    assert_eq!(asked(&host), ["picture 10"]);
    shell.update(cx, |shell, cx| shell.became_key(cx));
    assert!(asked(&host).is_empty());
    answer(&shell, cx);
    assert!(asked(&host).is_empty());
    assert!(shell.read_with(cx, |shell, _| shell.stale_pictures.is_empty()));
    assert!(picture_at(&shell, cx).is_some());
}

#[gpui::test]
fn the_picture_goes_with_the_page_it_stands_for(cx: &mut TestAppContext) {
    let (shell, cx, host) = window(cx);
    picture_arrives(&shell, cx, 10);
    shell.update(cx, |shell, cx| shell.page_elsewhere(0, cx));
    assert!(!pictured(&shell, cx));

    picture_arrives(&shell, cx, 10);
    shell.update(cx, |shell, cx| shell.set_selected(20, cx));
    assert!(!pictured(&shell, cx));

    shell.update(cx, |shell, cx| shell.set_selected(10, cx));
    picture_arrives(&shell, cx, 10);
    shell.update(cx, |shell, cx| shell.set_selected(0, cx));
    assert!(!pictured(&shell, cx));
    cx.run_until_parked();
    assert!(shell.read_with(cx, |shell, _| shell.stale_pictures.is_empty()));

    shell.update(cx, |shell, cx| shell.set_selected(10, cx));
    picture_arrives(&shell, cx, 10);
    shell.update(cx, |shell, cx| shell.set_selected(10, cx));
    assert!(pictured(&shell, cx));

    shell.update(cx, |shell, cx| shell.page_elsewhere(0, cx));
    host.take();
    shell.update(cx, |shell, cx| shell.page_elsewhere(10, cx));
    let request = shell.read_with(cx, |shell, _| shell.picture.as_ref().unwrap().request);
    shell.update(cx, |shell, cx| shell.set_selected(20, cx));
    assert_eq!(asked(&host), ["picture 10"]);
    shell.update(cx, |shell, cx| {
        shell.page_pictured(request, Some(page()), cx)
    });
    cx.run_until_parked();
    assert!(!pictured(&shell, cx));
}

#[gpui::test]
fn a_page_that_is_live_here_is_never_captured(cx: &mut TestAppContext) {
    let (shell, cx, host) = window(cx);
    shell.update(cx, |shell, cx| {
        shell.became_key(cx);
        shell.set_selected(20, cx);
        shell.set_selected(10, cx);
        shell.became_key(cx);
    });
    cx.run_until_parked();
    assert!(asked(&host).is_empty());
    assert!(!pictured(&shell, cx));
    assert!(picture_at(&shell, cx).is_none());
}

fn report(shell: &Entity<Shell>, cx: &mut VisualTestContext, tab: u64, url: &str, loading: bool) {
    shell.update(cx, |shell, cx| {
        let page = crate::shell::Page {
            url: url.to_owned().into(),
            loading,
            ..shell.page(tab)
        };
        shell.set_page(tab, page, cx)
    });
}

#[gpui::test]
fn the_picture_follows_the_page_s_loads(cx: &mut TestAppContext) {
    let (shell, cx, host) = window(cx);
    report(&shell, cx, 10, "https://a.test/", false);
    picture_arrives(&shell, cx, 10);
    host.take();

    report(&shell, cx, 10, "https://b.test/", true);
    assert!(asked(&host).is_empty());
    report(&shell, cx, 10, "https://b.test/", false);
    assert_eq!(asked(&host), ["picture 10"]);
    answer(&shell, cx);
    assert!(asked(&host).is_empty());

    report(&shell, cx, 10, "https://b.test/#more", false);
    assert_eq!(asked(&host), ["picture 10"]);
    report(&shell, cx, 10, "https://b.test/#end", false);
    report(&shell, cx, 10, "https://b.test/#top", false);
    assert!(asked(&host).is_empty());
    answer(&shell, cx);
    assert_eq!(asked(&host), ["picture 10"]);
    answer(&shell, cx);
    assert!(asked(&host).is_empty());

    report(&shell, cx, 20, "https://c.test/", true);
    report(&shell, cx, 20, "https://c.test/", false);
    report(&shell, cx, 10, "https://b.test/#top", false);
    assert!(asked(&host).is_empty());
}

#[gpui::test]
fn a_live_page_s_load_takes_no_picture(cx: &mut TestAppContext) {
    let (shell, cx, host) = window(cx);
    report(&shell, cx, 10, "https://a.test/", true);
    report(&shell, cx, 10, "https://a.test/", false);
    assert!(asked(&host).is_empty());
    assert!(!pictured(&shell, cx));
}
