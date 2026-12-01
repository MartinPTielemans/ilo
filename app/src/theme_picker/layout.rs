use std::f32::consts::TAU;

use crate::theme::{self, MAX_COLORS, Theme};
use crate::tokens::theme_panel::*;

const ALL_BARS: [Bar; 3] = [Bar::Intensity, Bar::Transparency, Bar::Grain];
const SOLID_BARS: [Bar; 2] = [Bar::Intensity, Bar::Grain];
#[cfg(test)]
pub const BARS: [Bar; 3] = ALL_BARS;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Bar {
    Intensity,
    Transparency,
    Grain,
}

impl Bar {
    pub fn name(self) -> &'static str {
        match self {
            Bar::Intensity => "Intensity",
            Bar::Transparency => "Transparency",
            Bar::Grain => "Grain",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Form {
    pub padding: f32,
    pub head: f32,
    pub pad_gap: f32,
    pub pad_height: f32,
    pub bars_gap: f32,
    pub bar_gap: f32,
    pub dots: [f32; 4],
    pub note: bool,
    pub glass: bool,
}

pub const PANEL: Form = Form {
    padding: PADDING,
    head: HEAD,
    pad_gap: GAP,
    pad_height: PAD_HEIGHT,
    bars_gap: GAP,
    bar_gap: BAR_GAP,
    dots: [
        DOT_LEFT,
        DOT_TOP,
        DOT_PITCH * (DOTS_ACROSS - 1.),
        DOT_PITCH * (DOTS_DOWN - 1.),
    ],
    note: true,
    glass: true,
};

impl Form {
    pub const fn with_glass(self, glass: bool) -> Form {
        Form { glass, ..self }
    }

    pub const fn bars(&self) -> &'static [Bar] {
        match self.glass {
            true => &ALL_BARS,
            false => &SOLID_BARS,
        }
    }

    const fn bar_index(&self, bar: Bar) -> Option<usize> {
        match (self.glass, bar) {
            (_, Bar::Intensity) => Some(0),
            (true, Bar::Transparency) => Some(1),
            (false, Bar::Transparency) => None,
            (true, Bar::Grain) => Some(2),
            (false, Bar::Grain) => Some(1),
        }
    }

    const fn bar_top_at(&self, index: usize) -> f32 {
        let first = self.pad().1 + self.pad_height + self.bars_gap;
        first + index as f32 * (LABEL + BAR_LABEL_GAP + THUMB + self.bar_gap)
    }

    const fn track_y_at(&self, index: usize) -> f32 {
        self.bar_top_at(index) + LABEL + BAR_LABEL_GAP + THUMB / 2.
    }

    pub const fn inner(&self) -> f32 {
        WIDTH - 2. * self.padding
    }

    pub fn segment(&self, index: usize) -> (f32, f32) {
        let frame = 3. * SEGMENT_WIDTH + 2. * SEGMENT_INSET;
        let left = WIDTH - self.padding - frame + SEGMENT_INSET + index as f32 * SEGMENT_WIDTH;
        let top = self.padding + (self.head - SEGMENT_HEIGHT) / 2.;
        (left, top)
    }

    pub const fn palettes_top(&self) -> f32 {
        self.padding + self.head + GAP
    }

    pub fn disc(&self, index: usize) -> (f32, f32) {
        let count = palette_count() as f32;
        let x = self.padding + SLOT / 2. + index as f32 * (self.inner() - SLOT) / (count - 1.);
        (x, self.palettes_top() + LABEL + PALETTES_GAP + SLOT / 2.)
    }

    pub const fn pad(&self) -> (f32, f32) {
        (
            self.padding,
            self.palettes_top() + LABEL + PALETTES_GAP + SLOT + self.pad_gap,
        )
    }

    pub const fn bar_top(&self, bar: Bar) -> Option<f32> {
        match self.bar_index(bar) {
            Some(index) => Some(self.bar_top_at(index)),
            None => None,
        }
    }

    pub const fn track_y(&self, bar: Bar) -> Option<f32> {
        match self.bar_index(bar) {
            Some(index) => Some(self.track_y_at(index)),
            None => None,
        }
    }

    pub fn track(&self) -> (f32, f32) {
        (self.padding + LABEL_INSET, self.inner() - 2. * LABEL_INSET)
    }

    pub fn thumb_x(&self, value: f32) -> f32 {
        let (left, length) = self.track();
        left + THUMB / 2. + value.clamp(0., 1.) * (length - THUMB)
    }

    pub fn value_at(&self, x: f32) -> f32 {
        let (left, length) = self.track();
        ((x - left - THUMB / 2.) / (length - THUMB)).clamp(0., 1.)
    }

    pub const fn note_top(&self) -> f32 {
        self.track_y_at(self.bars().len() - 1) + THUMB / 2. + GAP
    }

    pub const fn height(&self) -> f32 {
        match self.note {
            true => self.note_top() + LABEL + self.padding,
            false => self.track_y_at(self.bars().len() - 1) + THUMB / 2. + self.padding,
        }
    }

    pub fn on_panel(&self, across: f32, down: f32) -> (f32, f32) {
        let (left, top) = self.pad();
        let [dot_left, dot_top, width, height] = self.dots;
        (
            left + dot_left + across.rem_euclid(1.) * width,
            top + dot_top + down * height,
        )
    }

    pub fn on_pad(&self, x: f32, y: f32) -> (f32, f32) {
        let (left, top) = self.pad();
        let [dot_left, dot_top, width, height] = self.dots;
        (
            ((x - left - dot_left) / width).clamp(0., 1.),
            ((y - top - dot_top) / height).clamp(0., 1.),
        )
    }

    pub fn handle(&self, theme: &Theme, index: usize) -> (f32, f32) {
        let (x, y) = theme.handle(index);
        let (across, down) = pad_point(x, y);
        self.on_panel(across, down)
    }

    pub fn chip(&self, count: usize) -> (f32, f32, f32) {
        let (left, top) = self.pad();
        let plus = if count < MAX_COLORS {
            CHIP_GAP + PLUS
        } else {
            0.
        };
        let discs = count as f32 * CHIP_DOT + count.saturating_sub(1) as f32 * CHIP_GAP;
        let width = CHIP_LEFT + discs + plus + CHIP_RIGHT;
        (
            left + CHIP_INSET,
            top + self.pad_height - CHIP_INSET - CHIP_HEIGHT,
            width,
        )
    }

    pub fn chip_item(&self, count: usize, index: usize) -> (f32, f32) {
        let (left, top, _) = self.chip(count);
        let y = top + CHIP_HEIGHT / 2.;
        let before = left + CHIP_LEFT + index as f32 * (CHIP_DOT + CHIP_GAP);
        if index < count {
            (before + CHIP_DOT / 2., y)
        } else {
            (before + PLUS / 2., y)
        }
    }

    pub fn value_field(&self) -> (f32, f32) {
        let (left, top) = self.pad();
        (
            left + self.inner() - CHIP_INSET - FIELD_WIDTH,
            top + self.pad_height - CHIP_INSET - CHIP_HEIGHT,
        )
    }
}

#[cfg(test)]
pub fn segment(index: usize) -> (f32, f32) {
    PANEL.segment(index)
}

#[cfg(test)]
pub fn disc(index: usize) -> (f32, f32) {
    PANEL.disc(index)
}

#[cfg(test)]
pub const fn pad() -> (f32, f32) {
    PANEL.pad()
}

#[cfg(test)]
pub const fn bar_top(bar: Bar) -> f32 {
    PANEL.bar_top(bar).unwrap()
}

#[cfg(test)]
pub const fn track_y(bar: Bar) -> f32 {
    PANEL.track_y(bar).unwrap()
}

#[cfg(test)]
pub fn track() -> (f32, f32) {
    PANEL.track()
}

#[cfg(test)]
pub fn thumb_x(value: f32) -> f32 {
    PANEL.thumb_x(value)
}

#[cfg(test)]
pub const fn note_top() -> f32 {
    PANEL.note_top()
}

pub const fn palette_count() -> usize {
    1 + PALETTE_COLORS.len()
}

pub fn palette_colors(index: usize) -> Vec<u32> {
    if index == 0 || index >= palette_count() {
        return Vec::new();
    }
    let start: usize = PALETTE_COLORS[..index - 1]
        .iter()
        .map(|&n| n as usize)
        .sum();
    PALETTES[start..start + PALETTE_COLORS[index - 1] as usize].to_vec()
}

pub fn palette_theme(index: usize, theme: Option<&Theme>) -> Option<Theme> {
    let colors = palette_colors(index);
    let main = Theme::of_color(*colors.first()?);
    let mut made = match theme {
        Some(theme) => Theme {
            x: main.x,
            y: main.y,
            saturation: main.saturation,
            third: None,
            places: None,
            ..*theme
        },
        None => main,
    };
    made.count = colors.len().min(MAX_COLORS);
    if colors.len() > 1 {
        let mut places = [made.place(1), made.place(2)];
        for (place, &color) in places.iter_mut().zip(&colors[1..]) {
            let other = Theme::of_color(color);
            *place = theme::place_of(made.x, made.y, other.x, other.y);
        }
        made.places = Some(places);
    }
    Some(made)
}

pub fn palette_of(theme: Option<&Theme>) -> Option<usize> {
    let Some(theme) = theme else {
        return Some(0);
    };
    (1..palette_count()).find(|&index| {
        palette_theme(index, Some(theme)).is_some_and(|made| same_colors(&made, theme))
    })
}

fn same_colors(a: &Theme, b: &Theme) -> bool {
    let near = |a: u32, b: u32| {
        [16, 8, 0]
            .iter()
            .all(|shift| ((a >> shift) & 0xff).abs_diff((b >> shift) & 0xff) <= 2)
    };
    let (a, b) = (a.colors(), b.colors());
    a.len() == b.len() && a.iter().zip(&b).all(|(&a, &b)| near(a, b))
}

pub fn palette_name(index: usize) -> Option<&'static str> {
    PALETTE_NAMES.get(index).copied()
}

