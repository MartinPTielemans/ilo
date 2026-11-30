use std::collections::HashMap;
use std::ops::Range;
use std::time::Duration;
use std::time::Instant;

use gpui::{Bounds, Pixels, SharedString};

use super::{Fold, markdown, step_words};
use crate::agents::task::{Conversation, Line, Opens, Trace, TraceItem, TraceStep};
use crate::shell::cubic_bezier;
use crate::tokens::shell::conversation::motion::{
    CHEVRON, LAND, PICK_FADE, PICTURE, RISE, STAGGER, STREAM, SWAP,
};
use crate::tokens::shell::task::motion::{
    CHIPS, CHIPS_DELAY, CHIPS_STAGGER, CROSSFADE, EASE, FADE, HEIGHT, ROLL, ROLL_RISE,
};

const FRAME: Duration = Duration::from_micros(8_333);
const SENT_WAIT: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(super) enum Key {
    Line(usize),
    Step(usize),
    Aside(usize, usize),
    Picture(u64),
    Answer(usize),
    Open,
}

#[derive(Clone, Debug)]
pub(super) struct Was {
    pub title: SharedString,
    pub note: SharedString,
    pub chevron: bool,
    pub since: Instant,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Run {
    pub block: usize,
    pub char: usize,
    pub since: Instant,
}

#[derive(Clone, Debug, Default)]
struct Written {
    lengths: Vec<usize>,
    runs: Vec<Run>,
}

#[derive(Clone, Debug)]
pub(super) struct Landing {
    pub text: SharedString,
    pub from: Bounds<Pixels>,
    pub chip: bool,
    pub sent: Instant,
    pub line: Option<(usize, Instant)>,
}

#[derive(Clone, Debug)]
pub(super) struct Answered {
    pub answers: Vec<SharedString>,
    pub picked: Option<usize>,
    pub at: usize,
    pub since: Instant,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Follow {
    pub from: f32,
    pub since: Instant,
    pub set: f32,
}

#[derive(Default)]
pub(super) struct Motion {
    pub live: bool,
    pub still: bool,
    came: HashMap<Key, Instant>,
    swaps: HashMap<Fold, Was>,
    notes: HashMap<usize, Instant>,
    thought: HashMap<usize, (usize, Instant)>,
    status: Option<(SharedString, Instant)>,
    stop: Option<Instant>,
    folded: HashMap<usize, Instant>,
    written: HashMap<usize, Written>,
    pub landing: Option<Landing>,
    pub answered: Option<Answered>,
    pub follow: Option<Follow>,
}

pub(super) fn linear(since: Instant, now: Instant, length: f32) -> f32 {
    match now.checked_duration_since(since) {
        None => 0.,
        Some(_) if length <= 0. => 1.,
        Some(gone) => (gone.as_secs_f32() / length).min(1.),
    }
}

pub(super) fn eased(since: Instant, now: Instant, length: f32) -> f32 {
    let [x1, y1, x2, y2] = EASE;
    cubic_bezier(x1, y1, x2, y2, linear(since, now, length))
}

pub(super) fn rise(
    since: Option<Instant>,
    now: Instant,
    length: f32,
    by: f32,
    still: bool,
) -> (f32, f32) {
    let Some(since) = since else { return (1., 0.) };
    let done = eased(since, now, length);
    (done, if still { 0. } else { by * (1. - done) })
}

pub(super) fn crossfaded(since: Instant, now: Instant) -> f32 {
    eased(since, now, CROSSFADE)
}

pub(super) fn roll(since: Instant, now: Instant, still: bool) -> [(f32, f32); 2] {
    let done = eased(since, now, ROLL);
    let by = if still { 0. } else { ROLL_RISE };
    [(1. - done, -by * done), (done, by * (1. - done))]
}

pub(super) fn swap(since: Instant, now: Instant) -> (bool, f32) {
    let gone = now.saturating_duration_since(since).as_secs_f32();
    match gone < SWAP {
        true => (true, 1. - gone / SWAP),
        false => (false, ((gone - SWAP) / (CROSSFADE - SWAP)).min(1.)),
    }
}

pub(super) fn lengths(text: &str, writing: bool) -> Vec<usize> {
    let blocks = match writing {
        true => markdown::writing(text),
        false => markdown::blocks(text),
    };
    (blocks.iter())
        .map(|block| {
            (block.texts().iter())
                .map(|text| text.text.chars().count())
                .sum()
        })
        .collect()
}

fn grew(was: &[usize], now: &[usize]) -> Option<(usize, usize)> {
    let Some(&last) = was.last() else {
        return (!now.is_empty()).then_some((0, 0));
    };
    let block = was.len() - 1;
    match now.get(block) {
        Some(&length) if length > last => Some((block, last)),
        _ => (now.len() > was.len()).then_some((was.len(), 0)),
    }
}

pub(super) fn whole(blocks: usize, start: Instant) -> Vec<Run> {
    (0..blocks)
        .map(|block| Run {
            block,
            char: 0,
            since: start + Duration::from_secs_f32(STAGGER * block as f32),
        })
        .collect()
}

pub(super) fn fading(
    runs: &[Run],
    block: usize,
    chars: usize,
    now: Instant,
) -> Vec<(Range<usize>, f32)> {
    let mut fading = Vec::new();
    let mut from = runs
        .iter()
        .rposition(|run| (run.block, run.char) <= (block, 0));
    let mut start = 0;
    let starts = runs
        .iter()
        .enumerate()
        .filter(|(_, run)| run.block == block && run.char > 0);
    for (index, run) in starts.chain(std::iter::once((
        usize::MAX,
        &Run {
            block,
            char: chars,
            since: now,
        },
    ))) {
        let end = run.char.min(chars);
        if let Some(of) = from.filter(|_| end > start) {
            let alpha = linear(runs[of].since, now, STREAM);
            if alpha < 1. {
                fading.push((start..end, alpha));
            }
        }
        (from, start) = (Some(index).filter(|&index| index != usize::MAX), end);
    }
    fading
}

fn steps(trace: &Trace) -> impl Iterator<Item = &TraceStep> {
    (trace.items.iter())
        .flat_map(|item| match item {
            TraceItem::Step(step) => vec![step],
            TraceItem::Helper { step, steps, .. } => {
                let row = (!steps.iter().any(|each| each.key == step.key)).then_some(step);
                row.into_iter().chain(steps).collect()
            }
            TraceItem::Said(_) | TraceItem::Thinking => Vec::new(),
        })
        .flat_map(and_inner)
}

fn and_inner(step: &TraceStep) -> impl Iterator<Item = &TraceStep> {
    let inner = match &step.opens {
        Opens::Steps(steps) => steps.as_slice(),
        _ => &[],
    };
    std::iter::once(step).chain(inner)
}

pub(super) fn status(about: &str) -> &str {
    about.rsplit(" · ").next().unwrap_or(about)
}

impl Motion {
    pub(super) fn changed(
        &mut self,
        old: &Conversation,
        new: &Conversation,
        opened: &HashMap<Fold, bool>,
        now: Instant,
    ) {
        if status(&old.about) != status(&new.about) {
            self.status = Some((status(&old.about).to_string().into(), now));
        }
        if old.stoppable != new.stoppable {
            self.stop = Some(now);
        }
        for (tab, _) in &new.tabs {
            if !old.tabs.iter().any(|(each, _)| each == tab) {
                self.came.insert(Key::Picture(*tab), now);
            }
        }
        let mut after = now;
        for (index, line) in new.lines.iter().enumerate() {
            match (old.lines.get(index), line) {
                (Some(was), line) if was == line => {}
                (Some(Line::Trace(was)), Line::Trace(trace)) if was.key == trace.key => {
                    let open = |trace: &Trace| {
                        opened
                            .get(&Fold::Trace(trace.key))
                            .copied()
                            .unwrap_or(trace.running)
                    };
                    let folds = open(was) && !open(trace);
                    let folded = self.trace_changed(was, trace, folds, now);
                    if let Some(folded) = folded.filter(|_| !self.still) {
                        after = after.max(folded);
                    }
                }
                (Some(Line::Step(was)), Line::Step(step)) if was.key == step.key => {
                    self.steps_changed(and_inner(was), and_inner(step), now);
                }
                (Some(Line::Thinking { key, failed: None }), Line::Trace(trace))
                    if *key == trace.key =>
                {
                    let was = Was {
                        title: "Thinking".into(),
                        note: "".into(),
                        chevron: false,
                        since: now,
                    };
                    self.swaps.insert(Fold::Trace(trace.key), was);
                    for step in steps(trace) {
                        self.came.insert(Key::Step(step.key), now);
                    }
                }
                (Some(Line::Said(was)), Line::Said(text)) if text.starts_with(was.as_str()) => {
                    self.wrote(index, text, now);
                }
                (_, Line::Said(text)) if new.writing && index + 1 == new.lines.len() => {
                    self.written.remove(&index);
                    self.wrote(index, text, now);
                }
                (_, Line::Said(text)) => {
                    let lengths = lengths(text, false);
                    let runs = whole(lengths.len(), after);
                    self.written.insert(index, Written { lengths, runs });
                }
                (_, Line::You(text, _)) => match &mut self.landing {
                    Some(landing) if landing.line.is_none() && landing.text == *text => {
                        landing.line = Some((index, now));
                    }
                    _ => _ = self.came.insert(Key::Line(index), now),
                },
                _ => _ = self.came.insert(Key::Line(index), now),
            }
        }
        if let Some(Line::Said(written)) = old
            .lines
            .last()
            .filter(|_| new.lines.len() < old.lines.len())
        {
            for line in &new.lines {
                let Line::Trace(trace) = line else { continue };
                for (index, item) in trace.items.iter().enumerate() {
                    if matches!(item, TraceItem::Said(said) if said == written) {
                        self.came.remove(&Key::Aside(trace.key, index));
                    }
                }
            }
        }
        if old.answers != new.answers && !new.answers.is_empty() {
            for index in 0..new.answers.len() {
                let delay = CHIPS_DELAY + CHIPS_STAGGER * index as f32;
                self.came
                    .insert(Key::Answer(index), now + Duration::from_secs_f32(delay));
            }
        }
        if !old.answers.is_empty() && new.answers.is_empty() {
            let picked = (self.answered.take()).filter(|answered| answered.answers == old.answers);
            self.answered = Some(Answered {
                answers: old.answers.clone(),
                picked: picked.and_then(|answered| answered.picked),
                at: old.lines.len().min(new.lines.len()),
                since: now,
            });
        }
        if old.open.is_none() && new.open.is_some() {
            self.came
                .insert(Key::Open, now + Duration::from_secs_f32(CHIPS_DELAY));
        }
    }

