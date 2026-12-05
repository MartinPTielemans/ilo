use std::rc::Rc;

use gpui::{Entity, TestAppContext, VisualTestContext};

use super::{LiveAnswer, LiveItem, LiveList, LiveSource, PullState};
use crate::shell::{Folders, Shell, Slot, commands::bind_keys, recorder::Recorder};

const FOLDER: u64 = 20;

fn item(list: LiveList, number: u32) -> LiveItem {
    LiveItem {
        list,
        repo: "harbor/web".into(),
        number,
        title: format!("Change {number}").into(),
        state: PullState::Open,
    }
}

fn window(cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext, Rc<Recorder>) {
    cx.update(|cx| {
        bind_keys(cx);
        cx.set_reduce_motion(true);
    });
    window_on(cx, Rc::new(Recorder::default()))
}

fn window_on(
    cx: &mut TestAppContext,
    host: Rc<Recorder>,
) -> (Entity<Shell>, &mut VisualTestContext, Rc<Recorder>) {
    let browser = host.clone();
    let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
    shell.update(cx, |shell, cx| {
        let space = (1, "Space".into(), None, 1, "".into(), "".into(), "".into());
        let other = (2, "Other".into(), None, 1, "".into(), "".into(), "".into());
        let agent = (
            9,
            "Agent".into(),
            None,
            1,
            "".into(),
            "claude".into(),
            "".into(),
        );
        shell.set_spaces(vec![space, other, agent], cx);
        shell.set_space(1, cx);
        shell.set_selected(3, cx);
        shell.set_tabs(1, vec![1], vec![3], Vec::new(), Folders::default(), cx);
        shell.set_tabs(2, Vec::new(), vec![5], Vec::new(), Folders::default(), cx);
    });
    draw(&shell, cx);
    cx.update(|window, _| window.activate_window());
    draw(&shell, cx);
    cx.update(|window, cx| window.simulate_next_frame(cx));
    host.take();
    host.take_edits();
    (shell, cx, host)
}

fn draw(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    shell.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
}

fn report(shell: &Entity<Shell>, cx: &mut VisualTestContext, open: bool, tabs: &[u64]) {
    shell.update(cx, |shell, cx| {
        let mut folders = Folders::default();
        folders
            .folders
            .insert(FOLDER, ("Pull Requests".into(), open));
        folders.live.insert(FOLDER, LiveSource::PullRequests);
        for &tab in tabs {
            folders.parents.insert(tab, FOLDER);
        }
        let pinned = [1, FOLDER].iter().chain(tabs).copied().collect();
        shell.set_tabs(1, pinned, vec![3], Vec::new(), folders, cx);
    });
    draw(shell, cx);
}

fn just_now() -> i64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    now.unwrap().as_millis() as i64
}

fn fetches(host: &Recorder) -> Vec<String> {
    let calls = host.take().into_iter();
    calls
        .filter(|call| call.starts_with("fetch live folder"))
        .collect()
}

#[gpui::test]
fn a_folder_made_asks_once_in_each_window_and_isnt_a_refresh(cx: &mut TestAppContext) {
    let (shell, first, host) = window(cx);
    report(&shell, first, false, &[]);
    let once = vec![format!(
        "fetch live folder {FOLDER} PullRequests refresh false"
    )];
    assert_eq!(fetches(&host), once);
    report(&shell, first, false, &[]);
    draw(&shell, first);
    assert!(fetches(&host).is_empty());
    let (other, second, _) = window_on(cx, host.clone());
    report(&other, second, false, &[]);
    assert_eq!(fetches(&host), once);
}

fn three_tabs(shell: &Entity<Shell>, cx: &mut VisualTestContext, host: &Recorder) {
    let items = vec![
        item(LiveList::ReviewRequests, 3),
        item(LiveList::Created, 7),
    ];
    let mut urls = host.pinned_urls.borrow_mut();
    urls.insert(30, items[1].url());
    urls.insert(31, "https://example.com/".into());
    urls.insert(32, items[0].url());
    drop(urls);
    report(shell, cx, true, &[30, 31, 32]);
    shell.update(cx, |shell, cx| {
        shell.set_live_answer(FOLDER, LiveAnswer::Items(items), just_now(), cx)
    });
    draw(shell, cx);
}

#[gpui::test]
fn next_and_previous_tab_go_down_the_rows_as_drawn(cx: &mut TestAppContext) {
    let (shell, cx, host) = window(cx);
    three_tabs(&shell, cx, &host);
    shell.read_with(cx, |shell, _| {
        assert_eq!(shell.sidebar_rows(), [1, 31, 32, 30, 3]);
        let layout = shell.layout();
        let tops: Vec<f32> = [31, 32, 30]
            .iter()
            .map(|tab| layout[&Slot::Tab(*tab)])
            .collect();
        assert!(tops.windows(2).all(|pair| pair[0] < pair[1]));
    });
}

#[gpui::test]
fn an_answer_the_folder_holds_already_draws_nothing(cx: &mut TestAppContext) {
    let (shell, cx, _) = window(cx);
    report(&shell, cx, true, &[]);
    let answered = just_now();
    let items = || LiveAnswer::Items(vec![item(LiveList::Created, 7)]);
    shell.update(cx, |shell, cx| {
        shell.set_live_answer(FOLDER, items(), answered, cx)
    });
    draw(&shell, cx);
    let drawn = std::rc::Rc::new(std::cell::Cell::new(0));
    let counted = drawn.clone();
    let _watch = cx.update(|_, cx| cx.observe(&shell, move |_, _| counted.set(counted.get() + 1)));
    shell.update(cx, |shell, cx| {
        shell.set_live_answer(FOLDER, items(), answered, cx);
        shell.set_live_answer(FOLDER, items(), answered, cx);
    });
    assert_eq!(drawn.get(), 0);
    shell.update(cx, |shell, cx| {
        shell.set_live_answer(FOLDER, items(), answered + 1, cx)
    });
    let again = drawn.get();
    assert!(again > 0);
    shell.update(cx, |shell, cx| {
        shell.set_live_answer(FOLDER, LiveAnswer::Failed, answered + 2, cx)
    });
    let failed = drawn.get();
    assert!(failed > again);
    shell.update(cx, |shell, cx| {
        shell.set_live_answer(FOLDER, LiveAnswer::Failed, answered + 3, cx)
    });
    assert_eq!(drawn.get(), failed);
}

