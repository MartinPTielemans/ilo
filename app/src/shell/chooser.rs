use std::time::Instant;
use std::{cell::Cell, rc::Rc};

use gpui::{Bounds, Context, FontWeight, Pixels, SharedString, div, prelude::*, px, svg};

use super::{
    NAV, SECONDARY, Shell, TITLE,
    cast::{clickable, device_list, device_row, foot_row},
    permission::{
        BESIDE_CLOSE, BUTTONS_TOP, card_button, card_close, card_listener, part_listener,
    },
};
use crate::settling::{SETTLING, Settling};
use crate::tokens::shell::cast::{GLYPH, LIST_TOP};
use crate::tokens::shell::permission::DETAIL;

#[derive(Clone, PartialEq, Debug)]
pub struct Chooser {
    pub site: SharedString,
    pub kind: DeviceKind,
    pub devices: Vec<ChooserDevice>,
    pub scan: Scan,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DeviceKind {
    Serial,
    Hid,
    Usb,
    Bluetooth,
}

impl DeviceKind {
    fn asks(self) -> &'static str {
        match self {
            DeviceKind::Serial => "Connect to a serial port",
            DeviceKind::Hid => "Connect to a HID device",
            DeviceKind::Usb => "Connect to a USB device",
            DeviceKind::Bluetooth => "Pair with a Bluetooth device",
        }
    }

