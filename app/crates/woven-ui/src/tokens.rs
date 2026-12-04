use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Theme {
    pub ink: u32,
    pub ink2: u32,
    pub ink3: u32,
    pub ink4: u32,
    pub hair: u32,
    pub fill: u32,
    pub fill2: u32,
    pub lift: u32,
    pub lift_line: u32,
    pub lift_shadow: u32,
    pub well: u32,
    pub well_line: u32,
    pub glass_top: u32,
    pub glass_bottom: u32,
    pub glass_line: u32,
    pub glass_rim: u32,
    pub glass_shadow: u32,
    pub glass_solid: u32,
    pub bezel: u32,
    pub bezel_line: u32,
    pub button: u32,
    pub button_ink: u32,
    pub signal: u32,
    pub signal_glow: u32,
    pub signal_halo: u32,
    pub alert: u32,
    pub alert_wash: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum SurfaceStyle {
    #[default]
    Glass,
    Solid,
}

impl SurfaceStyle {
    pub fn translucent(self, glass_live: bool) -> bool {
        self == SurfaceStyle::Glass && glass_live
    }
}

pub const LIGHT: Theme = Theme {
    ink: 0x1D1D1FFF,
    ink2: 0x1D1D1FCC,
    ink3: 0x1D1D1F99,
    ink4: 0x1D1D1F3D,
    hair: 0x0F172A1A,
    fill: 0x0F172A0D,
    fill2: 0x0F172A17,
    lift: 0xFFFFFFE0,
    lift_line: 0x0F172A12,
    lift_shadow: 0x0F172A14,
    well: 0xFFFFFF57,
    well_line: 0x0F172A12,
    glass_top: 0xFCFDFFC2,
    glass_bottom: 0xFAFCFFAD,
    glass_line: 0x0F172A1F,
    glass_rim: 0xFFFFFFF5,
    glass_shadow: 0x0F172A24,
    glass_solid: 0xF4F7FCF2,
    bezel: 0x1D1D1F12,
    bezel_line: 0x1D1D1F1A,
    button: 0x1D1D1FFF,
    button_ink: 0xFFFFFFFF,
    signal: 0xD58A3CFF,
    signal_glow: 0xD58A3C21,
    signal_halo: 0xD58A3C33,
    alert: 0xD63B3BFF,
    alert_wash: 0xD63B3B1A,
};

pub const DARK: Theme = Theme {
    ink: 0xEDEDF0FF,
    ink2: 0xEDEDF0C2,
    ink3: 0xEDEDF085,
    ink4: 0xEDEDF033,
    hair: 0xEDEDF01A,
    fill: 0xEDEDF012,
    fill2: 0xEDEDF021,
    lift: 0xFFFFFF26,
    lift_line: 0xFFFFFF1A,
    lift_shadow: 0x00000042,
    well: 0xFFFFFF11,
    well_line: 0xFFFFFF12,
    glass_top: 0x3C3C40B3,
    glass_bottom: 0x2C2C2FAD,
    glass_line: 0x0000009E,
    glass_rim: 0xFFFFFF29,
    glass_shadow: 0x00000080,
    glass_solid: 0x202023F2,
    bezel: 0xFFFFFF17,
    bezel_line: 0xFFFFFF1A,
    button: 0xEDEDF0FF,
    button_ink: 0x1D1D1FFF,
    signal: 0xE3A05AFF,
    signal_glow: 0xE3A05A26,
    signal_halo: 0xE3A05A38,
    alert: 0xF06A6AFF,
    alert_wash: 0xF06A6A24,
};

impl Theme {
    pub fn of(dark: bool) -> &'static Theme {
        match dark {
            true => &DARK,
            false => &LIGHT,
        }
    }

    pub fn neutral_colors(&self) -> [u32; 22] {
        [
            self.ink,
            self.ink2,
            self.ink3,
            self.ink4,
            self.hair,
            self.fill,
            self.fill2,
            self.lift,
            self.lift_line,
            self.lift_shadow,
            self.well,
            self.well_line,
            self.glass_top,
            self.glass_bottom,
            self.glass_line,
            self.glass_rim,
            self.glass_shadow,
            self.glass_solid,
            self.bezel,
            self.bezel_line,
            self.button,
            self.button_ink,
        ]
    }

    pub fn warm_colors(&self) -> [u32; 3] {
        [self.signal, self.signal_glow, self.signal_halo]
    }

    pub fn alert_colors(&self) -> [u32; 2] {
        [self.alert, self.alert_wash]
    }
}

