use gpui::Context;

use super::Shell;

#[cfg(test)]
mod tests;

#[cfg(test)]
thread_local! {
    pub(super) static DRAWN: std::cell::Cell<(u32, Option<(Broom, f32)>)> =
        const { std::cell::Cell::new((0, None)) };
    pub(super) static CLEAR_DRAWN: std::cell::Cell<Option<f32>> =
        const { std::cell::Cell::new(None) };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Broom {
    Idle,
    Sorting,
    Failed,
    NothingToSort,
}

impl Broom {
    pub fn sorts(self) -> bool {
        matches!(self, Broom::Idle | Broom::Failed)
    }
}

pub(super) const NAME: &str = "Sort Tabs into Folders";

impl Shell {
    pub(super) fn start_broom(&self, cx: &mut Context<Self>) {
        let browser = self.browser.clone();
        cx.defer(move |cx| browser.start_broom(cx));
    }
}
