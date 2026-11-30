use std::{sync::Arc, time::Duration};

use gpui::{Context, Image, Modifiers, Pixels, Point, SharedString};

use super::{Command, MenuEntry, Shell, menus::MenuAction};

pub(super) const HOLD: Duration = Duration::from_millis(500);

#[derive(Clone, Debug, PartialEq)]
pub struct HistoryPage {
    pub offset: i32,
    pub url: SharedString,
    pub title: SharedString,
    pub favicon: Option<Arc<Image>>,
}

fn offset_of(command: Command) -> Option<i32> {
    match command {
        Command::Back => Some(-1),
        Command::Forward => Some(1),
        Command::Reload => Some(0),
        _ => None,
    }
}

impl Shell {
    pub(super) fn ask_history(
        &mut self,
        forward: bool,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let command = if forward {
            Command::Forward
        } else {
            Command::Back
        };
        if self.selected == 0 || !self.offers(command) {
            return;
        }
        self.history_asked = Some((self.selected, forward, position));
        self.browser.tab_history(self.selected, forward, cx);
    }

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

    pub(super) fn open_history(&mut self, command: Command, cx: &mut Context<Self>) {
        let Some(offset) = offset_of(command) else {
            return;
        };
        if self.selected == 0 || !self.offers(command) {
            return;
        }
        log!(
            "browser: command {} in the background via sidebar",
            command.name()
        );
        self.browser.open_history(self.selected, offset, cx);
    }

    pub(super) fn press_nav(
        &mut self,
        command: Command,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.nav_held = false;
        let forward = match command {
            Command::Back => false,
            Command::Forward => true,
            _ => return,
        };
        self.nav_hold = Some(cx.spawn(async move |shell, cx| {
            cx.background_executor().timer(HOLD).await;
            shell
                .update(cx, |shell, cx| {
                    shell.nav_hold = None;
                    shell.nav_held = true;
                    shell.let_go_nav(cx);
                    shell.ask_history(forward, position, cx);
                })
                .ok();
        }));
    }

    pub(super) fn release_nav(&mut self) {
        self.nav_hold = None;
    }

    pub(super) fn click_nav(
        &mut self,
        command: Command,
        modifiers: Modifiers,
        cx: &mut Context<Self>,
    ) {
        self.nav_hold = None;
        if std::mem::take(&mut self.nav_held) {
            return;
        }
        match modifiers.secondary(cx) && offset_of(command).is_some() {
            true => self.open_history(command, cx),
            false => self.run(command, "sidebar", cx),
        }
    }
}

#[cfg(test)]
#[path = "history/tests.rs"]
mod tests;
