use gpui::{
    App, BoxShadow, ClickEvent, ElementId, IntoElement, ParentElement, RenderOnce, SharedString,
    Styled, Window, div, point, prelude::*, px, rgba,
};

use crate::tokens::{Theme, radius, size, space, text};

pub const LABEL_LEFT: f32 = space::CELL_PAD + size::ICON + space::CELL_GAP;
pub const LIST_WIDTH: f32 = size::SHEET - 2. * space::SHEET_PAD;
pub const TILE_WIDTH: f32 = (LIST_WIDTH - space::GRID_GAP) / 2.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Plain,
    Lifted,
    Well,
    Quiet,
}

type OnClick = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

#[derive(IntoElement)]
pub struct Cell {
    id: ElementId,
    theme: &'static Theme,
    width: f32,
    icon: SharedString,
    label: SharedString,
    cue: Option<(SharedString, u32)>,
    look: Look,
    on_click: Option<OnClick>,
}

impl Cell {
    pub fn new(
        id: impl Into<ElementId>,
        theme: &'static Theme,
        width: f32,
        icon: impl Into<SharedString>,
        label: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            theme,
            width,
            icon: icon.into(),
            label: label.into(),
            cue: None,
            look: Look::Plain,
            on_click: None,
        }
    }

    pub fn cue(mut self, cue: impl Into<SharedString>, color: u32) -> Self {
        self.cue = Some((cue.into(), color));
        self
    }

    pub fn look(mut self, look: Look) -> Self {
        self.look = look;
        self
    }

    pub fn on_click(
        mut self,
        on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(on_click));
        self
    }
}

pub fn line(color: u32) -> BoxShadow {
    BoxShadow {
        color: rgba(color).into(),
        offset: point(px(0.), px(0.)),
        blur_radius: px(0.),
        spread_radius: px(0.5),
        inset: false,
    }
}

pub fn monogram(theme: &Theme, side: f32, letter: impl Into<SharedString>) -> impl IntoElement {
    div()
        .flex_none()
        .size(px(side))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(radius::ICON))
        .bg(rgba(theme.fill2))
        .text_size(px(text::MONOGRAM))
        .text_color(rgba(theme.ink2))
        .child(letter.into())
}

impl RenderOnce for Cell {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let theme = self.theme;
        let label_color = match self.look {
            Look::Quiet => theme.ink2,
            _ => theme.ink,
        };
        let cell = div()
            .id(self.id)
            .flex_none()
            .w(px(self.width))
            .h(px(size::CELL))
            .px(px(space::CELL_PAD))
            .flex()
            .items_center()
            .gap(px(space::CELL_GAP))
            .rounded(px(radius::CELL))
            .text_size(px(text::LABEL))
            .text_color(rgba(label_color))
            .child(monogram(theme, size::ICON, self.icon))
            .child(div().flex_1().min_w_0().truncate().child(self.label))
            .when_some(self.cue, |cell, (cue, color)| {
                cell.child(
                    div()
                        .flex_none()
                        .text_size(px(text::CUE))
                        .text_color(rgba(color))
                        .child(cue),
                )
            });
        let cell = match self.look {
            Look::Lifted => cell.bg(rgba(theme.lift)).shadow(vec![
                line(theme.lift_line),
                BoxShadow {
                    color: rgba(theme.lift_shadow).into(),
                    offset: point(px(0.), px(1.)),
                    blur_radius: px(4.),
                    spread_radius: px(0.),
                    inset: false,
                },
            ]),
            Look::Well => cell
                .bg(rgba(theme.well))
                .shadow(vec![line(theme.well_line)]),
            Look::Plain | Look::Quiet => cell,
        };
        match self.on_click {
            Some(on_click) => cell
                .hover(|cell| cell.bg(rgba(theme.fill)))
                .on_click(on_click),
            None => cell,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_icon_sits_in_a_square_inset_of_the_thirty_four_point_cell() {
        assert_eq!(size::CELL, 34.);
        assert_eq!((size::CELL - size::ICON) / 2., space::CELL_PAD);
        assert_eq!(LABEL_LEFT, 34.);
    }

    #[test]
    fn two_tiles_and_their_gap_span_one_list_row() {
        assert_eq!(LIST_WIDTH, 264.);
        assert_eq!(2. * TILE_WIDTH + space::GRID_GAP, LIST_WIDTH);
    }

    #[test]
    fn the_narrowest_cell_still_leaves_room_for_a_label() {
        let label = TILE_WIDTH - LABEL_LEFT - space::CELL_PAD;
        assert!(label >= 6. * text::LABEL, "{label}");
    }

    #[test]
    fn a_cell_is_rounder_than_its_icon_and_flatter_than_the_rail() {
        const { assert!(radius::ICON < radius::CELL && radius::CELL < radius::RAIL) };
        const { assert!(2. * radius::CELL < size::CELL) };
    }
}
