use std::{
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

use gpui::{
    AnyView, AppContext, Bounds, Context, Entity, InteractiveElement, IntoElement, Pixels, Render,
    SharedString, StatefulInteractiveElement, Styled, TestAppContext, VisualTestContext, Window,
    div, point, px, size,
};

use super::{PICTURE_WAIT, Zoom, pushed, split, watched};
use crate::agents::Status;
use crate::shell::{
    Command, Folders, Page, PagePicture, Shell, live_tiles::LiveTiles, recorder::Recorder,
};
use crate::tokens::shell::conversation::ilo::ARM;

mod outline;

fn shell_with_task(
    cx: &mut TestAppContext,
) -> (Entity<Shell>, Rc<Recorder>, &mut VisualTestContext) {
    let host = Rc::new(Recorder::default());
    host.space_agents
        .borrow_mut()
        .insert(2, "claude-code".into());
    host.space_agents.borrow_mut().insert(3, "task-1".into());
    let browser = host.clone();
    let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
    shell.update(cx, |shell, cx| {
        shell.set_spaces(
            vec![
                (
                    1,
                    "Space 1".into(),
                    None,
                    0,
                    "".into(),
                    "".into(),
                    "".into(),
                ),
                (
                    2,
                    "Research".into(),
                    None,
                    0,
                    "".into(),
                    "Claude Code".into(),
                    "".into(),
                ),
                (
                    3,
                    "Find a flight".into(),
                    None,
                    0,
                    "".into(),
                    "Claude Code".into(),
                    "".into(),
                ),
                (
                    4,
                    "Errands".into(),
                    None,
                    0,
                    "".into(),
                    "".into(),
                    "".into(),
                ),
            ],
            cx,
        );
        shell.set_tabs(
            1,
            Vec::new(),
            vec![10, 11],
            Vec::new(),
            Folders::default(),
            cx,
        );
        shell.set_tabs(2, Vec::new(), vec![20], Vec::new(), Folders::default(), cx);
        shell.set_tabs(
            3,
            Vec::new(),
            vec![30, 31],
            Vec::new(),
            Folders::default(),
            cx,
        );
        shell.set_space(1, cx);
        shell.set_selected(10, cx);
    });
    cx.run_until_parked();
    host.take();
    host.shown.borrow_mut().clear();
    (shell, host, cx)
}

struct Conversation;

impl Render for Conversation {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

fn conversation(cx: &mut VisualTestContext) -> AnyView {
    cx.update(|_, cx| cx.new(|_| Conversation).into())
}

fn still(cx: &mut VisualTestContext) {
    cx.update(|_, cx| cx.set_reduce_motion(true));
}

fn draw(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    shell.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
}

fn frames(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> (Bounds<Pixels>, Bounds<Pixels>) {
    shell.read_with(cx, |shell, _| {
        let (card, _) = shell.page_frame(shell.viewport);
        (card, shell.page_laid().expect("laid out").0)
    })
}

#[gpui::test]
fn a_refused_close_puts_the_whole_window_back_in_one_update(cx: &mut TestAppContext) {
    for watched in [false, true] {
        let (shell, host, cx) = shell_with_task(cx);
        match watched {
            true => watching(&shell, &host, cx),
            false => {
                still(cx);
                let view = conversation(cx);
                shell.update(cx, |shell, cx| shell.open_task(3, view, cx));
                draw(&shell, cx);
            }
        }
        let says = |cx: &mut VisualTestContext| {
            shell.read_with(cx, |shell, _| {
                let plate = match shell.selected_row() {
                    Some(crate::shell::Row::NewTab) => "the New Tab row".to_string(),
                    Some(crate::shell::Row::Tab(row)) => format!("the row of tab {row}"),
                    None => "no row".to_string(),
                };
                let field = shell.field_tab();
                (plate, field, shell.task_shown(), shell.task_page_live())
            })
        };
        let stood = says(cx);
        assert_eq!(stood.3, watched.then_some(30));

        close(&shell, &host, cx, false);
        if watched {
            core_shows_users(&shell, cx);
        }
        page_asks_to_stay(&shell, cx, 7);
        assert_ne!(says(cx), stood, "the view never stepped aside");

        answer(&shell, cx, 7, false);
        assert_eq!(
            says(cx),
            stood,
            "Cancel left part of the window as it was at the question (watched: {watched})"
        );
        if watched {
            core_shows_task(&shell, cx, 30);
            draw(&shell, cx);
            assert_eq!(says(cx), stood);
        }
    }
}

fn away(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Pixels {
    shell.read_with(cx, |shell, _| {
        shell.viewport.width - shell.page_frame(shell.viewport).0.left()
    })
}

fn core_shows_task(shell: &Entity<Shell>, cx: &mut VisualTestContext, tab: u64) {
    shell.update(cx, |shell, cx| {
        shell.set_space(3, cx);
        shell.set_selected(tab, cx);
    });
}

fn core_shows_users(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    shell.update(cx, |shell, cx| {
        let tab = shell.selected();
        shell.set_space(1, cx);
        shell.set_selected(tab, cx);
    });
}

fn page_image(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Option<Arc<gpui::RenderImage>> {
    shell.read_with(cx, |shell, _| {
        let page = shell.task_area.as_ref()?.page.as_ref()?;
        Some(page.picture.as_ref()?.image())
    })
}

fn zoom(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Zoom {
    shell.read_with(cx, |shell, _| {
        shell
            .task_area
            .as_ref()
            .unwrap()
            .page
            .as_ref()
            .unwrap()
            .zoom
    })
}

fn set_zoom(shell: &Entity<Shell>, cx: &mut VisualTestContext, zoom: Zoom) {
    shell.update(cx, |shell, _| {
        shell
            .task_area
            .as_mut()
            .unwrap()
            .page
            .as_mut()
            .unwrap()
            .zoom = zoom;
    });
}

fn watching(shell: &Entity<Shell>, host: &Recorder, cx: &mut VisualTestContext) {
    still(cx);
    let view = conversation(cx);
    shell.update(cx, |shell, cx| shell.open_task(3, view, cx));
    let thumb = Bounds::new(point(px(400.), px(300.)), size(px(160.), px(100.)));
    assert!(shell.update(cx, |shell, cx| {
        shell.watch_task_page(30, thumb, None, false, cx)
    }));
    core_shows_task(shell, cx, 30);
    draw(shell, cx);
    host.take();
    host.shown.borrow_mut().clear();
}

#[gpui::test]
fn a_page_ilo_opens_takes_no_keyboard_and_no_click_at_first(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    still(cx);
    let view = conversation(cx);
    shell.update(cx, |shell, cx| shell.open_task(3, view, cx));
    let held = Status {
        agent: "task-1".into(),
        name: "Claude".into(),
        space: 3,
        doing: "".into(),
        held: vec![(30, "Sign in".into())],
    };
    shell.update(cx, |shell, cx| shell.set_agent_status(vec![held], cx));
    draw(&shell, cx);
    host.take();
    let thumb = Bounds::new(point(px(400.), px(300.)), size(px(160.), px(100.)));
    assert!(shell.update(cx, |shell, cx| {
        shell.watch_task_page(30, thumb, None, true, cx)
    }));
    core_shows_task(&shell, cx, 30);
    draw(&shell, cx);
    let calls = host.take();
    assert!(
        !calls
            .iter()
            .any(|call| call == "focus page" || call == "focus ui"),
        "the page ilo opened moved the keyboard: {calls:?}"
    );
    let live = |cx: &mut VisualTestContext| shell.read_with(cx, |shell, _| shell.task_page_live());
    assert_eq!(live(cx), None, "the page took a click as it opened");
    shell.update(cx, |shell, cx| shell.press_task_page(cx));
    draw(&shell, cx);
    assert_eq!(live(cx), None, "a press inside ARM reached the page");

    cx.executor()
        .advance_clock(std::time::Duration::from_secs_f32(ARM + 0.1));
    draw(&shell, cx);
    assert_eq!(live(cx), Some(30), "the page isn't in place after ARM");
    assert!(
        !host.take().iter().any(|call| call == "focus page"),
        "the page took the keyboard by itself once in place"
    );
}

#[gpui::test]
fn a_tasks_space_is_never_listed(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    assert_eq!(host.menu_bar.borrow().spaces, ["Space 1", "Errands"]);
    shell.update(cx, |shell, cx| shell.run(Command::SelectSpace(2), "ui", cx));
    assert!(host.shown.borrow().is_empty(), "no third Space for ⌃3");
    shell.update(cx, |shell, cx| {
        shell.tab_menu(10, point(px(100.), px(200.)), cx)
    });
    let menu = host.menus.borrow().last().cloned().unwrap_or_default();
    let titles: Vec<SharedString> = menu.into_iter().map(|(title, _)| title).collect();
    assert!(titles.contains(&"Errands".into()), "{titles:?}");
    assert!(!titles.contains(&"Research".into()), "{titles:?}");
    assert!(!titles.contains(&"Find a flight".into()), "{titles:?}");
    shell.update(cx, |shell, cx| {
        for tab in [11, 20, 30, 31] {
            let page = Page {
                url: format!("https://{tab}.test/").into(),
                ..Page::default()
            };
            shell.set_page(tab, page, cx);
        }
    });
    let searched = shell.read_with(cx, |shell, cx| shell.open_tabs(cx));
    let searched: Vec<u64> = searched.iter().map(|tab| tab.tab).collect();
    assert_eq!(
        searched,
        [11],
        "the agents' 20, 30 and 31 aren't the user's to search"
    );
    let bar = shell.read_with(cx, |shell, cx| shell.bar_tabs(cx));
    assert_eq!(bar.iter().map(|tab| tab.tab).collect::<Vec<_>>(), [11]);
    assert_eq!(shell.read_with(cx, |shell, _| shell.task_tabs(3)), [30, 31]);
}

#[gpui::test]
fn the_core_showing_a_tasks_space_gives_way_to_the_users(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    core_shows_task(&shell, cx, 30);
    assert_eq!(*host.shown.borrow(), [1]);
    assert_eq!(
        shell.read_with(cx, |shell, _| (shell.space(), shell.selected())),
        (1, 10)
    );
}

#[gpui::test]
fn the_conversation_pushes_the_page_out_and_gives_it_back(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    still(cx);
    let (card, laid) = frames(&shell, cx);
    assert_eq!(laid, card);
    let view = conversation(cx);
    shell.update(cx, |shell, cx| shell.open_task(3, view, cx));
    draw(&shell, cx);
    let (card, laid) = frames(&shell, cx);
    assert_eq!(laid, pushed(card, away(&shell, cx)));
    assert_eq!(laid.size, card.size, "only moved");
    assert_eq!(host.take(), ["focus ui"]);
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.task_shown()),
        Some((3, None))
    );
    shell.update(cx, |shell, cx| shell.run(Command::Stop, "ui", cx));
    draw(&shell, cx);
    assert_eq!(frames(&shell, cx).1, card);
    assert_eq!(shell.read_with(cx, |shell, _| shell.task_shown()), None);
    assert_eq!(host.take(), ["focus page"]);
    assert!(
        host.shown.borrow().is_empty(),
        "the core showed the user's Space throughout"
    );
}

#[gpui::test]
fn the_conversation_shows_at_once(cx: &mut TestAppContext) {
    let (shell, _, cx) = shell_with_task(cx);
    let (card, _) = frames(&shell, cx);
    let view = conversation(cx);
    shell.update(cx, |shell, cx| shell.open_task(3, view, cx));
    draw(&shell, cx);
    assert_eq!(frames(&shell, cx).1, pushed(card, away(&shell, cx)));
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.task_shown()),
        Some((3, None))
    );
    shell.update(cx, |shell, cx| shell.close_task(cx));
    draw(&shell, cx);
    assert_eq!(frames(&shell, cx).1, card);
    assert_eq!(shell.read_with(cx, |shell, _| shell.task_shown()), None);
}

#[gpui::test]
fn a_tasks_page_shows_in_place_and_steps_back(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    watching(&shell, &host, cx);
    let (card, laid) = frames(&shell, cx);
    assert_eq!(
        laid,
        split(card).0,
        "the page doesn't fill its part beside the panel"
    );
    assert_eq!(
        shell.read_with(cx, |shell, _| (shell.space(), shell.selected())),
        (1, 10)
    );
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.task_shown()),
        Some((3, Some(30)))
    );

    shell.update(cx, |shell, cx| shell.run(Command::Stop, "ui", cx));
    assert_eq!(
        *host.shown.borrow(),
        [1],
        "the core shows the user's Space again"
    );
    core_shows_users(&shell, cx);
    draw(&shell, cx);
    assert_eq!(frames(&shell, cx).1, pushed(card, away(&shell, cx)));
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.task_shown()),
        Some((3, None))
    );

    shell.update(cx, |shell, cx| shell.run(Command::Stop, "ui", cx));
    draw(&shell, cx);
    assert_eq!(frames(&shell, cx).1, card);
    let calls = host.take();
    assert!(
        !calls.iter().any(|call| call.starts_with("stop")),
        "{calls:?}"
    );
}

