use std::cell::RefCell;

use gpui::{Bounds, Pixels, TestAppContext};

use super::*;

#[derive(Default)]
struct Recorder(RefCell<Vec<String>>, RefCell<Vec<Bounds<Pixels>>>);

impl Host for Recorder {
    fn show(&self) {
        self.0.borrow_mut().push("show".into());
    }

    fn hide(&self) {
        self.0.borrow_mut().push("hide".into());
    }

    fn take_clicks(&self, takes: bool) {
        self.0.borrow_mut().push(format!("clicks {takes}"));
    }

    fn plate(&self, bounds: Bounds<Pixels>) {
        self.1.borrow_mut().push(bounds);
    }
}

const TIME: Duration = Duration::from_secs(5);

fn open_toast(cx: &mut TestAppContext) -> Rc<Recorder> {
    let host = Rc::new(Recorder::default());
    cx.update(|cx| open(host.clone(), |_| Default::default(), cx))
        .expect("no toast window");
    host
}

fn show_deleted(cx: &mut TestAppContext) {
    cx.update(|cx| show("Space deleted! Use", Some(("⌘Z", "to undo.")), TIME, cx));
    cx.run_until_parked();
}

fn resize(cx: &mut TestAppContext, width: f32) {
    let window = cx.update(|cx| cx.global::<ToastWindow>().0);
    gpui::VisualTestContext::from_window(window.into(), cx)
        .simulate_resize(size(px(width), px(WINDOW_HEIGHT)));
}

fn draw(cx: &mut TestAppContext) {
    let window = cx.update(|cx| cx.global::<ToastWindow>().0);
    cx.update(|cx| {
        cx.update_window(window.into(), |_, window, cx| window.draw(cx).clear(cx))
            .unwrap()
    });
}

fn rest(cx: &mut TestAppContext) {
    let window = cx.update(|cx| cx.global::<ToastWindow>().0);
    cx.update(|cx| {
        window
            .update(cx, |toast, _, _| {
                let shown = toast.shown.as_mut().unwrap();
                shown.shown = Some(Instant::now() - Duration::from_secs(3));
            })
            .unwrap()
    });
}

fn after(cx: &mut TestAppContext, host: &Recorder, seconds: f32) -> Vec<String> {
    cx.executor()
        .advance_clock(Duration::from_secs_f32(seconds));
    cx.run_until_parked();
    host.0.take()
}

#[gpui::test]
fn it_leaves_once_its_time_is_up(cx: &mut TestAppContext) {
    let host = open_toast(cx);
    show_deleted(cx);
    assert_eq!(host.0.take(), ["show"]);
    assert!(after(cx, &host, 4.9).is_empty());
    assert!(after(cx, &host, 0.1).is_empty());
    assert_eq!(after(cx, &host, LEAVE), ["hide"]);
}

#[gpui::test]
fn another_toast_starts_the_time_again(cx: &mut TestAppContext) {
    let host = open_toast(cx);
    show_deleted(cx);
    after(cx, &host, 4.);
    show_deleted(cx);
    assert_eq!(host.0.take(), ["show"]);
    assert!(after(cx, &host, 4.).is_empty());
    assert_eq!(after(cx, &host, 1. + LEAVE), ["hide"]);
}

#[gpui::test]
fn a_toast_asked_for_again_in_place_bumps(cx: &mut TestAppContext) {
    let rest_pose = Pose {
        scale: 1.,
        opacity: 1.,
    };
    assert_eq!(rest_pose.bumped(0.), rest_pose);
    assert!((rest_pose.bumped(BUMP_UP).scale - BUMP).abs() < 1e-4);
    let falling = rest_pose.bumped((BUMP_UP + BUMP_TIME) / 2.).scale;
    assert!(falling > 1. && falling < BUMP, "{falling}");
    assert_eq!(rest_pose.bumped(BUMP_TIME), rest_pose);
    assert_eq!(bump(BUMP_TIME), None);

    open_toast(cx);
    let bumped = |cx: &mut TestAppContext| {
        let window = cx.update(|cx| cx.global::<ToastWindow>().0);
        cx.update(|cx| {
            window
                .read(cx)
                .unwrap()
                .shown
                .as_ref()
                .unwrap()
                .bumped
                .is_some()
        })
    };
    show_deleted(cx);
    let window = cx.update(|cx| cx.global::<ToastWindow>().0);
    let unseen = |toast: &mut Toast, _: &mut Window, _: &mut Context<Toast>| {
        toast.shown.as_mut().unwrap().shown = None;
    };
    cx.update(|cx| window.update(cx, unseen)).unwrap();
    show_deleted(cx);
    assert!(!bumped(cx), "not yet on screen, it comes in once");
    rest(cx);
    show_deleted(cx);
    assert!(bumped(cx), "in place, it bumps");
    cx.update(|cx| cx.set_reduce_motion(true));
    show_deleted(cx);
    assert!(!bumped(cx), "under Reduce Motion it doesn't scale");
}

