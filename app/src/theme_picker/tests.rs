use std::{cell::RefCell, rc::Rc};

use gpui::{Modifiers, PlatformInput, TestAppContext, VisualTestContext, point, px};

use super::*;
use crate::space_transparency::START;
use crate::theme::DEFAULT_INTENSITY;

#[derive(Default)]
struct Recorder {
    calls: RefCell<Vec<String>>,
    themes: RefCell<Vec<(Theme, bool)>>,
    glass: RefCell<Vec<(f32, bool)>>,
    cleared: RefCell<usize>,
}

impl Host for Recorder {
    fn show(&self, window: u64, left: f32, top: f32, corners: &[(f32, f32, f32)]) {
        let (x, y, _) = corners[0];
        self.calls.borrow_mut().push(format!(
            "show {left:.1} {top:.1} from {x:.1},{y:.1} over {window}"
        ));
    }

    fn hide(&self) {
        self.calls.borrow_mut().push("hide".into());
    }

    fn detent(&self) {
        self.calls.borrow_mut().push("detent".into());
    }
}

struct Panel {
    cx: VisualTestContext,
    window: WindowHandle<ThemePicker>,
    host: Rc<Recorder>,
}

fn also_for(host: &Rc<Recorder>) -> Also {
    let (glass, cleared) = (host.clone(), host.clone());
    Also {
        transparency: START,
        glassed: Rc::new(move |value, done, _| glass.glass.borrow_mut().push((value, done))),
        cleared: Rc::new(move |_| *cleared.cleared.borrow_mut() += 1),
    }
}

fn changed_for(host: &Rc<Recorder>) -> Changed {
    let recorded = host.clone();
    Rc::new(move |theme, done, _| recorded.themes.borrow_mut().push((theme, done)))
}

const NAME_ROW: At = At::Beside {
    edge: 240.,
    top: 120.,
};

impl Panel {
    fn new(theme: Option<Theme>, cx: &mut TestAppContext) -> Self {
        Self::opened(theme, false, cx)
    }

    fn opened(theme: Option<Theme>, left: bool, cx: &mut TestAppContext) -> Self {
        Self::opened_with(PANEL, theme, START, left, cx)
    }

    fn solid(theme: Option<Theme>, glass: f32, cx: &mut TestAppContext) -> Self {
        Self::opened_with(PANEL.with_glass(false), theme, glass, false, cx)
    }

    fn opened_with(
        form: Form,
        theme: Option<Theme>,
        glass: f32,
        left: bool,
        cx: &mut TestAppContext,
    ) -> Self {
        let host = Rc::new(Recorder::default());
        let window = cx
            .update(|cx| open_form(host.clone(), form, cx))
            .expect("no window for the panel");
        let (changed, mut also_) = (changed_for(&host), also_for(&host));
        also_.transparency = glass;
        cx.update(|cx| {
            show(2, 7, theme, NAME_ROW, left, 900., changed, cx);
            also(also_, cx);
        });
        let cx = VisualTestContext::from_window(window.into(), cx);
        cx.run_until_parked();
        Panel { cx, window, host }
    }

    fn at(x: f32, y: f32) -> Point<Pixels> {
        point(px(x), px(y))
    }

    fn on_pad(across: f32, down: f32) -> (f32, f32) {
        layout::on_panel(across, down)
    }

    fn click(&mut self, (x, y): (f32, f32)) {
        self.cx.simulate_click(Self::at(x, y), Modifiers::none());
        self.cx.run_until_parked();
    }

    fn drag(&mut self, from: (f32, f32), to: (f32, f32)) {
        let left = MouseButton::Left;
        self.cx
            .simulate_mouse_down(Self::at(from.0, from.1), left, Modifiers::none());
        self.cx.run_until_parked();
        self.cx
            .simulate_mouse_move(Self::at(to.0, to.1), left, Modifiers::none());
        self.cx.run_until_parked();
        self.cx
            .simulate_mouse_up(Self::at(to.0, to.1), left, Modifiers::none());
        self.cx.run_until_parked();
    }

    fn flick(&mut self, from: (f32, f32), to: (f32, f32)) {
        let (from, to) = (Self::at(from.0, from.1), Self::at(to.0, to.1));
        self.cx.update(|window, cx| {
            let down = MouseDownEvent {
                position: from,
                modifiers: Modifiers::none(),
                button: MouseButton::Left,
                click_count: 1,
                first_mouse: false,
            };
            window.dispatch_event(PlatformInput::MouseDown(down), cx);
            let moved = MouseMoveEvent {
                position: to,
                pressed_button: Some(MouseButton::Left),
                modifiers: Modifiers::none(),
            };
            window.dispatch_event(PlatformInput::MouseMove(moved), cx);
        });
        self.cx.run_until_parked();
        self.cx
            .simulate_mouse_up(to, MouseButton::Left, Modifiers::none());
        self.cx.run_until_parked();
    }

    fn theme(&mut self) -> Option<Theme> {
        let editing = self
            .window
            .read_with(&self.cx.cx, |picker, _| picker.editing())
            .unwrap();
        editing.and_then(|(_, theme)| theme)
    }

    fn glass(&mut self) -> f32 {
        let glass = self
            .window
            .read_with(&self.cx.cx, |picker, _| picker.glass())
            .unwrap();
        glass.expect("the panel isn't open")
    }

    fn chosen(&mut self) -> usize {
        let chosen = self.window.read_with(&self.cx.cx, |picker, _| {
            picker.editing.as_ref().map(|editing| editing.chosen)
        });
        chosen.unwrap().unwrap()
    }

    fn typing(&mut self) -> bool {
        let typing = self.window.read_with(&self.cx.cx, |picker, _| {
            (picker.editing.as_ref()).is_some_and(|editing| editing.typing.is_some())
        });
        typing.unwrap()
    }

    fn open(&mut self) -> bool {
        self.cx.cx.update(|cx| is_open(cx))
    }