fn page_dialog(id: u64, kind: crate::shell::DialogKind) -> crate::shell::PageDialog {
    crate::shell::PageDialog {
        id,
        kind,
        title: "Sign in".into(),
        message: "http://auth.example\nYour connection to this site is not private".into(),
        text: "".into(),
        accept: "Sign in".into(),
        cancel: "Cancel".into(),
        check: "".into(),
        username: "Username".into(),
        password: "Password".into(),
    }
}

fn dialogs(host: &Recorder) -> Vec<String> {
    (host.take().into_iter())
        .filter(|call| call.contains("dialog"))
        .collect()
}

#[gpui::test]
fn a_tasks_page_watched_shows_its_sign_in(cx: &mut TestAppContext) {
    use crate::shell::DialogKind;
    let (shell, host, cx) = shell_with_task(cx);
    let ask = |cx: &mut VisualTestContext, tab, dialog| {
        shell.update(cx, |shell, cx| shell.set_page_dialog(tab, dialog, cx));
        draw(&shell, cx);
    };
    ask(cx, 30, Some(page_dialog(1, DialogKind::SignIn)));
    ask(cx, 10, Some(page_dialog(2, DialogKind::Confirm)));
    assert_eq!(dialogs(&host), ["page dialog 10 2"]);
    ask(cx, 10, None);
    host.take();

    let view = conversation(cx);
    shell.update(cx, |shell, cx| shell.open_task(3, view, cx));
    draw(&shell, cx);
    assert!(dialogs(&host).iter().all(|call| call == "page dialog none"));
    watching(&shell, &host, cx);
    let shown = shell.read_with(cx, |shell, _| shell.page_dialog_shown);
    assert_eq!(
        shown.flatten().map(|(tab, id, _, _)| (tab, id)),
        Some((30, 1))
    );

    ask(cx, 30, Some(page_dialog(3, DialogKind::Confirm)));
    assert_eq!(dialogs(&host), ["page dialog none"]);
    ask(cx, 30, Some(page_dialog(4, DialogKind::SignIn)));
    assert_eq!(dialogs(&host), ["page dialog 30 4"]);
    ask(cx, 10, Some(page_dialog(5, DialogKind::SignIn)));
    assert!(
        dialogs(&host).is_empty(),
        "the user's page asked over the task's"
    );

    shell.update(cx, |shell, cx| shell.run(Command::Stop, "ui", cx));
    core_shows_users(&shell, cx);
    draw(&shell, cx);
    assert_eq!(dialogs(&host), ["page dialog none"]);
}

#[gpui::test]
fn a_tasks_sign_in_waits_while_the_user_types(cx: &mut TestAppContext) {
    use crate::shell::DialogKind;
    let (shell, host, cx) = shell_with_task(cx);
    watching(&shell, &host, cx);
    host.bar_open.set(true);
    shell.update(cx, |shell, cx| {
        shell.set_page_dialog(30, Some(page_dialog(1, DialogKind::SignIn)), cx)
    });
    draw(&shell, cx);
    draw(&shell, cx);
    assert!(dialogs(&host).is_empty(), "the sign-in came over the bar");
    host.bar_open.set(false);
    shell.update(cx, |shell, cx| shell.command_bar_dismissed(cx));
    cx.run_until_parked();
    assert_eq!(dialogs(&host), ["page dialog 30 1"]);
}

#[gpui::test]
fn a_tasks_page_zooms_out_of_its_thumbnail_and_back(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    still(cx);
    let view = conversation(cx);
    shell.update(cx, |shell, cx| shell.open_task(3, view, cx));
    cx.update(|_, cx| cx.set_reduce_motion(false));
    let thumb = Bounds::new(point(px(400.), px(300.)), size(px(160.), px(100.)));
    host.take();
    let begun = Instant::now() + Duration::from_secs(60);
    let over = Instant::now() - Duration::from_secs(1);
    shell.update(cx, |shell, cx| {
        shell.watch_task_page(30, thumb, None, false, cx)
    });
    assert_eq!(host.take(), ["select 30", "focus ui"]);
    assert!(matches!(zoom(&shell, cx), Zoom::Out(_)), "it zooms out");
    set_zoom(&shell, cx, Zoom::Out(begun));
    core_shows_task(&shell, cx, 30);
    draw(&shell, cx);
    let (card, laid) = frames(&shell, cx);
    assert_eq!(
        laid,
        pushed(split(card).0, away(&shell, cx)),
        "out of the window as it zooms"
    );
    set_zoom(&shell, cx, Zoom::Out(over));
    draw(&shell, cx);
    assert_eq!(frames(&shell, cx).1, split(card).0, "in place");

    shell.update(cx, |shell, cx| shell.task_page_back(cx));
    let calls = host.take();
    assert_eq!(calls, ["picture 30", "focus ui"]);
    let Zoom::Asked(request) = zoom(&shell, cx) else {
        panic!("{:?}", zoom(&shell, cx));
    };
    assert!(
        host.shown.borrow().is_empty(),
        "the page stays till its picture comes"
    );
    let now = PagePicture::from_bgra(vec![0; 8 * 6 * 4], 8, 6).unwrap();
    let image = now.image();
    shell.update(cx, |shell, cx| shell.page_pictured(request, Some(now), cx));
    assert_eq!(*host.shown.borrow(), [1]);
    assert!(matches!(zoom(&shell, cx), Zoom::In(_)), "it zooms back in");
    assert_eq!(
        page_image(&shell, cx).map(|shown| Arc::ptr_eq(&shown, &image)),
        Some(true),
        "it shrinks from a picture other than the one of it as it is"
    );
    cx.executor()
        .advance_clock(Duration::from_secs_f32(PICTURE_WAIT * 2.));
    assert!(matches!(zoom(&shell, cx), Zoom::In(_)));
    assert_eq!(*host.shown.borrow(), [1]);
    set_zoom(&shell, cx, Zoom::In(begun));
    core_shows_users(&shell, cx);
    draw(&shell, cx);
    assert_eq!(frames(&shell, cx).1, pushed(card, away(&shell, cx)));
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.task_page_drawn()),
        Some((3, 30)),
        "drawn as it zooms in"
    );
    set_zoom(&shell, cx, Zoom::In(over));
    draw(&shell, cx);
    assert!(shell.read_with(cx, |shell, _| {
        shell.task_area.as_ref().unwrap().page.is_none()
    }));
}

#[gpui::test]
fn a_page_whose_picture_never_comes_goes_back_at_the_wait(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    still(cx);
    let view = conversation(cx);
    shell.update(cx, |shell, cx| shell.open_task(3, view, cx));
    cx.update(|_, cx| cx.set_reduce_motion(false));
    let thumb = Bounds::new(point(px(400.), px(300.)), size(px(160.), px(100.)));
    let tile = PagePicture::from_bgra(vec![0; 4 * 4], 2, 2).unwrap();
    let image = tile.image();
    shell.update(cx, |shell, cx| {
        shell.watch_task_page(30, thumb, Some(tile), false, cx)
    });
    core_shows_task(&shell, cx, 30);
    set_zoom(
        &shell,
        cx,
        Zoom::Out(Instant::now() - Duration::from_secs(1)),
    );
    draw(&shell, cx);
    assert_eq!(zoom(&shell, cx), Zoom::Rest);
    host.take();

    shell.update(cx, |shell, cx| shell.run(Command::Stop, "ui", cx));
    assert_eq!(host.take(), ["picture 30", "focus ui"]);
    let Zoom::Asked(request) = zoom(&shell, cx) else {
        panic!("{:?}", zoom(&shell, cx));
    };
    cx.executor()
        .advance_clock(Duration::from_secs_f32(PICTURE_WAIT * 0.5));
    assert_eq!(zoom(&shell, cx), Zoom::Asked(request), "it went back early");
    assert!(host.shown.borrow().is_empty());
    cx.executor()
        .advance_clock(Duration::from_secs_f32(PICTURE_WAIT * 0.6));
    assert!(
        matches!(zoom(&shell, cx), Zoom::In(_)),
        "it never went back"
    );
    assert_eq!(*host.shown.borrow(), [1]);
    assert_eq!(
        page_image(&shell, cx).map(|shown| Arc::ptr_eq(&shown, &image)),
        Some(true),
        "it went back without the picture it had"
    );
    let late = PagePicture::from_bgra(vec![0; 8 * 6 * 4], 8, 6);
    shell.update(cx, |shell, cx| shell.page_pictured(request, late, cx));
    assert_eq!(
        page_image(&shell, cx).map(|shown| Arc::ptr_eq(&shown, &image)),
        Some(true),
        "a picture that came after the wait took the place of the one it had"
    );
    set_zoom(
        &shell,
        cx,
        Zoom::In(Instant::now() - Duration::from_secs(1)),
    );
    draw(&shell, cx);
    assert!(shell.read_with(cx, |shell, _| {
        shell.task_area.as_ref().unwrap().page.is_none()
    }));
}

struct Pictures(Rc<std::cell::Cell<u32>>);

impl Render for Pictures {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let clicks = self.0.clone();
        div()
            .id("pictures")
            .size_full()
            .on_click(move |_, _, _| clicks.set(clicks.get() + 1))
    }
}

