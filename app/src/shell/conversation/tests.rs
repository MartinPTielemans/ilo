use gpui::EntityInputHandler as _;
use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    Entity, Focusable, FontWeight, Modifiers, TestAppContext, VisualTestContext, WindowTextSystem,
    point, px,
};

use super::Fold;

use crate::agents::Status;
use crate::agents::task::ilo::{HelpersLimit, IloButton, IloKind, IloLine, LeftOut, NotGiven};
use crate::agents::task::{
    Card, Conversation, Dot, Line, Live, Opens, Trace, TraceItem, TraceStep, Word,
};
use crate::agents::tier::{Tier, Why};
use crate::command_bar::choices;
use crate::product::PRODUCT;
use crate::shell::MenuEntry;
use crate::shell::picture::PagePicture;
use crate::shell::{Command, Folders, Page, Shell, Trouble, recorder::Recorder};
use crate::text_input::TextInput;
use crate::tokens::shell::conversation::ilo::TEXT_LINE as ILO_TEXT_LINE;
use crate::tokens::shell::conversation::{INSET, SITE, SITE_GAP, STRETCH_GAP, TRACE_LINE};

fn lines_high(lines: f32) -> f32 {
    lines * TRACE_LINE + (lines - 1.) * STRETCH_GAP
}
use crate::tokens::shell::task_area::BESIDE;
use crate::tokens::text;
use crate::tooltip::text_width;

pub(super) fn card() -> Card {
    Card {
        kept_picture: None,
        agent: "task-1".into(),
        home: 1,
        space: 3,
        name: "Claude".into(),
        replies: true,
        title: "Flight to Lisbon".into(),
        unnamed: false,
        status: "Searching flights".into(),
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
    }
}

pub(super) fn step(key: usize, title: &str, running: bool) -> TraceStep {
    TraceStep {
        kind: Default::default(),
        key,
        glyph: "icons/globe.svg",
        title: title.to_string().into(),
        description: "".into(),
        running,
        failed: false,
        opens: Opens::Nothing,
        skill: None,
        under: "".into(),
        page: None,
        says: "".into(),
    }
}

pub(super) fn conversation(steps: usize) -> Conversation {
    let items = (0..steps)
        .map(|key| TraceItem::Step(step(key, "Opened skyscanner.net", key + 1 == steps)))
        .collect();
    Conversation {
        agent: "task-1".into(),
        name: "Claude".into(),
        title: "Flight to Lisbon".into(),
        about: format!("{PRODUCT} · Haiku · Working").into(),
        asked: "a flight to Lisbon next Friday".into(),
        asked_images: Vec::new(),
        page: None,
        chips: Vec::new(),
        lines: vec![Line::Trace(Trace {
            key: 0,
            running: true,
            took: None,
            started: None,
            items,
        })],
        tabs: vec![(30, "skyscanner.net".into())],
        on: Some(30),
        handed: Vec::new(),
        stoppable: true,
        live: Default::default(),
        open: None,
        answers: Vec::new(),
        writing: false,
        tier: Default::default(),
        finished: Vec::new(),
        folder: None,
        files: Vec::new(),
        adds_files: false,
        images_in: true,
        model: None,
        effort: None,
        queued: Vec::new(),
    }
}

fn picture_request(shell: &Entity<Shell>, tab: u64, cx: &mut VisualTestContext) -> u64 {
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    view.read_with(cx, |view, _| {
        let held = view.pictures.iter().find(|(each, ..)| *each == tab);
        held.map(|(_, request, _)| *request)
            .expect("the view asked for no picture of the tab")
    })
}

pub(super) fn shown(
    cx: &mut TestAppContext,
) -> (Entity<Shell>, Rc<Recorder>, &mut VisualTestContext) {
    shown_with(card(), cx)
}

fn shown_with(
    card: Card,
    cx: &mut TestAppContext,
) -> (Entity<Shell>, Rc<Recorder>, &mut VisualTestContext) {
    let agent = card.agent.clone();
    cx.update(|cx| {
        crate::shell::commands::bind_keys(cx);
        crate::text_input::bind_keys(cx);
    });
    let host = Rc::new(Recorder::default());
    host.space_agents.borrow_mut().insert(3, agent.clone());
    let browser = host.clone();
    let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
    cx.update(|window, cx| {
        window.activate_window();
        cx.set_reduce_motion(true);
    });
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
                    3,
                    "Flight to Lisbon".into(),
                    None,
                    0,
                    "".into(),
                    "Claude".into(),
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
        shell.set_tabs(3, Vec::new(), vec![30], Vec::new(), Folders::default(), cx);
        shell.set_space(1, cx);
        shell.set_selected(10, cx);
        shell.set_task_cards(vec![card], cx);
        shell.slides.clear();
    });
    cx.run_until_parked();
    let plate = shell
        .read_with(cx, |shell, _| shell.task_plate_drawn(&agent))
        .expect("the task's plate");
    host.take();
    cx.simulate_click(plate.center(), Modifiers::none());
    cx.run_until_parked();
    (shell, host, cx)
}

#[gpui::test]
fn the_agents_send_a_shown_conversation_made_before_its_shell_changes(cx: &mut TestAppContext) {
    let (shell, host, cx) = shown(cx);
    host.take();
    let weak = shell.downgrade();
    cx.update(|_, cx| {
        let reads = weak.clone();
        let made = move |agent: &str, cx: &gpui::App| {
            reads.upgrade()?.read(cx).talk_agent()?;
            (agent == "task-1").then(|| conversation(1))
        };
        super::super::send_agents(
            Vec::new(),
            vec![card()],
            Vec::new(),
            Vec::new(),
            made,
            &[weak.clone()],
            cx,
        );
    });
    assert!(
        host.take().contains(&"task picture 30".to_string()),
        "the conversation wasn't sent"
    );
}

fn kept_card_shown(
    cx: &mut TestAppContext,
) -> (Entity<Shell>, Rc<Recorder>, &mut VisualTestContext) {
    let card = Card {
        last_tab: Some(30),
        pages: vec![30],
        ..card()
    };
    let (shell, host, cx) = shown_with(card, cx);
    host.keeps.borrow_mut().insert(30);
    (shell, host, cx)
}

#[gpui::test]
fn the_agents_send_a_conversation_whose_pictures_are_judged_before_its_shell_changes(
    cx: &mut TestAppContext,
) {
    let (shell, host, cx) = kept_card_shown(cx);
    host.reads_shell(shell.downgrade());
    host.take();
    let weak = shell.downgrade();
    cx.update(|_, cx| {
        let made = |agent: &str, _: &gpui::App| (agent == "task-1").then(|| conversation(1));
        super::super::send_agents(
            Vec::new(),
            vec![card()],
            Vec::new(),
            Vec::new(),
            made,
            &[weak.clone()],
            cx,
        );
    });
    assert!(
        host.take().contains(&"task picture 30".to_string()),
        "the conversation wasn't sent"
    );
}

#[gpui::test]
fn a_picture_that_comes_is_judged_for_its_card_without_reading_the_shell(cx: &mut TestAppContext) {
    let (shell, host, cx) = kept_card_shown(cx);
    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(conversation(1)), cx)
    });
    let request = picture_request(&shell, 30, cx);
    host.reads_shell(shell.downgrade());
    shell.update(cx, |shell, cx| {
        let picture = PagePicture::from_bgra(vec![255; 4 * 4], 2, 2);
        shell.page_pictured(request, picture, cx)
    });
    assert_eq!(
        host.card_pictures.borrow_mut().pop(),
        Some(("task-1".into(), 30, true))
    );
}

#[gpui::test]
fn pictures_taken_again_are_judged_for_the_card_without_reading_the_shell(cx: &mut TestAppContext) {
    let (shell, host, cx) = kept_card_shown(cx);
    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(conversation(1)), cx)
    });
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    view.update(cx, |view, _| view.stale = true);
    host.reads_shell(shell.downgrade());
    host.take();
    shell.update(cx, |shell, cx| shell.retake_talk_pictures(cx));
    assert!(
        host.take().contains(&"task picture 30".to_string()),
        "the pictures weren't taken again"
    );
}

#[gpui::test]
fn a_needs_notification_opens_its_task(cx: &mut TestAppContext) {
    let (shell, host, cx) = shown(cx);
    shell.update(cx, |shell, cx| shell.close_task(cx));
    assert_eq!(shell.read_with(cx, |shell, _| shell.task_shown()), None);
    host.take();

    let host_needs = Rc::new(NoNeeds);
    cx.update(|_, cx| crate::needs_you::open(host_needs, cx));
    let mut waits = card();
    waits.dot = Dot::Waiting;
    waits.status = "Which seat?".into();
    let when = crate::needs_you::Notify::Away;
    cx.update(|_, cx| crate::needs_you::follow(&[waits], when, cx));
    let agent = cx
        .update(|_, cx| crate::needs_you::clicked(1, cx))
        .expect("its task");
    for _ in 0..2 {
        shell.update(cx, |shell, cx| shell.show_needed_task(agent.clone(), cx));
        cx.run_until_parked();
        assert_eq!(
            shell.read_with(cx, |shell, _| shell.task_shown()),
            Some((3, None))
        );
    }
    assert_eq!(
        host.take()
            .iter()
            .filter(|asked| *asked == "show task task-1")
            .count(),
        1
    );
}

struct NoNeeds;

impl crate::needs_you::Host for NoNeeds {
    fn badge(&self, _: usize) {}
    fn active(&self) -> bool {
        false
    }
    fn key_space(&self, _: &gpui::App) -> Option<u64> {
        None
    }
    fn notify(&self, _: u64, _: &str, _: &str) {}
}

#[gpui::test]
fn the_card_shows_its_conversation(cx: &mut TestAppContext) {
    let (shell, host, cx) = shown(cx);
    assert!(host.take().contains(&"show task task-1".to_string()));
    shell.read_with(cx, |shell, _| {
        assert_eq!(shell.talk_agent().as_deref(), Some("task-1"));
        assert_eq!(shell.task_shown(), Some((3, None)));
    });

    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(conversation(1)), cx)
    });
    assert_eq!(host.take(), ["task picture 30"]);
    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(conversation(1)), cx)
    });
    assert!(
        host.take().is_empty(),
        "pictured again with nothing changed"
    );
    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(conversation(2)), cx)
    });
    assert_eq!(host.take(), ["task picture 30"]);

    cx.simulate_input("Ryanair");
    cx.simulate_keystrokes("enter");
    assert!(
        host.take()
            .contains(&r#"task task-1 Reply("Ryanair")"#.to_string())
    );
    assert!(shell.update(cx, |shell, cx| shell.run_agent_key("cmd-.", cx)));
    assert!(host.take().contains(&"task task-1 Stop".to_string()));
}

#[gpui::test]
fn return_committing_japanese_in_the_reply_field_sends_nothing(cx: &mut TestAppContext) {
    let (shell, host, cx) = shown(cx);
    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(conversation(1)), cx)
    });
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let reply = view.read_with(cx, |view, _| view.reply.clone());
    host.take();
    cx.update(|window, cx| {
        reply.update(cx, |input, cx| {
            input.replace_and_mark_text_in_range(None, "にほんご", None, window, cx)
        })
    });
    assert!(reply.read_with(cx, |input, _| input.composing()));
    cx.simulate_keystrokes("enter");
    let calls = host.take();
    assert!(
        !calls.iter().any(|call| call.contains("Reply")),
        "↩ while composing sent: {calls:?}"
    );
    cx.update(|window, cx| {
        reply.update(cx, |input, cx| {
            input.replace_text_in_range(None, "日本語", window, cx)
        })
    });
    assert!(!reply.read_with(cx, |input, _| input.composing()));
    cx.simulate_keystrokes("enter");
    assert!(
        host.take()
            .contains(&r#"task task-1 Reply("日本語")"#.to_string())
    );
}

#[gpui::test]
fn a_sessions_conversation_has_no_reply_field(cx: &mut TestAppContext) {
    let session = Card {
        agent: "session-1".into(),
        name: "Claude Code".into(),
        title: "Claude Code".into(),
        replies: false,
        ..card()
    };
    let (shell, host, cx) = shown_with(session, cx);
    let talk = Conversation {
        agent: "session-1".into(),
        name: "Claude Code".into(),
        title: "Claude Code".into(),
        about: "Working".into(),
        asked: "".into(),
        lines: vec![
            Line::Step(step(0, "Read the page", false)),
            Line::Step(step(1, "Clicking “Tickets”", true)),
        ],
        ..conversation(0)
    };
    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    for _ in 0..2 {
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
    }
    let (reply, window) = cx.update(|window, cx| {
        let reply = view.read(cx).reply.focus_handle(cx).is_focused(window);
        (reply, shell.read(cx).focus_handle.is_focused(window))
    });
    assert!(!reply && window, "the keyboard isn't the window's");
    assert!(
        view.read_with(cx, |view, _| view.moving(false)),
        "the step under way doesn't shimmer"
    );
    host.take();
    cx.simulate_input("Ryanair");
    cx.simulate_keystrokes("enter");
    assert!(
        !host.take().iter().any(|line| line.contains("Reply")),
        "a reply went to a session"
    );
    assert!(shell.update(cx, |shell, cx| shell.run_agent_key("cmd-.", cx)));
    assert!(host.take().contains(&"task session-1 Stop".to_string()));
}

#[gpui::test]
fn escape_and_command_w_leave_and_only_command_period_stops(cx: &mut TestAppContext) {
    let (shell, host, cx) = shown(cx);
    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(conversation(1)), cx)
    });
    host.take();
    cx.simulate_keystrokes("escape");
    assert!(
        !host.take().iter().any(|line| line.starts_with("task ")),
        "Esc stopped it"
    );
    shell.read_with(cx, |shell, _| {
        assert_eq!(shell.talk_agent(), None);
        assert_eq!(shell.task_shown(), None);
    });

    shell.update(cx, |shell, cx| shell.show_task("task-1".into(), cx));
    shell.read_with(cx, |shell, _| {
        assert_eq!(shell.talk_agent().as_deref(), Some("task-1"))
    });
    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(conversation(1)), cx)
    });
    assert!(
        host.take().contains(&"task picture 30".to_string()),
        "pictured again"
    );
    for from in ["ui", "page"] {
        shell.update(cx, |shell, cx| shell.show_task("task-1".into(), cx));
        shell.update(cx, |shell, cx| {
            shell.set_conversation(Some(conversation(1)), cx)
        });
        host.take();
        shell.update(cx, |shell, cx| shell.run(Command::CloseTab, from, cx));
        let lines = host.take();
        assert!(
            !lines.iter().any(|line| line.starts_with("task task-1")),
            "⌘W from the {from} stopped or put away the thread: {lines:?}"
        );
        shell.read_with(cx, |shell, _| {
            assert_eq!(shell.talk_agent(), None, "⌘W from the {from} didn't leave");
            assert!(
                shell.task_cards.iter().any(|card| card.agent == "task-1"),
                "its card left the list"
            );
        });
    }
    for page in [false, true] {
        shell.update(cx, |shell, cx| {
            if shell.talk_agent().is_none() {
                shell.show_task("task-1".into(), cx)
            }
        });
        shell.update(cx, |shell, cx| {
            shell.set_conversation(Some(conversation(1)), cx)
        });
        host.take();
        let stopped = shell.update(cx, |shell, cx| match page {
            true => shell.run_agent_page_key("cmd-.", cx),
            false => shell.run_agent_key("cmd-.", cx),
        });
        assert!(stopped, "⌘. with the page focused: {page}");
        assert!(host.take().contains(&"task task-1 Stop".to_string()));
    }
}

#[gpui::test]
fn two_pages_stand_in_the_rail_beside_the_conversation(cx: &mut TestAppContext) {
    let (shell, host, cx) = shown(cx);
    let mut talk = conversation(1);
    talk.tabs = vec![
        (30, "tickets.example".into()),
        (31, "seatmap.example".into()),
    ];
    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
    shell.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let tiles: Vec<u64> = view.read_with(cx, |view, _| {
        view.drawn.borrow().iter().map(|(tab, _)| *tab).collect()
    });
    assert_eq!(tiles, [30, 31]);
    let (_, at) = view.read_with(cx, |view, _| view.drawn.borrow()[0]);
    host.take();
    cx.simulate_click(at.center(), Modifiers::none());
    let lines = host.take();
    assert!(lines.contains(&"select 30".to_string()), "{lines:?}");
    assert!(
        !lines.iter().any(|line| line.starts_with("focus page")),
        "a tile's click focused its page: {lines:?}"
    );
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.task_shown()),
        Some((3, Some(30)))
    );

    cx.simulate_keystrokes("escape");
    shell.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.task_shown()),
        Some((3, None))
    );
    let reply = view.read_with(cx, |view, cx| view.reply.focus_handle(cx));
    assert!(
        cx.update(|window, _| reply.is_focused(window)),
        "the reply field hasn't the keys back after Esc"
    );
    shell.update(cx, |shell, cx| shell.task_step_back(cx));
    assert_eq!(shell.read_with(cx, |shell, _| shell.task_shown()), None);
}

#[gpui::test]
fn a_tiles_menu_keeps_its_page_as_the_users(cx: &mut TestAppContext) {
    let (shell, host, cx) = shown(cx);
    let mut talk = conversation(1);
    talk.tabs = vec![
        (30, "tickets.example".into()),
        (31, "seatmap.example".into()),
    ];
    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
    shell.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    use crate::tokens::shell::SPACE_MORE;
    use crate::tokens::shell::task::{RAIL_HEAD, RAIL_HEAD_X};
    let keep = super::KEEP_AS_MY_TAB;
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let pictures = view.read_with(cx, |view, _| view.drawn.borrow().clone());
    let picture = pictures[0].1;
    let more = point(
        picture.right() - px(RAIL_HEAD_X + SPACE_MORE / 2.),
        picture.top() - px(RAIL_HEAD / 2.),
    );
    host.take();
    cx.simulate_click(more, Modifiers::none());
    let items = host.menus.borrow().last().cloned().expect("a menu");
    assert_eq!(items, [(keep.into(), true)]);
    cx.update(|_, cx| host.choose(keep, cx));
    let lines = host.take();
    assert!(
        lines.contains(&"task task-1 KeepAsMyTab(30)".to_string()),
        "{lines:?}"
    );
    assert!(!lines.contains(&"select 30".to_string()), "{lines:?}");

    let tile = pictures[1].1.center();
    cx.simulate_mouse_down(tile, gpui::MouseButton::Right, Modifiers::none());
    cx.simulate_mouse_up(tile, gpui::MouseButton::Right, Modifiers::none());
    cx.update(|_, cx| host.choose(keep, cx));
    let lines = host.take();
    assert!(
        lines.contains(&"task task-1 KeepAsMyTab(31)".to_string()),
        "{lines:?}"
    );
}

#[gpui::test]
fn a_kept_tabs_line_says_the_user_kept_it(_: &mut TestAppContext) {
    let head = super::ilo_head(
        &IloKind::KeptTab {
            title: "Seats".into(),
        },
        "Claude",
    );
    assert_eq!(
        head.said,
        format!("{PRODUCT} · You kept \u{201c}Seats\u{201d} as your tab")
    );
}

#[gpui::test]
fn one_view_at_every_width(cx: &mut TestAppContext) {
    use crate::tokens::shell::task::RAIL_BREAKPOINT;
    use gpui::size;
    let (shell, _, cx) = shown(cx);
    let mut talk = conversation(1);
    talk.tabs = vec![
        (30, "tickets.example".into()),
        (31, "seatmap.example".into()),
        (32, "stalls.example".into()),
    ];
    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let draw = |wide: f32, cx: &mut VisualTestContext| {
        cx.simulate_resize(size(px(wide), px(900.)));
        for _ in 0..2 {
            view.update(cx, |_, cx| cx.notify());
            cx.run_until_parked();
        }
        let tiles = view.read_with(cx, |view, _| view.drawn.borrow().clone());
        let area = view.read_with(cx, |view, _| view.drawn_at.get()).unwrap();
        let reply = view.read_with(cx, |view, _| view.reply_drawn.get());
        (tiles, area, reply)
    };
    let (tiles, area, reply) = draw(RAIL_BREAKPOINT + 600., cx);
    assert_eq!(tiles.len(), 3, "{tiles:?}");
    let reply = reply.expect("no reply field beside the rail");
    for pair in tiles.windows(2) {
        let (above, below) = (pair[0].1, pair[1].1);
        assert_eq!(above.origin.x, below.origin.x, "{tiles:?}");
        assert!(below.origin.y > above.origin.y, "{tiles:?}");
    }
    assert!(
        tiles[0].1.origin.x >= reply.right(),
        "the rail is over the column"
    );
    assert!(
        area.right() - tiles[0].1.right() < px(80.),
        "the rail isn't at the right edge"
    );

    let (tiles, _, reply) = draw(RAIL_BREAKPOINT - 100., cx);
    assert_eq!(tiles.len(), 3, "{tiles:?}");
    let reply = reply.expect("no reply field under the row");
    for pair in tiles.windows(2) {
        let (before, after) = (pair[0].1, pair[1].1);
        assert_eq!(before.origin.y, after.origin.y, "{tiles:?}");
        assert!(after.origin.x > before.origin.x, "{tiles:?}");
    }
    assert!(
        tiles[0].1.bottom() < reply.top(),
        "the row isn't over the reply field"
    );
}

#[test]
fn the_rail_goes_where_the_column_at_its_least_wouldnt_fit() {
    use crate::tokens::shell::conversation::{COLUMN, COLUMN_LEAST};
    use crate::tokens::shell::task::{RAIL_BREAKPOINT, RAIL_EDGE, RAIL_WIDTH};
    assert_eq!((COLUMN, COLUMN_LEAST, RAIL_WIDTH), (832., 520., 300.));
    assert_eq!(
        RAIL_BREAKPOINT,
        COLUMN_LEAST + 2. * INSET + RAIL_WIDTH + RAIL_EDGE
    );
}

fn stage_at(
    area: f32,
    pages: bool,
    cx: &mut TestAppContext,
) -> (
    gpui::Bounds<gpui::Pixels>,
    gpui::Bounds<gpui::Pixels>,
    Vec<(u64, gpui::Bounds<gpui::Pixels>)>,
) {
    let (shell, _, cx) = shown(cx);
    let mut talk = conversation(1);
    talk.tabs = match pages {
        true => vec![(30, "tickets.example".into()), (31, "seats.example".into())],
        false => Vec::new(),
    };
    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    stage_drawn(area, &shell, &view, cx)
}

fn stage_drawn(
    area: f32,
    shell: &Entity<Shell>,
    view: &Entity<super::TalkView>,
    cx: &mut VisualTestContext,
) -> (
    gpui::Bounds<gpui::Pixels>,
    gpui::Bounds<gpui::Pixels>,
    Vec<(u64, gpui::Bounds<gpui::Pixels>)>,
) {
    use gpui::size;
    let drawn = |wide: f32, cx: &mut VisualTestContext| {
        cx.simulate_resize(size(px(wide), px(900.)));
        for _ in 0..2 {
            redraw(shell, view, cx);
        }
        view.read_with(cx, |view, _| view.drawn_at.get())
            .expect("no area")
    };
    let beside = 2000. - f32::from(drawn(2000., cx).size.width);
    let at = drawn(area + beside, cx);
    assert_eq!(at.size.width, px(area), "the area");
    let column = (view.read_with(cx, |view, _| view.composer_drawn.get())).expect("no column");
    let tiles = view.read_with(cx, |view, _| view.drawn.borrow().clone());
    (at, column, tiles)
}

#[gpui::test]
fn the_column_keeps_its_width_in_the_middle_of_the_room_left_of_the_rail(cx: &mut TestAppContext) {
    use crate::tokens::shell::conversation::{COLUMN, COLUMN_LEAST};
    use crate::tokens::shell::task::{RAIL_BREAKPOINT, RAIL_EDGE, RAIL_WIDTH};
    for area in [1572., 1100., RAIL_BREAKPOINT, RAIL_BREAKPOINT - 1., 700.] {
        for pages in [false, true] {
            let (at, column, tiles) = stage_at(area, pages, cx);
            let beside = pages && area >= RAIL_BREAKPOINT;
            let room = area - if beside { RAIL_WIDTH + RAIL_EDGE } else { 0. };
            let wide = f32::from(column.size.width);
            let case = format!("area {area}, pages {pages}: column {column:?}");
            assert_eq!(wide, COLUMN.min(room - 2. * INSET), "{case}");
            assert!(wide <= COLUMN, "{case}");
            if beside {
                assert!(wide >= COLUMN_LEAST, "{case}");
            }
            let middle = f32::from(column.left()) + wide / 2.;
            let room_middle = f32::from(at.left()) + room / 2.;
            assert!((middle - room_middle).abs() < 0.5, "{case}");
            match (pages, beside) {
                (false, _) => assert!(tiles.is_empty(), "{case}: {tiles:?}"),
                (true, true) => {
                    for (_, tile) in &tiles {
                        assert_eq!(tile.size.width, px(RAIL_WIDTH), "{case}: {tiles:?}");
                        assert_eq!(at.right() - tile.right(), px(RAIL_EDGE), "{case}");
                    }
                }
                (true, false) => assert!(
                    tiles.iter().all(|(_, tile)| tile.bottom() < column.top()),
                    "{case}: {tiles:?}"
                ),
            }
        }
    }
}

#[gpui::test]
fn a_resize_moves_the_column_with_no_slide(cx: &mut TestAppContext) {
    use crate::tokens::shell::task::RAIL_BREAKPOINT;
    let (shell, _, cx) = shown(cx);
    cx.update(|_, cx| cx.set_reduce_motion(false));
    let mut talk = conversation(1);
    talk.tabs = vec![(30, "tickets.example".into())];
    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    for area in [1572., RAIL_BREAKPOINT - 100., 1100., 1572.] {
        stage_drawn(area, &shell, &view, cx);
        let slide = view.read_with(cx, |view, _| view.rail_slide.get());
        assert!(slide.is_none(), "a slide at {area}");
    }
}

#[gpui::test]
fn a_working_tasks_pages_all_say_working_where_each_is_read(cx: &mut TestAppContext) {
    let mut working = card();
    working.pages = vec![30, 31];
    working.page_steps = vec![(31, "Reading".into())];
    let (shell, _, cx) = shown_with(working, cx);
    cx.simulate_a11y_activation();
    let mut talk = conversation(1);
    talk.tabs = vec![(30, "tickets.example".into()), (31, "seats.example".into())];
    shell.update(cx, |shell, cx| {
        let folders = Folders::default();
        shell.set_tabs(3, Vec::new(), vec![30, 31], Vec::new(), folders, cx);
        for (tab, url) in [
            (30, "https://tickets.example/"),
            (31, "https://seats.example/"),
        ] {
            let page = Page {
                url: url.into(),
                loading: false,
                ..Page::default()
            };
            shell.set_page(tab, page, cx);
        }
        shell.set_conversation(Some(talk), cx)
    });
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    for _ in 0..2 {
        view.update(cx, |_, cx| cx.notify());
        shell.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
    }
    let tiles = view.read_with(cx, |view, _| {
        [30, 31].map(|tab| view.said_logged.borrow().get(&tab).map(|(says, _)| *says))
    });
    assert_eq!(tiles, [Some("Working"); 2], "the rail's tiles");
}

#[gpui::test]
fn a_tile_turning_to_needs_you_comes_into_sight_once(cx: &mut TestAppContext) {
    use crate::agents::Status;
    use crate::tokens::shell::task::RAIL_BREAKPOINT;
    use gpui::{point, size};
    let waiting = Card {
        dot: Dot::Waiting,
        word: Word::NeedsYou,
        ..card()
    };
    let (shell, host, cx) = shown_with(waiting, cx);
    let mut talk = conversation(1);
    talk.tabs = (30..36)
        .map(|tab| (tab, "tickets.example".into()))
        .collect();
    shell.update(cx, |shell, cx| {
        let tabs = (30..36).collect();
        shell.set_tabs(3, Vec::new(), tabs, Vec::new(), Folders::default(), cx);
        shell.set_conversation(Some(talk), cx)
    });
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    cx.simulate_resize(size(px(RAIL_BREAKPOINT - 100.), px(900.)));
    let draw = |cx: &mut VisualTestContext| {
        for _ in 0..2 {
            view.update(cx, |_, cx| cx.notify());
            cx.run_until_parked();
        }
        view.read_with(cx, |view, _| view.rail_scroll.offset().x)
    };
    assert_eq!(draw(cx), px(0.), "the row started scrolled");
    let tiles = view.read_with(cx, |view, _| view.drawn.borrow().clone());
    let order: Vec<u64> = tiles.iter().map(|(tab, _)| *tab).collect();
    assert_eq!(order, [30, 31, 32, 33, 34, 35]);

    host.take();
    let held = Status {
        agent: "task-1".into(),
        name: "Claude".into(),
        space: 3,
        doing: "".into(),
        held: vec![(35, "Sign in".into())],
    };
    shell.update(cx, |shell, cx| shell.set_agent_status(vec![held], cx));
    assert!(
        draw(cx) < px(0.),
        "the tile that needs the user stayed out of sight"
    );
    let tiles = view.read_with(cx, |view, _| view.drawn.borrow().clone());
    let after: Vec<u64> = tiles.iter().map(|(tab, _)| *tab).collect();
    assert_eq!(after, order, "the tiles changed their order");
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.watched_task_page().map(|(_, tab)| tab)),
        Some(35),
        "the page that needs the user didn't open"
    );
    let calls = host.take();
    assert!(
        !calls.iter().any(|call| call == "focus page"),
        "the page ilo opened took the keyboard: {calls:?}"
    );

    view.update(cx, |view, _| {
        view.rail_scroll.set_offset(point(px(0.), px(0.)))
    });
    assert_eq!(
        draw(cx),
        px(0.),
        "the rail scrolled to the tile a second time"
    );
}

