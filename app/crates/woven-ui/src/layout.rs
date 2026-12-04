use crate::chrome::Mode;
use crate::tokens::{radius, size, space};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pt {
    pub x: f32,
    pub y: f32,
}

impl Pt {
    pub fn new(x: f32, y: f32) -> Self {
        Pt { x, y }
    }
}

impl Rect {
    pub fn contains(&self, point: Pt) -> bool {
        (self.x..=self.right()).contains(&point.x) && (self.y..=self.bottom()).contains(&point.y)
    }

    pub fn holds(&self, inner: Rect) -> bool {
        self.x <= inner.x
            && self.y <= inner.y
            && inner.right() <= self.right()
            && inner.bottom() <= self.bottom()
    }

    pub fn right(&self) -> f32 {
        self.x + self.width
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.height
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    pub rect: Rect,
    pub radius: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ambient {
    pub leak: bool,
    pub pill: bool,
}

pub const SHEET_PANEL: f32 = space::SHEET_INSET + size::SHEET + size::SHADOW_ROOM;
pub const PILL_PANEL: f32 = space::FLOAT + size::DOWNLOAD_PILL + size::SHADOW_ROOM;

pub fn panel_width(mode: Mode, ambient: Ambient) -> f32 {
    match mode {
        Mode::Sheet => SHEET_PANEL,
        Mode::Hidden if ambient.pill => PILL_PANEL,
        Mode::Hidden if ambient.leak => size::LEAK,
        Mode::Hidden => 0.,
    }
}

pub fn sheet(viewport_height: f32) -> Surface {
    Surface {
        rect: Rect {
            x: space::SHEET_INSET,
            y: space::SHEET_INSET,
            width: size::SHEET,
            height: (viewport_height - 2. * space::SHEET_INSET).max(0.),
        },
        radius: radius::SHEET,
    }
}

pub fn traffic_lights(sheet: Rect) -> Rect {
    Rect {
        x: sheet.x + space::SHEET_PAD,
        y: sheet.y + space::SHEET_PAD,
        width: size::TRAFFIC_LIGHTS,
        height: size::SHEET_TOP,
    }
}

pub fn leak(viewport_height: f32) -> Rect {
    Rect {
        x: 0.,
        y: 0.,
        width: size::LEAK,
        height: viewport_height.max(0.),
    }
}

pub fn download_pill(viewport_height: f32) -> Rect {
    Rect {
        x: space::FLOAT,
        y: viewport_height - space::FLOAT - size::CELL,
        width: size::DOWNLOAD_PILL,
        height: size::CELL,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_takes_no_edge_until_something_needs_it() {
        assert_eq!(panel_width(Mode::Hidden, Ambient::default()), 0.);
        let leak = Ambient {
            leak: true,
            pill: false,
        };
        assert_eq!(panel_width(Mode::Hidden, leak), 3.);
        let both = Ambient {
            leak: true,
            pill: true,
        };
        assert_eq!(panel_width(Mode::Hidden, both), PILL_PANEL);
        assert!(download_pill(800.).right() + size::SHADOW_ROOM <= PILL_PANEL);
        assert_eq!(panel_width(Mode::Sheet, both), SHEET_PANEL);
    }

    #[test]
    fn the_sheet_floats_284_wide_inside_its_inset_with_room_for_the_shadow() {
        let sheet = sheet(700.);
        assert_eq!(
            sheet.rect,
            Rect {
                x: 8.,
                y: 8.,
                width: 284.,
                height: 684.
            }
        );
        assert_eq!(SHEET_PANEL - sheet.rect.right(), size::SHADOW_ROOM);
        assert_eq!(super::sheet(4.).rect.height, 0.);
    }

    #[test]
    fn the_traffic_lights_sit_in_the_sheets_top_left_corner() {
        let sheet = sheet(700.).rect;
        let lights = traffic_lights(sheet);
        assert!(sheet.holds(lights));
        assert!(lights.x - sheet.x < sheet.width / 4.);
        assert!(lights.y - sheet.y < size::SHEET_TOP);
    }

    #[test]
    fn the_leak_is_a_three_pixel_strip_on_the_left_edge() {
        let strip = leak(900.);
        assert_eq!((strip.x, strip.width, strip.height), (0., 3., 900.));
    }

    #[test]
    fn the_download_pill_floats_bottom_left_at_sixteen() {
        let pill = download_pill(900.);
        assert_eq!((pill.x, 900. - pill.bottom()), (16., 16.));
    }
}
