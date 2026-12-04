use std::sync::Arc;

use gpui::{
    AnyElement, App, Hsla, Image, Role, SharedString, Window, div, img, prelude::*, px, svg,
};

use crate::agents::task::handed::Picked;
use crate::shell::MenuEntry;
use crate::tokens::tab_picks::{
    BETWEEN, CHIP_GAP, CHIP_HEIGHT, CHIP_LEFT, CHIP_MAX, CHIP_RADIUS, CHIP_RIGHT, CLOSE, ICON,
    INSET, NOT_HANDED, TITLE, TITLE_LINE,
};

pub const YOUR_TABS: &str = "Your Tabs";
const YOUR_TABS_ICON: &str = "icons/app-window.svg";
pub const ALL_TABS: &str = "All Tabs";
const NO_FAVICON: &str = "icons/globe.svg";
const CLOSE_ICON: &str = "icons/x.svg";

pub fn remove(title: &str) -> String {
    format!("Remove {title}")
}

pub fn not_moved(title: &str) -> String {
    format!("{title}, not moved to the thread")
}

#[derive(Clone)]
pub struct Offered {
    pub tab: u64,
    pub title: SharedString,
    pub favicon: Option<Arc<Image>>,
}

impl std::fmt::Debug for Offered {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Offered({})", self.tab)
    }
}

#[derive(Clone, Debug, Default)]
pub struct Offer {
    pub space: u64,
    pub tabs: Vec<Offered>,
}

#[derive(Default)]
pub struct Picks {
    space: u64,
    chips: Vec<Offered>,
}

impl std::fmt::Debug for Picks {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Picks({})", self.chips.len())
    }
}

impl Picks {
    pub fn is_empty(&self) -> bool {
        self.chips.is_empty()
    }

    pub fn chips(&self) -> &[Offered] {
        &self.chips
    }

    pub fn tabs(&self) -> Vec<u64> {
        self.chips.iter().map(|chip| chip.tab).collect()
    }

    pub fn flip(&mut self, space: u64, offered: Offered) -> bool {
        if self.space != space {
            self.chips.clear();
            self.space = space;
        }
        if self.unpick(offered.tab) {
            return false;
        }
        self.chips.push(offered);
        true
    }

    pub fn set_all(&mut self, space: u64, listed: &[Offered], pick: bool) {
        if self.space != space {
            self.chips.clear();
            self.space = space;
        }
        let picked = |chips: &[Offered], tab: u64| chips.iter().any(|chip| chip.tab == tab);
        if !pick {
            return self.chips.retain(|chip| !picked(listed, chip.tab));
        }
        for each in listed {
            if !picked(&self.chips, each.tab) {
                self.chips.push(each.clone());
            }
        }
    }

    pub fn unpick(&mut self, tab: u64) -> bool {
        let before = self.chips.len();
        self.chips.retain(|chip| chip.tab != tab);
        self.chips.len() != before
    }

    pub fn unpick_last(&mut self) -> bool {
        self.chips.pop().is_some()
    }

    pub fn keep(&mut self, offer: &Offer) -> bool {
        if offer.space != self.space {
            return !std::mem::take(&mut self.chips).is_empty();
        }
        let mut changed = false;
        self.chips.retain_mut(|chip| {
            let now = offer.tabs.iter().find(|each| each.tab == chip.tab);
            let Some(now) = now else {
                changed = true;
                return false;
            };
            let same_icon = match (&chip.favicon, &now.favicon) {
                (Some(was), Some(is)) => Arc::ptr_eq(was, is),
                (None, None) => true,
                _ => false,
            };
            if chip.title != now.title || !same_icon {
                (*chip, changed) = (now.clone(), true);
            }
            true
        });
        changed
    }

    pub fn take(&mut self) -> Picked {
        let tabs = self.chips.drain(..).map(|chip| chip.tab).collect();
        Picked::of_chips(self.space, tabs)
    }

    pub fn clear(&mut self) {
        self.chips.clear();
    }
}

