use std::{f32::consts::TAU, time::Duration};

use gpui::{
    Context, Div, ElementId, FontWeight, Radians, SharedString, Stateful, Transformation, div,
    prelude::*, px, svg,
};

use super::{
    NAV, PLATE_RADIUS, SECONDARY, Shell, TITLE,
    permission::{BESIDE_CLOSE, card_close, card_listener},
};
use crate::palette::{Palette, STATE_HOVERED, STATE_PRESSED};
use crate::tokens::shell::cast::{
    GLYPH, GLYPH_GAP, LIST_TOP, NAME, ROW, ROW_GAP, ROW_INSET, STATUS,
};

pub(super) const TURN: Duration = crate::motion::LOOP_PERIOD;

#[derive(Clone, PartialEq, Debug)]
pub struct Cast {
    pub header: SharedString,
    pub devices: Vec<CastDevice>,
}

#[derive(Clone, PartialEq, Debug)]
pub struct CastDevice {
    pub id: SharedString,
    pub name: SharedString,
    pub state: CastState,
    pub status: SharedString,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CastState {
    Available,
    Connecting,
    Connected,
    Disconnecting,
    Unavailable,
}

impl Shell {
    pub fn set_cast(&mut self, tab: u64, cast: Option<Cast>, cx: &mut Context<Self>) {
        match cast {
            Some(cast) if tab == self.selected || self.cast_tab() == Some(tab) => {
                self.cast = Some((tab, cast));
                if self.can_reveal() {
                    self.set_revealed(true, cx);
                }
            }
            None if self.cast_tab() == Some(tab) => self.cast = None,
            _ => return,
        }
        cx.notify();
    }

    fn cast_tab(&self) -> Option<u64> {
        self.cast.as_ref().map(|(tab, _)| *tab)
    }

    pub(super) fn cast(&mut self, cx: &mut Context<Self>) {
        if self.cast.take().is_some() {
            self.browser.cast_close(cx);
            cx.notify();
        } else if self.selected != 0 {
            self.browser.cast(self.selected, cx);
        }
    }

    pub(super) fn cast_for_shown(&mut self, cx: &mut Context<Self>) {
        if self
            .cast
            .as_ref()
            .is_some_and(|(tab, _)| *tab != self.selected)
        {
            self.cast = None;
            self.browser.cast_close(cx);
        }
    }

    pub(super) fn cast_card(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let Some((tab, cast)) = self.cast.as_ref().filter(|(tab, _)| *tab == self.selected) else {
            self.cast_drawn.set(None);
            return None;
        };
        if self.page_asks() {
            return None;
        }
        let tab = *tab;
        let close =
            card_close(&self.palette, "cast-close").on_click(cx.listener(|shell, _, _, cx| {
                log!("browser: command cast-close via card");
                shell.cast = None;
                shell.browser.cast_close(cx);
                cx.notify();
            }));
        let looking = cast.devices.is_empty().then(|| self.looking_row());
        let devices: Vec<_> = (cast.devices.iter().enumerate())
            .map(|(index, device)| self.cast_row(tab, index, device, cx))
            .collect();
        Some(
            self.plate("cast")
                .child(card_listener("cast", &self.cast_drawn, tab))
                .child(
                    div()
                        .pr(px(BESIDE_CLOSE))
                        .text_color(self.palette.text(TITLE))
                        .font_weight(FontWeight::MEDIUM)
                        .child(cast.header.clone()),
                )
                .child(device_list().children(looking).children(devices))
                .child(close),
        )
    }

    fn cast_row(
        &self,
        tab: u64,
        index: usize,
        device: &CastDevice,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let row = device_row(
            &self.palette,
            ("cast-device", index),
            "icons/cast.svg",
            device.name.clone(),
            device.status.clone(),
        );
        let busy = matches!(
            device.state,
            CastState::Connecting | CastState::Disconnecting
        );
        if device.state == CastState::Unavailable || busy {
            return row.opacity(0.5).into_any_element();
        }
        let id = device.id.clone();
        clickable(row, &self.palette)
            .on_click(cx.listener(move |shell, _, _, cx| {
                log!("browser: command cast-to {id} via card");
                shell.browser.cast_to(tab, id.clone(), cx);
            }))
            .into_any_element()
    }

