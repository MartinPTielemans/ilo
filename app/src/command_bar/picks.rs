use gpui::{App, Context, Window, canvas, prelude::*};

use super::{CHIP, CommandBar, DIM, Surface};
use crate::palette::Palette;
use crate::tab_picks::{self, Offer, Offered};

impl CommandBar {
    pub(super) fn tabs_row(&self, cx: &mut Context<Self>) -> Option<crate::plus::Row> {
        if !self.host.lists_tabs_to_hand(cx) {
            return None;
        }
        let picked = self.ask.as_ref().map(|ask| ask.picks.tabs());
        let (host, picked, flips) = (self.host.clone(), picked?, cx.weak_entity());
        let sets = flips.clone();
        Some(tab_picks::row(
            move |cx| (host.tabs_to_hand(cx), picked),
            move |space, offered, cx| {
                let picked = flips.update(cx, |bar, cx| bar.flip_pick(space, offered, cx));
                picked.unwrap_or(false)
            },
            move |space, listed, pick, cx| {
                (sets.update(cx, |bar, cx| bar.pick_all(space, &listed, pick, cx))).ok();
            },
        ))
    }

    fn pick_all(&mut self, space: u64, listed: &[Offered], pick: bool, cx: &mut Context<Self>) {
        let Some(ask) = &mut self.ask else { return };
        ask.picks.set_all(space, listed, pick);
        self.picks_changed(cx);
    }

    fn flip_pick(&mut self, space: u64, offered: Offered, cx: &mut Context<Self>) -> bool {
        let Some(ask) = &mut self.ask else {
            return false;
        };
        let picked = ask.picks.flip(space, offered);
        self.picks_changed(cx);
        picked
    }

    fn picks_changed(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        let Some(ask) = &mut self.ask else { return };
        if ask.picks.is_empty() {
            ask.picks_watch = None;
            self.picks_height.set(0.);
            return self.fit_picks(cx);
        }
        if ask.picks_watch.is_none() {
            let bar = cx.weak_entity();
            let kept = move |listed: Offer, cx: &mut App| {
                bar.update(cx, |bar, cx| {
                    if (bar.ask.as_mut()).is_some_and(|ask| ask.picks.keep(&listed)) {
                        bar.picks_changed(cx);
                    }
                })
                .ok();
            };
            ask.picks_watch = self.host.tabs_listed(Box::new(kept), cx);
        }
    }

    fn fit_picks(&self, cx: &App) {
        if self.surface == Surface::Window && self.ask.is_some() {
            self.host.set_height(self.drawn_height(cx));
        }
    }

    pub(super) fn unpick(&mut self, tab: u64, cx: &mut Context<Self>) {
        if (self.ask.as_mut()).is_some_and(|ask| ask.picks.unpick(tab)) {
            self.picks_changed(cx);
        }
    }

    pub(super) fn unpick_last(&mut self, cx: &mut Context<Self>) -> bool {
        let field = self.input.read(cx);
        if field.composing() || !field.text().is_empty() {
            return false;
        }
        if !(self.ask.as_mut()).is_some_and(|ask| ask.picks.unpick_last()) {
            return false;
        }
        self.picks_changed(cx);
        true
    }

    pub(super) fn picked(&self) -> bool {
        (self.ask.as_ref()).is_some_and(|ask| !ask.picks.is_empty())
    }

    pub(super) fn picked_chips(
        &self,
        palette: &Palette,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Div> {
        let ask = self.ask.as_ref().filter(|ask| !ask.picks.is_empty())?;
        let look = tab_picks::Look {
            fill: palette.plate(CHIP),
            ink: palette.ink.into(),
            dim: palette.on_overlay(DIM),
            a11y: self.a11y,
        };
        let bar = cx.weak_entity();
        let unpick = move |tab, _: &mut Window, cx: &mut App| {
            bar.update(cx, |bar, cx| bar.unpick(tab, cx)).ok();
        };
        let (height, bar) = (self.picks_height.clone(), cx.weak_entity());
        let measured = canvas(
            move |bounds, _, cx| {
                let tall = f32::from(bounds.size.height);
                if height.replace(tall) != tall {
                    let bar = bar.clone();
                    cx.defer(move |cx| {
                        bar.update(cx, |bar, cx| {
                            bar.fit_picks(cx);
                            cx.notify();
                        })
                        .ok();
                    });
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();
        Some(
            tab_picks::chips(&ask.picks, &look, unpick)
                .relative()
                .child(measured),
        )
    }
}