#[gpui::test]
fn it_overshoots_its_size_as_arcs_does(_: &mut TestAppContext) {
    let peak = (0..60)
        .map(|frame| Pose::arriving(frame as f32 / 120.).scale)
        .fold(0., f32::max);
    assert!((1.03..1.05).contains(&peak), "peak {peak}");
    assert_eq!(
        Pose::arriving(0.),
        Pose {
            scale: FROM,
            opacity: 0.
        }
    );
    assert_eq!(
        Pose::arriving(1.),
        Pose {
            scale: 1.,
            opacity: 1.
        }
    );
    let gone = Pose::arriving(1.).leaving(LEAVE);
    assert!(
        (gone.scale - FROM).abs() < 1e-3 && gone.opacity < 1e-3,
        "{gone:?}"
    );
}

#[gpui::test]
fn a_toast_with_buttons_takes_clicks_while_it_shows(cx: &mut TestAppContext) {
    let host = open_toast(cx);
    let save = Button {
        label: Label::Text("Save".into()),
        name: "save",
        run: Rc::new(|_, _| {}),
    };
    cx.update(|cx| show_with_buttons("Screenshot Copied to Clipboard", vec![save], TIME, cx));
    cx.run_until_parked();
    assert_eq!(host.0.take(), ["clicks true", "show"]);
    assert_eq!(after(cx, &host, 5.), ["clicks false"]);
    assert_eq!(after(cx, &host, LEAVE), ["hide"]);
    show_deleted(cx);
    assert_eq!(host.0.take(), ["show"]);
}

#[gpui::test]
fn voiceover_says_the_toast_as_it_comes(cx: &mut TestAppContext) {
    use gpui::{VisualTestContext, accesskit::Live};
    let host = Rc::new(Recorder::default());
    let window = cx.update(|cx| open(host.clone(), |_| Default::default(), cx));
    let mut window = VisualTestContext::from_window(window.expect("no toast window").into(), cx);
    window.simulate_a11y_activation();
    show_deleted(cx);
    let tree = window.a11y_tree().expect("GPUI built a tree");
    let (_, toast) = tree
        .nodes
        .iter()
        .find(|(_, node)| node.role() == Role::Status)
        .unwrap();
    assert_eq!(toast.live(), Some(Live::Polite));
    assert_eq!(toast.value(), Some("Space deleted! Use ⌘Z to undo."));
}

#[gpui::test]
fn an_undo_toast_goes_once_the_undo_is_done_some_other_way(cx: &mut TestAppContext) {
    let host = open_toast(cx);
    cx.update(|cx| show_undo("Removed from Favorites", Rc::new(|_| {}), TIME, cx));
    cx.run_until_parked();
    assert_eq!(host.0.take(), ["clicks true", "show"]);
    cx.update(|cx| hide_undo(cx));
    cx.run_until_parked();
    assert_eq!(host.0.take(), ["clicks false"]);
    assert_eq!(after(cx, &host, LEAVE), ["hide"]);

    let undo = crate::shell::keystroke_label("cmd-z");
    cx.update(|cx| show("Space deleted! Use", Some((&undo, "to undo.")), TIME, cx));
    host.0.take();
    cx.update(|cx| hide_undo(cx));
    cx.run_until_parked();
    assert_eq!(
        after(cx, &host, LEAVE),
        ["hide"],
        "Space deleted! goes with its ⌘Z"
    );

    cx.update(|cx| show("Tab Pinned", None, TIME, cx));
    host.0.take();
    cx.update(|cx| hide_undo(cx));
    assert!(
        after(cx, &host, 4.9).is_empty(),
        "another toast stays its five seconds"
    );
}