pub fn row(
    listed: impl FnOnce(&mut App) -> (Offer, Vec<u64>) + 'static,
    flip: impl Fn(u64, Offered, &mut App) -> bool + Clone + 'static,
    set_all: impl FnOnce(u64, Vec<Offered>, bool, &mut App) + 'static,
) -> crate::plus::Row {
    let entry = MenuEntry::new(YOUR_TABS, true).icon(YOUR_TABS_ICON);
    crate::plus::Row::over(entry, move |cx| {
        let (offer, picked) = listed(cx);
        let all = all_checked(&offer, &picked).map(|checked| {
            let entry = MenuEntry {
                checked,
                spoken: Some(all_tabs_spoken(offer.tabs.len()).into()),
                ..MenuEntry::new(ALL_TABS, true)
            };
            let (space, tabs) = (offer.space, offer.tabs.clone());
            crate::plus::Row::new(entry, move |_, cx| set_all(space, tabs, !checked, cx))
        });
        let tabs = entries(&offer, &picked, flip).into_iter();
        all.into_iter()
            .chain(tabs.map(crate::plus::Row::staying))
            .collect()
    })
}

fn all_tabs_spoken(tabs: usize) -> String {
    format!("{}, {tabs} tabs", MenuEntry::label(ALL_TABS))
}

fn all_checked(offer: &Offer, picked: &[u64]) -> Option<bool> {
    (offer.tabs.len() >= 2).then(|| (offer.tabs.iter()).all(|each| picked.contains(&each.tab)))
}

fn entries(
    offer: &Offer,
    picked: &[u64],
    flip: impl Fn(u64, Offered, &mut App) -> bool + Clone + 'static,
) -> Vec<MenuEntry> {
    let space = offer.space;
    (offer.tabs.iter())
        .map(|offered| {
            let (flip, tab) = (flip.clone(), offered.clone());
            MenuEntry {
                page: true,
                favicon: offered.favicon.clone(),
                checked: picked.contains(&offered.tab),
                ..MenuEntry::named(offered.title.clone(), true)
            }
            .stays(move |cx| flip(space, tab.clone(), cx))
        })
        .collect()
}

pub struct Look {
    pub fill: Hsla,
    pub ink: Hsla,
    pub dim: Hsla,
    pub a11y: bool,
}

fn icon(favicon: Option<Arc<Image>>, ink: Hsla) -> AnyElement {
    let globe = move || {
        svg()
            .path(NO_FAVICON)
            .size(px(ICON))
            .flex_none()
            .text_color(ink)
            .into_any_element()
    };
    match favicon {
        Some(favicon) => img(favicon)
            .size(px(ICON))
            .flex_none()
            .with_loading(globe)
            .into_any_element(),
        None => globe(),
    }
}