    pub fn glyph(self) -> &'static str {
        match self {
            DeviceKind::Bluetooth => "icons/bluetooth.svg",
            _ => "icons/usb.svg",
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct ChooserDevice {
    pub id: SharedString,
    pub name: SharedString,
    pub detail: SharedString,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scan {
    Live,
    Scanning,
    Stopped,
    Off,
    Denied,
}

pub(super) struct Asked {
    site: SharedString,
    kind: DeviceKind,
    scan: Scan,
    rows: Vec<Row>,
}

struct Row {
    device: ChooserDevice,
    here: bool,
    from: Instant,
    drawn: Rc<Cell<Option<Bounds<Pixels>>>>,
}

impl Asked {
    fn update(&mut self, chooser: Chooser, now: Instant) {
        self.site = chooser.site;
        self.kind = chooser.kind;
        self.scan = chooser.scan;
        for row in &mut self.rows {
            match chooser
                .devices
                .iter()
                .find(|device| device.id == row.device.id)
            {
                Some(device) => {
                    row.device = device.clone();
                    if !row.here {
                        row.from = now + SETTLING;
                    }
                    row.here = true;
                }
                None => row.here = false,
            }
        }
        for device in chooser.devices {
            if !self.rows.iter().any(|row| row.device.id == device.id) {
                self.rows.push(Row {
                    device,
                    here: true,
                    from: now + SETTLING,
                    drawn: Rc::default(),
                });
            }
        }
    }

    fn takes(&self, id: &str, now: Instant) -> bool {
        self.rows
            .iter()
            .any(|row| row.device.id == id && row.here && now >= row.from)
    }

    fn note(&self) -> Option<&'static str> {
        match self.scan {
            Scan::Off => Some("Bluetooth is off"),
            Scan::Denied => Some(concat!(
                env!("PRODUCT_NAME"),
                " needs permission to use Bluetooth"
            )),
            Scan::Scanning => None,
            Scan::Live | Scan::Stopped => {
                (!self.rows.iter().any(|row| row.here)).then_some("No compatible devices found")
            }
        }
    }
}

impl Shell {
    pub fn set_chooser(&mut self, tab: u64, chooser: Option<Chooser>, cx: &mut Context<Self>) {
        match chooser {
            Some(chooser) => {
                let now = cx.background_executor().now();
                let asked = self.choosers.entry(tab).or_insert_with(|| Asked {
                    site: chooser.site.clone(),
                    kind: chooser.kind,
                    scan: chooser.scan,
                    rows: Vec::new(),
                });
                asked.update(chooser, now);
                if tab == self.selected && self.can_reveal() {
                    self.set_revealed(true, cx);
                }
            }
            None if self.choosers.remove(&tab).is_none() => return,
            None => {}
        }
        cx.notify();
    }

    pub(super) fn chooser(&self) -> Option<&Asked> {
        self.choosers
            .get(&self.selected)
            .filter(|_| self.question().is_none())
    }

    pub(super) fn page_asks(&self) -> bool {
        self.question().is_some() || self.chooser().is_some() || self.pairing().is_some()
    }

    fn choose(&mut self, tab: u64, id: SharedString, cx: &mut Context<Self>) {
        let settled = (self.chooser_settling.borrow().as_ref())
            .is_some_and(|(shown, settling)| *shown == tab && settling.settled(cx));
        let now = cx.background_executor().now();
        if !settled
            || !self
                .choosers
                .get(&tab)
                .is_some_and(|asked| asked.takes(&id, now))
        {
            return;
        }
        self.choosers.remove(&tab);
        log!("browser: command choose-device {id} via card");
        self.browser.choose_device(tab, id, cx);
        cx.notify();
    }

    fn cancel_chooser(&mut self, tab: u64, cx: &mut Context<Self>) {
        if self.choosers.remove(&tab).is_some() {
            log!("browser: command chooser-close via card");
            self.browser.cancel_chooser(tab, cx);
            cx.notify();
        }
    }

    fn scan_again(&mut self, tab: u64, cx: &mut Context<Self>) {
        let Some(asked) = self.choosers.get_mut(&tab) else {
            return;
        };
        asked.rows.retain(|row| row.here);
        asked.scan = Scan::Scanning;
        log!("browser: command chooser-scan via card");
        self.browser.scan_devices(tab, cx);
        cx.notify();
    }

    pub(super) fn chooser_card(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let Some(asked) = self.chooser() else {
            self.chooser_drawn.set(None);
            self.chooser_settling.replace(None);
            return None;
        };
        let tab = self.selected;
        let mut settling = self.chooser_settling.borrow_mut();
        if settling.as_ref().is_none_or(|(shown, _)| *shown != tab) {
            let mut started = Settling::default();
            started.start(format!("chooser {tab}"), cx);
            *settling = Some((tab, started));
        }
        drop(settling);
        let listed = matches!(asked.scan, Scan::Live | Scan::Scanning | Scan::Stopped);
        let mut rows = Vec::new();
        for (index, row) in asked.rows.iter().enumerate().filter(|_| listed) {
            let device = &row.device;
            let item = device_row(
                &self.palette,
                ("chooser-device", index),
                asked.kind.glyph(),
                device.name.clone(),
                device.detail.clone(),
            )
            .relative()
            .child(part_listener(
                format!("chooser row {index}"),
                &row.drawn,
                tab,
            ));
            if !row.here {
                rows.push(item.opacity(0.5).into_any_element());
                continue;
            }
            let id = device.id.clone();
            let item = clickable(item, &self.palette)
                .on_click(cx.listener(move |shell, _, _, cx| shell.choose(tab, id.clone(), cx)));
            rows.push(item.into_any_element());
        }
        match asked.scan {
            Scan::Scanning => rows.push(self.looking_row().into_any_element()),
            Scan::Stopped => {
                let glyph = svg()
                    .path("icons/rotate-cw.svg")
                    .flex_none()
                    .size(px(GLYPH))
                    .text_color(self.palette.glyph(NAV));
                let again = foot_row(&self.palette, "chooser-scan", glyph, "Scan again");
                let again = clickable(again, &self.palette)
                    .on_click(cx.listener(move |shell, _, _, cx| shell.scan_again(tab, cx)));
                rows.push(again.into_any_element());
            }
            _ => {}
        }
        let settings = match asked.scan {
            Scan::Off if cfg!(not(target_os = "linux")) => Some("Bluetooth Settings…"),
            Scan::Denied => Some("System Settings…"),
            _ => None,
        };
        let settings = settings.map(|label| {
            let button = card_button(&self.palette, "chooser-settings", label).on_click(
                cx.listener(move |shell, _, _, cx| {
                    log!("browser: command chooser-settings via card");
                    shell.browser.device_settings(tab, cx);
                }),
            );
            div().mt(px(BUTTONS_TOP)).flex().child(button)
        });
        let note = asked.note().map(|note| {
            div()
                .mt(px(LIST_TOP))
                .text_color(self.palette.on_overlay(SECONDARY))
                .child(note)
        });
        let list = (!rows.is_empty()).then(|| device_list().children(rows));
        let close = card_close(&self.palette, "chooser-close")
            .on_click(cx.listener(move |shell, _, _, cx| shell.cancel_chooser(tab, cx)));
        Some(
            self.plate("chooser")
                .child(card_listener("chooser", &self.chooser_drawn, tab))
                .child(
                    div()
                        .pr(px(BESIDE_CLOSE))
                        .text_color(self.palette.text(TITLE))
                        .font_weight(FontWeight::MEDIUM)
                        .child(crate::address_wrap::text(&format!(
                            "{} wants\u{a0}to",
                            asked.site
                        ))),
                )
                .child(
                    div()
                        .text_color(self.palette.on_overlay(DETAIL))
                        .child(asked.kind.asks()),
                )
                .children(note)
                .children(list)
                .children(settings)
                .child(close),
        )
    }
}

#[cfg(test)]
mod tests;
