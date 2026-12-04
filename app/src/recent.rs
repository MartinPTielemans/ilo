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

#[cfg(test)]
mod properties {
    use std::collections::{HashMap, HashSet};

    use gpui::TestAppContext;
    use proptest::prelude::*;

    use super::*;

    #[derive(Clone, Debug)]
    enum Op {
        Rows(u64, Vec<(bool, u64)>),
        SignedOut(u64),
        Failed(u64),
        Opened(u64, u64),
        On(bool),
        SiteOff,
    }

    fn op() -> impl Strategy<Value = Op> {
        let profile = 0u64..3;
        prop_oneof![
            5 => (profile.clone(), prop::collection::vec((any::<bool>(), 0u64..8), 0..8))
                .prop_map(|(profile, rows)| Op::Rows(profile, rows)),
            1 => profile.clone().prop_map(Op::SignedOut),
            2 => profile.clone().prop_map(Op::Failed),
            2 => (profile, 0u64..8).prop_map(|(profile, number)| Op::Opened(profile, number)),
            1 => any::<bool>().prop_map(Op::On),
            1 => Just(Op::SiteOff),
        ]
    }

    fn row(review: bool, number: u64) -> Row {
        Row {
            list: if review { List::Review } else { List::Created },
            repo: "acme/web".into(),
            number,
            title: format!("Change {number}").into(),
            draft: false,
        }
    }

    #[derive(Default)]
    struct Model {
        on: bool,
        rows: HashMap<u64, Vec<Row>>,
        opened: HashMap<u64, HashSet<u64>>,
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(256))]

        #[test]
        fn shown_rows_are_few_in_order_and_new_only_once(ops in prop::collection::vec(op(), 1..30)) {
            let cx = TestAppContext::single();
            let mut model = Model { on: true, ..Model::default() };
            cx.update(|cx| set_switches(true, HashSet::new(), cx));
            for op in ops {
                match op.clone() {
                    Op::Rows(profile, rows) => {
                        let rows: Vec<Row> = rows.into_iter().map(|(review, number)| row(review, number)).collect();
                        cx.update(|cx| keep(profile, Answer::Rows { rows: rows.clone(), answered: 1. }, cx));
                        if model.on {
                            let mut sorted = rows.clone();
                            sorted.sort_by_key(|row| row.list);
                            model.rows.insert(profile, sorted);
                        }
                    }
                    Op::SignedOut(profile) => {
                        cx.update(|cx| keep(profile, Answer::SignedOut, cx));
                        if model.on {
                            model.rows.remove(&profile);
                        }
                    }
                    Op::Failed(profile) => cx.update(|cx| keep(profile, Answer::Failed, cx)),
                    Op::Opened(profile, number) => {
                        cx.update(|cx| opened(profile, &row(true, number), cx));
                        model.opened.entry(profile).or_default().insert(number);
                    }
                    Op::On(on) => {
                        cx.update(|cx| set_on(on, cx));
                        model.on = on;
                        if !on {
                            model.rows.clear();
                        }
                    }
                    Op::SiteOff => {
                        cx.update(|cx| set_site_on("github.com", false, cx));
                        model.rows.clear();
                    }
                }
                for profile in 0..3 {
                    let recent = cx.update(|cx| shown(profile, |_| String::new(), cx));
                    if !model.on {
                        prop_assert_eq!(&recent, &Recent::Loading, "{:?}", op);
                    }
                    let Recent::Rows { rows, .. } = recent else {
                        continue;
                    };
                    let kept = model.rows.get(&profile).cloned().unwrap_or_default();
                    prop_assert!(rows.len() <= SHOWN);
                    let numbers: Vec<Row> = rows.iter().map(|(row, _)| row.clone()).collect();
                    prop_assert_eq!(&numbers[..], &kept[..kept.len().min(SHOWN)]);
                    prop_assert!(rows.windows(2).all(|pair| pair[0].0.list <= pair[1].0.list));
                    for (row, new) in &rows {
                        let opened = model.opened.get(&profile).is_some_and(|opened| opened.contains(&row.number));
                        prop_assert!(!(*new && opened), "row {} shows new after it was opened", row.number);
                    }
                }
                model.opened.clear();
            }
        }
    }
}