#[gpui::test]
fn a_needs_you_page_opens_once_the_page_left_is_back(cx: &mut TestAppContext) {
    use crate::agents::Status;
    let waiting = Card {
        dot: Dot::Waiting,
        word: Word::NeedsYou,
        ..card()
    };
    let (shell, host, cx) = shown_with(waiting, cx);
    let mut talk = conversation(1);
    talk.tabs = vec![
        (30, "tickets.example".into()),
        (31, "tickets.example".into()),
    ];
    shell.update(cx, |shell, cx| {
        let tabs = vec![30, 31];
        shell.set_tabs(3, Vec::new(), tabs, Vec::new(), Folders::default(), cx);
        shell.set_conversation(Some(talk), cx)
    });
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let draw = |cx: &mut VisualTestContext| {
        for _ in 0..2 {
            view.update(cx, |_, cx| cx.notify());
            cx.run_until_parked();
        }
    };
    draw(cx);
    cx.update(|_, cx| cx.set_reduce_motion(false));
    shell.update(cx, |shell, cx| {
        assert!(
            shell.watch_row(30, false, cx),
            "the user's page didn't open"
        );
        shell.hold_task_page_going_back();
        cx.notify();
    });
    draw(cx);
    host.take();

    let held = Status {
        agent: "task-1".into(),
        name: "Claude".into(),
        space: 3,
        doing: "".into(),
        held: vec![(31, "Sign in".into())],
    };
    shell.update(cx, |shell, cx| shell.set_agent_status(vec![held], cx));
    draw(cx);
    assert!(
        shell.read_with(cx, |shell, _| shell.task_page_going_back()),
        "the page the user left stopped going back"
    );
    let calls = host.take();
    assert!(
        !calls.iter().any(|call| call == "select 31"),
        "the page that needs the user opened over the one going back: {calls:?}"
    );

    cx.update(|_, cx| cx.set_reduce_motion(true));
    draw(cx);
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.watched_task_page().map(|(_, tab)| tab)),
        Some(31),
        "the page that needs the user didn't open"
    );
    let calls = host.take();
    assert!(calls.iter().any(|call| call == "select 31"), "{calls:?}");
    assert!(
        !calls.iter().any(|call| call == "focus page"),
        "the page ilo opened took the keyboard: {calls:?}"
    );
}

#[gpui::test]
fn a_needs_you_page_opens_beside_the_reply_field_in_use(cx: &mut TestAppContext) {
    let reply = needs_you_beside_typing(
        |reply, window, cx| reply.set_text("Two seats".into(), 9, window, cx),
        cx,
    );
    assert_eq!(reply, "Two seats");
}

#[gpui::test]
fn a_needs_you_page_keeps_a_composition_under_way(cx: &mut TestAppContext) {
    use gpui::EntityInputHandler;
    let reply = needs_you_beside_typing(
        |reply, window, cx| reply.replace_and_mark_text_in_range(None, "か", None, window, cx),
        cx,
    );
    assert_eq!(reply, "か", "the composition was lost");
}

fn needs_you_beside_typing(
    type_in: impl FnOnce(&mut TextInput, &mut gpui::Window, &mut gpui::Context<TextInput>),
    cx: &mut TestAppContext,
) -> String {
    use crate::agents::Status;
    let waiting = Card {
        dot: Dot::Waiting,
        word: Word::NeedsYou,
        ..card()
    };
    let (shell, host, cx) = shown_with(waiting, cx);
    let mut talk = conversation(1);
    talk.tabs = vec![
        (30, "tickets.example".into()),
        (31, "tickets.example".into()),
    ];
    shell.update(cx, |shell, cx| {
        shell.set_tabs(
            3,
            Vec::new(),
            vec![30, 31],
            Vec::new(),
            Folders::default(),
            cx,
        );
        shell.set_conversation(Some(talk), cx)
    });
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let reply = view.read_with(cx, |view, _| view.reply.clone());
    cx.update(|window, cx| {
        reply.update(cx, |reply, cx| type_in(reply, window, cx));
        let handle = reply.read(cx).focus_handle(cx);
        window.focus(&handle, cx);
    });
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    host.take();
    let held = Status {
        agent: "task-1".into(),
        name: "Claude".into(),
        space: 3,
        doing: "".into(),
        held: vec![(31, "Sign in".into())],
    };
    shell.update(cx, |shell, cx| shell.set_agent_status(vec![held], cx));
    for _ in 0..2 {
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
    }
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.watched_task_page().map(|(_, tab)| tab)),
        Some(31),
        "the page that needs the user didn't open beside the panel"
    );
    let calls = host.take();
    assert!(!calls.iter().any(|call| call == "focus page"), "{calls:?}");
    let handle = reply.read_with(cx, |reply, cx| reply.focus_handle(cx));
    assert!(
        cx.update(|window, _| handle.is_focused(window)),
        "the reply field lost the keyboard"
    );
    reply.read_with(cx, |reply, _| reply.text().to_string())
}

#[gpui::test]
fn a_picture_shows_its_page(cx: &mut TestAppContext) {
    let (shell, host, cx) = shown(cx);
    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(conversation(1)), cx)
    });
    let request = picture_request(&shell, 30, cx);
    let picture = PagePicture::from_bgra(vec![255; 4 * 4], 2, 2);
    shell.update(cx, |shell, cx| shell.page_pictured(request, picture, cx));
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    let (tab, at) = view.read_with(cx, |view, _| view.drawn.borrow()[0]);
    assert_eq!(tab, 30);
    host.take();
    cx.simulate_click(at.center(), Modifiers::none());
    assert!(host.take().contains(&"select 30".to_string()));
    shell.read_with(cx, |shell, _| {
        assert_eq!(shell.task_shown(), Some((3, Some(30))))
    });
    let zoomed = shell.read_with(cx, |shell, _| shell.task_page_drawn());
    assert_eq!(zoomed, Some((3, 30)));

    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(conversation(2)), cx)
    });
    assert!(
        !host.take().contains(&"task picture 30".to_string()),
        "pictured under the page"
    );
    cx.simulate_keystrokes("escape");
    shell.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    shell.read_with(cx, |shell, _| {
        assert_eq!(shell.task_shown(), Some((3, None)))
    });
    assert!(
        host.take().contains(&"task picture 30".to_string()),
        "pictured once back"
    );
    let reply = view.read_with(cx, |view, cx| view.reply.focus_handle(cx));
    assert!(
        cx.update(|window, _| reply.is_focused(window)),
        "the reply field has the keys back"
    );
}

#[gpui::test]
fn under_a_page_going_back_only_the_pictures_take_a_press(cx: &mut TestAppContext) {
    let (shell, host, cx) = shown(cx);
    let mut talk = conversation(1);
    talk.tabs = vec![
        (30, "tickets.example".into()),
        (31, "seatmap.example".into()),
    ];
    shell.update(cx, |shell, cx| {
        shell.set_tabs(
            3,
            Vec::new(),
            vec![30, 31],
            Vec::new(),
            Folders::default(),
            cx,
        );
        shell.set_conversation(Some(talk), cx);
    });
    let playing = Page {
        url: "https://seatmap.example/".into(),
        audible: true,
        ..Default::default()
    };
    shell.update(cx, |shell, cx| shell.set_page(31, playing, cx));
    shell.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let picture = |tab: u64, cx: &mut VisualTestContext| {
        view.read_with(cx, |view, _| {
            let drawn = view.drawn.borrow();
            drawn
                .iter()
                .find(|(each, _)| *each == tab)
                .expect("its picture")
                .1
        })
    };
    let (tickets, seatmap) = (picture(30, cx), picture(31, cx));
    let stop = view.read_with(cx, |view, _| view.stop_logged.get().expect("Stop"));
    let reply = view.read_with(cx, |view, _| {
        view.reply_drawn.get().expect("the reply field")
    });
    let speaker = point(
        seatmap.left() + px((text::SMALL + 1.) / 2.),
        seatmap.bottom() + px(SITE_GAP + SITE / 2.),
    );
    cx.simulate_click(tickets.center(), Modifiers::none());
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.task_shown()),
        Some((3, Some(30)))
    );
    cx.update(|window, cx| {
        cx.set_reduce_motion(false);
        window.focus(&shell.read(cx).focus_handle.clone(), cx);
    });
    shell.update(cx, |shell, cx| {
        shell.hold_task_page_going_back();
        cx.notify();
    });
    cx.run_until_parked();
    host.take();

    let field = point(reply.center().x, reply.top() + px(2.));
    for at in [stop.center(), speaker, field] {
        cx.simulate_click(at, Modifiers::none());
    }
    let asked = host.take();
    assert!(
        !asked.contains(&"task task-1 Stop".to_string()),
        "Stop under the page stopped the task: {asked:?}"
    );
    assert!(
        host.muted.borrow().is_empty(),
        "the speaker under the page muted it"
    );
    let reply = view.read_with(cx, |view, cx| view.reply.focus_handle(cx));
    assert!(
        !cx.update(|window, _| reply.is_focused(window)),
        "the reply field under the page took the keyboard"
    );

    cx.simulate_click(seatmap.center(), Modifiers::none());
    let calls = host.take();
    assert!(
        calls.contains(&"select 31".to_string()),
        "the picture under the page didn't watch it: {calls:?}, {seatmap:?} now {:?}, {:?}",
        picture(31, cx),
        shell.read_with(cx, |shell, _| shell.task_shown()),
    );
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.task_shown()),
        Some((3, Some(31)))
    );
}

#[gpui::test]
fn a_trace_is_open_while_it_works_unless_the_user_says_otherwise(cx: &mut TestAppContext) {
    let (shell, _, cx) = shown(cx);
    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(conversation(2)), cx)
    });
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let open = |cx: &mut VisualTestContext, running| {
        view.read_with(cx, |view, _| view.is_open(Fold::Trace(0), running))
    };
    assert!(open(cx, true), "under way, it shows its steps");
    assert!(!open(cx, false), "over, it folds by itself");

    view.update(cx, |view, cx| view.toggle(Fold::Trace(0), true, cx));
    assert!(!open(cx, true), "folded by the user while it works");
    assert!(!open(cx, false), "and still folded once it's over");
    view.update(cx, |view, cx| view.toggle(Fold::Trace(0), false, cx));
    assert!(open(cx, false), "opened by the user once it's over");
    assert!(open(cx, true));
}

#[gpui::test]
fn a_step_on_many_tabs_opens_to_each_tabs_line(cx: &mut TestAppContext) {
    let (shell, _, cx) = shown(cx);
    let tabs = (0..10)
        .map(|key| TraceStep {
            title: format!("cases.example/{key}").into(),
            failed: key == 3,
            opens: match key {
                3 => Opens::Text("There's no element e7 on the page.".into()),
                _ => Opens::Nothing,
            },
            ..step(key, "", false)
        })
        .collect();
    let group = TraceStep {
        title: "Clicked “Closed” on 10 pages".into(),
        description: "1 failed".into(),
        failed: true,
        opens: Opens::Steps(tabs),
        ..step(0, "", false)
    };
    let mut talk = conversation(1);
    let items = vec![TraceItem::Step(group)];
    talk.lines = vec![Line::Trace(Trace {
        key: 0,
        running: true,
        took: None,
        started: None,
        items,
    })];
    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let draw = |cx: &mut VisualTestContext| {
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
    };
    let height = |fold, cx: &mut VisualTestContext| {
        view.read_with(cx, |view, _| {
            view.is_open(fold, false)
                .then(|| view.heights.borrow()[&fold])
        })
    };
    draw(cx);
    assert_eq!(height(Fold::Group(0), cx), None, "it opened by itself");

    view.update(cx, |view, cx| view.toggle(Fold::Group(0), false, cx));
    draw(cx);
    assert_eq!(
        height(Fold::Group(0), cx),
        Some(lines_high(10.)),
        "it didn't open to ten lines"
    );
    assert_eq!(
        height(Fold::Step(0), cx),
        None,
        "its first tab's line opened with it"
    );

    view.update(cx, |view, cx| view.toggle(Fold::Step(3), false, cx));
    draw(cx);
    assert!(
        height(Fold::Step(3), cx).is_some_and(|why| why > 0.),
        "the failed tab didn't say why"
    );
    let opened = height(Fold::Group(0), cx).unwrap();
    assert!(
        opened > lines_high(10.),
        "why it failed shows under its tab: {opened}"
    );
}

#[gpui::test]
fn a_sent_reply_thinks_until_the_first_step(cx: &mut TestAppContext) {
    let (shell, host, cx) = shown(cx);
    let mut talk = conversation(1);
    if let Line::Trace(trace) = &mut talk.lines[0] {
        (trace.running, trace.took, trace.items) = (
            false,
            Some(3),
            vec![TraceItem::Step(step(0, "Read the page", false))],
        );
    }
    talk.lines
        .extend((0..80).map(|n| Line::Said(format!("Line {n}").into())));
    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(talk.clone()), cx)
    });
    let draw = |cx: &mut VisualTestContext| {
        shell.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
    };
    draw(cx);
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let moving =
        |still, cx: &mut VisualTestContext| view.read_with(cx, |view, _| view.moving(still));
    assert!(
        !moving(false, cx),
        "a frame is asked with nothing under way"
    );
    view.update(cx, |view, _| view.scroll.set_offset(point(px(0.), px(0.))));

    cx.simulate_input("What is my name?");
    cx.simulate_keystrokes("enter");
    assert!(
        host.take()
            .contains(&r#"task task-1 Reply("What is my name?")"#.to_string())
    );
    talk.lines.extend([
        Line::you("What is my name?"),
        Line::Thinking {
            key: 1,
            failed: None,
        },
    ]);
    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(talk.clone()), cx)
    });
    draw(cx);
    let (offset, max) = view.read_with(cx, |view, _| {
        (view.scroll.offset().y, view.scroll.max_offset().y)
    });
    assert_eq!(offset, -max, "the Thinking is out of view");
    assert!(moving(false, cx), "Thinking doesn't shimmer");
    assert!(!moving(true, cx), "Thinking moves under Reduce Motion");

    talk.lines.pop();
    let first = Trace {
        key: 1,
        running: true,
        took: None,
        started: None,
        items: vec![TraceItem::Step(step(1, "Reading the page", true))],
    };
    talk.lines.push(Line::Trace(first));
    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(talk.clone()), cx)
    });
    draw(cx);
    assert!(moving(false, cx), "the step under way doesn't shimmer");
    if let Some(Line::Trace(trace)) = talk.lines.last_mut() {
        (trace.running, trace.took, trace.items) = (
            false,
            Some(1),
            vec![TraceItem::Step(step(1, "Read the page", false))],
        );
    }
    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
    draw(cx);
    assert!(!moving(false, cx), "a frame is asked once the turn is over");
}

#[gpui::test]
fn the_newest_line_stays_in_view_at_the_end(cx: &mut TestAppContext) {
    let (shell, _, cx) = shown(cx);
    let talk = |lines: usize| {
        let mut talk = conversation(1);
        talk.lines
            .extend((0..lines).map(|n| Line::Said(format!("Line {n}").into())));
        talk
    };
    let draw = |cx: &mut VisualTestContext| {
        shell.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
    };
    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk(80)), cx));
    draw(cx);
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let scrolled = |cx: &mut VisualTestContext| {
        view.read_with(cx, |view, _| {
            (view.scroll.offset().y, view.scroll.max_offset().y)
        })
    };
    let (offset, max) = scrolled(cx);
    assert!(max > px(0.), "the lines fit, so nothing scrolls");
    assert_eq!(offset, -max, "it opened away from its end");

    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk(81)), cx));
    draw(cx);
    let (offset, max) = scrolled(cx);
    assert_eq!(offset, -max, "a new line went out of view");

    view.update(cx, |view, _| view.scroll.set_offset(point(px(0.), px(0.))));
    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk(82)), cx));
    draw(cx);
    assert_eq!(
        scrolled(cx).0,
        px(0.),
        "it pulled the user away from what they read"
    );

    cx.simulate_keystrokes("escape");
    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk(84)), cx));
    shell.update(cx, |shell, cx| shell.show_task("task-1".into(), cx));
    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk(84)), cx));
    draw(cx);
    let (offset, max) = scrolled(cx);
    assert_eq!(offset, -max, "it opened again where the user had left it");

    let size = cx.update(|window, _| window.viewport_size());
    cx.simulate_resize(gpui::size(size.width, size.height - px(200.)));
    draw(cx);
    let (offset, shorter) = scrolled(cx);
    assert!(shorter > max, "the window didn't get shorter");
    assert_eq!(offset, -shorter, "a shorter window lost the end");
    view.update(cx, |view, _| {
        view.scroll.set_offset(point(px(0.), px(-100.)))
    });
    cx.simulate_resize(gpui::size(size.width, size.height - px(260.)));
    draw(cx);
    assert_eq!(
        scrolled(cx).0,
        px(-100.),
        "it pulled the user away from what they read"
    );
}

#[test]
fn the_lines_follow_only_while_the_user_reads_at_their_end() {
    use super::{Follows, follows};
    assert_eq!(
        follows(false, false, true, true),
        Follows::Not,
        "nothing came"
    );
    assert_eq!(
        follows(true, true, false, true),
        Follows::AtOnce,
        "it opens at its end"
    );
    assert_eq!(
        follows(true, false, false, true),
        Follows::Not,
        "the user scrolled up to read"
    );
    assert_eq!(
        follows(true, false, true, false),
        Follows::AtOnce,
        "motion reduced"
    );
    assert_eq!(follows(true, false, true, true), Follows::Eased);
}

#[gpui::test]
fn the_shimmer_draws_on_the_loading_dots_clock(cx: &mut TestAppContext) {
    let (shell, _host, cx) = shown(cx);
    cx.update(|_, cx| cx.set_reduce_motion(false));
    let mut talk = conversation(1);
    if let Line::Trace(trace) = &mut talk.lines[0] {
        (trace.running, trace.took, trace.items) = (
            true,
            None,
            vec![TraceItem::Step(step(0, "Waiting on you", true))],
        );
    }
    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    for _ in 0..2 {
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
    }
    assert!(
        view.read_with(cx, |view, _| view.moving(false)),
        "the step under way doesn't shimmer"
    );
    assert!(
        shell.read_with(cx, |shell, _| shell.breath.pending()),
        "the shimmer isn't on the loading dots' clock"
    );
}

#[gpui::test]
fn the_reply_placeholder_follows_the_appearance(cx: &mut TestAppContext) {
    use crate::shell::Appearance;
    use crate::tokens::shell::FORM_PLACEHOLDER;
    let (shell, _, cx) = shown(cx);
    let mut colours = Vec::new();
    for appearance in [Appearance::Light, Appearance::Dark, Appearance::Light] {
        shell.update(cx, |shell, cx| {
            shell.run(Command::Appearance(appearance), "ui", cx)
        });
        cx.run_until_parked();
        let (drawn, meant) = shell.read_with(cx, |shell, cx| {
            let talk = shell.talk.as_ref().expect("the conversation");
            let reply = talk.view.read(cx).reply.read(cx).placeholder_hsla();
            (
                reply,
                gpui::Hsla::from(shell.palette.gray(FORM_PLACEHOLDER)),
            )
        });
        assert_eq!(drawn, meant, "{appearance:?}'s placeholder");
        colours.push(drawn);
    }
    assert_ne!(
        colours[0], colours[1],
        "light and dark drew the same placeholder"
    );
    assert_eq!(colours[0], colours[2]);
}

#[gpui::test]
fn the_reply_field_says_reply_at_work_and_at_rest(cx: &mut TestAppContext) {
    use crate::agents::task::Live;
    let (shell, _, cx) = shown(cx);
    let mut talk = conversation(1);
    let mut said = Vec::new();
    for (live, stoppable) in [
        (Live::Working, true),
        (Live::Asked, true),
        (Live::Working, false),
        (Live::Working, true),
    ] {
        talk.live = live;
        talk.stoppable = stoppable;
        shell.update(cx, |shell, cx| {
            shell.set_conversation(Some(talk.clone()), cx)
        });
        cx.run_until_parked();
        said.push(shell.read_with(cx, |shell, cx| {
            let talk = shell.talk.as_ref().expect("the conversation");
            talk.view.read(cx).reply.read(cx).placeholder().to_string()
        }));
    }
    let reply = super::words::REPLY;
    assert_eq!(said, [reply, reply, reply, reply]);
}

#[test]
fn the_reply_fields_place_and_full_accesss_note_say_their_rows() {
    use super::words::{in_reply_place, note};
    let session = Some("Reply in Claude Code.".to_string());
    assert_eq!(in_reply_place(false, false, "Claude Code"), session);
    assert_eq!(in_reply_place(false, true, "Claude Code"), session);
    let off = Some("Threads are off in Settings › Threads.".to_string());
    assert_eq!(in_reply_place(true, true, "Claude Code"), off);
    assert_eq!(in_reply_place(true, false, "Claude Code"), None);
    assert_eq!(
        note(&[IloButton::Raise(Tier::Full)]),
        Some("For this thread only")
    );
    assert_eq!(note(&[IloButton::Raise(Tier::Work)]), None);
}

pub(super) fn stopped_at_order(
    cx: &mut TestAppContext,
) -> (
    Entity<Shell>,
    Rc<Recorder>,
    Entity<super::TalkView>,
    &mut VisualTestContext,
) {
    let (shell, host, cx) = shown(cx);
    let talk = Conversation {
        lines: vec![Line::Ilo(IloLine {
            key: 7,
            kind: IloKind::Stopped {
                tab: 30,
                at: "Place order".into(),
                doing: "clicking “Place order”".into(),
                why: Why::Order,
                tier: Tier::Work,
                count: 1,
            },
            settled: false,
        })],
        ..conversation(0)
    };
    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    (shell, host, view, cx)
}

fn ilo_button(
    view: &Entity<super::TalkView>,
    key: (usize, IloButton),
    cx: &mut VisualTestContext,
) -> Option<(gpui::Bounds<gpui::Pixels>, std::time::Instant)> {
    view.read_with(cx, |view, _| view.ilo_drawn.borrow().get(&key).copied())
}

#[gpui::test]
fn an_agents_text_never_draws_an_ilo_lines_buttons(cx: &mut TestAppContext) {
    let (shell, _host, cx) = shown(cx);
    let talk = Conversation {
        lines: vec![Line::Said(
            "ilo stopped Claude from clicking “Place order”\n\nPlacing an order isn't part of Work on pages.\n\n\
             Take Over · Give Full access"
                .into(),
        )],
        ..conversation(0)
    };
    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    assert!(
        view.read_with(cx, |view, _| view.ilo_drawn.borrow().is_empty()),
        "the agent's text drew an ilo line's button"
    );
    assert!(
        view.read_with(cx, |view, _| view.ilo_links.borrow().is_empty()),
        "the agent's text drew an ilo line's link"
    );
}

#[gpui::test]
fn a_site_is_never_in_quotes_and_a_pages_words_are(_: &mut TestAppContext) {
    use crate::agents::task::ilo::SignedInWith;
    let stopped = |why| IloKind::Stopped {
        tab: 30,
        at: "seatmap.example".into(),
        doing: "".into(),
        why,
        tier: Tier::Work,
        count: 1,
    };
    let said = |kind: &IloKind| {
        let (own, name) = super::words::head(kind, "Claude");
        super::words::with_name(kind, &own, &name.unwrap()).0
    };
    assert_eq!(
        said(&stopped(Why::Fenced)),
        "stopped Claude from going to seatmap.example"
    );
    let signed_in = IloKind::SignedIn {
        tab: 30,
        site: "tickets.example".into(),
        with: SignedInWith::Saved("ana@example.com".into()),
    };
    assert_eq!(
        said(&signed_in),
        "filled and sent the sign-in form on tickets.example"
    );
    assert_eq!(
        super::words::body(&signed_in, "tickets.example").as_deref(),
        Some("With your saved login, ana@example.com")
    );
    let order = IloKind::Stopped {
        tab: 30,
        at: "Place order".into(),
        doing: "clicking “Place order”".into(),
        why: Why::Order,
        tier: Tier::Work,
        count: 1,
    };
    assert_eq!(
        super::words::head(&order, "Claude"),
        (
            "stopped Claude from clicking \u{201c}Place order\u{201d}".into(),
            None
        )
    );
    let untraced = IloKind::Stopped {
        tab: 30,
        at: "Place order".into(),
        doing: "".into(),
        why: Why::Order,
        tier: Tier::Work,
        count: 1,
    };
    assert_eq!(
        super::words::head(&untraced, "Claude"),
        ("stopped one of Claude's steps".into(), None)
    );
    let yours = IloKind::Yours {
        tab: 30,
        site: Some("boxoffice.example".into()),
    };
    assert_eq!(said(&yours), "handed this step on boxoffice.example to you");
    let (own, name) = super::words::head(&yours, "Claude");
    let (line, at) = super::words::with_name(&yours, &own, &name.unwrap());
    assert_eq!(&line[at], "boxoffice.example");
}

#[test]
fn a_run_ended_over_its_tools_says_ap17() {
    let kind = IloKind::NotOurTools;
    let said = format!("stopped Claude Code: it started with tools {PRODUCT} doesn't allow");
    assert_eq!(
        super::words::head(&kind, "Claude Code"),
        (said.clone(), None)
    );
    assert_eq!(super::words::stored(&kind, "Claude Code"), said);
    let line = IloLine {
        key: 1,
        kind,
        settled: true,
    };
    assert!(crate::agents::task::ilo::buttons(&line).is_empty());
}

#[gpui::test]
fn the_users_stop_says_its_pages_by_their_count_alone(cx: &mut TestAppContext) {
    let said = |pages| {
        let kind = IloKind::YouStopped {
            pages,
            client: None,
        };
        super::words::head(&kind, "Claude")
    };
    assert_eq!(said(0), ("· You stopped it".into(), None));
    assert_eq!(said(1), ("· You stopped it · 1 page".into(), None));
    assert_eq!(said(3), ("· You stopped it · 3 pages".into(), None));
    let kind = IloKind::YouStopped {
        pages: 2,
        client: Some("Claude Code".into()),
    };
    assert_eq!(
        super::words::head(&kind, "Claude Code").0,
        "· You stopped it · 2 pages · Resume from Claude Code"
    );

    let (shell, _host, cx) = shown(cx);
    let talk = Conversation {
        lines: vec![Line::Ilo(IloLine {
            key: 7,
            kind: IloKind::YouStopped {
                pages: 3,
                client: None,
            },
            settled: true,
        })],
        ..conversation(0)
    };
    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    let (_, laid, _) = ilo_words(&view, cx);
    assert_eq!(laid.text(), format!("{PRODUCT} · You stopped it · 3 pages"));
    assert!(
        view.read_with(cx, |view, _| view.ilo_drawn.borrow().is_empty()),
        "the line of the user's stop drew a button"
    );
}

