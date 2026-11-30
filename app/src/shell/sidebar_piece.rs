use gpui::{FontWeight, SharedString, div, point, prelude::*, px, rgb, svg};

use super::onboarding::Step;
use super::{
    FOOTER_HEIGHT, ICON_INK, NAV, SECONDARY, Shell, URL_FIELD, divider_box, name_box, plate,
    row_box, selected_plate, title,
};
use crate::elevation::Level;
use crate::palette::{Ground, PAPER};
use crate::tokens::shell::onboarding::card as t;
use crate::tokens::shell::{
    BLOCK_GAP, BLOCK_TOP, CARD_INSET, CARD_RADIUS, FAVICON_DRAWN, FOOT_GLYPH, FOOT_PLATE, FOOT_ROW,
    HAIRLINE, LIBRARY_BUTTON, PLATE_INSET, PLATE_RADIUS, SIDEBAR_WIDTH, SPACE_BUTTON_CHEVRON,
    SPACE_BUTTON_GAP, SPACE_BUTTON_PAD, TILE_GAP, TILE_HEIGHT, TILE_RADIUS, URL_FIELD_HEIGHT,
    URL_FIELD_TEXT_X,
};

const FAVOURITES: [&str; 2] = ["M", "P"];
const PINNED: &str = "Reading list";
const TODAY: [&str; 3] = ["Island Ferries", "Recipe notes", "Weekly plan"];
const HOST: &str = "islandferries.example";

#[cfg(test)]
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Drawn {
    pub name: SharedString,
    pub ground: gpui::Rgba,
    pub space_tint: gpui::Rgba,
    pub selected: gpui::Hsla,
    pub grain: f32,
}

#[cfg(test)]
thread_local! {
    pub(super) static DRAWN: std::cell::RefCell<Option<Drawn>> = const { std::cell::RefCell::new(None) };
}

impl Shell {
    pub(super) fn glass_ground(&self, palette: &crate::palette::Palette) -> Vec<gpui::Rgba> {
        let dark = palette.tone == crate::palette::Tone::Dark;
        let mut ground = match self.blurred {
            true => vec![crate::transparency::material(dark), palette.tint],
            false => vec![palette.underlay],
        };
        ground.push(palette.space_tint);
        ground
    }