#[gpui::test]
fn a_click_on_the_conversation_while_the_page_goes_back_reaches_it(cx: &mut TestAppContext) {
    let (shell, _host, cx) = shell_with_task(cx);
    let clicks = Rc::new(std::cell::Cell::new(0));
    let pictures = clicks.clone();
    let view: AnyView = cx.update(|_, cx| cx.new(|_| Pictures(pictures)).into());
    shell.update(cx, |shell, cx| shell.open_task(3, view, cx));
    let thumb = Bounds::new(point(px(400.), px(300.)), size(px(160.), px(100.)));
    shell.update(cx, |shell, cx| {
        shell.watch_task_page(30, thumb, None, false, cx)
    });
    core_shows_task(&shell, cx, 30);
    let over = Instant::now() - Duration::from_secs(1);
    set_zoom(&shell, cx, Zoom::Out(over));
    draw(&shell, cx);
    let (card, _) = frames(&shell, cx);
    set_zoom(
        &shell,
        cx,
        Zoom::In(Instant::now() + Duration::from_secs(60)),
    );
    core_shows_users(&shell, cx);
    draw(&shell, cx);
    cx.simulate_click(card.center(), gpui::Modifiers::none());
    assert_eq!(clicks.get(), 1, "the click on the conversation was lost");
}

#[gpui::test]
fn selecting_a_tab_or_a_space_leaves_the_area(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    watching(&shell, &host, cx);
    shell.update(cx, |shell, cx| shell.run(Command::ToggleSidebar, "ui", cx));
    assert!(shell.read_with(cx, |shell, _| shell.task_shown().is_some()));
    shell.update(cx, |shell, cx| {
        shell.run(Command::FocusAgentQuestion, "page", cx);
        shell.run(Command::FocusAgentQuestion, "ui", cx);
    });
    assert!(shell.read_with(cx, |shell, _| shell.task_shown().is_some()));
    host.take();
    shell.update(cx, |shell, cx| shell.select(10, cx));
    assert_eq!(shell.read_with(cx, |shell, _| shell.task_shown()), None);
    assert_eq!(
        host.take(),
        ["select 10"],
        "shown again, as the core shows the task's tab"
    );
    core_shows_users(&shell, cx);

    watching(&shell, &host, cx);
    shell.update(cx, |shell, cx| shell.run(Command::SelectSpace(1), "ui", cx));
    assert_eq!(shell.read_with(cx, |shell, _| shell.task_shown()), None);
    assert_eq!(
        *host.shown.borrow(),
        [1, 4],
        "the user's Space back, then the second"
    );

    let view = conversation(cx);
    shell.update(cx, |shell, cx| {
        shell.set_space(1, cx);
        shell.open_task(3, view, cx);
        shell.select(11, cx);
    });
    assert_eq!(shell.read_with(cx, |shell, _| shell.task_shown()), None);
    core_shows_users(&shell, cx);
}

#[gpui::test]
fn quit_leaves_the_tasks_view_until_the_quit_is_decided(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    watching(&shell, &host, cx);
    let shown = shell.read_with(cx, |shell, _| shell.task_shown());
    assert!(shown.is_some());
    shell.update(cx, |shell, cx| shell.run(Command::Quit, "ui", cx));
    assert_eq!(*host.app_asks.borrow(), ["quit"]);
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.task_shown()),
        shown,
        "the view closed before the answer"
    );
    assert!(
        host.shown.borrow().is_empty(),
        "the core was shown another Space before the answer"
    );

    let going = host.quit_going.borrow_mut().take();
    let going = going.expect("Quit gave the host nothing to run once it's decided");
    cx.update(|_, cx| going(cx));
    assert_eq!(*host.shown.borrow(), [1]);
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.task_shown()),
        Some((3, None))
    );
}

#[gpui::test]
fn close_window_leaves_the_tasks_conversation(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    still(cx);
    let view = conversation(cx);
    shell.update(cx, |shell, cx| shell.open_task(3, view, cx));
    draw(&shell, cx);
    host.take();
    shell.update(cx, |shell, cx| shell.run(Command::CloseWindow, "ui", cx));
    assert!(host.take().contains(&"close window".to_string()));
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.task_shown()),
        Some((3, None)),
        "the view closed before the page's answer"
    );
    assert!(
        host.shown.borrow().is_empty(),
        "the core was shown a Space it already showed"
    );

    watching(&shell, &host, cx);
    shell.update(cx, |shell, cx| shell.run(Command::CloseWindow, "ui", cx));
    assert!(host.take().contains(&"close window".to_string()));
    assert_eq!(
        *host.shown.borrow(),
        [1],
        "the window closed with the core showing the task's Space"
    );
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.task_shown()),
        Some((3, None)),
        "the conversation went with the page watched"
    );
}

fn page_asks_to_stay(shell: &Entity<Shell>, cx: &mut VisualTestContext, id: u64) {
    use crate::shell::DialogKind;
    shell.update(cx, |shell, cx| {
        shell.set_page_dialog(10, Some(page_dialog(id, DialogKind::Leave)), cx)
    });
    draw(shell, cx);
}

fn answer(shell: &Entity<Shell>, cx: &mut VisualTestContext, id: u64, leave: bool) {
    let reply = crate::shell::PageReply {
        accept: leave,
        text: String::new(),
        password: String::new(),
        checked: false,
    };
    shell.update(cx, |shell, cx| shell.answer_page_dialog(10, id, reply, cx));
    draw(shell, cx);
}

fn close(shell: &Entity<Shell>, host: &Recorder, cx: &mut VisualTestContext, quit: bool) {
    if !quit {
        return shell.update(cx, |shell, cx| shell.run(Command::CloseWindow, "ui", cx));
    }
    shell.update(cx, |shell, cx| shell.run(Command::Quit, "ui", cx));
    let going = host.quit_going.borrow_mut().take();
    let going = going.expect("Quit gave the host nothing to run once it's decided");
    cx.update(|_, cx| going(cx));
}

#[gpui::test]
fn a_page_that_refuses_the_close_brings_the_conversation_back(cx: &mut TestAppContext) {
    for quit in [false, true] {
        let (shell, host, cx) = shell_with_task(cx);
        still(cx);
        let view = conversation(cx);
        shell.update(cx, |shell, cx| shell.open_task(3, view, cx));
        draw(&shell, cx);
        let (card, _) = frames(&shell, cx);
        let away = away(&shell, cx);
        close(&shell, &host, cx, quit);
        host.take();

        page_asks_to_stay(&shell, cx, 7);
        assert_eq!(
            dialogs(&host),
            ["page dialog 10 7"],
            "the page's question never showed (quit: {quit})"
        );
        assert_eq!(shell.read_with(cx, |shell, _| shell.task_shown()), None);
        assert_eq!(
            frames(&shell, cx).1,
            card,
            "the page asks out of the window"
        );

        answer(&shell, cx, 7, false);
        let asked = host.take();
        assert_eq!(
            shell.read_with(cx, |shell, _| shell.task_shown()),
            Some((3, None)),
            "Cancel didn't bring the conversation back (quit: {quit})"
        );
        assert_eq!(frames(&shell, cx).1, pushed(card, away));
        let at = |call: &str| asked.iter().position(|each| each == call);
        assert!(at("focus ui").is_some(), "{asked:?}");
        assert!(
            at("focus ui") < at("answer dialog 10 7 cancel"),
            "the page was answered before the view was back: {asked:?}"
        );
        assert!(
            host.shown.borrow().is_empty(),
            "the core was shown a Space it already showed"
        );

        page_asks_to_stay(&shell, cx, 8);
        assert!(dialogs(&host).iter().all(|call| call == "page dialog none"));
        assert_eq!(
            shell.read_with(cx, |shell, _| shell.task_shown()),
            Some((3, None))
        );
    }
}

#[gpui::test]
fn a_page_that_refuses_the_close_brings_the_page_watched_back(cx: &mut TestAppContext) {
    for (quit, held) in [(false, false), (true, false), (false, true)] {
        let (shell, host, cx) = shell_with_task(cx);
        watching(&shell, &host, cx);
        let held_tabs: Vec<(u64, SharedString)> = match held {
            true => vec![(30, "".into())],
            false => Vec::new(),
        };
        shell.update(cx, |shell, cx| {
            let status = Status {
                agent: "task-1".into(),
                name: "Claude".into(),
                space: 3,
                doing: "Typed · flights.example".into(),
                held: held_tabs,
            };
            shell.set_agent_status(vec![status], cx);
            shell.agent_acted("task-1".into(), 30, cx);
        });
        draw(&shell, cx);
        host.take();

        close(&shell, &host, cx, quit);
        assert_eq!(*host.shown.borrow(), [1]);
        host.shown.borrow_mut().clear();
        core_shows_users(&shell, cx);
        host.take();
        page_asks_to_stay(&shell, cx, 7);
        assert_eq!(
            dialogs(&host),
            ["page dialog 10 7"],
            "the page's question never showed (quit: {quit})"
        );

        answer(&shell, cx, 7, false);
        let asked = host.take();
        assert_eq!(
            shell.read_with(cx, |shell, _| shell.task_shown()),
            Some((3, Some(30))),
            "Cancel didn't bring the page watched back (quit: {quit}, held: {held})"
        );
        assert_eq!(zoom(&shell, cx), Zoom::Rest);
        let at = |call: &str| asked.iter().position(|each| each == call);
        assert!(at("select 30").is_some(), "{asked:?}");
        let keyboard = if held { "focus page" } else { "focus ui" };
        assert!(
            at("select 30") < at(keyboard),
            "the keyboard isn't where the page watched has it (held: {held}): {asked:?}"
        );
        core_shows_task(&shell, cx, 30);
        draw(&shell, cx);
        assert_eq!(
            shell.read_with(cx, |shell, _| shell.task_page_live()),
            Some(30)
        );
    }
}

#[gpui::test]
fn leaving_the_page_goes_on_with_the_close(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    still(cx);
    let view = conversation(cx);
    shell.update(cx, |shell, cx| shell.open_task(3, view, cx));
    draw(&shell, cx);
    close(&shell, &host, cx, false);
    page_asks_to_stay(&shell, cx, 7);
    host.take();
    answer(&shell, cx, 7, true);
    assert!(
        host.take()
            .contains(&"answer dialog 10 7 accept".to_string())
    );
    assert_eq!(shell.read_with(cx, |shell, _| shell.task_shown()), None);

    page_asks_to_stay(&shell, cx, 8);
    answer(&shell, cx, 8, false);
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.task_shown()),
        Some((3, None))
    );

    close(&shell, &host, cx, false);
    page_asks_to_stay(&shell, cx, 9);
    shell.update(cx, |shell, cx| shell.run(Command::ToggleSidebar, "ui", cx));
    answer(&shell, cx, 9, false);
    assert_eq!(shell.read_with(cx, |shell, _| shell.task_shown()), None);
}

#[gpui::test]
fn the_same_close_again_keeps_the_view(cx: &mut TestAppContext) {
    for (quit, watched) in [(false, false), (true, false), (false, true), (true, true)] {
        let (shell, host, cx) = shell_with_task(cx);
        if watched {
            watching(&shell, &host, cx);
        } else {
            still(cx);
            let view = conversation(cx);
            shell.update(cx, |shell, cx| shell.open_task(3, view, cx));
            draw(&shell, cx);
        }
        close(&shell, &host, cx, quit);
        if watched {
            core_shows_users(&shell, cx);
        }
        host.take();
        page_asks_to_stay(&shell, cx, 7);
        assert_eq!(dialogs(&host), ["page dialog 10 7"]);

        close(&shell, &host, cx, quit);
        draw(&shell, cx);
        assert!(
            dialogs(&host).iter().all(|call| call != "page dialog none"),
            "the question went at the second press (quit: {quit})"
        );
        assert_eq!(shell.read_with(cx, |shell, _| shell.task_shown()), None);

        answer(&shell, cx, 7, false);
        let stood = Some((3, watched.then_some(30)));
        assert_eq!(
            shell.read_with(cx, |shell, _| shell.task_shown()),
            stood,
            "the second press dropped the view (quit: {quit}, watched: {watched})"
        );
    }
}