#[gpui::test]
fn the_stopped_lines_hand_back_takes_no_press_until_it_has_stood(cx: &mut TestAppContext) {
    let (shell, host, cx) = shown(cx);
    let talk = Conversation {
        lines: vec![Line::Ilo(IloLine {
            key: 7,
            kind: IloKind::YouStopped {
                pages: 2,
                client: None,
            },
            settled: false,
        })],
        ..conversation(0)
    };
    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    let back = (7, IloButton::PagesBack);
    let (at, _) = ilo_button(&view, back, cx).expect("Hand Back wasn't drawn");
    assert_eq!(super::words::button(IloButton::PagesBack), "Hand Back");
    assert_eq!(
        view.read_with(cx, |view, _| view.ilo_drawn.borrow().len()),
        1,
        "the stopped line has one button"
    );
    host.take();
    cx.simulate_click(at.center(), Modifiers::none());
    assert!(
        !host.take().iter().any(|line| line.contains("PagesBack")),
        "a press as the line came handed the pages back"
    );
    let long_ago = std::time::Instant::now() - std::time::Duration::from_secs(5);
    view.update(cx, |view, _| {
        view.ilo_drawn.borrow_mut().insert(back, (at, long_ago));
    });
    cx.simulate_click(at.center(), Modifiers::none());
    assert_eq!(
        host.take()
            .into_iter()
            .filter(|line| line.contains("PagesBack"))
            .collect::<Vec<_>>(),
        vec!["task task-1 PagesBack".to_string()],
    );
    for keys in ["enter", "space", "tab enter", "cmd-enter"] {
        cx.simulate_keystrokes(keys);
    }
    assert!(
        !host.take().iter().any(|line| line.contains("PagesBack")),
        "a key handed the pages back"
    );
}

#[gpui::test]
fn the_focus_keys_press_hand_back_only_once_it_has_stood(cx: &mut TestAppContext) {
    let (shell, host, cx) = shown(cx);
    let talk = Conversation {
        lines: vec![Line::Ilo(IloLine {
            key: 7,
            kind: IloKind::YouStopped {
                pages: 2,
                client: None,
            },
            settled: false,
        })],
        ..conversation(0)
    };
    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    let pressed = |host: &Rc<Recorder>| -> Vec<String> {
        (host.take().into_iter())
            .filter(|line| line.contains("PagesBack"))
            .collect()
    };
    host.take();
    focus_command(&shell, "ui", cx);
    assert_eq!(view.read_with(cx, |view, _| view.ilo_ring(7)), Some(0));
    cx.simulate_keystrokes("enter");
    assert_eq!(
        pressed(&host),
        Vec::<String>::new(),
        "a key as the keys came"
    );
    let keys_waited = |view: &Entity<super::TalkView>, cx: &mut VisualTestContext| {
        view.update(cx, |view, _| {
            let keys = view.ilo_keys.as_mut().expect("the keys left the line");
            keys.last -= crate::agents::tier::PROTECT * 2;
        });
    };
    keys_waited(&view, cx);
    view.update(cx, |view, _| {
        for (_, since) in view.ilo_drawn.borrow_mut().values_mut() {
            *since = std::time::Instant::now();
        }
    });
    cx.simulate_keystrokes("enter");
    assert_eq!(
        pressed(&host),
        Vec::<String>::new(),
        "a key before it had stood"
    );
    keys_waited(&view, cx);
    view.update(cx, |view, _| {
        for (_, since) in view.ilo_drawn.borrow_mut().values_mut() {
            *since -= std::time::Duration::from_secs(5);
        }
    });
    cx.simulate_keystrokes("enter");
    assert_eq!(pressed(&host), ["task task-1 PagesBack"]);
}

#[gpui::test]
fn a_line_of_what_a_task_went_without_says_what_ilo_did_and_why(_: &mut TestAppContext) {
    use super::words::{head, tail, with_name};
    let said = |kind: &IloKind| {
        let (own, name) = head(kind, "Claude");
        let own = format!("{PRODUCT} {own}");
        let Some(name) = name else {
            assert_eq!(tail(kind), None);
            return (own, String::new());
        };
        let (mut said, at) = with_name(kind, &own, &name);
        let quoted = said[at].to_string();
        said.extend(tail(kind));
        (said, quoted)
    };
    let cases = [
        (
            IloKind::StartedWithout {
                folder: "Trip".into(),
                why: NotGiven::Gone,
            },
            "{p} started this thread without \u{201c}Trip\u{201d}: {p} couldn't find it",
            "\u{201c}Trip\u{201d}",
        ),
        (
            IloKind::StartedWithout {
                folder: "Trip".into(),
                why: NotGiven::Never,
            },
            "{p} started this thread without \u{201c}Trip\u{201d}: {p} keeps it from threads",
            "\u{201c}Trip\u{201d}",
        ),
        (
            IloKind::EndedLeft,
            "{p} ended what Claude had left running",
            "",
        ),
        (
            IloKind::Revoked {
                folder: "Trip".into(),
            },
            "{p} \u{b7} You revoked \u{201c}Trip\u{201d}",
            "\u{201c}Trip\u{201d}",
        ),
        (
            IloKind::FolderGone {
                folder: "Trip".into(),
            },
            "{p} revoked \u{201c}Trip\u{201d}: {p} couldn't find it",
            "\u{201c}Trip\u{201d}",
        ),
        (
            IloKind::NotCopied {
                left: LeftOut::File("seats.pdf".into()),
            },
            "{p} started this thread without \u{201c}seats.pdf\u{201d}: {p} couldn't copy it",
            "\u{201c}seats.pdf\u{201d}",
        ),
        (
            IloKind::NotCopied {
                left: LeftOut::Files(3),
            },
            "{p} started this thread without 3 files: {p} couldn't copy them",
            "",
        ),
    ];
    for (kind, whole, name) in cases {
        assert_eq!(
            said(&kind),
            (whole.replace("{p}", PRODUCT), name.to_string()),
            "{kind:?}"
        );
        assert_eq!(super::words::body(&kind, "Trip"), None);
        let line = IloLine {
            key: 0,
            kind,
            settled: false,
        };
        assert!(crate::agents::task::ilo::buttons(&line).is_empty());
    }
}

#[gpui::test]
fn an_ilo_lines_head_reads_as_a_sentence_after_the_mark(_: &mut TestAppContext) {
    use super::words::head;
    use crate::agents::task::ilo::SignedInWith;
    const VERBS: [&str; 10] = [
        "stopped", "filled", "handed", "resumed", "started", "kept", "set", "couldn't", "ended",
        "revoked",
    ];
    let every = [
        IloKind::Stopped {
            tab: 1,
            at: "Place order".into(),
            doing: "clicking “Place order”".into(),
            why: Why::Order,
            tier: Tier::Work,
            count: 1,
        },
        IloKind::Stopped {
            tab: 1,
            at: "seatmap.example".into(),
            doing: "".into(),
            why: Why::Fenced,
            tier: Tier::Work,
            count: 1,
        },
        IloKind::Yours { tab: 1, site: None },
        IloKind::Yours {
            tab: 1,
            site: Some("boxoffice.example".into()),
        },
        IloKind::TabBack { tab: 1 },
        IloKind::SignedIn {
            tab: 1,
            site: "tickets.example".into(),
            with: SignedInWith::Extension("Keys".into()),
        },
        IloKind::TierChanged {
            from: Tier::Work,
            to: Tier::Full,
        },
        IloKind::YouStopped {
            pages: 0,
            client: None,
        },
        IloKind::YouStopped {
            pages: 2,
            client: None,
        },
        IloKind::StartedWithout {
            folder: "Trip".into(),
            why: NotGiven::Gone,
        },
        IloKind::StartedWithout {
            folder: "Trip".into(),
            why: NotGiven::Never,
        },
        IloKind::EndedLeft,
        IloKind::Revoked {
            folder: "Trip".into(),
        },
        IloKind::Added {
            what: LeftOut::Folder("Trip".into()),
        },
        IloKind::Added {
            what: LeftOut::File("seats.pdf".into()),
        },
        IloKind::Added {
            what: LeftOut::Files(3),
        },
        IloKind::Removed {
            what: LeftOut::File("seats.pdf".into()),
        },
        IloKind::Removed {
            what: LeftOut::Files(2),
        },
        IloKind::NotCopiedHere {
            what: LeftOut::File("seats.pdf".into()),
        },
        IloKind::NotCopiedHere {
            what: LeftOut::Files(2),
        },
        IloKind::FolderGone {
            folder: "Trip".into(),
        },
        IloKind::NotCopied {
            left: LeftOut::File("seats.pdf".into()),
        },
        IloKind::NotCopied {
            left: LeftOut::Files(3),
        },
        IloKind::Resumed { tier: Tier::Work },
        IloKind::KeptHere,
        IloKind::Gone,
        IloKind::NotKept,
        IloKind::NoProfile,
        IloKind::NoSpace,
        IloKind::Helpers {
            tab: 1,
            limit: HelpersLimit::Count,
        },
        IloKind::Helpers {
            tab: 1,
            limit: HelpersLimit::Depth,
        },
        IloKind::Helpers {
            tab: 1,
            limit: HelpersLimit::Kind,
        },
        IloKind::NotOurTools,
        IloKind::KeptTab {
            title: "Seats".into(),
        },
        IloKind::Switched {
            model: "Opus 5.5".into(),
        },
        IloKind::Kept {
            words: super::words::stored(&IloKind::EndedLeft, "Claude").into(),
        },
    ];
    for kind in &every {
        match kind {
            IloKind::Stopped { .. }
            | IloKind::Yours { .. }
            | IloKind::TabBack { .. }
            | IloKind::SignedIn { .. }
            | IloKind::TierChanged { .. }
            | IloKind::Switched { .. }
            | IloKind::YouStopped { .. }
            | IloKind::StartedWithout { .. }
            | IloKind::EndedLeft
            | IloKind::Revoked { .. }
            | IloKind::Added { .. }
            | IloKind::Removed { .. }
            | IloKind::NotCopiedHere { .. }
            | IloKind::FolderGone { .. }
            | IloKind::NotCopied { .. }
            | IloKind::Resumed { .. }
            | IloKind::KeptHere
            | IloKind::Gone
            | IloKind::NotKept
            | IloKind::NoProfile
            | IloKind::NoSpace
            | IloKind::Helpers { .. }
            | IloKind::NotOurTools
            | IloKind::KeptTab { .. }
            | IloKind::Kept { .. } => {}
        }
        let (own, _) = head(kind, "Claude");
        let verb = VERBS.iter().any(|verb| own.split(' ').next() == Some(verb));
        let dotted = own
            .strip_prefix("\u{b7} ")
            .and_then(|rest| rest.chars().next())
            .is_some_and(char::is_uppercase);
        assert!(
            verb || dotted,
            "{kind:?} reads \"ilo {own}\": a head starts with one of ilo's verbs {VERBS:?}, or \
             with \"· \" and a capital"
        );
    }
}

#[gpui::test]
fn a_fences_refusal_links_to_off_limits_and_changes_nothing(cx: &mut TestAppContext) {
    let (shell, host, cx) = shown(cx);
    let line = |key, why| {
        Line::Ilo(IloLine {
            key,
            kind: IloKind::Stopped {
                tab: 30,
                at: "seatmap.example".into(),
                doing: "".into(),
                why,
                tier: Tier::Work,
                count: 1,
            },
            settled: false,
        })
    };
    let talk = Conversation {
        lines: vec![line(7, Why::Fenced), line(8, Why::Order)],
        ..conversation(0)
    };
    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    let links = view.read_with(cx, |view, _| view.ilo_links.borrow().clone());
    assert_eq!(links.keys().copied().collect::<Vec<_>>(), [7], "{links:?}");
    host.take();
    cx.simulate_click(links[&7].center(), Modifiers::none());
    assert_eq!(host.take(), ["off limits"]);
}

#[gpui::test]
fn a_step_up_takes_no_press_until_its_line_has_stood(cx: &mut TestAppContext) {
    let (_shell, host, view, cx) = stopped_at_order(cx);
    let raise = (7, IloButton::Raise(Tier::Full));
    let (at, _) = ilo_button(&view, raise, cx).expect("Give Full access wasn't drawn");
    assert!(
        ilo_button(&view, (7, IloButton::ShowPage), cx).is_some(),
        "Show Page wasn't drawn"
    );
    host.take();
    cx.simulate_click(at.center(), Modifiers::none());
    assert!(
        !host.take().iter().any(|line| line.contains("SetTier")),
        "a press as the line came raised the task"
    );
    let long_ago = std::time::Instant::now() - std::time::Duration::from_secs(5);
    view.update(cx, |view, _| {
        view.ilo_drawn.borrow_mut().insert(raise, (at, long_ago));
    });
    cx.simulate_click(at.center(), Modifiers::none());
    assert_eq!(
        host.take()
            .into_iter()
            .filter(|line| line.contains("SetTier"))
            .collect::<Vec<_>>(),
        vec!["task task-1 SetTier(Full)".to_string()],
        "one press on a line that had stood didn't raise it to Full access"
    );
}

#[gpui::test]
fn no_key_presses_an_ilo_lines_button(cx: &mut TestAppContext) {
    let (_shell, host, view, cx) = stopped_at_order(cx);
    let raise = (7, IloButton::Raise(Tier::Full));
    let (at, _) = ilo_button(&view, raise, cx).expect("Give Full access wasn't drawn");
    let long_ago = std::time::Instant::now() - std::time::Duration::from_secs(5);
    view.update(cx, |view, _| {
        view.ilo_drawn.borrow_mut().insert(raise, (at, long_ago));
    });
    host.take();
    for keys in ["enter", "space", "tab enter", "tab tab space", "cmd-enter"] {
        cx.simulate_keystrokes(keys);
    }
    assert!(
        !host.take().iter().any(|line| line.contains("SetTier")),
        "a key pressed an ilo line's button"
    );
}

#[gpui::test]
fn the_focus_command_alone_brings_the_keys_to_an_ilo_lines_buttons(cx: &mut TestAppContext) {
    let (shell, host, view, cx) = stopped_at_order(cx);
    let past_protect = |view: &Entity<super::TalkView>, cx: &mut VisualTestContext| {
        view.update(cx, |view, _| {
            let keys = view.ilo_keys.as_mut().expect("the keys left the line");
            keys.last -= crate::agents::tier::PROTECT * 2;
            for (_, since) in view.ilo_drawn.borrow_mut().values_mut() {
                *since -= std::time::Duration::from_secs(5);
            }
        });
    };
    let pressed = |host: &Rc<Recorder>| -> Vec<String> {
        (host.take().into_iter())
            .filter(|line| line.contains("SetTier"))
            .collect()
    };
    host.take();
    shell.update(cx, |shell, cx| {
        shell.run(Command::FocusAgentQuestion, "ui", cx)
    });
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |view, _| view.ilo_ring(7)), Some(0));
    cx.simulate_keystrokes("enter");
    assert_eq!(
        pressed(&host),
        Vec::<String>::new(),
        "a key typed as the keys came pressed"
    );
    cx.simulate_keystrokes("tab");
    assert_eq!(view.read_with(cx, |view, _| view.ilo_ring(7)), Some(1));
    past_protect(&view, cx);
    cx.simulate_keystrokes("enter");
    assert_eq!(pressed(&host), ["task task-1 SetTier(Full)"]);

    past_protect(&view, cx);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(
        view.read_with(cx, |view, _| view.ilo_keys.is_none()),
        "Escape kept the keys"
    );
    shell.update(cx, |shell, cx| {
        shell.run(Command::FocusAgentQuestion, "ui", cx)
    });
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |view, _| view.ilo_ring(7)), Some(0));
    shell.update(cx, |shell, cx| {
        shell.run(Command::FocusAgentQuestion, "ui", cx)
    });
    cx.run_until_parked();
    assert!(
        view.read_with(cx, |view, _| view.ilo_keys.is_none()),
        "the key kept the keys"
    );
    assert_eq!(
        pressed(&host),
        Vec::<String>::new(),
        "Escape or the key pressed a button"
    );
}

fn focus_command(shell: &Entity<Shell>, from: &str, cx: &mut VisualTestContext) {
    shell.update(cx, |shell, cx| {
        shell.run(Command::FocusAgentQuestion, from, cx)
    });
    cx.run_until_parked();
}

pub(super) fn watch_page(shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    use gpui::{Bounds, size};
    let thumb = Bounds::new(point(px(400.), px(300.)), size(px(160.), px(100.)));
    shell.update(cx, |shell, cx| {
        shell.watch_task_page(30, thumb, None, false, cx)
    });
    cx.run_until_parked();
}

fn on_an_ilo_button(view: &Entity<super::TalkView>, cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| {
        let stops = &view.read(cx).ilo_stops;
        stops.iter().any(|stop| stop.is_focused(window))
    })
}

#[gpui::test]
fn the_focus_command_beside_a_page_watched_keys_the_panels_line(cx: &mut TestAppContext) {
    let (shell, host, view, cx) = stopped_at_order(cx);
    watch_page(&shell, cx);
    host.take();
    focus_command(&shell, "ui", cx);
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.task_shown()),
        Some((3, Some(30))),
        "the key left the page"
    );
    assert_eq!(view.read_with(cx, |view, _| view.ilo_ring(7)), Some(0));
    let calls = host.take();
    assert!(
        !calls.iter().any(|call| call == "focus page"),
        "the key gave a page the keyboard: {calls:?}"
    );
    focus_command(&shell, "ui", cx);
    assert!(
        view.read_with(cx, |view, _| view.ilo_keys.is_none()),
        "the key again kept the keys"
    );
}

#[gpui::test]
fn the_focus_command_never_leaves_a_page_the_user_has(cx: &mut TestAppContext) {
    use crate::agents::Status;
    let (shell, host, _, cx) = stopped_at_order(cx);
    watch_page(&shell, cx);
    let stays = |why: &str, cx: &mut VisualTestContext| {
        focus_command(&shell, "ui", cx);
        focus_command(&shell, "page", cx);
        assert_eq!(
            shell.read_with(cx, |shell, _| shell.task_shown()),
            Some((3, Some(30))),
            "{why}: the page was left"
        );
    };
    host.page_keys.set(Some(true));
    stays("the page has the keyboard", cx);
    host.page_keys.set(Some(false));
    let held = Status {
        agent: "task-1".into(),
        name: "Claude".into(),
        space: 3,
        doing: "".into(),
        held: vec![(30, "Sign in".into())],
    };
    shell.update(cx, |shell, cx| shell.set_agent_status(vec![held], cx));
    cx.run_until_parked();
    stays("the user holds the page", cx);
}

#[gpui::test]
fn the_keys_end_as_the_conversation_stops_being_drawn(cx: &mut TestAppContext) {
    let (shell, host, view, cx) = stopped_at_order(cx);
    let pressed = |host: &Rc<Recorder>| -> Vec<String> {
        (host.take().into_iter())
            .filter(|line| line.contains("SetTier"))
            .collect()
    };
    let stood = |view: &Entity<super::TalkView>, cx: &mut VisualTestContext| {
        view.update(cx, |view, _| {
            for (_, since) in view.ilo_drawn.borrow_mut().values_mut() {
                *since -= std::time::Duration::from_secs(5);
            }
        });
    };
    let unkeyed = |what: &str, cx: &mut VisualTestContext| {
        assert!(
            view.read_with(cx, |view, _| view.ilo_keys.is_none()),
            "{what}: the keys stayed"
        );
        assert!(
            !on_an_ilo_button(&view, cx),
            "{what}: a button kept the focus"
        );
    };
    focus_command(&shell, "ui", cx);
    assert_eq!(view.read_with(cx, |view, _| view.ilo_ring(7)), Some(0));
    shell.update(cx, |shell, cx| shell.close_task(cx));
    cx.run_until_parked();
    unkeyed("the area closed", cx);
    shell.update(cx, |shell, cx| shell.show_task("task-1".into(), cx));
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |view, _| view.ilo_ring(7)), None);
    unkeyed("shown again", cx);
    stood(&view, cx);
    host.take();
    cx.simulate_keystrokes("enter space");
    assert_eq!(pressed(&host), Vec::<String>::new(), "a key pressed");
    focus_command(&shell, "ui", cx);
    assert_eq!(view.read_with(cx, |view, _| view.ilo_ring(7)), Some(0));
    cx.simulate_keystrokes("enter");
    assert_eq!(
        pressed(&host),
        Vec::<String>::new(),
        "the guard didn't count"
    );
}

#[gpui::test]
fn keys_ended_by_a_window_over_the_line_leave_the_windows_keys_heard(cx: &mut TestAppContext) {
    let (shell, host, view, cx) = stopped_at_order(cx);
    let reply = view.read_with(cx, |view, cx| view.reply.focus_handle(cx));
    assert!(cx.update(|window, _| reply.is_focused(window)));
    focus_command(&shell, "ui", cx);
    assert_eq!(view.read_with(cx, |view, _| view.ilo_ring(7)), Some(0));
    assert!(on_an_ilo_button(&view, cx));
    host.app_active.set(true);
    host.take();
    shell.update(cx, |shell, cx| shell.ilo_keys_window_inactive(cx));
    cx.run_until_parked();
    assert!(
        view.read_with(cx, |view, _| view.ilo_keys.is_none()),
        "the keys stayed under the window"
    );
    assert!(
        cx.update(|window, _| reply.is_focused(window)),
        "the focus isn't where the keyboard came from"
    );
    let calls = host.take();
    assert!(
        !calls.iter().any(|call| call.starts_with("focus")),
        "the keyboard moved under the window: {calls:?}"
    );
    view.update(cx, |view, _| {
        for (_, since) in view.ilo_drawn.borrow_mut().values_mut() {
            *since -= std::time::Duration::from_secs(5);
        }
    });
    cx.simulate_keystrokes("enter");
    assert_eq!(view.read_with(cx, |view, _| view.ilo_ring(7)), None);
    assert!(
        !host.take().iter().any(|line| line.contains("SetTier")),
        "a key after the window pressed an ilo line's button"
    );
    cx.simulate_keystrokes("alt-shift-cmd-a");
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |view, _| view.ilo_ring(7)),
        Some(0),
        "the Focus command's key wasn't heard"
    );
}

#[gpui::test]
fn a_line_arriving_after_the_ring_takes_no_press(cx: &mut TestAppContext) {
    use super::ilo_keys::IloPress;
    let (shell, host, view, cx) = stopped_at_order(cx);
    shell.update(cx, |shell, cx| {
        shell.run(Command::FocusAgentQuestion, "ui", cx)
    });
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |view, _| view.ilo_ring(7)), Some(0));
    let mut talk = view.read_with(cx, |view, _| view.shown.clone().unwrap());
    talk.lines.push(Line::Ilo(IloLine {
        key: 8,
        kind: IloKind::Stopped {
            tab: 30,
            at: "Pay".into(),
            doing: "clicking “Pay”".into(),
            why: Why::Message,
            tier: Tier::Work,
            count: 2,
        },
        settled: false,
    }));
    view.update(cx, |view, _| {
        let keys = view.ilo_keys.as_mut().expect("the keys left the line");
        keys.last -= crate::agents::tier::PROTECT * 2;
        for (_, since) in view.ilo_drawn.borrow_mut().values_mut() {
            *since -= std::time::Duration::from_secs(5);
        }
    });
    host.take();
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
        view.update(cx, |view, cx| view.ilo_press(&IloPress, window, cx));
    });
    cx.run_until_parked();
    let pressed: Vec<String> = (host.take().into_iter())
        .filter(|line| line.contains("SetTier"))
        .collect();
    assert_eq!(pressed, Vec::<String>::new(), "the new line was pressed");
    assert!(
        view.read_with(cx, |view, _| view.ilo_keys.is_none()),
        "the keys stayed on a line that changed under them"
    );
}

#[gpui::test]
fn the_checks_are_told_a_key_presses_only_at_the_guards_end(cx: &mut TestAppContext) {
    use super::ilo_keys::{Tell, Told};
    use std::time::{Duration, Instant};
    let (shell, host, view, cx) = stopped_at_order(cx);
    shell.update(cx, |shell, cx| {
        shell.run(Command::FocusAgentQuestion, "ui", cx)
    });
    cx.run_until_parked();
    cx.simulate_keystrokes("tab");
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |view, _| view.ilo_ring(7)), Some(1));
    let guard = |view: &Entity<super::TalkView>, cx: &mut VisualTestContext| {
        view.read_with(cx, |view, _| view.ilo_guard())
            .expect("no guard with the keys on a line")
    };
    let later = |view: &Entity<super::TalkView>, cx: &mut VisualTestContext, stood: Duration| {
        view.update(cx, |view, _| {
            view.ilo_keys.as_mut().unwrap().last -= crate::agents::tier::PROTECT * 2;
            for (_, since) in view.ilo_drawn.borrow_mut().values_mut() {
                *since -= stood;
            }
        });
    };
    let raised = |host: &Rc<Recorder>| host.take().iter().any(|line| line.contains("SetTier"));
    let mut told = Told::default();
    let long = Duration::from_secs(5);
    host.take();

    later(&view, cx, Duration::ZERO);
    let first = guard(&view, cx);
    assert!(matches!(
        told.step(first, Instant::now(), false),
        Tell::Wait(_)
    ));
    cx.simulate_keystrokes("enter");
    assert!(!raised(&host), "a key pressed a button that hadn't stood");
    later(&view, cx, long);
    let stood = guard(&view, cx);
    assert_eq!(told.step(stood, Instant::now(), false), Tell::Ready);
    assert_eq!(
        told.step(stood, Instant::now(), false),
        Tell::Nothing,
        "told twice of one guard"
    );

    let mut talk = view.read_with(cx, |view, _| view.shown.clone().unwrap());
    talk.lines
        .insert(0, Line::Said("Two seats are left.".into()));
    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
    cx.run_until_parked();
    assert_eq!(view.read_with(cx, |view, _| view.ilo_ring(7)), Some(1));
    let moved = guard(&view, cx);
    assert_ne!(moved, stood, "the button didn't move with its line");
    let Tell::Wait(end) = told.step(moved, Instant::now(), false) else {
        panic!("told ready of a button that had just moved");
    };
    cx.simulate_keystrokes("enter");
    assert!(!raised(&host), "a key pressed a button that had just moved");
    let moved = guard(&view, cx);
    let Tell::Wait(end_again) = told.step(moved, Instant::now(), false) else {
        panic!("told ready after a key that came too soon");
    };
    assert!(end_again >= end, "a key didn't push the guard's end back");
    let short = Duration::from_millis(2);
    assert!(matches!(
        told.step(moved, end_again - short, true),
        Tell::Wait(_)
    ));
    assert_eq!(told.step(moved, end_again + short, true), Tell::Ready);
    later(&view, cx, long);
    cx.simulate_keystrokes("enter");
    assert!(raised(&host), "a key after the guard's end didn't press");
}

#[gpui::test]
fn a_buttons_place_for_the_checks_holds_no_word_of_its_line(cx: &mut TestAppContext) {
    use crate::agents::task::ilo;
    let (_shell, _host, view, cx) = stopped_at_order(cx);
    let order = view.read_with(cx, |view, _| {
        (view.shown.as_ref().unwrap().lines.iter())
            .find_map(|line| match line {
                Line::Ilo(line) => Some(line.kind.clone()),
                _ => None,
            })
            .expect("no ilo line")
    });
    let mut site = order.clone();
    if let IloKind::Stopped { at, why, .. } = &mut site {
        *at = "seatmap.example".into();
        *why = Why::Fenced;
    }
    let yours = IloKind::Yours {
        tab: 30,
        site: Some("boxoffice.example".into()),
    };
    let bounds = gpui::Bounds::new(point(px(12.), px(340.)), gpui::size(px(96.), px(24.)));
    for kind in [order, site, yours] {
        let (own, name) = super::words::head(&kind, "Claude");
        let said = format!("{own} {}", name.unwrap_or_default());
        let line = IloLine {
            key: 7,
            kind,
            settled: false,
        };
        let buttons = ilo::drawn(&line, Some(30));
        assert!(!buttons.is_empty(), "{said}: no button to place");
        for button in buttons {
            let name = super::words::button(button);
            let place = super::ilo_keys::place((7, button), bounds);
            let rest = (place.strip_prefix("browser: ilo line 7 ")).expect("no line's key");
            let (named, at) = rest.rsplit_once(" at ").expect("no place");
            assert_eq!(named, name, "more than the button's name: {place}");
            assert_eq!(at, "12 340 96 24");
            for word in said.split(|each: char| !each.is_alphanumeric() && each != '.') {
                let own = name.to_lowercase().contains(&word.to_lowercase());
                assert!(
                    word.len() < 4 || own || !place.contains(word),
                    "“{word}” of “{said}” is in {place}"
                );
            }
        }
    }
}