    pub(super) fn sidebar_piece(&self, space: u64, name: SharedString) -> gpui::Div {
        let palette = self.palette_of(space);
        #[cfg(test)]
        {
            let ground = self.glass_ground(&palette);
            DRAWN.set(Some(Drawn {
                name: name.clone(),
                ground: ground[ground.len() - 2],
                space_tint: palette.space_tint,
                selected: palette.shown(0.),
                grain: self.piece_grain(space).map_or(0., |(_, opacity)| opacity),
            }));
        }
        let [first, second, pinned_icon, today_icons @ ..] = t::SPACE_ICONS;
        let tiles = div()
            .flex_none()
            .mt(px(BLOCK_TOP))
            .px(px(PLATE_INSET))
            .flex()
            .gap(px(TILE_GAP))
            .children(
                FAVOURITES
                    .iter()
                    .zip([first, second])
                    .map(|(letter, color)| {
                        div()
                            .flex_1()
                            .h(px(TILE_HEIGHT))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(TILE_RADIUS))
                            .border(px(HAIRLINE))
                            .border_color(Level::Resting.rim_in(&palette))
                            .bg(super::favorites::tile_fill(&palette, false, 0.))
                            .child(letter_icon(color, letter))
                    }),
            );
        let row = |color: u32, label: &'static str, shown: bool| {
            let over = shown
                .then(|| self.place(Step::Space, "piece-shown"))
                .flatten();
            piece_row(
                &palette,
                letter_icon(color, &label[..1]),
                label.into(),
                shown,
                over,
            )
        };
        let today = TODAY
            .iter()
            .zip(today_icons)
            .enumerate()
            .map(|(index, (label, color))| row(color, label, index == 0).into_any_element());
        let list = [
            piece_field(&palette, Some(HOST.into())).into_any_element(),
            tiles.into_any_element(),
            piece_name(&palette, name.clone()).into_any_element(),
            row(pinned_icon, PINNED, false).into_any_element(),
            self.piece_divider(&palette).into_any_element(),
        ]
        .into_iter()
        .chain(today);
        let [inset, _, _] = t::SPACE_PIECE;
        div()
            .absolute()
            .inset_0()
            .overflow_hidden()
            .rounded(px(t::PLANE_RADIUS))
            .child(desktop())
            .child(self.piece_window(space, name, list.collect(), inset))
    }

    fn piece_grain(&self, space: u64) -> Option<(crate::theme::Texture, f32)> {
        (self.space_theme(space))
            .filter(|theme| theme.grain > 0.)
            .map(|theme| (theme.texture, theme.grain_opacity()))
    }

    pub(super) fn piece_ground(&self, space: u64, inset: f32) -> gpui::Div {
        self.piece_ground_in(space, [inset, inset, 0.], false)
    }

    fn piece_ground_in(&self, space: u64, [left, top, right]: [f32; 3], strip: bool) -> gpui::Div {
        let palette = self.palette_of(space);
        let [_, window_radius, _] = t::SPACE_PIECE;
        let layer = || {
            let layer = div().absolute().inset_0().rounded_tl(px(window_radius));
            if strip {
                layer.rounded_tr(px(window_radius))
            } else {
                layer.rounded_br(px(t::PLANE_RADIUS))
            }
        };
        div()
            .absolute()
            .left(px(left))
            .top(px(top))
            .right(px(right))
            .bottom_0()
            .children(
                self.glass_ground(&palette)
                    .into_iter()
                    .map(|fill| layer().bg(fill)),
            )
            .children(self.piece_grain(space).map(|(texture, opacity)| {
                layer()
                    .overflow_hidden()
                    .child(super::themes::texture_layer(texture, opacity))
            }))
    }

    pub(super) fn piece_sheet(&self, space: u64, frame: [f32; 3]) -> gpui::Div {
        let [_, window_radius, _] = t::SPACE_PIECE;
        let tone = gpui::Rgba {
            a: t::MOVED_SHEET,
            ..rgb(self.space_swatch(space).from)
        };
        self.piece_ground_in(space, frame, true).child(
            div()
                .absolute()
                .inset_0()
                .rounded_tl(px(window_radius))
                .rounded_tr(px(window_radius))
                .bg(tone),
        )
    }

    pub(super) fn piece_backing(&self, space: u64, inset: f32) -> gpui::Div {
        let [_, window_radius, _] = t::SPACE_PIECE;
        div()
            .absolute()
            .left(px(inset))
            .top(px(inset))
            .right_0()
            .bottom_0()
            .rounded_tl(px(window_radius))
            .rounded_br(px(t::PLANE_RADIUS))
            .bg(self.palette_of(space).underlay)
    }

    pub(super) fn piece_window(
        &self,
        space: u64,
        name: SharedString,
        list: Vec<gpui::AnyElement>,
        inset: f32,
    ) -> gpui::Div {
        let palette = self.palette_of(space);
        let ink = palette.glyph(ICON_INK);
        let foot = div()
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .h(px(FOOTER_HEIGHT))
            .child(
                div()
                    .absolute()
                    .left(px(super::library::LIBRARY_BACK_INSET))
                    .bottom(px((FOOTER_HEIGHT - FOOT_ROW) / 2.))
                    .w(px(LIBRARY_BUTTON))
                    .h(px(FOOT_ROW))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        svg()
                            .path("icons/library.svg")
                            .size(px(FOOT_GLYPH))
                            .text_color(palette.glyph(NAV)),
                    ),
            )
            .child(
                div()
                    .absolute()
                    .right(px(super::footer::space_button_right()))
                    .bottom(px((FOOTER_HEIGHT - FOOT_PLATE) / 2.))
                    .w(px(super::footer::space_button_width()))
                    .h(px(FOOT_PLATE))
                    .px(px(SPACE_BUTTON_PAD))
                    .flex()
                    .items_center()
                    .gap(px(SPACE_BUTTON_GAP))
                    .child(crate::space_icon::mark("", &name, FOOT_GLYPH, ink))
                    .child(
                        svg()
                            .path("icons/chevrons-up-down.svg")
                            .size(px(SPACE_BUTTON_CHEVRON))
                            .flex_none()
                            .text_color(ink),
                    ),
            );
        let sidebar = div()
            .absolute()
            .left_0()
            .top_0()
            .bottom_0()
            .w(px(SIDEBAR_WIDTH))
            .flex()
            .flex_col()
            .children(list)
            .child(foot);
        let page = div()
            .absolute()
            .left(px(SIDEBAR_WIDTH))
            .top(px(CARD_INSET))
            .right_0()
            .bottom_0()
            .rounded_tl(px(CARD_RADIUS))
            .rounded_br(px(t::PLANE_RADIUS))
            .bg(palette.page);
        self.piece_ground(space, inset).child(sidebar).child(page)
    }

    pub(super) fn piece_divider(&self, palette: &crate::palette::Palette) -> gpui::Div {
        divider_box(palette, self.hairline(), None::<gpui::Div>)
    }
}