fn chip(id: (&'static str, u64), offered: &Offered, look: &Look) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .flex_none()
        .max_w(px(CHIP_MAX))
        .h(px(CHIP_HEIGHT))
        .pl(px(CHIP_LEFT))
        .pr(px(CHIP_RIGHT))
        .flex()
        .items_center()
        .gap(px(CHIP_GAP))
        .rounded(px(CHIP_RADIUS))
        .bg(look.fill)
        .text_color(look.ink)
        .text_size(px(TITLE))
        .line_height(px(TITLE_LINE))
        .child(icon(offered.favicon.clone(), look.ink))
        .child(div().min_w_0().truncate().child(offered.title.clone()))
}

pub fn chips(
    picks: &Picks,
    look: &Look,
    unpick: impl Fn(u64, &mut Window, &mut App) + Clone + 'static,
) -> gpui::Div {
    let each = picks.chips.iter().map(|offered| {
        let (unpick, tab) = (unpick.clone(), offered.tab);
        let close = div()
            .id(("tab-pick-remove", tab))
            .flex_none()
            .cursor_pointer()
            .when(look.a11y, |close| {
                close.role(Role::Button).aria_label(remove(&offered.title))
            })
            .on_click(move |_, window, cx| unpick(tab, window, cx))
            .child(
                svg()
                    .path(CLOSE_ICON)
                    .size(px(CLOSE))
                    .flex_none()
                    .text_color(look.dim),
            );
        chip(("tab-pick", tab), offered, look).child(close)
    });
    div()
        .flex_none()
        .px(px(INSET))
        .pt(px(INSET))
        .flex()
        .flex_wrap()
        .gap(px(BETWEEN))
        .children(each)
}

pub fn sent(message: usize, chips: &[crate::agents::task::handed::Chip], look: &Look) -> gpui::Div {
    let each = chips.iter().enumerate().map(|(at, sent)| {
        let offered = Offered {
            tab: sent.tab,
            title: sent.title.clone(),
            favicon: None,
        };
        let id = ("tab-sent", (message as u64) << 16 | at as u64);
        chip(id, &offered, look)
            .when(!sent.handed, |chip| chip.opacity(NOT_HANDED))
            .when(look.a11y && !sent.handed, |chip| {
                chip.aria_label(not_moved(&sent.title))
            })
    });
    div().flex().flex_wrap().gap(px(BETWEEN)).children(each)
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod properties {
    use proptest::prelude::*;

    use super::{Offer, Offered, Picks};

    #[derive(Clone, Debug)]
    enum Op {
        Flip(u64, u64),
        SetAll(u64, Vec<u64>, bool),
        Unpick(u64),
        UnpickLast,
        Keep(u64, Vec<u64>),
    }

    fn offered(tab: u64) -> Offered {
        Offered {
            tab,
            title: format!("Tab {tab}").into(),
            favicon: None,
        }
    }

    fn op() -> impl Strategy<Value = Op> {
        let tabs = || proptest::collection::vec(0u64..6, 0..6);
        prop_oneof![
            (1u64..3, 0u64..6).prop_map(|(space, tab)| Op::Flip(space, tab)),
            (1u64..3, tabs(), any::<bool>())
                .prop_map(|(space, tabs, pick)| Op::SetAll(space, tabs, pick)),
            (0u64..6).prop_map(Op::Unpick),
            Just(Op::UnpickLast),
            (1u64..3, tabs()).prop_map(|(space, tabs)| Op::Keep(space, tabs)),
        ]
    }

    proptest! {
        #[test]
        fn a_tab_is_picked_at_most_once_and_only_while_offered(ops in proptest::collection::vec(op(), 0..40)) {
            let mut picks = Picks::default();
            for op in ops {
                let before = picks.tabs();
                match op.clone() {
                    Op::Flip(_, tab) => {
                        let picked = picks.flip(match op { Op::Flip(space, _) => space, _ => 0 }, offered(tab));
                        prop_assert_eq!(picked, picks.tabs().contains(&tab));
                    }
                    Op::SetAll(space, tabs, pick) => {
                        let listed: Vec<Offered> = tabs.iter().copied().map(offered).collect();
                        picks.set_all(space, &listed, pick);
                        for tab in &tabs {
                            prop_assert_eq!(picks.tabs().contains(tab), pick);
                        }
                    }
                    Op::Unpick(tab) => {
                        prop_assert_eq!(picks.unpick(tab), before.contains(&tab));
                        prop_assert!(!picks.tabs().contains(&tab));
                    }
                    Op::UnpickLast => {
                        prop_assert_eq!(picks.unpick_last(), !before.is_empty());
                        prop_assert_eq!(picks.tabs().len(), before.len().saturating_sub(1));
                    }
                    Op::Keep(space, tabs) => {
                        let offer = Offer {
                            space,
                            tabs: tabs.iter().copied().map(offered).collect(),
                        };
                        let changed = picks.keep(&offer);
                        prop_assert!(picks.tabs().iter().all(|tab| tabs.contains(tab)));
                        prop_assert_eq!(changed, picks.tabs() != before);
                    }
                }
                let now = picks.tabs();
                let mut unique = now.clone();
                unique.sort_unstable();
                unique.dedup();
                prop_assert_eq!(unique.len(), now.len());
            }
        }
    }
}