    fn trace_changed(
        &mut self,
        was: &Trace,
        trace: &Trace,
        folds: bool,
        now: Instant,
    ) -> Option<Instant> {
        self.steps_changed(steps(was), steps(trace), now);
        let took = match (
            was.items.last(),
            trace.items.get(was.items.len().wrapping_sub(1)),
        ) {
            (Some(TraceItem::Thinking), Some(TraceItem::Step(step)))
                if !steps(was).any(|each| each.key == step.key) =>
            {
                Some(step.key)
            }
            _ => None,
        };
        if let Some(step) = took {
            self.came.remove(&Key::Step(step));
            self.thought.insert(step, (trace.key, now));
        }
        for (index, item) in trace.items.iter().enumerate() {
            let new = !matches!(was.items.get(index), Some(TraceItem::Said(_)));
            if matches!(item, TraceItem::Said(_)) && new {
                self.came.insert(Key::Aside(trace.key, index), now);
            }
        }
        if was.took != trace.took {
            let (title, note) = super::fold_words(was, now);
            self.swaps.insert(
                Fold::Trace(trace.key),
                Was {
                    title,
                    note,
                    chevron: true,
                    since: now,
                },
            );
        }
        if !folds {
            return None;
        }
        self.folded.insert(trace.key, now);
        Some(now + Duration::from_secs_f32(HEIGHT))
    }