#[gpui::test]
fn an_undo_toast_runs_its_undo_with_a_click_on_the_button(cx: &mut TestAppContext) {
    let host = open_toast(cx);
    let undone = Rc::new(std::cell::Cell::new(0));
    let counted = undone.clone();
    let undo = Rc::new(move |_: &mut App| counted.set(counted.get() + 1));
    cx.update(|cx| show_undo("Removed from Favorites", undo, TIME, cx));
    cx.run_until_parked();
    host.0.take();
    let run = cx.update(|cx| {
        let window = cx.global::<ToastWindow>().0;
        window.read(cx).unwrap().shown.as_ref().unwrap().buttons[0]
            .run
            .clone()
    });
    cx.update(|cx| run(point(px(0.), px(0.)), cx));
    assert_eq!(undone.get(), 1);
}

#[gpui::test]
fn a_question_stays_until_a_button_answers_it(cx: &mut TestAppContext) {
    let host = open_toast(cx);
    let answers = Rc::new(RefCell::new(Vec::new()));
    let button = |name: &'static str, send| {
        let answers = answers.clone();
        Button {
            label: Label::Text(name.into()),
            name,
            run: Rc::new(move |_, _| answers.borrow_mut().push(send)),
        }
    };
    let buttons = vec![button("Send Report", true), button("Don't Send", false)];
    cx.update(|cx| show_until_answered("ilo quit unexpectedly.", buttons, cx));
    cx.run_until_parked();
    assert_eq!(host.0.take(), ["clicks true", "show"]);
    assert!(after(cx, &host, 60.).is_empty(), "it waits for the answer");
    cx.update(|cx| {
        let window = cx.global::<ToastWindow>().0;
        window
            .update(cx, |toast, _, cx| toast.press(1, point(px(0.), px(0.)), cx))
            .unwrap();
    });
    cx.run_until_parked();
    assert_eq!(*answers.borrow(), [false]);
    assert_eq!(host.0.take(), ["clicks false"]);
    assert_eq!(after(cx, &host, LEAVE), ["hide"]);
}

#[gpui::test]
fn a_question_shows_until_answered_or_replaced(cx: &mut TestAppContext) {
    let host = open_toast(cx);
    let note = "Tabs unseen for 12 hours went to the archive.";
    let ask = |cx: &mut TestAppContext| {
        let dismiss = Button {
            label: Label::Text("Dismiss".into()),
            name: "dismiss",
            run: Rc::new(|_, _| {}),
        };
        cx.update(|cx| show_until_answered(note, vec![dismiss], cx));
        cx.run_until_parked();
    };
    assert!(!cx.update(|cx| showing(note, cx)));
    ask(cx);
    assert!(cx.update(|cx| showing(note, cx)));
    assert!(!cx.update(|cx| showing("Space deleted! Use", cx)));
    cx.update(|cx| {
        let window = cx.global::<ToastWindow>().0;
        window
            .update(cx, |toast, _, cx| toast.press(0, point(px(0.), px(0.)), cx))
            .unwrap();
    });
    cx.run_until_parked();
    assert!(
        !cx.update(|cx| showing(note, cx)),
        "an answered question is leaving"
    );
    after(cx, &host, LEAVE);
    ask(cx);
    show_deleted(cx);
    assert!(
        !cx.update(|cx| showing(note, cx)),
        "another toast took its place"
    );
}

