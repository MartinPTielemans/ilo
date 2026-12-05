use gpui::{Context, Entity, Focusable, SharedString, Window, prelude::*};

use super::Shell;
use crate::text_input::TextInput;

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

pub(super) struct Pairing {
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
                self.pairs.insert(tab, Pairing { pin });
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
}

#[cfg(test)]
mod tests;
