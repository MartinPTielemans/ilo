use gpui::App;

use super::Shell;
use crate::tab_picks::{Offer, Offered};

impl Shell {
    fn tabs_to_list(&self) -> Vec<u64> {
        match self.private {
            true => Vec::new(),
            false => self.today().to_vec(),
        }
    }

    pub fn lists_tabs_to_offer(&self) -> bool {
        !self.tabs_to_list().is_empty()
    }

    fn offered(&self, tab: u64) -> Offered {
        Offered {
            tab,
            title: self.title(tab),
            favicon: self.tabs.get(&tab).and_then(|tab| tab.favicon.clone()),
        }
    }

    pub fn tabs_listed(&self) -> Offer {
        let web = |tab: &u64| {
            let url = self.page(*tab).url;
            url.starts_with("https://") || url.starts_with("http://")
        };
        let tabs = (self.tabs_to_list().into_iter().filter(web))
            .map(|tab| self.offered(tab))
            .collect();
        Offer {
            space: self.space,
            tabs,
        }
    }

    pub fn tabs_to_offer(&self, agent: Option<&str>, cx: &App) -> Offer {
        let space = self.space;
        let listed = self.tabs_to_list();
        let fit = (self.browser).tabs_to_hand(agent, space, &listed, cx);
        let tabs = fit.into_iter().map(|tab| self.offered(tab)).collect();
        Offer { space, tabs }
    }
}

#[cfg(test)]
mod tests;
