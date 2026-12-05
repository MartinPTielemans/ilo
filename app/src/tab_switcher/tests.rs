use std::cell::RefCell;

use gpui::{Modifiers, Point, TestAppContext, VisualTestContext};

use super::*;

#[derive(Default)]
struct Recorder(RefCell<Vec<String>>);

impl Host for Recorder {
    fn show(&self, window: u64, viewport: Size<Pixels>) {
        let (width, height) = (f32::from(viewport.width), f32::from(viewport.height));
        self.0
            .borrow_mut()
            .push(format!("show {width}x{height} over {window}"));
    }

    fn hide(&self) {
        self.0.borrow_mut().push("hide".into());
    }
}

fn item(tab: u64) -> Item {
    Item {
        tab,
        title: format!("Tab {tab}").into(),
        host: "example.com".into(),
        icon: Icon::Favicon(None),
        glyph: None,
        sleeping: false,
        speaker: None,
    }
}

const WIDE: f32 = 1000.;
const TALL: f32 = 700.;

struct Switcher {
    host: Rc<Recorder>,
    heard: Rc<RefCell<Vec<Heard>>>,
    window: WindowHandle<TabSwitcher>,
}

fn open_switcher(cx: &mut TestAppContext) -> Switcher {
    let host = Rc::new(Recorder::default());
    let window = cx
        .update(|cx| open(host.clone(), cx))
        .expect("no switcher window");
    Switcher {
        host,
        heard: Rc::default(),
        window,
    }
}

impl Switcher {
    fn show(&self, count: u64, selected: usize, cx: &mut TestAppContext) {
        let heard = self.heard.clone();
        let show = Show {
            window: 7,
            viewport: size(px(WIDE), px(TALL)),
            items: (1..=count).map(item).collect(),
            selected,
            heard: Rc::new(move |each, _| heard.borrow_mut().push(each)),
        };
        self.ask(Ask::Show(show), cx);
    }

    fn ask(&self, what: Ask, cx: &mut TestAppContext) {
        cx.update(|cx| ask(what, cx));
        cx.run_until_parked();
    }

    fn keys(&self, keys: &str, cx: &mut TestAppContext) {
        let mut visual = VisualTestContext::from_window(self.window.into(), cx);
        visual.simulate_keystrokes(keys);
        visual.run_until_parked();
    }

    fn press_at(
        &self,
        at: Point<Pixels>,
        button: MouseButton,
        modifiers: Modifiers,
        cx: &mut TestAppContext,
    ) {
        let mut visual = VisualTestContext::from_window(self.window.into(), cx);
        visual.simulate_resize(size(px(WIDE), px(TALL)));
        visual.simulate_mouse_down(at, button, modifiers);
        visual.run_until_parked();
    }

    fn press(&self, at: usize, button: MouseButton, modifiers: Modifiers, cx: &mut TestAppContext) {
        let left = (WIDE - strip_width(3, WIDE)) / 2. + PADDING;
        let x = left + at as f32 * (CARD_WIDTH + GAP) + CARD_WIDTH / 2.;
        self.press_at(point(px(x), px(TALL / 2.)), button, modifiers, cx);
    }

    fn heard(&self) -> Vec<Heard> {
        self.heard.take()
    }

    fn asked(&self) -> Vec<String> {
        self.host.0.take()
    }

    fn showing(&self, cx: &mut TestAppContext) -> Option<(Vec<u64>, u64)> {
        self.window
            .read_with(cx, |switcher, _| switcher.showing())
            .unwrap()
    }

    fn scrolled(&self, cx: &mut TestAppContext) -> f32 {
        self.window
            .read_with(cx, |switcher, _| -f32::from(switcher.scroll.offset().x))
            .unwrap()
    }
}

#[gpui::test]
fn it_covers_the_browser_window(cx: &mut TestAppContext) {
    let switcher = open_switcher(cx);
    switcher.show(3, 1, cx);
    assert_eq!(switcher.asked(), [format!("show {WIDE}x{TALL} over 7")]);
    assert_eq!(switcher.showing(cx), Some((vec![1, 2, 3], 2)));
    switcher.ask(Ask::Close, cx);
    assert_eq!(switcher.asked(), ["hide"]);
    assert_eq!(switcher.showing(cx), None);
    switcher.ask(Ask::Close, cx);
    assert!(switcher.asked().is_empty());
}

#[test]
fn the_strip_fits_its_cards_and_never_the_window() {
    assert_eq!(strip_width(1, WIDE), CARD_WIDTH + 2. * PADDING);
    assert_eq!(strip_width(2, WIDE), 2. * CARD_WIDTH + GAP + 2. * PADDING);
    assert_eq!(strip_width(0, WIDE), strip_width(1, WIDE));
    assert_eq!(strip_width(40, WIDE), WIDE - 2. * WINDOW_MARGIN);
}