#[gpui::test]
fn the_reply_fields_caret_stands_before_its_placeholder(cx: &mut TestAppContext) {
    let (shell, _host, cx) = shown(cx);
    let reply = shell.read_with(cx, |shell, cx| {
        shell.talk.as_ref().unwrap().view.read(cx).reply.clone()
    });
    let inset = reply.read_with(cx, |reply, _| reply.placeholder_inset());
    assert!(
        inset > crate::text_input::CARET,
        "the placeholder starts {inset:?} in, under the caret"
    );
    cx.update(|window, cx| {
        reply.update(cx, |reply, cx| reply.set_text("ok".into(), 2, window, cx))
    });
    assert_eq!(
        reply.read_with(cx, |reply, _| reply.placeholder_inset()),
        px(0.)
    );
}

#[gpui::test]
fn a_task_that_takes_no_reply_offers_start_again_in_its_fields_place(cx: &mut TestAppContext) {
    let (shell, host, cx) = shown(cx);
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    assert!(view.read_with(cx, |view, _| view.takes_reply()));
    let talk = Conversation {
        lines: vec![
            Line::Said("Two seats at 9:05, car 4.".into()),
            Line::Ilo(IloLine {
                key: usize::MAX,
                kind: IloKind::NotKept,
                settled: false,
            }),
        ],
        stoppable: false,
        live: Default::default(),
        ..conversation(0)
    };
    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    assert!(
        !view.read_with(cx, |view, _| view.takes_reply()),
        "the reply field stayed beside ilo's line"
    );
    let start = (usize::MAX, IloButton::StartAgain);
    let (at, _) = ilo_button(&view, start, cx).expect("Start Again wasn't drawn");
    let long_ago = std::time::Instant::now() - std::time::Duration::from_secs(5);
    view.update(cx, |view, _| {
        view.ilo_drawn.borrow_mut().insert(start, (at, long_ago));
    });
    host.take();
    cx.simulate_keystrokes("a n d enter");
    cx.simulate_click(at.center(), Modifiers::none());
    cx.run_until_parked();
    let did = host.take();
    assert!(
        did.contains(&"ask again a flight to Lisbon next Friday".to_string()),
        "Start Again didn't open the ask with the task's first request: {did:?}"
    );
    assert!(
        !did.iter().any(|line| line.contains("Reply")),
        "something was sent to the task: {did:?}"
    );

    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(conversation(1)), cx)
    });
    cx.run_until_parked();
    assert!(view.read_with(cx, |view, _| view.takes_reply()));
}

fn ended(kind: IloKind) -> Conversation {
    Conversation {
        lines: vec![
            Line::Said("Two seats at 9:05, car 4.".into()),
            Line::Ilo(IloLine {
                key: 7,
                kind,
                settled: false,
            }),
        ],
        stoppable: false,
        live: Default::default(),
        ..conversation(0)
    }
}

pub(super) fn ilo_words(
    view: &Entity<super::TalkView>,
    cx: &mut VisualTestContext,
) -> (
    gpui::Bounds<gpui::Pixels>,
    gpui::TextLayout,
    gpui::Bounds<gpui::Pixels>,
) {
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    view.read_with(cx, |view, _| {
        let (words, laid) =
            (view.ilo_words_drawn.borrow().get(&7).cloned()).expect("ilo's line wasn't drawn");
        (words, laid, view.drawn_at.get().unwrap())
    })
}

fn narrowest(view: &Entity<super::TalkView>, cx: &mut VisualTestContext) {
    let (_, _, area) = ilo_words(view, cx);
    let size = cx.update(|window, _| window.viewport_size());
    let narrow = px(BESIDE) - px(1.);
    cx.simulate_resize(gpui::size(
        size.width - (area.size.width - narrow),
        size.height,
    ));
    let (_, _, area) = ilo_words(view, cx);
    assert!(
        area.size.width <= px(BESIDE),
        "the conversation is {:?} wide, wider than the panel beside a page",
        area.size.width
    );
}

#[gpui::test]
fn ilos_line_wraps_its_whole_sentence_in_the_narrowest_conversation(cx: &mut TestAppContext) {
    let (shell, _host, cx) = shown(cx);
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let show = |kind: IloKind, cx: &mut VisualTestContext| {
        shell.update(cx, |shell, cx| {
            shell.set_conversation(Some(ended(kind)), cx)
        });
    };
    show(IloKind::NotKept, cx);
    let (short, _, _) = ilo_words(&view, cx);
    assert_eq!(f32::from(short.size.height), TRACE_LINE);

    show(IloKind::KeptHere, cx);
    narrowest(&view, cx);
    let (wrapped, laid, area) = ilo_words(&view, cx);
    let whole = cx.update(|_, cx| {
        let system = WindowTextSystem::new(cx.text_system().clone());
        text_width(&laid.text().into(), text::BODY, FontWeight::NORMAL, &system)
    });
    assert!(
        laid.text().ends_with("still has this conversation."),
        "not the whole sentence: {}",
        laid.text()
    );
    assert!(
        wrapped.left() >= area.left() + px(INSET) && wrapped.right() <= area.right() - px(INSET),
        "ilo's words at {wrapped:?} leave the column of {area:?}"
    );
    let lines =
        ((f32::from(wrapped.size.height) - (TRACE_LINE - ILO_TEXT_LINE)) / ILO_TEXT_LINE).round();
    assert!(lines >= 2., "ilo's words stayed on one line: {wrapped:?}");
    assert!(
        lines * f32::from(wrapped.size.width) >= whole,
        "{lines} lines of {:?} don't hold the sentence, {whole} long",
        wrapped.size.width
    );
}

#[gpui::test]
fn ilos_wrapped_line_and_its_buttons_start_under_its_mark(cx: &mut TestAppContext) {
    let (shell, _host, cx) = shown(cx);
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let stopped = IloKind::Stopped {
        tab: 30,
        at: "Place the order for both of the seats".into(),
        doing: "clicking “Place the order for both of the seats”".into(),
        why: Why::Order,
        tier: Tier::Work,
        count: 1,
    };
    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(ended(stopped)), cx)
    });
    narrowest(&view, cx);
    let (words, laid, _) = ilo_words(&view, cx);
    let text = laid.text();
    assert!(
        text.starts_with(super::words::MARK),
        "ilo's mark isn't the first of its words: {text}"
    );
    let mark = laid.position_for_index(0).unwrap();
    assert_eq!(
        mark.x,
        words.left(),
        "the mark isn't at its words' left edge"
    );
    let line = laid.line_height();
    let wrapped = laid
        .index_for_position(point(mark.x, mark.y + line * 1.5))
        .expect("ilo's words didn't wrap under its mark");
    assert!(wrapped > super::words::MARK.len(), "{wrapped} of {text}");
    let step = |from: usize| from + text[from..].chars().next().unwrap().len_utf8();
    let (in_mark, in_wrapped) = (
        laid.position_for_index(step(0)).unwrap(),
        laid.position_for_index(step(wrapped)).unwrap(),
    );
    assert_eq!(
        in_wrapped.y,
        mark.y + line,
        "not on the line under the mark"
    );
    assert_eq!(
        in_wrapped.x, in_mark.x,
        "the wrapped line doesn't start at the mark's left edge"
    );
    let (button, _) = ilo_button(&view, (7, IloButton::ShowPage), cx).expect("no Show Page");
    assert_eq!(button.left(), mark.x, "its buttons don't start under ilo");
}

fn level_chip_with(kind: IloKind, cx: &mut TestAppContext) -> bool {
    let (shell, _host, cx) = shown(cx);
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(ended(kind)), cx);
    });
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    view.read_with(cx, |view, _| view.level_drawn.get().is_some())
}

#[gpui::test]
fn a_model_that_cant_change_opens_nothing(cx: &mut TestAppContext) {
    type Shown = Rc<RefCell<Option<(Vec<MenuEntry>, crate::text_input::Chosen)>>>;
    let (shell, _, cx) = shown(cx);
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let shown_menu: Shown = Rc::default();
    let into = shown_menu.clone();
    cx.update(|_, cx| {
        cx.set_global(crate::menu::EntriesMenu(Rc::new(
            move |items, _, _, _, chosen, _| *into.borrow_mut() = Some((items, chosen)),
        )))
    });
    shell.update(cx, |shell, cx| {
        let talk = Conversation {
            model: Some((
                Some(crate::agents::runner::Cli::Claude.caps().mark),
                "Claude Code \u{b7} Opus".into(),
                "Opus".into(),
                false,
            )),
            ..conversation(1)
        };
        shell.set_conversation(Some(talk), cx);
    });
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    let words = view.read_with(cx, |view, _| view.model_drawn.get());
    let words = words.expect("the model's words drawn");
    cx.simulate_click(words.center(), Modifiers::none());
    cx.run_until_parked();
    assert!(shown_menu.borrow().is_none(), "a menu showed");
    assert_eq!(view.read_with(cx, |view, _| view.menu_open), None);
}

#[gpui::test]
fn the_level_trigger_says_the_threads_level_and_opens_the_bars_menu(cx: &mut TestAppContext) {
    type Shown = Rc<RefCell<Option<(Vec<MenuEntry>, crate::text_input::Chosen)>>>;
    let (shell, host, cx) = shown(cx);
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let shown_menu: Shown = Rc::default();
    let into = shown_menu.clone();
    cx.update(|_, cx| {
        cx.set_global(crate::menu::EntriesMenu(Rc::new(
            move |items, _, _, _, chosen, _| *into.borrow_mut() = Some((items, chosen)),
        )))
    });
    for tier in [Tier::Look, Tier::Full, Tier::Work] {
        shell.update(cx, |shell, cx| {
            shell.set_conversation(
                Some(Conversation {
                    tier,
                    ..ended(IloKind::KeptHere)
                }),
                cx,
            );
        });
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        let trigger = view.read_with(cx, |view, _| view.level_drawn.get());
        let trigger = trigger.expect("the level trigger drawn");
        cx.simulate_click(trigger.center(), Modifiers::none());
        cx.run_until_parked();
        let (items, chosen) = (shown_menu.borrow_mut().take()).expect("no menu showed");
        let rows: Vec<(String, bool, bool)> = (items.iter())
            .map(|item| (item.title.to_string(), item.enabled, item.checked))
            .collect();
        let mut expected: Vec<(String, bool, bool)> = (choices::level_entries(tier).iter())
            .map(|item| (item.title.to_string(), item.enabled, item.checked))
            .collect();
        expected.extend([
            (String::new(), false, false),
            ("Settings…".into(), true, false),
        ]);
        assert_eq!(rows, expected, "the level menu's rows at {tier:?}");
        assert_eq!(
            view.read_with(cx, |view, _| view.menu_open),
            Some("conversation-level"),
            "the trigger wears its plate while its menu is open"
        );
        host.take();
        let (pick, pressed) = match tier {
            Tier::Full => (expected.len() - 1, "agent access"),
            _ => (1, "task task-1 PickTier(Work)"),
        };
        cx.update(|window, cx| chosen(crate::menu::Closed::Chose(pick), window, cx));
        cx.run_until_parked();
        assert_eq!(
            host.take(),
            vec![pressed.to_string()],
            "the pick is the user's press"
        );
        assert_eq!(
            view.read_with(cx, |view, _| view.menu_open),
            None,
            "its plate went"
        );
    }
}

#[gpui::test]
fn the_threads_effort_is_the_composers_own(cx: &mut TestAppContext) {
    use crate::agents::provider::Caps;
    type Shown = Rc<RefCell<Option<(Vec<MenuEntry>, crate::text_input::Chosen)>>>;
    static HERON: Caps = Caps {
        id: "heron",
        maker: "Heron Labs",
        assistant: "Heron",
        provider: "Heron Plus",
        mark: crate::shell::MakerMark {
            path: "makers/heron.svg",
            size: 12.0,
            light: 0x1122_33ff,
            dark: 0x4455_66ff,
        },
        efforts: &["brisk", "thorough"],
        effort_defaults: &[("Glide 3", "thorough")],
        images_in: true,
    };
    let (shell, host, cx) = shown(cx);
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let shown_menu: Shown = Rc::default();
    let into = shown_menu.clone();
    cx.update(|_, cx| {
        cx.set_global(crate::menu::EntriesMenu(Rc::new(
            move |items, _, _, _, chosen, _| *into.borrow_mut() = Some((items, chosen)),
        )))
    });
    let show = |effort, shell: &Entity<Shell>, cx: &mut gpui::VisualTestContext| {
        shell.update(cx, |shell, cx| {
            let talk = Conversation {
                effort,
                ..conversation(1)
            };
            shell.set_conversation(Some(talk), cx);
        });
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
    };
    show(None, &shell, cx);
    assert!(
        view.read_with(cx, |view, _| view.effort_drawn.get())
            .is_none(),
        "a program that takes no effort has a trigger"
    );
    let rows = |items: &[MenuEntry]| -> Vec<String> {
        (items.iter())
            .map(|item| match item.checked {
                true => format!("✓ {}", item.title),
                false => item.title.to_string(),
            })
            .collect()
    };
    let open_and_choose = |at: usize, cx: &mut gpui::VisualTestContext| {
        let trigger = view.read_with(cx, |view, _| view.effort_drawn.get());
        cx.simulate_click(
            trigger.expect("the effort trigger drawn").center(),
            Modifiers::none(),
        );
        cx.run_until_parked();
        let (items, chosen) = (shown_menu.borrow_mut().take()).expect("no menu showed");
        assert_eq!(
            view.read_with(cx, |view, _| view.menu_open),
            Some("conversation-effort")
        );
        host.take();
        cx.update(|window, cx| chosen(crate::menu::Closed::Chose(at), window, cx));
        cx.run_until_parked();
        (rows(&items), host.take())
    };
    let said = |cx: &mut gpui::VisualTestContext| {
        view.read_with(cx, |view, _| view.effort_said().map(String::from))
    };
    let claude = crate::agents::runner::Cli::Claude.caps();
    show(Some((claude.efforts.to_vec(), None, None)), &shell, cx);
    assert_eq!(said(cx).as_deref(), Some(crate::command_bar::EFFORT_NAME));
    let (menu, told) = open_and_choose(0, cx);
    assert_eq!(menu, ["Low", "Medium", "High", "Extra high", "Max"]);
    assert_eq!(told, ["task task-1 PickEffort(Some(\"low\"))"]);
    show(
        Some((claude.efforts.to_vec(), None, Some("high"))),
        &shell,
        cx,
    );
    assert_eq!(said(cx).as_deref(), Some("High"));
    let (menu, told) = open_and_choose(2, cx);
    assert_eq!(menu, ["Low", "Medium", "✓ High", "Extra high", "Max"]);
    assert_eq!(
        told,
        ["task task-1 PickEffort(None)"],
        "the checked row unpicks"
    );
    let medium = claude.effort_default("Opus 5.5");
    show(Some((claude.efforts.to_vec(), medium, None)), &shell, cx);
    assert_eq!(said(cx).as_deref(), Some("Medium"));
    show(
        Some((claude.efforts.to_vec(), medium, Some("max"))),
        &shell,
        cx,
    );
    let (menu, told) = open_and_choose(1, cx);
    assert_eq!(menu, ["Low", "Medium", "High", "Extra high", "✓ Max"]);
    assert_eq!(
        told,
        ["task task-1 PickEffort(None)"],
        "its default row clears the pick"
    );
    show(
        Some((
            HERON.efforts.to_vec(),
            HERON.effort_default("Glide 3"),
            None,
        )),
        &shell,
        cx,
    );
    assert_eq!(
        said(cx).as_deref(),
        Some("Thorough"),
        "the chip names its level"
    );
    let (menu, told) = open_and_choose(1, cx);
    assert_eq!(menu, ["Brisk", "✓ Thorough"]);
    assert_eq!(
        told,
        ["task task-1 PickEffort(None)"],
        "its own level is no pick"
    );
    show(
        Some((HERON.efforts.to_vec(), Some("thorough"), Some("brisk"))),
        &shell,
        cx,
    );
    assert_eq!(said(cx).as_deref(), Some("Brisk"));
    let (menu, told) = open_and_choose(0, cx);
    assert_eq!(menu, ["✓ Brisk", "Thorough"]);
    assert_eq!(told, ["task task-1 PickEffort(Some(\"brisk\"))"]);
}

#[gpui::test]
fn shift_enter_in_the_threads_composer_starts_a_line(cx: &mut TestAppContext) {
    let (shell, host, cx) = shown(cx);
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let reply = view.read_with(cx, |view, _| view.reply.clone());
    cx.update(|window, cx| window.focus(&reply.focus_handle(cx), cx));
    host.take();
    cx.simulate_input("Ryanair");
    cx.simulate_keystrokes("shift-enter");
    cx.simulate_input("only");
    assert!(host.take().is_empty(), "⇧↩ sent nothing");
    cx.simulate_keystrokes("enter");
    assert!(
        host.take()
            .contains(&r#"task task-1 Reply("Ryanair\nonly")"#.to_string())
    );
}

#[gpui::test]
fn cmd_enter_sends_the_reply_the_other_way(cx: &mut TestAppContext) {
    let (shell, host, cx) = shown(cx);
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let reply = view.read_with(cx, |view, _| view.reply.clone());
    cx.update(|window, cx| window.focus(&reply.focus_handle(cx), cx));
    host.take();
    cx.simulate_input("Ryanair");
    cx.simulate_keystrokes("cmd-enter");
    cx.run_until_parked();
    assert_eq!(
        host.take(),
        [r#"task task-1 ReplyOtherWay("Ryanair")"#.to_string()]
    );
}

#[gpui::test]
fn a_double_click_on_send_doesnt_stop_what_it_sent(cx: &mut TestAppContext) {
    let (shell, host, cx) = shown(cx);
    cx.update(|_, cx| crate::shell::agent_bar::bind(cx));
    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(conversation(3)), cx)
    });
    cx.run_until_parked();
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let reply = view.read_with(cx, |view, _| view.reply.clone());
    cx.update(|window, cx| window.focus(&reply.focus_handle(cx), cx));
    cx.simulate_input("Ryanair");
    cx.run_until_parked();
    host.take();
    view.update(cx, |view, _| view.stop_logged.set(None));
    let round = view
        .read_with(cx, |view, _| view.round_drawn.get())
        .unwrap();
    cx.simulate_click(round.center(), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(host.take(), [r#"task task-1 Reply("Ryanair")"#.to_string()]);
    let stop = view.read_with(cx, |view, _| view.stop_logged.get());
    assert_eq!(
        stop,
        Some(round),
        "Send didn't turn into Stop under the pointer"
    );
    cx.simulate_click(round.center(), Modifiers::none());
    cx.run_until_parked();
    assert!(host.take().is_empty(), "the second press stopped it");
    cx.simulate_keystrokes("cmd-.");
    assert!(host.take().contains(&"task task-1 Stop".to_string()));
    cx.executor().advance_clock(super::SENT_GUARD);
    cx.simulate_click(round.center(), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(
        host.take(),
        ["task task-1 Stop".to_string()],
        "Stop stayed held"
    );
}

#[gpui::test]
fn a_threads_draft_waits_while_another_thread_shows(cx: &mut TestAppContext) {
    let (shell, _, cx) = shown(cx);
    let other = Card {
        agent: "task-2".into(),
        title: "Hotel in Porto".into(),
        ..card()
    };
    shell.update(cx, |shell, cx| {
        shell.set_task_cards(vec![card(), other.clone()], cx)
    });
    let reply = |cx: &mut VisualTestContext| {
        shell.read_with(cx, |shell, cx| {
            shell.talk.as_ref().unwrap().view.read(cx).reply.clone()
        })
    };
    let typed = |cx: &mut VisualTestContext| {
        let reply = reply(cx);
        reply.read_with(cx, |reply, _| reply.text().to_string())
    };
    let field = reply(cx);
    cx.update(|window, cx| window.focus(&field.focus_handle(cx), cx));
    cx.simulate_input("Also Porto");
    cx.simulate_keystrokes("shift-enter");
    cx.simulate_input("under 150");
    shell.update(cx, |shell, cx| shell.show_task("task-2".into(), cx));
    cx.run_until_parked();
    assert_eq!(typed(cx), "", "the other thread's field is its own");
    shell.update(cx, |shell, cx| shell.show_task("task-1".into(), cx));
    cx.run_until_parked();
    assert_eq!(typed(cx), "Also Porto\nunder 150");
    let field = reply(cx);
    cx.update(|window, cx| window.focus(&field.focus_handle(cx), cx));
    cx.simulate_input("!");
    assert_eq!(typed(cx), "Also Porto\nunder 150!", "the caret is after it");
    shell.update(cx, |shell, cx| shell.show_task("task-2".into(), cx));
    cx.run_until_parked();
    let kept = |cx: &mut VisualTestContext| shell.read_with(cx, |shell, _| shell.drafts.len());
    assert_eq!(kept(cx), 1);
    shell.update(cx, |shell, cx| {
        shell.set_task_cards(vec![other.clone()], cx)
    });
    cx.run_until_parked();
    assert_eq!(kept(cx), 0, "a gone thread's draft stayed");
}

#[gpui::test]
fn cmd_period_stops_the_thread_from_its_composer(cx: &mut TestAppContext) {
    let (shell, host, cx) = shown(cx);
    cx.update(|_, cx| crate::shell::agent_bar::bind(cx));
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let reply = view.read_with(cx, |view, _| view.reply.clone());
    cx.update(|window, cx| window.focus(&reply.focus_handle(cx), cx));
    cx.simulate_input("Ryanair");
    cx.simulate_keystrokes("shift-enter");
    cx.simulate_input("only");
    host.take();
    cx.simulate_keystrokes("cmd-.");
    cx.run_until_parked();
    assert!(host.take().contains(&"task task-1 Stop".to_string()));
    let typed = reply.read_with(cx, |reply, _| reply.text().to_string());
    assert_eq!(typed, "Ryanair\nonly", "⌘. leaves what's typed");
}

#[gpui::test]
fn a_queued_message_has_its_row_above_the_field(cx: &mut TestAppContext) {
    let (shell, host, cx) = shown(cx);
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let place = |what: &'static str, at: usize, cx: &mut gpui::VisualTestContext| {
        view.read_with(cx, |view, _| {
            view.queued_drawn.borrow().get(&(what, at)).copied()
        })
    };
    assert_eq!(place("send", 0, cx), None, "no queue, no row");
    shell.update(cx, |shell, cx| {
        let talk = Conversation {
            queued: vec!["Also Porto".into(), "And Faro".into()],
            ..conversation(1)
        };
        shell.set_conversation(Some(talk), cx);
    });
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    let (first, second) = (place("send", 0, cx).unwrap(), place("send", 1, cx).unwrap());
    let field = view
        .read_with(cx, |view, _| view.reply_drawn.get())
        .unwrap();
    assert!(
        first.bottom() <= second.top() && second.bottom() <= field.top(),
        "oldest first, over the field"
    );
    host.take();
    for (what, at, pressed) in [
        ("send", 1, "task task-1 SendQueued(1)"),
        ("remove", 0, "task task-1 RemoveQueued(0)"),
    ] {
        let at = place(what, at, cx).unwrap().center();
        cx.simulate_click(at, Modifiers::none());
        cx.run_until_parked();
        assert_eq!(host.take(), vec![pressed.to_string()], "{what}");
    }
    let reply = view.read_with(cx, |view, _| view.reply.clone());
    cx.update(|window, cx| window.focus(&reply.focus_handle(cx), cx));
    cx.simulate_input("too");
    let edit = place("edit", 0, cx).unwrap().center();
    cx.simulate_click(edit, Modifiers::none());
    cx.run_until_parked();
    assert_eq!(host.take(), vec!["task task-1 RemoveQueued(0)".to_string()]);
    let typed = reply.read_with(cx, |reply, _| reply.text().to_string());
    assert_eq!(typed, "Also Porto\ntoo");
}

#[gpui::test]
fn a_task_that_takes_a_reply_keeps_its_level_under_the_field(cx: &mut TestAppContext) {
    assert!(level_chip_with(IloKind::KeptHere, cx));
}

#[gpui::test]
fn a_task_whose_conversation_is_gone_has_no_level_row(cx: &mut TestAppContext) {
    assert!(!level_chip_with(IloKind::Gone, cx));
}

#[gpui::test]
fn a_task_that_wasnt_kept_has_no_level_row(cx: &mut TestAppContext) {
    assert!(!level_chip_with(IloKind::NotKept, cx));
}

fn helper(step: TraceStep) -> TraceItem {
    TraceItem::Helper {
        step,
        name: "".into(),
        tab: None,
        began: None,
        ended: None,
        steps: Vec::new(),
    }
}

#[test]
fn a_named_helpers_line_says_its_name_after_the_knot() {
    use super::{HelperPage, helper_line};
    let name = gpui::SharedString::from("Northwick Home price");
    let page = HelperPage {
        tab: 30,
        title: "Lamps".into(),
    };
    for running in [true, false] {
        let reading = step(10, "Reading shop.example", running);
        let line = helper_line(&reading, &name, Some(&page), None).expect("named");
        assert_eq!(line.text(), "Northwick Home price");
        assert_eq!((line.glyph, line.knot), (None, Some(running)));
    }
    let reading = step(10, "Reading shop.example", true);
    let line = helper_line(&reading, &name, None, None).expect("named");
    assert_eq!(line.text(), "Northwick Home price");
    let untitled = HelperPage {
        tab: 30,
        title: "".into(),
    };
    assert!(helper_line(&reading, &"".into(), Some(&untitled), None).is_none());
}

#[test]
fn a_helpers_time_counts_from_the_split_and_stops_as_it_ends() {
    use super::{helper_line, helper_time, pages, split_began};
    let split = std::time::Instant::now();
    let at = |seconds| split + std::time::Duration::from_secs(seconds);
    let started = |key, began: Option<std::time::Instant>| TraceItem::Helper {
        step: step(key, "Reading shop.example", true),
        name: "Hexa".into(),
        tab: None,
        began,
        ended: None,
        steps: Vec::new(),
    };
    let items = [
        TraceItem::Step(step(1, "Searched the web", false)),
        started(10, Some(at(4))),
        started(11, Some(split)),
        started(12, None),
    ];
    let paged = pages::paged(&items);
    let count = pages::split_at(&paged, 1).expect("a run of helpers");
    assert_eq!(split_began(&paged[1..1 + count]), Some(split));
    assert_eq!(split_began(&paged[..1]), None);

    assert_eq!(helper_time(split, None, at(21)), "21 s");
    assert_eq!(helper_time(split, None, at(72)), "1 min 12 s");
    assert_eq!(helper_time(split, Some(at(30)), at(500)), "30 s");
    assert_eq!(helper_time(split, None, split), "1 s");

    let reading = step(10, "Reading shop.example", true);
    let line = helper_line(&reading, &"Hexa".into(), None, Some("21 s".into())).expect("named");
    assert_eq!((line.title.as_ref(), line.note.as_ref()), ("Hexa", "21 s"));
    assert!(line.note_at_right());
}

#[test]
fn a_helper_with_no_name_has_no_line_until_its_page_has_a_title() {
    use super::{HelperPage, HelperRow, helper_row};
    let none = gpui::SharedString::default();
    let page = |title: &'static str| HelperPage {
        tab: 30,
        title: title.into(),
    };
    let began = step(10, "", true);
    assert!(matches!(
        helper_row(&began, &none, None, None),
        HelperRow::Nothing
    ));
    let untitled = page("");
    let row = helper_row(&began, &none, Some(&untitled), None);
    assert!(matches!(row, HelperRow::Nothing));
    let titled = page("Lamps · Northwick Home");
    for on in [&began, &step(11, "Reading shop.example", true)] {
        let HelperRow::Known(line) = helper_row(on, &none, Some(&titled), None) else {
            panic!("its page has a title");
        };
        assert_eq!(line.text(), "Lamps · Northwick Home");
    }
    let trace = Trace {
        key: 1,
        running: true,
        took: None,
        started: None,
        items: vec![helper(began.clone()), helper(began)],
    };
    assert_eq!(trace.helpers(), 2);
    let reading = step(11, "Reading shop.example", true);
    assert!(matches!(
        helper_row(&reading, &none, None, None),
        HelperRow::Step
    ));
    let row = helper_row(&step(10, "", true), &"Lamp prices".into(), None, None);
    assert!(matches!(row, HelperRow::Known(line) if line.text() == "Lamp prices"));
}

fn with_helpers(helpers: usize) -> Conversation {
    let mut talk = conversation(1);
    let items = (0..helpers)
        .map(|at| helper(step(10 + at, "Reading shop.example", true)))
        .chain([TraceItem::Step(step(0, "Reading reviews.example", true))]);
    talk.lines = vec![Line::Trace(Trace {
        key: 0,
        running: true,
        took: None,
        started: None,
        items: items.collect(),
    })];
    talk
}

fn its_trace(talk: &mut Conversation) -> &mut Trace {
    match &mut talk.lines[0] {
        Line::Trace(trace) => trace,
        line => panic!("{line:?}"),
    }
}

#[test]
fn a_steps_line_is_the_assistants_words_then_the_account() {
    let said = TraceStep {
        says: "Picking 16 GB and 512 GB".into(),
        description: "2 s".into(),
        ..step(0, "Chose “16 GB”", false)
    };
    let (title, note) = super::step_words(&said);
    assert_eq!(
        (title.as_ref(), note.as_ref()),
        ("Picking 16 GB and 512 GB", "Chose “16 GB”")
    );
    let alone = TraceStep {
        description: "3 s".into(),
        ..step(1, "Read brightcart.example", false)
    };
    let (title, note) = super::step_words(&alone);
    assert_eq!(
        (title.as_ref(), note.as_ref()),
        ("Read brightcart.example", "3 s")
    );
    let failed = TraceStep {
        says: "Trying the 1 TB model".into(),
        failed: true,
        ..step(2, "Couldn't choose: sold out", false)
    };
    let (title, note) = super::step_words(&failed);
    assert_eq!(
        (title.as_ref(), note.as_ref()),
        ("Trying the 1 TB model", "Couldn't choose: sold out")
    );
}

#[test]
fn a_stretchs_fold_says_weaving_then_what_it_did() {
    use super::{TraceLine, summary_line};
    for helpers in [0, 1, 4] {
        let mut talk = with_helpers(helpers);
        let trace = its_trace(&mut talk);
        let now = std::time::Instant::now();
        trace.started = Some(now - std::time::Duration::from_secs(72));
        assert_eq!(summary_line(trace, now).text(), "Weaving 1 min 12 s");
        (trace.running, trace.took) = (false, Some(41));
        let drawn = summary_line(trace, now).text();
        let summary = match helpers {
            4 => "Split into 4 strands",
            _ => "Ran 1 step",
        };
        assert_eq!(drawn, summary);
        assert!(!drawn.contains('\u{b7}'), "{drawn}");
    }
    let step = TraceLine::new(Fold::Step(1), "Read".into(), "shop.example".into());
    assert_eq!(step.text(), "Read shop.example");
}

#[test]
fn a_working_line_counts_the_tasks_helpers() {
    let summary = |talk: &mut Conversation| {
        let (title, counted) = its_trace(talk).summary();
        format!("{title} · {counted}")
    };
    assert_eq!(summary(&mut with_helpers(4)), "Working · 4 strands");
    assert_eq!(summary(&mut with_helpers(1)), "Working · 1 strand");
    assert_eq!(summary(&mut with_helpers(0)), "Working · 1 step");

    let mut talk = with_helpers(4);
    its_trace(&mut talk).items[1] = helper(step(11, "Read shop.example", false));
    its_trace(&mut talk).items[2] = helper(step(12, "Handed you shop.example", false));
    assert_eq!(summary(&mut talk), "Working · 4 strands");

    let over = its_trace(&mut talk);
    (over.running, over.took) = (false, Some(41));
    assert_eq!(summary(&mut talk), "Worked for 41 s · 4 strands");
}

#[gpui::test]
fn a_working_line_opens_to_a_line_for_each_helper(cx: &mut TestAppContext) {
    let (shell, _, cx) = shown(cx);
    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(with_helpers(4)), cx)
    });
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let draw = |cx: &mut VisualTestContext| {
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
    };
    let listed = |cx: &mut VisualTestContext| {
        view.read_with(cx, |view, _| {
            view.is_open(Fold::Trace(0), true)
                .then(|| view.heights.borrow()[&Fold::Trace(0)])
        })
    };
    draw(cx);
    assert_eq!(
        listed(cx),
        Some(lines_high(6.)),
        "the split's line, four helpers' lines and the task's own step"
    );

    let mut talk = with_helpers(5);
    its_trace(&mut talk).items[0] = helper(step(10, "Read shop.example", false));
    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
    draw(cx);
    assert_eq!(listed(cx), Some(lines_high(7.)));

    view.update(cx, |view, cx| view.toggle(Fold::Trace(0), true, cx));
    draw(cx);
    assert_eq!(listed(cx), None, "folded, it still listed them");
}

