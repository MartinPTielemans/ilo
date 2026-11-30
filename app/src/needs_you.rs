use std::collections::HashSet;
use std::rc::Rc;

use gpui::{App, Global, SharedString};

use crate::agents::page::clip;
use crate::agents::task::handed::NEW_THREAD;
use crate::agents::task::{Card, Dot, Word};

pub const NOTIFICATIONS: &str = "Notifications";
pub const WHEN_TO_NOTIFY: &str = "Notify";
const NOTIFY_AWAY: &str = concat!("When ", env!("PRODUCT_NAME"), " isn't in front");
const NOTIFY_ALWAYS: &str = "Always";
const NOTIFY_NEVER: &str = "Never";
const REPLIED: &str = "Replied";
const TITLE_CHARS: usize = 80;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Notify {
    #[default]
    Away,
    Always,
    Never,
}

impl Notify {
    pub const ALL: [Notify; 3] = [Notify::Away, Notify::Always, Notify::Never];

    pub fn id(self) -> &'static str {
        match self {
            Notify::Away => "away",
            Notify::Always => "always",
            Notify::Never => "never",
        }
    }

    pub fn from_id(id: &str) -> Option<Notify> {
        Notify::ALL.into_iter().find(|each| each.id() == id)
    }

    pub fn title(self) -> &'static str {
        match self {
            Notify::Away => NOTIFY_AWAY,
            Notify::Always => NOTIFY_ALWAYS,
            Notify::Never => NOTIFY_NEVER,
        }
    }
}

pub trait Host {
    fn badge(&self, count: usize);
    fn active(&self) -> bool;
    fn key_space(&self, cx: &App) -> Option<u64>;
    fn notify(&self, id: u64, title: &str, body: &str);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Told {
    Done,
    NeedsYou,
    Ended(Word),
}

const KEPT: usize = 64;

struct NeedsYou {
    host: Rc<dyn Host>,
    count: usize,
    cards: usize,
    tabs: HashSet<u64>,
    last: Vec<(SharedString, Dot)>,
    posted: Vec<(u64, SharedString)>,
    next: u64,
    came: Vec<(SharedString, Told, bool)>,
}

impl Global for NeedsYou {}

pub fn open(host: Rc<dyn Host>, cx: &mut App) {
    cx.set_global(NeedsYou {
        host,
        count: 0,
        cards: 0,
        tabs: HashSet::new(),
        last: Vec::new(),
        posted: Vec::new(),
        next: 1,
        came: Vec::new(),
    });
}

pub fn follow(cards: &[Card], when: Notify, cx: &mut App) {
    if !cx.has_global::<NeedsYou>() {
        return;
    }
    let host = cx.global::<NeedsYou>().host.clone();
    let key_space = (when == Notify::Away && host.active())
        .then(|| host.key_space(cx))
        .flatten();
    let state = cx.global_mut::<NeedsYou>();
    state.cards = (cards.iter())
        .filter(|card| card.dot == Dot::Waiting)
        .count();
    state.show_count();
    let was = |agent: &SharedString| {
        (state.last.iter())
            .find(|(each, _)| each == agent)
            .map(|(_, dot)| *dot)
    };
    let came: Vec<(&Card, Told)> = (cards.iter())
        .filter_map(|card| match (card.dot, was(&card.agent)) {
            (Dot::Waiting, last) if last != Some(Dot::Waiting) => Some((card, Told::NeedsYou)),
            (Dot::Done, Some(last)) if last != Dot::Done => Some((card, Told::Done)),
            (Dot::Ended, Some(last))
                if last != Dot::Ended && matches!(card.word, Word::Interrupted | Word::AtLimit) =>
            {
                Some((card, Told::Ended(card.word)))
            }
            _ => None,
        })
        .collect();
    let mut notified = Vec::new();
    for &(card, told) in &came {
        if key_space.is_some_and(|space| space == card.home || space == card.space) {
            crate::log!("browser: needs you {} while active", card.agent);
            continue;
        }
        if when == Notify::Never {
            crate::log!("browser: needs you {} not notified, as chosen", card.agent);
            continue;
        }
        let id = state.next;
        state.next += 1;
        state.posted.push((id, card.agent.clone()));
        if state.posted.len() > KEPT {
            state.posted.remove(0);
        }
        crate::log!("browser: needs you notified {id} {}", card.agent);
        host.notify(id, &posted(card, told), "");
        notified.push(&card.agent);
    }
    state.came = (came.iter())
        .map(|(card, told)| (card.agent.clone(), *told, notified.contains(&&card.agent)))
        .collect();
    state.last = (cards.iter())
        .map(|card| (card.agent.clone(), card.dot))
        .collect();
}

pub fn tab_waits(tab: u64, waits: bool, cx: &mut App) {
    if !cx.has_global::<NeedsYou>() {
        return;
    }
    let state = cx.global_mut::<NeedsYou>();
    let changed = match waits {
        true => state.tabs.insert(tab),
        false => state.tabs.remove(&tab),
    };
    if changed {
        state.show_count();
    }
}

impl NeedsYou {
    fn show_count(&mut self) {
        let count = self.cards + self.tabs.len();
        if count != self.count {
            self.count = count;
            crate::log!("browser: needs you {}", self.count);
            self.host.badge(self.count);
        }
    }
}

pub fn came(agent: &str, cx: &App) -> Option<(Told, bool)> {
    let state = cx.try_global::<NeedsYou>()?;
    let found = state.came.iter().find(|(each, ..)| each == agent)?;
    Some((found.1, found.2))
}

pub fn notified(agent: &str, cx: &App) -> bool {
    came(agent, cx).is_some_and(|(_, notified)| notified)
}

pub fn clicked(id: u64, cx: &App) -> Option<SharedString> {
    let state = cx.try_global::<NeedsYou>()?;
    let agent = (state.posted.iter())
        .find(|(posted, _)| *posted == id)?
        .1
        .clone();
    crate::log!("browser: needs you clicked {id} {agent}");
    Some(agent)
}

pub fn said(card: &Card, told: Told) -> String {
    words(card, &card.title, told)
}

fn posted(card: &Card, told: Told) -> String {
    match card.unnamed {
        true => words(card, NEW_THREAD, told),
        false => said(card, told),
    }
}

fn words(card: &Card, title: &str, told: Told) -> String {
    let task = match card.replies {
        true => clip(&crate::agents::tier::plain(title), TITLE_CHARS),
        false => card.name.to_string(),
    };
    let word = match told {
        Told::Done => REPLIED,
        Told::NeedsYou => Word::NeedsYou.after_name(),
        Told::Ended(word) => word.after_name(),
    };
    format!("{task} · {word}")
}

#[cfg(target_os = "linux")]
pub mod desktop;

#[cfg(test)]
mod tests;