    pub(super) fn looking_row(&self) -> Stateful<Div> {
        let turned = self.breath.turned(TURN, self.clock.now());
        let ring = svg()
            .path("icons/loading.svg")
            .flex_none()
            .size(px(GLYPH))
            .text_color(self.palette.glyph(NAV))
            .with_transformation(Transformation::rotate(Radians(TAU * turned)));
        foot_row(
            &self.palette,
            "devices-looking",
            ring,
            "Looking for devices…",
        )
        .text_color(self.palette.on_overlay(SECONDARY))
    }
}

pub(super) fn device_list() -> Div {
    div()
        .mt(px(LIST_TOP))
        .mx(px(-ROW_INSET))
        .flex()
        .flex_col()
        .gap(px(ROW_GAP))
}

pub(super) fn device_row(
    palette: &Palette,
    id: impl Into<ElementId>,
    glyph: &'static str,
    name: SharedString,
    detail: SharedString,
) -> Stateful<Div> {
    let detail = (!detail.is_empty()).then(|| {
        div()
            .truncate()
            .text_size(px(STATUS))
            .text_color(palette.on_overlay(SECONDARY))
            .child(detail)
    });
    let glyph = svg()
        .path(glyph)
        .flex_none()
        .size(px(GLYPH))
        .text_color(palette.glyph(NAV));
    let text = div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .child(
            div()
                .truncate()
                .text_size(px(NAME))
                .text_color(palette.text(TITLE))
                .child(name),
        )
        .children(detail);
    row(id).child(glyph).child(text)
}

pub(super) fn foot_row(
    palette: &Palette,
    id: impl Into<ElementId>,
    glyph: impl IntoElement,
    label: &'static str,
) -> Stateful<Div> {
    row(id)
        .child(glyph)
        .child(div().truncate().text_size(px(NAME)).child(label))
        .text_color(palette.text(TITLE))
}

fn row(id: impl Into<ElementId>) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(ROW))
        .flex()
        .items_center()
        .gap(px(GLYPH_GAP))
        .px(px(ROW_INSET))
        .rounded(px(PLATE_RADIUS))
}

pub(super) fn clickable(row: Stateful<Div>, palette: &Palette) -> Stateful<Div> {
    row.hover(|style| style.bg(palette.plate(STATE_HOVERED)))
        .active(|style| style.bg(palette.plate(STATE_PRESSED)))
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use gpui::{AppContext, Entity, TestAppContext};

    use super::{Cast, CastDevice, CastState};
    use crate::shell::{Command, Folders, Shell, recorder::Recorder};

    fn shell(cx: &mut TestAppContext) -> (Entity<Shell>, Rc<Recorder>) {
        let host = Rc::new(Recorder::default());
        let shell = cx.new(|cx| Shell::new(host.clone(), cx));
        shell.update(cx, |shell, cx| {
            let space = (1, "Home".into(), None, 1, "".into(), "".into(), "".into());
            shell.set_spaces(vec![space], cx);
            shell.set_space(1, cx);
            shell.set_tabs(
                1,
                Vec::new(),
                vec![1, 2],
                Vec::new(),
                Folders::default(),
                cx,
            );
            shell.set_selected(1, cx);
        });
        host.take();
        (shell, host)
    }

    fn tv() -> Cast {
        let device = CastDevice {
            id: "cast:1".into(),
            name: "Living Room".into(),
            state: CastState::Available,
            status: "".into(),
        };
        Cast {
            header: "Cast tab".into(),
            devices: vec![device],
        }
    }

    #[gpui::test]
    fn the_cast_card_is_the_shown_tab_s_until_it_closes(cx: &mut TestAppContext) {
        let (shell, host) = shell(cx);
        shell.update(cx, |shell, cx| {
            shell.run(Command::Cast, "ui", cx);
            assert_eq!(host.take(), ["cast 1"]);
            shell.set_cast(2, Some(tv()), cx);
            assert!(shell.cast.is_none(), "another tab's dialog took the card");
            shell.set_cast(1, Some(tv()), cx);
            assert_eq!(shell.cast.as_ref().map(|(tab, _)| *tab), Some(1));
            shell.run(Command::Cast, "ui", cx);
            assert_eq!(host.take(), ["cast close"]);
            assert!(shell.cast.is_none());
            shell.set_cast(1, Some(tv()), cx);
            shell.set_selected(2, cx);
            assert!(host.take().contains(&"cast close".to_owned()));
            assert!(shell.cast.is_none());
        });
    }
}
