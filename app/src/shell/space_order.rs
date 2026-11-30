use std::collections::HashMap;
use std::time::Instant;

use gpui::{
    App, Bounds, Context, DispatchPhase, DragMoveEvent, Entity, MouseButton, MouseUpEvent, Pixels,
    Point, Render, WeakEntity, Window, canvas, div, prelude::*,
};

use super::{Edit, Shell, What, row_spring};
use crate::sortable::{self, gap_at};
use crate::tokens::shell::library::{
    CARD_GAP, CARD_SCROLL_EDGE, CARD_SCROLL_SPEED, CARD_WIDTH, SPACES_LEFT,
};

#[derive(Clone, Copy)]
pub(super) struct DraggedSpace;

pub(super) struct SpaceDrag {
    space: u64,
    ghost: WeakEntity<SpaceGhost>,
    grab: f32,
    width: f32,
    pointer: Option<f32>,
    slot: Option<usize>,
    pub(super) last: Option<Instant>,
}

impl Shell {
    pub(super) fn space_drag(&self) -> Option<&SpaceDrag> {
        self.space_drag
            .as_ref()
            .filter(|drag| drag.ghost.upgrade().is_some())
    }

    #[cfg(test)]
    pub(super) fn space_dragged(&self, space: u64) -> bool {
        self.space_drag().is_some_and(|drag| drag.space == space)
    }

    pub(super) fn space_lifted(&self, space: u64) -> bool {
        self.space_lifted == Some(space)
    }

    pub(super) fn start_space_drag(
        shell: &WeakEntity<Shell>,
        space: u64,
        width: f32,
        grab: f32,
        cx: &mut gpui::App,
    ) -> Entity<SpaceGhost> {
        let ghost = cx.new(|_| SpaceGhost);
        let weak = ghost.downgrade();
        shell
            .update(cx, |shell, cx| {
                log!("browser: drag space {space}");
                shell.space_drag = Some(SpaceDrag {
                    space,
                    ghost: weak,
                    grab,
                    width,
                    pointer: None,
                    slot: None,
                    last: None,
                });
                shell.space_lifted = Some(space);
                cx.notify();
            })
            .ok();
        ghost
    }