pub mod radius {
    pub const CELL: f32 = 10.;
    pub const PILL: f32 = 18.;
    pub const FIELD: f32 = 20.;
    pub const PEEK: f32 = 18.;
    pub const KEYCAP: f32 = 5.;
    pub const RIBBON: f32 = 22.;
    pub const NEED: f32 = 26.;
    pub const FRAME: f32 = 14.;
    pub const CARD: f32 = 16.;
    pub const RAIL: f32 = 22.;
    pub const SHEET: f32 = 24.;
    pub const BEZEL: f32 = 3.;
    pub const ICON: f32 = 4.5;
}

pub mod space {
    pub const RAIL_LEFT: f32 = 10.;
    pub const TOP: f32 = 10.;
    pub const PILL_PAD: f32 = 6.;
    pub const PILL_GAP: f32 = 8.;
    pub const FIELD_PAD: f32 = 16.;
    pub const DETACHED: f32 = 8.;
    pub const PEEK_INSET: f32 = 24.;
    pub const PEEK_BAR: f32 = 8.;
    pub const SHEET_INSET: f32 = 8.;
    pub const BEZEL_LEFT: f32 = 2.;
    pub const CELL_PAD: f32 = 9.;
    pub const CELL_GAP: f32 = 9.;
    pub const SHEET_PAD: f32 = 10.;
    pub const LIST_GAP: f32 = 2.;
    pub const GRID_GAP: f32 = 6.;
    pub const RAIL_PAD: f32 = 10.;
    pub const RAIL_SECTION: f32 = 15.;
    pub const SHEET_SECTION: f32 = 22.;
    pub const FOOT: f32 = 9.;
    pub const RIBBON_INSET: f32 = 10.;
    pub const RIBBON_LEFT: f32 = 14.;
    pub const RIBBON_RIGHT: f32 = 7.;
    pub const RIBBON_GAP: f32 = 9.;
    pub const NEED_LEFT: f32 = 20.;
    pub const NEED_RIGHT: f32 = 9.;
    pub const NEED_GAP: f32 = 14.;
    pub const BUTTON_PAD: f32 = 12.;
    pub const GHOST_PAD: f32 = 4.;
    pub const STRONG_PAD: f32 = 16.;
    pub const FRAME_INSET: f32 = 5.;
    pub const CARD_PAD: f32 = 12.;
}

pub mod size {
    pub const RAIL: f32 = 44.;
    pub const RAIL_HEAD: f32 = 28.;
    pub const PILL: f32 = 36.;
    pub const FIELD: f32 = 52.;
    pub const FIELD_WIDTH: f32 = 640.;
    pub const COMPOSER: f32 = 30.;
    pub const KEYCAP: f32 = 20.;
    pub const FOOT_ICON: f32 = 28.;
    pub const SCRUBBER: f32 = 4.;
    pub const TRAY_ROWS: usize = 6;
    pub const BADGE: f32 = 18.;
    pub const STATUS_DOT: f32 = 6.;
    pub const BEZEL: f32 = 6.;
    pub const SHEET: f32 = 284.;
    pub const CELL: f32 = 34.;
    pub const ICON: f32 = 16.;
    pub const RAIL_ICON: f32 = 15.;
    pub const RAIL_TAB_WIDTH: f32 = 32.;
    pub const RAIL_TAB_HEIGHT: f32 = 30.;
    pub const SPACE_HEADER: f32 = 46.;
    pub const BEZEL_TICK: f32 = 4.;
    pub const SHADOW_ROOM: f32 = 12.;
    pub const RIBBON: f32 = 44.;
    pub const NEED: f32 = 60.;
    pub const BUTTON: f32 = 30.;
    pub const STRONG_BUTTON: f32 = 34.;
    pub const NEED_DOT: f32 = 8.;
    pub const NEED_HALO: f32 = 3.5;
    pub const FRAME_LINE: f32 = 1.5;
    pub const FRAME_GLOW: f32 = 6.;
    pub const SEAM: f32 = 1.;
    pub const LOG_LINES: usize = 12;
}

