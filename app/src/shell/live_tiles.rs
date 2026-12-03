use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use gpui::{App, Bounds, IntoElement, ParentElement, Pixels, Styled, canvas, div, px};

use super::browser::Browser;
use super::picture::next_request;
use crate::tokens::shell::agent_pointer::RING;
use crate::tokens::shell::conversation::PICTURE_RADIUS;

pub(super) struct LiveTiles {
    browser: Rc<dyn Browser>,
    live: RefCell<HashMap<u64, Bounds<Pixels>>>,
    refused: RefCell<HashMap<u64, Bounds<Pixels>>>,
    lent: RefCell<HashSet<u64>>,
    ever: Cell<bool>,
    asked: RefCell<HashMap<u64, u64>>,
}

pub(super) const TILE_RADIUS: f32 = PICTURE_RADIUS - RING;

impl LiveTiles {
    pub(super) fn new(browser: Rc<dyn Browser>) -> Rc<Self> {
        Rc::new(Self {
            browser,
            live: RefCell::default(),
            refused: RefCell::default(),
            lent: RefCell::default(),
            ever: Cell::new(false),
            asked: RefCell::default(),
        })
    }

    pub(super) fn over(
        self: &Rc<Self>,
        rail: impl IntoElement,
        drawn: Rc<RefCell<Vec<(u64, Bounds<Pixels>)>>>,
        held: bool,
    ) -> gpui::Div {
        let tiles = self.clone();
        let place = canvas(
            |_, _, _| {},
            move |area, _, _, cx| tiles.place(&drawn.borrow(), area, held, cx),
        )
        .absolute()
        .size_full();
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .w_full()
            .flex()
            .flex_col()
            .child(rail)
            .child(place)
    }

    fn place(
        &self,
        drawn: &[(u64, Bounds<Pixels>)],
        area: Bounds<Pixels>,
        held: bool,
        cx: &mut App,
    ) {
        let wanted: Vec<_> = (drawn.iter())
            .filter(|_| !held)
            .filter(|(tab, _)| !self.lent.borrow().contains(tab))
            .filter(|(_, picture)| inside(*picture, area))
            .map(|(tab, picture)| (*tab, page_in(*picture)))
            .collect();
        let gone: Vec<u64> = (self.live.borrow().keys())
            .filter(|tab| !wanted.iter().any(|(each, _)| each == *tab))
            .copied()
            .collect();
        for tab in gone {
            self.end(tab, cx);
        }
        self.refused
            .borrow_mut()
            .retain(|tab, _| drawn.iter().any(|(each, _)| each == tab));
        for (tab, at) in wanted {
            if self.live.borrow().get(&tab) == Some(&at)
                || self.refused.borrow().get(&tab) == Some(&at)
            {
                continue;
            }
            if self.browser.show_tile(tab, at, TILE_RADIUS, false) {
                self.ever.set(true);
                self.refused.borrow_mut().remove(&tab);
                if self.live.borrow_mut().insert(tab, at).is_none() {
                    log!("browser: task tile {tab} live");
                }
            } else {
                self.refused.borrow_mut().insert(tab, at);
                if self.live.borrow_mut().remove(&tab).is_some() {
                    self.picture_at_end(tab, cx);
                    log!("browser: task tile {tab} ended");
                }
            }
        }
    }

    pub(super) fn shown_any(&self) -> bool {
        self.ever.get()
    }

    pub(super) fn lend(&self, tab: u64) -> Option<Bounds<Pixels>> {
        self.lent.borrow_mut().insert(tab);
        self.refused.borrow_mut().remove(&tab);
        self.live.borrow_mut().remove(&tab)
    }

    pub(super) fn take_back(&self, tab: u64, at: Option<Bounds<Pixels>>) {
        self.lent.borrow_mut().remove(&tab);
        if let Some(at) = at
            && self.live.borrow_mut().insert(tab, at).is_none()
        {
            log!("browser: task tile {tab} live");
        }
    }

    fn end(&self, tab: u64, cx: &mut App) {
        if self.live.borrow().contains_key(&tab) {
            self.picture_at_end(tab, cx);
        }
        self.end_unpictured(tab);
    }

    fn end_unpictured(&self, tab: u64) {
        if self.live.borrow_mut().remove(&tab).is_some() {
            self.browser.end_tile(tab);
            log!("browser: task tile {tab} ended");
        }
    }

    fn picture_at_end(&self, tab: u64, cx: &mut App) {
        let request = next_request();
        self.asked.borrow_mut().insert(request, tab);
        self.browser.task_picture(tab, request, cx);
    }

    #[cfg(test)]
    pub(super) fn lent(&self) -> Vec<u64> {
        let mut lent: Vec<u64> = self.lent.borrow().iter().copied().collect();
        lent.sort_unstable();
        lent
    }

    #[cfg(test)]
    pub(super) fn asked_at_ends(&self) -> Vec<u64> {
        self.asked.borrow().keys().copied().collect()
    }

    pub(super) fn asked_at_end(&self, request: u64) -> Option<u64> {
        self.asked.borrow_mut().remove(&request)
    }

    pub(super) fn end_all(&self, cx: &mut App) {
        let tabs: Vec<u64> = self.live.borrow().keys().copied().collect();
        for tab in tabs {
            self.end(tab, cx);
        }
        self.refused.borrow_mut().clear();
    }

    pub(super) fn let_go(&self) {
        let tabs: Vec<u64> = self.live.borrow().keys().copied().collect();
        for tab in tabs {
            self.end_unpictured(tab);
        }
        self.refused.borrow_mut().clear();
        self.asked.borrow_mut().clear();
    }
}

impl Drop for LiveTiles {
    fn drop(&mut self) {
        self.let_go();
    }
}

fn inside(picture: Bounds<Pixels>, area: Bounds<Pixels>) -> bool {
    let (top_left, bottom_right) = (picture.origin, picture.bottom_right());
    top_left.x >= area.origin.x
        && top_left.y >= area.origin.y
        && bottom_right.x <= area.bottom_right().x
        && bottom_right.y <= area.bottom_right().y
}

pub(super) fn page_in(picture: Bounds<Pixels>) -> Bounds<Pixels> {
    picture.inset(px(RING))
}

#[cfg(test)]
mod tests;