    fn handed_on(&mut self) -> Vec<bool> {
        let themes = self.host.themes.borrow_mut().drain(..).collect::<Vec<_>>();
        themes.into_iter().map(|(_, done)| done).collect()
    }

    fn glassed(&mut self) -> Vec<(f32, bool)> {
        self.host.glass.borrow_mut().drain(..).collect()
    }

    fn calls(&mut self) -> Vec<String> {
        self.host.calls.borrow().clone()
    }

    fn keys(&mut self, keys: &str) {
        self.cx.simulate_keystrokes(keys);
        self.cx.run_until_parked();
    }

    fn keyed(&mut self) -> Option<Target> {
        let picker = self.window.read_with(&self.cx.cx, |picker, _| {
            picker.editing.as_ref().and_then(|editing| editing.keyed)
        });
        picker.unwrap()
    }

    fn thumb(bar: Bar, value: f32) -> (f32, f32) {
        (layout::thumb_x(value), layout::track_y(bar))
    }
}

fn close(a: (f32, f32), b: (f32, f32)) -> bool {
    (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01
}

#[gpui::test]
fn it_hangs_beside_the_name_8_right_of_the_sidebar_with_its_top_at_the_row_s(
    cx: &mut TestAppContext,
) {
    let mut panel = Panel::new(None, cx);
    let calls = panel.calls();
    assert_eq!(
        calls[0], "show 248.0 120.0 from 0.0,0.0 over 2",
        "{calls:?}"
    );
}

#[test]
fn it_keeps_inside_the_window_and_opens_left_from_a_sidebar_on_the_right() {
    let low = At::Beside {
        edge: 240.,
        top: 700.,
    };
    let (_, top, arrow) = placed(low, false, 800.);
    assert_eq!((top, arrow), (800. - MARGIN - height(), None));
    let (left, top, _) = placed(NAME_ROW, true, 900.);
    assert_eq!((left, top), (240. - BESIDE - WIDTH, 120.));
    assert_eq!(corners(true)[0], (WIDTH, 0., RADIUS));
    let (left, top, _) = placed(At::Row(point(262., 300.)), false, 900.);
    assert_eq!((left, top), (262. + BESIDE, 300. - PADDING - HEAD / 2.));
}

#[test]
fn the_boost_editor_keeps_the_form_today_s_picker_had() {
    let card = 400.;
    let (left, top, arrow_y) = placed_of(At::Row(point(250., 400.)), false, 1000., card);
    assert!((left - (250. + FORM_GAP - TIP_SHORT)).abs() < 0.01);
    assert_eq!((top, arrow_y), (400. - card / 2., Some(card / 2.)));
    let corners = corners_of(arrow_y, false, card);
    assert_eq!(corners[0], (0., card / 2., ARROW_TIP_RADIUS));
    assert!(corners.iter().all(|&(x, ..)| x <= FORM_WIDTH));
    assert_eq!(card_x(false), ARROW);
}

#[test]
fn every_part_lies_inside_the_panel_in_the_drawn_order() {
    let full = PANEL.height();
    let inside = |x: f32, y: f32| (0. ..=WIDTH).contains(&x) && (0. ..=full).contains(&y);
    for index in 0..layout::palette_count() {
        let (x, y) = layout::disc(index);
        assert!(inside(x - SLOT / 2., y - SLOT / 2.) && inside(x + SLOT / 2., y + SLOT / 2.));
    }
    let (pad_left, pad_top) = layout::pad();
    assert_eq!(
        pad_left + PAD_WIDTH + PADDING,
        WIDTH,
        "the pad fills the inside"
    );
    assert!(layout::disc(0).1 + SLOT / 2. + GAP <= pad_top);
    let mut below = pad_top + PAD_HEIGHT;
    for bar in BARS {
        assert!(layout::bar_top(bar) >= below);
        below = layout::track_y(bar) + THUMB / 2.;
    }
    assert!(layout::note_top() >= below);
    assert_eq!(layout::note_top() + LABEL + PADDING, full);
    let (left, length) = layout::track();
    assert_eq!(left + length, WIDTH - PADDING - LABEL_INSET);
    assert_eq!(layout::thumb_x(0.) - THUMB / 2., left);
    assert_eq!(layout::thumb_x(1.) + THUMB / 2., left + length);
}

#[test]
fn the_pad_and_the_field_are_one_place() {
    for down in [0., 0.25, 0.5, 0.75, 1.] {
        for across in [0., 0.2, 0.5, 0.9] {
            let (x, y) = layout::field_point(across, down);
            let (a, d) = layout::pad_point(x, y);
            assert!(
                close((a, d), (across, down)),
                "{across},{down} came back {a},{d}"
            );
        }
    }
    let lightness = |down: f32| {
        let (x, y) = layout::field_point(0., down);
        x.hypot(y)
    };
    assert!(lightness(0.) > lightness(1.));
}

#[test]
fn each_palette_is_known_by_its_colours_until_one_is_changed_by_hand() {
    assert_eq!(layout::palette_of(None), Some(0));
    for index in 1..layout::palette_count() {
        let made = layout::palette_theme(index, None).unwrap();
        assert_eq!(
            layout::palette_of(Some(&made)),
            Some(index),
            "palette {index}"
        );
        assert_eq!(made.count, layout::palette_colors(index).len());
        let moved = made.moved(0, made.x * 0.5, made.y * 0.5);
        assert_eq!(
            layout::palette_of(Some(&moved)),
            None,
            "palette {index} by hand"
        );
    }
}

#[test]
fn each_chosen_palette_shows_its_name_and_a_look_by_hand_none() {
    let names = [
        "None", "Dusk", "Lagoon", "Ember", "Meadow", "Sorbet", "Slate", "Midnight",
    ];
    assert_eq!(layout::palette_count(), names.len());
    assert_eq!(layout::chosen_name(None), Some("None"));
    for (index, name) in names.into_iter().enumerate().skip(1) {
        let made = layout::palette_theme(index, None).unwrap();
        assert_eq!(
            layout::chosen_name(Some(&made)),
            Some(name),
            "palette {index}"
        );
        let moved = made.moved(0, made.x * 0.5, made.y * 0.5);
        assert_eq!(
            layout::chosen_name(Some(&moved)),
            None,
            "palette {index} by hand"
        );
    }
}

#[gpui::test]
fn a_press_on_the_empty_pad_places_the_first_colour_there(cx: &mut TestAppContext) {
    let mut panel = Panel::new(None, cx);
    let at = Panel::on_pad(0.3, 0.4);
    panel.click(at);
    let theme = panel.theme().expect("no colour placed");
    assert!(
        close(layout::handle(&theme, 0), at),
        "at {:?}",
        layout::handle(&theme, 0)
    );
    assert_eq!(theme.count, 1);
    assert_eq!(theme.intensity, DEFAULT_INTENSITY);
    assert_eq!(panel.handed_on(), vec![false, true]);
}

#[gpui::test]
fn a_click_up_before_the_next_frame_still_keeps_the_colour(cx: &mut TestAppContext) {
    let mut panel = Panel::new(None, cx);
    let (x, y) = Panel::on_pad(0.3, 0.4);
    let at = Panel::at(x, y);
    panel.cx.update(|window, cx| {
        let down = MouseDownEvent {
            position: at,
            modifiers: Modifiers::none(),
            button: MouseButton::Left,
            click_count: 1,
            first_mouse: false,
        };
        window.dispatch_event(PlatformInput::MouseDown(down), cx);
        let up = MouseUpEvent {
            position: at,
            modifiers: Modifiers::none(),
            button: MouseButton::Left,
            click_count: 1,
        };
        window.dispatch_event(PlatformInput::MouseUp(up), cx);
    });
    panel.cx.run_until_parked();
    assert_eq!(panel.handed_on(), vec![false, true]);
    let away = Panel::on_pad(0.8, 0.9);
    panel
        .cx
        .simulate_mouse_move(Panel::at(away.0, away.1), None, Modifiers::none());
    panel.cx.run_until_parked();
    let theme = panel.theme().unwrap();
    assert!(
        close(layout::handle(&theme, 0), (x, y)),
        "it followed the pointer"
    );
}

#[gpui::test]
fn a_click_before_the_first_frame_still_places_the_colour(cx: &mut TestAppContext) {
    let host = Rc::new(Recorder::default());
    let window = cx
        .update(|cx| open(host.clone(), cx))
        .expect("no window for the panel");
    let changed = changed_for(&host);
    let (x, y) = Panel::on_pad(0.3, 0.4);
    let at = Panel::at(x, y);
    cx.update(|cx| {
        show(2, 7, None, NAME_ROW, false, 900., changed, cx);
        cx.update_window(window.into(), |_, window, cx| {
            let down = MouseDownEvent {
                position: at,
                modifiers: Modifiers::none(),
                button: MouseButton::Left,
                click_count: 1,
                first_mouse: false,
            };
            window.dispatch_event(PlatformInput::MouseDown(down), cx);
            let up = MouseUpEvent {
                position: at,
                modifiers: Modifiers::none(),
                button: MouseButton::Left,
                click_count: 1,
            };
            window.dispatch_event(PlatformInput::MouseUp(up), cx);
        })
        .unwrap();
    });
    let mut panel = Panel {
        cx: VisualTestContext::from_window(window.into(), cx),
        window,
        host,
    };
    panel.cx.run_until_parked();
    assert_eq!(panel.handed_on(), vec![false, true]);
    let theme = panel.theme().expect("no colour placed");
    assert!(close(layout::handle(&theme, 0), (x, y)));
}

#[gpui::test]
fn dragging_the_main_handle_moves_every_colour_and_keeps_them_on_letting_go(
    cx: &mut TestAppContext,
) {
    let start = Theme::at(0.5, 0.).with_count(3);
    let mut panel = Panel::new(Some(start), cx);
    let (hx, hy) = layout::handle(&start, 0);
    let to = Panel::on_pad(0.6, 0.7);
    panel.drag((hx + 4., hy + 3.), (to.0 + 4., to.1 + 3.));
    let theme = panel.theme().unwrap();
    assert!(
        close(layout::handle(&theme, 0), to),
        "at {:?}",
        layout::handle(&theme, 0)
    );
    assert_eq!(theme.count, 3);
    assert_ne!(theme.handle(1), start.handle(1));
    assert_eq!(panel.handed_on(), vec![false, true]);
    assert_eq!(panel.chosen(), 0);
}

#[gpui::test]
fn dragging_another_handle_places_its_colour_alone_and_chooses_it(cx: &mut TestAppContext) {
    let start = Theme::at(0.5, 0.).with_count(3);
    let mut panel = Panel::new(Some(start), cx);
    let to = Panel::on_pad(0.1, 0.2);
    panel.drag(layout::handle(&start, 2), to);
    let theme = panel.theme().unwrap();
    assert!(
        close(layout::handle(&theme, 2), to),
        "the third at {:?}",
        layout::handle(&theme, 2)
    );
    assert!(close((theme.x, theme.y), (0.5, 0.)), "the main one moved");
    assert!(close(theme.handle(1), start.handle(1)), "the second moved");
    assert_eq!(panel.handed_on(), vec![false, true]);
    assert_eq!(panel.chosen(), 2);
}

#[gpui::test]
fn a_drag_that_moves_before_the_hold_is_drawn_still_moves(cx: &mut TestAppContext) {
    let start = Theme::at(0.5, 0.).with_count(2);
    let mut panel = Panel::new(Some(start), cx);
    let to = Panel::on_pad(0.6, 0.7);
    panel.flick(layout::handle(&start, 0), to);
    let theme = panel.theme().unwrap();
    assert!(
        close(layout::handle(&theme, 0), to),
        "the main handle at {:?}",
        layout::handle(&theme, 0)
    );
    assert_eq!(
        panel.handed_on().last(),
        Some(&true),
        "the move wasn't kept"
    );
    panel.flick(
        Panel::thumb(Bar::Intensity, DEFAULT_INTENSITY),
        Panel::thumb(Bar::Intensity, 0.25),
    );
    let intensity = panel.theme().unwrap().intensity;
    assert!((intensity - 0.25).abs() < 0.001, "intensity {intensity}");
    panel.flick(
        Panel::thumb(Bar::Transparency, START),
        Panel::thumb(Bar::Transparency, 0.25),
    );
    assert!(
        (panel.glass() - 0.25).abs() < 0.001,
        "transparency {}",
        panel.glass()
    );
    assert_eq!(panel.glassed().last().map(|&(_, done)| done), Some(true));
}

#[gpui::test]
fn a_held_handle_is_drawn_held_before_it_drags(cx: &mut TestAppContext) {
    let start = Theme::at(0.5, 0.).with_count(3);
    let mut panel = Panel::new(Some(start), cx);
    let drawn = |panel: &mut Panel| {
        let editing = panel.window.read_with(&panel.cx.cx, |picker, _| {
            (picker.editing.as_ref()).and_then(|editing| editing.drawn_handles)
        });
        editing.unwrap()
    };
    assert_eq!(drawn(&mut panel), Some((3, None)));
    let (x, y) = layout::handle(&start, 2);
    let left = MouseButton::Left;
    panel
        .cx
        .simulate_mouse_down(Panel::at(x, y), left, Modifiers::none());
    panel.cx.run_until_parked();
    assert_eq!(drawn(&mut panel), Some((3, Some(Drag::Handle(2, 0., 0.)))));
    panel
        .cx
        .simulate_mouse_up(Panel::at(x, y), left, Modifiers::none());
    panel.cx.run_until_parked();
    assert_eq!(drawn(&mut panel), Some((3, None)));
    let (x, y) = Panel::thumb(Bar::Transparency, START);
    panel
        .cx
        .simulate_mouse_down(Panel::at(x, y), left, Modifiers::none());
    panel.cx.run_until_parked();
    assert_eq!(
        drawn(&mut panel),
        Some((3, Some(Drag::Bar(Bar::Transparency))))
    );
}

#[gpui::test]
fn the_plus_adds_colours_up_to_three_and_chooses_the_new_one(cx: &mut TestAppContext) {
    let mut panel = Panel::new(Some(Theme::at(0.5, 0.)), cx);
    for count in 1..MAX_COLORS {
        panel.click(layout::chip_item(count, count));
        assert_eq!(panel.theme().unwrap().count, count + 1);
        assert_eq!(panel.chosen(), count);
    }
    assert_eq!(panel.handed_on(), vec![true, true]);
    let theme = panel.theme();
    let y = layout::chip_item(3, 0).1;
    assert!((0..300).all(|x| target(x as f32, y, theme.as_ref()) != Some(Target::Add)));
    panel.click(layout::chip_item(3, 1));
    assert_eq!(panel.chosen(), 1);
    assert_eq!(panel.handed_on(), Vec::<bool>::new());
}

#[gpui::test]
fn a_palette_sets_its_colours_at_once_and_the_first_takes_them_away(cx: &mut TestAppContext) {
    let start = Theme {
        intensity: 0.7,
        ..Theme::at(0.5, 0.)
    };
    let mut panel = Panel::new(Some(start), cx);
    panel.click(layout::disc(1));
    let theme = panel.theme().unwrap();
    assert_eq!(layout::palette_of(Some(&theme)), Some(1));
    assert_eq!(theme.count, 2);
    assert_eq!(theme.intensity, 0.7);
    assert_eq!(panel.handed_on(), vec![true]);
    panel.click(layout::disc(0));
    assert_eq!(panel.theme(), None);
    assert_eq!(*panel.host.cleared.borrow(), 1);
    panel.click(layout::disc(6));
    assert_eq!(layout::palette_of(panel.theme().as_ref()), Some(6));
}

#[gpui::test]
fn the_field_takes_six_hex_digits_and_refuses_anything_else(cx: &mut TestAppContext) {
    let mut panel = Panel::new(Some(Theme::at(0.5, 0.).with_count(2)), cx);
    let (left, top) = layout::value_field();
    let field = (left + FIELD_WIDTH / 2., top + CHIP_HEIGHT / 2.);
    panel.click(field);
    assert!(panel.typing());
    panel.cx.simulate_input("e5605f");
    panel.keys("enter");
    assert!(!panel.typing());
    let theme = panel.theme().unwrap();
    assert_eq!(theme.main_color(), 0xe5605f);
    assert_eq!(panel.handed_on(), vec![true]);
    panel.click(layout::chip_item(2, 1));
    panel.click(field);
    panel.cx.simulate_input("#5FA9E8");
    panel.keys("enter");
    let second = panel.theme().unwrap().colors()[1];
    let near = |a: u32, b: u32| {
        [16, 8, 0]
            .iter()
            .all(|shift| ((a >> shift) & 0xff).abs_diff((b >> shift) & 0xff) <= 24)
    };
    assert!(near(second, 0x5fa9e8), "the second is {second:06x}");
    panel.handed_on();
    let before = panel.theme();
    panel.click(field);
    panel.cx.simulate_input("blue");
    panel.keys("enter");
    assert_eq!(panel.theme(), before);
    assert_eq!(panel.handed_on(), Vec::<bool>::new());
    panel.click(field);
    panel.cx.simulate_input("000000");
    panel.keys("escape");
    assert!(!panel.typing() && panel.open());
    assert_eq!(panel.theme(), before);
}

#[gpui::test]
fn intensity_sets_the_theme_s_and_waits_for_a_colour(cx: &mut TestAppContext) {
    let mut panel = Panel::new(None, cx);
    let (x, y) = Panel::thumb(Bar::Intensity, 0.5);
    panel.drag((x, y), (x + 60., y));
    assert_eq!(panel.theme(), None);
    assert_eq!(panel.handed_on(), Vec::<bool>::new());

    let mut panel = Panel::new(Some(Theme::at(0.5, 0.)), cx);
    panel.click(Panel::thumb(Bar::Intensity, 0.25));
    let intensity = panel.theme().unwrap().intensity;
    assert!((intensity - 0.25).abs() < 0.01, "at {intensity}");
    assert_eq!(panel.handed_on(), vec![false, true]);
}

#[gpui::test]
fn grain_sets_the_theme_s_kept_grain_reads_off_at_none_and_waits_for_a_colour(
    cx: &mut TestAppContext,
) {
    let mut panel = Panel::new(None, cx);
    let (x, y) = Panel::thumb(Bar::Grain, 0.);
    panel.drag((x, y), (x + 60., y));
    assert_eq!(panel.theme(), None);
    assert_eq!(panel.handed_on(), Vec::<bool>::new());

    panel.click(Panel::on_pad(0.3, 0.4));
    assert_eq!(panel.theme().unwrap().grain, 0.);
    assert_eq!(reading(Bar::Grain, 0.), "Off");
    assert_eq!(reading(Bar::Grain, 0.35), "35%");

    let mut panel = Panel::new(
        Some(Theme {
            grain: 0.6,
            ..Theme::at(0.5, 0.)
        }),
        cx,
    );
    panel.click(Panel::thumb(Bar::Grain, 0.25));
    let grain = panel.theme().unwrap().grain;
    assert!((grain - 0.25).abs() < 0.01, "at {grain}");
    assert_eq!(panel.handed_on(), vec![false, true]);
    panel.click(layout::disc(2));
    assert!((panel.theme().unwrap().grain - grain).abs() < 1e-6);
}

#[gpui::test]
fn transparency_moves_the_space_s_glass_and_keeps_it_on_letting_go(cx: &mut TestAppContext) {
    let mut panel = Panel::new(None, cx);
    assert_eq!(panel.glass(), START);
    panel.drag(
        Panel::thumb(Bar::Transparency, START),
        Panel::thumb(Bar::Transparency, 0.),
    );
    assert_eq!(panel.glass(), 0.);
    let glassed = panel.glassed();
    assert_eq!(glassed.last(), Some(&(0., true)));
    assert!(glassed[..glassed.len() - 1].iter().all(|&(_, done)| !done));
    panel.drag(
        Panel::thumb(Bar::Transparency, 0.),
        Panel::thumb(Bar::Transparency, 1.),
    );
    assert_eq!(panel.glass(), 1.);
    assert_eq!(panel.handed_on(), Vec::<bool>::new());
}

#[gpui::test]
fn reset_gives_back_the_look_a_space_comes_with(cx: &mut TestAppContext) {
    let mut panel = Panel::new(Some(Theme::at(0.5, 0.)), cx);
    panel.drag(
        Panel::thumb(Bar::Transparency, START),
        Panel::thumb(Bar::Transparency, 0.9),
    );
    panel.glassed();
    let top = layout::note_top();
    panel.click((WIDTH - PADDING - RESET_WIDTH / 2., top + LABEL / 2.));
    assert_eq!(panel.theme(), None);
    assert_eq!(*panel.host.cleared.borrow(), 1);
    assert_eq!(panel.glassed(), vec![(START, true)]);
}

#[gpui::test]
fn a_drag_bumps_once_as_it_reaches_a_bar_s_end(cx: &mut TestAppContext) {
    let mut panel = Panel::new(Some(Theme::at(0.5, 0.)), cx);
    let detents = |panel: &Panel| {
        let calls = panel.host.calls.borrow();
        calls.iter().filter(|call| *call == "detent").count()
    };
    let (button, none) = (MouseButton::Left, Modifiers::none());
    let path = |panel: &mut Panel, points: &[(f32, f32)]| {
        let (x, y) = points[0];
        panel.cx.simulate_mouse_down(Panel::at(x, y), button, none);
        for &(x, y) in &points[1..] {
            panel.cx.simulate_mouse_move(Panel::at(x, y), button, none);
            panel.cx.run_until_parked();
        }
        let (x, y) = points[points.len() - 1];
        panel.cx.simulate_mouse_up(Panel::at(x, y), button, none);
        panel.cx.run_until_parked();
    };
    let (x, y) = Panel::thumb(Bar::Transparency, START);
    path(
        &mut panel,
        &[(x, y), (x - 30., y), (x - 400., y), (x - 420., y)],
    );
    assert_eq!(detents(&panel), 1);
    let (x, y) = Panel::thumb(Bar::Transparency, 0.);
    path(&mut panel, &[(x, y), (x + 50., y), (x + 400., y)]);
    assert_eq!(detents(&panel), 2);
}

#[gpui::test]
fn opened_to_the_left_a_press_lands_on_the_pad(cx: &mut TestAppContext) {
    let mut panel = Panel::opened(None, true, cx);
    let calls = panel.calls();
    let left = 240. - BESIDE - WIDTH;
    assert_eq!(
        calls[0],
        format!("show {left:.1} 120.0 from {WIDTH:.1},0.0 over 2"),
        "{calls:?}"
    );
    let at = Panel::on_pad(0.2, 0.45);
    panel.click(at);
    let theme = panel.theme().expect("no colour placed");
    assert!(
        close(layout::handle(&theme, 0), at),
        "at {:?}",
        layout::handle(&theme, 0)
    );
    panel.click(layout::disc(3));
    assert_eq!(layout::palette_of(panel.theme().as_ref()), Some(3));
}

#[test]
fn presses_land_on_what_is_drawn_there() {
    let theme = Theme::at(0.5, 0.).with_count(2);
    let theme = Some(&theme);
    for index in 0..layout::palette_count() {
        let (x, y) = layout::disc(index);
        assert_eq!(target(x, y, theme), Some(Target::Palette(index)));
    }
    let (x, y) = layout::chip_item(2, 1);
    assert_eq!(target(x, y, theme), Some(Target::Point(1)));
    let (x, y) = layout::chip_item(2, 2);
    assert_eq!(target(x, y, theme), Some(Target::Add));
    let (left, top) = layout::value_field();
    assert_eq!(target(left + 10., top + 10., theme), Some(Target::Value));
    let (x, y) = layout::handle(theme.unwrap(), 1);
    assert_eq!(target(x, y, theme), Some(Target::Handle(1)));
    let (x, y) = Panel::on_pad(0.5, 0.05);
    assert_eq!(target(x, y, theme), Some(Target::Pad));
    for bar in BARS {
        let (x, y) = Panel::thumb(bar, 0.5);
        assert_eq!(target(x, y, theme), Some(Target::Bar(bar)));
    }
    let note = layout::note_top();
    assert_eq!(
        target(WIDTH - PADDING - 4., note + 7., theme),
        Some(Target::Reset)
    );
    assert_eq!(
        target(PADDING + 4., note + 7., theme),
        None,
        "the note is only words"
    );
    let (x, y) = layout::chip_item(1, 0);
    assert_eq!(target(x, y, None), Some(Target::Pad));
    assert_eq!(target(left + 10., top + 10., None), Some(Target::Pad));
}

#[gpui::test]
fn the_keyboard_goes_round_every_part_and_moves_the_bars(cx: &mut TestAppContext) {
    let theme = layout::palette_theme(1, None);
    let mut panel = Panel::new(theme, cx);
    assert_eq!(panel.keyed(), None);
    panel.keys("tab");
    assert_eq!(
        panel.keyed(),
        Some(Target::Appearance(Appearance::Automatic))
    );
    panel.keys("right right space");
    assert_eq!(panel.theme().unwrap().appearance, Appearance::Dark);
    panel.keys("tab");
    assert_eq!(panel.keyed(), Some(Target::Palette(1)));
    panel.keys("right space");
    assert_eq!(layout::palette_of(panel.theme().as_ref()), Some(2));
    panel.keys("tab");
    assert_eq!(panel.keyed(), Some(Target::Point(0)));
    panel.keys("right right");
    assert_eq!(panel.keyed(), Some(Target::Add));
    panel.keys("tab");
    assert_eq!(panel.keyed(), Some(Target::Value));
    panel.keys("tab");
    assert_eq!(panel.keyed(), Some(Target::Bar(Bar::Intensity)));
    panel.keys("tab");
    assert_eq!(panel.keyed(), Some(Target::Bar(Bar::Transparency)));
    panel.glassed();
    panel.keys("right");
    assert!((panel.glass() - (START + 0.01)).abs() < 1e-4);
    panel.keys("shift-left");
    assert!((panel.glass() - (START - 0.09)).abs() < 1e-4);
    assert_eq!(panel.glassed().iter().filter(|(_, done)| *done).count(), 2);
    panel.keys("tab");
    assert_eq!(panel.keyed(), Some(Target::Bar(Bar::Grain)));
    panel.keys("right");
    assert!((panel.theme().unwrap().grain - 0.01).abs() < 1e-4);
    panel.keys("tab");
    assert_eq!(panel.keyed(), Some(Target::Reset));
    panel.keys("tab");
    assert_eq!(panel.keyed(), Some(Target::Appearance(Appearance::Dark)));
    panel.keys("shift-tab");
    assert_eq!(panel.keyed(), Some(Target::Reset));
}

#[gpui::test]
fn without_a_colour_the_keyboard_has_the_appearance_palettes_transparency_and_reset(
    cx: &mut TestAppContext,
) {
    let mut panel = Panel::new(None, cx);
    panel.keys("tab tab");
    assert_eq!(panel.keyed(), Some(Target::Palette(0)));
    panel.keys("tab");
    assert_eq!(panel.keyed(), Some(Target::Bar(Bar::Transparency)));
    panel.keys("tab");
    assert_eq!(panel.keyed(), Some(Target::Reset));
}

#[gpui::test]
fn auto_light_and_dark_set_the_space_s_appearance_and_wait_for_a_first_colour(
    cx: &mut TestAppContext,
) {
    let segment = |index: usize| {
        let (left, top) = layout::segment(index);
        (left + SEGMENT_WIDTH / 2., top + SEGMENT_HEIGHT / 2.)
    };
    let mut panel = Panel::new(Some(Theme::at(0.5, 0.)), cx);
    panel.click(segment(2));
    assert_eq!(panel.theme().unwrap().appearance, Appearance::Dark);
    assert_eq!(panel.handed_on(), vec![true]);
    panel.click(layout::disc(3));
    assert_eq!(panel.theme().unwrap().appearance, Appearance::Dark);

    let mut panel = Panel::new(None, cx);
    panel.click(segment(1));
    assert_eq!(panel.handed_on(), Vec::<bool>::new());
    panel.click(Panel::on_pad(0.3, 0.4));
    assert_eq!(panel.theme().unwrap().appearance, Appearance::Light);
    let mut panel = Panel::new(None, cx);
    panel.click(segment(2));
    panel.click(layout::disc(1));
    assert_eq!(panel.theme().unwrap().appearance, Appearance::Dark);
}

#[gpui::test]
fn escape_closes_it_and_a_click_outside_leaves_it_closed(cx: &mut TestAppContext) {
    let mut panel = Panel::new(Some(Theme::at(0.5, 0.)), cx);
    assert!(panel.open());
    panel.keys("escape");
    assert!(!panel.open());
    assert_eq!(panel.calls().last().map(String::as_str), Some("hide"));
    panel.cx.cx.update(dismissed);
    assert!(!panel.open());
}

#[gpui::test]
fn closing_mid_drag_keeps_what_was_dragged(cx: &mut TestAppContext) {
    let mut panel = Panel::new(None, cx);
    let (x, y) = Panel::thumb(Bar::Transparency, START);
    let left = MouseButton::Left;
    panel
        .cx
        .simulate_mouse_down(Panel::at(x, y), left, Modifiers::none());
    panel.cx.run_until_parked();
    panel
        .cx
        .simulate_mouse_move(Panel::at(x + 40., y), left, Modifiers::none());
    panel.cx.run_until_parked();
    panel.keys("escape");
    assert_eq!(panel.glassed().last().map(|&(_, done)| done), Some(true));
}

fn named(
    panel: &mut Panel,
    role: Role,
    label: &str,
) -> (gpui::accesskit::NodeId, gpui::accesskit::Node) {
    let tree = panel.cx.a11y_tree().expect("no accessibility tree");
    let found = tree
        .nodes
        .iter()
        .find(|(_, node)| node.role() == role && node.label() == Some(label));
    found
        .cloned()
        .unwrap_or_else(|| panic!("no {role:?} named {label}"))
}

#[gpui::test]
fn voiceover_reads_the_panel_and_moves_its_bars(cx: &mut TestAppContext) {
    let theme = Theme {
        intensity: 0.4,
        ..layout::palette_theme(1, None).unwrap()
    };
    let mut panel = Panel::new(Some(theme), cx);
    panel.cx.simulate_a11y_activation();
    panel.cx.run_until_parked();
    named(&mut panel, Role::Dialog, "Space Theme");
    named(&mut panel, Role::Group, "Colors, 2");
    let (_, automatic) = named(&mut panel, Role::RadioButton, "Automatic");
    assert_eq!(automatic.toggled(), Some(Toggled::True));
    let (dark, _) = named(&mut panel, Role::RadioButton, "Dark");
    panel.cx.simulate_a11y_action(dark, Action::Click);
    panel.cx.run_until_parked();
    assert_eq!(panel.theme().unwrap().appearance, Appearance::Dark);
    let (_, dusk) = named(&mut panel, Role::RadioButton, "Dusk");
    assert_eq!(dusk.toggled(), Some(Toggled::True));
    let (none, _) = named(&mut panel, Role::RadioButton, "None");
    let (_, intensity) = named(&mut panel, Role::Slider, "Intensity");
    assert_eq!(intensity.numeric_value(), Some(40.));
    let (_, glass) = named(&mut panel, Role::Slider, "Transparency");
    assert_eq!(glass.numeric_value(), Some(40.));
    let (add, _) = named(&mut panel, Role::Button, "Add Color");
    panel.cx.simulate_a11y_action(add, Action::Click);
    panel.cx.run_until_parked();
    named(&mut panel, Role::Group, "Colors, 3");

    panel.glassed();
    let (glass, _) = named(&mut panel, Role::Slider, "Transparency");
    panel.cx.simulate_a11y_action(glass, Action::Increment);
    panel.cx.run_until_parked();
    assert!((panel.glass() - 0.41).abs() < 1e-4);
    assert_eq!(panel.glassed().last().map(|&(_, done)| done), Some(true));

    panel.cx.simulate_a11y_action(none, Action::Click);
    panel.cx.run_until_parked();
    assert_eq!(panel.theme(), None);
    let (_, intensity) = named(&mut panel, Role::Slider, "Intensity");
    assert!(intensity.is_disabled(), "Intensity without a colour");
}

#[gpui::test]
fn voiceover_reads_the_appearances_and_the_palettes_each_a_named_group(cx: &mut TestAppContext) {
    let mut panel = Panel::new(layout::palette_theme(1, None), cx);
    panel.cx.simulate_a11y_activation();
    panel.cx.run_until_parked();
    for (group, radios) in [
        ("Appearance", ["Automatic", "Light", "Dark"].as_slice()),
        ("Palettes", ["None", "Dusk"].as_slice()),
    ] {
        let (_, node) = named(&mut panel, Role::RadioGroup, group);
        for radio in radios {
            let (id, _) = named(&mut panel, Role::RadioButton, radio);
            assert!(node.children().contains(&id), "{radio} isn't in {group}");
        }
    }
}

#[gpui::test]
fn voiceover_places_the_first_colour_from_the_empty_pad(cx: &mut TestAppContext) {
    let mut panel = Panel::new(None, cx);
    panel.cx.simulate_a11y_activation();
    panel.cx.run_until_parked();
    let (pad, node) = named(&mut panel, Role::Group, "Colors, none");
    assert_eq!(node.description(), Some(HINT));
    assert!(
        node.supports_action(Action::Click),
        "the pad can't be pressed"
    );
    let (_, intensity) = named(&mut panel, Role::Slider, "Intensity");
    assert!(intensity.is_disabled(), "Intensity without a colour");
    panel.cx.simulate_a11y_action(pad, Action::Click);
    panel.cx.run_until_parked();
    let theme = panel.theme().expect("no colour placed");
    assert_eq!(theme.count, 1);
    assert_eq!(
        panel.handed_on().last(),
        Some(&true),
        "the colour wasn't kept"
    );
    let (_, node) = named(&mut panel, Role::Group, "Colors, 1");
    assert_eq!(node.description(), None);
    assert!(!node.supports_action(Action::Click));
    let (_, intensity) = named(&mut panel, Role::Slider, "Intensity");
    assert!(!intensity.is_disabled(), "Intensity with a colour");
}

#[test]
fn every_swatch_has_its_own_name() {
    let names = SWATCHES.map(swatch_name);
    assert_eq!(
        names,
        [
            "White", "Pink", "Purple", "Red", "Orange", "Yellow", "Green", "Blue", "Slate"
        ]
    );
}

#[test]
fn the_panels_own_form_sets_its_parts_where_they_were() {
    use crate::tokens::theme_panel as k;
    let inner = k::WIDTH - 2. * k::PADDING;
    let palettes_top = k::PADDING + k::HEAD + k::GAP;
    let pad = (
        k::PADDING,
        palettes_top + k::LABEL + k::PALETTES_GAP + k::SLOT + k::GAP,
    );
    let bar_top = |index: f32| {
        pad.1
            + k::PAD_HEIGHT
            + k::GAP
            + index * (k::LABEL + k::BAR_LABEL_GAP + k::THUMB + k::BAR_GAP)
    };
    let track_y = |index: f32| bar_top(index) + k::LABEL + k::BAR_LABEL_GAP + k::THUMB / 2.;
    let note_top = track_y(2.) + k::THUMB / 2. + k::GAP;
    assert_eq!(PANEL.inner(), inner);
    assert_eq!(PANEL.inner(), k::PAD_WIDTH);
    assert_eq!(PANEL.palettes_top(), palettes_top);
    assert_eq!(PANEL.pad(), pad);
    for (index, bar) in layout::BARS.into_iter().enumerate() {
        assert_eq!(PANEL.bar_top(bar), Some(bar_top(index as f32)), "{bar:?}");
        assert_eq!(PANEL.track_y(bar), Some(track_y(index as f32)), "{bar:?}");
    }
    assert_eq!(
        PANEL.track(),
        (k::PADDING + k::LABEL_INSET, inner - 2. * k::LABEL_INSET)
    );
    assert_eq!(PANEL.note_top(), note_top);
    assert_eq!(PANEL.height(), note_top + k::LABEL + k::PADDING);
    let [left, top, across, down] = PANEL.dots;
    assert_eq!((left, top), (k::DOT_LEFT, k::DOT_TOP));
    assert_eq!((across / k::DOT_PITCH).round() + 1., k::DOTS_ACROSS);
    assert_eq!((down / k::DOT_PITCH).round() + 1., k::DOTS_DOWN);
    assert_eq!(PANEL.track().1 - 2., 270.);
    assert!(PANEL.note);
}

#[test]
fn the_panels_pad_keeps_its_own_ink_on_either_sheet() {
    let theme = layout::palette_theme(1, None);
    for tone in [Tone::Light, Tone::Dark] {
        let palette = Palette::of(theme.as_ref(), tone);
        let own = palette.on_overlay(palette.secondary());
        assert_eq!(pad_ink(&palette, theme.as_ref(), false), own, "{tone:?}");
    }
    let light = Palette::of(theme.as_ref(), Tone::Light);
    let dark = Palette::of(theme.as_ref(), Tone::Dark);
    assert_eq!(
        pad_ink(&light, theme.as_ref(), true),
        dark.on_overlay(dark.secondary())
    );
}

#[gpui::test]
fn without_window_material_the_transparency_bar_is_absent_and_reset_keeps_the_spaces_glass(
    cx: &mut TestAppContext,
) {
    assert_eq!(panel().glass, crate::palette::window_material());
    let form = PANEL.with_glass(false);
    assert_eq!(form.bars(), &[Bar::Intensity, Bar::Grain]);
    assert_eq!(form.track_y(Bar::Transparency), None);
    assert_eq!(form.bar_top(Bar::Transparency), None);
    assert_eq!(
        form.track_y(Bar::Grain),
        PANEL.track_y(Bar::Transparency),
        "Grain moves into the second bar's place"
    );
    assert!(form.height() < PANEL.height());
    let shape = corners_for(&form, false);
    assert_eq!(shape[2].1, form.height());
    assert_eq!(shape[3].1, form.height());

    let theme = layout::palette_theme(1, None);
    let middle = form.thumb_x(0.5);
    for y in 0..form.height().ceil() as i32 {
        assert_ne!(
            target_in(&form, middle, y as f32, theme.as_ref()),
            Some(Target::Bar(Bar::Transparency))
        );
    }

    let kept = 0.25;
    let mut panel = Panel::solid(theme, kept, cx);
    panel.cx.simulate_a11y_activation();
    panel.cx.run_until_parked();
    let tree = panel.cx.a11y_tree().expect("no accessibility tree");
    let sliders: Vec<&str> = tree
        .nodes
        .iter()
        .filter(|(_, node)| node.role() == Role::Slider)
        .filter_map(|(_, node)| node.label())
        .collect();
    assert_eq!(sliders, ["Intensity", "Grain"]);

    let grain_y = form.track_y(Bar::Grain).unwrap();
    panel.click((form.thumb_x(0.6), grain_y));
    assert!((panel.theme().unwrap().grain - 0.6).abs() < 0.01);
    assert!(panel.glassed().is_empty());

    panel.keys("tab tab tab tab tab");
    assert_eq!(panel.keyed(), Some(Target::Bar(Bar::Intensity)));
    panel.keys("tab");
    assert_eq!(panel.keyed(), Some(Target::Bar(Bar::Grain)));
    panel.keys("tab");
    assert_eq!(panel.keyed(), Some(Target::Reset));

    let note = form.note_top();
    panel.click((WIDTH - PADDING - RESET_WIDTH / 2., note + LABEL / 2.));
    assert_eq!(panel.theme(), None);
    assert_eq!(*panel.host.cleared.borrow(), 1);
    assert_eq!(panel.glass(), kept, "Reset left the Space's glass as is");
    assert!(panel.glassed().is_empty(), "Reset didn't rewrite glass");

    let mut plain = Panel::solid(None, kept, cx);
    plain.cx.simulate_a11y_activation();
    plain.cx.run_until_parked();
    let (_, reset) = named(&mut plain, Role::Button, "Reset");
    assert!(
        reset.is_disabled(),
        "Reset without a colour or window material"
    );
    plain.keys("tab tab");
    assert_eq!(plain.keyed(), Some(Target::Palette(0)));
    plain.keys("tab");
    assert_eq!(
        plain.keyed(),
        Some(Target::Appearance(Appearance::Automatic))
    );
}