#[gpui::test]
fn tab_and_the_arrows_go_on_or_back_and_escape_stays(cx: &mut TestAppContext) {
    let switcher = open_switcher(cx);
    switcher.show(3, 1, cx);
    switcher.keys("ctrl-tab tab right ctrl-right", cx);
    assert_eq!(switcher.heard(), [Heard::Step(true); 4]);
    switcher.keys("ctrl-shift-tab shift-tab left ctrl-left", cx);
    assert_eq!(switcher.heard(), [Heard::Step(false); 4]);
    switcher.keys("escape", cx);
    assert_eq!(switcher.heard(), [Heard::Stay]);
    assert_eq!(switcher.showing(cx), Some((vec![1, 2, 3], 2)));
}

#[gpui::test]
fn the_shell_moves_the_selection(cx: &mut TestAppContext) {
    let switcher = open_switcher(cx);
    switcher.show(3, 1, cx);
    switcher.asked();
    switcher.ask(Ask::Select(2), cx);
    assert_eq!(switcher.showing(cx), Some((vec![1, 2, 3], 3)));
    assert!(switcher.asked().is_empty());
}

#[gpui::test]
fn a_press_on_the_scrim_stays_and_one_between_cards_does_nothing(cx: &mut TestAppContext) {
    let switcher = open_switcher(cx);
    switcher.show(3, 0, cx);
    let corner = point(px(WINDOW_MARGIN / 2.), px(WINDOW_MARGIN / 2.));
    switcher.press_at(corner, MouseButton::Left, Modifiers::control(), cx);
    assert_eq!(switcher.heard(), [Heard::Stay]);
    let left = (WIDE - strip_width(3, WIDE)) / 2.;
    let between = point(px(left + PADDING + CARD_WIDTH + GAP / 2.), px(TALL / 2.));
    switcher.press_at(between, MouseButton::Left, Modifiers::control(), cx);
    assert!(switcher.heard().is_empty());
}

#[gpui::test]
fn a_click_outside_stays_and_leaving_the_app_lets_go(cx: &mut TestAppContext) {
    let switcher = open_switcher(cx);
    switcher.show(3, 1, cx);
    cx.update(|cx| dismissed(cx));
    cx.run_until_parked();
    assert_eq!(switcher.heard(), [Heard::LetGo]);
    assert_eq!(switcher.showing(cx), None);
    cx.update(|cx| dismissed(cx));
    assert!(switcher.heard().is_empty());
}

#[gpui::test]
fn a_press_on_a_card_with_ctrl_held_picks_it(cx: &mut TestAppContext) {
    let switcher = open_switcher(cx);
    switcher.show(3, 0, cx);
    switcher.press(2, MouseButton::Left, Modifiers::control(), cx);
    assert_eq!(switcher.heard(), [Heard::Chose(2)]);
    switcher.show(3, 0, cx);
    switcher.press(1, MouseButton::Right, Modifiers::none(), cx);
    assert_eq!(switcher.heard(), [Heard::Chose(1)]);
    switcher.show(3, 0, cx);
    switcher.press(1, MouseButton::Right, Modifiers::control(), cx);
    assert!(switcher.heard().is_empty());
}

#[gpui::test]
fn the_strip_scrolls_the_least_that_shows_the_selected_card_whole(cx: &mut TestAppContext) {
    let pitch = CARD_WIDTH + GAP;
    let view = 3. * pitch;
    assert_eq!(scrolled_to(2, 0., view), 0.);
    let past = scrolled_to(3, 0., view);
    assert_eq!(past, CARD_WIDTH);
    assert_eq!(scrolled_to(0, past, view), 0.);

    let count = 20;
    let view = strip_width(count, WIDE) - 2. * PADDING;
    let shown = ((view + GAP) / pitch).floor() as usize;
    let switcher = open_switcher(cx);
    switcher.show(count as u64, shown + 1, cx);
    let wanted = (shown + 1) as f32 * pitch + CARD_WIDTH - view;
    assert_eq!(switcher.scrolled(cx), wanted);
    switcher.ask(Ask::Select(1), cx);
    assert_eq!(switcher.scrolled(cx), wanted.min(pitch));
    switcher.ask(Ask::Select(0), cx);
    assert_eq!(switcher.scrolled(cx), 0.);
    switcher.show(count as u64, 2, cx);
    assert_eq!(switcher.scrolled(cx), 0.);
}
