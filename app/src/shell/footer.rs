use gpui::{Pixels, Point};

use super::Shell;

pub(super) struct ButtonSwitch {}

impl Shell {
    pub(super) fn switch_space_button(&mut self, before: u64, _fades: bool) {
        let Some(_space) = self.spaces.iter().find(|space| space.id == before) else {
            return;
        };
        self.space_button_switch = Some(ButtonSwitch {});
    }

    pub(super) fn on_space_button(&self, position: Point<Pixels>) -> bool {
        (self.button_frames.borrow().get(SPACE_BUTTON))
            .is_some_and(|frame| frame.contains(&position))
    }
}

pub(super) const SPACE_BUTTON: &str = "space-button";
