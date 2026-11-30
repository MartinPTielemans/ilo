use gpui::{Context, Entity, Focusable, FontWeight, SharedString, Window, div, prelude::*, px};

use super::{
    CancelName, FORM_PLATE, FORM_TEXT, KeepName, NAV_RADIUS, Shell, TITLE,
    permission::{BESIDE_CLOSE, BUTTONS_TOP, card_button, card_close, card_listener},
};
use crate::text_input::TextInput;
use crate::tokens::shell::permission::{BUTTON_HEIGHT, DETAIL};

#[derive(Clone, PartialEq, Debug)]
pub struct Pair {
    pub device: SharedString,
    pub kind: PairKind,
}

#[derive(Clone, PartialEq, Debug)]
pub enum PairKind {
    Pin,
    Confirm,
    Passkey(SharedString),
}

impl Pair {
    fn title(&self) -> &'static str {
        match self.kind {
            PairKind::Pin => "Device Credentials",
            PairKind::Confirm => "Pair Confirmation",
            PairKind::Passkey(_) => "Confirm passkey",
        }
    }

    fn asks(&self) -> String {
        let device = &self.device;
        match &self.kind {
            PairKind::Pin => format!("Enter Bluetooth Passkey for device {device}"),
            PairKind::Confirm => {
                format!("Bluetooth device {device} would like permission to pair.")
            }
            PairKind::Passkey(passkey) => format!(
                "Please confirm that {passkey} is the passkey displayed on Bluetooth device \
                 {device}."
            ),
        }
    }
}

fn pin_takes(pin: &str) -> bool {
    pin.chars().any(|c| c.is_ascii_digit())
}

pub(super) struct Pairing {
    pair: Pair,
    pin: Entity<TextInput>,
}

impl Shell {
    pub fn set_pair(&mut self, tab: u64, pair: Option<Pair>, cx: &mut Context<Self>) {
        match pair {
            Some(pair) => {
                let colors = Self::form_colors(cx);
                let pin = cx.new(|cx| {
                    TextInput::new("PIN", cx)
                        .follows(colors)
                        .spoken("Bluetooth PIN")
                });
                let asks_pin = pair.kind == PairKind::Pin;
                self.pairs.insert(tab, Pairing { pair, pin });
                if tab == self.selected {
                    if self.can_reveal() {
                        self.set_revealed(true, cx);
                    }
                    if asks_pin {
                        self.take_keyboard(cx);
                        self.pair_wants_keyboard = true;
                    }
                }
            }
            None if self.pairs.remove(&tab).is_none() => return,
            None => {}
        }
        cx.notify();
    }

    pub(super) fn pairing(&self) -> Option<&Pairing> {
        self.pairs
            .get(&self.selected)
            .filter(|_| self.question().is_none() && self.chooser().is_none())
    }

    pub(super) fn focus_pair(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !std::mem::take(&mut self.pair_wants_keyboard) {
            return;
        }
        if let Some(pairing) = self.pairing() {
            window.focus(&pairing.pin.focus_handle(cx), cx);
            log!("browser: pair pin field focused");
        }
    }

    fn answer_pair(&mut self, tab: u64, cx: &mut Context<Self>) {
        let Some(pairing) = self.pairs.get(&tab) else {
            return;
        };
        let pin = match pairing.pair.kind {
            PairKind::Pin => {
                let pin = pairing.pin.read(cx).committed();
                if !pin_takes(&pin) {
                    return;
                }
                Some(SharedString::from(pin))
            }
            _ => None,
        };
        self.pairs.remove(&tab);
        log!("browser: command pair via card");
        self.browser.pair(tab, pin, cx);
        cx.notify();
    }

    fn cancel_pair(&mut self, tab: u64, cx: &mut Context<Self>) {
        if self.pairs.remove(&tab).is_some() {
            log!("browser: command pair-close via card");
            self.browser.cancel_pair(tab, cx);
            cx.notify();
        }
    }

    pub(super) fn pair_card(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let Some(pairing) = self.pairing() else {
            self.pair_drawn.set(None);
            return None;
        };
        let tab = self.selected;
        let pair = &pairing.pair;
        let field = (pair.kind == PairKind::Pin).then(|| {
            div()
                .mt(px(BUTTONS_TOP))
                .h(px(BUTTON_HEIGHT))
                .px(px(BUTTON_HEIGHT / 3.))
                .flex()
                .items_center()
                .rounded(px(NAV_RADIUS))
                .bg(self.palette.plate(FORM_PLATE))
                .text_color(self.palette.text(FORM_TEXT))
                .key_context("Naming")
                .on_action(cx.listener(move |shell, _: &KeepName, _, cx| {
                    let pin = shell.pairs.get(&tab).map(|pairing| pairing.pin.clone());
                    if crate::dismissal::submits(&pin, cx) {
                        shell.answer_pair(tab, cx)
                    }
                }))
                .on_action(cx.listener(move |shell, _: &CancelName, _, cx| {
                    let pin = shell.pairs.get(&tab).map(|pairing| pairing.pin.clone());
                    if crate::dismissal::Close::escape_from(&pin, cx).is_some() {
                        shell.cancel_pair(tab, cx)
                    }
                }))
                .child(pairing.pin.clone())
        });
        let takes = match pair.kind {
            PairKind::Pin => pin_takes(pairing.pin.read(cx).text()),
            _ => true,
        };
        let button = card_button(&self.palette, "pair", "Pair")
            .when(!takes, |button| button.opacity(0.5))
            .on_click(cx.listener(move |shell, _, _, cx| shell.answer_pair(tab, cx)));
        let close = card_close(&self.palette, "pair-close")
            .on_click(cx.listener(move |shell, _, _, cx| shell.cancel_pair(tab, cx)));
        Some(
            self.plate("pair")
                .child(card_listener("pair", &self.pair_drawn, tab))
                .child(
                    div()
                        .pr(px(BESIDE_CLOSE))
                        .text_color(self.palette.text(TITLE))
                        .font_weight(FontWeight::MEDIUM)
                        .child(pair.title()),
                )
                .child(
                    div()
                        .text_color(self.palette.on_overlay(DETAIL))
                        .child(pair.asks()),
                )
                .children(field)
                .child(div().mt(px(BUTTONS_TOP)).flex().child(button))
                .child(close),
        )
    }
}

#[cfg(test)]
mod tests;