#[gpui::test]
fn the_stage_has_no_page_row_over_its_composer(cx: &mut TestAppContext) {
    let (shell, _host, cx) = shown(cx);
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let talk = conversation(3);
    assert!(super::under_way(&talk.lines).is_some(), "no step under way");
    assert_eq!(talk.on, Some(30), "the thread isn't on a page");
    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
    view.update(cx, |view, cx| {
        view.row_logged.set(None);
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(
        view.read_with(cx, |view, _| view.row_logged.get()),
        None,
        "a page row stood over the stage's composer"
    );
}

#[test]
fn the_page_row_names_only_the_step_under_way() {
    let said = |talk: &Conversation| super::under_way(&talk.lines).map(|step| step.title.clone());
    assert_eq!(
        said(&conversation(3)).as_deref(),
        Some("Opened skyscanner.net")
    );
    let mut ended = conversation(3);
    its_trace(&mut ended).items[2] = TraceItem::Step(step(2, "Handed you skyscanner.net", false));
    assert_eq!(said(&ended), None);
    let mut refused = conversation(3);
    let mut row = step(2, "Couldn't click “Pay”", false);
    row.failed = true;
    its_trace(&mut refused).items[2] = TraceItem::Step(row);
    assert_eq!(said(&refused), None);
}

#[gpui::test]
fn a_helpers_line_under_way_shimmers_unless_motion_is_reduced(cx: &mut TestAppContext) {
    let (shell, _, cx) = shown(cx);
    let mut talk = with_helpers(4);
    its_trace(&mut talk).items[4] = TraceItem::Step(step(0, "Read reviews.example", false));
    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(talk.clone()), cx)
    });
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let moving = |cx: &mut VisualTestContext| {
        cx.update(|_, cx| {
            let still = crate::motion::still(cx);
            view.read(cx).moving(still)
        })
    };
    assert!(!moving(cx), "a helper's line moved under Reduce Motion");
    cx.update(|_, cx| cx.set_reduce_motion(false));
    assert!(moving(cx), "a helper under way didn't shimmer");

    for at in 0..3 {
        its_trace(&mut talk).items[at] = helper(step(10 + at, "Read shop.example", false));
    }
    its_trace(&mut talk).items[3] = helper(step(13, "Handed you shop.example", false));
    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
    assert!(!moving(cx), "nothing is under way");
    cx.update(|_, cx| cx.set_reduce_motion(true));
}

#[gpui::test]
fn its_pages_are_live_in_the_rail_and_end_as_it_goes(cx: &mut TestAppContext) {
    let (shell, host, cx) = shown(cx);
    host.shows_tiles.set(Some(true));
    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(conversation(1)), cx)
    });
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let draw = |cx: &mut VisualTestContext| {
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        host.take()
    };
    let did = draw(cx);
    assert!(
        did.iter().any(|line| line.starts_with("tile 30 at ")),
        "not live in the rail: {did:?}"
    );

    let (_, at) = view.read_with(cx, |view, _| view.drawn.borrow()[0]);
    cx.simulate_click(at.center(), Modifiers::none());
    let did = draw(cx);
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.task_shown()),
        Some((3, Some(30)))
    );
    assert!(
        did.iter().any(|line| line.starts_with("tile 30 at ")),
        "the watch didn't grow the tile: {did:?}"
    );
    assert!(
        !did.contains(&"end tile 30".to_string()) && !did.contains(&"select 30".to_string()),
        "the watched page left its tile: {did:?}"
    );

    cx.simulate_keystrokes("escape");
    let did = draw(cx);
    assert!(
        did.iter().any(|line| line.starts_with("tile 30 at ")),
        "not back in its picture with its page back: {did:?}"
    );

    shell.update(cx, |shell, cx| shell.close_task(cx));
    cx.run_until_parked();
    assert!(
        host.take().contains(&"end tile 30".to_string()),
        "live with the task closed"
    );
}

#[gpui::test]
fn standing_on_a_page_ends_the_conversations_other_tiles(cx: &mut TestAppContext) {
    let (shell, host, cx) = shown(cx);
    host.shows_tiles.set(Some(true));
    let mut talk = conversation(1);
    talk.tabs = vec![(30, "tickets.example".into()), (31, "seats.example".into())];
    shell.update(cx, |shell, cx| {
        shell.set_tabs(
            3,
            Vec::new(),
            vec![30, 31],
            Vec::new(),
            Folders::default(),
            cx,
        );
        shell.set_conversation(Some(talk), cx);
    });
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let draw = |cx: &mut VisualTestContext| {
        shell.update(cx, |_, cx| cx.notify());
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        host.take()
    };
    let shown = |did: &[String], tab: u64| {
        did.iter()
            .any(|line| line.starts_with(&format!("tile {tab} at ")))
    };
    let ended = |did: &[String], tab: u64| did.contains(&format!("end tile {tab}"));
    let untouched = |did: &[String]| {
        !did.iter()
            .any(|line| ["select 30", "select 31", "show space 3"].contains(&line.as_str()))
    };
    let did = draw(cx);
    assert!(
        shown(&did, 30) && shown(&did, 31),
        "not both live in the rail: {did:?}"
    );

    let (_, at) = view.read_with(cx, |view, _| view.drawn.borrow()[0]);
    cx.simulate_click(at.center(), Modifiers::none());
    let did = draw(cx);
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.task_shown()),
        Some((3, Some(30)))
    );
    assert!(shell.read_with(cx, |shell, _| shell.task_standing()));
    assert!(
        ended(&did, 31),
        "the other page's tile stayed live beside the page stood on: {did:?}"
    );
    assert!(
        shown(&did, 30) && !ended(&did, 30),
        "the watched page left its tile: {did:?}"
    );
    assert!(untouched(&did), "a page was the window's: {did:?}");

    assert!(shell.update(cx, |shell, cx| shell.stand_on_task_page(31, None, None, cx)));
    let did = draw(cx);
    assert!(
        ended(&did, 30),
        "the page left behind kept its tile: {did:?}"
    );
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.task_shown()),
        Some((3, Some(31)))
    );
    assert!(
        shown(&did, 31) && !ended(&did, 31),
        "the page stood on isn't in its tile: {did:?}"
    );
    assert!(untouched(&did), "a page was the window's: {did:?}");
    let did = draw(cx);
    assert!(
        !did.iter().any(|line| line.contains("tile")),
        "a tile was asked for again: {did:?}"
    );
}

#[gpui::test]
fn a_refused_close_brings_the_watched_tile_back(cx: &mut TestAppContext) {
    use crate::shell::{DialogKind, PageDialog, PageReply};
    let (shell, host, cx) = shown(cx);
    host.shows_tiles.set(Some(true));
    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(conversation(1)), cx)
    });
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let draw = |cx: &mut VisualTestContext| {
        shell.update(cx, |_, cx| cx.notify());
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        host.take()
    };
    draw(cx);
    let (_, at) = view.read_with(cx, |view, _| view.drawn.borrow()[0]);
    cx.simulate_click(at.center(), Modifiers::none());
    draw(cx);

    shell.update(cx, |shell, cx| shell.run(Command::CloseWindow, "ui", cx));
    let did = draw(cx);
    assert!(
        !did.contains(&"end tile 30".to_string()),
        "the tile ended for the close: {did:?}"
    );
    let dialog = PageDialog {
        id: 7,
        kind: DialogKind::Leave,
        title: "".into(),
        message: "".into(),
        text: "".into(),
        accept: "Leave".into(),
        cancel: "Stay".into(),
        check: "".into(),
        username: "".into(),
        password: "".into(),
    };
    shell.update(cx, |shell, cx| shell.set_page_dialog(10, Some(dialog), cx));
    draw(cx);
    let stay = PageReply {
        accept: false,
        text: String::new(),
        password: String::new(),
        checked: false,
    };
    shell.update(cx, |shell, cx| shell.answer_page_dialog(10, 7, stay, cx));
    let did = draw(cx);
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.task_shown()),
        Some((3, Some(30))),
        "Stay didn't bring the page watched back: {did:?}"
    );
    assert!(
        did.iter().any(|line| line.starts_with("tile 30 at ")),
        "the page watched isn't its tile again: {did:?}"
    );
    assert!(
        !did.contains(&"select 30".to_string()),
        "the window showed the agent's tab: {did:?}"
    );
}

#[gpui::test]
fn only_a_picture_wholly_in_the_rails_view_is_live(cx: &mut TestAppContext) {
    use crate::tokens::shell::task::RAIL_BREAKPOINT;
    use gpui::size;
    let (shell, host, cx) = shown(cx);
    host.shows_tiles.set(Some(true));
    cx.simulate_resize(size(px(RAIL_BREAKPOINT - 100.), px(900.)));
    let mut talk = conversation(1);
    talk.tabs = (30..36)
        .map(|tab| (tab, "tickets.example".into()))
        .collect();
    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let live = |cx: &mut VisualTestContext| {
        for _ in 0..2 {
            view.update(cx, |_, cx| cx.notify());
            cx.run_until_parked();
        }
        let did = host.take();
        let shown = |tab: u64| {
            did.iter()
                .any(|line| line.starts_with(&format!("tile {tab} at ")))
        };
        let ended = |tab: u64| did.contains(&format!("end tile {tab}"));
        (did.clone(), shown(30), shown(35), ended(30))
    };
    let (did, first, last, _) = live(cx);
    assert!(first, "the first picture isn't live: {did:?}");
    assert!(!last, "a picture past the row's edge is live: {did:?}");

    view.update(cx, |view, _| {
        view.rail_scroll
            .set_offset(gpui::point(px(-10_000.), px(0.)))
    });
    let (did, _, last, first_ended) = live(cx);
    assert!(last, "the last picture isn't live, scrolled to: {did:?}");
    assert!(
        first_ended,
        "the first picture, scrolled away, is still live: {did:?}"
    );
}

#[gpui::test]
fn a_watch_from_any_door_is_a_tile_and_a_handoff_leaves_the_reply_field(cx: &mut TestAppContext) {
    use crate::agents::Status;
    let (shell, host, cx) = shown(cx);
    host.shows_tiles.set(Some(true));
    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(conversation(1)), cx)
    });
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let draw = |cx: &mut VisualTestContext| {
        view.update(cx, |_, cx| cx.notify());
        shell.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        host.take()
    };
    draw(cx);

    assert!(shell.update(cx, |shell, cx| {
        shell.watch_task_page(30, Default::default(), None, false, cx)
    }));
    let did = draw(cx);
    assert!(
        did.iter().any(|line| line.starts_with("tile 30 at ")),
        "the watch didn't grow the tile: {did:?}"
    );
    assert!(
        !did.contains(&"select 30".to_string()),
        "a page only watched is the window's: {did:?}"
    );

    let reply = view.read_with(cx, |view, cx| view.reply.focus_handle(cx));
    cx.update(|window, cx| window.focus(&reply, cx));
    cx.simulate_input("Ryanair");
    draw(cx);
    let held = Status {
        agent: "task-1".into(),
        name: "Claude".into(),
        space: 3,
        doing: "".into(),
        held: vec![(30, "Sign in".into())],
    };
    shell.update(cx, |shell, cx| shell.set_agent_status(vec![held], cx));
    let mut did = draw(cx);
    shell.update(cx, |shell, _| shell.age_watch_press());
    did.extend(draw(cx));
    assert!(
        !did.iter().any(|line| line.starts_with("focus page")),
        "{did:?}"
    );
    assert!(cx.update(|window, _| reply.is_focused(window)), "{did:?}");
    assert_eq!(
        view.read_with(cx, |view, cx| view.reply.read(cx).text().to_string()),
        "Ryanair"
    );
}

fn standing_on_page_30(
    card: Card,
    lines: Vec<Line>,
    cx: &mut TestAppContext,
) -> (
    Entity<Shell>,
    Rc<Recorder>,
    Entity<super::TalkView>,
    &mut VisualTestContext,
) {
    let (shell, host, cx) = shown_with(card, cx);
    host.shows_tiles.set(Some(true));
    let talk = Conversation {
        lines,
        ..conversation(1)
    };
    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    assert!(shell.update(cx, |shell, cx| {
        shell.watch_task_page(30, Default::default(), None, false, cx)
    }));
    view.update(cx, |_, cx| cx.notify());
    shell.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    assert!(
        shell.read_with(cx, |shell, _| shell.task_standing()),
        "the watch doesn't stand on the page"
    );
    (shell, host, view, cx)
}

fn focus_key_heard(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Vec<String> {
    crate::heard::listen();
    shell.update(cx, |shell, cx| {
        shell.run(Command::FocusAgentQuestion, "ui", cx)
    });
    cx.run_until_parked();
    (crate::heard::take().into_iter())
        .filter(|line| line.starts_with("browser: focus key leaves task page "))
        .collect()
}

#[gpui::test]
fn standing_on_a_page_the_focus_key_takes_the_question_asked(cx: &mut TestAppContext) {
    let asked = Line::Ilo(IloLine {
        key: 7,
        kind: IloKind::Stopped {
            tab: 30,
            at: "Place order".into(),
            doing: "clicking “Place order”".into(),
            why: Why::Order,
            tier: Tier::Work,
            count: 1,
        },
        settled: false,
    });
    let (shell, _host, view, cx) = standing_on_page_30(card(), vec![asked], cx);
    let left = focus_key_heard(&shell, cx);
    assert_eq!(view.read_with(cx, |view, _| view.ilo_ring(7)), Some(0));
    assert_eq!(left, Vec::<String>::new(), "the key left the page");
    assert!(shell.read_with(cx, |shell, _| shell.task_standing()));
    let reply = view.read_with(cx, |view, cx| view.reply.focus_handle(cx));
    assert!(
        !cx.update(|window, _| reply.is_focused(window)),
        "the field took the keyboard from the question"
    );
}

#[gpui::test]
fn standing_on_a_page_the_focus_key_takes_the_field_with_nothing_asked(cx: &mut TestAppContext) {
    let (shell, host, view, cx) = standing_on_page_30(card(), Vec::new(), cx);
    let reply = view.read_with(cx, |view, cx| view.reply.focus_handle(cx));
    let window_own = shell.read_with(cx, |shell, _| shell.focus_handle.clone());
    cx.update(|window, cx| window.focus(&window_own, cx));
    assert!(!cx.update(|window, _| reply.is_focused(window)));
    host.take();
    let left = focus_key_heard(&shell, cx);
    assert!(
        cx.update(|window, _| reply.is_focused(window)),
        "the key didn't give the panel's field the keyboard"
    );
    assert!(
        host.take().contains(&"focus ui".to_string()),
        "the keyboard wasn't taken from the page"
    );
    assert_eq!(left, Vec::<String>::new(), "the key left the page");
    assert!(shell.read_with(cx, |shell, _| shell.task_standing()));
    assert!(view.read_with(cx, |view, _| view.ilo_keys.is_none()));
}

#[gpui::test]
fn standing_on_a_page_the_focus_key_leaves_it_where_the_panel_has_neither(cx: &mut TestAppContext) {
    let outside = Card {
        replies: false,
        ..card()
    };
    let (shell, _host, view, cx) = standing_on_page_30(outside, Vec::new(), cx);
    assert!(!view.read_with(cx, |view, _| view.takes_reply()));
    let left = focus_key_heard(&shell, cx);
    assert_eq!(left, ["browser: focus key leaves task page 30"]);
    assert!(
        !shell.read_with(cx, |shell, _| shell.task_standing()),
        "the page is still stood on"
    );
    assert_eq!(focus_key_heard(&shell, cx), Vec::<String>::new());
}

fn folder_chip_with(
    talk: Conversation,
    cx: &mut TestAppContext,
) -> (
    Option<gpui::Bounds<gpui::Pixels>>,
    Rc<Recorder>,
    &mut VisualTestContext,
) {
    let (shell, host, cx) = shown(cx);
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(talk), cx);
    });
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    let drawn = view.read_with(cx, |view, _| view.folder_drawn.get());
    (drawn, host, cx)
}

#[gpui::test]
fn the_folder_a_task_holds_is_under_its_reply_field_with_revoke(cx: &mut TestAppContext) {
    let talk = Conversation {
        folder: Some("Notes".into()),
        ..conversation(0)
    };
    let (drawn, host, cx) = folder_chip_with(talk, cx);
    let chip = drawn.expect("the folder's chip under the reply field");
    host.take();
    cx.simulate_click(chip.center(), Modifiers::none());
    let menu = host
        .menus
        .borrow()
        .last()
        .cloned()
        .expect("the chip's menu");
    assert_eq!(menu, vec![("Revoke".into(), true)], "the folder's one act");
    cx.update(|_, cx| host.choose("Revoke", cx));
    assert!(
        host.take()
            .contains(&"task task-1 RevokeFolder".to_string()),
        "Revoke didn't take the task's folder back"
    );
}

#[gpui::test]
fn a_task_without_a_folder_has_no_folder_chip(cx: &mut TestAppContext) {
    let (drawn, _, _) = folder_chip_with(conversation(0), cx);
    assert!(drawn.is_none(), "a folder chip for a task that holds none");
}

fn page_in(trouble: Trouble) -> Page {
    Page {
        url: "https://skyscanner.net/".into(),
        trouble,
        ..Page::default()
    }
}

#[gpui::test]
fn a_rail_tile_whose_page_died_has_the_cards_glyph_until_it_loads_again(cx: &mut TestAppContext) {
    let (shell, host, cx) = shown(cx);
    host.shows_tiles.set(Some(true));
    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(conversation(1)), cx)
    });
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let draw = |cx: &mut VisualTestContext| {
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        host.take()
    };
    let glyph = |cx: &mut VisualTestContext| {
        view.read_with(cx, |view, _| {
            let drawn = view.crashed_drawn.borrow();
            drawn.iter().find(|(tab, _)| *tab == 30).map(|(_, at)| *at)
        })
    };
    let asked = |did: &[String], what: &str| did.iter().any(|line| line.starts_with(what));
    let did = draw(cx);
    assert!(asked(&did, "tile 30 at "), "not live in the rail: {did:?}");
    assert_eq!(glyph(cx), None, "a live page's tile has the glyph");

    shell.update(cx, |shell, cx| {
        shell.set_page(30, page_in(Trouble::Crashed), cx)
    });
    let did = draw(cx);
    let (_, tile) = view.read_with(cx, |view, _| view.drawn.borrow()[0]);
    let at = glyph(cx).expect("a dead page's tile has no glyph");
    let off = at.center() - tile.center();
    assert!(
        off.x.abs() <= px(0.5) && off.y.abs() <= px(0.5),
        "not in its picture's middle: {at:?} in {tile:?}"
    );
    assert!(
        !asked(&did, "tile 30 at ")
            && !asked(&did, "end tile 30")
            && !asked(&did, "task picture 30"),
        "a dead page's tile was moved, ended or pictured: {did:?}"
    );

    cx.simulate_click(tile.center(), Modifiers::none());
    let did = draw(cx);
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.task_shown()),
        Some((3, Some(30))),
        "a click on a dead page's tile didn't show it large"
    );
    assert!(
        shell.read_with(cx, |shell, _| shell.crash_cards.contains_key(&30)),
        "shown large, the dead page has no card"
    );
    assert!(!asked(&did, "end tile 30"), "the tile ended: {did:?}");
    cx.simulate_keystrokes("escape");
    draw(cx);
    assert!(
        glyph(cx).is_some(),
        "back in the rail, still dead, no glyph"
    );

    shell.update(cx, |shell, cx| {
        shell.set_page(30, page_in(Trouble::Fine), cx)
    });
    let did = draw(cx);
    assert_eq!(
        glyph(cx),
        None,
        "the glyph stayed on a page that loaded again"
    );
    assert!(
        !asked(&did, "end tile 30"),
        "loaded again, its tile ended: {did:?}"
    );
}

#[gpui::test]
fn a_dead_pages_tile_leaves_its_word_out_until_it_loads_again(cx: &mut TestAppContext) {
    let mut working = card();
    working.pages = vec![30, 31];
    let (shell, _, cx) = shown_with(working, cx);
    let mut talk = conversation(1);
    talk.tabs = vec![(30, "tickets.example".into()), (31, "seats.example".into())];
    shell.update(cx, |shell, cx| {
        let folders = Folders::default();
        shell.set_tabs(3, Vec::new(), vec![30, 31], Vec::new(), folders, cx);
        shell.set_conversation(Some(talk), cx)
    });
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let mut says = |trouble: Option<Trouble>, cx: &mut VisualTestContext| {
        if let Some(trouble) = trouble {
            shell.update(cx, |shell, cx| shell.set_page(30, page_in(trouble), cx));
        }
        for _ in 0..2 {
            view.update(cx, |_, cx| cx.notify());
            shell.update(cx, |_, cx| cx.notify());
            cx.run_until_parked();
        }
        view.read_with(cx, |view, _| {
            [30, 31].map(|tab| view.said_logged.borrow().get(&tab).map(|(says, _)| *says))
        })
    };
    assert_eq!(says(None, cx), [Some("Working"); 2]);
    assert_eq!(
        says(Some(Trouble::Crashed), cx),
        [Some(""), Some("Working")],
        "a dead page's tile kept its word"
    );
    assert_eq!(
        says(Some(Trouble::Fine), cx),
        [Some("Working"); 2],
        "loaded again, its word didn't come back"
    );
}

#[gpui::test]
fn an_empty_picture_at_a_dead_tiles_end_leaves_the_one_the_rail_had(cx: &mut TestAppContext) {
    let (shell, host, cx) = shown(cx);
    host.shows_tiles.set(Some(true));
    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(conversation(1)), cx)
    });
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let request = picture_request(&shell, 30, cx);
    let picture = PagePicture::from_bgra(vec![255; 4 * 4], 2, 2);
    shell.update(cx, |shell, cx| shell.page_pictured(request, picture, cx));
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    let held = |cx: &mut VisualTestContext| {
        view.read_with(cx, |view, _| {
            let held = view.pictures.iter().find(|(tab, ..)| *tab == 30);
            held.and_then(|(.., picture)| picture.as_ref().map(PagePicture::size))
        })
    };
    assert_eq!(held(cx), Some((2., 2.)));

    shell.update(cx, |shell, cx| {
        shell.set_page(30, page_in(Trouble::Crashed), cx)
    });
    let tiles = view.read_with(cx, |view, _| view.tiles.clone());
    cx.update(|_, cx| tiles.end_all(cx));
    let asked = tiles.asked_at_ends();
    assert_eq!(asked.len(), 1, "the tile's end asked for no picture");
    shell.update(cx, |shell, cx| shell.page_pictured(asked[0], None, cx));
    assert_eq!(
        held(cx),
        Some((2., 2.)),
        "an empty picture took the place of the one the rail had"
    );
}

#[gpui::test]
fn a_stretch_at_work_stands_open_with_its_steps_flat(cx: &mut TestAppContext) {
    use crate::agents::task::OnPage;
    let (shell, _, cx) = shown(cx);
    let on = |key: usize, tab: Option<u64>, site: &str, went: bool, running: bool| {
        TraceItem::Step(TraceStep {
            page: Some(OnPage {
                tab,
                site: site.to_string().into(),
                title: "".into(),
                went,
            }),
            ..step(key, &format!("step {key}"), running)
        })
    };
    let mut talk = conversation(1);
    talk.lines = vec![Line::Trace(Trace {
        key: 0,
        running: true,
        took: None,
        started: None,
        items: vec![
            on(0, None, "a.example", true, false),
            on(1, Some(30), "a.example", false, false),
            on(2, Some(30), "a.example", false, false),
            on(3, Some(30), "b.example", true, false),
            on(4, Some(30), "b.example", false, true),
        ],
    })];
    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let draw = |cx: &mut VisualTestContext| {
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
    };
    let height = |cx: &mut VisualTestContext| {
        view.read_with(cx, |view, _| {
            (view.is_open(Fold::Trace(0), true))
                .then(|| view.heights.borrow().get(&Fold::Trace(0)).copied())
        })
    };
    let flat = Some(Some(lines_high(5.)));
    draw(cx);
    assert_eq!(
        height(cx),
        flat,
        "at work, the stretch isn't open to its five steps alone, going to each page among them"
    );

    view.update(cx, |view, cx| view.toggle(Fold::Trace(0), true, cx));
    draw(cx);
    assert_eq!(height(cx), None, "the user's click didn't fold it");
    view.update(cx, |view, cx| view.toggle(Fold::Trace(0), true, cx));
    draw(cx);
    assert_eq!(
        height(cx),
        flat,
        "opened again, it isn't the same five lines"
    );
}