pub mod text {
    pub const LABEL: f32 = 13.;
    pub const FIELD: f32 = 17.;
    pub const BADGE: f32 = 9.5;
    pub const CUE: f32 = 12.;
    pub const SPACE: f32 = 15.;
    pub const MONOGRAM: f32 = 10.;
    pub const RIBBON: f32 = 12.5;
    pub const NEED_TITLE: f32 = 13.5;
}

pub mod motion {
    use super::Duration;

    pub const DWELL: Duration = Duration::from_millis(120);
    pub const CORRIDOR: Duration = Duration::from_millis(400);
    pub const SPLIT_DWELL: Duration = Duration::from_millis(120);
    pub const FADE: Duration = Duration::from_millis(220);
    pub const MORPH: Duration = Duration::from_millis(420);
    pub const EASE: (f32, f32, f32, f32) = (0.32, 0.72, 0., 1.);
    pub const APPROACH: f32 = 80.;
    pub const LEAVE: f32 = 140.;

    pub fn ease(t: f32) -> f32 {
        let (x1, y1, x2, y2) = EASE;
        let t = t.clamp(0., 1.);
        let curve = |a: f32, b: f32, s: f32| {
            let u = 1. - s;
            3. * u * u * s * a + 3. * u * s * s * b + s * s * s
        };
        let slope = |a: f32, b: f32, s: f32| {
            let u = 1. - s;
            3. * u * u * a + 6. * u * s * (b - a) + 3. * s * s * (1. - b)
        };
        let mut s = t;
        for _ in 0..8 {
            let dx = slope(x1, x2, s);
            if dx.abs() < 1e-6 {
                break;
            }
            s = (s - (curve(x1, x2, s) - t) / dx).clamp(0., 1.);
        }
        let (mut low, mut high) = (0f32, 1f32);
        while (curve(x1, x2, s) - t).abs() > 1e-5 && high - low > 1e-6 {
            match curve(x1, x2, s) < t {
                true => low = s,
                false => high = s,
            }
            s = (low + high) / 2.;
        }
        curve(y1, y2, s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn channels(color: u32) -> (u8, u8, u8, u8) {
        let [r, g, b, a] = color.to_be_bytes();
        (r, g, b, a)
    }

    fn luminance(color: u32) -> f32 {
        let (r, g, b, _) = channels(color);
        0.2126 * f32::from(r) + 0.7152 * f32::from(g) + 0.0722 * f32::from(b)
    }

    #[test]
    fn every_glass_and_ink_color_is_neutral_with_no_warm_cast() {
        for theme in [&LIGHT, &DARK] {
            for color in theme.neutral_colors() {
                let (r, g, b, _) = channels(color);
                assert!(r <= b, "{color:08X} is warmer than it is blue");
                assert!(u16::from(r) <= u16::from(g) + 1, "{color:08X} leans red");
                assert!(
                    i16::from(b) - i16::from(r) <= 40,
                    "{color:08X} is tinted, not neutral"
                );
            }
        }
    }

    #[test]
    fn the_amber_signal_is_the_one_warm_color() {
        for theme in [&LIGHT, &DARK] {
            let (r, g, b, a) = channels(theme.signal);
            assert!(r > g && g > b && a == 0xFF);
            for warm in theme.warm_colors() {
                assert_eq!(warm >> 8, theme.signal >> 8, "{warm:08X} isn't the signal");
                assert!(!theme.neutral_colors().contains(&warm));
            }
            let (glow, halo) = (channels(theme.signal_glow).3, channels(theme.signal_halo).3);
            assert!(
                glow < halo && halo < 0x40,
                "the hairline's wash outshouts it"
            );
        }
    }

    #[test]
    fn the_red_alert_is_kept_apart_from_the_amber_and_the_glass() {
        for theme in [&LIGHT, &DARK] {
            let (r, g, b, a) = channels(theme.alert);
            assert!(
                r > g + 0x60 && g.abs_diff(b) <= 4 && a == 0xFF,
                "{:08X}",
                theme.alert
            );
            assert_eq!(theme.alert_wash >> 8, theme.alert >> 8);
            for alert in theme.alert_colors() {
                assert!(!theme.warm_colors().contains(&alert));
                assert!(!theme.neutral_colors().contains(&alert));
            }
        }
    }

    #[test]
    fn solid_surfaces_never_ask_for_glass() {
        assert!(SurfaceStyle::Glass.translucent(true));
        assert!(!SurfaceStyle::Glass.translucent(false), "no host, no glass");
        assert!(!SurfaceStyle::Solid.translucent(true));
        assert_eq!(SurfaceStyle::default(), SurfaceStyle::Glass);
    }

    #[test]
    fn ink_steps_fade_in_order_and_keep_one_hue() {
        for theme in [&LIGHT, &DARK] {
            let alphas: Vec<u8> = [theme.ink, theme.ink2, theme.ink3, theme.ink4]
                .iter()
                .map(|&color| channels(color).3)
                .collect();
            assert!(
                alphas.windows(2).all(|pair| pair[0] > pair[1]),
                "{alphas:?}"
            );
            let hue = theme.ink >> 8;
            for step in [theme.ink2, theme.ink3, theme.ink4] {
                assert_eq!(step >> 8, hue);
            }
        }
    }

    #[test]
    fn light_ink_is_dark_on_bright_glass_and_dark_ink_is_light_on_deep_glass() {
        assert!(luminance(LIGHT.ink) < 40. && luminance(LIGHT.glass_solid) > 230.);
        assert!(luminance(DARK.ink) > 220. && luminance(DARK.glass_solid) < 50.);
    }

    #[test]
    fn glass_is_translucent_while_its_fallback_is_near_solid() {
        for theme in [&LIGHT, &DARK] {
            for tint in [theme.glass_top, theme.glass_bottom] {
                let alpha = channels(tint).3;
                assert!((0x80..0xD0).contains(&alpha), "{tint:08X}");
            }
            assert!(channels(theme.glass_solid).3 >= 0xF0);
        }
    }

    #[test]
    fn geometry_tokens_match_the_blueprint() {
        assert_eq!(
            (size::RAIL, size::BEZEL, size::SHEET, size::CELL),
            (44., 6., 284., 34.)
        );
        assert_eq!((radius::CELL, size::ICON, text::LABEL), (10., 16., 13.));
        assert_eq!(radius::RAIL, size::RAIL / 2.);
        assert_eq!(radius::BEZEL, size::BEZEL / 2.);
        const { assert!(motion::APPROACH < motion::LEAVE) };
    }

    #[test]
    fn the_ease_starts_and_ends_at_rest_and_never_turns_back() {
        assert_eq!(motion::ease(0.), 0.);
        assert!((motion::ease(1.) - 1.).abs() < 1e-4);
        let samples: Vec<f32> = (0..=100)
            .map(|step| motion::ease(step as f32 / 100.))
            .collect();
        assert!(samples.windows(2).all(|pair| pair[1] >= pair[0] - 1e-5));
        assert!(
            motion::ease(0.25) > 0.6,
            "the curve front-loads like the blueprint's"
        );
    }
}