#[gpui::test]
fn a_command_not_the_users_keeps_the_view(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    still(cx);
    let view = conversation(cx);
    shell.update(cx, |shell, cx| shell.open_task(3, view, cx));
    draw(&shell, cx);
    close(&shell, &host, cx, false);
    page_asks_to_stay(&shell, cx, 7);
    shell.update(cx, |shell, cx| shell.run(Command::NewWindow, "launch", cx));
    draw(&shell, cx);
    answer(&shell, cx, 7, false);
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.task_shown()),
        Some((3, None))
    );
}

#[gpui::test]
fn a_page_watched_since_the_close_goes_back_for_the_question(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    still(cx);
    let view = conversation(cx);
    shell.update(cx, |shell, cx| shell.open_task(3, view, cx));
    draw(&shell, cx);
    close(&shell, &host, cx, false);
    let thumb = Bounds::new(point(px(400.), px(300.)), size(px(160.), px(100.)));
    assert!(shell.update(cx, |shell, cx| {
        shell.watch_task_page(30, thumb, None, false, cx)
    }));
    core_shows_task(&shell, cx, 30);
    draw(&shell, cx);
    host.take();
    host.shown.borrow_mut().clear();

    page_asks_to_stay(&shell, cx, 7);
    assert_eq!(
        *host.shown.borrow(),
        [1],
        "the question's page isn't the one the core shows"
    );
    core_shows_users(&shell, cx);
    draw(&shell, cx);
    let asked = dialogs(&host);
    assert!(asked.contains(&"page dialog 10 7".to_string()), "{asked:?}");
    assert_eq!(shell.read_with(cx, |shell, _| shell.task_shown()), None);

    answer(&shell, cx, 7, false);
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.task_shown()),
        Some((3, Some(30)))
    );
}

#[gpui::test]
fn clear_archive_leaves_the_tasks_view(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    watching(&shell, &host, cx);
    let shown = shell.read_with(cx, |shell, _| shell.task_shown());
    assert!(shown.is_some());
    shell.update(cx, |shell, cx| shell.run(Command::ClearArchive, "ui", cx));
    assert!(host.confirming.borrow().is_none(), "an empty archive asked");
    assert_eq!(shell.read_with(cx, |shell, _| shell.task_shown()), shown);

    shell.update(cx, |shell, cx| {
        let tab = crate::shell::library::Archived {
            id: 7,
            url: "https://a.example/".into(),
            title: "A".into(),
            archived: 1000.,
            little: false,
            space: 0,
        };
        shell.set_archive(vec![tab], cx);
        shell.run(Command::ClearArchive, "ui", cx);
    });
    cx.run_until_parked();
    assert!(host.confirming.borrow().is_none(), "Clear Archive asked");
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.task_shown()),
        shown,
        "the view closed as the archive cleared"
    );
    assert!(
        host.shown.borrow().is_empty(),
        "the core was shown another Space"
    );
}

#[gpui::test]
fn the_strip_stops_and_never_takes_over(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    watching(&shell, &host, cx);
    shell.update(cx, |shell, cx| {
        let status = Status {
            agent: "task-1".into(),
            name: "Claude".into(),
            space: 3,
            doing: "Typed · flights.example".into(),
            held: Vec::new(),
        };
        shell.set_agent_status(vec![status], cx);
        shell.agent_acted("task-1".into(), 30, cx);
    });
    host.take();
    assert!(shell.update(cx, |shell, cx| shell.run_agent_key("cmd-.", cx)));
    assert_eq!(host.take(), ["stop agent task-1"]);
    shell.update(cx, |shell, cx| {
        shell.run(Command::BackToPinnedUrl, "ui", cx)
    });
    let calls = host.take();
    assert!(
        !calls.iter().any(|call| call.starts_with("take over")),
        "{calls:?}"
    );
}

#[gpui::test]
fn command_return_in_a_threads_page_is_the_pages(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    watching(&shell, &host, cx);
    shell.update(cx, |shell, cx| {
        let status = Status {
            agent: "task-1".into(),
            name: "Claude".into(),
            space: 3,
            doing: "Typed · flights.example".into(),
            held: Vec::new(),
        };
        shell.set_agent_status(vec![status], cx);
        shell.agent_acted("task-1".into(), 30, cx);
    });
    host.take();
    let kept = shell.update(cx, |shell, cx| shell.run_agent_page_key("cmd-enter", cx));
    assert!(!kept, "⌘↩ was kept from the thread's page");
    assert!(host.take().is_empty());
}

#[gpui::test]
fn a_press_in_the_agents_page_focuses_it(cx: &mut TestAppContext) {
    for hidden in [false, true] {
        let (shell, host, cx) = shell_with_task(cx);
        watching(&shell, &host, cx);
        if hidden {
            shell.update(cx, |shell, cx| shell.run(Command::ToggleSidebar, "key", cx));
            assert!(shell.read_with(cx, |shell, _| shell.sidebar_hidden));
        }
        shell.update(cx, |shell, cx| {
            let status = Status {
                agent: "task-1".into(),
                name: "Claude".into(),
                space: 3,
                doing: "Typed · flights.example".into(),
                held: Vec::new(),
            };
            shell.set_agent_status(vec![status], cx);
            shell.agent_acted("task-1".into(), 30, cx);
        });
        assert!(
            !host
                .take()
                .iter()
                .any(|call| call.starts_with("focus page")),
            "the thread acting in its page gave it the keyboard, sidebar hidden {hidden}"
        );
        shell.update(cx, |shell, cx| shell.page_pressed(20, cx));
        assert!(
            host.take().is_empty(),
            "a press in another thread's tab did something, sidebar hidden {hidden}"
        );
        shell.update(cx, |shell, cx| shell.page_pressed(30, cx));
        assert_eq!(host.take(), ["focus page"], "sidebar hidden {hidden}");
        shell.update(cx, |shell, cx| shell.page_pressed(31, cx));
        assert_eq!(
            host.take(),
            ["select 31", "focus page"],
            "sidebar hidden {hidden}"
        );
        assert_eq!(
            shell.read_with(cx, |shell, _| shell.agent_page().map(|(_, tab)| tab)),
            Some(31),
            "the area doesn't show the page pressed as the split's focused one"
        );

        shell.update(cx, |shell, cx| shell.set_agent_status(Vec::new(), cx));
        host.take();
        shell.update(cx, |shell, cx| shell.page_pressed(30, cx));
        assert!(
            host.take().is_empty(),
            "a press with no thread at work did something, sidebar hidden {hidden}"
        );
    }
}

#[gpui::test]
fn an_agent_is_at_work_in_no_tab_once_it_closes_the_one_it_was_in(cx: &mut TestAppContext) {
    use crate::shell::agent_bar::Bar;
    let (shell, _host, cx) = shell_with_task(cx);
    still(cx);
    let view = conversation(cx);
    shell.update(cx, |shell, cx| shell.open_task(3, view, cx));
    let thumb = Bounds::new(point(px(400.), px(300.)), size(px(160.), px(100.)));
    assert!(shell.update(cx, |shell, cx| {
        shell.watch_task_page(31, thumb, None, false, cx)
    }));
    core_shows_task(&shell, cx, 31);
    draw(&shell, cx);
    shell.update(cx, |shell, cx| {
        shell.set_agent_status(
            vec![Status {
                agent: "task-1".into(),
                name: "Claude".into(),
                space: 3,
                doing: "Clicked “Report”".into(),
                held: Vec::new(),
            }],
            cx,
        );
        shell.agent_acted("task-1".into(), 30, cx);
    });
    let at_work = |cx: &mut VisualTestContext| {
        shell.read_with(cx, |shell, _| match shell.agent_bar() {
            Some(Bar::Working { tab, .. }) => Some(tab),
            _ => None,
        })
    };
    assert_eq!(at_work(cx), Some(30));

    shell.update(cx, |shell, cx| {
        shell.set_tabs(3, Vec::new(), vec![31], Vec::new(), Folders::default(), cx)
    });
    draw(&shell, cx);
    assert_eq!(
        at_work(cx),
        None,
        "the bar still shows the agent at work in its closed tab"
    );

    shell.update(cx, |shell, cx| shell.agent_acted("task-1".into(), 31, cx));
    assert_eq!(at_work(cx), Some(31));
}

#[gpui::test]
fn escape_from_the_page_watched_steps_back(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    watching(&shell, &host, cx);
    assert!(shell.update(cx, |shell, cx| shell.run_for_page(Command::Stop, cx)));
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.task_shown()),
        Some((3, None))
    );
    let calls = host.take();
    assert!(
        !calls.iter().any(|call| call.starts_with("stop")),
        "{calls:?}"
    );
}

#[gpui::test]
fn the_url_field_is_the_page_watcheds(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    shell.update(cx, |shell, cx| {
        let page = |url: &str| Page {
            url: url.into(),
            ..Page::default()
        };
        shell.set_page(10, page("https://en.wikipedia.org/wiki/Lisbon"), cx);
        shell.set_page(30, page("https://www.gulbenkian.pt/tickets"), cx);
        shell.set_title(30, "Tickets".into(), cx);
    });
    watching(&shell, &host, cx);
    let field = shell.read_with(cx, |shell, _| shell.url(shell.field_tab()));
    assert_eq!(field.as_ref(), "https://www.gulbenkian.pt/tickets");
    shell.update(cx, |shell, cx| {
        shell.run(Command::CopyUrl, "ui", cx);
        shell.run(Command::CopyMarkdownLink, "ui", cx);
        shell.run(Command::SiteControls, "ui", cx);
    });
    let copied = host.copied.borrow().clone();
    assert_eq!(
        copied,
        [
            "https://www.gulbenkian.pt/tickets",
            "[Tickets](https://www.gulbenkian.pt/tickets)"
        ]
    );
    assert_eq!(
        host.site_controls.borrow().last().map(|(tab, _)| *tab),
        Some(30)
    );
    shell.update(cx, |shell, cx| shell.run(Command::EditUrl, "ui", cx));
    assert_eq!(*host.bar_edits.borrow(), [Some(30)]);
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.task_shown()),
        Some((3, Some(30))),
        "it left the page"
    );

    shell.update(cx, |shell, cx| shell.run(Command::Stop, "ui", cx));
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.task_shown()),
        Some((3, None))
    );
    assert_eq!(shell.read_with(cx, |shell, _| shell.field_tab()), 0);
}

