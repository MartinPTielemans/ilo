//! Nothing in a conversation cuts sideways (#4527): the column slides as the pages' lane opens
//! and closes, a step's words lay out whole from their first frame, and Thinking and the step that
//! takes its row crossfade on it.

use std::time::{Duration, Instant};

use gpui::{Bounds, Entity, Pixels, SharedString, TestAppContext, VisualTestContext};

use super::{conversation, its_trace, redraw, shown, stage_drawn, step};
use crate::agents::task::{Conversation, TraceItem};
use crate::shell::Shell;
use crate::tokens::shell::task::{RAIL_EDGE, RAIL_WIDTH};

type View = Entity<super::super::TalkView>;

/// A display's frame.
const FRAME: f32 = 1. / 60.;

/// The most of its way a drawn frame may move the column. The slide's curve moves it a little over
/// a tenth at most (`the_slide_moves_a_little_each_frame`); a frame drawn here is later than the
/// clock it was set by, by however long a busy machine takes to draw it, so this leaves room.
const STEP: f32 = 0.2;

fn middle(column: Bounds<Pixels>) -> f32 {
    f32::from(column.left() + column.right()) / 2.
}

/// Task-1's conversation, its pages `tabs`, shown in an area 1572 wide: the column's place with no
/// lane, and the room left of the lane's middle.
fn staged(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> (View, f32, f32) {
    staged_in(1572., shell, cx)
}

/// As `staged`, in an area `wide`.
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

/// The column's middle as drawn now.
fn column(shell: &Entity<Shell>, view: &View, cx: &mut VisualTestContext) -> f32 {
    redraw(shell, view, cx);
    middle((view.read_with(cx, |view, _| view.composer_drawn.get())).expect("no column"))
}

/// The column's middle on each display frame of the lane opening or closing, from its first until
/// a frame past the slide's end.
fn frames(
    opening: bool,
    shell: &Entity<Shell>,
    view: &View,
    cx: &mut VisualTestContext,
) -> Vec<f32> {
    let count = (crate::motion::LARGE / FRAME).ceil() as usize + 2;
    (0..=count)
        .map(|frame| {
            let since = Instant::now() - Duration::from_secs_f32(FRAME * frame as f32);
            view.update(cx, |view, _| view.rail_slide.set(Some((opening, since))));
            column(shell, view, cx)
        })
        .collect()
}

/// The first page opens the lane, and the column slides from the area's middle to the room left
/// of it over the large surfaces' `large`, on their curve: every frame on the way, none more than
/// a small step from the one before, from one place to the other. Its last page closing slides it
/// back the same way.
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
        // Halfway through `large`, about halfway there, on its in-and-out curve.
        let half = at[(crate::motion::LARGE / FRAME / 2.).round() as usize];
        let part = (half - from) / (to - from);
        assert!(
            (0.3..0.7).contains(&part),
            "halfway it was {part} there: {at:?}"
        );
    }
}

/// Where the column's left edge is, and the trace's head's words, on each display frame of the
/// lane opening or closing, as `frames`.
fn edges(
    opening: bool,
    shell: &Entity<Shell>,
    view: &View,
    cx: &mut VisualTestContext,
) -> [Vec<f32>; 2] {
    let count = (crate::motion::LARGE / FRAME).ceil() as usize + 2;
    let mut edges = [Vec::new(), Vec::new()];
    for frame in 0..=count {
        let since = Instant::now() - Duration::from_secs_f32(FRAME * frame as f32);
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

/// Where the area is narrow enough that the column meets its inset before the lane is all in, its
/// left edge, and the words on it, still go the whole way on the slide's curve: never all the way
/// there by halfway and standing still for the rest while the column narrows.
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
    // Each starts where it rested: where the other way ended, at rest.
    for (way, back) in ends[..2].iter().zip(&ends[2..]) {
        assert!(
            (way.0 - back.1).abs() < 0.5 && (way.1 - back.0).abs() < 0.5,
            "{ends:?}"
        );
    }
}

/// Under Reduce Motion the column doesn't slide: it fades out where it is and back in where it
/// goes, over the same `large`, and is never drawn between.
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
            // A frame is drawn later than the clock it was set by, by however long a busy
            // machine takes to draw it, so the one within a frame of the half may be either side.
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

/// The stretch running, `items` its own.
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

/// A step that comes where Thinking was, its first frame and its last.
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

/// Lets what moves in the conversation finish, and draws it.
fn settled(shell: &Entity<Shell>, view: &View, cx: &mut VisualTestContext) {
    view.update(cx, |view, _| {
        view.motion.settle(Instant::now() + Duration::from_secs(10));
    });
    redraw(shell, view, cx);
}

/// A step's words lay out at their whole width, and where they rest, on their first frame: never
/// cut short while the step comes in, and its glyph's indent comes with it, not after.
#[gpui::test]
fn a_steps_words_lay_out_whole_on_their_first_frame(cx: &mut TestAppContext) {
    let (shell, view, cx) = handed_over(cx);
    let first = drawn(&view, "trace-step-1-words", cx).expect("the step's words, first");
    settled(&shell, &view, cx);
    let rest = drawn(&view, "trace-step-1-words", cx).expect("the step's words, settled");
    assert_eq!(first.size.width, rest.size.width, "its words were cut");
    assert_eq!(first.origin.x, rest.origin.x, "its words moved sideways");
}

/// Thinking and the step that takes its row crossfade on that row: on the step's first frame
/// Thinking is still drawn, where the step is, and goes once the crossfade is over.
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

/// Under Reduce Motion the lane's change is a fade: opaque where it was, gone halfway through
/// `large`, where it goes from then on, and over at its end.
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
        // With motion, never a fade.
        assert_eq!(
            rail_slid(opening, ago(0.5), now, false).map(|(_, o)| o),
            Some(1.)
        );
    }
}

/// No frame of the handover has neither Thinking nor the step: as one comes the other goes, on
/// one curve, so the row is whole on every frame.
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

/// The frame that brings the lane lays out its tile, which can take a while to reach the screen:
/// the slide's clock starts on the frame after it, so the wait never shows as a jump at its start.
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
        // The frame that brings it, then one that took long to come: the slide starts there.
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

/// On a 60 Hz display the slide moves the column a little over a tenth of its way at most in a
/// frame, at its middle, and none at its ends: on the large surfaces' in-and-out curve.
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