pub(super) fn piece_field(
    palette: &crate::palette::Palette,
    host: Option<SharedString>,
) -> gpui::Div {
    let (words, ink) = match host {
        Some(host) => (host, palette.text(SECONDARY)),
        None => (
            crate::command_bar::PLACEHOLDER_TEXT.into(),
            palette.gray(crate::tokens::shell::header::URL_PLACEHOLDER),
        ),
    };
    let [_, _, field_top] = t::SPACE_PIECE;
    div()
        .relative()
        .flex_none()
        .mt(px(field_top))
        .mx(px(PLATE_INSET))
        .h(px(URL_FIELD_HEIGHT))
        .flex()
        .items_center()
        .pl(px(URL_FIELD_TEXT_X - PLATE_INSET))
        .rounded(px(PLATE_RADIUS))
        .bg(palette.ground_plate(Ground::Field, URL_FIELD))
        .text_size(px(crate::tokens::text::BODY))
        .child(
            div()
                .absolute()
                .inset_0()
                .rounded(px(PLATE_RADIUS))
                .border(px(HAIRLINE))
                .border_color(Level::Resting.rim_in(palette)),
        )
        .child(div().truncate().text_color(ink).child(words))
}

pub(super) fn piece_name(palette: &crate::palette::Palette, name: SharedString) -> gpui::Div {
    name_box(palette, false, false)
        .mt(px(BLOCK_GAP))
        .child(div().truncate().child(name))
}

pub(super) fn piece_row(
    palette: &crate::palette::Palette,
    icon: impl IntoElement,
    label: SharedString,
    shown: bool,
    over: Option<impl IntoElement>,
) -> gpui::Div {
    let words =
        title(palette, label, shown).when(shown, |words| words.font_weight(FontWeight::MEDIUM));
    let plate = plate(icon, words).relative().children(over);
    let plate = match shown {
        true => selected_plate(palette, plate, 1., 0.),
        false => plate,
    };
    row_box().child(plate)
}

fn desktop() -> gpui::Div {
    let [size, blur] = t::SPACE_LIGHT;
    let lights = t::SPACE_LIGHT_COLORS
        .iter()
        .enumerate()
        .map(|(index, &color)| {
            let (x, y) = (t::SPACE_LIGHTS[2 * index], t::SPACE_LIGHTS[2 * index + 1]);
            div()
                .absolute()
                .left(px(x - size / 2.))
                .top(px(y - size / 2.))
                .size(px(size))
                .rounded_full()
                .shadow(vec![gpui::BoxShadow {
                    color: rgb(color).into(),
                    offset: point(px(0.), px(0.)),
                    blur_radius: px(blur),
                    spread_radius: px(0.),
                    inset: false,
                }])
        });
    crate::transparency::desktop().children(lights)
}

fn letter_icon(color: u32, letter: &str) -> impl IntoElement + use<> {
    let [radius, size] = t::SPACE_ICON;
    div()
        .flex_none()
        .size(px(FAVICON_DRAWN))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(radius))
        .bg(rgb(color))
        .text_size(px(size))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(PAPER))
        .child(SharedString::from(letter.to_string()))
}