#[gpui::test]
fn a_resting_toast_comes_back_after_another_until_its_button_takes_it(cx: &mut TestAppContext) {
    let host = open_toast(cx);
    let stop = Button {
        label: Label::Text("Stop".into()),
        name: "stop",
        run: Rc::new(|_, _| {}),
    };
    cx.update(|cx| show_resting("Recording a trace", vec![stop], cx));
    cx.run_until_parked();
    assert_eq!(host.0.take(), ["clicks true", "show"]);
    assert!(after(cx, &host, 60.).is_empty(), "it stays");
    show_deleted(cx);
    assert_eq!(host.0.take(), ["clicks false", "show"]);
    assert_eq!(
        after(cx, &host, 5. + LEAVE),
        ["hide", "clicks true", "show"]
    );
    let text = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            let window = cx.global::<ToastWindow>().0;
            window
                .read(cx)
                .unwrap()
                .shown
                .as_ref()
                .map(|shown| shown.text.clone())
        })
    };
    assert_eq!(text(cx).as_deref(), Some("Recording a trace"));
    cx.update(|cx| {
        let window = cx.global::<ToastWindow>().0;
        window
            .update(cx, |toast, _, cx| toast.press(0, point(px(0.), px(0.)), cx))
            .unwrap();
    });
    cx.run_until_parked();
    assert_eq!(host.0.take(), ["clicks false"]);
    assert_eq!(after(cx, &host, LEAVE), ["hide"]);
    assert!(after(cx, &host, 10.).is_empty(), "it doesn't come back");
    assert_eq!(text(cx), None);
}

#[test]
fn the_toasts_shadow_fades_out_inside_its_window() {
    let reach = Level::Popover.reach();
    for (height, top) in [(HEIGHT, TOP), (NOTE_HEIGHT, NOTE_TOP)] {
        let below = WINDOW_HEIGHT - top - height;
        assert!(
            below >= reach.below,
            "{below} below a toast of {height}, {reach:?}"
        );
    }
}

#[gpui::test]
fn the_host_is_told_where_the_plate_is_once_it_is_at_rest(cx: &mut TestAppContext) {
    let host = open_toast(cx);
    let page = 800.;
    resize(cx, page);
    let undo = Rc::new(|_: &mut App| {});
    cx.update(|cx| show_undo("Removed from Favorites", undo, TIME, cx));
    cx.run_until_parked();
    draw(cx);
    assert!(
        host.1.take().is_empty(),
        "told while the toast was still arriving"
    );
    rest(cx);
    draw(cx);
    draw(cx);
    let plates = host.1.take();
    assert_eq!(plates.len(), 1, "{plates:?}");
    let plate = plates[0];
    assert_eq!(f32::from(plate.size.height), HEIGHT);
    assert_eq!(f32::from(plate.origin.y), TOP);
    assert_eq!(f32::from(plate.right()), page - RIGHT);
    assert!(
        f32::from(plate.size.width) < page - RIGHT - WINDOW_MARGIN,
        "{plate:?}"
    );
    assert!(f32::from(plate.origin.x) > 0. && f32::from(plate.bottom()) < WINDOW_HEIGHT);
}

#[gpui::test]
fn a_toast_too_long_for_its_page_shortens_its_words(cx: &mut TestAppContext) {
    let host = open_toast(cx);
    let page = 480.;
    resize(cx, page);
    let button = |label: &'static str| Button {
        label: Label::Text(label.into()),
        name: label,
        run: Rc::new(|_, _| {}),
    };
    let note = "Tabs unseen for 12 hours went to the archive.";
    cx.update(|cx| show_until_answered(note, vec![button("View Archive"), button("Dismiss")], cx));
    cx.run_until_parked();
    rest(cx);
    draw(cx);
    let plate = host
        .1
        .take()
        .pop()
        .expect("the host wasn't told where the plate is");
    assert_eq!(f32::from(plate.origin.x), WINDOW_MARGIN, "{plate:?}");
    assert_eq!(f32::from(plate.right()), page - RIGHT);
    assert_eq!(f32::from(plate.origin.y), TOP);
    assert_eq!(f32::from(plate.size.height), HEIGHT);
}

#[gpui::test]
fn under_reduce_motion_the_toast_only_fades_in(cx: &mut TestAppContext) {
    let host = open_toast(cx);
    let faded_in = |cx: &mut TestAppContext| {
        let window = cx.update(|cx| cx.global::<ToastWindow>().0);
        cx.update(|cx| {
            window
                .update(cx, |toast, _, _| {
                    let shown = toast.shown.as_mut().unwrap();
                    shown.shown = Some(Instant::now() - Duration::from_secs_f32(FADE_IN * 2.));
                })
                .unwrap()
        });
        draw(cx);
        host.1.take().pop()
    };
    show_deleted(cx);
    assert_eq!(
        faded_in(cx),
        None,
        "the toast came to rest while still growing"
    );
    cx.update(|cx| cx.set_reduce_motion(true));
    show_deleted(cx);
    let plate = faded_in(cx).expect("the toast wasn't at rest once faded in");
    assert_eq!(f32::from(plate.origin.y), TOP);
    assert_eq!(f32::from(plate.size.height), HEIGHT);
}

