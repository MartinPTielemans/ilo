use crate::tokens::{motion, size, space};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Hidden,
    Sheet,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dwell {
    Start,
    Cancel,
    Keep,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Chrome {
    pinned: bool,
    open: bool,
    awaiting_entry: bool,
    at_edge: bool,
    in_sheet: bool,
    over_sheet: bool,
}

pub const SHEET_RIGHT: f32 = space::SHEET_INSET + size::SHEET;

impl Chrome {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn mode(&self) -> Mode {
        match self.open || self.pinned {
            true => Mode::Sheet,
            false => Mode::Hidden,
        }
    }

    pub fn pinned(&self) -> bool {
        self.pinned
    }

    pub fn pointer_at(&mut self, x: f32) -> Dwell {
        let was = std::mem::replace(&mut self.at_edge, x <= motion::EDGE);
        self.in_sheet = x <= SHEET_RIGHT;
        if !self.in_sheet {
            self.over_sheet = false;
        }
        if self.mode() == Mode::Sheet {
            if !x.is_finite() {
                self.over_sheet = false;
                self.open = false;
                self.awaiting_entry = false;
            } else if self.in_sheet {
                self.awaiting_entry = false;
            } else if !self.awaiting_entry {
                self.open = false;
            }
            return Dwell::Keep;
        }
        match (was, self.at_edge) {
            (false, true) => Dwell::Start,
            (true, false) => Dwell::Cancel,
            _ => Dwell::Keep,
        }
    }

    pub fn dwell_elapsed(&mut self) {
        if self.at_edge {
            self.open = true;
            self.awaiting_entry = false;
        }
    }

    pub fn sheet_hovered(&mut self, hovered: bool) {
        self.over_sheet = hovered;
        if hovered {
            self.awaiting_entry = false;
        } else if !self.at_edge && !self.awaiting_entry {
            self.open = false;
        }
    }

    pub fn toggle_reveal(&mut self) -> Dwell {
        if self.pinned || self.open {
            self.pinned = false;
            self.open = false;
            self.over_sheet = false;
            self.awaiting_entry = false;
        } else {
            self.open = true;
            self.over_sheet = false;
            self.awaiting_entry = true;
        }
        Dwell::Cancel
    }

    pub fn toggle_pinned(&mut self) -> Dwell {
        self.pinned = !self.pinned;
        self.open = !self.pinned && self.over_sheet;
        self.awaiting_entry = false;
        Dwell::Cancel
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opened() -> Chrome {
        let mut chrome = Chrome::new();
        assert_eq!(chrome.pointer_at(0.), Dwell::Start);
        chrome.dwell_elapsed();
        assert_eq!(chrome.mode(), Mode::Sheet);
        chrome
    }

    #[test]
    fn the_chrome_rests_hidden_with_no_rail_or_bezel() {
        let mut chrome = Chrome::new();
        assert_eq!(chrome.mode(), Mode::Hidden);
        for x in [motion::EDGE + 1., 44., 600., f32::INFINITY] {
            assert_eq!(chrome.pointer_at(x), Dwell::Keep);
            assert_eq!(chrome.mode(), Mode::Hidden, "{x}");
        }
    }

    #[test]
    fn a_dwell_on_the_left_edge_opens_the_sheet() {
        let mut chrome = Chrome::new();
        assert_eq!(chrome.pointer_at(motion::EDGE), Dwell::Start);
        assert_eq!(chrome.pointer_at(1.), Dwell::Keep, "one dwell per visit");
        assert_eq!(
            chrome.mode(),
            Mode::Hidden,
            "nothing opens before the dwell"
        );
        chrome.dwell_elapsed();
        assert_eq!(chrome.mode(), Mode::Sheet);
    }

    #[test]
    fn leaving_the_edge_before_the_dwell_cancels_it() {
        let mut chrome = Chrome::new();
        chrome.pointer_at(2.);
        assert_eq!(chrome.pointer_at(motion::EDGE + 1.), Dwell::Cancel);
        chrome.dwell_elapsed();
        assert_eq!(chrome.mode(), Mode::Hidden);
    }

    #[test]
    fn the_sheet_stays_while_the_pointer_is_over_it_and_hides_past_its_edge() {
        let mut chrome = opened();
        chrome.sheet_hovered(true);
        chrome.pointer_at(SHEET_RIGHT);
        assert_eq!(chrome.mode(), Mode::Sheet);
        chrome.pointer_at(SHEET_RIGHT + 1.);
        assert_eq!(chrome.mode(), Mode::Hidden);
    }

    #[test]
    fn leaving_the_sheet_hides_it_unless_the_pointer_went_back_to_the_edge() {
        let mut chrome = opened();
        chrome.sheet_hovered(true);
        chrome.pointer_at(4.);
        chrome.sheet_hovered(false);
        assert_eq!(
            chrome.mode(),
            Mode::Sheet,
            "the inset gutter is still the edge"
        );
        chrome.pointer_at(120.);
        chrome.sheet_hovered(true);
        chrome.sheet_hovered(false);
        assert_eq!(chrome.mode(), Mode::Hidden);
    }

    #[test]
    fn a_pinned_sheet_survives_the_pointer_and_unpinning_hides_it() {
        let mut chrome = Chrome::new();
        chrome.toggle_pinned();
        assert!(chrome.pinned());
        assert_eq!(
            chrome.mode(),
            Mode::Sheet,
            "the shortcut opens it from hidden"
        );
        chrome.pointer_at(900.);
        chrome.sheet_hovered(false);
        chrome.pointer_at(f32::INFINITY);
        assert_eq!(chrome.mode(), Mode::Sheet);
        chrome.toggle_pinned();
        assert_eq!(chrome.mode(), Mode::Hidden);
    }

    #[test]
    fn unpinning_from_the_sheets_own_button_keeps_it_until_the_pointer_leaves() {
        let mut chrome = opened();
        chrome.sheet_hovered(true);
        chrome.toggle_pinned();
        chrome.toggle_pinned();
        assert_eq!(chrome.mode(), Mode::Sheet);
        chrome.pointer_at(SHEET_RIGHT + 40.);
        assert_eq!(chrome.mode(), Mode::Hidden);
    }

    #[test]
    fn shortcut_reveal_stays_until_entered_then_hides_on_leave() {
        let mut chrome = Chrome::new();
        chrome.pointer_at(640.);
        assert_eq!(chrome.toggle_reveal(), Dwell::Cancel);
        assert_eq!(chrome.mode(), Mode::Sheet);
        assert!(!chrome.pinned());

        chrome.pointer_at(480.);
        assert_eq!(chrome.mode(), Mode::Sheet);

        chrome.pointer_at(120.);
        chrome.sheet_hovered(true);
        assert_eq!(chrome.mode(), Mode::Sheet);

        chrome.pointer_at(SHEET_RIGHT + 20.);
        assert_eq!(chrome.mode(), Mode::Hidden);
    }

    #[test]
    fn shortcut_reveal_again_or_while_pinned_closes_immediately() {
        let mut chrome = Chrome::new();
        chrome.pointer_at(640.);
        chrome.toggle_reveal();
        assert_eq!(chrome.mode(), Mode::Sheet);
        chrome.toggle_reveal();
        assert_eq!(chrome.mode(), Mode::Hidden);

        chrome.toggle_pinned();
        assert!(chrome.pinned());
        chrome.toggle_reveal();
        assert!(!chrome.pinned());
        assert_eq!(chrome.mode(), Mode::Hidden);
    }

    #[test]
    fn closing_by_shortcut_while_hovered_never_breaks_later_shortcut_reveals() {
        let mut chrome = Chrome::new();
        chrome.pointer_at(120.);
        chrome.toggle_reveal();
        chrome.sheet_hovered(true);
        assert_eq!(chrome.mode(), Mode::Sheet);

        chrome.toggle_reveal();
        assert_eq!(chrome.mode(), Mode::Hidden);

        chrome.pointer_at(640.);
        chrome.toggle_reveal();
        assert_eq!(chrome.mode(), Mode::Sheet);

        chrome.pointer_at(500.);
        assert_eq!(chrome.mode(), Mode::Sheet);

        chrome.pointer_at(120.);
        chrome.sheet_hovered(true);
        chrome.pointer_at(SHEET_RIGHT + 20.);
        assert_eq!(chrome.mode(), Mode::Hidden);
    }

    #[test]
    fn every_mode_has_a_way_back_to_hidden() {
        let mut chrome = opened();
        chrome.pointer_at(f32::INFINITY);
        assert_eq!(
            chrome.mode(),
            Mode::Hidden,
            "the app going inactive hides it"
        );
        let mut chrome = opened();
        chrome.toggle_pinned();
        chrome.toggle_pinned();
        assert_eq!(chrome.mode(), Mode::Hidden);
    }
}
