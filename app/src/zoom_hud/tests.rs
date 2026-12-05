use std::cell::Cell;

use gpui::{Bounds, Pixels, TestAppContext};

use super::*;

struct Quiet;

impl toast::Host for Quiet {
    fn show(&self) {}
    fn hide(&self) {}
    fn take_clicks(&self, _: bool) {}
    fn plate(&self, _: Bounds<Pixels>) {}
}

fn open(cx: &mut TestAppContext) {
    cx.update(|cx| toast::open(Rc::new(Quiet), |_| Default::default(), cx))
        .expect("no toast window");
}

fn zoom(cx: &mut TestAppContext, tab: u64, percent: i32, reset: Rc<dyn Fn(&mut App)>) {
    cx.update(|cx| show(tab, percent, reset, cx));
    cx.run_until_parked();
}

fn showing(cx: &mut TestAppContext, percent: i32) -> bool {
    cx.update(|cx| toast::showing(&text(percent), cx))
}

#[gpui::test]
fn zoom_says_its_percent_and_reset_resets(cx: &mut TestAppContext) {
    open(cx);
    let reset = Rc::new(Cell::new(0));
    let resets = reset.clone();
    zoom(cx, 1, 110, Rc::new(move |_| resets.set(resets.get() + 1)));
    assert!(showing(cx, 110));
    assert!(cx.update(|cx| toast::press(RESET, cx)));
    cx.run_until_parked();
    assert_eq!(reset.get(), 1);
}

#[gpui::test]
fn at_a_hundred_percent_there_is_nothing_to_reset(cx: &mut TestAppContext) {
    open(cx);
    zoom(cx, 1, 100, Rc::new(|_| {}));
    assert!(showing(cx, 100));
    assert!(!cx.update(|cx| toast::press(RESET, cx)));
}

#[gpui::test]
fn another_tab_takes_it_at_once(cx: &mut TestAppContext) {
    open(cx);
    zoom(cx, 1, 90, Rc::new(|_| {}));
    cx.update(|cx| tab_shown(1, cx));
    assert!(showing(cx, 90));
    cx.update(|cx| tab_shown(2, cx));
    cx.run_until_parked();
    assert!(!showing(cx, 90));
}
