use std::collections::{HashMap, HashSet};

use gpui::{App, Global, SharedString};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum List {
    Review,
    Created,
}

impl List {
    pub fn heading(self) -> &'static str {
        match self {
            List::Review => "Review requests",
            List::Created => "Created by me",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row {
    pub list: List,
    pub repo: SharedString,
    pub number: u64,
    pub title: SharedString,
    pub draft: bool,
}

impl Row {
    pub fn url(&self) -> String {
        format!("https://github.com/{}/pull/{}", self.repo, self.number)
    }

    pub fn detail(&self) -> String {
        format!("{} #{}", self.repo, self.number)
    }

    fn key(&self) -> (SharedString, u64) {
        (self.repo.clone(), self.number)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    Rows { rows: Vec<Row>, answered: f64 },
    SignedOut,
    Failed,
}

pub const REACHED: bool = true;

pub const SHOWN: usize = 3;

#[derive(Clone, Debug, PartialEq)]
pub enum Recent {
    Loading,
    Rows {
        rows: Vec<(Row, bool)>,
        stale: Option<SharedString>,
    },
    SignedOut,
    Unreachable,
}

pub fn source(url: &str) -> Option<&'static str> {
    let rest = url.strip_prefix("https://github.com")?;
    (rest.is_empty() || rest.starts_with(['/', '?', '#'])).then_some("github.com")
}

#[derive(Clone, Debug, Default, PartialEq)]
struct Kept {
    rows: Vec<Row>,
    answered: f64,
    signed_out: bool,
    failed: bool,
    new: HashSet<(SharedString, u64)>,
}

#[derive(Default)]
pub struct Recents {
    kept: HashMap<u64, Kept>,
    pub on: bool,
    pub sites_off: HashSet<SharedString>,
}

impl Global for Recents {}

pub fn shows(site: &str, cx: &App) -> bool {
    cx.try_global::<Recents>()
        .is_some_and(|recents| recents.on && !recents.sites_off.contains(site))
}

pub fn on(cx: &App) -> bool {
    cx.try_global::<Recents>().is_some_and(|recents| recents.on)
}

pub fn set_switches(on: bool, sites_off: HashSet<SharedString>, cx: &mut App) {
    let recents = cx.default_global::<Recents>();
    recents.on = on;
    recents.sites_off = sites_off;
}

pub fn set_on(on: bool, cx: &mut App) {
    let recents = cx.default_global::<Recents>();
    recents.on = on;
    if !on {
        recents.kept.clear();
    }
}

pub fn set_site_on(site: &str, on: bool, cx: &mut App) {
    let recents = cx.default_global::<Recents>();
    match on {
        true => recents.sites_off.remove(site),
        false => {
            recents.kept.clear();
            recents.sites_off.insert(site.to_string().into())
        }
    };
}

pub fn keep(profile: u64, answer: Answer, cx: &mut App) {
    let recents = cx.default_global::<Recents>();
    if !recents.on {
        return;
    }
    match answer {
        Answer::Rows { mut rows, answered } => {
            rows.sort_by_key(|row| row.list);
            let before = recents.kept.remove(&profile);
            let new = match &before {
                None => HashSet::new(),
                Some(before) => {
                    let had: HashSet<_> = before.rows.iter().map(Row::key).collect();
                    let now: HashSet<_> = rows.iter().map(Row::key).collect();
                    (before.new.iter().filter(|key| now.contains(*key)).cloned())
                        .chain(now.iter().filter(|key| !had.contains(*key)).cloned())
                        .collect()
                }
            };
            let kept = Kept {
                rows,
                answered,
                signed_out: false,
                failed: false,
                new,
            };
            recents.kept.insert(profile, kept);
        }
        Answer::SignedOut => {
            recents.kept.insert(
                profile,
                Kept {
                    signed_out: true,
                    ..Kept::default()
                },
            );
        }
        Answer::Failed => recents.kept.entry(profile).or_default().failed = true,
    }
}

pub fn opened(profile: u64, row: &Row, cx: &mut App) {
    if let Some(kept) = cx.default_global::<Recents>().kept.get_mut(&profile) {
        kept.new.remove(&row.key());
    }
}

pub fn shown(profile: u64, age: impl Fn(f64) -> String, cx: &App) -> Recent {
    let Some(kept) = cx
        .try_global::<Recents>()
        .and_then(|r| r.kept.get(&profile))
    else {
        return Recent::Loading;
    };
    if kept.signed_out {
        return Recent::SignedOut;
    }
    if kept.rows.is_empty() && kept.failed {
        return Recent::Unreachable;
    }
    let rows = (kept.rows.iter().take(SHOWN))
        .map(|row| (row.clone(), kept.new.contains(&row.key())))
        .collect();
    let stale = kept
        .failed
        .then(|| format!("Couldn't refresh · Updated {}", age(kept.answered)).into());
    Recent::Rows { rows, stale }
}

#[cfg(test)]
mod tests;
