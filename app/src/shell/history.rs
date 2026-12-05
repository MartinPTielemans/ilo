use std::sync::Arc;

use gpui::{Context, Image, SharedString};

use super::{MenuEntry, Shell, menus::MenuAction};

#[derive(Clone, Debug, PartialEq)]
pub struct HistoryPage {
    pub offset: i32,
    pub url: SharedString,
    pub title: SharedString,
    pub favicon: Option<Arc<Image>>,
}

impl Shell {
    pub fn show_history(
        &mut self,
        tab: u64,
        forward: bool,
        pages: Vec<HistoryPage>,
        cx: &mut Context<Self>,
    ) {
        let Some((asked, way, position)) = self.history_asked else {
            return;
        };
        if (asked, way) != (tab, forward) {
            return;
        }
        self.history_asked = None;
        if pages.is_empty() || self.selected != tab {
            return;
        }
        let items = (pages.into_iter())
            .map(|page| {
                let title = if page.title.is_empty() {
                    page.url
                } else {
                    page.title
                };
                let offset = page.offset;
                let go: MenuAction = Box::new(move |shell, cx| {
                    log!("browser: command history {offset} via sidebar");
                    shell.browser.go_to_history(tab, offset, cx)
                });
                (MenuEntry::named(title, true).page(page.favicon), go)
            })
            .collect();
        self.show_menu(items, position, None, cx);
    }
}

#[cfg(test)]
#[path = "history/tests.rs"]
mod tests;