    fn steps_changed<'a>(
        &mut self,
        was: impl Iterator<Item = &'a TraceStep>,
        steps: impl Iterator<Item = &'a TraceStep>,
        now: Instant,
    ) {
        let before: HashMap<usize, &TraceStep> = was.map(|step| (step.key, step)).collect();
        for step in steps {
            let Some(old) = before.get(&step.key) else {
                _ = self.came.insert(Key::Step(step.key), now);
                continue;
            };
            if self.still {
                continue;
            }
            let ((old_title, old_note), (title, note)) = (step_words(old), step_words(step));
            if old_title != title {
                let was = Was {
                    title: old_title,
                    note: old_note.clone(),
                    chevron: true,
                    since: now,
                };
                self.swaps.insert(Fold::Step(step.key), was);
            }
            if old_note != note {
                self.notes.insert(step.key, now);
            }
        }
    }

    fn wrote(&mut self, line: usize, text: &str, now: Instant) {
        let written = self.written.entry(line).or_default();
        let lengths = lengths(text, true);
        if let Some((block, char)) = grew(&written.lengths, &lengths) {
            let last = written.runs.last().map(|run| run.since);
            if !last.is_some_and(|last| now.saturating_duration_since(last) < FRAME) {
                written.runs.push(Run {
                    block,
                    char,
                    since: now,
                });
            }
        }
        written.lengths = lengths;
    }