#[gpui::test]
fn a_screen_reader_hears_what_the_toast_says(cx: &mut TestAppContext) {
    use gpui::accesskit::Role;
    open_toast(cx);
    let window = cx.update(|cx| cx.global::<ToastWindow>().0);
    let mut toast = gpui::VisualTestContext::from_window(window.into(), cx);
    toast.simulate_a11y_activation();
    show_deleted(cx);
    draw(cx);
    let tree = toast.a11y_tree().expect("GPUI built a tree");
    let status = tree
        .nodes
        .iter()
        .find(|(_, node)| node.role() == Role::Status)
        .map(|(_, node)| (node.live(), node.label(), node.value()));
    let said = Some("Space deleted! Use ⌘Z to undo.");
    assert_eq!(status, Some((Some(Live::Polite), said, said)));
}

fn toast_window(cx: &mut TestAppContext) -> WindowHandle<Toast> {
    cx.update(|cx| cx.global::<ToastWindow>().0)
}

fn point_at(cx: &mut TestAppContext, on: bool) {
    let window = toast_window(cx);
    cx.update(|cx| window.update(cx, |toast, _, cx| toast.hover(on, cx)))
        .unwrap();
    cx.run_until_parked();
}

fn show_saved(cx: &mut TestAppContext) {
    let save = Button {
        label: Label::Text("Save".into()),
        name: "save",
        run: Rc::new(|_, _| {}),
    };
    cx.update(|cx| show_with_buttons("Screenshot Copied to Clipboard", vec![save], TIME, cx));
    cx.run_until_parked();
}

#[gpui::test]
fn the_pointer_on_a_toast_holds_it_and_off_it_the_rest_of_its_time_counts(cx: &mut TestAppContext) {
    let host = open_toast(cx);
    show_saved(cx);
    host.0.take();
    after(cx, &host, 2.);
    point_at(cx, true);
    assert!(
        after(cx, &host, 30.).is_empty(),
        "it left under the pointer"
    );
    point_at(cx, false);
    assert!(
        after(cx, &host, 2.9).is_empty(),
        "the time it had counted was lost"
    );
    assert_eq!(after(cx, &host, 0.1), ["clicks false"]);
    assert_eq!(after(cx, &host, LEAVE), ["hide"]);
}

#[gpui::test]
fn the_pointer_holds_only_a_toast_with_buttons(cx: &mut TestAppContext) {
    let host = open_toast(cx);
    show_deleted(cx);
    host.0.take();
    point_at(cx, true);
    assert!(after(cx, &host, 5.).is_empty());
    assert_eq!(after(cx, &host, LEAVE), ["hide"]);
}

#[gpui::test]
fn the_keyboard_in_a_toast_holds_it(cx: &mut TestAppContext) {
    let host = open_toast(cx);
    show_deleted(cx);
    host.0.take();
    after(cx, &host, 1.);
    let window = toast_window(cx);
    let focus = |cx: &mut TestAppContext, focused: bool| {
        cx.update(|cx| {
            window.update(cx, |toast, window, cx| match focused {
                true => {
                    window.activate_window();
                    window.focus(&toast.focus, cx)
                }
                false => window.blur(cx),
            })
        })
        .unwrap();
        draw(cx);
        cx.run_until_parked();
    };
    focus(cx, true);
    assert!(
        after(cx, &host, 30.).is_empty(),
        "it left with the keyboard in it"
    );
    focus(cx, false);
    assert!(after(cx, &host, 3.9).is_empty());
    after(cx, &host, 0.1);
    assert_eq!(after(cx, &host, LEAVE), ["hide"]);
}

