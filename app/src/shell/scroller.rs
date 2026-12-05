use gpui::{App, Global};

use crate::tokens::shell::scroller::GUTTER;

use super::Shell;

pub struct ScrollBarsShown(pub bool);

impl Global for ScrollBarsShown {}

pub fn follow_scroll_bars(cx: &mut App) {
    let shown = !cx.should_auto_hide_scrollbars();
    if cx.try_global::<ScrollBarsShown>().map(|bars| bars.0) != Some(shown) {
        crate::log!(
            "browser: scroll bars {}",
            if shown { "always" } else { "while scrolling" }
        );
        cx.set_global(ScrollBarsShown(shown));
        cx.refresh_windows();
    }
}

impl Shell {
    fn list_overflows(&self) -> bool {
        f32::from(self.list_scroll.max_offset().y) > 0.5
    }

    pub(super) fn scroller_gutter(&self) -> f32 {
        if self.legacy_scroller && self.list_overflows() {
            GUTTER
        } else {
            0.
        }
    }

    pub(super) fn rows_width(&self) -> f32 {
        self.width() - self.scroller_gutter()
    }
}