#[test]
fn a_stretchs_summary_is_its_searches_and_pages_or_how_many_steps_it_ran() {
    use crate::agents::task::Folded;
    use crate::agents::tools::StepKind::*;
    let split = |helpers, kinds: Vec<_>, read| {
        let folded = Folded {
            kinds,
            apart: Vec::new(),
            read,
        };
        super::words::summary(&folded, helpers, 75)
    };
    let summary = |kinds, read| split(0, kinds, read);
    assert_eq!(
        summary(vec![(Searched, 1)], 0).as_deref(),
        Some("Searched the web")
    );
    assert_eq!(
        summary(vec![(Searched, 2), (Clicked, 4), (Opened, 3), (Read, 5)], 2).as_deref(),
        Some("Searched the web 2 times, opened 3 pages, read 2 pages")
    );
    assert_eq!(
        summary(vec![(Read, 1), (Opened, 1)], 1).as_deref(),
        Some("Read 1 page, opened 1 page"),
        "in the order each came"
    );
    assert_eq!(
        summary(vec![(Opened, 1), (Read, 2)], 0).as_deref(),
        Some("Opened 1 page"),
        "a page opened and read counts as opened"
    );
    assert_eq!(
        summary(vec![(Clicked, 2), (Thought, 3), (Typed, 1)], 0).as_deref(),
        Some("Ran 3 steps")
    );
    assert_eq!(
        summary(vec![(Clicked, 1), (Thought, 2)], 0).as_deref(),
        Some("Ran 1 step")
    );
    assert_eq!(
        summary(vec![(Thought, 2)], 0).as_deref(),
        Some("Thought for 1 min 15 s"),
        "thoughts alone say how long the stretch took"
    );
    assert_eq!(
        split(2, vec![(Read, 2)], 2).as_deref(),
        Some("Split into 2 strands, read 2 pages")
    );
    assert_eq!(
        split(3, vec![(Searched, 1), (Opened, 2), (Read, 3)], 1).as_deref(),
        Some("Split into 3 strands, searched the web, opened 2 pages"),
        "the split counts toward the three"
    );
    assert_eq!(summary(Vec::new(), 0), None);
}

#[gpui::test]
fn the_copy_button_copies_the_answers_markdown(cx: &mut TestAppContext) {
    let (shell, _, cx) = shown(cx);
    let mut talk = conversation(1);
    talk.lines.push(Line::Said(
        "**Two** shows at [MAAT](https://maat.pt)".into(),
    ));
    talk.finished = vec![(1, "18:00".into())];
    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    view.update(cx, |view, cx| view.copy_answer(1, cx));
    let copied = cx.read(|cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(
        copied.as_deref(),
        Some("**Two** shows at [MAAT](https://maat.pt)")
    );
}

#[test]
fn a_copied_answer_keeps_its_links_addresses() {
    let copied = super::plain(
        "See [the agenda](https://ccb.pt/agenda) and https://maat.pt\n- [MAAT](https://maat.pt)",
    );
    assert_eq!(
        copied,
        "See the agenda (https://ccb.pt/agenda) and https://maat.pt\n\u{2022} MAAT (https://maat.pt)"
    );
}

#[test]
fn an_answers_link_shows_its_page_or_opens_the_web() {
    use super::Linked;
    let pages = [(30, "https://maat.pt/".into())];
    let to = |url: &str| super::linked_to(&pages, &url.into());
    assert_eq!(to("https://maat.pt"), Some(Linked::Page(30)));
    assert_eq!(
        to("https://elsewhere.example/a"),
        Some(Linked::Web("https://elsewhere.example/a".into()))
    );
    assert_eq!(
        to("http://elsewhere.example/"),
        Some(Linked::Web("http://elsewhere.example/".into()))
    );
    assert_eq!(to("file:///etc/hosts"), None);
    assert_eq!(to("javascript:alert(1)"), None);
}

#[gpui::test]
fn a_web_links_click_opens_a_tab_of_the_users_space(cx: &mut TestAppContext) {
    let (shell, host, cx) = shown(cx);
    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(conversation(1)), cx)
    });
    cx.run_until_parked();
    host.take();
    shell.update(cx, |shell, cx| {
        shell.open_link("https://elsewhere.example/a", cx)
    });
    assert_eq!(
        host.opened_pages.borrow().as_slice(),
        ["https://elsewhere.example/a"]
    );
    let calls = host.take();
    assert!(
        !calls.iter().any(|call| call.starts_with("task")),
        "the thread was asked something: {calls:?}"
    );
}

#[test]
fn a_link_whose_words_name_another_host_draws_its_real_address() {
    let drawn = |source: &str| match super::markdown::blocks(source).remove(0) {
        super::markdown::Block::Paragraph(text) => super::honest(text),
        other => panic!("not a paragraph: {other:?}"),
    };
    let swapped = drawn("Pay at **[bank.example](https://evil.example/pay)** now");
    assert_eq!(swapped.text, "Pay at https://evil.example/pay now");
    assert_eq!(swapped.links.len(), 1);
    let (range, url) = &swapped.links[0];
    assert_eq!(&swapped.text[range.clone()], url.as_ref());
    assert!(
        swapped
            .styled
            .iter()
            .any(|(each, _)| &swapped.text[each.clone()] == url.as_ref())
    );
    let same = drawn("[www.maat.pt](https://maat.pt/agenda)");
    assert_eq!(same.text, "www.maat.pt");
    let words = drawn("[the agenda](https://ccb.pt/agenda)");
    assert_eq!(words.text, "the agenda");
    assert_eq!(
        super::plain("[bank.example](https://evil.example/pay)"),
        "https://evil.example/pay"
    );
}

#[test]
fn a_links_sign_in_part_is_never_opened_or_drawn() {
    let drawn = |source: &str| match super::markdown::blocks(source).remove(0) {
        super::markdown::Block::Paragraph(text) => super::honest(text),
        other => panic!("not a paragraph: {other:?}"),
    };
    let words = drawn("[the shop](https://me:hunter2@shop.example/a)");
    assert_eq!(words.text, "the shop");
    assert_eq!(words.links[0].1.as_ref(), "https://shop.example/a");
    let pages = [(30, "https://shop.example/b".into())];
    assert!(matches!(
        super::linked_to(&pages, &words.links[0].1),
        Some(super::Linked::Web(url)) if url.as_ref() == "https://shop.example/a"
    ));
    let address = drawn("[https://me:hunter2@shop.example/a](https://me:hunter2@shop.example/a)");
    assert_eq!(address.text, "https://shop.example/a");
    let (range, url) = &address.links[0];
    assert_eq!(&address.text[range.clone()], url.as_ref());
    for copied in [
        super::plain("See [the shop](https://me:hunter2@shop.example/a)."),
        super::source(
            "See [the shop](https://me:hunter2@shop.example/a) or <https://me:hunter2@shop.example/b>.",
        ),
    ] {
        assert!(
            !copied.contains("hunter2") && !copied.contains("me:"),
            "{copied}"
        );
    }
    let (host, rest) = super::link_tip("https://me:hunter2@shop.example/a").unwrap();
    assert!(!format!("{host}{rest}").contains("hunter2"));
}

#[test]
fn a_web_links_tooltip_is_its_address_plain_and_cut() {
    let (host, rest) = super::link_tip("https://maat.pt/agenda?day=sat").unwrap();
    assert_eq!(
        (host.as_ref(), rest.as_ref()),
        ("maat.pt", "/agenda?day=sat")
    );
    let long = format!("https://maat.pt/{}", "a".repeat(30) + &"z".repeat(30));
    let (_, rest) = super::link_tip(&long).unwrap();
    assert_eq!(rest.chars().count(), 48);
    assert!(
        rest.starts_with("/aaa") && rest.ends_with("zzz") && rest.contains('\u{2026}'),
        "{rest}"
    );
    let (host, rest) = super::link_tip("https://MAAT.PT/Agenda").unwrap();
    assert_eq!((host.as_ref(), rest.as_ref()), ("maat.pt", "/Agenda"));
    let long = format!("https://{}.example/", "h".repeat(80));
    let (host, _) = super::link_tip(&long).unwrap();
    assert_eq!(host.chars().count(), 48);
    assert!(
        host.ends_with("h.example") && host.contains('\u{2026}'),
        "{host}"
    );
}

#[test]
fn the_answers_links_go_only_to_the_threads_pages() {
    let pages = [
        (30, "https://maat.pt/".into()),
        (31, "https://ccb.pt/agenda".into()),
    ];
    assert_eq!(super::thread_tab(&pages, "https://maat.pt"), Some(30));
    assert_eq!(
        super::thread_tab(&pages, "https://ccb.pt/agenda#today"),
        Some(31)
    );
    assert_eq!(super::thread_tab(&pages, "https://ccb.pt/"), None);
    assert_eq!(
        super::thread_tab(&pages, "https://elsewhere.example/"),
        None
    );
}

#[gpui::test]
fn the_panels_page_row_names_the_step_under_way_on_the_page_shown(cx: &mut TestAppContext) {
    let (shell, _host, cx) = shown(cx);
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let case = |talk: Conversation, cx: &mut VisualTestContext| {
        shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
        watch_page(&shell, cx);
        view.read_with(cx, |view, _| view.page_row_for(30, None).case)
    };
    let working = case(conversation(3), cx).expect("no row on the page the thread works on");
    assert!(working.said().is_some(), "the row doesn't name the step");
    assert_eq!(working.button(), None, "a button in the page's row");

    let mut elsewhere = conversation(3);
    elsewhere.on = None;
    assert_eq!(case(elsewhere, cx), None, "a row for a page it isn't on");
    let mut done = conversation(3);
    done.stoppable = false;
    assert_eq!(case(done, cx), None, "a row with nothing under way");
}

#[test]
fn a_threads_primary_is_never_the_spaces_colour() {
    use crate::palette::{Palette, Tone, contrast};
    use crate::theme::{Appearance, Theme};
    for tone in [Tone::Dark, Tone::Light] {
        let first = super::primary(Palette::of(None, tone));
        for appearance in Appearance::ALL {
            for (x, y) in [(0.7, 0.), (-0.7, 0.), (0., 0.7), (0., -0.7), (0.5, 0.5)] {
                let theme = Theme {
                    appearance,
                    ..Theme::at(x, y)
                };
                let palette = Palette::of(Some(&theme), tone);
                let (fill, ink) = super::primary(palette);
                assert_eq!((fill, ink), first, "{tone:?} {x},{y}");
                assert_ne!(fill, gpui::Hsla::from(palette.accent), "{tone:?} {x},{y}");
                let ratio = contrast(gpui::Rgba::from(ink), gpui::Rgba::from(fill));
                assert!(ratio >= 4.5, "{ratio:.2}:1");
            }
        }
    }
}

#[test]
fn what_came_of_a_step_sits_at_the_columns_right() {
    use super::TraceLine;
    let line = |fold| TraceLine::new(fold, "Opened tickets.example".into(), "2 s".into());
    assert!(line(Fold::Step(1)).note_at_right());
    let mut head = line(Fold::Trace(0));
    head.head = Some(true);
    let mut joined = line(Fold::Trace(0));
    joined.joined = true;
    for kept in [head, joined] {
        assert!(!kept.note_at_right());
    }
}

#[test]
fn said_words_between_steps_are_in_the_texts_ink() {
    use crate::palette::{Palette, Tone, contrast, over};
    for tone in [Tone::Dark, Tone::Light] {
        let palette = Palette::of(None, tone);
        let ink = super::said_ink(&palette);
        assert_ne!(ink, palette.gray(crate::shell::SECONDARY), "{tone:?}");
        let quiet = crate::tokens::shell::conversation::TRACE_INK;
        assert_ne!(ink, palette.gray(quiet), "{tone:?}");
        let ground = gpui::Rgba {
            a: 1.,
            ..palette.underlay
        };
        let ink = gpui::Rgba::from(ink);
        let ratio = contrast(over(ground, gpui::Rgba { a: 1., ..ink }, ink.a), ground);
        assert!(ratio >= 7., "{tone:?} {ratio:.2}:1");
    }
}

#[test]
fn a_failed_line_wears_no_red() {
    use super::TraceLine;
    use crate::palette::{Palette, Tone};
    use crate::tokens::shell::conversation::TRACE_INK;
    let step = || {
        let why = "There's no element e7 on the page.";
        let mut line = TraceLine::new(Fold::Step(1), "Couldn't click “Pay”".into(), why.into());
        line.glyph = Some("icons/x.svg");
        line
    };
    let opens = || TraceLine {
        chevron: Some(0.),
        ..step()
    };
    let unstarted = || TraceLine::new(Fold::Trace(0), "Couldn't start".into(), "".into());
    for tone in [Tone::Dark, Tone::Light] {
        let palette = Palette::of(None, tone);
        let ink = gpui::Hsla::from(palette.ink);
        let lines: [&dyn Fn() -> TraceLine; 3] = [&step, &opens, &unstarted];
        for line in lines {
            let failed = TraceLine {
                failed: true,
                ..line()
            };
            let inks = failed.inks(&palette);
            assert_eq!(
                inks,
                line().inks(&palette),
                "{tone:?}: a failed line's own ink"
            );
            assert_eq!(
                inks.note,
                palette.gray(TRACE_INK),
                "{tone:?}: why in text-2"
            );
            let drawn = [
                Some(inks.words),
                Some(inks.note),
                Some(inks.glyph),
                inks.pointed,
            ];
            for colour in drawn.into_iter().flatten() {
                let opaque = gpui::Hsla { a: ink.a, ..colour };
                assert_eq!(opaque, ink, "{tone:?}: a colour that isn't the text's");
            }
        }
        assert!(
            (TraceLine {
                failed: true,
                ..opens()
            })
            .inks(&palette)
            .pointed
            .is_some(),
            "{tone:?}: under the pointer it lights as any line that opens"
        );
    }
}

#[test]
fn a_still_step_under_way_holds_at_the_titles_ink() {
    use super::{TITLE, TraceLine};
    use crate::palette::{Palette, Tone};
    use crate::tokens::shell::conversation::TRACE_INK;
    for tone in [Tone::Dark, Tone::Light] {
        let palette = Palette::of(None, tone);
        let line = || {
            TraceLine::new(
                Fold::Step(1),
                "Picking 16 GB".into(),
                "Choosing “16 GB”".into(),
            )
        };
        let still = TraceLine {
            shimmers: Some(None),
            ..line()
        }
        .inks(&palette);
        assert_eq!(
            (still.words, still.note),
            (palette.text(TITLE), palette.text(TITLE)),
            "{tone:?}"
        );
        let done = line().inks(&palette);
        assert_eq!(
            done.note,
            palette.gray(TRACE_INK),
            "{tone:?}: done, the account in text-2"
        );
    }
}

#[test]
fn a_users_message_in_the_panel_fits_its_column() {
    let (panel, stage) = (super::Bubble::of(true), super::Bubble::of(false));
    for bubble in [panel, stage] {
        assert!(
            0. < bubble.share && bubble.share <= 1.,
            "{bubble:?} isn't a share of its column"
        );
    }
    assert!(panel.text < stage.text && panel.line < stage.line);
}

fn standing_with(
    card: Card,
    talk: Conversation,
    cx: &mut TestAppContext,
) -> (
    Entity<Shell>,
    Rc<Recorder>,
    Entity<super::TalkView>,
    &mut VisualTestContext,
) {
    let (shell, host, cx) = shown_with(card, cx);
    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
    watch_page(&shell, cx);
    shell.update(cx, |shell, cx| {
        shell.set_space(3, cx);
        shell.set_selected(30, cx);
    });
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    redraw(&shell, &view, cx);
    assert!(shell.read_with(cx, |shell, _| shell.task_standing()));
    (shell, host, view, cx)
}

#[gpui::test]
fn the_panel_heads_button_of_its_other_page_stands_on_it(cx: &mut TestAppContext) {
    let talk = Conversation {
        tabs: vec![(30, "skyscanner.net".into()), (31, "maat.pt".into())],
        ..conversation(3)
    };
    let (shell, host, view, cx) = standing_with(card(), talk, cx);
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
    redraw(&shell, &view, cx);
    host.take();
    view.update(cx, |view, cx| view.stand(31, cx));
    cx.run_until_parked();
    assert_eq!(
        shell.read_with(cx, |shell, _| shell.task_shown()),
        Some((3, Some(31)))
    );
    assert!(host.take().contains(&"select 31".to_string()));
}

fn redraw(shell: &Entity<Shell>, view: &Entity<super::TalkView>, cx: &mut VisualTestContext) {
    view.update(cx, |_, cx| cx.notify());
    shell.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
}

fn ring_round(
    shell: &Entity<Shell>,
    view: &Entity<super::TalkView>,
    host: &Recorder,
    cx: &mut VisualTestContext,
) -> Vec<String> {
    use crate::shell::page_ends::STOPS_DRAWN;
    assert!(
        shell.update(cx, |shell, cx| shell.tab_into_strip(false, cx)),
        "Tab from the window rang nothing"
    );
    let mut rung = Vec::new();
    for _ in 0..8 {
        STOPS_DRAWN.with(|drawn| drawn.borrow_mut().clear());
        redraw(shell, view, cx);
        let Some(stop) = shell.read_with(cx, |shell, _| shell.keyed_strip) else {
            panic!("the ring left the page's stops after {rung:?}");
        };
        let name = format!("{stop:?}");
        if rung.contains(&name) {
            break;
        }
        assert!(
            STOPS_DRAWN.with(|drawn| drawn.borrow().contains_key(&stop)),
            "the ring is on {stop:?}, which isn't drawn"
        );
        rung.push(name);
        host.take();
        shell.update(cx, |shell, cx| shell.key_tab(false, cx));
        if shell.read_with(cx, |shell, _| shell.keyed_strip).is_none() {
            assert_eq!(host.take(), ["focus page first"], "after {stop:?}");
            rung.push("into the page".into());
            assert!(shell.update(cx, |shell, cx| {
                shell.page_ends.entered = None;
                shell.tab_focus_leaving(30, false, cx)
            }));
        }
    }
    rung.retain(|stop| !stop.starts_with("Header"));
    rung
}

#[gpui::test]
fn the_page_row_answers_the_pointer_and_the_ring_alike_in_each_case(cx: &mut TestAppContext) {
    use crate::shell::page_ends::STOPS_DRAWN;
    let (session, session_talk) = session_panel();
    for case in row_cases() {
        let name = case.name;
        let status = case.status.clone().filter(|status| !status.held.is_empty());
        let calls = |pressed: bool, cx: &mut TestAppContext| {
            let (shell, host, view, cx) = standing_with(case.card.clone(), case.talk.clone(), cx);
            if let Some(status) = status.clone() {
                shell.update(cx, |shell, cx| shell.set_agent_status(vec![status], cx));
                redraw(&shell, &view, cx);
            }
            let went = ring_round(&shell, &view, &host, cx);
            assert_eq!(went, case.ring, "{name}: the ring's round");
            let button = case.button?;
            shell.update(cx, |shell, cx| shell.leave_strip("test", cx));
            STOPS_DRAWN.with(|drawn| drawn.borrow_mut().clear());
            redraw(&shell, &view, cx);
            let at = STOPS_DRAWN.with(|drawn| drawn.borrow().get(&button).copied());
            let at = at.unwrap_or_else(|| panic!("{name}: {button:?} isn't drawn"));
            host.take();
            match pressed {
                true => shell.update(cx, |shell, cx| shell.key_strip_show(button, cx)),
                false => cx.simulate_click(at.center(), Modifiers::none()),
            }
            cx.run_until_parked();
            let calls: Vec<String> = (host.take().into_iter())
                .filter(|call| {
                    !call.starts_with("focus")
                        && !call.starts_with("picture")
                        && !call.starts_with("tooltip")
                })
                .collect();
            assert!(!calls.is_empty(), "{name}: {button:?} did nothing");
            Some(calls)
        };
        assert_eq!(
            calls(true, cx),
            calls(false, cx),
            "{name}: Return on {:?} didn't do what its click does",
            case.button
        );
    }

    let (_, _, view, _) = standing_with(session, session_talk, cx);
    assert_eq!(view.read_with(cx, |view, _| view.reply_drawn.get()), None);
    let (_, _, view, _) = standing_with(card(), conversation(3), cx);
    assert!(
        view.read_with(cx, |view, _| view.reply_drawn.get())
            .is_some()
    );
}

#[derive(Clone)]
struct RowCaseShown {
    name: &'static str,
    card: Card,
    talk: Conversation,
    status: Option<Status>,
    ring: Vec<&'static str>,
    button: Option<crate::shell::page_ends::StripStop>,
    stops: bool,
}

fn row_cases() -> Vec<RowCaseShown> {
    use crate::shell::page_ends::StripStop;
    let at_work = |agent: &str, name: &str| Status {
        agent: agent.into(),
        name: name.into(),
        space: 3,
        doing: "Searching flights".into(),
        held: Vec::new(),
    };
    let held = |agent: &str, name: &str, why: &str| Status {
        held: vec![(30, why.into())],
        doing: "".into(),
        ..at_work(agent, name)
    };
    let live = |live: Live| Conversation {
        live,
        ..conversation(3)
    };
    let waits = Card {
        dot: Dot::Waiting,
        wait: Default::default(),
        word: Word::for_dot(Dot::Waiting),
        ..card()
    };
    let done = Card {
        dot: Dot::Done,
        wait: Default::default(),
        word: Word::for_dot(Dot::Done),
        open: vec![(30, "skyscanner.net".into())],
        ..card()
    };
    let ended = Conversation {
        stoppable: false,
        ..conversation(3)
    };
    let gone = Conversation {
        lines: vec![Line::Ilo(IloLine {
            key: 4,
            kind: IloKind::Gone,
            settled: false,
        })],
        ..ended.clone()
    };
    let between = Conversation {
        lines: vec![Line::Trace(Trace {
            key: 0,
            running: true,
            took: None,
            started: None,
            items: vec![TraceItem::Step(step(0, "Opened skyscanner.net", false))],
        })],
        ..conversation(1)
    };
    let elsewhere = Conversation {
        tabs: vec![(30, "skyscanner.net".into()), (31, "maat.pt".into())],
        on: Some(31),
        handed: Vec::new(),
        ..conversation(3)
    };
    let (session, session_talk) = session_panel();
    let case = |name, card: &Card, talk: Conversation, status: Option<Status>| RowCaseShown {
        name,
        card: card.clone(),
        talk,
        status,
        ring: Vec::new(),
        button: None,
        stops: true,
    };
    vec![
        RowCaseShown {
            ring: vec!["Page"],
            ..case(
                "working",
                &card(),
                conversation(3),
                Some(at_work("task-1", "Claude")),
            )
        },
        RowCaseShown {
            ring: vec!["into the page"],
            ..case(
                "handed",
                &waits,
                live(Live::Handed),
                Some(held("task-1", "Claude", "Sign in")),
            )
        },
        RowCaseShown {
            ..case(
                "refused",
                &waits,
                live(Live::Refused),
                Some(at_work("task-1", "Claude")),
            )
        },
        RowCaseShown {
            ..case(
                "asked",
                &waits,
                live(Live::Asked),
                Some(at_work("task-1", "Claude")),
            )
        },
        RowCaseShown {
            ..case(
                "elsewhere",
                &card(),
                elsewhere,
                Some(at_work("task-1", "Claude")),
            )
        },
        RowCaseShown {
            ..case(
                "between steps",
                &card(),
                between.clone(),
                Some(at_work("task-1", "Claude")),
            )
        },
        RowCaseShown {
            ring: vec!["Page", "Return"],
            button: Some(StripStop::Return),
            ..case(
                "working on a handed tab",
                &card(),
                Conversation {
                    handed: vec![30],
                    ..conversation(3)
                },
                Some(at_work("task-1", "Claude")),
            )
        },
        RowCaseShown {
            ring: vec!["Return"],
            button: Some(StripStop::Return),
            ..case(
                "between steps on a handed tab",
                &card(),
                Conversation {
                    handed: vec![30],
                    ..between.clone()
                },
                Some(at_work("task-1", "Claude")),
            )
        },
        RowCaseShown {
            ring: vec!["Open"],
            button: Some(StripStop::Open),
            stops: false,
            ..case("ended", &done, ended, None)
        },
        RowCaseShown {
            ring: vec!["Open"],
            button: Some(StripStop::Open),
            stops: false,
            ..case("gone", &done, gone, None)
        },
        RowCaseShown {
            ring: vec!["Page", "Stop"],
            button: Some(StripStop::Stop),
            ..case(
                "session",
                &session,
                session_talk,
                Some(at_work("session-1", "Claude Code")),
            )
        },
    ]
}

#[gpui::test]
fn an_outside_apps_panel_has_its_line_under_the_title(cx: &mut TestAppContext) {
    use crate::tokens::shell::task_card::FROM_LINE;
    let named = |name: &str| {
        let (session, talk) = session_panel();
        let session = Card {
            name: name.into(),
            ..session
        };
        let talk = Conversation {
            name: name.into(),
            ..talk
        };
        (session, talk)
    };
    let (session, talk) = named("Claude Code");
    let (_, _, view, cx) = standing_with(session, talk, cx);
    let line = view.read_with(cx, |view, _| view.from_drawn.get());
    let line = line.expect("an outside app's line");
    assert_eq!(line.size.height, px(FROM_LINE));
    assert_eq!(view.read_with(cx, |view, _| view.reply_drawn.get()), None);
    let row = view.read_with(cx, |view, _| view.page_row_for(30, None));
    let long = "Claude Code ".repeat(17);
    for name in [long.as_str(), "Needs you", "Done · 13:31", "Working", ""] {
        let (session, talk) = named(name);
        let (_, _, view, cx) = standing_with(session, talk, cx);
        let drawn = view.read_with(cx, |view, _| view.from_drawn.get());
        assert_eq!(drawn, Some(line), "{name:?}");
        let theirs = view.read_with(cx, |view, _| view.page_row_for(30, None));
        assert_eq!(theirs, row, "{name:?}");
    }
    let task = Card {
        name: "Claude Code".into(),
        ..card()
    };
    let (_, _, view, cx) = standing_with(task, conversation(3), cx);
    assert_eq!(view.read_with(cx, |view, _| view.from_drawn.get()), None);
}

fn session_panel() -> (Card, Conversation) {
    let session = Card {
        agent: "session-1".into(),
        name: "Claude Code".into(),
        replies: false,
        ..card()
    };
    let talk = Conversation {
        agent: "session-1".into(),
        name: "Claude Code".into(),
        lines: vec![
            Line::Step(step(0, "Read the page", false)),
            Line::Step(step(1, "Clicking “Tickets”", true)),
        ],
        ..conversation(0)
    };
    (session, talk)
}

#[gpui::test]
fn from_the_page_the_commands_answer_and_return_and_space_press_nothing(cx: &mut TestAppContext) {
    for case in row_cases() {
        let name = case.name;
        let (shell, host, view, cx) = standing_with(case.card, case.talk, cx);
        if let Some(status) = case.status {
            shell.update(cx, |shell, cx| {
                shell.agent_acted(status.agent.clone(), 30, cx);
                shell.set_agent_status(vec![status], cx)
            });
            redraw(&shell, &view, cx);
        }
        if let Some(button) = case.button {
            shell.update(cx, |shell, cx| shell.key_strip(button, cx));
        }
        shell.update(cx, |shell, cx| shell.leave_strip("page", cx));
        host.page_keys.set(Some(true));
        host.take();
        let from_page = |key: &str, cx: &mut VisualTestContext| {
            let kept = shell.update(cx, |shell, cx| {
                shell.run_agent_page_key(key, cx) || shell.run_ilo_page_key(key, false, cx)
            });
            cx.run_until_parked();
            (kept, host.take())
        };
        for key in ["enter", "space"] {
            let (kept, calls) = from_page(key, cx);
            assert!(!kept, "{name}: {key} from the page was kept from it");
            assert_eq!(
                calls,
                Vec::<String>::new(),
                "{name}: {key} from the page pressed"
            );
        }
        let (kept, calls) = from_page("cmd-enter", cx);
        assert!(!kept && calls.is_empty(), "{name}: ⌘↩ answered: {calls:?}");
        let (kept, calls) = from_page("cmd-.", cx);
        match case.stops {
            false => assert!(!kept && calls.is_empty(), "{name}: ⌘. answered: {calls:?}"),
            true => assert!(
                kept && calls
                    .iter()
                    .any(|call| call.contains("Stop") || call.starts_with("stop")),
                "{name}: ⌘. from the page didn't stop: {calls:?}"
            ),
        }
    }
}

