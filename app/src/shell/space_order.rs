use std::collections::HashMap;

use gpui::{App, Context, Render, WeakEntity, Window, div, prelude::*};

use super::{Shell, row_spring};
use crate::sortable::{self};
use crate::tokens::shell::library::{CARD_GAP, CARD_WIDTH, SPACES_LEFT};

pub(super) struct SpaceDrag {
    space: u64,
    ghost: WeakEntity<SpaceGhost>,
    grab: f32,
    width: f32,
    pointer: Option<f32>,
}

impl Shell {
    pub(super) fn space_drag(&self) -> Option<&SpaceDrag> {
        self.space_drag
            .as_ref()
            .filter(|drag| drag.ghost.upgrade().is_some())
    }

    fn cells(&self) -> (Vec<f32>, f32) {
        (
            vec![CARD_WIDTH + CARD_GAP; self.spaces.len()],
            SPACES_LEFT - CARD_GAP / 2.,
        )
    }

    fn held_middle(drag: &SpaceDrag, x: f32) -> f32 {
        sortable::held_middle(x, drag.grab, drag.width)
    }

    fn held_offset(&self, space: u64, middle: f32) -> f32 {
        let (cells, left) = self.cells();
        match self.spaces.iter().position(|each| each.id == space) {
            Some(index) => sortable::held_offset(middle, left, cells[index], index),
            None => 0.,
        }
    }

    fn shift_spaces(&mut self, shifts: HashMap<u64, f32>, held: Option<(u64, f32)>, cx: &App) {
        let now = crate::motion::start(cx);
        let spaces: Vec<u64> = self.spaces.iter().map(|space| space.id).collect();
        self.space_sent.send(spaces, shifts, held, now, row_spring);
    }

    pub(super) fn space_shift(&self, space: u64) -> f32 {
        if let Some(drag) = self.space_drag().filter(|drag| drag.space == space)
            && let Some(x) = drag.pointer
        {
            return self.held_offset(space, Self::held_middle(drag, x));
        }
        self.space_sent.drawn(space, row_spring)
    }

    pub(super) fn cancel_space_drag(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(drag) = self.space_drag() else {
            return false;
        };
        let held = drag.pointer.map(|x| {
            (
                drag.space,
                self.held_offset(drag.space, Self::held_middle(drag, x)),
            )
        });
        self.space_drag = None;
        self.shift_spaces(HashMap::new(), held, cx);
        cx.notify();
        true
    }

    pub(super) fn space_places(&self) -> HashMap<u64, f32> {
        let mut places = HashMap::new();
        let (cells, mut left) = self.cells();
        for (space, cell) in self.spaces.iter().zip(cells) {
            places.insert(space.id, left + cell / 2. + self.space_shift(space.id));
            left += cell;
        }
        places
    }

    pub(super) fn glide_spaces(&mut self, before: HashMap<u64, f32>, moved: bool, cx: &App) {
        let shifts = std::mem::take(&mut self.space_sent.to);
        let now = crate::motion::start(cx);
        if !moved {
            for (space, shift) in shifts {
                let by = shift + self.space_sent.slide(space, row_spring);
                self.space_sent.slides.insert(space, (by, now));
            }
            return;
        }
        if self.space_drag.take().is_some() {
            self.space_lifted = None;
        }
        for (key, at) in self.space_places() {
            let Some(&from) = before.get(&key) else {
                continue;
            };
            if from != at {
                let by = from - at + self.space_sent.slide(key, row_spring);
                self.space_sent.slides.insert(key, (by, now));
            }
        }
    }
}

pub(super) struct SpaceGhost;

impl Render for SpaceGhost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}
