use gpui::{Context, prelude::*};

use super::Shell;
use crate::capture::portrait::Background;
use crate::tokens::theme_picker::SWATCHES as COLOURS;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PortraitBackground(pub Background);

impl gpui::Global for PortraitBackground {}

impl Shell {
    fn portrait_backgrounds(&self) -> impl Iterator<Item = Background> + use<> {
        let desktop = self.browser.desktop_picture_offered();
        (desktop.then_some(Background::Desktop).into_iter())
            .chain([Background::White])
            .chain(COLOURS.iter().map(|&colour| Background::Colour(colour)))
    }

    fn portrait_background(&self, cx: &gpui::App) -> Background {
        let kept = cx.try_global::<PortraitBackground>().map(|kept| kept.0);
        let first = self.portrait_backgrounds().next();
        kept.filter(|kept| self.portrait_backgrounds().any(|each| each == *kept))
            .or(first)
            .unwrap_or(Background::White)
    }

    pub(super) fn capture_in_portrait_mode(&mut self, cx: &mut Context<Self>) {
        let tab = self.field_tab();
        if tab == 0 {
            return;
        }
        if self.little.is_some() {
            return self.capture_portrait(self.portrait_background(cx), cx);
        }
        if self.portrait_card.take().is_none() {
            self.portrait_card = Some((tab, self.portrait_background(cx)));
            if self.can_reveal() {
                self.set_revealed(true, cx);
            }
        }
        cx.notify();
    }

    pub(super) fn capture_portrait_now(&mut self, cx: &mut Context<Self>) {
        self.capture_portrait(self.portrait_background(cx), cx);
    }

    fn capture_portrait(&mut self, background: Background, cx: &mut Context<Self>) {
        self.portrait_card = None;
        let tab = self.field_tab();
        let Some((frame, radius)) = self.pane_frame(tab) else {
            return;
        };
        cx.set_global(PortraitBackground(background));
        self.browser
            .capture_portrait(tab, frame, radius, background, cx);
        cx.notify();
    }

    pub(super) fn close_portrait_card(&mut self, cx: &mut Context<Self>) -> bool {
        if self.portrait_card.take().is_none() {
            return false;
        }
        cx.notify();
        true
    }
}

#[cfg(test)]
mod tests;