#[gpui::test]
fn the_page_row_holds_one_case_at_a_time(cx: &mut TestAppContext) {
    use super::{PageRow, RowCase};
    let (shell, _, cx) = shown(cx);
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let row = |talk: Conversation, open: Option<&str>, cx: &mut VisualTestContext| {
        shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
        view.read_with(cx, |view, _| {
            view.page_row_for(30, open.map(str::to_string))
        })
    };
    let working = row(conversation(3), None, cx);
    assert!(
        matches!(working.case, Some(RowCase::Working(_))),
        "{working:?}"
    );
    assert!(!working.stop);
    let elsewhere = Conversation {
        on: Some(31),
        handed: Vec::new(),
        ..conversation(3)
    };
    assert_eq!(
        row(elsewhere, None, cx),
        PageRow::default(),
        "a row for a page it isn't on"
    );
    let ended = Conversation {
        stoppable: false,
        ..conversation(3)
    };
    assert_eq!(
        row(ended.clone(), Some("Open skyscanner.net"), cx).case,
        Some(RowCase::Ended("Open skyscanner.net".into()))
    );
    assert_eq!(row(ended, None, cx), PageRow::default());
}

#[gpui::test]
fn the_panels_speaker_is_there_while_the_page_plays_or_is_muted(cx: &mut TestAppContext) {
    let (shell, host, view, cx) = standing_with(card(), conversation(3), cx);
    let speaker = |cx: &mut VisualTestContext| {
        redraw(&shell, &view, cx);
        view.read_with(cx, |view, _| view.speaker_drawn.get())
    };
    assert_eq!(speaker(cx), None, "a silent page has a speaker");
    let playing = Page {
        url: "https://skyscanner.net/".into(),
        audible: true,
        ..Default::default()
    };
    shell.update(cx, |shell, cx| shell.set_page(30, playing.clone(), cx));
    let at = speaker(cx).expect("a playing page has no speaker");
    cx.simulate_click(at.center(), Modifiers::none());
    assert_eq!(*host.muted.borrow(), [(30, true)]);
    let muted = Page {
        audible: false,
        muted: true,
        ..playing
    };
    shell.update(cx, |shell, cx| shell.set_page(30, muted, cx));
    assert!(speaker(cx).is_some(), "a muted page has no speaker");
}

#[gpui::test]
fn a_kept_cards_picture_goes_when_its_card_does(cx: &mut TestAppContext) {
    let pixels = image::RgbaImage::from_pixel(3, 2, image::Rgba([40, 80, 120, 255]));
    let image = std::sync::Arc::new(gpui::RenderImage::new(vec![image::Frame::new(pixels)]));
    let plate = crate::agents::kept::cards::Plate {
        image: image.clone(),
        size: (3, 2),
    };
    let kept = Card {
        kept_picture: Some(plate),
        ..card()
    };
    let (shell, _, cx) = shown_with(kept.clone(), cx);
    let freed = |cards: Vec<Card>, cx: &mut VisualTestContext| {
        shell.update(cx, |shell, cx| {
            shell.stale_pictures.clear();
            shell.set_task_cards(cards, cx);
            (shell.stale_pictures.iter()).any(|stale| std::sync::Arc::ptr_eq(stale, &image))
        })
    };
    let retitled = Card {
        title: "Still kept".into(),
        ..kept.clone()
    };
    assert!(
        !freed(vec![retitled.clone()], cx),
        "a card that still holds it"
    );
    let replied = Card {
        kept_picture: None,
        ..retitled.clone()
    };
    assert!(freed(vec![replied], cx), "a reply");
    shell.update(cx, |shell, cx| shell.set_task_cards(vec![retitled], cx));
    assert!(freed(Vec::new(), cx), "Remove or Remove All");
}

#[gpui::test]
fn a_kept_card_is_told_only_of_a_picture_an_agent_could_have_had(cx: &mut TestAppContext) {
    let card = Card {
        last_tab: Some(30),
        pages: vec![30],
        ..card()
    };
    let (shell, host, cx) = shown_with(card, cx);
    host.keeps.borrow_mut().insert(30);
    let steps = std::cell::Cell::new(0);
    let answered = |before: &dyn Fn(&mut Shell, &mut gpui::Context<Shell>),
                    came: bool,
                    cx: &mut VisualTestContext| {
        steps.set(steps.get() + 1);
        shell.update(cx, |shell, cx| {
            shell.set_conversation(Some(conversation(steps.get())), cx)
        });
        let request = picture_request(&shell, 30, cx);
        shell.update(cx, |shell, cx| {
            before(shell, cx);
            let picture = PagePicture::from_bgra(vec![255; 4 * 4], 2, 2).filter(|_| came);
            shell.page_pictured(request, picture, cx)
        });
        host.card_pictures.borrow_mut().pop()
    };
    let taken = |before: &dyn Fn(&mut Shell, &mut gpui::Context<Shell>),
                 cx: &mut VisualTestContext| answered(before, true, cx);
    let told = |keeps| Some(("task-1".into(), 30, keeps));
    assert_eq!(taken(&|_, _| {}, cx), told(true));
    type Use = fn(&mut Page);
    let uses: [Use; 4] = [
        |page| page.camera = true,
        |page| page.microphone = true,
        |page| page.sharing = true,
        |page| page.shared = true,
    ];
    for using in uses {
        let mut page = Page::default();
        using(&mut page);
        let used = page.clone();
        let set = move |shell: &mut Shell, cx: &mut gpui::Context<Shell>| {
            shell.set_page(30, used.clone(), cx)
        };
        assert_eq!(taken(&set, cx), told(false));
        assert_eq!(taken(&|_, _| {}, cx), told(false));
        let unset = |shell: &mut Shell, cx: &mut gpui::Context<Shell>| {
            shell.set_page(30, Page::default(), cx)
        };
        assert_eq!(taken(&unset, cx), told(false));
        assert_eq!(taken(&|_, _| {}, cx), told(true));
    }
    host.keeps.borrow_mut().clear();
    assert_eq!(taken(&|_, _| {}, cx), told(false));
    assert_eq!(answered(&|_, _| {}, false, cx), told(false));
    host.keeps.borrow_mut().insert(30);
    assert_eq!(taken(&|_, _| {}, cx), told(true));
    assert_eq!(answered(&|_, _| {}, false, cx), None);

    shell.update(cx, |shell, _| shell.private = true);
    assert_eq!(taken(&|_, _| {}, cx), None);
}

fn handed_and_opened(
    cx: &mut TestAppContext,
) -> (
    Entity<Shell>,
    Rc<Recorder>,
    Entity<super::TalkView>,
    &mut VisualTestContext,
) {
    let mut working = card();
    working.pages = vec![30, 31];
    let (shell, host, cx) = shown_with(working, cx);
    cx.simulate_a11y_activation();
    let talk = Conversation {
        tabs: vec![(30, "tickets.example".into()), (31, "seats.example".into())],
        handed: vec![30],
        ..conversation(1)
    };
    shell.update(cx, |shell, cx| {
        let folders = Folders::default();
        shell.set_tabs(3, Vec::new(), vec![30, 31], Vec::new(), folders, cx);
        for (tab, url) in [
            (30, "https://tickets.example/"),
            (31, "https://seats.example/"),
        ] {
            let page = Page {
                url: url.into(),
                loading: false,
                ..Page::default()
            };
            shell.set_page(tab, page, cx);
        }
        shell.set_conversation(Some(talk), cx)
    });
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    redraw(&shell, &view, cx);
    redraw(&shell, &view, cx);
    (shell, host, view, cx)
}

fn spoken(
    cx: &mut VisualTestContext,
) -> Vec<(gpui::Role, String, Option<gpui::Bounds<gpui::Pixels>>)> {
    let tree = cx.a11y_tree().expect("GPUI built a tree");
    let scale = f64::from(cx.update(|window, _| window.scale_factor()));
    let point = |x: f64, y: f64| point(px((x / scale) as f32), px((y / scale) as f32));
    (tree.nodes.into_iter())
        .map(|(_, node)| {
            let at = (node.bounds())
                .map(|at| gpui::Bounds::from_corners(point(at.x0, at.y0), point(at.x1, at.y1)));
            (
                node.role(),
                node.label().unwrap_or_default().to_string(),
                at,
            )
        })
        .collect()
}

#[gpui::test]
fn only_a_handed_tabs_tile_has_the_way_back(cx: &mut TestAppContext) {
    use gpui::Role;
    let (_, host, _, cx) = handed_and_opened(cx);
    let nodes = spoken(cx);
    let backs: Vec<_> = (nodes.iter())
        .filter(|(role, said, _)| *role == Role::Button && said == super::words::RETURN_TAB)
        .collect();
    assert_eq!(
        backs.len(),
        1,
        "one way back, on the handed tab's tile: {nodes:?}"
    );
    let yours: Vec<_> = (nodes.iter())
        .filter(|(_, said, _)| said.ends_with(&format!(", {}", super::words::YOUR_TAB)))
        .map(|(_, said, _)| said.as_str())
        .collect();
    assert_eq!(
        yours.len(),
        1,
        "only the handed tab's tile says it's theirs: {nodes:?}"
    );
    assert!(
        !yours[0].contains("seats"),
        "the page the thread opened says it's the user's: {yours:?}"
    );
    let at = backs[0].2.expect("a drawn button has its place");
    host.take();
    cx.simulate_click(at.center(), Modifiers::none());
    cx.run_until_parked();
    let calls: Vec<String> = (host.take().into_iter())
        .filter(|call| !call.starts_with("tooltip") && !call.starts_with("picture"))
        .collect();
    assert_eq!(calls, ["task task-1 ReturnTab(30)"], "the way back's click");
}

#[gpui::test]
fn a_handed_tabs_page_menu_has_the_way_back_first(cx: &mut TestAppContext) {
    use crate::shell::page_menu::PageMenuItem;
    let (shell, host, _, cx) = handed_and_opened(cx);
    let copy = PageMenuItem {
        command: 4,
        title: "Copy".into(),
        parent: None,
        enabled: true,
        checked: false,
    };
    let titles = |host: &Recorder| -> Vec<String> {
        (host.entries.borrow().iter())
            .map(|entry| entry.title.to_string())
            .collect()
    };
    shell.update(cx, |shell, cx| {
        shell.show_page_menu(31, vec![copy.clone()], point(px(400.), px(300.)), cx)
    });
    assert_eq!(titles(&host), ["Copy"], "a page the thread opened");
    cx.update(|_, cx| host.choose("Copy", cx));
    host.take();
    shell.update(cx, |shell, cx| {
        shell.show_page_menu(30, vec![copy.clone()], point(px(400.), px(300.)), cx)
    });
    assert_eq!(
        titles(&host),
        [super::words::RETURN_TAB, "", "Copy"],
        "a handed tab"
    );
    cx.update(|_, cx| host.choose(super::words::RETURN_TAB, cx));
    cx.run_until_parked();
    let calls: Vec<String> = (host.take().into_iter())
        .filter(|call| !call.starts_with("picture") && !call.starts_with("context menu"))
        .collect();
    assert_eq!(
        calls,
        ["page menu 30 closes", "task task-1 ReturnTab(30)"],
        "the way back's row"
    );
}

fn foot_talk(lines: usize, last: Vec<Line>) -> Conversation {
    let mut talk = conversation(1);
    (talk.lines).extend((0..lines).map(|n| {
        Line::Said(
            format!("Line {n} of what the assistant said, long enough to wrap in the panel").into(),
        )
    }));
    talk.lines.extend(last);
    talk
}

fn handed(key: usize) -> Line {
    Line::Ilo(IloLine {
        key,
        kind: IloKind::Yours {
            tab: 30,
            site: None,
        },
        settled: false,
    })
}

fn stopped(key: usize) -> Line {
    Line::Ilo(IloLine {
        key,
        kind: IloKind::Stopped {
            tab: 30,
            at: "Place order".into(),
            doing: "clicking “Place order”".into(),
            why: Why::Order,
            tier: Tier::Work,
            count: 1,
        },
        settled: false,
    })
}

fn hand_off(shell: &Entity<Shell>, view: &Entity<super::TalkView>, cx: &mut VisualTestContext) {
    shell.update(cx, |shell, cx| shell.open_needing_page(30, cx));
    shell.update(cx, |shell, cx| {
        shell.set_space(3, cx);
        shell.set_selected(30, cx);
    });
    redraw(shell, view, cx);
    redraw(shell, view, cx);
    assert!(
        shell.read_with(cx, |shell, _| shell.task_standing()),
        "the handed page isn't beside the conversation"
    );
}

fn in_view(
    view: &Entity<super::TalkView>,
    key: (usize, IloButton),
    cx: &mut VisualTestContext,
) -> Result<(), String> {
    let (button, _) = ilo_button(view, key, cx).ok_or(format!("{key:?} wasn't drawn"))?;
    let area = view.read_with(cx, |view, _| view.scroll.bounds());
    match button.top() >= area.top() && button.bottom() <= area.bottom() {
        true => Ok(()),
        false => Err(format!(
            "{key:?} drawn at {:?} to {:?}, the lines' area {:?} to {:?}",
            button.top(),
            button.bottom(),
            area.top(),
            area.bottom()
        )),
    }
}

fn foot_scrolled(
    view: &Entity<super::TalkView>,
    cx: &mut VisualTestContext,
) -> (gpui::Pixels, gpui::Pixels) {
    view.read_with(cx, |view, _| {
        (view.scroll.offset().y, view.scroll.max_offset().y)
    })
}

#[gpui::test]
fn a_hand_off_keeps_a_conversation_at_its_foot(cx: &mut TestAppContext) {
    let (shell, _, cx) = shown(cx);
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(foot_talk(60, Vec::new())), cx)
    });
    redraw(&shell, &view, cx);
    let (offset, max) = foot_scrolled(&view, cx);
    assert!(max > px(0.), "the lines fit, so nothing scrolls");
    assert_eq!(offset, -max, "it opened away from its foot");

    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(foot_talk(60, vec![handed(900)])), cx)
    });
    redraw(&shell, &view, cx);
    hand_off(&shell, &view, cx);
    for button in [IloButton::NotNow] {
        in_view(&view, (900, button), cx).unwrap_or_else(|miss| {
            panic!("beside the handed page, the handed line's button is out of view: {miss}")
        });
    }

    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(foot_talk(60, vec![handed(900), stopped(901)])), cx)
    });
    redraw(&shell, &view, cx);
    in_view(&view, (901, IloButton::ShowPage), cx).unwrap_or_else(|miss| {
        panic!("a line that needs the user, beside the handed page, wasn't followed: {miss}")
    });
}

#[gpui::test]
fn a_follow_under_way_at_a_hand_off_ends_at_the_foot(cx: &mut TestAppContext) {
    let (shell, _, cx) = shown(cx);
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(foot_talk(60, Vec::new())), cx)
    });
    redraw(&shell, &view, cx);
    cx.update(|_, cx| cx.set_reduce_motion(false));
    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(foot_talk(60, vec![stopped(900)])), cx)
    });
    redraw(&shell, &view, cx);
    assert!(
        view.read_with(cx, |view, _| view.motion.follow.is_some()),
        "the question wasn't followed on a curve"
    );
    let step = |view: &Entity<super::TalkView>, cx: &mut VisualTestContext| {
        view.update(cx, |view, _| {
            if let Some(follow) = view.motion.follow.as_mut() {
                follow.since -= std::time::Duration::from_millis(40);
            }
        });
    };
    step(&view, cx);
    redraw(&shell, &view, cx);
    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(foot_talk(60, vec![stopped(900), handed(901)])), cx)
    });
    hand_off(&shell, &view, cx);
    for _ in 0..100 {
        if view.read_with(cx, |view, _| view.motion.follow.is_none()) {
            break;
        }
        step(&view, cx);
        redraw(&shell, &view, cx);
    }
    redraw(&shell, &view, cx);
    let (offset, max) = foot_scrolled(&view, cx);
    assert_eq!(offset, -max, "the follow under way ended short of the foot");
    for button in [IloButton::NotNow] {
        in_view(&view, (901, button), cx).unwrap_or_else(|miss| {
            panic!("the handed line's button is out of view after the follow: {miss}")
        });
    }
}

#[gpui::test]
fn a_hand_off_leaves_lines_the_user_scrolled_up_where_they_are(cx: &mut TestAppContext) {
    let (shell, _, cx) = shown(cx);
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(foot_talk(60, Vec::new())), cx)
    });
    redraw(&shell, &view, cx);
    view.update(cx, |view, _| {
        view.scroll.set_offset(point(px(0.), px(-100.)))
    });
    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(foot_talk(60, vec![handed(900)])), cx)
    });
    redraw(&shell, &view, cx);
    hand_off(&shell, &view, cx);
    assert_eq!(
        foot_scrolled(&view, cx).0,
        px(-100.),
        "the hand-off pulled the user away from what they read"
    );
    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(foot_talk(60, vec![handed(900), stopped(901)])), cx)
    });
    redraw(&shell, &view, cx);
    assert_eq!(
        foot_scrolled(&view, cx).0,
        px(-100.),
        "a line after the hand-off pulled the user away from what they read"
    );
}

#[gpui::test]
fn back_from_a_handed_page_a_conversation_stays_at_its_foot(cx: &mut TestAppContext) {
    let (shell, _, cx) = shown(cx);
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(foot_talk(60, vec![handed(900)])), cx)
    });
    redraw(&shell, &view, cx);
    hand_off(&shell, &view, cx);
    let (offset, max) = foot_scrolled(&view, cx);
    assert_eq!(offset, -max, "beside the page, it's off its foot");
    shell.update(cx, |shell, cx| shell.task_page_back(cx));
    redraw(&shell, &view, cx);
    redraw(&shell, &view, cx);
    assert!(
        !shell.read_with(cx, |shell, _| shell.task_standing()),
        "the page didn't go back"
    );
    let (offset, max) = foot_scrolled(&view, cx);
    assert_eq!(offset, -max, "back wide, it's off its foot");
    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(foot_talk(60, vec![handed(900), stopped(901)])), cx)
    });
    redraw(&shell, &view, cx);
    in_view(&view, (901, IloButton::ShowPage), cx)
        .unwrap_or_else(|miss| panic!("back wide, a new line wasn't followed: {miss}"));
}

fn models_in_cli_lists() -> Vec<(String, String)> {
    use crate::agents::runner::Cli;
    let mut models = Vec::new();
    for cli in Cli::ALL {
        let assistant = cli.caps().assistant;
        models.push((assistant.to_string(), assistant.to_string()));
    }
    let answer = serde_json::from_str(include_str!(
        "../../agents/runner/answers/claude-2.1.322-initialize.json"
    ))
    .unwrap();
    let listed = crate::agents::ready::claude_listed(&answer).expect("Claude's list");
    for (_, name) in listed.listed {
        let said = format!("{} \u{b7} {name}", Cli::Claude.name());
        models.push((said, name));
    }
    let long = "Sonnet 4.5 with a context of a million";
    models.push((format!("Claude \u{b7} {long}"), long.into()));
    models
}

fn panel_widths(words: &str, cx: &mut VisualTestContext) -> (f32, f32) {
    use crate::tokens::shell::conversation::panel::COMPOSER_LEVEL;
    let first = words
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_string();
    cx.update(|_, cx| {
        let system = WindowTextSystem::new(cx.text_system().clone());
        let width = |text: &str| {
            text_width(
                &text.to_string().into(),
                COMPOSER_LEVEL,
                FontWeight::NORMAL,
                &system,
            )
        };
        (width(words), width(&first))
    })
}

fn composer_inside(panel: gpui::Bounds<gpui::Pixels>) -> (gpui::Pixels, gpui::Pixels) {
    use crate::tokens::shell::conversation::panel::FOOT;
    (panel.left() + px(FOOT + 1.), panel.right() - px(FOOT + 1.))
}

#[gpui::test]
fn the_panels_composer_row_fits_the_panel_with_its_plus(_: &mut TestAppContext) {
    use crate::tokens::command_bar::{TRIGGER_CHEVRON, TRIGGER_GAP};
    use crate::tokens::shell::conversation::COMPOSER_ROW_GAP;
    use crate::tokens::shell::conversation::panel::{
        COMPOSER_LEVEL_X, COMPOSER_ROUND, COMPOSER_ROW_X,
    };
    let (_, long) = models_in_cli_lists().pop().unwrap();
    let mut cut = false;
    for tier in Tier::ALL {
        for (said, word) in models_in_cli_lists() {
            for stoppable in [true, false] {
                let mut each = TestAppContext::single();
                let talk = Conversation {
                    stoppable,
                    tier,
                    model: Some((
                        Some(crate::agents::runner::Cli::Claude.caps().mark),
                        said.clone().into(),
                        word.clone().into(),
                        true,
                    )),
                    ..conversation(3)
                };
                let (_, _, view, cx) = standing_with(card(), talk, &mut each);
                let case = format!("{tier:?}, {said:?}, Stop {stoppable}");
                let (panel, round, plus, level, model) = view.read_with(cx, |view, _| {
                    (
                        view.drawn_at.get().expect("no panel"),
                        view.round_drawn.get().expect("no round button"),
                        view.plus.drawn().expect("no plus"),
                        view.level_drawn.get().expect("no level"),
                        view.model_drawn.get().expect("no model"),
                    )
                });
                assert_eq!(panel.size.width, px(BESIDE), "{case}: the panel's width");
                assert_eq!(
                    round.size.width,
                    px(COMPOSER_ROUND),
                    "{case}: the round button"
                );
                let (left, right) = composer_inside(panel);
                assert_eq!(
                    round.right(),
                    right - px(COMPOSER_ROW_X),
                    "{case}: the round button's right edge isn't the row's inset inside the composer"
                );
                let start = left + px(COMPOSER_ROW_X);
                let end = round.left() - px(COMPOSER_ROW_GAP);
                for (name, item) in [("plus", plus), ("level", level), ("model", model)] {
                    assert!(
                        item.left() >= start && item.right() <= end,
                        "{case}: the {name} is drawn at {:?}..{:?}, outside the row's {start:?}..{end:?}",
                        item.left(),
                        item.right()
                    );
                }
                let whole = panel_widths(tier.label(), cx).0
                    + 2. * COMPOSER_LEVEL_X
                    + TRIGGER_GAP
                    + TRIGGER_CHEVRON;
                assert!(
                    f32::from(level.size.width) + 1. >= whole,
                    "{case}: the level is {:?} wide, its words cut (whole it's {whole})",
                    level.size.width
                );
                let drawn = f32::from(model.size.width)
                    - 2. * COMPOSER_LEVEL_X
                    - TRIGGER_GAP
                    - TRIGGER_CHEVRON;
                let (whole, least) = panel_widths(&word, cx);
                assert!(
                    drawn + 1. >= least,
                    "{case}: the model's word is {drawn} wide, under its first word ({least})"
                );
                if drawn + 1. < whole {
                    assert!(
                        model.right() + px(1.) >= end,
                        "{case}: {word:?} is cut to {drawn} with room left before the button"
                    );
                    cut |= word == long;
                }
            }
        }
    }
    assert!(
        cut,
        "the longest model's word was never cut, so this tests no cut"
    );
}

#[gpui::test]
fn the_panels_model_trigger_draws_the_models_own_word(cx: &mut TestAppContext) {
    use crate::tokens::shell::conversation::panel::COMPOSER_LEVEL_X;
    let talk = Conversation {
        model: Some((
            Some(crate::agents::runner::Cli::Claude.caps().mark),
            "Claude \u{b7} Sonnet".into(),
            "Sonnet".into(),
            false,
        )),
        ..conversation(3)
    };
    let (_, _, view, cx) = standing_with(card(), talk, cx);
    let model = view
        .read_with(cx, |view, _| view.model_drawn.get())
        .expect("no model");
    let drawn = f32::from(model.size.width) - 2. * COMPOSER_LEVEL_X;
    let (sonnet, _) = panel_widths("Sonnet", cx);
    let (both, _) = panel_widths("Claude \u{b7} Sonnet", cx);
    assert!(
        (drawn - sonnet).abs() <= 1.,
        "the panel's model is {drawn} wide: Sonnet alone is {sonnet}, with Claude's name {both}"
    );
}

#[gpui::test]
fn the_panels_row_cuts_the_model_only_where_it_hasnt_room(cx: &mut TestAppContext) {
    use crate::tokens::shell::conversation::panel::{COMPOSER_LEVEL_X, COMPOSER_ROW_X, FOOT};
    use gpui::prelude::*;
    use gpui::{Bounds, IntoElement, Pixels, SharedString, Window};
    use std::cell::Cell;
    type At = Rc<Cell<Option<Bounds<Pixels>>>>;
    struct Drawn {
        width: f32,
        plus: bool,
        round: choices::Round,
        word: SharedString,
        least: f32,
        model: At,
        round_at: At,
    }
    impl gpui::Render for Drawn {
        fn render(&mut self, _: &mut Window, cx: &mut gpui::Context<Self>) -> impl IntoElement {
            let ink = gpui::black();
            let trigger = |id, at: At| choices::Trigger {
                id,
                at,
                click: None,
            };
            let look = choices::plus_look(ink, ink, 16., 6., false);
            let plus = (self.plus).then(|| {
                crate::plus::Plus::default().draw("plus", Vec::new(), &look, cx.entity_id())
            });
            let round_at = self.round_at.clone();
            gpui::div()
                .font_family(crate::face::UI)
                .w(px(self.width))
                .flex()
                .flex_col()
                .child(choices::row(choices::Row {
                    form: super::Composer::of(true).row,
                    inks: choices::Inks {
                        light: false,
                        text: ink,
                        dim: ink,
                        plate: ink,
                        primary: ink,
                        on_primary: ink,
                    },
                    a11y: false,
                    plus,
                    added: Vec::new(),
                    level: (Tier::Work, trigger("level", Rc::default())),
                    model: Some((
                        None,
                        self.word.clone(),
                        self.word.clone(),
                        trigger("model", self.model.clone()),
                    )),
                    model_least: self.least,
                    effort: None,
                    held: Vec::new(),
                    open: None,
                    round: ("round", "Send".into(), self.round, Box::new(|_, _, _| {})),
                    round_at: Some(Box::new(move |bounds| round_at.set(Some(bounds)))),
                }))
        }
    }
    let (_, long) = models_in_cli_lists().pop().unwrap();
    let narrow = BESIDE - 2. * (FOOT + 1.);
    for width in [narrow, narrow + 240.] {
        for plus in [true, false] {
            for round in [choices::Round::Stop, choices::Round::Go { ready: false }] {
                let case = format!("{width}, plus {plus}, {round:?}");
                let least = cx.update(|cx| {
                    use crate::tokens::shell::conversation::panel::COMPOSER_LEVEL;
                    let system = WindowTextSystem::new(cx.text_system().clone());
                    let first = long.split_whitespace().next().unwrap().to_string().into();
                    text_width(&first, COMPOSER_LEVEL, FontWeight::NORMAL, &system).ceil()
                });
                let (model, round_at) = (At::default(), At::default());
                let (word, at, drawn) = (long.clone().into(), model.clone(), round_at.clone());
                let (_, cx) = cx.add_window_view(|_, _| Drawn {
                    width,
                    plus,
                    round,
                    word,
                    least,
                    model: at,
                    round_at: drawn,
                });
                cx.run_until_parked();
                let round = round_at.get().expect("no round button");
                assert_eq!(round.right(), px(width - COMPOSER_ROW_X), "{case}");
                let model = model.get().expect("no model");
                assert!(
                    model.right() <= round.left(),
                    "{case}: the model past the button"
                );
                let shown = f32::from(model.size.width) - 2. * COMPOSER_LEVEL_X;
                let (whole, first) = panel_widths(&long, cx);
                assert!(shown + 1. >= first, "{case}: under its first word");
                match width == narrow {
                    true => assert!(shown + 1. < whole, "{case}: not cut where it hasn't room"),
                    false => assert!(shown + 1. >= whole, "{case}: cut where there's room"),
                }
            }
        }
    }
}

fn sign_drawn(
    view: &Entity<super::TalkView>,
    cx: &mut VisualTestContext,
) -> Option<(super::Knot, gpui::Bounds<gpui::Pixels>)> {
    let drawn = view.read_with(cx, |view, _| view.sign_drawn.get());
    drawn.map(|(sign, _, bounds)| (sign, bounds))
}