#[gpui::test]
fn the_conversation_shows_no_page_in_the_url_field_or_the_rows(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    shell.update(cx, |shell, cx| {
        let page = Page {
            url: "https://en.wikipedia.org/wiki/Lisbon".into(),
            ..Page::default()
        };
        shell.set_page(10, page, cx);
    });
    let words =
        |shell: &Shell, cx: &gpui::App| shell.url_field_words(&shell.url(shell.field_tab()), cx).0;
    assert_eq!(
        shell.read_with(cx, |shell, cx| words(shell, cx)).as_ref(),
        "en.wikipedia.org"
    );
    still(cx);
    let view = conversation(cx);
    shell.update(cx, |shell, cx| shell.open_task(3, view, cx));
    shell.read_with(cx, |shell, cx| {
        assert_eq!(
            words(shell, cx).as_ref(),
            crate::command_bar::PLACEHOLDER_TEXT
        );
        assert!(
            shell.selected_row().is_none(),
            "the Space's tab kept its plate"
        );
    });
    shell.update(cx, |shell, cx| {
        shell.run(Command::CopyUrl, "ui", cx);
        shell.run(Command::EditUrl, "ui", cx);
    });
    assert!(
        host.copied.borrow().is_empty(),
        "Copy URL copied the user's tab under the conversation"
    );
    assert_eq!(*host.bar_edits.borrow(), [None]);
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.task_shown()),
        Some((3, None)),
        "Edit URL left it"
    );

    shell.update(cx, |shell, cx| shell.close_task(cx));
    shell.read_with(cx, |shell, cx| {
        assert_eq!(words(shell, cx).as_ref(), "en.wikipedia.org");
        assert!(
            shell.selected_row() == Some(crate::shell::Row::Tab(10)),
            "the tab didn't get its plate back"
        );
    });
}

#[gpui::test]
fn on_a_thread_the_url_field_shows_its_title_and_only_shows_it(cx: &mut TestAppContext) {
    use crate::agents::task::Dot;
    let (shell, host, cx) = shell_with_task(cx);
    still(cx);
    let title = "Find a flight to Lisbon";
    let card = crate::shell::task_cards::tests::card(1, Dot::Working);
    assert_eq!(
        (card.agent.as_ref(), card.title.as_ref()),
        ("task-1", title)
    );
    shell.update(cx, |shell, cx| {
        let page = Page {
            url: "https://www.gulbenkian.pt/tickets".into(),
            ..Page::default()
        };
        shell.set_page(30, page, cx);
        shell.set_task_cards(vec![crate::agents::task::Card { space: 3, ..card }], cx);
        shell.show_task("task-1".into(), cx);
    });
    let words =
        |shell: &Shell, cx: &gpui::App| shell.url_field_words(&shell.url(shell.field_tab()), cx);
    crate::heard::listen();
    shell.update(cx, |shell, cx| {
        shell.url_field_drawn.replace(SharedString::default());
        drop(shell.url_field(cx).into_any_element());
    });
    let heard: Vec<String> = (crate::heard::take().into_iter())
        .filter(|line| line.starts_with("browser: url field"))
        .collect();
    shell.read_with(cx, |shell, cx| {
        assert_eq!(shell.field_tab(), 0);
        assert_eq!(words(shell, cx).0.as_ref(), title);
        assert_eq!(
            words(shell, cx).1,
            shell.palette.text(crate::tokens::shell::SECONDARY).into()
        );
    });
    assert!(heard.iter().all(|line| !line.contains(title)), "{heard:?}");
    assert!(
        heard.contains(&"browser: url field (a thread's title)".to_string()),
        "{heard:?}"
    );

    shell.update(cx, |shell, cx| {
        shell.run(Command::CopyUrl, "ui", cx);
        shell.clicked_bar_target(Command::EditUrl, "sidebar", cx);
    });
    assert!(host.copied.borrow().is_empty(), "Copy URL copied the title");
    assert_eq!(
        *host.bar_edits.borrow(),
        [None],
        "the bar opened on an address"
    );

    let thumb = Bounds::new(point(px(400.), px(300.)), size(px(160.), px(100.)));
    assert!(shell.update(cx, |shell, cx| {
        shell.watch_task_page(30, thumb, None, false, cx)
    }));
    core_shows_task(&shell, cx, 30);
    shell.read_with(cx, |shell, cx| {
        assert_eq!(words(shell, cx).0.as_ref(), "gulbenkian.pt");
    });
}

#[gpui::test]
fn page_commands_act_on_the_page_watched(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    watching(&shell, &host, cx);
    shell.update(cx, |shell, cx| {
        shell.run(Command::Reload, "ui", cx);
        shell.run(Command::Back, "ui", cx);
    });
    assert_eq!(host.take(), ["reload 30", "back 30"]);
    shell.update(cx, |shell, cx| shell.run(Command::NewTab, "ui", cx));
    assert_eq!(*host.shown.borrow(), [1]);
    assert_eq!(host.command_bars.borrow().len(), 1);
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.task_shown()),
        Some((3, None))
    );
}

#[gpui::test]
fn the_area_follows_the_task_going(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    watching(&shell, &host, cx);
    shell.update(cx, |shell, cx| {
        shell.set_tabs(3, Vec::new(), vec![31], Vec::new(), Folders::default(), cx);
    });
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.task_shown()),
        Some((3, None))
    );
    assert_eq!(*host.shown.borrow(), [1]);
    core_shows_users(&shell, cx);
    shell.update(cx, |shell, cx| {
        shell.set_spaces(
            vec![
                (
                    1,
                    "Space 1".into(),
                    None,
                    0,
                    "".into(),
                    "".into(),
                    "".into(),
                ),
                (
                    2,
                    "Research".into(),
                    None,
                    0,
                    "".into(),
                    "Claude Code".into(),
                    "".into(),
                ),
            ],
            cx,
        );
    });
    assert_eq!(shell.read_with(cx, |shell, _| shell.task_shown()), None);
}

#[gpui::test]
fn the_agents_pointer_shows_where_it_acts_in_the_page_watched(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    let element = Bounds::new(point(px(40.), px(60.)), size(px(120.), px(30.)));
    let point_at = |shell: &Entity<Shell>, cx: &mut VisualTestContext, tab| {
        shell.update(cx, |shell, cx| {
            shell.agent_pointing(tab, "e3".into(), element, cx);
            shell.agent_pointer_shown()
        })
    };
    assert!(!point_at(&shell, cx, 30), "the user's page shows");
    still(cx);
    let view = conversation(cx);
    shell.update(cx, |shell, cx| shell.open_task(3, view, cx));
    assert!(!point_at(&shell, cx, 30), "only the conversation shows");
    watching(&shell, &host, cx);
    assert!(!point_at(&shell, cx, 31), "the window doesn't show tab 31");
    assert!(point_at(&shell, cx, 30));
    cx.executor().advance_clock(Duration::from_secs(1));
    assert!(shell.update(cx, |shell, _| shell.agent_pointer_shown()));
    cx.executor().advance_clock(Duration::from_secs(2));
    assert!(!shell.update(cx, |shell, _| shell.agent_pointer_shown()));
}

fn watching_working(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    use crate::agents::task::{Card, Dot, Word};
    still(cx);
    let card = Card {
        kept_picture: None,
        agent: "task-1".into(),
        home: 1,
        space: 3,
        name: "Claude".into(),
        replies: true,
        title: "Find a flight".into(),
        unnamed: false,
        status: "Clicking “Tickets”".into(),
        steps: Vec::new(),
        last_tab: None,
        line: None,
        ended_at: None,
        asks: false,
        dot: Dot::Working,
        wait: Default::default(),
        word: Word::for_dot(Dot::Working),
        pages: Vec::new(),
        tier: Default::default(),
        question: None,
        open: Vec::new(),
        page_steps: Vec::new(),
        retry: false,
        fix: None,
        kept: Vec::new(),
    };
    shell.update(cx, |shell, cx| {
        shell.set_task_cards(vec![card], cx);
        shell.show_task("task-1".into(), cx);
    });
    let thumb = Bounds::new(point(px(400.), px(300.)), size(px(160.), px(100.)));
    assert!(shell.update(cx, |shell, cx| {
        shell.watch_task_page(30, thumb, None, false, cx)
    }));
    core_shows_task(shell, cx, 30);
    shell.update(cx, |shell, cx| {
        let status = Status {
            agent: "task-1".into(),
            name: "Claude".into(),
            space: 3,
            doing: "Clicking “Tickets”".into(),
            held: Vec::new(),
        };
        shell.set_agent_status(vec![status], cx);
        shell.agent_acted("task-1".into(), 30, cx);
    });
    draw(shell, cx);
}

#[gpui::test]
fn return_on_the_task_header_does_what_its_click_does(cx: &mut TestAppContext) {
    use crate::shell::page_ends::StripStop;
    let (shell, _, cx) = shell_with_task(cx);
    watching_working(&shell, cx);
    assert!(shell.update(cx, |shell, cx| shell.tab_into_strip(false, cx)));
    draw(&shell, cx);
    let stop = shell.read_with(cx, |shell, _| shell.keyed_strip);
    assert_eq!(stop, Some(StripStop::Header(1)));
    shell.update(cx, |shell, cx| {
        shell.key_strip_show(StripStop::Header(1), cx)
    });
    draw(&shell, cx);
    let (shown, stop) = shell.read_with(cx, |shell, _| (shell.task_shown(), shell.keyed_strip));
    assert_eq!(
        shown,
        Some((3, None)),
        "Return on the header didn't go back to its task's view"
    );
    assert_eq!(stop, None, "the ring stayed in the strip");
}

#[gpui::test]
fn a_key_closing_the_library_never_gives_an_agents_page_the_keyboard(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    let library = |shell: &Entity<Shell>, from: &str, cx: &mut VisualTestContext| {
        shell.update(cx, |shell, cx| {
            shell.run(Command::ViewLibrary, from, cx);
            shell.library_motion = None;
            shell.sidebar_fade = None;
        });
        draw(shell, cx);
    };
    library(&shell, "page", cx);
    watching(&shell, &host, cx);
    assert!(shell.read_with(cx, |shell, _| shell.library_open));
    library(&shell, "ui", cx);
    assert!(
        !host.take().contains(&"focus page".to_owned()),
        "the agent's page got it"
    );
    let root = cx.update(|window, cx| shell.read(cx).focus_handle.is_focused(window));
    assert!(root, "the field kept the UI's keyboard");
}

#[gpui::test]
fn a_press_on_the_crash_card_of_the_agents_page_reloads_it(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    watching(&shell, &host, cx);
    shell.update(cx, |shell, cx| {
        shell.set_agent_status(
            vec![Status {
                agent: "task-1".into(),
                name: "Claude".into(),
                space: 3,
                doing: "Typed · flights.example".into(),
                held: Vec::new(),
            }],
            cx,
        );
        shell.agent_acted("task-1".into(), 30, cx);
        shell.set_page(
            30,
            Page {
                url: "https://flights.example/".into(),
                trouble: crate::shell::Trouble::Crashed,
                ..Page::default()
            },
            cx,
        );
    });
    cx.run_until_parked();
    shell.update(cx, |shell, cx| {
        shell.crash_reload_drawn.set(None);
        cx.notify();
    });
    cx.run_until_parked();
    host.take();
    let reload = shell
        .read_with(cx, |shell, _| shell.crash_reload_drawn.get())
        .expect("the watched page that died shows the card's Reload");
    let place = shell.read_with(cx, |shell, _| watched(shell.page_frame(shell.viewport).0));
    assert!(
        place.contains(&reload.center()),
        "{reload:?} is in the page's place {place:?}"
    );
    cx.simulate_click(reload.center(), gpui::Modifiers::none());
    assert_eq!(host.take(), ["focus page", "reload 30"]);
}