    pub(super) fn came(&self, key: Key) -> Option<Instant> {
        self.came.get(&key).copied()
    }

    pub(super) fn thought(&self, key: usize) -> Option<(usize, Instant)> {
        self.thought.get(&key).copied()
    }

    pub(super) fn swapped(&self, fold: Fold) -> Option<&Was> {
        self.swaps.get(&fold)
    }

    pub(super) fn note(&self, key: usize, now: Instant) -> f32 {
        let Some(&since) = self.notes.get(&key) else {
            return 1.;
        };
        eased(since + Duration::from_secs_f32(SWAP), now, FADE)
    }

    pub(super) fn status(&self) -> Option<&(SharedString, Instant)> {
        self.status.as_ref()
    }

    pub(super) fn stop(&self, showing: bool, now: Instant) -> f32 {
        let done = self.stop.map_or(1., |since| eased(since, now, RISE));
        if showing { done } else { 1. - done }
    }

    pub(super) fn folded(&self, key: usize) -> Option<Instant> {
        self.folded.get(&key).copied()
    }

    pub(super) fn runs(&self, line: usize) -> &[Run] {
        self.written.get(&line).map_or(&[], |written| &written.runs)
    }

    pub(super) fn settle(&mut self, now: Instant) -> bool {
        let over = |since: Instant, length: f32| now >= since + Duration::from_secs_f32(length);
        self.came.retain(|key, since| {
            let length = match key {
                Key::Picture(_) => PICTURE,
                Key::Answer(_) | Key::Open => CHIPS,
                _ => RISE,
            };
            !over(*since, length)
        });
        self.swaps.retain(|_, was| !over(was.since, CROSSFADE));
        self.thought
            .retain(|_, (_, since)| !over(*since, CROSSFADE));
        self.notes.retain(|_, since| !over(*since, SWAP + FADE));
        self.status = self.status.take().filter(|(_, since)| !over(*since, ROLL));
        self.stop = self.stop.filter(|since| !over(*since, RISE));
        self.folded
            .retain(|_, since| !over(*since, HEIGHT.max(CHEVRON)));
        for written in self.written.values_mut() {
            let done = written
                .runs
                .iter()
                .take_while(|run| over(run.since, STREAM))
                .count();
            written.runs.drain(..done);
        }
        self.landing = self.landing.take().filter(|landing| match landing.line {
            Some((_, since)) => !over(since, LAND),
            None => now < landing.sent + SENT_WAIT,
        });
        self.answered = self
            .answered
            .take()
            .filter(|answered| !over(answered.since, LAND.max(PICK_FADE)));
        let writing = self
            .written
            .values()
            .any(|written| !written.runs.is_empty());
        !self.came.is_empty()
            || !self.swaps.is_empty()
            || !self.thought.is_empty()
            || !self.notes.is_empty()
            || self.status.is_some()
            || self.stop.is_some()
            || !self.folded.is_empty()
            || writing
            || self
                .landing
                .as_ref()
                .is_some_and(|landing| landing.line.is_some())
            || self.answered.is_some()
            || self.follow.is_some()
    }

    pub(super) fn reset(&mut self) {
        *self = Motion {
            still: self.still,
            ..Motion::default()
        };
    }
}

#[cfg(test)]
mod tests;
