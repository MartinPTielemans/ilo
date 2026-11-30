use gpui::Context;

use super::{Look, TalkView};
use crate::agents::task::handed;
use crate::tab_picks::{self, Offered};

impl TalkView {
    pub(super) fn tabs_row(&self, cx: &mut Context<Self>) -> Option<crate::plus::Row> {
        let shell = self.shell.upgrade()?;
        if !shell.read(cx).lists_tabs_to_offer() {
            return None;
        }
        let (agent, picked, flips) = (self.agent.clone(), self.picks.tabs(), cx.weak_entity());
        let sets = flips.clone();
        Some(tab_picks::row(
            move |cx| (shell.read(cx).tabs_to_offer(Some(&agent), cx), picked),
            move |space, offered, cx| {
                let picked = flips.update(cx, |view, cx| view.flip_pick(space, offered, cx));
                picked.unwrap_or(false)
            },
            move |space, listed, pick, cx| {
                (sets.update(cx, |view, cx| view.pick_all(space, &listed, pick, cx))).ok();
            },
        ))
    }

    fn pick_all(&mut self, space: u64, listed: &[Offered], pick: bool, cx: &mut Context<Self>) {
        self.picks.set_all(space, listed, pick);
        self.picks_changed(cx);
    }

    fn flip_pick(&mut self, space: u64, offered: Offered, cx: &mut Context<Self>) -> bool {
        let picked = self.picks.flip(space, offered);
        self.picks_changed(cx);
        picked
    }

    fn picks_changed(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        if self.picks.is_empty() {
            self.picks_watch = None;
            return;
        }
        let Some(shell) = self.shell.upgrade().filter(|_| self.picks_watch.is_none()) else {
            return;
        };
        self.picks_watch = Some(cx.observe(&shell, |view, shell, cx| {
            let listed = shell.read(cx).tabs_listed();
            if view.picks.keep(&listed) {
                view.picks_changed(cx);
            }
        }));
    }

    pub(super) fn unpick_last(&mut self, cx: &mut Context<Self>) -> bool {
        let field = self.reply.read(cx);
        if field.composing() || !field.text().is_empty() || !self.picks.unpick_last() {
            return false;
        }
        self.picks_changed(cx);
        true
    }

    pub(super) fn picked(&self) -> bool {
        !self.picks.is_empty()
    }

    pub(super) fn take_picks(&mut self, cx: &mut Context<Self>) -> handed::Picked {
        if let Some(shell) = self.shell.upgrade() {
            let listed = shell.read(cx).tabs_listed();
            self.picks.keep(&listed);
        }
        self.picks_watch = None;
        self.picks.take()
    }

    fn chips_look(&self, look: &Look) -> tab_picks::Look {
        let inks = self.inks(look);
        tab_picks::Look {
            fill: inks.plate,
            ink: inks.text,
            dim: inks.dim,
            a11y: look.a11y,
        }
    }

    pub(super) fn picked_chips(&self, look: &Look, cx: &mut Context<Self>) -> Option<gpui::Div> {
        if self.picks.is_empty() {
            return None;
        }
        let view = cx.weak_entity();
        let unpick = move |tab, _: &mut gpui::Window, cx: &mut gpui::App| {
            view.update(cx, |view, cx| {
                if view.picks.unpick(tab) {
                    view.picks_changed(cx);
                }
            })
            .ok();
        };
        Some(tab_picks::chips(
            &self.picks,
            &self.chips_look(look),
            unpick,
        ))
    }

    pub(super) fn sent_chips(&self, said: usize, look: &Look) -> Option<gpui::Div> {
        let chips = self.shown.as_ref()?.chips.iter();
        let (_, chips) = chips.clone().find(|(which, _)| *which == said)?;
        Some(tab_picks::sent(said, chips, &self.chips_look(look)))
    }
}