    fn along_at(&self, position: Point<Pixels>, bounds: Bounds<Pixels>) -> (f32, bool) {
        let x = f32::from(position.x - bounds.left());
        (x + self.cards_at(), bounds.contains(&position))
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

    fn shifts_for(&self, from: usize, gap: usize) -> HashMap<u64, f32> {
        let (cells, _) = self.cells();
        let pitch = cells.first().copied().unwrap_or(0.);
        sortable::shifts_for(cells.len(), from, gap, pitch)
            .into_iter()
            .map(|(at, by)| (self.spaces[at].id, by))
            .collect()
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

    pub(super) fn drag_space_over(
        &mut self,
        event: &DragMoveEvent<DraggedSpace>,
        cx: &mut Context<Self>,
    ) {
        let (x, over) = self.along_at(event.event.position, event.bounds);
        let Some(drag) = self.space_drag() else {
            return;
        };
        let space = drag.space;
        if let Some(drag) = self.space_drag.as_mut() {
            drag.pointer = Some(x);
        }
        if over {
            self.place_space(space, cx);
        }
        cx.notify();
    }

    fn place_space(&mut self, space: u64, cx: &mut Context<Self>) {
        let Some(drag) = self.space_drag() else {
            return;
        };
        let (Some(pointer), slot) = (drag.pointer, drag.slot) else {
            return;
        };
        let middle = Self::held_middle(drag, pointer);
        let Some(from) = self.spaces.iter().position(|each| each.id == space) else {
            return;
        };
        let (cells, left) = self.cells();
        let gap = gap_at(&cells, left, from, middle);
        if slot.unwrap_or(from) != gap {
            let shifts = self.shifts_for(from, gap);
            self.shift_spaces(shifts, None, cx);
        }
        if let Some(drag) = self.space_drag.as_mut() {
            drag.slot = Some(gap);
        }
        cx.notify();
    }

    pub(super) fn drop_space(
        &mut self,
        position: Point<Pixels>,
        bounds: Bounds<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let Some(drag) = self.space_drag() else {
            return;
        };
        let (x, over) = self.along_at(position, bounds);
        let held = (
            drag.space,
            self.held_offset(drag.space, Self::held_middle(drag, x)),
        );
        let middle = Self::held_middle(drag, x);
        let Some(drag) = self.space_drag.take() else {
            return;
        };
        let space = drag.space;
        cx.notify();
        let from = self.spaces.iter().position(|each| each.id == space);
        let (cells, left) = self.cells();
        let gap = from
            .zip(over.then_some(()))
            .map(|(from, _)| gap_at(&cells, left, from, middle));
        let after = gap.and_then(|gap| self.after_gap(space, gap));
        let (Some(from), Some(gap), Some(after)) = (from, gap, after) else {
            return self.shift_spaces(HashMap::new(), Some(held), cx);
        };
        let mut shifts = self.shifts_for(from, gap);
        shifts.insert(space, sortable::slot_shift(from, gap, cells[0]));
        self.shift_spaces(shifts, Some(held), cx);
        log!("browser: dropped space {space} after {after}");
        if !self.reorder_space(space, after, cx) {
            self.shift_spaces(HashMap::new(), None, cx);
        }
    }

    pub(super) fn reorder_space(&mut self, space: u64, after: u64, cx: &mut Context<Self>) -> bool {
        let Some(back) = self.move_space(space, after, cx) else {
            return false;
        };
        self.keep(
            What::MOVE_SPACE,
            Some(Edit::MoveSpace { space, after: back }),
            cx,
        );
        true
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

    fn after_gap(&self, space: u64, gap: usize) -> Option<u64> {
        let others: Vec<u64> = self
            .spaces
            .iter()
            .map(|each| each.id)
            .filter(|&id| id != space)
            .collect();
        let from = self.spaces.iter().position(|each| each.id == space)?;
        if gap == from || gap > others.len() {
            return None;
        }
        Some(if gap == 0 { 0 } else { others[gap - 1] })
    }

    pub(super) fn move_space(
        &mut self,
        space: u64,
        after: u64,
        cx: &mut Context<Self>,
    ) -> Option<u64> {
        let from = self.spaces.iter().position(|each| each.id == space)?;
        let before = if from == 0 {
            0
        } else {
            self.spaces[from - 1].id
        };
        let gone = after != 0 && !self.spaces.iter().any(|each| each.id == after);
        if after == before || after == space || gone {
            return None;
        }
        self.browser.move_space(space, after, cx);
        Some(before)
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

    pub(super) fn step_space_slides(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.scroll_cards_under_drag(Instant::now(), cx) {
            window.request_animation_frame();
        }
        let (moving, settled) = self.space_sent.step(row_spring);
        if moving {
            window.request_animation_frame();
        } else if settled {
            log!("browser: spaces settled");
        }
        if !moving && self.space_drag().is_none() {
            self.space_lifted = None;
        }
    }

    pub(super) fn scroll_cards_under_drag(&mut self, now: Instant, cx: &mut Context<Self>) -> bool {
        let Some(drag) = self.space_drag() else {
            if let Some(drag) = self.space_drag.as_mut() {
                drag.last = None;
            }
            return false;
        };
        let Some(pointer) = drag.pointer else {
            return false;
        };
        let dt = drag
            .last
            .map_or(0., |last| now.duration_since(last).as_secs_f32().min(0.05));
        let (space, middle) = (drag.space, Self::held_middle(drag, pointer));
        if let Some(drag) = self.space_drag.as_mut() {
            drag.last = Some(now);
        }
        let (room, at) = (self.cards_room(), self.cards_at());
        let step = sortable::edge_scroll(
            middle - at,
            0.,
            self.library_width(),
            CARD_SCROLL_EDGE,
            CARD_SCROLL_SPEED,
            dt,
        );
        let by = (at + step).clamp(0., room) - at;
        if by == 0. {
            return true;
        }
        self.scroll_cards_to(at + by);
        if let Some(drag) = self.space_drag.as_mut() {
            drag.pointer = Some(pointer + by);
        }
        self.place_space(space, cx);
        true
    }

    pub(super) fn space_drop_listener(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let shell = cx.weak_entity();
        canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                        let position = event.position;
                        shell
                            .update(cx, |shell, cx| shell.drop_space(position, bounds, cx))
                            .ok();
                    }
                });
            },
        )
        .absolute()
        .size_full()
    }
}

pub(super) struct SpaceGhost;

impl Render for SpaceGhost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}
