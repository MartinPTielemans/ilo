use gpui::{Context, Pixels, Size, px, size};

use super::{Folders, Shell, Space, SpaceEntry, Split, Theme};
use crate::tokens::shell::task_area::{BESIDE, BESIDE_GAP, BESIDE_LEAST, PAGE_LEAST};

fn panel_width(card: f32) -> f32 {
    let room = (card - BESIDE_GAP).max(0.);
    if room >= BESIDE + PAGE_LEAST {
        BESIDE
    } else if room >= BESIDE_LEAST + PAGE_LEAST {
        room - PAGE_LEAST
    } else {
        room * BESIDE_LEAST / (BESIDE_LEAST + PAGE_LEAST)
    }
}

impl Shell {
    pub(super) fn take_task_spaces(&mut self, spaces: Vec<SpaceEntry>) -> Vec<SpaceEntry> {
        let (tasks, spaces): (Vec<_>, Vec<_>) =
            spaces.into_iter().partition(|entry| !entry.5.is_empty());
        let mut old = std::mem::take(&mut self.task_spaces);
        self.task_spaces = tasks
            .into_iter()
            .map(|(id, name, color, profile, icon, agent, theme)| {
                match old.iter().position(|space| space.id == id) {
                    Some(at) => Space {
                        name,
                        agent,
                        ..old.swap_remove(at)
                    },
                    None => {
                        log!("browser: task space {id} {agent}");
                        Space {
                            id,
                            name,
                            color,
                            theme: Theme::parse(&theme),
                            icon,
                            profile,
                            agent,
                            pinned: Vec::new(),
                            today: Vec::new(),
                            splits: Vec::new(),
                            folders: Folders::default(),
                            shown: 0,
                            peeked: Vec::new(),
                            live_rooms: Default::default(),
                        }
                    }
                }
            })
            .collect();
        spaces
    }

    pub(super) fn agent_page_size(&self) -> Size<Pixels> {
        let (card, _) = self.page_frame(self.viewport);
        if self.page_fullscreen {
            return card.size;
        }
        let width = f32::from(card.size.width);
        size(
            px(width - panel_width(width) - BESIDE_GAP),
            card.size.height,
        )
    }

    pub(super) fn task_space(&self, space: u64) -> Option<&Space> {
        self.task_spaces.iter().find(|each| each.id == space)
    }

    pub(super) fn set_task_tabs(
        &mut self,
        space: u64,
        pinned: Vec<u64>,
        today: Vec<u64>,
        splits: Vec<Split>,
        cx: &mut Context<Self>,
    ) {
        let Some(entry) = self.task_spaces.iter_mut().find(|each| each.id == space) else {
            return;
        };
        entry.pinned = pinned;
        entry.today = today;
        entry.splits = splits;
        cx.notify();
    }

    pub(super) fn task_space_shown(&mut self, space: u64, cx: &mut Context<Self>) -> bool {
        if self.task_space(space).is_some() {
            self.task_core = space;
            log!("browser: task space {space} shown");
            cx.notify();
            return true;
        }
        if self.task_core == 0 {
            return false;
        }
        self.task_core = 0;
        if space == self.space {
            log!("browser: task space left");
            cx.notify();
            return true;
        }
        false
    }

    pub(super) fn task_tab_shown(&mut self, tab: u64, cx: &mut Context<Self>) -> bool {
        if self.task_core == 0 {
            return false;
        }
        log!("browser: task page {tab} shown");
        cx.notify();
        true
    }
}