const _: () = assert!(PALETTE_NAMES.len() == palette_count());

pub fn chosen_name(theme: Option<&Theme>) -> Option<&'static str> {
    palette_of(theme).and_then(palette_name)
}

pub fn pad_point(x: f32, y: f32) -> (f32, f32) {
    let hue = y.atan2(x).rem_euclid(TAU) / TAU;
    let across = (hue - HUE_START).rem_euclid(1.);
    let down = (x.hypot(y) - LIGHT_TOP) / (LIGHT_BOTTOM - LIGHT_TOP);
    (across, down.clamp(0., 1.))
}

pub fn field_point(across: f32, down: f32) -> (f32, f32) {
    let angle = (HUE_START + across) * TAU;
    let light = LIGHT_TOP + (LIGHT_BOTTOM - LIGHT_TOP) * down.clamp(0., 1.);
    (light * angle.cos(), light * angle.sin())
}

#[cfg(test)]
pub fn on_panel(across: f32, down: f32) -> (f32, f32) {
    PANEL.on_panel(across, down)
}

#[cfg(test)]
pub fn handle(theme: &Theme, index: usize) -> (f32, f32) {
    PANEL.handle(theme, index)
}

#[cfg(test)]
pub fn chip_item(count: usize, index: usize) -> (f32, f32) {
    PANEL.chip_item(count, index)
}

#[cfg(test)]
pub fn value_field() -> (f32, f32) {
    PANEL.value_field()
}

pub fn typed_color(text: &str) -> Option<u32> {
    let digits = text.trim().strip_prefix('#').unwrap_or(text.trim());
    (digits.len() == 6 && digits.chars().all(|c| c.is_ascii_hexdigit()))
        .then(|| u32::from_str_radix(digits, 16).ok())
        .flatten()
}

pub fn color_text(color: u32) -> String {
    format!("#{color:06X}")
}
