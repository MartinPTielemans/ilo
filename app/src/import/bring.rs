use std::sync::Arc;

use gpui::{Context, RenderImage, SharedString};

use super::read::{self, Kind, Tally};
use super::{ImportView, Step};

pub(crate) struct Bring {
    pub(crate) browsers: Vec<(String, Option<Arc<RenderImage>>)>,
    pub(crate) picked: Option<usize>,
    pub(crate) state: Bringing,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Bringing {
    Reading,
    Kinds(Vec<Chip>),
    NoAccess,
    Unread,
    Running {
        chips: Vec<Chip>,
        stoppable: bool,
        done: bool,
        stalled: Option<SharedString>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Chip {
    pub(crate) kind: Kind,
    pub(crate) count: usize,
    pub(crate) on: bool,
    pub(crate) written: bool,
}

fn count(tally: &Tally, kind: Kind) -> usize {
    match kind {
        Kind::Spaces => tally.spaces,
        Kind::Favorites => tally.favorites,
        Kind::Bookmarks => tally.bookmarks,
        Kind::OpenTabs => tally.open_tabs,
        Kind::ReadingList => tally.reading_list,
        Kind::History => tally.pages,
        Kind::Addresses => tally.addresses,
        Kind::Extensions => tally.extensions,
    }
}

impl ImportView {
    pub(crate) fn bring_ready(&self) -> bool {
        let Step::Pick {
            source,
            picked,
            read: Some(read),
            ..
        } = &self.step
        else {
            return false;
        };
        self.unread != Some(*source) && (picked.iter()).any(|&kind| count(&read.tally, kind) > 0)
    }

    pub(crate) fn card_drawn(&self) -> crate::settings_rows::Drawn {
        self.drawn_at.clone()
    }

    pub(crate) fn bring_stalled(&self) -> bool {
        matches!(&self.step, Step::Running { run, .. } if run.stalled.is_some())
    }

    pub(crate) fn bring_offers(&self) -> bool {
        matches!(
            self.step,
            Step::List | Step::Pick { .. } | Step::NoAccess { .. }
        )
    }

    pub(crate) fn bring_from(&mut self, source: usize, cx: &mut Context<Self>) {
        let picked = match &self.step {
            Step::Pick { source, .. } | Step::NoAccess { source, .. } => Some(*source),
            _ => None,
        };
        if source < self.sources.len() && (picked != Some(source) || self.unread.is_some()) {
            self.pick(source, cx);
        }
    }

    pub(crate) fn toggle_kind(&mut self, kind: Kind, cx: &mut Context<Self>) {
        let (Step::Pick { picked, .. } | Step::NoAccess { picked, .. }) = &mut self.step else {
            return;
        };
        let on = picked.contains(&kind);
        match on {
            true => picked.retain(|each| *each != kind),
            false => picked.push(kind),
        }
        log!("browser: import chip {} {}", kind.label(), !on);
        cx.notify();
    }

    pub(crate) fn stop_bringing(&mut self, cx: &mut Context<Self>) {
        self.cancel(cx);
        if let Step::Cancelled { source, picked, .. } = &self.step {
            let (source, picked) = (*source, picked.clone());
            self.bringing = None;
            self.kept = Some((source, picked));
            self.pick(source, cx);
        }
    }

    pub(crate) fn card_state(&mut self, pixels: u32) -> Bring {
        if pixels != 0 && self.card_icons.0 != pixels {
            let icons = (self.sources.iter())
                .map(|source| self.host.app_icon(source, pixels))
                .collect();
            self.card_icons = (pixels, icons);
        }
        let browsers = (self.sources.iter().enumerate())
            .map(|(at, source)| (source.name(), self.card_icons.1.get(at).cloned().flatten()))
            .collect();
        let (picked, state) = match &self.step {
            Step::Pick { source, .. } if self.unread == Some(*source) => {
                (Some(*source), Bringing::Unread)
            }
            Step::Pick {
                source,
                picked,
                read: Some(read),
                ..
            } => {
                let chips = (read::kinds(&self.sources[*source]).iter())
                    .map(|&kind| Chip {
                        kind,
                        count: count(&read.tally, kind),
                        on: picked.contains(&kind),
                        written: false,
                    })
                    .filter(|chip| chip.count > 0)
                    .collect();
                (Some(*source), Bringing::Kinds(chips))
            }
            Step::Pick { source, .. } => (Some(*source), Bringing::Reading),
            Step::NoAccess { source, .. } => (Some(*source), Bringing::NoAccess),
            Step::Running { source, run, .. } => {
                let written = |kind: Kind| {
                    run.placed
                        && match kind {
                            Kind::History => run.history_left == 0,
                            Kind::Addresses => run.addresses_left == 0,
                            _ => true,
                        }
                };
                let chips = self.chips_brought(|kind| written(kind));
                let stoppable = !run.placed;
                (
                    *source,
                    Bringing::Running {
                        chips,
                        stoppable,
                        done: false,
                        stalled: run.stalled.clone(),
                    },
                )
            }
            Step::Done(_) if self.bringing.is_some() => {
                let source = self.bringing.as_ref().map(|(source, _)| *source);
                let chips = self.chips_brought(|_| true);
                (
                    source,
                    Bringing::Running {
                        chips,
                        stoppable: false,
                        done: true,
                        stalled: None,
                    },
                )
            }
            _ => (None, Bringing::Reading),
        };
        Bring {
            browsers,
            picked,
            state,
        }
    }

    fn chips_brought(&self, written: impl Fn(Kind) -> bool) -> Vec<Chip> {
        let Some((_, chips)) = &self.bringing else {
            return Vec::new();
        };
        (chips.iter())
            .map(|chip| Chip {
                written: chip.on && written(chip.kind),
                ..*chip
            })
            .collect()
    }

    pub(super) fn keep_bringing(&mut self) {
        let Step::Pick {
            source,
            picked,
            read: Some(read),
            ..
        } = &self.step
        else {
            return;
        };
        if !self.guided {
            return;
        }
        let chips = (read::kinds(&self.sources[*source]).iter())
            .map(|&kind| Chip {
                kind,
                count: count(&read.tally, kind),
                on: picked.contains(&kind),
                written: false,
            })
            .filter(|chip| chip.count > 0)
            .collect();
        self.bringing = Some((*source, chips));
    }
}