#[gpui::test]
fn an_agents_split_never_shows_its_pages_dialogs(cx: &mut TestAppContext) {
    use crate::shell::{DialogKind, PageDialog, Split};
    let (shell, host, cx) = shell_with_task(cx);
    shell.update(cx, |shell, cx| {
        let split = Split {
            tabs: vec![30, 31],
            ..Default::default()
        };
        shell.set_tabs(
            3,
            Vec::new(),
            vec![30, 31],
            vec![split],
            Folders::default(),
            cx,
        );
    });
    watching(&shell, &host, cx);
    let alert = |id| PageDialog {
        id,
        kind: DialogKind::Alert,
        title: "example.org says".into(),
        message: "Hello".into(),
        text: "".into(),
        accept: "OK".into(),
        cancel: "".into(),
        check: "".into(),
        username: "".into(),
        password: "".into(),
    };
    for tab in [30, 31] {
        shell.update(cx, |shell, cx| {
            shell.set_page_dialog(tab, Some(alert(tab)), cx)
        });
        draw(&shell, cx);
    }
    let shown: Vec<String> = (host.take().into_iter())
        .filter(|call| call.starts_with("page dialog ") && call != "page dialog none")
        .collect();
    assert!(shown.is_empty(), "{shown:?}");
}

fn watching_tile(
    shell: &Entity<Shell>,
    host: &Rc<Recorder>,
    cx: &mut VisualTestContext,
) -> Rc<LiveTiles> {
    still(cx);
    host.shows_tiles.set(Some(true));
    let tiles = LiveTiles::new(host.clone());
    let view = conversation(cx);
    shell.update(cx, |shell, cx| {
        shell.open_task(3, view, cx);
        shell.set_agent_status(at_work(Vec::new()), cx);
        shell.agent_acted("task-1".into(), 30, cx);
    });
    let thumb = Bounds::new(point(px(400.), px(300.)), size(px(160.), px(100.)));
    assert!(shell.update(cx, |shell, cx| {
        shell.watch_task_page_from(30, thumb, None, false, Some(tiles.clone()), cx)
    }));
    draw(shell, cx);
    tiles
}

fn at_work(held: Vec<(u64, SharedString)>) -> Vec<Status> {
    vec![Status {
        agent: "task-1".into(),
        name: "Claude".into(),
        space: 3,
        doing: "Typed · flights.example".into(),
        held,
    }]
}

fn tile_place(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Bounds<Pixels> {
    shell.read_with(cx, |shell, _| {
        let (card, _) = shell.page_frame(shell.viewport);
        watched(shell.page_part(card))
    })
}

fn tile_line(at: Bounds<Pixels>) -> String {
    format!(
        "tile 30 at {} {} {} {} radius",
        f32::from(at.origin.x),
        f32::from(at.origin.y),
        f32::from(at.size.width),
        f32::from(at.size.height)
    )
}

fn page_untouched(asked: &[String]) {
    for line in asked {
        assert!(
            !["select 30", "select 31", "show space 3"].contains(&line.as_str()),
            "{asked:?}"
        );
    }
}

#[gpui::test]
fn a_watched_page_is_its_tile_grown_to_the_area(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    watching_tile(&shell, &host, cx);
    let asked = host.take();
    let thumb = Bounds::new(point(px(400.), px(300.)), size(px(160.), px(100.)));
    let from = crate::shell::live_tiles::page_in(thumb);
    let tiles: Vec<_> = (asked.iter())
        .filter(|line| line.starts_with("tile"))
        .collect();
    assert!(tiles[0].starts_with(&tile_line(from)), "{asked:?}");
    let place = tile_place(&shell, cx);
    assert!(
        asked.iter().any(|line| line.starts_with(&tile_line(place))),
        "{asked:?}"
    );
    page_untouched(&asked);
    let (card, _) = shell.read_with(cx, |shell, _| shell.page_frame(shell.viewport));
    assert_eq!(place, split(card).0);
    assert!(
        !asked.iter().any(|line| line.starts_with("agent page size")),
        "watching told the core another size: {asked:?}"
    );
}

fn in_split(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    let split = crate::shell::Split {
        tabs: vec![30, 31],
        ..Default::default()
    };
    shell.update(cx, |shell, cx| {
        shell.set_tabs(
            3,
            Vec::new(),
            vec![30, 31],
            vec![split],
            Folders::default(),
            cx,
        )
    });
}

fn split_places(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<Bounds<Pixels>> {
    let place = tile_place(shell, cx);
    crate::shell::panes::pane_frames(place, 2, false, &[])
}

fn tile_at(tab: u64, at: Bounds<Pixels>) -> String {
    format!(
        "tile {tab} at {} {} {} {} radius",
        f32::from(at.origin.x),
        f32::from(at.origin.y),
        f32::from(at.size.width),
        f32::from(at.size.height)
    )
}

#[gpui::test]
fn a_watched_page_in_a_split_shows_the_split_each_page_its_own_tile(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    in_split(&shell, cx);
    watching_tile(&shell, &host, cx);
    let asked = host.take();
    let places = split_places(&shell, cx);
    assert!(places[0].right() < places[1].left(), "{places:?}");
    for (tab, at) in [(30, places[0]), (31, places[1])] {
        assert!(
            asked.iter().any(|line| line.starts_with(&tile_at(tab, at))),
            "tab {tab} isn't a tile where the split puts it, {at:?}: {asked:?}"
        );
    }
    page_untouched(&asked);
    assert!(host.tiles_taking_wheel.borrow().contains(&31));

    host.take();
    cx.simulate_click(places[1].center(), gpui::Modifiers::none());
    assert_eq!(host.take(), ["focus page"], "the page beside took no click");
}

#[gpui::test]
fn a_split_taken_over_ends_each_of_its_tiles(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    in_split(&shell, cx);
    watching_tile(&shell, &host, cx);
    host.take();
    let pane = split_places(&shell, cx)[0].center();
    cx.simulate_click(pane, gpui::Modifiers::none());
    assert_eq!(host.take(), ["focus page"]);
    shell.update(cx, |shell, cx| {
        shell.set_agent_status(at_work(vec![(31, "Sign in".into())]), cx)
    });
    shell.update(cx, |shell, _| shell.age_watch_press());
    draw(&shell, cx);
    let asked = host.take();
    for line in ["end tile 30", "end tile 31", "select 31"] {
        assert!(asked.contains(&line.to_string()), "{line}: {asked:?}");
    }
    assert!(host.tiles_taking_wheel.borrow().is_empty());
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.watch_tile_shown()),
        None
    );
}

#[gpui::test]
fn a_page_leaving_the_watched_split_leaves_the_area(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    in_split(&shell, cx);
    watching_tile(&shell, &host, cx);
    host.take();
    shell.update(cx, |shell, cx| {
        shell.set_tabs(
            3,
            Vec::new(),
            vec![30, 31],
            Vec::new(),
            Folders::default(),
            cx,
        )
    });
    draw(&shell, cx);
    let asked = host.take();
    assert!(asked.contains(&"end tile 31".to_string()), "{asked:?}");
    let place = tile_place(&shell, cx);
    assert!(
        asked
            .iter()
            .any(|line| line.starts_with(&tile_at(30, place))),
        "{asked:?}"
    );
    page_untouched(&asked);
}

#[gpui::test]
fn a_watched_page_takes_the_wheel_until_it_is_taken_over(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    watching_tile(&shell, &host, cx);
    let asked = host.take();
    assert!(
        asked.iter().any(|line| line.starts_with("tile 30 ")),
        "{asked:?}"
    );
    assert!(host.tiles_taking_wheel.borrow().contains(&30));

    let place = tile_place(&shell, cx);
    cx.simulate_click(place.center(), gpui::Modifiers::none());
    shell.update(cx, |shell, cx| {
        shell.set_agent_status(at_work(vec![(30, "".into())]), cx)
    });
    shell.update(cx, |shell, _| shell.age_watch_press());
    draw(&shell, cx);
    assert!(host.take().contains(&"end tile 30".to_string()));
    assert!(host.tiles_taking_wheel.borrow().is_empty());
}

#[gpui::test]
fn a_resize_moves_only_the_tile(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    watching_tile(&shell, &host, cx);
    host.take();
    cx.simulate_resize(size(px(1000.), px(640.)));
    draw(&shell, cx);
    let asked = host.take();
    let place = tile_place(&shell, cx);
    assert!(
        asked.iter().any(|line| line.starts_with(&tile_line(place))),
        "{asked:?}"
    );
    page_untouched(&asked);
    assert!(
        !asked.iter().any(|line| line.starts_with("end tile")),
        "{asked:?}"
    );
}

#[gpui::test]
fn a_page_in_its_tile_is_logged_where_the_tile_is_once_in_place(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    watching_tile(&shell, &host, cx);
    cx.simulate_resize(size(px(1000.), px(640.)));
    draw(&shell, cx);
    let place = tile_place(&shell, cx);
    let logged =
        |cx: &mut VisualTestContext| shell.read_with(cx, |shell, _| shell.task_page_at.get());
    assert_eq!(logged(cx), Some(place));

    cx.update(|_, cx| cx.set_reduce_motion(false));
    set_zoom(
        &shell,
        cx,
        Zoom::Out(Instant::now() + Duration::from_secs(60)),
    );
    shell.update(cx, |shell, _| shell.task_page_at.set(None));
    draw(&shell, cx);
    assert_eq!(logged(cx), None, "logged on its way out of its picture");
    set_zoom(&shell, cx, Zoom::Rest);
    draw(&shell, cx);
    assert_eq!(logged(cx), Some(place));

    host.take();
    cx.simulate_click(place.center(), gpui::Modifiers::none());
    assert_eq!(host.take(), ["focus page"]);
}

#[gpui::test]
fn a_press_on_the_tile_uses_its_page_and_leaves_it_in_its_tile(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    watching_tile(&shell, &host, cx);
    host.take();
    let place = tile_place(&shell, cx);
    cx.simulate_click(place.center(), gpui::Modifiers::none());
    assert_eq!(host.take(), ["focus page"]);
    draw(&shell, cx);
    shell.update(cx, |shell, _| shell.age_watch_press());
    draw(&shell, cx);
    let asked = host.take();
    assert!(!asked.contains(&"end tile 30".to_string()), "{asked:?}");
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.watch_tile_shown()),
        Some(30)
    );
}

#[gpui::test]
fn a_watched_tiles_page_that_died_shows_its_card_where_the_tile_is(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    watching_tile(&shell, &host, cx);
    let page = |trouble| Page {
        url: "https://flights.example/".into(),
        trouble,
        ..Page::default()
    };
    let reload_drawn = |cx: &mut VisualTestContext| {
        shell.update(cx, |shell, _| shell.crash_reload_drawn.set(None));
        draw(&shell, cx);
        shell.read_with(cx, |shell, _| shell.crash_reload_drawn.get())
    };
    assert_eq!(reload_drawn(cx), None, "no card while the page is fine");

    shell.update(cx, |shell, cx| {
        shell.set_page(30, page(crate::shell::Trouble::Crashed), cx)
    });
    cx.run_until_parked();
    let reload =
        reload_drawn(cx).expect("the watched tile's page that died shows the card's Reload");
    let place = tile_place(&shell, cx);
    assert!(
        place.contains(&reload.center()),
        "{reload:?} is where the tile is, {place:?}"
    );
    let asked = host.take();
    page_untouched(&asked);
    assert!(!asked.contains(&"end tile 30".to_string()), "{asked:?}");

    cx.simulate_click(reload.center(), gpui::Modifiers::none());
    assert_eq!(host.take(), ["focus page", "reload 30"]);
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.watch_tile_shown()),
        Some(30),
        "a tile still, as its page loads again"
    );

    shell.update(cx, |shell, cx| {
        shell.set_page(30, page(crate::shell::Trouble::Fine), cx)
    });
    cx.run_until_parked();
    assert_eq!(reload_drawn(cx), None, "no card once the page is fine");
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.watch_tile_shown()),
        Some(30)
    );
}