#[gpui::test]
fn the_sign_says_working_waiting_or_nothing_from_the_threads_own_state(cx: &mut TestAppContext) {
    use super::Knot::{Waiting, Working};
    let (shell, _, cx) = shown(cx);
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let mut talk = conversation(1);
    talk.lines
        .push(Line::Said("I'm waiting for you to sign in.".into()));
    for (live, stoppable, sign) in [
        (Live::Working, true, Some(Working)),
        (Live::Refused, true, Some(Working)),
        (Live::Handed, true, Some(Waiting)),
        (Live::Asked, true, Some(Waiting)),
        (Live::Working, false, None),
        (Live::Asked, false, None),
        (Live::Working, true, Some(Working)),
    ] {
        talk.live = live.clone();
        talk.stoppable = stoppable;
        shell.update(cx, |shell, cx| {
            shell.set_conversation(Some(talk.clone()), cx)
        });
        redraw(&shell, &view, cx);
        assert_eq!(
            sign_drawn(&view, cx).map(|(sign, _)| sign),
            sign,
            "{live:?}, stoppable {stoppable}"
        );
    }
}

#[gpui::test]
fn the_knot_stands_in_front_of_the_title_in_the_stage_and_beside_a_page(cx: &mut TestAppContext) {
    use crate::tokens::shell::FAVICON_DRAWN;
    use crate::tokens::shell::task_card::GLYPH_GAP;
    let (shell, _, cx) = shown(cx);
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let mut talk = foot_talk(2, vec![handed(1)]);
    talk.live = Live::Handed;
    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(talk.clone()), cx)
    });
    redraw(&shell, &view, cx);
    let placed = |cx: &mut VisualTestContext, at: &str| {
        let knot =
            crate::shell::noted::drawn("knot header").unwrap_or_else(|| panic!("no knot {at}"));
        let title =
            crate::shell::noted::drawn("title header").unwrap_or_else(|| panic!("no title {at}"));
        assert_eq!(knot.size.width, px(FAVICON_DRAWN), "{at}");
        assert_eq!(knot.size.height, px(FAVICON_DRAWN), "{at}");
        assert_eq!(title.left() - knot.right(), px(GLYPH_GAP), "{at}");
        let middle = |bounds: gpui::Bounds<gpui::Pixels>| bounds.top() + bounds.size.height / 2.;
        assert_eq!(middle(knot), middle(title), "{at}: not on the title's line");
        assert!(
            sign_drawn(&view, cx).is_some(),
            "{at}: the knot in front of the title isn't the sign"
        );
    };
    placed(cx, "in the stage");
    hand_off(&shell, &view, cx);
    placed(cx, "beside a page");
    talk.stoppable = false;
    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
    redraw(&shell, &view, cx);
    assert!(
        crate::shell::noted::drawn("knot header").is_some(),
        "no knot at rest"
    );
    assert_eq!(sign_strength(&view, cx), None, "the knot moves at rest");
}

fn sign_strength(view: &Entity<super::TalkView>, cx: &mut VisualTestContext) -> Option<f32> {
    view.read_with(cx, |view, _| view.sign_drawn.get())
        .and_then(|(_, gap, _)| gap)
}

fn working_alone() -> Conversation {
    conversation(0)
}

#[test]
fn a_moving_knot_breathes_from_full_strength() {
    use crate::shell::knot::strength;
    use crate::tokens::shell::BREATH_LOW;
    let breath = crate::motion::LOOP_PERIOD.as_secs_f32();
    assert!((strength(0.) - 1.).abs() < 1e-4, "it doesn't start full");
    assert!(
        (strength(breath / 2.) - BREATH_LOW).abs() < 1e-4,
        "half a breath in"
    );
    let down: Vec<f32> = (0..=4)
        .map(|n| strength(breath / 2. * n as f32 / 4.))
        .collect();
    assert!(
        down.windows(2).all(|pair| pair[0] > pair[1]),
        "it doesn't ease down steadily: {down:?}"
    );
    assert!((strength(breath) - 1.).abs() < 1e-4, "it doesn't come back");
    assert!((strength(breath * 1.25) - strength(breath / 4.)).abs() < 1e-4);
}

#[gpui::test]
fn the_working_sign_asks_for_frames_only_while_it_can_be_seen_moving(cx: &mut TestAppContext) {
    let (shell, _, cx) = shown(cx);
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(working_alone()), cx)
    });
    redraw(&shell, &view, cx);
    let pending =
        |cx: &mut VisualTestContext| shell.read_with(cx, |shell, _| shell.breath.pending());
    assert!(
        !view.read_with(cx, |view, _| view.moving(false)),
        "something shimmers"
    );
    assert_eq!(
        sign_drawn(&view, cx).map(|(sign, _)| sign),
        Some(super::Knot::Working)
    );
    assert_eq!(
        sign_strength(&view, cx),
        None,
        "with motion reduced the sign moves"
    );
    assert!(!pending(cx), "with motion reduced the sign asks for frames");

    cx.update(|_, cx| cx.set_reduce_motion(false));
    redraw(&shell, &view, cx);
    sign_strength(&view, cx).expect("the working sign doesn't move");
    assert!(pending(cx), "the working sign isn't on the shimmer's clock");

    cx.simulate_visibility_change(gpui::WindowVisibility::Hidden);
    for _ in 0..3 {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(100));
        redraw(&shell, &view, cx);
    }
    assert_eq!(
        sign_strength(&view, cx),
        None,
        "the sign moves in a window not shown"
    );
}

#[gpui::test]
fn every_frame_of_the_headers_moving_knot_has_its_resting_outline(cx: &mut TestAppContext) {
    use crate::shell::knot::DRAWN;
    let rest = crate::product::mark_path(crate::tokens::shell::FAVICON_DRAWN);
    let (shell, _, cx) = shown(cx);
    cx.update(|_, cx| cx.set_reduce_motion(false));
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(working_alone()), cx)
    });
    let mut strengths = Vec::new();
    for frame in 0..100 {
        DRAWN.take();
        redraw(&shell, &view, cx);
        assert!(sign_drawn(&view, cx).is_some(), "no knot in the header");
        for (path, strength) in DRAWN.take() {
            assert_eq!(path, rest, "frame {frame} changes the outline");
            strengths.push(strength);
        }
        view.update(cx, |view, _| {
            view.sign.rewind(std::time::Duration::from_millis(30))
        });
    }
    let (low, high) =
        (strengths.iter()).fold((1f32, 0f32), |(low, high), s| (low.min(*s), high.max(*s)));
    assert!(
        high - low > 0.5,
        "the knot doesn't breathe: {low} to {high}"
    );
}

#[test]
fn the_knot_waits_where_the_card_does() {
    use super::Knot;
    let cases = [
        (Live::Working, Knot::Working),
        (Live::Refused, Knot::Working),
        (Live::Handed, Knot::Waiting),
        (Live::Asked, Knot::Waiting),
    ];
    for (live, knot) in cases {
        assert_eq!(Knot::of(true, &live), Some(knot), "{live:?}");
        assert_eq!(Knot::of(false, &live), None, "{live:?}");
    }
}

#[gpui::test]
fn at_a_wait_the_sign_alone_moves(cx: &mut TestAppContext) {
    use super::Knot;
    let (shell, _, cx) = shown(cx);
    cx.update(|_, cx| cx.set_reduce_motion(false));
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let pending =
        |cx: &mut VisualTestContext| shell.read_with(cx, |shell, _| shell.breath.pending());
    let show = |talk: &Conversation, cx: &mut VisualTestContext| {
        shell.update(cx, |shell, cx| {
            shell.set_conversation(Some(talk.clone()), cx)
        });
        redraw(&shell, &view, cx);
        redraw(&shell, &view, cx);
    };
    let mut talk = conversation(1);
    if let Line::Trace(trace) = &mut talk.lines[0] {
        trace.items = vec![TraceItem::Step(step(0, "Opened skyscanner.net", false))];
    }
    talk.lines.push(handed(1));
    talk.live = Live::Handed;
    show(&talk, cx);
    assert!(
        !view.read_with(cx, |view, _| view.moving(false)),
        "a line moves at the wait"
    );
    assert_eq!(
        sign_drawn(&view, cx).map(|(sign, _)| sign),
        Some(Knot::Waiting)
    );
    assert!(
        sign_strength(&view, cx).is_some(),
        "the waiting sign doesn't move"
    );
    assert!(pending(cx), "the waiting sign isn't on the shimmer's clock");

    let mut second = talk.clone();
    if let Line::Trace(trace) = &mut second.lines[0] {
        trace
            .items
            .push(TraceItem::Step(step(1, "Opened tap.pt", true)));
    }
    show(&second, cx);
    assert!(
        view.read_with(cx, |view, _| view.moving(false)),
        "the second tab's step holds still"
    );
    assert_eq!(
        sign_drawn(&view, cx).map(|(sign, _)| sign),
        Some(Knot::Waiting)
    );

    let mut back = conversation(2);
    back.lines.insert(1, handed(1));
    show(&back, cx);
    assert!(
        view.read_with(cx, |view, _| view.moving(false)),
        "the next step holds still"
    );
    assert_eq!(
        sign_drawn(&view, cx).map(|(sign, _)| sign),
        Some(Knot::Working)
    );

    show(&talk, cx);
    cx.simulate_visibility_change(gpui::WindowVisibility::Hidden);
    for _ in 0..3 {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(100));
        redraw(&shell, &view, cx);
    }
    assert_eq!(
        sign_strength(&view, cx),
        None,
        "the waiting sign moves in a window not shown"
    );
}

#[gpui::test]
fn the_sign_asks_for_frames_only_while_it_moves_where_it_can_be_seen(cx: &mut TestAppContext) {
    let waits = Card {
        dot: Dot::Waiting,
        wait: Default::default(),
        word: Word::for_dot(Dot::Waiting),
        ..card()
    };
    let (shell, _, cx) = shown_with(waits, cx);
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let mut talk = conversation(1);
    if let Line::Trace(trace) = &mut talk.lines[0] {
        trace.items = vec![TraceItem::Step(step(0, "Opened skyscanner.net", false))];
    }
    talk.lines.push(handed(1));
    talk.live = Live::Handed;
    let show = |talk: &Conversation, cx: &mut VisualTestContext| {
        shell.update(cx, |shell, cx| {
            shell.set_conversation(Some(talk.clone()), cx)
        });
    };
    let asked = |cx: &mut VisualTestContext| {
        for _ in 0..3 {
            cx.executor()
                .advance_clock(std::time::Duration::from_millis(100));
            redraw(&shell, &view, cx);
        }
        shell.read_with(cx, |shell, _| shell.breath.pending())
    };
    show(&talk, cx);
    assert!(
        !view.read_with(cx, |view, _| view.moving(false)),
        "a line moves at the wait"
    );
    assert!(!asked(cx), "with motion reduced the clock is kept");
    assert_eq!(
        sign_strength(&view, cx),
        None,
        "with motion reduced the sign moves"
    );

    cx.update(|_, cx| cx.set_reduce_motion(false));
    assert!(asked(cx), "the waiting sign doesn't keep the clock");
    assert!(
        sign_strength(&view, cx).is_some(),
        "the waiting sign doesn't move"
    );

    cx.simulate_visibility_change(gpui::WindowVisibility::Hidden);
    assert!(!asked(cx), "in a hidden window the clock is kept");
    cx.simulate_visibility_change(gpui::WindowVisibility::Visible);
    assert!(
        asked(cx),
        "shown again, the waiting sign doesn't keep the clock"
    );

    talk.stoppable = false;
    show(&talk, cx);
    let ended = Card {
        dot: Dot::Done,
        word: Word::for_dot(Dot::Done),
        ..card()
    };
    shell.update(cx, |shell, cx| shell.set_task_cards(vec![ended], cx));
    assert!(!asked(cx), "once the thread has ended the clock is kept");
    assert_eq!(
        sign_drawn(&view, cx),
        None,
        "an ended thread draws the sign"
    );
}

#[gpui::test]
fn the_users_message_takes_its_share_of_the_column(cx: &mut TestAppContext) {
    use crate::tokens::shell::conversation::{BUBBLE_SHARE, COLUMN};
    let (shell, _, cx) = shown(cx);
    let mut talk = conversation(1);
    talk.asked = "A smart-casual winter outfit for dinner in Lisbon: a coat that isn't too heavy, \
        trousers that aren't jeans, shoes I can walk in on cobbles, and a knit to go under the coat \
        on a cold evening by the river."
        .into();
    talk.lines.push(Line::you("Menswear"));
    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let drawn = |wide: f32, cx: &mut VisualTestContext| {
        cx.simulate_resize(gpui::size(px(wide), px(900.)));
        for _ in 0..2 {
            view.update(cx, |_, cx| cx.notify());
            cx.run_until_parked();
        }
        view.read_with(cx, |view, _| view.plates_drawn.borrow().clone())
    };
    let asked = gpui::ElementId::from("conversation-asked");
    let short: gpui::ElementId = ("conversation-you", 1usize).into();
    let (mut columns, mut shorts) = (Vec::new(), Vec::new());
    for wide in [2400., 640.] {
        let plates = drawn(wide, cx);
        let (row, plate) = plates[&asked];
        columns.push(f32::from(row.size.width));
        assert!(
            (f32::from(plate.size.width) - BUBBLE_SHARE * f32::from(row.size.width)).abs() < 1.,
            "at {wide}: {plate:?} in {row:?}"
        );
        assert_eq!(
            plate.right(),
            row.right(),
            "at {wide}: not at the column's right"
        );
        let long = plate.size.width;
        let (row, plate) = plates[&short];
        assert!(
            plate.size.width < long,
            "at {wide}: a short message's plate is as wide as a long one's: {plate:?}"
        );
        assert_eq!(plate.right(), row.right());
        shorts.push(plate.size.width);
    }
    assert_eq!(
        shorts[0], shorts[1],
        "a short message's plate is as wide as its words"
    );
    assert_eq!(columns[0], COLUMN, "the wide window's column");
    assert!(
        columns[1] < COLUMN,
        "the narrow window's column: {columns:?}"
    );
}

fn read_lines(
    shell: &Entity<Shell>,
    view: &Entity<super::TalkView>,
    cx: &mut VisualTestContext,
) -> Vec<String> {
    use gpui::accesskit::Role;
    cx.simulate_a11y_activation();
    redraw(shell, view, cx);
    let tree = cx.a11y_tree().expect("GPUI built a tree");
    (tree.nodes.iter())
        .filter(|(_, node)| node.role() == Role::Label)
        .filter_map(|(_, node)| node.label().map(str::to_string))
        .collect()
}

fn stepping(steps: usize, running: bool) -> Conversation {
    let mut talk = conversation(1);
    let trace = its_trace(&mut talk);
    (trace.running, trace.took) = (running, (!running).then_some(4));
    trace.items = (0..steps)
        .map(|key| {
            TraceItem::Step(step(
                key,
                &format!("Read page {key}"),
                running && key + 1 == steps,
            ))
        })
        .collect();
    talk
}

fn at(lines: &[String], line: &str) -> usize {
    (lines.iter().position(|each| each == line))
        .unwrap_or_else(|| panic!("no line “{line}” among {lines:?}"))
}

#[gpui::test]
fn a_running_stretch_lists_its_newest_steps_and_folds_the_earlier(cx: &mut TestAppContext) {
    let (shell, _, cx) = shown(cx);
    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(stepping(5, true)), cx)
    });
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let lines = read_lines(&shell, &view, cx);
    let places: Vec<usize> = (0..5)
        .map(|key| at(&lines, &format!("Read page {key}")))
        .collect();
    assert!(
        places.is_sorted(),
        "its steps aren't in order, the one under way last: {lines:?}"
    );
    assert!(
        !lines.iter().any(|line| line.contains("earlier")),
        "five fold none: {lines:?}"
    );

    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(stepping(6, true)), cx)
    });
    let lines = read_lines(&shell, &view, cx);
    assert!(
        !lines.contains(&"Read page 0".to_string()),
        "the first still shows: {lines:?}"
    );
    let earlier = at(&lines, "1 earlier step");
    let places: Vec<usize> = (1..6)
        .map(|key| at(&lines, &format!("Read page {key}")))
        .collect();
    assert!(
        places.is_sorted(),
        "the one under way isn't last: {lines:?}"
    );
    assert!(
        earlier < places[0],
        "“1 earlier step” isn't at the stretch's top: {lines:?}"
    );
    assert_eq!(super::words::earlier(2), "2 earlier steps");

    view.update(cx, |view, cx| view.toggle(Fold::Earlier(0), false, cx));
    let lines = read_lines(&shell, &view, cx);
    assert!(
        at(&lines, "Read page 0") < at(&lines, "Read page 1"),
        "a click didn't open it"
    );
    view.update(cx, |view, cx| view.toggle(Fold::Earlier(0), false, cx));
    let lines = read_lines(&shell, &view, cx);
    assert!(
        !lines.contains(&"Read page 0".to_string()),
        "a second click didn't fold it"
    );

    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(stepping(6, false)), cx)
    });
    let lines = read_lines(&shell, &view, cx);
    let open = view.read_with(cx, |view, _| view.is_open(Fold::Trace(0), false));
    assert!(!open, "it didn't fold as the assistant spoke");
    assert!(
        !lines.iter().any(|line| line.contains("earlier")),
        "it kept its earlier line: {lines:?}"
    );
    view.update(cx, |view, cx| view.toggle(Fold::Trace(0), false, cx));
    let lines = read_lines(&shell, &view, cx);
    for key in 0..6 {
        at(&lines, &format!("Read page {key}"));
    }
}

fn with_helper_steps(
    done: usize,
    times: Option<(std::time::Instant, std::time::Instant)>,
) -> Conversation {
    let ended = times.is_some();
    let steps: Vec<TraceStep> = (0..=done)
        .map(|at| step(20 + at, &format!("Read shop {at}"), at == done && !ended))
        .collect();
    let mut talk = conversation(1);
    let trace = its_trace(&mut talk);
    trace.items = vec![
        TraceItem::Helper {
            step: steps[done].clone(),
            name: "Hexa".into(),
            tab: None,
            began: times.map(|(began, _)| began),
            ended: times.map(|(_, ended)| ended),
            steps,
        },
        TraceItem::Step(step(0, "Reading reviews.example", true)),
    ];
    talk
}

#[gpui::test]
fn a_helpers_row_lists_its_newest_steps_and_folds_once_it_ends(cx: &mut TestAppContext) {
    let (shell, _, cx) = shown(cx);
    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(with_helper_steps(2, None)), cx)
    });
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let lines = read_lines(&shell, &view, cx);
    let row = at(&lines, "Hexa");
    let places: Vec<usize> = (0..3)
        .map(|key| at(&lines, &format!("Read shop {key}")))
        .collect();
    assert!(
        places.is_sorted(),
        "its steps aren't in order, the one it's on last: {lines:?}"
    );
    assert!(row < places[0], "its steps aren't under its row: {lines:?}");
    assert!(
        places[2] < at(&lines, "Reading reviews.example"),
        "they're not under its row"
    );
    assert!(
        !lines.iter().any(|line| line.contains("earlier")),
        "three fold none: {lines:?}"
    );

    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(with_helper_steps(3, None)), cx)
    });
    let lines = read_lines(&shell, &view, cx);
    assert!(
        !lines.contains(&"Read shop 0".to_string()),
        "the first still shows: {lines:?}"
    );
    let earlier = at(&lines, "1 earlier step");
    assert!(
        at(&lines, "Hexa") < earlier && earlier < at(&lines, "Read shop 1"),
        "{lines:?}"
    );
    view.update(cx, |view, cx| {
        view.toggle(Fold::HelperEarlier(23), false, cx)
    });
    let lines = read_lines(&shell, &view, cx);
    assert!(
        at(&lines, "Read shop 0") < at(&lines, "Read shop 1"),
        "a click didn't open it"
    );

    let began = std::time::Instant::now();
    let times = Some((began, began + std::time::Duration::from_secs(12)));
    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(with_helper_steps(3, times)), cx)
    });
    let lines = read_lines(&shell, &view, cx);
    for key in 0..4 {
        let line = format!("Read shop {key}");
        assert!(!lines.contains(&line), "“{line}” still shows: {lines:?}");
    }
    let row = |lines: &[String]| {
        (lines.iter().position(|line| line.starts_with("Hexa ")))
            .unwrap_or_else(|| panic!("no row for Hexa among {lines:?}"))
    };
    let did = row(&lines) + 1;
    assert_eq!(
        lines[did], "Ran 4 steps",
        "no line of what it did: {lines:?}"
    );
    view.update(cx, |view, cx| view.toggle(Fold::Helper(23), false, cx));
    let lines = read_lines(&shell, &view, cx);
    let places: Vec<usize> = (0..4)
        .map(|key| at(&lines, &format!("Read shop {key}")))
        .collect();
    assert!(places.is_sorted() && row(&lines) < places[0], "{lines:?}");
}

#[gpui::test]
fn thinking_between_steps_and_the_heads_second(cx: &mut TestAppContext) {
    let (shell, _, cx) = shown(cx);
    let mut talk = conversation(1);
    let running = |talk: &mut Conversation, items: Vec<TraceItem>| {
        if let Line::Trace(trace) = &mut talk.lines[0] {
            (trace.running, trace.took, trace.items) = (true, None, items);
            trace.started = Some(std::time::Instant::now());
        }
    };
    let between = vec![
        TraceItem::Step(step(0, "Opened skyscanner.net", false)),
        TraceItem::Thinking,
    ];
    running(&mut talk, between.clone());
    let draw = |talk: &Conversation, cx: &mut VisualTestContext| {
        shell.update(cx, |shell, cx| {
            shell.set_conversation(Some(talk.clone()), cx)
        });
        cx.run_until_parked();
    };
    draw(&talk, cx);
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let moving =
        |still, cx: &mut VisualTestContext| view.read_with(cx, |view, _| view.moving(still));
    assert!(moving(false, cx), "Thinking doesn't shimmer");
    assert!(!moving(true, cx), "Thinking moves under Reduce Motion");
    let ticking = |cx: &mut VisualTestContext| view.read_with(cx, |view, _| view.ticking());
    assert!(ticking(cx), "the head's time stands still while it runs");
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(1100));
    cx.run_until_parked();
    assert!(ticking(cx), "the next second has none out");

    if let Line::Trace(trace) = &mut talk.lines[0] {
        (trace.running, trace.took) = (false, Some(4));
        trace.items.pop();
    }
    draw(&talk, cx);
    assert!(!ticking(cx), "a tick is out once it's done");
    assert!(!moving(false, cx));

    running(&mut talk, between);
    draw(&talk, cx);
    assert!(ticking(cx));
    shell.update(cx, |shell, cx| shell.close_task(cx));
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(3));
    cx.run_until_parked();
    assert!(!ticking(cx), "a tick is out while the thread is hidden");
}

#[gpui::test]
fn the_title_holds_its_place_as_the_name_lands(cx: &mut TestAppContext) {
    let (shell, _, cx) = shown(cx);
    let mut talk = conversation(1);
    talk.title = "Find two tickets for Saturday's concert, in the stalls".into();
    let at = |talk: &Conversation, cx: &mut VisualTestContext| {
        shell.update(cx, |shell, cx| {
            shell.set_conversation(Some(talk.clone()), cx)
        });
        cx.run_until_parked();
        let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
        view.read_with(cx, |view, _| view.title_drawn.get())
            .expect("the title")
    };
    let asked = at(&talk, cx);
    talk.title = "Concert tickets".into();
    let named = at(&talk, cx);
    assert_eq!(
        asked.origin, named.origin,
        "the title moved as the name landed"
    );
    assert_eq!(asked.size.height, named.size.height);
}

#[gpui::test]
fn an_ended_threads_chip_is_under_its_last_line(cx: &mut TestAppContext) {
    let limit = Card {
        dot: Dot::Ended,
        word: Word::AtLimit,
        retry: true,
        ..card()
    };
    let (shell, host, cx) = shown_with(limit.clone(), cx);
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let talk = Conversation {
        stoppable: false,
        live: Default::default(),
        ..conversation(1)
    };
    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    let chip = |view: &Entity<super::TalkView>, cx: &mut VisualTestContext| {
        view.read_with(cx, |view, _| view.chip_drawn.get())
    };
    let retry = chip(&view, cx).expect("Retry wasn't drawn under the conversation's last line");
    host.take();
    cx.simulate_click(retry.center(), Modifiers::none());
    cx.run_until_parked();
    assert_eq!(host.take(), ["task task-1 Retry"]);

    let done = Card {
        dot: Dot::Done,
        word: Word::Done,
        retry: false,
        ..limit
    };
    shell.update(cx, |shell, cx| shell.set_task_cards(vec![done], cx));
    view.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    assert_eq!(chip(&view, cx), None);
}
pub(in crate::shell) fn thread_focused(
    composer: bool,
    shell: &Entity<Shell>,
    cx: &mut VisualTestContext,
) {
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let focus = view.read_with(cx, |view, cx| match composer {
        true => view.reply.focus_handle(cx),
        false => view.selection.focus_handle().clone(),
    });
    cx.update(|window, cx| window.focus(&focus, cx));
    cx.run_until_parked();
}

#[gpui::test]
fn cmd_t_opens_the_bar_over_a_thread_wherever_its_keyboard_is(cx: &mut TestAppContext) {
    for composer in [true, false] {
        let (shell, host, cx) = shown(&mut *cx);
        thread_focused(composer, &shell, cx);
        host.take();
        host.bar_open.set(false);
        cx.simulate_keystrokes("cmd-t");
        cx.run_until_parked();
        assert!(
            host.bar_open.take(),
            "⌘T opened no bar (composer {composer})"
        );
        let edits = host.bar_edits.borrow().last().cloned().flatten();
        assert_eq!(
            edits, None,
            "the bar edits the thread in place of a new tab"
        );
        let agent = shell.read_with(&*cx, |shell, _| shell.talk_agent());
        assert_eq!(agent.as_deref(), Some("task-1"), "the thread went");
    }
}

#[gpui::test]
fn the_browsers_keys_beside_cmd_t_work_over_a_thread(cx: &mut TestAppContext) {
    for composer in [true, false] {
        for key in ["cmd-l", "cmd-w", "shift-cmd-t"] {
            let (shell, host, cx) = shown(&mut *cx);
            thread_focused(composer, &shell, cx);
            host.take();
            host.bar_open.set(false);
            cx.simulate_keystrokes(key);
            cx.run_until_parked();
            let (told, bar) = (host.take(), host.bar_open.take());
            let agent = shell.read_with(&*cx, |shell, _| shell.talk_agent());
            let ran = match key {
                "cmd-l" => bar && host.bar_edits.borrow().last() == Some(&None),
                "cmd-w" => agent.is_none(),
                _ => told.contains(&"reopen closed tab".to_string()),
            };
            assert!(
                ran,
                "{key}, composer {composer}: {told:?}, bar {bar}, thread {agent:?}"
            );
        }
    }
}

#[gpui::test]
fn an_ask_from_cmd_t_over_a_thread_shows_the_thread_it_starts(cx: &mut TestAppContext) {
    let (shell, host, cx) = shown(cx);
    cx.simulate_keystrokes("cmd-t");
    cx.run_until_parked();
    assert!(host.bar_open.take(), "⌘T opened no bar");
    let started = Card {
        agent: "task-2".into(),
        space: 4,
        title: "Hotel in Porto".into(),
        ..card()
    };
    host.space_agents
        .borrow_mut()
        .insert(4, started.agent.clone());
    host.take();
    shell.update(cx, |shell, cx| {
        shell.bar_starting();
        shell.composed_started(Some("task-2".into()));
        shell.set_task_cards(vec![card(), started.clone()], cx);
    });
    cx.run_until_parked();
    shell.update(cx, |shell, cx| {
        let space = |id, name: &str, agent: &str| {
            (
                id,
                gpui::SharedString::from(name.to_string()),
                None,
                0,
                "".into(),
                agent.to_string().into(),
                "".into(),
            )
        };
        shell.set_spaces(
            vec![
                space(1, "Space 1", ""),
                space(3, "Flight to Lisbon", "Claude"),
                space(4, "Hotel in Porto", "Claude"),
            ],
            cx,
        );
        shell.set_tabs(4, Vec::new(), vec![40], Vec::new(), Folders::default(), cx);
    });
    cx.run_until_parked();
    let agent = shell.read_with(cx, |shell, _| shell.talk_agent());
    assert_eq!(
        agent.as_deref(),
        Some("task-2"),
        "the started thread didn't show"
    );
    let listed = shell.read_with(cx, |shell, _| {
        shell
            .task_cards
            .iter()
            .map(|card| card.agent.clone())
            .collect::<Vec<_>>()
    });
    assert!(
        listed.contains(&"task-1".into()),
        "the old thread's card went"
    );
    let told = host.take();
    assert!(
        !told
            .iter()
            .any(|call| call == "task task-1 Stop" || call == "stop agent task-1"),
        "the old thread was stopped: {told:?}"
    );
}

mod composer_rows;
mod trace_rows;
mod trace_slide;
