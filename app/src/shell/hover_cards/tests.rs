use std::rc::Rc;

use gpui::{TestAppContext, VisualTestContext};

use crate::{
    shell::hover_cards::PICTURE_HIDDEN,
    shell::{Folders, Page, Shell, recorder::Recorder},
};

fn with_tabs(
    cx: &mut TestAppContext,
) -> (gpui::Entity<Shell>, &mut VisualTestContext, Rc<Recorder>) {
    let host = Rc::new(Recorder::default());
    let browser = host.clone();
    cx.update(|cx| cx.set_reduce_motion(true));
    let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
    shell.update(cx, |shell, cx| {
        shell.set_spaces(
            vec![(1, "Work".into(), None, 1, "".into(), "".into(), "".into())],
            cx,
        );
        shell.set_space(1, cx);
        shell.set_tabs(
            1,
            vec![1],
            vec![2, 3, 4],
            Vec::new(),
            Folders::default(),
            cx,
        );
        shell.set_favorites(vec![(10, 1)], cx);
        for (tab, title) in [
            (1, "Mail"),
            (2, "Docs"),
            (3, "News"),
            (4, "Maps"),
            (10, "Music"),
        ] {
            shell.set_title(tab, title.into(), cx);
            let url = format!("https://www.{}.example/page", title.to_lowercase());
            shell.set_page(
                tab,
                Page {
                    url: url.into(),
                    ..Default::default()
                },
                cx,
            );
        }
        shell.set_selected(2, cx);
    });
    cx.run_until_parked();
    cx.executor().advance_clock(PICTURE_HIDDEN * 2);
    cx.run_until_parked();
    host.take();
    (shell, cx, host)
}

#[gpui::test]
fn hidden_tabs_are_pictured_once_the_switches_are_quiet(cx: &mut TestAppContext) {
    let (shell, cx, host) = with_tabs(cx);
    shell.update(cx, |shell, cx| {
        let page = Page {
            unloaded: true,
            ..shell.page(3).clone()
        };
        shell.set_page(3, page, cx);
        shell.set_selected(3, cx);
        shell.set_selected(4, cx);
    });
    cx.run_until_parked();
    let pictured = |host: &Recorder| -> Vec<String> {
        host.take()
            .into_iter()
            .filter(|call| call.starts_with("card picture"))
            .collect()
    };
    assert!(pictured(&host).is_empty(), "nothing on the switch");
    cx.executor().advance_clock(PICTURE_HIDDEN / 2);
    shell.update(cx, |shell, cx| shell.set_selected(1, cx));
    cx.executor().advance_clock(PICTURE_HIDDEN / 2);
    cx.run_until_parked();
    assert!(pictured(&host).is_empty(), "another switch puts it off");
    cx.executor().advance_clock(PICTURE_HIDDEN / 2);
    cx.run_until_parked();
    assert_eq!(PICTURE_HIDDEN, std::time::Duration::from_millis(400));
    assert_eq!(pictured(&host), ["card picture 2", "card picture 4"]);
}

#[gpui::test]
fn a_tab_shown_again_before_the_switches_are_quiet_is_not_pictured_as_hidden(
    cx: &mut TestAppContext,
) {
    let (shell, cx, host) = with_tabs(cx);
    shell.update(cx, |shell, cx| {
        shell.set_selected(3, cx);
        shell.set_selected(2, cx);
        shell.set_new_tab(true, cx);
    });
    cx.run_until_parked();
    host.take();
    cx.executor().advance_clock(PICTURE_HIDDEN);
    cx.run_until_parked();
    let pictured: Vec<String> = (host.take().into_iter())
        .filter(|call| call.starts_with("card picture"))
        .collect();
    assert_eq!(pictured, ["card picture 3"]);
}
