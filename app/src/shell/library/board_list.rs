use std::path::PathBuf;

use gpui::{Context, prelude::*};

use super::{Edit, Section, Shell};
use crate::boards;

impl Shell {
    fn boards_profile(&self) -> Option<(u64, PathBuf)> {
        let profile = self.learning_profile()?;
        Some((profile, self.browser.profile_folder(profile)?))
    }

    pub(super) fn read_boards(&mut self, cx: &mut Context<Self>) {
        let Some((_, folder)) = self.boards_profile() else {
            self.board_list.clear();
            return;
        };
        self.boards_asked += 1;
        let asked = self.boards_asked;
        let read = cx.background_spawn(async move { boards::list(&folder) });
        cx.spawn(async move |shell, cx| {
            let listed = read.await;
            shell
                .update(cx, |shell, cx| {
                    if shell.boards_asked != asked || listed == shell.board_list {
                        return;
                    }
                    log!("browser: library boards {}", listed.len());
                    shell.board_list = listed;
                    if shell.section == Section::Boards {
                        shell.filter(true, cx);
                    }
                })
                .ok();
        })
        .detach();
    }

    pub(super) fn board_tabs(&self, id: &str) -> Vec<u64> {
        let mut tabs: Vec<u64> = (self.tabs.iter())
            .filter(|(tab, each)| {
                boards::id_in(&each.page.url) == Some(id)
                    || boards::id_in(&self.browser.pinned_url(**tab)) == Some(id)
            })
            .map(|(tab, _)| *tab)
            .collect();
        tabs.sort_unstable();
        tabs
    }

    pub fn open_board(&mut self, id: &str, cx: &mut Context<Self>) {
        self.open_listed_board(id, cx);
    }

    pub(super) fn open_listed_board(&mut self, id: &str, cx: &mut Context<Self>) {
        let open = self.board_tabs(id).first().copied();
        log!(
            "browser: library board {id} {}",
            if open.is_some() { "shown" } else { "opened" }
        );
        match open {
            Some(tab) => self.show_row(tab, cx),
            None => {
                let name = (self.board_list.iter())
                    .find(|board| board.id == id)
                    .map(|board| board.name.clone());
                self.open_board_tab(id, name, cx);
            }
        }
        self.set_library(false, cx);
    }

    fn open_board_tab(&mut self, id: &str, name: Option<String>, cx: &mut Context<Self>) {
        let tab = self.browser.open_at(&[boards::url(id)], false, 0, 0, cx);
        if let Some(name) = name.filter(|name| tab != 0 && name != "Board") {
            self.browser.rename_tab(tab, &name, cx);
        }
    }

    pub(in crate::shell) fn duplicate_board(&mut self, id: String, cx: &mut Context<Self>) {
        let Some((_, folder)) = self.boards_profile() else {
            return;
        };
        let copy = boards::new_id();
        let made = cx.background_spawn({
            let (id, copy) = (id.clone(), copy.clone());
            async move { boards::duplicate(&folder, &id, &copy) }
        });
        cx.spawn(async move |shell, cx| {
            let made = made.await;
            shell
                .update(cx, |shell, cx| match made {
                    Ok(name) => {
                        log!("browser: board {id} duplicated as {copy}");
                        shell.open_board_tab(&copy, Some(name), cx);
                        shell.set_library(false, cx);
                        shell.read_boards(cx);
                    }
                    Err(error) => log!("browser: board {id} duplicate {copy} failed: {error}"),
                })
                .ok();
        })
        .detach();
    }

    pub(in crate::shell) fn take_board(
        &mut self,
        profile: u64,
        id: String,
        cx: &mut Context<Self>,
    ) -> Option<Edit> {
        let folder = self.browser.profile_folder(profile)?;
        log!("browser: board {id} deleted");
        let tabs: Vec<Edit> = (self.board_tabs(&id).into_iter())
            .filter_map(|tab| {
                self.spot_of(tab)?;
                (Edit::Remove(tab).apply(self, cx))
                    .or_else(|| Edit::Close(vec![tab]).apply(self, cx))
            })
            .collect();
        let removed = cx.background_spawn({
            let id = id.clone();
            async move { boards::remove(&folder, &id) }
        });
        cx.spawn({
            let id = id.clone();
            async move |shell, cx| {
                let removed = removed.await;
                shell
                    .update(cx, |shell, cx| {
                        if let Err(error) = removed {
                            log!("browser: board {id} delete failed: {error}");
                        }
                        shell.read_boards(cx);
                    })
                    .ok();
            }
        })
        .detach();
        Some(Edit::RestoreBoard { profile, id, tabs })
    }

    pub(in crate::shell) fn restore_board(
        &mut self,
        profile: u64,
        id: String,
        tabs: Vec<Edit>,
        cx: &mut Context<Self>,
    ) {
        let Some(folder) = self.browser.profile_folder(profile) else {
            return;
        };
        log!("browser: board {id} restored");
        let restored = cx.background_spawn({
            let id = id.clone();
            async move { boards::restore(&folder, &id) }
        });
        cx.spawn(async move |shell, cx| {
            let restored = restored.await;
            shell
                .update(cx, |shell, cx| {
                    if let Err(error) = restored {
                        log!("browser: board {id} restore failed: {error}");
                    }
                    for tab in tabs.into_iter().rev() {
                        tab.apply(shell, cx);
                    }
                    shell.read_boards(cx);
                })
                .ok();
        })
        .detach();
    }

    pub(in crate::shell) fn keep_board_name(
        &mut self,
        tab: u64,
        name: &str,
        cx: &mut Context<Self>,
    ) {
        let url = (self.tabs.get(&tab)).map_or(String::new(), |each| each.page.url.to_string());
        let pinned = self.browser.pinned_url(tab);
        let Some(id) = (boards::id_in(&url).or(boards::id_in(&pinned))).map(str::to_owned) else {
            return;
        };
        let Some((_, folder)) = self.boards_profile() else {
            return;
        };
        let written = cx.background_spawn({
            let (id, name) = (id.clone(), name.to_owned());
            async move { boards::write_name(&folder, &id, &name) }
        });
        cx.spawn(async move |shell, cx| {
            if let Err(error) = written.await {
                log!("browser: board {id} name not kept: {error}");
            }
            shell.update(cx, |shell, cx| shell.read_boards(cx)).ok();
        })
        .detach();
    }
}