#[gpui::test]
fn another_profile_for_the_space_drops_the_old_accounts_rows_and_asks(cx: &mut TestAppContext) {
    let (shell, cx, host) = window(cx);
    report(&shell, cx, true, &[]);
    shell.update(cx, |shell, cx| {
        shell.set_live_answer(
            FOLDER,
            LiveAnswer::Items(vec![item(LiveList::Created, 7)]),
            just_now(),
            cx,
        )
    });
    host.take();
    let rows = |shell: &Shell| {
        let space = shell.spaces.iter().find(|space| space.id == 1).unwrap();
        (space.live_rooms.get(&FOLDER)).map_or(0, |layout| layout.rows.len())
    };
    assert!(shell.read_with(cx, |shell, _| rows(shell)) > 0);
    shell.update(cx, |shell, cx| {
        let space = (1, "Space".into(), None, 2, "".into(), "".into(), "".into());
        let other = (2, "Other".into(), None, 1, "".into(), "".into(), "".into());
        let agent = (
            9,
            "Agent".into(),
            None,
            1,
            "".into(),
            "claude".into(),
            "".into(),
        );
        shell.set_spaces(vec![space, other, agent], cx);
    });
    assert_eq!(shell.read_with(cx, |shell, _| rows(shell)), 0);
    assert_eq!(
        fetches(&host),
        [format!(
            "fetch live folder {FOLDER} PullRequests refresh false"
        )]
    );
    shell.update(cx, |shell, cx| {
        shell.set_live_answer(FOLDER, LiveAnswer::Failed, just_now(), cx)
    });
    assert_eq!(
        fetches(&host),
        [format!(
            "fetch live folder {FOLDER} PullRequests refresh false"
        )]
    );
    shell.update(cx, |shell, cx| {
        shell.set_live_answer(FOLDER, LiveAnswer::Failed, just_now(), cx)
    });
    assert_eq!(shell.read_with(cx, |shell, _| rows(shell)), 0);
    assert!(fetches(&host).is_empty());
}

#[gpui::test]
fn an_answer_older_than_the_rows_shown_is_dropped(cx: &mut TestAppContext) {
    let (shell, cx, _host) = window(cx);
    report(&shell, cx, true, &[]);
    let answered = just_now();
    shell.update(cx, |shell, cx| {
        let items = vec![item(LiveList::Created, 7), item(LiveList::Created, 8)];
        shell.set_live_answer(FOLDER, LiveAnswer::Items(items), answered, cx);
        let older = vec![item(LiveList::Created, 7)];
        shell.set_live_answer(FOLDER, LiveAnswer::Items(older), answered - 1000, cx);
    });
    let rows = shell.read_with(cx, |shell, _| shell.live[&FOLDER].rows(|_| None).len());
    assert_eq!(rows, 3);
}

#[gpui::test]
fn a_live_folder_made_in_a_space_with_no_tabs_asks(cx: &mut TestAppContext) {
    let (shell, cx, host) = window(cx);
    shell.update(cx, |shell, cx| {
        let space = (1, "Space".into(), None, 1, "".into(), "".into(), "".into());
        let other = (2, "Other".into(), None, 1, "".into(), "".into(), "".into());
        let new = (4, "New".into(), None, 1, "".into(), "".into(), "".into());
        let agent = (
            9,
            "Agent".into(),
            None,
            1,
            "".into(),
            "claude".into(),
            "".into(),
        );
        shell.set_spaces(vec![space, other, new, agent], cx);
        shell.set_space(4, cx);
    });
    draw(&shell, cx);
    host.take();
    shell.update(cx, |shell, cx| {
        let mut folders = Folders::default();
        folders
            .folders
            .insert(FOLDER, ("Pull Requests".into(), true));
        folders.live.insert(FOLDER, LiveSource::PullRequests);
        shell.set_tabs(4, vec![FOLDER], Vec::new(), Vec::new(), folders, cx);
    });
    draw(&shell, cx);
    assert_eq!(
        fetches(&host),
        [format!(
            "fetch live folder {FOLDER} PullRequests refresh false"
        )]
    );
}

#[gpui::test]
fn a_live_folder_brought_back_with_its_space_doesnt_ask_as_made(cx: &mut TestAppContext) {
    let host = Rc::new(Recorder::default());
    let browser = host.clone();
    let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
    shell.update(cx, |shell, cx| {
        let space = (1, "Space".into(), None, 1, "".into(), "".into(), "".into());
        let more = (4, "More".into(), None, 1, "".into(), "".into(), "".into());
        shell.set_spaces(vec![space, more], cx);
        shell.set_space(1, cx);
        shell.set_tabs(1, vec![1], Vec::new(), Vec::new(), Folders::default(), cx);
        let mut folders = Folders::default();
        folders.folders.insert(40, ("Pull Requests".into(), false));
        folders.live.insert(40, LiveSource::PullRequests);
        shell.set_tabs(4, vec![40], Vec::new(), Vec::new(), folders, cx);
    });
    draw(&shell, cx);
    assert!(fetches(&host).is_empty());
}
