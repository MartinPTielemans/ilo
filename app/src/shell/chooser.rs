use std::time::Instant;

use gpui::{Context, SharedString};

use super::Shell;
use crate::settling::SETTLING;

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
                });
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
}

#[cfg(test)]
mod tests;
