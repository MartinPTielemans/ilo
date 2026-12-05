use gpui::{AnyElement, App, Window, div, prelude::*};

use super::Shell;

impl Shell {
    pub fn over_page(&self, window: &mut Window, cx: &App) -> AnyElement {
        div()
            .size_full()
            .relative()
            .child(self.drop_targets(window))
            .children(self.download_flight_drawn(window, cx))
            .into_any_element()
    }
}
