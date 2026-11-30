use std::rc::Rc;

use gpui::{AppContext as _, Entity, Modifiers, TestAppContext, VisualTestContext, point, px};

use super::{ARCHIVE_TOP, Archived, COLUMN_WIDTH, HEADING_BOTTOM, HEADING_HEIGHT, HEADING_TOP};
use crate::shell::recorder::Recorder;
use crate::shell::{Folders, Section, Shell};
use crate::tokens::shell::library::{HISTORY_PITCH, SEARCH_X};

fn tab(id: u64, url: &str) -> Archived {
    Archived {
        id,
        url: url.to_string().into(),
        title: format!("Tab {id}").into(),
        archived: 3000. - id as f64,
        little: false,
        space: 0,
    }
}

fn archive(cx: &mut TestAppContext) -> (Entity<Shell>, Rc<Recorder>, &mut VisualTestContext) {
    let host = Rc::new(Recorder::default());
    let browser = host.clone();
    let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
    cx.update(|window, _| window.activate_window());
    shell.update(cx, |shell, cx| {
        let space = (
            1,
            "Space 1".into(),
            None,
            0,
            "".into(),
            "".into(),
            "".into(),
        );
        shell.set_spaces(vec![space], cx);
        shell.set_tabs(1, Vec::new(), vec![10], Vec::new(), Folders::default(), cx);
        shell.set_space(1, cx);
        shell.set_selected(10, cx);
        shell.section = Section::Archive;
        shell.set_library(true, cx);
        shell.library_motion = None;
        shell.sidebar_fade = None;
        let tabs = vec![
            tab(7, "https://7.example/a"),
            tab(8, "file:///Users/someone/notes.html"),
        ];
        shell.set_archive(tabs, cx);
    });
    cx.run_until_parked();
    host.take();
    (shell, host, cx)
}

fn row(row: usize) -> gpui::Point<gpui::Pixels> {
    let top = ARCHIVE_TOP + HEADING_TOP + HEADING_HEIGHT + HEADING_BOTTOM;
    point(
        px(COLUMN_WIDTH + SEARCH_X + 60.),
        px(top + HISTORY_PITCH * (row as f32 + 0.5)),
    )
}

fn calls(host: &Recorder) -> Vec<String> {
    let calls = host.take().into_iter();
    calls.filter(|call| call.contains("archived")).collect()
}

fn library_open(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> bool {
    shell.read_with(cx, |shell, _| shell.library_open)
}

#[gpui::test]
fn a_click_on_an_archived_tab_opens_it_in_a_preview(cx: &mut TestAppContext) {
    let (shell, host, cx) = archive(cx);
    cx.simulate_click(row(0), Modifiers::none());
    assert_eq!(
        calls(&host),
        ["open archived 7 in preview over 10 https://7.example/a"]
    );
    assert!(library_open(&shell, cx));
    shell.update(cx, |shell, cx| shell.kept_from_preview(cx));
    cx.run_until_parked();
    assert!(!library_open(&shell, cx));
}

#[gpui::test]
fn a_secondary_click_restores_at_once(cx: &mut TestAppContext) {
    let (shell, host, cx) = archive(cx);
    let command = cx.update(|_, cx| Modifiers::secondary_key(cx));
    cx.simulate_click(row(0), command);
    assert_eq!(calls(&host), ["restore archived 7"]);
    assert!(!library_open(&shell, cx));
}

#[gpui::test]
fn a_page_no_preview_shows_restores_at_once(cx: &mut TestAppContext) {
    let (_shell, host, cx) = archive(cx);
    cx.simulate_click(row(1), Modifiers::none());
    assert_eq!(calls(&host), ["restore archived 8"]);
}

#[gpui::test]
fn with_no_tab_shown_it_restores_at_once(cx: &mut TestAppContext) {
    let (shell, host, cx) = archive(cx);
    shell.update(cx, |shell, cx| shell.set_selected(0, cx));
    cx.run_until_parked();
    host.take();
    cx.simulate_click(row(0), Modifiers::none());
    assert_eq!(calls(&host), ["restore archived 7"]);
}
