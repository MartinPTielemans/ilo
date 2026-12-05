use gpui::{App, Context};

use crate::recent::{self, Answer};

use super::Shell;

impl Shell {
    pub fn recent_site(&self, tab: u64) -> Option<&'static str> {
        let kept = self.pinned().contains(&tab) || self.favorites.contains(&tab);
        let ours = self.shown_space()?.agent.is_empty() && !self.one_space();
        (self.browser.recent_reached() && kept && ours)
            .then(|| recent::source(&self.page(tab).url))
            .flatten()
    }

    pub fn recent_switch(&self, tab: u64, cx: &App) -> Option<bool> {
        let site = self.recent_site(tab).filter(|_| recent::on(cx))?;
        Some(recent::shows(site, cx))
    }

    pub fn recent_answered(&mut self, tab: u64, answer: Answer, cx: &mut Context<Self>) {
        let Some(space) = self.shown_space() else {
            return;
        };
        if self.recent_site(tab).is_none() {
            return;
        }
        let said = match &answer {
            Answer::Rows { rows, .. } => format!("{} rows", rows.len()),
            Answer::SignedOut => "signed out".into(),
            Answer::Failed => "failed".into(),
        };
        log!("browser: tab {tab} recent {said}");
        recent::keep(space.profile, answer, cx);
    }

    pub(super) fn on_screen(&self, tab: u64) -> bool {
        self.selected != 0 && !self.new_tab && self.panes(self.selected).contains(&tab)
    }

    pub(super) fn end_hovers(&self, cx: &mut App) {
        self.browser.tooltip(None, cx);
    }

    pub(super) fn leave_popovers(&self, cx: &mut App) {
        self.end_hovers(cx);
        crate::menu::dismissed(cx);
        cx.defer(|cx| crate::boost_editor::leave(cx));
        crate::site_controls::dismissed(cx);
    }
}