#[gpui::test]
fn while_the_app_is_away_a_toast_waits(cx: &mut TestAppContext) {
    let host = open_toast(cx);
    show_deleted(cx);
    host.0.take();
    after(cx, &host, 3.);
    cx.update(|cx| app_away(true, cx));
    assert!(
        after(cx, &host, 60.).is_empty(),
        "it left while the app was away"
    );
    cx.update(|cx| app_away(false, cx));
    assert!(after(cx, &host, 1.5).is_empty());
    after(cx, &host, 0.5);
    assert_eq!(after(cx, &host, LEAVE), ["hide"]);

    cx.update(|cx| app_away(true, cx));
    show_deleted(cx);
    host.0.take();
    assert!(
        after(cx, &host, 60.).is_empty(),
        "shown while away, it left"
    );
    cx.update(|cx| app_away(false, cx));
    after(cx, &host, 5.);
    assert_eq!(after(cx, &host, LEAVE), ["hide"]);
}

#[gpui::test]
fn two_reasons_hold_a_toast_until_both_go(cx: &mut TestAppContext) {
    let host = open_toast(cx);
    show_saved(cx);
    host.0.take();
    after(cx, &host, 1.);
    point_at(cx, true);
    cx.update(|cx| app_away(true, cx));
    point_at(cx, false);
    assert!(
        after(cx, &host, 30.).is_empty(),
        "the pointer going let the app's hold go"
    );
    cx.update(|cx| app_away(false, cx));
    assert!(after(cx, &host, 3.9).is_empty());
    assert_eq!(after(cx, &host, 0.1), ["clicks false"]);
}

#[gpui::test]
fn a_press_in_a_toast_over_a_dialog_closes_neither(cx: &mut TestAppContext) {
    struct Asked;
    impl crate::dialog::Host for Asked {
        fn show(&self, _: Option<u64>, _: Option<Bounds<Pixels>>, _: bool) {}
        fn hide(&self) {}
    }
    cx.update(|cx| crate::dialog::open(Rc::new(Asked), cx))
        .expect("no window for the dialog");
    cx.update(|cx| {
        let detail = "Its 3 tabs go with it. ⌘Z brings them back.".into();
        crate::dialog::ask(
            None,
            "Delete “Work”?".into(),
            detail,
            "Delete",
            Box::new(|_| {}),
            cx,
        )
    });
    let host = open_toast(cx);
    resize(cx, 800.);
    show_saved(cx);
    rest(cx);
    draw(cx);
    let plate = host.1.take().pop().expect("the toast has no plate");
    host.0.take();
    let mut toast = gpui::VisualTestContext::from_window(toast_window(cx).into(), cx);
    let at = point(plate.origin.x + px(4.), plate.center().y);
    toast.simulate_click(at, gpui::Modifiers::none());
    toast.run_until_parked();
    assert!(host.0.take().is_empty(), "the press took the toast");
    assert!(cx.update(|cx| showing("Screenshot Copied to Clipboard", cx)));
    assert!(
        cx.update(|cx| crate::dialog::asking(cx)),
        "the press closed the dialog"
    );
}

thread_local! {
    static GLASS: RefCell<Vec<crate::glass::Plate>> = RefCell::default();
}

#[gpui::test]
fn at_rest_the_glass_is_the_toasts_plate_where_the_window_has_some(cx: &mut TestAppContext) {
    crate::glass::set_host(|_, plate| {
        GLASS.with_borrow_mut(|glass| glass.push(plate));
        true
    });
    let host = open_toast(cx);
    cx.update(|cx| cx.set_reduce_motion(true));
    show_deleted(cx);
    let window = toast_window(cx);
    cx.update(|cx| {
        window
            .update(cx, |toast, _, _| {
                let shown = toast.shown.as_mut().unwrap();
                shown.shown = Some(Instant::now() - Duration::from_secs_f32(FADE_IN * 2.));
            })
            .unwrap()
    });
    draw(cx);
    let plate = host.1.take().pop().expect("the toast didn't come to rest");
    let glass = GLASS.take().pop();
    if Float::Toast.over_material() {
        let glass = glass.expect("the toast had no glass under it");
        assert_eq!(glass.bounds.dilate(px(0.5)), plate);
        assert_eq!((glass.radius, glass.opacity), (RADIUS, 1.));
    } else {
        assert_eq!(glass, None);
    }
}
