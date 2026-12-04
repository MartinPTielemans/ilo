use crate::edge_sense::Edge;
use crate::tokens::{motion, size, space};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Rail,
    Bezel,
    Sheet,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dwell {
    Start,
    Cancel,
    Keep,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chrome {
    mode: Mode,
    page_shown: bool,
    near: bool,
    rail_hovered: bool,
    edge: Edge,
}

pub const SHEET_RIGHT: f32 = space::SHEET_INSET + size::SHEET;

impl Chrome {
    pub fn new(page_shown: bool) -> Self {
        Self {
            mode: Mode::Rail,
            page_shown,
            near: true,
            rail_hovered: false,
            edge: Edge::Busy,
        }
    }

    pub fn mode(&self) -> Mode {
        self.mode
    }

    fn resting(&self) -> Mode {
        match self.near || !self.page_shown || self.edge == Edge::Clear {
            true => Mode::Rail,
            false => Mode::Bezel,
        }
    }

    fn rest(&mut self) -> Dwell {
        self.mode = self.resting();
        match self.mode != Mode::Rail && std::mem::take(&mut self.rail_hovered) {
            true => Dwell::Cancel,
            false => Dwell::Keep,
        }
    }

    pub fn pointer_at(&mut self, x: f32) -> Dwell {
        if x <= motion::APPROACH {
            self.near = true;
        } else if x > motion::LEAVE {
            self.near = false;
        }
        match self.mode {
            Mode::Sheet if x <= SHEET_RIGHT => Dwell::Keep,
            _ => self.rest(),
        }
    }

    pub fn rail_hovered(&mut self, hovered: bool) -> Dwell {
        match (self.mode, hovered) {
            (Mode::Bezel, true) => {
                self.near = true;
                self.mode = Mode::Rail;
                Dwell::Keep
            }
            (Mode::Rail, true) if !self.rail_hovered => {
                self.rail_hovered = true;
                Dwell::Start
            }
            (Mode::Rail, false) if self.rail_hovered => {
                self.rail_hovered = false;
                Dwell::Cancel
            }
            _ => Dwell::Keep,
        }
    }

    pub fn dwell_elapsed(&mut self) {
        if self.mode == Mode::Rail && self.rail_hovered {
            self.rail_hovered = false;
            self.mode = Mode::Sheet;
        }
    }

    pub fn sheet_hovered(&mut self, hovered: bool) {
        if self.mode == Mode::Sheet && !hovered {
            self.rest();
        }
    }

    pub fn page_shown(&mut self, shown: bool) -> Dwell {
        self.page_shown = shown;
        match self.mode {
            Mode::Sheet => Dwell::Keep,
            _ => self.rest(),
        }
    }

    pub fn sensed(&mut self, edge: Edge) -> Dwell {
        self.edge = edge;
        match self.mode {
            Mode::Sheet => Dwell::Keep,
            _ => self.rest(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reading() -> Chrome {
        let mut chrome = Chrome::new(true);
        chrome.pointer_at(600.);
        chrome
    }

    #[test]
    fn the_rail_rests_open_until_a_page_wants_the_room() {
        let mut chrome = Chrome::new(false);
        assert_eq!(chrome.mode(), Mode::Rail);
        chrome.pointer_at(900.);
        assert_eq!(
            chrome.mode(),
            Mode::Rail,
            "a blank tab has nothing to cover"
        );
        chrome.page_shown(true);
        assert_eq!(chrome.mode(), Mode::Bezel);
        chrome.page_shown(false);
        assert_eq!(chrome.mode(), Mode::Rail);
    }

    #[test]
    fn the_pointer_slims_the_rail_past_leave_and_wakes_it_at_approach() {
        let mut chrome = Chrome::new(true);
        chrome.pointer_at(motion::LEAVE);
        assert_eq!(chrome.mode(), Mode::Rail);
        chrome.pointer_at(motion::LEAVE + 1.);
        assert_eq!(chrome.mode(), Mode::Bezel);
        chrome.pointer_at(motion::APPROACH + 1.);
        assert_eq!(chrome.mode(), Mode::Bezel, "between the two edges it holds");
        chrome.pointer_at(motion::APPROACH);
        assert_eq!(chrome.mode(), Mode::Rail);
        chrome.pointer_at(motion::APPROACH + 30.);
        assert_eq!(chrome.mode(), Mode::Rail, "and holds the other way too");
    }

    #[test]
    fn hovering_the_bezel_wakes_the_rail_without_opening_the_sheet() {
        let mut chrome = reading();
        assert_eq!(chrome.mode(), Mode::Bezel);
        assert_eq!(chrome.rail_hovered(true), Dwell::Keep);
        assert_eq!(chrome.mode(), Mode::Rail);
        chrome.dwell_elapsed();
        assert_eq!(chrome.mode(), Mode::Rail);
    }

    #[test]
    fn a_dwell_on_the_rail_opens_the_sheet() {
        let mut chrome = Chrome::new(true);
        assert_eq!(chrome.rail_hovered(true), Dwell::Start);
        assert_eq!(
            chrome.rail_hovered(true),
            Dwell::Keep,
            "one dwell per hover"
        );
        chrome.dwell_elapsed();
        assert_eq!(chrome.mode(), Mode::Sheet);
    }

    #[test]
    fn leaving_the_rail_before_the_dwell_cancels_it() {
        let mut chrome = Chrome::new(true);
        chrome.rail_hovered(true);
        assert_eq!(chrome.rail_hovered(false), Dwell::Cancel);
        chrome.dwell_elapsed();
        assert_eq!(chrome.mode(), Mode::Rail);
    }

    #[test]
    fn slimming_under_a_hovered_rail_cancels_its_dwell() {
        let mut chrome = Chrome::new(true);
        chrome.rail_hovered(true);
        assert_eq!(chrome.pointer_at(900.), Dwell::Cancel);
        assert_eq!(chrome.mode(), Mode::Bezel);
        chrome.dwell_elapsed();
        assert_eq!(chrome.mode(), Mode::Bezel);
    }

    #[test]
    fn the_sheet_stays_while_the_pointer_is_over_it_and_closes_past_its_edge() {
        let mut chrome = Chrome::new(true);
        chrome.rail_hovered(true);
        chrome.dwell_elapsed();
        chrome.pointer_at(SHEET_RIGHT);
        assert_eq!(chrome.mode(), Mode::Sheet);
        chrome.page_shown(false);
        assert_eq!(
            chrome.mode(),
            Mode::Sheet,
            "a tab switch from the sheet keeps it"
        );
        chrome.page_shown(true);
        chrome.pointer_at(SHEET_RIGHT + 1.);
        assert_eq!(chrome.mode(), Mode::Bezel);
    }

    #[test]
    fn leaving_the_sheet_rests_where_the_pointer_and_page_say() {
        let mut chrome = Chrome::new(true);
        chrome.rail_hovered(true);
        chrome.dwell_elapsed();
        chrome.sheet_hovered(true);
        assert_eq!(chrome.mode(), Mode::Sheet);
        chrome.sheet_hovered(false);
        assert_eq!(
            chrome.mode(),
            Mode::Rail,
            "the pointer is still near the edge"
        );
        chrome.rail_hovered(true);
        chrome.dwell_elapsed();
        chrome.pointer_at(SHEET_RIGHT + 200.);
        assert_eq!(chrome.mode(), Mode::Bezel);
    }

    #[test]
    fn a_page_with_a_clear_left_edge_keeps_the_rail_and_a_web_app_slims_it() {
        let mut chrome = reading();
        assert_eq!(chrome.mode(), Mode::Bezel, "an unsensed page yields");
        chrome.sensed(Edge::Clear);
        assert_eq!(chrome.mode(), Mode::Rail);
        chrome.pointer_at(900.);
        assert_eq!(
            chrome.mode(),
            Mode::Rail,
            "nothing to cover, nothing to slim for"
        );
        chrome.sensed(Edge::Busy);
        assert_eq!(chrome.mode(), Mode::Bezel);
        chrome.rail_hovered(true);
        chrome.rail_hovered(true);
        chrome.dwell_elapsed();
        chrome.sensed(Edge::Clear);
        chrome.sensed(Edge::Busy);
        assert_eq!(
            chrome.mode(),
            Mode::Sheet,
            "sensing never yanks an open sheet"
        );
    }

    #[test]
    fn every_mode_has_a_way_back_to_the_rail() {
        let mut chrome = reading();
        chrome.pointer_at(10.);
        assert_eq!(chrome.mode(), Mode::Rail);
        chrome.rail_hovered(true);
        chrome.dwell_elapsed();
        assert_eq!(chrome.mode(), Mode::Sheet);
        chrome.sheet_hovered(false);
        assert_eq!(chrome.mode(), Mode::Rail);
    }
}
