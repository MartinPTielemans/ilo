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

pub const BLOOM: f32 = 27.;
pub const LEAK_TOP: f32 = 0.2;
pub const LEAK_SPAN: f32 = 0.6;
pub const LEAK_RADIUS: f32 = 4.;
pub const DOWNLOAD_CARD: f32 = 284.;
pub const DOWNLOAD_PILL: f32 = 36.;
pub const PILL_MAX: f32 = 260.;
pub const TOAST_MAX: f32 = 320.;
pub const GLYPH: f32 = 7.;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ambient {
    pub leak: bool,
    pub toast: Option<f32>,
    pub download: Option<f32>,
}

pub const SHEET_PANEL: f32 = space::SHEET_INSET + size::SHEET + size::SHADOW_ROOM;

pub fn floating(width: f32) -> f32 {
    space::FLOAT + width + size::SHADOW_ROOM
}

pub fn panel_width(mode: Mode, ambient: Ambient) -> f32 {
    match mode {
        Mode::Sheet => SHEET_PANEL,
        Mode::Hidden => {
            let leak = match ambient.leak {
                true => size::LEAK + BLOOM,
                false => 0.,
            };
            let float = |width: Option<f32>| width.map_or(0., floating);
            leak.max(float(ambient.toast)).max(float(ambient.download))
        }
    }
}

fn words(chars: usize) -> f32 {
    chars as f32 * GLYPH
}

pub fn pill_width(name: &str, cue: &str) -> f32 {
    let fixed = 2. * 12. + 14. + 2. * 8.;
    (fixed + words(name.chars().count()) + words(cue.chars().count())).min(PILL_MAX)
}

pub fn toast_width(title: &str) -> f32 {
    let fixed = 2. * 13. + size::STATUS_DOT + 9.;
    (fixed + words(title.chars().count())).min(TOAST_MAX)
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
    let height = viewport_height.max(0.);
    Rect {
        x: 0.,
        y: height * LEAK_TOP,
        width: size::LEAK,
        height: height * LEAK_SPAN,
    }
}

pub fn download_pill(viewport_height: f32, width: f32) -> Rect {
    Rect {
        x: space::FLOAT,
        y: viewport_height - space::FLOAT - DOWNLOAD_PILL,
        width,
        height: DOWNLOAD_PILL,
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
            ..Ambient::default()
        };
        assert_eq!(panel_width(Mode::Hidden, leak), 3. + BLOOM);
        let pill = pill_width("Woven-2.0.0.dmg", "68%");
        let both = Ambient {
            leak: true,
            toast: None,
            download: Some(pill),
        };
        assert_eq!(panel_width(Mode::Hidden, both), floating(pill));
        assert!(download_pill(800., pill).right() + size::SHADOW_ROOM <= floating(pill));
        let card = Ambient {
            download: Some(DOWNLOAD_CARD),
            ..both
        };
        assert_eq!(
            panel_width(Mode::Hidden, card),
            16. + 284. + size::SHADOW_ROOM
        );
        assert_eq!(panel_width(Mode::Sheet, card), SHEET_PANEL);
    }

    #[test]
    fn the_pill_hugs_its_words_up_to_a_cap() {
        let short = pill_width("a.pdf", "4%");
        let long = pill_width("Woven-2.0.0-arm64-with-a-very-long-name.dmg", "68%");
        assert!(short < 120., "{short}");
        assert!(short > DOWNLOAD_PILL);
        assert_eq!(long, PILL_MAX);
        assert!(toast_width("Agent paused · 2FA on linear.app") <= TOAST_MAX);
        assert!(toast_width("Agent paused · 2FA on linear.app") > 200.);
    }

    #[test]
    fn the_sheet_floats_284_wide_inside_its_inset_with_room_for_the_shadow() {
        let sheet = sheet(700.);
        assert_eq!(
            sheet.rect,
            Rect {
                x: 12.,
                y: 12.,
                width: 284.,
                height: 676.
            }
        );
        assert_eq!(sheet.radius, 22.);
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
    fn the_leak_lights_the_middle_sixty_percent_of_the_left_edge() {
        let strip = leak(900.);
        assert_eq!(
            (strip.x, strip.y, strip.width, strip.height),
            (0., 180., 3., 540.)
        );
    }

    #[test]
    fn the_download_pill_floats_bottom_left_at_sixteen() {
        let pill = download_pill(900., 120.);
        assert_eq!((pill.x, 900. - pill.bottom()), (16., 16.));
        assert_eq!(pill.height, 36.);
    }
}