#[gpui::test]
fn a_click_on_the_conversation_while_the_tile_goes_back_reaches_it(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    host.shows_tiles.set(Some(true));
    let tiles = LiveTiles::new(host.clone());
    let clicks = Rc::new(std::cell::Cell::new(0));
    let pictures = clicks.clone();
    let view: AnyView = cx.update(|_, cx| cx.new(|_| Pictures(pictures)).into());
    shell.update(cx, |shell, cx| {
        shell.open_task(3, view, cx);
        shell.set_agent_status(at_work(Vec::new()), cx);
        shell.agent_acted("task-1".into(), 30, cx);
    });
    let thumb = Bounds::new(point(px(400.), px(300.)), size(px(160.), px(100.)));
    assert!(shell.update(cx, |shell, cx| {
        shell.watch_task_page_from(30, thumb, None, false, Some(tiles), cx)
    }));
    set_zoom(
        &shell,
        cx,
        Zoom::Out(Instant::now() - Duration::from_secs(1)),
    );
    draw(&shell, cx);
    let place = tile_place(&shell, cx);
    shell.update(cx, |shell, _| shell.hold_task_page_going_back());
    draw(&shell, cx);
    host.take();
    cx.simulate_click(place.center(), gpui::Modifiers::none());
    assert_eq!(clicks.get(), 1, "the click on the conversation was lost");
    let asked = host.take();
    assert!(
        !asked.iter().any(|line| line.starts_with("take over")),
        "{asked:?}"
    );
}

#[gpui::test]
fn a_handoff_while_a_tile_is_watched_asks_no_focus_page(cx: &mut TestAppContext) {
    for why in ["Sign in to continue", ""] {
        let (shell, host, cx) = shell_with_task(cx);
        watching_tile(&shell, &host, cx);
        host.take();
        let keyboard = |asked: &[String]| {
            (asked.iter()).any(|line| line.starts_with("focus page") || line == "focus ui")
        };
        let status = at_work(vec![(30, why.into())]);
        shell.update(cx, |shell, cx| shell.set_agent_status(status, cx));
        draw(&shell, cx);
        let asked = host.take();
        assert!(!keyboard(&asked), "{why:?}: {asked:?}");
        page_untouched(&asked);
        assert_eq!(
            shell.read_with(cx, |shell, _| shell.watch_tile_shown()),
            Some(30),
            "{why:?}: a tile still, in the ARM"
        );

        shell.update(cx, |shell, _| shell.age_watch_press());
        draw(&shell, cx);
        let asked = host.take();
        assert_eq!(
            asked[..2],
            ["end tile 30", "select 30"],
            "{why:?}: {asked:?}"
        );
        assert!(!keyboard(&asked), "{why:?}: {asked:?}");
        assert_eq!(
            shell.read_with(cx, |shell, _| shell.watch_tile_shown()),
            None
        );
    }
}

#[gpui::test]
fn a_page_handed_back_goes_back_live_into_its_picture(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    still(cx);
    host.shows_tiles.set(Some(true));
    let tiles = LiveTiles::new(host.clone());
    let view = conversation(cx);
    shell.update(cx, |shell, cx| {
        shell.open_task(3, view, cx);
        shell.set_agent_status(at_work(Vec::new()), cx);
        shell.agent_acted("task-1".into(), 30, cx);
    });
    let thumb = Bounds::new(point(px(400.), px(300.)), size(px(160.), px(100.)));
    assert!(shell.update(cx, |shell, cx| {
        shell.watch_task_page_from(30, thumb, None, false, Some(tiles.clone()), cx)
    }));
    draw(&shell, cx);
    shell.update(cx, |shell, cx| {
        shell.set_agent_status(at_work(vec![(30, "Sign in".into())]), cx)
    });
    draw(&shell, cx);
    shell.update(cx, |shell, _| shell.age_watch_press());
    draw(&shell, cx);
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.watch_tile_shown()),
        None
    );

    shell.update(cx, |shell, cx| {
        shell.set_agent_status(at_work(Vec::new()), cx)
    });
    draw(&shell, cx);
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.watch_tile_shown()),
        Some(30),
        "handed back, the page is its tile again"
    );
    host.take();
    crate::heard::listen();
    assert!(shell.update(cx, |shell, cx| shell.run_for_page(Command::Stop, cx)));
    draw(&shell, cx);
    let heard = crate::heard::take();
    assert!(
        heard.contains(&"browser: task tile 30 live".to_string()),
        "{heard:?}"
    );
    assert!(
        !host.take().contains(&"end tile 30".to_string()),
        "the tile went back into its picture without ending"
    );
    drop(tiles);
}

#[gpui::test]
fn a_page_ilo_opens_in_its_tile_or_the_window_leaves_the_keyboard(cx: &mut TestAppContext) {
    for handed in [false, true] {
        let (shell, host, cx) = shell_with_task(cx);
        still(cx);
        host.shows_tiles.set(Some(true));
        let tiles = LiveTiles::new(host.clone());
        let view = conversation(cx);
        let held = if handed {
            vec![(30, "Sign in".into())]
        } else {
            Vec::new()
        };
        shell.update(cx, |shell, cx| {
            shell.open_task(3, view, cx);
            shell.set_agent_status(at_work(held), cx);
        });
        draw(&shell, cx);
        host.take();
        let thumb = Bounds::new(point(px(400.), px(300.)), size(px(160.), px(100.)));
        assert!(shell.update(cx, |shell, cx| {
            shell.watch_task_page_from(30, thumb, None, true, Some(tiles), cx)
        }));
        if handed {
            core_shows_task(&shell, cx, 30);
        }
        draw(&shell, cx);
        let asked = host.take();
        assert!(
            !(asked.iter()).any(|call| call == "focus page" || call == "focus ui"),
            "handed {handed}: the page ilo opened moved the keyboard: {asked:?}"
        );
        assert_eq!(
            (asked.iter()).any(|call| call == "select 30"),
            handed,
            "handed {handed}: {asked:?}"
        );
        let live =
            |cx: &mut VisualTestContext| shell.read_with(cx, |shell, _| shell.task_page_live());
        assert_eq!(live(cx), (!handed).then_some(30), "handed {handed}");
        cx.executor()
            .advance_clock(std::time::Duration::from_secs_f32(ARM + 0.1));
        draw(&shell, cx);
        assert_eq!(
            live(cx),
            Some(30),
            "handed {handed}: not in place after ARM"
        );
        assert!(
            !(host.take().iter()).any(|call| call == "focus page" || call == "focus ui"),
            "handed {handed}: the page took the keyboard by itself once in place"
        );
    }
}

#[gpui::test]
fn a_held_page_opens_as_the_real_page(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    still(cx);
    host.shows_tiles.set(Some(true));
    let tiles = LiveTiles::new(host.clone());
    let view = conversation(cx);
    shell.update(cx, |shell, cx| {
        shell.open_task(3, view, cx);
        shell.set_agent_status(at_work(vec![(30, "".into())]), cx);
    });
    host.take();
    let thumb = Bounds::new(point(px(400.), px(300.)), size(px(160.), px(100.)));
    assert!(shell.update(cx, |shell, cx| {
        shell.watch_task_page_from(30, thumb, None, false, Some(tiles), cx)
    }));
    let asked = host.take();
    assert!(
        !asked.iter().any(|line| line.starts_with("tile")),
        "{asked:?}"
    );
    assert_eq!(asked[..2], ["select 30", "focus page"], "{asked:?}");
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.watch_tile_shown()),
        None
    );
}

#[gpui::test]
fn find_zoom_and_print_do_nothing_on_a_tile(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    watching_tile(&shell, &host, cx);
    host.take();
    for command in [
        Command::Find,
        Command::Print,
        Command::ActualSize,
        Command::ZoomIn,
        Command::ZoomOut,
    ] {
        shell.update(cx, |shell, cx| shell.run(command, "ui", cx));
    }
    draw(&shell, cx);
    assert_eq!(host.take(), Vec::<String>::new());
}

#[gpui::test]
fn the_hidden_sidebar_comes_out_over_a_tasks_view(cx: &mut TestAppContext) {
    let cases = [
        ("the conversation", false, false, false),
        ("a page in place", true, false, false),
        ("the conversation, narrow", false, true, false),
        ("a page in place, narrow", true, true, false),
        ("the conversation, full screen", false, false, true),
        ("a page in place, full screen", true, false, true),
    ];
    for (case, page, narrow, full_screen) in cases {
        let (shell, host, cx) = shell_with_task(cx);
        still(cx);
        if narrow {
            cx.simulate_resize(size(px(560.), px(600.)));
        }
        if full_screen {
            shell.update(cx, |shell, cx| shell.set_full_screen(true, cx));
        }
        match page {
            true => watching(&shell, &host, cx),
            false => {
                let view = conversation(cx);
                shell.update(cx, |shell, cx| shell.open_task(3, view, cx));
                draw(&shell, cx);
            }
        }
        let shown = shell.read_with(cx, |shell, _| shell.task_shown());
        assert_eq!(shown, Some((3, page.then_some(30))), "{case}");
        let toggle = |shell: &Entity<Shell>, cx: &mut VisualTestContext| {
            shell.update(cx, |shell, cx| shell.run(Command::ToggleSidebar, "key", cx));
            draw(shell, cx);
        };
        let revealed = |shell: &Entity<Shell>, cx: &mut VisualTestContext| {
            shell.read_with(cx, |shell, _| shell.revealed)
        };
        toggle(&shell, cx);
        assert!(
            shell.read_with(cx, |shell, _| shell.sidebar_hidden),
            "{case}: ⌘S didn't hide the sidebar"
        );

        shell.update(cx, |shell, cx| shell.option_tapped(cx));
        assert!(revealed(&shell, cx), "{case}: ⌥ brought no sidebar out");
        shell.update(cx, |shell, cx| shell.option_tapped(cx));
        assert!(!revealed(&shell, cx), "{case}: ⌥ again left it out");

        draw(&shell, cx);
        cx.simulate_mouse_move(point(px(1.), px(300.)), None, gpui::Modifiers::none());
        cx.simulate_mouse_move(point(px(1.), px(306.)), None, gpui::Modifiers::none());
        cx.executor().advance_clock(crate::shell::REVEAL_WAIT * 2);
        cx.run_until_parked();
        assert!(
            revealed(&shell, cx),
            "{case}: the edge brought no sidebar out"
        );

        toggle(&shell, cx);
        shell.read_with(cx, |shell, _| {
            assert!(!shell.sidebar_hidden, "{case}: ⌘S didn't dock the sidebar");
            assert!(!shell.reveal_shown(), "{case}: the reveal stayed out");
            assert_eq!(shell.task_shown(), shown, "{case}: the task's view went");
        });
    }
}

#[test]
fn the_panel_stands_between_the_sidebar_and_the_page() {
    use crate::tokens::shell::task_area::{BESIDE, BESIDE_GAP};
    let card = Bounds::new(point(px(240.), px(8.)), size(px(1000.), px(700.)));
    let (page, panel) = split(card);
    assert_eq!(
        panel.origin, card.origin,
        "the panel isn't at the card's left"
    );
    assert_eq!(panel.size.width, px(BESIDE));
    assert_eq!(panel.size.height, card.size.height);
    assert_eq!(
        page.left(),
        panel.right() + px(BESIDE_GAP),
        "the page isn't right of the panel"
    );
    assert_eq!(
        page.right(),
        card.right(),
        "the page doesn't reach the card's right"
    );
    assert_eq!(page.size.height, card.size.height);
}

