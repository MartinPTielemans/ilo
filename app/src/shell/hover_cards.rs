use gpui::{App, Context};

use std::time::Duration;

use crate::folder_preview::Ask;
use crate::hover_card::{Action, Card, Hover, Icon};
use crate::recent::{self, Answer};
use crate::space_icon::has_icon;

use super::recent_downloads::{age, now};
use super::{PaneList, Shell, host};

pub(super) const PICTURE_HIDDEN: Duration = Duration::from_millis(400);
impl Shell {
    pub(super) fn card_changed(&self, tab: u64, cx: &mut App) {
        if let Some(card) = self.card(tab) {
            let card = self.with_recent(card, cx);
            self.browser.hover_card(Hover::Changed(card), cx);
        }
    }

    fn with_recent(&self, card: Card, cx: &App) -> Card {
        let recent = self.recent_profile(card.tab, cx).map(|profile| {
            let (now, today) = (now(), self.browser.day_starts()[0]);
            recent::shown(profile, |at| age(at, now, today), cx)
        });
        Card { recent, ..card }
    }

    fn recent_profile(&self, tab: u64, cx: &App) -> Option<u64> {
        let space = self.shown_space()?;
        let kept = self.pinned().contains(&tab) || self.favorites.contains(&tab);
        let alone = self.panes(tab).len() <= 1 && self.favorite_split(tab).is_none();
        let site = recent::source(&self.page(tab).url)?;
        let ours = space.agent.is_empty() && !self.one_space();
        (self.browser.recent_reached() && kept && alone && ours && recent::shows(site, cx))
            .then_some(space.profile)
    }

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
        let Some(profile) = self.recent_profile(tab, cx) else {
            return;
        };
        let said = match &answer {
            Answer::Rows { rows, .. } => format!("{} rows", rows.len()),
            Answer::SignedOut => "signed out".into(),
            Answer::Failed => "failed".into(),
        };
        log!("browser: tab {tab} recent {said}");
        recent::keep(profile, answer, cx);
        self.card_changed(tab, cx);
    }

    pub(super) fn card(&self, tab: u64) -> Option<Card> {
        let split = self
            .favorite_split(tab)
            .filter(|split| split.tabs[0] == tab);
        if tab == 0
            || self.is_folder(tab)
            || (self.panes(tab).len() > 1 && split.is_none())
            || !self.tabs.contains_key(&tab)
        {
            return None;
        }
        let icon_of = |tab: u64| match self.tabs.get(&tab) {
            Some(each) if has_icon(&each.page.icon) => Icon::Emoji(each.page.icon.clone()),
            each => Icon::Favicon(each.and_then(|each| each.favicon.clone())),
        };
        let host_of = |tab: u64| host(&self.page(tab).url).to_string();
        let (panes, focused) = match split {
            Some(split) => (split.tabs.clone(), self.favorite_focused(tab)),
            None => (Vec::new(), tab),
        };
        let host = match panes.is_empty() {
            true => host_of(tab),
            false => (panes.iter().map(|&pane| host_of(pane)))
                .collect::<Vec<_>>()
                .join(" · "),
        };
        Some(Card {
            tab,
            title: self.title(focused),
            host: host.into(),
            icon: icon_of(focused),
            pictured: !self.on_screen(tab) && !panes.iter().any(|&pane| self.on_screen(pane)),
            paused: self.frozen(tab),
            actions: self.card_actions(tab),
            panes: panes.iter().map(|&pane| (pane, icon_of(pane))).collect(),
            focused,
            ring: self.palette.accent.into(),
            recent: None,
        })
    }

    pub(super) fn card_actions(&self, tab: u64) -> Vec<Action> {
        let mut actions = Vec::new();
        let favorite = self.favorites.contains(&tab);
        if !self.one_space() {
            match favorite {
                true => actions.push(Action::Unfavorite),
                false if self.pinned().contains(&tab) => actions.push(Action::Unpin),
                false => actions.push(Action::Pin),
            }
            if !favorite && self.has_room_for(tab) {
                actions.push(Action::Favorite);
            }
        }
        if !favorite && self.split_partner(tab).is_some() {
            actions.push(Action::Split);
        }
        if self.page(tab).share_instead {
            actions.push(Action::ShareInstead);
        }
        actions
    }

    pub(super) fn on_screen(&self, tab: u64) -> bool {
        self.selected != 0 && !self.new_tab && self.panes(self.selected).contains(&tab)
    }

    pub(super) fn end_hovers(&self, cx: &mut App) {
        self.browser.tooltip(None, cx);
        self.browser.hover_card(Hover::Close, cx);
        self.browser.folder_preview(Ask::Close, cx);
    }

    pub(super) fn leave_popovers(&self, cx: &mut App) {
        self.end_hovers(cx);
        crate::menu::dismissed(cx);
        cx.defer(|cx| crate::boost_editor::leave(cx));
        crate::site_controls::dismissed(cx);
    }

    pub(super) fn hid_for_cards(&mut self, before: PaneList<u64>, cx: &mut Context<Self>) {
        let shown = self.panes(self.selected);
        self.card_hidden.retain(|tab| !shown.contains(tab));
        self.card_hidden.extend(
            before
                .into_iter()
                .filter(|tab| *tab != 0 && !shown.contains(tab)),
        );
        if self.card_hidden.is_empty() {
            self.card_wait = None;
            return;
        }
        self.card_wait = Some(cx.spawn(async move |shell, cx| {
            cx.background_executor().timer(PICTURE_HIDDEN).await;
            shell.update(cx, |shell, cx| shell.picture_hidden(cx)).ok();
        }));
    }

    fn picture_hidden(&mut self, cx: &mut Context<Self>) {
        self.card_wait = None;
        let mut hidden = std::mem::take(&mut self.card_hidden);
        hidden.dedup();
        for tab in hidden {
            let open = self.tabs.get(&tab).is_some_and(|each| !each.page.unloaded);
            if open && !self.on_screen(tab) {
                self.browser.card_picture(tab, self.scale, cx);
            }
        }
    }
}

#[cfg(test)]
mod tests;
