use gpui::SharedString;

use crate::agents::tier::{Tier, Why};

#[derive(Clone, Debug, PartialEq)]
pub struct IloLine {
    pub key: usize,
    pub kind: IloKind,
    pub settled: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HelpersLimit {
    Count,
    Depth,
    Kind,
}

#[derive(Clone, Debug, PartialEq)]
pub enum IloKind {
    Stopped {
        tab: u64,
        at: SharedString,
        doing: SharedString,
        why: Why,
        tier: Tier,
        count: u32,
    },
    Yours {
        tab: u64,
        site: Option<SharedString>,
    },
    TabBack {
        tab: u64,
    },
    SignedIn {
        tab: u64,
        site: SharedString,
        with: SignedInWith,
    },
    TierChanged {
        from: Tier,
        to: Tier,
    },
    Switched {
        model: SharedString,
    },
    YouStopped {
        pages: usize,
        client: Option<SharedString>,
    },
    Helpers {
        tab: u64,
        limit: HelpersLimit,
    },
    NotOurTools,
    StartedWithout {
        folder: SharedString,
        why: NotGiven,
    },
    EndedLeft,
    KeptTab {
        title: SharedString,
    },
    Revoked {
        folder: SharedString,
    },
    Added {
        what: LeftOut,
    },
    Removed {
        what: LeftOut,
    },
    NotCopiedHere {
        what: LeftOut,
    },
    FolderGone {
        folder: SharedString,
    },
    NotCopied {
        left: LeftOut,
    },
    Resumed {
        tier: Tier,
    },
    KeptHere,
    Gone,
    NotKept,
    NoProfile,
    NoSpace,
    Kept {
        words: SharedString,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotGiven {
    Gone,
    Never,
}

#[derive(Clone, Debug, PartialEq)]
pub enum LeftOut {
    Folder(SharedString),
    File(SharedString),
    Files(usize),
}

pub fn in_field(kind: &IloKind) -> bool {
    matches!(
        kind,
        IloKind::Gone | IloKind::NotKept | IloKind::NoProfile | IloKind::NoSpace
    )
}

#[derive(Clone, Debug, PartialEq)]
pub enum SignedInWith {
    Saved(SharedString),
    Extension(SharedString),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum IloButton {
    Raise(Tier),
    PagesBack,
    ShowPage,
    NotNow,
    StartAgain,
}

impl IloButton {
    pub fn widens(self) -> bool {
        matches!(self, IloButton::Raise(_) | IloButton::PagesBack)
    }
}

pub fn buttons(line: &IloLine) -> Vec<IloButton> {
    if line.settled {
        return Vec::new();
    }
    match &line.kind {
        IloKind::Stopped {
            why: Why::Fenced | Why::Never,
            ..
        } => vec![IloButton::ShowPage],
        IloKind::Stopped { tier, why, .. } => std::iter::once(IloButton::ShowPage)
            .chain(tier.lifting(*why).map(IloButton::Raise))
            .collect(),
        IloKind::Helpers { tab: 0, .. } => Vec::new(),
        IloKind::Helpers {
            limit: HelpersLimit::Depth | HelpersLimit::Kind,
            ..
        } => Vec::new(),
        IloKind::Helpers { .. } => vec![IloButton::ShowPage],
        IloKind::Yours { .. } | IloKind::TabBack { .. } => vec![IloButton::NotNow],
        IloKind::SignedIn { .. } | IloKind::TierChanged { .. } | IloKind::Switched { .. } => {
            Vec::new()
        }
        IloKind::YouStopped { .. } => vec![IloButton::PagesBack],
        IloKind::NotOurTools
        | IloKind::StartedWithout { .. }
        | IloKind::EndedLeft
        | IloKind::Revoked { .. }
        | IloKind::Added { .. }
        | IloKind::Removed { .. }
        | IloKind::NotCopiedHere { .. }
        | IloKind::FolderGone { .. }
        | IloKind::NotCopied { .. } => Vec::new(),
        IloKind::Resumed { .. } | IloKind::KeptHere | IloKind::Kept { .. } => Vec::new(),
        IloKind::KeptTab { .. } => Vec::new(),
        IloKind::Gone | IloKind::NotKept | IloKind::NoProfile | IloKind::NoSpace => {
            vec![IloButton::StartAgain]
        }
    }
}

pub fn drawn(line: &IloLine, shown: Option<u64>) -> Vec<IloButton> {
    let away = matches!(&line.kind, IloKind::Yours { tab, site: Some(_) }
        if shown.is_some_and(|shown| shown != *tab));
    let buttons = buttons(line);
    let show = (away && !buttons.is_empty()).then_some(IloButton::ShowPage);
    show.into_iter().chain(buttons).collect()
}

pub fn tab(kind: &IloKind) -> Option<u64> {
    match kind {
        IloKind::Stopped { tab, .. }
        | IloKind::Helpers { tab, .. }
        | IloKind::Yours { tab, .. }
        | IloKind::TabBack { tab }
        | IloKind::SignedIn { tab, .. } => Some(*tab),
        IloKind::TierChanged { .. } | IloKind::Switched { .. } | IloKind::YouStopped { .. } => None,
        IloKind::NotOurTools
        | IloKind::StartedWithout { .. }
        | IloKind::EndedLeft
        | IloKind::Revoked { .. }
        | IloKind::Added { .. }
        | IloKind::Removed { .. }
        | IloKind::NotCopiedHere { .. }
        | IloKind::FolderGone { .. }
        | IloKind::NotCopied { .. } => None,
        IloKind::Resumed { .. } | IloKind::KeptHere | IloKind::Kept { .. } => None,
        IloKind::KeptTab { .. } => None,
        IloKind::Gone | IloKind::NotKept | IloKind::NoProfile | IloKind::NoSpace => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stopped(why: Why, tier: Tier) -> IloLine {
        IloLine {
            key: 0,
            kind: IloKind::Stopped {
                tab: 1,
                at: "Place order".into(),
                doing: "clicking “Place order”".into(),
                why,
                tier,
                count: 1,
            },
            settled: false,
        }
    }

    #[test]
    fn a_lines_buttons_come_from_its_kind() {
        use IloButton::*;
        let cases = [
            (
                stopped(Why::Act, Tier::Look),
                vec![ShowPage, Raise(Tier::Work)],
            ),
            (
                stopped(Why::Order, Tier::Work),
                vec![ShowPage, Raise(Tier::Full)],
            ),
            (stopped(Why::Order, Tier::Full), vec![ShowPage]),
            (
                stopped(Why::Message, Tier::Look),
                vec![ShowPage, Raise(Tier::Full)],
            ),
            (stopped(Why::Fenced, Tier::Work), vec![ShowPage]),
            (
                IloLine {
                    settled: true,
                    ..stopped(Why::Order, Tier::Work)
                },
                vec![],
            ),
        ];
        for (line, want) in cases {
            assert_eq!(buttons(&line), want, "{line:?}");
        }
        let line = |kind| IloLine {
            key: 0,
            kind,
            settled: false,
        };
        assert_eq!(
            buttons(&line(IloKind::Yours { tab: 1, site: None })),
            vec![NotNow]
        );
        assert_eq!(buttons(&line(IloKind::TabBack { tab: 1 })), vec![NotNow]);
        let changed = IloKind::TierChanged {
            from: Tier::Work,
            to: Tier::Full,
        };
        assert_eq!(buttons(&line(changed)), vec![]);
    }

    #[test]
    fn a_step_shows_its_page_and_offers_nothing_back() {
        use IloButton::*;
        let line = |site: Option<&str>| IloLine {
            key: 0,
            kind: IloKind::Yours {
                tab: 2,
                site: site.map(SharedString::from),
            },
            settled: false,
        };
        let two = line(Some("boxoffice.example"));
        assert_eq!(drawn(&two, None), vec![NotNow]);
        assert_eq!(drawn(&two, Some(1)), vec![ShowPage, NotNow]);
        assert_eq!(drawn(&two, Some(2)), vec![NotNow]);
        assert_eq!(drawn(&line(None), None), vec![NotNow]);
        let settled = IloLine {
            settled: true,
            ..two
        };
        assert_eq!(drawn(&settled, None), vec![]);
    }
}