#[test]
fn in_a_narrow_window_the_page_keeps_its_least_before_the_panel_gives_way() {
    use crate::tokens::shell::task_area::{BESIDE, BESIDE_GAP, BESIDE_LEAST, PAGE_LEAST};
    let widths = |card: f32| {
        let card = Bounds::new(point(px(240.), px(8.)), size(px(card), px(700.)));
        let (page, panel) = split(card);
        assert_eq!(
            page.right(),
            card.right(),
            "the page doesn't reach the card's right"
        );
        assert_eq!(page.left(), panel.right() + px(BESIDE_GAP));
        (f32::from(panel.size.width), f32::from(page.size.width))
    };
    let wide = BESIDE + BESIDE_GAP + PAGE_LEAST;
    let least = BESIDE_LEAST + BESIDE_GAP + PAGE_LEAST;
    for card in [wide, wide + 1., wide + 600.] {
        assert_eq!(
            widths(card).0,
            BESIDE,
            "the panel gave way at a card of {card}"
        );
    }
    for card in [wide - 1., (wide + least) / 2., least] {
        let (panel, page) = widths(card);
        assert_eq!(
            page, PAGE_LEAST,
            "the page gave way first at a card of {card}"
        );
        assert!(
            (BESIDE_LEAST..BESIDE).contains(&panel),
            "{panel} at a card of {card}"
        );
    }
    for card in [least - 1., least / 2., BESIDE_GAP + 1.] {
        let (panel, page) = widths(card);
        assert!(
            page < PAGE_LEAST && panel < BESIDE_LEAST,
            "{panel}, {page} at {card}"
        );
        let share = panel / (panel + page);
        assert!((share - BESIDE_LEAST / (BESIDE_LEAST + PAGE_LEAST)).abs() < 1e-4);
    }
    for edge in [wide, least] {
        let (a, b) = (widths(edge - 0.5), widths(edge + 0.5));
        assert!(
            (a.0 - b.0).abs() <= 1. && (a.1 - b.1).abs() <= 1.,
            "a jump at {edge}"
        );
    }
}

#[gpui::test]
fn the_panel_stands_on_another_page_at_once(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    watching(&shell, &host, cx);
    cx.update(|_, cx| cx.set_reduce_motion(false));
    draw(&shell, cx);
    host.take();
    assert!(!shell.update(cx, |shell, cx| shell.stand_on_task_page(10, None, None, cx)));
    assert!(host.take().is_empty(), "the user's own tab was selected");
    assert!(shell.update(cx, |shell, cx| shell.stand_on_task_page(31, None, None, cx)));
    assert!(
        host.take().contains(&"select 31".to_string()),
        "the core wasn't asked for tab 31"
    );
    assert_eq!(zoom(&shell, cx), Zoom::Rest, "it zoomed");
    core_shows_task(&shell, cx, 31);
    draw(&shell, cx);
    let (card, laid) = frames(&shell, cx);
    assert_eq!(laid, watched(split(card).0), "it isn't in the page's part");
}

#[gpui::test]
fn standing_on_a_threads_page_it_is_the_one_card_with_its_line_all_round(cx: &mut TestAppContext) {
    use crate::shell::PAGE_OUTLINES;
    let (shell, _, cx) = shell_with_task(cx);
    still(cx);
    let view = conversation(cx);
    shell.update(cx, |shell, cx| shell.open_task(3, view, cx));
    PAGE_OUTLINES.take();
    draw(&shell, cx);
    assert_eq!(
        PAGE_OUTLINES.take(),
        [],
        "the conversation has a card's line"
    );

    let thumb = Bounds::new(point(px(400.), px(300.)), size(px(160.), px(100.)));
    assert!(shell.update(cx, |shell, cx| {
        shell.watch_task_page(30, thumb, None, false, cx)
    }));
    core_shows_task(&shell, cx, 30);
    draw(&shell, cx);
    assert!(shell.read_with(cx, |shell, _| shell.task_standing()));
    PAGE_OUTLINES.take();
    draw(&shell, cx);
    let (card, _) = frames(&shell, cx);
    let (radius, ink) = shell.read_with(cx, |shell, _| {
        (shell.card_radius(), shell.page_outline_ink())
    });
    assert_eq!(
        PAGE_OUTLINES.take(),
        [(watched(split(card).0), radius, None, ink)],
        "the page isn't the one card with its line all round"
    );
}

#[gpui::test]
fn a_web_link_from_a_threads_page_opens_in_the_users_space(cx: &mut TestAppContext) {
    for standing in [false, true] {
        let (shell, host, cx) = shell_with_task(cx);
        watching(&shell, &host, cx);
        if !standing {
            set_zoom(&shell, cx, Zoom::In(Instant::now()));
        }
        assert_eq!(
            shell.read_with(cx, |shell, _| shell.task_standing()),
            standing
        );
        let pages = shell.read_with(cx, |shell, _| shell.task_tabs(3));
        assert_eq!(shell.read_with(cx, |shell, _| shell.space()), 1);
        host.take();
        host.shown.borrow_mut().clear();
        shell.update(cx, |shell, cx| {
            shell.open_link("https://elsewhere.example/a", cx)
        });
        let calls = host.take();
        assert!(
            !calls.iter().any(|call| call.starts_with("open behind")),
            "standing {standing}: it opened behind into the Space shown: {calls:?}"
        );
        assert!(
            shell.read_with(cx, |shell, _| shell.task_area.is_none()),
            "standing {standing}: the thread's area stayed"
        );
        assert_eq!(host.shown.borrow().as_slice(), [1], "standing {standing}");
        assert_eq!(
            host.opened_pages.borrow().as_slice(),
            ["https://elsewhere.example/a"]
        );
        assert_eq!(
            shell.read_with(cx, |shell, _| shell.task_tabs(3)),
            pages,
            "standing {standing}: the thread's pages changed"
        );
    }
}

#[gpui::test]
fn an_agents_page_takes_the_cards_size_while_a_page_is_full_screen(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    let said =
        |size: gpui::Size<Pixels>| format!("{}x{}", f32::from(size.width), f32::from(size.height));
    let card = |shell: &Entity<Shell>, cx: &mut VisualTestContext| {
        shell.read_with(cx, |shell, _| shell.page_frame(shell.viewport).0)
    };
    draw(&shell, cx);
    host.take();

    shell.update_in(cx, |shell, window, cx| {
        shell.set_page_fullscreen(true, window, cx)
    });
    draw(&shell, cx);
    let full = card(&shell, cx);
    assert_eq!(agent_page_sizes(&host.take()), [said(full.size)]);
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.agent_page_sized),
        Some(full.size)
    );

    shell.update_in(cx, |shell, window, cx| {
        shell.set_page_fullscreen(false, window, cx)
    });
    draw(&shell, cx);
    let back = card(&shell, cx);
    assert_ne!(back, full, "the card didn't come back from full screen");
    assert_eq!(agent_page_sizes(&host.take()), [said(split(back).0.size)]);
}

fn agent_page_sizes(calls: &[String]) -> Vec<String> {
    (calls.iter())
        .filter_map(|call| call.strip_prefix("agent page size "))
        .map(str::to_string)
        .collect()
}

#[gpui::test]
fn an_agents_page_is_made_at_the_size_a_watch_gives_it(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    let card = shell.read_with(cx, |shell, _| shell.page_frame(shell.viewport).0);
    let stage = split(card).0.size;
    let said =
        |size: gpui::Size<Pixels>| format!("{}x{}", f32::from(size.width), f32::from(size.height));
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.agent_page_sized),
        Some(stage),
        "the core wasn't told the stage's size before any watch"
    );

    still(cx);
    let view = conversation(cx);
    shell.update(cx, |shell, cx| shell.open_task(3, view, cx));
    let thumb = Bounds::new(point(px(400.), px(300.)), size(px(160.), px(100.)));
    assert!(shell.update(cx, |shell, cx| {
        shell.watch_task_page(30, thumb, None, false, cx)
    }));
    core_shows_task(&shell, cx, 30);
    draw(&shell, cx);
    let (_, laid) = frames(&shell, cx);
    assert_eq!(
        laid.size, stage,
        "the page watched isn't at the size it was made at"
    );
    assert_eq!(
        agent_page_sizes(&host.take()),
        Vec::<String>::new(),
        "watching told the core another size"
    );

    cx.simulate_resize(size(px(1300.), px(820.)));
    draw(&shell, cx);
    let card = shell.read_with(cx, |shell, _| shell.page_frame(shell.viewport).0);
    assert_eq!(
        agent_page_sizes(&host.take()),
        [said(split(card).0.size)],
        "the window's new size wasn't told once"
    );
}

#[gpui::test]
fn closing_the_watched_page_of_a_split_ends_and_gives_back_both_tiles(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    in_split(&shell, cx);
    let tiles = watching_tile(&shell, &host, cx);
    assert_eq!(tiles.lent(), [30, 31]);
    host.take();
    shell.update(cx, |shell, cx| {
        shell.set_tabs(3, Vec::new(), vec![31], Vec::new(), Folders::default(), cx)
    });
    draw(&shell, cx);
    let asked = host.take();
    for line in ["end tile 30", "end tile 31"] {
        assert!(asked.contains(&line.to_string()), "{line}: {asked:?}");
    }
    assert!(tiles.lent().is_empty(), "{:?}", tiles.lent());
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.watch_tile_shown()),
        None
    );
}

#[gpui::test]
fn standing_on_the_splits_other_page_keeps_both_tiles(cx: &mut TestAppContext) {
    let (shell, host, cx) = shell_with_task(cx);
    in_split(&shell, cx);
    let tiles = watching_tile(&shell, &host, cx);
    host.take();
    assert!(shell.update(cx, |shell, cx| {
        shell.stand_on_task_page(31, None, Some(tiles.clone()), cx)
    }));
    draw(&shell, cx);
    let asked = host.take();
    assert!(
        !asked.iter().any(|line| line.starts_with("end tile")),
        "{asked:?}"
    );
    page_untouched(&asked);
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.watch_tile_shown()),
        Some(31)
    );
    assert_eq!(tiles.lent(), [30, 31]);
    assert!(host.tiles_taking_wheel.borrow().contains(&30));
}

#[gpui::test]
fn a_split_page_shown_then_handed_off_gives_every_tile_back_on_the_way_out(
    cx: &mut TestAppContext,
) {
    let (shell, host, cx) = shell_with_task(cx);
    in_split(&shell, cx);
    let tiles = watching_tile(&shell, &host, cx);
    core_shows_task(&shell, cx, 31);
    draw(&shell, cx);
    shell.update(cx, |shell, cx| {
        shell.set_agent_status(at_work(vec![(30, "Sign in".into())]), cx)
    });
    draw(&shell, cx);
    shell.update(cx, |shell, _| shell.age_watch_press());
    draw(&shell, cx);
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.watch_tile_shown()),
        None,
        "the held page beside isn't put back in a tile"
    );
    assert_eq!(tiles.lent(), [30, 31]);
    assert!(shell.update(cx, |shell, cx| shell.run_for_page(Command::Stop, cx)));
    draw(&shell, cx);
    assert!(tiles.lent().is_empty(), "{:?}", tiles.lent());
}
