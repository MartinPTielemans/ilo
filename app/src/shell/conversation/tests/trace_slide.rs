use std::time::{Duration, Instant};

use gpui::{Bounds, Entity, Pixels, SharedString, TestAppContext, VisualTestContext};

use super::{conversation, its_trace, redraw, shown, stage_drawn, step};
use crate::agents::task::{Conversation, TraceItem};
use crate::shell::Shell;
use crate::tokens::shell::task::{RAIL_EDGE, RAIL_WIDTH};

type View = Entity<super::super::TalkView>;

const FRAME: f32 = 1. / 60.;

const STEP: f32 = 0.2;

fn middle(column: Bounds<Pixels>) -> f32 {
    f32::from(column.left() + column.right()) / 2.
}

fn staged(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> (View, f32, f32) {
    staged_in(1572., shell, cx)
}

fn staged_in(wide: f32, shell: &Entity<Shell>, cx: &mut VisualTestContext) -> (View, f32, f32) {
    let mut talk = conversation(1);
    talk.tabs = Vec::new();
    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let (area, shut, _) = stage_drawn(wide, shell, &view, cx);
    let room = f32::from(area.size.width) - RAIL_WIDTH - RAIL_EDGE;
    (view, middle(shut), f32::from(area.left()) + room / 2.)
}

fn paged(open: bool, shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    let mut talk = conversation(1);
    talk.tabs = match open {
        true => vec![(30, "tickets.example".into())],
        false => Vec::new(),
    };
    shell.update(cx, |shell, cx| shell.set_conversation(Some(talk), cx));
}

fn column(shell: &Entity<Shell>, view: &View, cx: &mut VisualTestContext) -> f32 {
    redraw(shell, view, cx);
    middle((view.read_with(cx, |view, _| view.composer_drawn.get())).expect("no column"))
}

fn held_clock() -> Instant {
    let now = Instant::now();
    super::super::set_clock(now);
    now
}

fn frames(
    opening: bool,
    shell: &Entity<Shell>,
    view: &View,
    cx: &mut VisualTestContext,
) -> Vec<f32> {
    let count = (crate::motion::LARGE / FRAME).ceil() as usize + 2;
    let now = held_clock();
    (0..=count)
        .map(|frame| {
            let since = now - Duration::from_secs_f32(FRAME * frame as f32);
            view.update(cx, |view, _| view.rail_slide.set(Some((opening, since))));
            column(shell, view, cx)
        })
        .collect()
}

#[gpui::test]
fn the_column_slides_between_its_two_places_with_no_cut(cx: &mut TestAppContext) {
    let (shell, _, cx) = shown(cx);
    cx.update(|_, cx| cx.set_reduce_motion(false));
    let (view, centred, beside) = staged(&shell, cx);
    let travel = centred - beside;
    assert!(travel > 40., "{centred} {beside}");
    for opening in [true, false] {
        paged(opening, &shell, cx);
        let (from, to) = if opening {
            (centred, beside)
        } else {
            (beside, centred)
        };
        let at = frames(opening, &shell, &view, cx);
        assert!(
            (at[0] - from).abs() < 2.,
            "it started at {} ({opening}): {at:?}",
            at[0]
        );
        assert!(
            (at[at.len() - 1] - to).abs() < 0.5,
            "it ended at {:?}",
            at.last()
        );
        for pair in at.windows(2) {
            let step = (pair[1] - pair[0]) * (to - from).signum();
            assert!(step >= -0.01, "it went back: {at:?}");
            assert!(
                step <= STEP * travel,
                "a frame moved it {step} of {travel}: {at:?}"
            );
        }
        let half = at[(crate::motion::LARGE / FRAME / 2.).round() as usize];
        let part = (half - from) / (to - from);
        assert!(
            (0.3..0.7).contains(&part),
            "halfway it was {part} there: {at:?}"
        );
    }
}

fn edges(
    opening: bool,
    shell: &Entity<Shell>,
    view: &View,
    cx: &mut VisualTestContext,
) -> [Vec<f32>; 2] {
    let count = (crate::motion::LARGE / FRAME).ceil() as usize + 2;
    let mut edges = [Vec::new(), Vec::new()];
    let now = held_clock();
    for frame in 0..=count {
        let since = now - Duration::from_secs_f32(FRAME * frame as f32);
        view.update(cx, |view, _| view.rail_slide.set(Some((opening, since))));
        redraw(shell, view, cx);
        let column = (view.read_with(cx, |view, _| view.composer_drawn.get())).expect("no column");
        let head = drawn(view, "trace-0-words", cx).unwrap_or_else(|| {
            let names = view.read_with(cx, |view, _| {
                view.rows_drawn.borrow().keys().cloned().collect::<Vec<_>>()
            });
            panic!("no head among {names:?}")
        });
        edges[0].push(f32::from(column.left()));
        edges[1].push(f32::from(head.left()));
    }
    edges
}

#[gpui::test]
fn the_columns_left_edge_slides_the_whole_way_in_a_narrow_area(cx: &mut TestAppContext) {
    let (shell, _, cx) = shown(cx);
    cx.update(|_, cx| cx.set_reduce_motion(false));
    let (view, _, _) = staged_in(1048., &shell, cx);
    let mut ends = Vec::new();
    for opening in [true, false] {
        paged(opening, &shell, cx);
        for at in edges(opening, &shell, &view, cx) {
            ends.push((at[0], at[at.len() - 1]));
            let (from, to) = (at[0], at[at.len() - 1]);
            let travel = (to - from).abs();
            assert!(travel > 40., "{at:?}");
            for pair in at.windows(2) {
                let step = (pair[1] - pair[0]) * (to - from).signum();
                assert!(step >= -0.01, "it went back: {at:?}");
                assert!(
                    step <= STEP * travel,
                    "a frame moved it {step} of {travel}: {at:?}"
                );
            }
            let half = at[(crate::motion::LARGE / FRAME / 2.).round() as usize];
            let part = (half - from) / (to - from);
            assert!(
                (0.3..0.7).contains(&part),
                "halfway it was {part} there: {at:?}"
            );
        }
    }
    for (way, back) in ends[..2].iter().zip(&ends[2..]) {
        assert!(
            (way.0 - back.1).abs() < 0.5 && (way.1 - back.0).abs() < 0.5,
            "{ends:?}"
        );
    }
}

#[gpui::test]
fn under_reduce_motion_the_column_fades_to_its_place(cx: &mut TestAppContext) {
    let (shell, _, cx) = shown(cx);
    let (view, centred, beside) = staged(&shell, cx);
    for opening in [true, false] {
        paged(opening, &shell, cx);
        let (from, to) = if opening {
            (centred, beside)
        } else {
            (beside, centred)
        };
        let first = column(&shell, &view, cx);
        assert!(
            view.read_with(cx, |view, _| view.rail_slide.get())
                .is_some(),
            "no fade ({opening})"
        );
        assert!((first - from).abs() < 0.5, "it moved at once: {first}");
        let at = frames(opening, &shell, &view, cx);
        let half = crate::motion::LARGE / 2.;
        let mut gone = false;
        for (frame, &middle) in at.iter().enumerate() {
            let (here, there) = ((middle - from).abs() < 0.5, (middle - to).abs() < 0.5);
            assert!(here || there, "frame {frame} drawn between: {at:?}");
            assert!(!(gone && here), "frame {frame} went back: {at:?}");
            gone |= there;
            let since = FRAME * frame as f32;
            if (since - half).abs() >= FRAME {
                let place = if since < half { from } else { to };
                assert!(
                    (middle - place).abs() < 0.5,
                    "frame {frame} at {middle}: {at:?}"
                );
            }
        }
    }
}

fn running(items: Vec<TraceItem>) -> Conversation {
    let mut talk = conversation(1);
    let trace = its_trace(&mut talk);
    (trace.running, trace.took, trace.items) = (true, None, items);
    trace.started = Some(Instant::now());
    talk
}

fn draw(talk: &Conversation, shell: &Entity<Shell>, cx: &mut VisualTestContext) {
    shell.update(cx, |shell, cx| {
        shell.set_conversation(Some(talk.clone()), cx)
    });
    cx.run_until_parked();
}

fn drawn(view: &View, name: &str, cx: &mut VisualTestContext) -> Option<Bounds<Pixels>> {
    view.read_with(cx, |view, _| view.rows_drawn.borrow().get(name).copied())
}

fn handed_over(cx: &mut TestAppContext) -> (Entity<Shell>, View, &mut VisualTestContext) {
    let (shell, _, cx) = shown(cx);
    cx.update(|_, cx| cx.set_reduce_motion(false));
    let opened = || TraceItem::Step(step(0, "Opened tickets.example", false));
    draw(&running(vec![opened(), TraceItem::Thinking]), &shell, cx);
    let view = shell.read_with(cx, |shell, _| shell.talk.as_ref().unwrap().view.clone());
    let reading: SharedString = "Reading tickets.example's seating plan".into();
    draw(
        &running(vec![opened(), TraceItem::Step(step(1, &reading, true))]),
        &shell,
        cx,
    );
    (shell, view, cx)
}

fn settled(shell: &Entity<Shell>, view: &View, cx: &mut VisualTestContext) {
    view.update(cx, |view, _| {
        view.motion.settle(Instant::now() + Duration::from_secs(10));
    });
    redraw(shell, view, cx);
}

#[gpui::test]
fn a_steps_words_lay_out_whole_on_their_first_frame(cx: &mut TestAppContext) {
    let (shell, view, cx) = handed_over(cx);
    let first = drawn(&view, "trace-step-1-words", cx).expect("the step's words, first");
    settled(&shell, &view, cx);
    let rest = drawn(&view, "trace-step-1-words", cx).expect("the step's words, settled");
    assert_eq!(first.size.width, rest.size.width, "its words were cut");
    assert_eq!(first.origin.x, rest.origin.x, "its words moved sideways");
}

#[gpui::test]
fn thinking_and_the_step_after_it_crossfade_on_one_row(cx: &mut TestAppContext) {
    let (shell, view, cx) = handed_over(cx);
    let thinking = drawn(&view, "trace-thinking-0", cx).expect("Thinking went at once");
    let step = drawn(&view, "trace-step-1", cx).expect("the step");
    assert_eq!(thinking.origin.y, step.origin.y, "not one row");
    settled(&shell, &view, cx);
    let rest = drawn(&view, "trace-step-1", cx).expect("the step, settled");
    assert_eq!(step.origin, rest.origin, "the step moved into its row");
    assert!(
        drawn(&view, "trace-thinking-0", cx).is_none(),
        "Thinking stayed"
    );
}

#[test]
fn the_reduced_change_fades_out_and_back_in() {
    use super::super::rail_slid;
    use crate::motion::LARGE;
    let now = Instant::now();
    let ago = |part: f32| now - Duration::from_secs_f32(LARGE * part);
    for opening in [true, false] {
        let (from, to) = if opening { (0., 1.) } else { (1., 0.) };
        assert_eq!(rail_slid(opening, ago(0.), now, true), Some((from, 1.)));
        let (open, opacity) = rail_slid(opening, ago(0.25), now, true).unwrap();
        assert!(
            open == from && (0.4..0.6).contains(&opacity),
            "{open} {opacity}"
        );
        let (open, opacity) = rail_slid(opening, ago(0.5), now, true).unwrap();
        assert!(open == to && opacity < 0.01, "{open} {opacity}");
        let (open, opacity) = rail_slid(opening, ago(0.9), now, true).unwrap();
        assert!(open == to && opacity > 0.75, "{open} {opacity}");
        assert_eq!(rail_slid(opening, ago(1.), now, true), None);
        assert_eq!(
            rail_slid(opening, ago(0.5), now, false).map(|(_, o)| o),
            Some(1.)
        );
    }
}

#[test]
fn no_frame_of_the_handover_is_empty() {
    use super::super::motion::crossfaded;
    use crate::tokens::shell::task::motion::CROSSFADE;
    let since = Instant::now();
    let mut last = 0.;
    for frame in 0..=(CROSSFADE / FRAME).ceil() as usize + 1 {
        let step = crossfaded(since, since + Duration::from_secs_f32(FRAME * frame as f32));
        let thinking = 1. - step;
        assert!(
            step.max(thinking) >= 0.5,
            "frame {frame}: {step} {thinking}"
        );
        assert!(step >= last, "frame {frame}");
        last = step;
    }
    assert_eq!(last, 1., "Thinking stays");
}

#[gpui::test]
fn the_slides_clock_starts_on_the_frame_after_the_lane_comes(cx: &mut TestAppContext) {
    let (shell, _, cx) = shown(cx);
    let (view, _, _) = staged(&shell, cx);
    let start = Instant::now();
    let frame = |at: f32| start + Duration::from_secs_f32(at);
    view.read_with(cx, |view, _| {
        view.drawn_pages.set(Some(false));
        let open = |at: f32| {
            let (part, opacity, sliding) = view.rail_open(Some(true), true, frame(at), false);
            ((part * 1000.).round() / 1000., opacity, sliding)
        };
        let since = || view.rail_slide.get().expect("no slide").1;
        assert_eq!(open(0.), (0., 1., true));
        assert_eq!(since(), frame(0.));
        assert_eq!(open(0.1), (0., 1., true), "the wait ate the slide's start");
        assert_eq!(since(), frame(0.1));
        let (part, _, sliding) = open(0.1 + FRAME);
        assert!(sliding && part > 0. && part < 0.05, "{part}");
        assert!(view.rail_slide.get().is_some());
        assert_eq!(since(), frame(0.1), "its clock started again");
    });
}

#[test]
fn the_slide_moves_a_little_each_frame() {
    use super::super::rail_slid;
    use crate::motion::LARGE;
    let since = Instant::now();
    let at = |frame: usize| {
        let now = since + Duration::from_secs_f32(FRAME * frame as f32);
        rail_slid(true, since, now, false).map_or(1., |(open, _)| open)
    };
    let frames = (LARGE / FRAME).ceil() as usize;
    let steps: Vec<f32> = (0..frames).map(|frame| at(frame + 1) - at(frame)).collect();
    let most = steps.iter().cloned().fold(0., f32::max);
    assert!(
        most < 0.11 && steps.iter().all(|step| *step >= 0.),
        "{steps:?}"
    );
    assert!(steps[0] < 0.01 && steps[frames - 1] < 0.02, "{steps:?}");
    assert!((at(frames / 2) - 0.5).abs() < 0.06, "{}", at(frames / 2));
}
