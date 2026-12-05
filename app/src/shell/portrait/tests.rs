use std::rc::Rc;

use gpui::{Entity, TestAppContext, VisualTestContext};

use super::PortraitBackground;
use crate::capture::portrait::Background;
use crate::shell::{Command, Folders, Shell, bind_keys, recorder::Recorder};

fn window(
    desktop: bool,
    cx: &mut TestAppContext,
) -> (Entity<Shell>, Rc<Recorder>, &mut VisualTestContext) {
    let host = Rc::new(Recorder::default());
    host.desktop_picture.set(desktop);
    let browser = host.clone();
    cx.update(bind_keys);
    let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
    shell.update(cx, |shell, cx| {
        let space = (1, "Space".into(), None, 1, "".into(), "".into(), "".into());
        shell.set_spaces(vec![space], cx);
        shell.set_space(1, cx);
        shell.set_tabs(
            1,
            Vec::new(),
            vec![10, 11],
            Vec::new(),
            Folders::default(),
            cx,
        );
        shell.set_selected(10, cx);
    });
    cx.run_until_parked();
    host.take();
    (shell, host, cx)
}

fn captured(host: &Recorder) -> Vec<String> {
    (host.take().into_iter())
        .filter(|call| call.starts_with("capture portrait"))
        .map(|call| {
            call.rsplit_once(" on ")
                .map_or(call.clone(), |(_, on)| on.into())
        })
        .collect()
}

fn chosen(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Option<Background> {
    shell.read_with(cx, |shell, _| shell.portrait_card.map(|(_, chosen)| chosen))
}

#[gpui::test]
fn the_desktops_picture_is_first_where_theres_one(cx: &mut TestAppContext) {
    let (shell, host, cx) = window(true, cx);
    shell.update(cx, |shell, cx| {
        shell.run(Command::CapturePortrait, "ui", cx)
    });
    assert_eq!(chosen(&shell, cx), Some(Background::Desktop));
    shell.update(cx, |shell, cx| {
        shell.run(Command::CapturePortrait, "ui", cx)
    });
    assert_eq!(
        chosen(&shell, cx),
        None,
        "the command didn't close its card"
    );

    shell.update(cx, |shell, cx| {
        shell.run(Command::CapturePortraitNow, "ui", cx)
    });
    let frame = shell
        .read_with(cx, |shell, _| shell.pane_frame(10))
        .unwrap();
    let calls = host.take();
    let call = calls
        .iter()
        .find(|call| call.starts_with("capture portrait"));
    let (x, y) = (f32::from(frame.0.origin.x), f32::from(frame.0.origin.y));
    let at = format!("capture portrait 10 at {x} {y} ");
    assert!(call.is_some_and(|call| call.starts_with(&at)), "{calls:?}");
    assert!(call.unwrap().ends_with(" on desktop"), "{calls:?}");

    host.desktop_picture.set(false);
    shell.update(cx, |shell, cx| {
        shell.run(Command::CapturePortrait, "ui", cx)
    });
    assert_eq!(chosen(&shell, cx), Some(Background::White));
}

#[gpui::test]
fn portrait_mode_now_captures_without_asking(cx: &mut TestAppContext) {
    let (shell, host, cx) = window(false, cx);
    cx.update(|_, cx| cx.set_global(PortraitBackground(Background::Colour(0x7eb6d5))));
    shell.update(cx, |shell, cx| {
        shell.run(Command::CapturePortraitNow, "ui", cx)
    });
    assert_eq!(captured(&host), ["#7eb6d5"]);
    assert_eq!(chosen(&shell, cx), None);
}
