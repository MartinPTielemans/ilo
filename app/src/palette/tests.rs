use super::*;
use crate::space_transparency::{START, of_level};
use crate::theme::Appearance;
use crate::tokens::palette::{LIGHT_SPACE_TINT, LIGHT_TINT, SPACE_TINT, TINT};
use crate::tokens::space_transparency::{HOVERED_TITLE, HOVERED_TITLE_PAST};

fn theme(
    count: usize,
    grain: f32,
    appearance: &str,
    hue: f32,
    saturation: f32,
    lightness: f32,
    intensity: f32,
) -> Theme {
    let angle = hue.to_radians();
    let at = Theme::at(lightness * angle.cos(), lightness * angle.sin());
    let appearance = *Appearance::ALL
        .iter()
        .find(|a| a.name() == appearance)
        .unwrap();
    Theme {
        saturation,
        count,
        intensity,
        grain,
        appearance,
        ..at
    }
}

fn hex(color: Rgba) -> u32 {
    theme::packed(color)
}

fn fine_window(palette: &Palette) -> Vec<Rgba> {
    palette.window().to_vec()
}

fn failures(theme: Option<&Theme>, tone: Tone) -> Vec<String> {
    let palette = Palette::of(theme, tone);
    let window = fine_window(&palette);
    failures_over(theme, &palette, &window, gray_text(transparency()))
}

fn failures_over(
    theme: Option<&Theme>,
    palette: &Palette,
    window: &[Rgba],
    gray: f32,
) -> Vec<String> {
    let tone = palette.tone;
    let grain = theme.map_or(0., |theme| theme.grain);
    let ink = palette.ink;
    let grained: Vec<Rgba> = window
        .iter()
        .map(|&at| over(at, ink, GRAIN_SHIFT * grain))
        .collect();
    let plated =
        |plate: f32| -> Vec<Rgba> { window.iter().map(|&at| over(at, ink, plate)).collect() };
    let laid = |plate: Hsla| -> Vec<Rgba> {
        let plate = Rgba::from(plate);
        window.iter().map(|&at| over(at, plate, plate.a)).collect()
    };
    let mut failed = Vec::new();
    let mut check = |name: &str, worst: f32, minimum: f32| {
        if worst < minimum - 1e-4 {
            failed.push(format!("{name} {worst:.2} < {minimum}"));
        }
    };
    let on = |color: Hsla, grounds: &[Rgba]| {
        let color = Rgba::from(color);
        grounds
            .iter()
            .map(|&at| contrast(over(at, color, color.a), at))
            .fold(f32::MAX, f32::min)
    };
    let selected = Rgba::from(palette.selected(0.));
    let selected: Vec<Rgba> = window
        .iter()
        .map(|&at| over(at, selected, selected.a))
        .collect();
    check("selected title", on(palette.text(1.), &selected), TEXT);
    for (name, hover) in [("shown title", 0.), ("hovered shown title", 1.)] {
        let shown = Rgba::from(palette.shown(hover));
        let shown: Vec<Rgba> = window.iter().map(|&at| over(at, shown, shown.a)).collect();
        check(name, on(palette.text(1.), &shown), TEXT);
    }
    check("unselected title", on(palette.text(0.78), &grained), TEXT);
    let under_the_pointer = match (tone, theme) {
        (Tone::Light, _) => TEXT,
        (Tone::Dark, Some(_)) => 3.6,
        (Tone::Dark, None) if palette.glass > HOVERED_TITLE_PAST => HOVERED_TITLE,
        (Tone::Dark, None) => TEXT,
    };
    check(
        "title on hovered plate",
        on(palette.text(0.78), &laid(palette.hovered_row())),
        under_the_pointer,
    );
    check(
        "URL host on field",
        on(
            palette.text(0.62),
            &laid(palette.ground_plate(Ground::Field, FIELD_PLATE)),
        ),
        TEXT,
    );
    for name in ["Space name", "New Tab", "Clear", "secondary"] {
        check(name, on(palette.text(0.62), &grained), TEXT);
    }
    check("nav glyph", on(palette.glyph(0.6), &grained), GLYPH);
    check("New Tab +", on(palette.glyph(0.45), &grained), GLYPH);
    check("Space dot", on(palette.glyph(0.6), &grained), GLYPH);
    check("other Space dot", on(palette.glyph(0.35), &grained), GLYPH);
    let accent = palette.accent;
    let against = |grounds: &[Rgba]| {
        grounds
            .iter()
            .map(|&at| contrast(accent, at))
            .fold(f32::MAX, f32::min)
    };
    check("focus ring, New Space circle", against(window), GLYPH);
    check(
        "label on accent",
        contrast(palette.accent_label, accent),
        TEXT,
    );
    check(
        "selected row vs command bar",
        contrast(accent, palette.overlay),
        GLYPH,
    );
    check(
        "dialog action vs dialog",
        contrast(accent, palette.dialog),
        GLYPH,
    );
    check(
        "Library section glyph",
        against(&plated(SECTION_PLATE)),
        GLYPH,
    );
    let plate = Rgba::from(palette.selected(0.));
    let shown_section: Vec<Rgba> = window.iter().map(|&at| over(at, plate, plate.a)).collect();
    check(
        "shown Library section",
        on(palette.text(TEXT_PRIMARY), &shown_section),
        TEXT,
    );
    check(
        "shown Library section count",
        on(palette.text(palette.secondary()), &shown_section),
        gray,
    );
    let targets: Vec<Rgba> = plated(TARGET_PLATE)
        .iter()
        .map(|&at| over(at, accent, TARGET_ACCENT))
        .collect();
    check("split target dashes", against(&targets), GLYPH);
    check("overlay text", contrast(ink, palette.overlay), TEXT);
    check("dialog text", contrast(ink, palette.dialog), TEXT);
    let cards: Vec<Rgba> = window
        .iter()
        .map(|&at| over(at, palette.card, palette.card.a))
        .collect();
    let white = Hsla::from(WHITE);
    check(
        "picker hint",
        on(white.opacity(rgba(CARD_HINT).a), &cards),
        TEXT,
    );
    let segments: Vec<Rgba> = cards
        .iter()
        .map(|&at| over(at, WHITE, rgba(CARD_SEGMENTS).a))
        .collect();
    let label = segments
        .iter()
        .map(|&at| contrast(rgb(CARD_LABEL), at))
        .fold(f32::MAX, f32::min);
    check("picker segment label", label, TEXT);
    let card = palette.window().to_vec();
    check(
        "card split segment title",
        on(palette.text(0.78), &card),
        TEXT,
    );
    let overlay = palette.overlay;
    let on_overlay = |plates: &[f32]| -> Vec<Rgba> {
        plates
            .iter()
            .map(|&plate| over(overlay, ink, plate))
            .collect()
    };
    let picker = Palette::of(theme, Tone::Dark);
    let on_card = |plates: &[f32]| -> Vec<Rgba> {
        cards
            .iter()
            .flat_map(|&at| plates.iter().map(move |&plate| over(at, picker.ink, plate)))
            .collect()
    };
    {
        use crate::tokens::theme_picker::*;
        let chosen = on_card(&[APPEARANCE_CHOSEN]);
        check(
            "picker appearance",
            on(picker.on_overlay_glyph(APPEARANCE_COLOR), &chosen),
            GLYPH,
        );
        let field = on_card(&[FIELD_FILL]);
        check(
            "picker handle ring",
            on(Hsla::from(picker.ink), &field),
            GLYPH,
        );
        let track = on_card(&[TRACK_FILL]);
        check("picker wave", on(picker.plate(WAVE_ON), &track), GLYPH);
        check("picker knob", on(Hsla::from(picker.ink), &track), GLYPH);
        check(
            "picker swept dot",
            on(picker.plate(DIAL_SWEPT), &cards),
            GLYPH,
        );
    }
    {
        use crate::tokens::site_controls::*;
        for (name, alpha) in [("text", TEXT), ("state", SECONDARY)] {
            check(
                &format!("site controls {name}"),
                on(palette.on_overlay(alpha), &[overlay]),
                super::TEXT,
            );
        }
        check(
            "site controls off glyph",
            on(palette.on_overlay_glyph(ITEM_GLYPH_OFF), &[overlay]),
            GLYPH,
        );
        check("site controls on line glyph", against(&[overlay]), GLYPH);
        let tinted: Vec<Rgba> = on_overlay(&[TILE_TOP, TILE_BOTTOM])
            .iter()
            .map(|&at| over(at, accent, crate::tokens::site_controls::TINT))
            .collect();
        check("site controls on switch glyph", against(&tinted), GLYPH);
    }
    for (name, content, minimum, on_states) in states(palette, window, gray) {
        check(
            &format!("{name}, every state"),
            on(content, &on_states),
            minimum,
        );
    }
    let swatch = match theme {
        Some(theme) => Window::of(theme, tone, palette.glass).swatch(),
        None => vec![tone.ink()],
    };
    let edge = match Palette::swatch_ring_on(theme, window) {
        Some(ring) => window
            .iter()
            .map(|&at| contrast(ring, at))
            .fold(f32::MAX, f32::min),
        None => {
            let each = swatch
                .iter()
                .flat_map(|&c| window.iter().map(move |&at| contrast(c, at)));
            each.fold(f32::MAX, f32::min)
        }
    };
    check("Space swatch edge", edge, GLYPH);
    failed
}

fn states(palette: &Palette, window: &[Rgba], gray: f32) -> Vec<(String, Hsla, f32, Vec<Rgba>)> {
    use crate::tokens::{command_bar, dialog, offer, shell, site_controls, toast};
    const PRESSABLE: [f32; 2] = [STATE_PRESSED, STATE_HOVERED];
    let ink = palette.ink;
    let lay = |grounds: &[Rgba], rest: f32, states: &[f32]| -> Vec<Rgba> {
        let alphas: Vec<f32> = states
            .iter()
            .map(|&state| state_alpha(rest, state))
            .collect();
        grounds
            .iter()
            .flat_map(|&at| alphas.iter().map(move |&alpha| over(at, ink, alpha)))
            .collect()
    };
    let lay_on = |ground: Ground, grounds: &[Rgba], rest: f32, states: &[f32]| -> Vec<Rgba> {
        let plates: Vec<Rgba> = states
            .iter()
            .map(|&state| Rgba::from(palette.ground_state(ground, rest, state)))
            .collect();
        grounds
            .iter()
            .flat_map(|&at| plates.iter().map(move |&plate| over(at, plate, plate.a)))
            .collect()
    };
    let paper = rgb(PAPER);
    let lay_dark = |fill: Rgba, rest: f32, states: &[f32]| -> Vec<Rgba> {
        states
            .iter()
            .map(|&state| over(fill, paper, state_alpha(rest, state)))
            .collect()
    };
    let white = |alpha: f32| Hsla::from(WHITE).opacity(alpha);
    let (overlay, dialog) = (vec![palette.overlay], vec![palette.dialog]);
    let mut states = vec![
        (
            "Library section label",
            palette.text(TEXT_PRIMARY),
            TEXT,
            lay_on(Ground::Library, window, 0., &PRESSABLE),
        ),
        (
            "Library section count",
            palette.text(palette.secondary()),
            gray,
            lay_on(Ground::Library, window, 0., &PRESSABLE),
        ),
        (
            "Library section glyph",
            palette.glyph(shell::library::SECTION_GLYPH_UNSELECTED),
            GLYPH,
            lay_on(Ground::Library, window, 0., &PRESSABLE),
        ),
        (
            "Library row title",
            palette.text(shell::UNSELECTED_TITLE),
            TEXT,
            lay_on(Ground::Library, window, 0., &PRESSABLE),
        ),
        (
            "Library row detail",
            palette.gray(shell::SECONDARY),
            gray,
            lay_on(Ground::Library, window, 0., &PRESSABLE),
        ),
        (
            "Library card name",
            palette.text(shell::UNSELECTED_TITLE),
            TEXT,
            lay_on(Ground::Library, window, 0., &[STATE_HOVERED]),
        ),
        (
            "Library and side panel buttons",
            palette.glyph(shell::NAV),
            GLYPH,
            lay(window, 0., &PRESSABLE),
        ),
        (
            "URL field host",
            palette.text(shell::SECONDARY),
            TEXT,
            lay_on(Ground::Field, window, FIELD_PLATE, &[STATE_HOVERED]),
        ),
        (
            "URL field placeholder",
            palette.gray(shell::header::URL_PLACEHOLDER),
            gray,
            lay_on(Ground::Field, window, FIELD_PLATE, &[STATE_HOVERED]),
        ),
        (
            "question card button",
            palette.text(shell::TITLE),
            TEXT,
            lay_on(Ground::Field, window, FIELD_PLATE, &PRESSABLE),
        ),
        (
            "offer button",
            palette.text(offer::TITLE),
            TEXT,
            lay_on(Ground::Offer, window, offer::PLATE, &PRESSABLE),
        ),
        (
            "offer chevron",
            palette.glyph(offer::DETAIL),
            GLYPH,
            lay(window, 0., &PRESSABLE),
        ),
        (
            "toast chip key",
            palette.text(toast::KEY_COLOR),
            TEXT,
            lay_on(Ground::Chip, window, toast::CHIP_FILL, &PRESSABLE),
        ),
        (
            "page chip key",
            palette.text(shell::conversation::CHIP_KEY),
            TEXT,
            lay_on(Ground::Chip, window, toast::CHIP_FILL, &PRESSABLE),
        ),
        (
            "command bar row",
            palette.on_overlay(command_bar::DIM),
            TEXT,
            lay(&overlay, 0., &[command_bar::HOVERED]),
        ),
        (
            "command bar row glyph",
            palette.on_overlay_glyph(command_bar::ROW_GLYPH),
            GLYPH,
            lay(&overlay, 0., &[command_bar::HOVERED]),
        ),
        (
            "dialog Cancel",
            palette.on_overlay(dialog::CANCEL_TEXT),
            TEXT,
            lay(
                &dialog,
                0.,
                &[
                    dialog::CANCEL_HOVERED,
                    state_alpha(dialog::CANCEL_FILL, STATE_PRESSED),
                ],
            ),
        ),
        (
            "site controls tile",
            palette.on_overlay_glyph(site_controls::TEXT),
            GLYPH,
            lay(&overlay, site_controls::TILE_TOP, &PRESSABLE),
        ),
        (
            "site controls lock",
            palette.on_overlay(site_controls::TEXT),
            TEXT,
            lay(&overlay, site_controls::PLATE, &PRESSABLE),
        ),
        (
            "site controls …",
            palette.on_overlay_glyph(site_controls::TEXT),
            GLYPH,
            lay(&overlay, site_controls::MORE_FILL, &PRESSABLE),
        ),
        (
            "theme picker appearance",
            palette.on_overlay_glyph(crate::tokens::theme_picker::APPEARANCE_COLOR),
            GLYPH,
            lay(
                &overlay,
                0.,
                &[crate::tokens::theme_picker::APPEARANCE_CHOSEN],
            ),
        ),
    ];
    use crate::tokens::{find_bar, icon_picker};
    let cards: Vec<Rgba> = window
        .iter()
        .map(|&at| over(at, palette.card, palette.card.a))
        .collect();
    let track: Vec<Rgba> = cards
        .iter()
        .map(|&at| over(at, WHITE, rgba(CARD_SEGMENTS).a))
        .collect();
    let label = Hsla::from(rgb(icon_picker::LABEL));
    let chosen = Rgba::from(gpui::rgba(icon_picker::CHOSEN)).a;
    states.extend([
        (
            "find bar button",
            white(Rgba::from(gpui::rgba(find_bar::GLYPH_COLOR)).a),
            GLYPH,
            lay_dark(rgb(find_bar::FILL), 0., &PRESSABLE),
        ),
        (
            "icon picker segment",
            label,
            TEXT,
            track
                .iter()
                .flat_map(|&at| PRESSABLE.map(|state| over(at, rgb(INK), state)))
                .collect(),
        ),
        (
            "icon picker glyph",
            label,
            GLYPH,
            cards
                .iter()
                .flat_map(|&at| lay_dark(at, 0., &[STATE_PRESSED, STATE_HOVERED, chosen]))
                .collect(),
        ),
    ]);
    states
        .into_iter()
        .map(|(name, content, minimum, grounds)| (name.to_string(), content, minimum, grounds))
        .collect()
}

fn grid(hues: &[f32], saturations: &[f32], lightnesses: &[f32], intensities: &[f32]) -> Vec<Theme> {
    let mut themes = Vec::new();
    for count in 1..=3 {
        for &grain in &[0., 1.] {
            for appearance in Appearance::ALL {
                for &hue in hues {
                    for &saturation in saturations {
                        for &lightness in lightnesses {
                            for &intensity in intensities {
                                let theme = theme(
                                    count,
                                    grain,
                                    appearance.name(),
                                    hue,
                                    saturation,
                                    lightness,
                                    intensity,
                                );
                                themes.push(theme);
                            }
                        }
                    }
                }
            }
        }
    }
    themes
}

fn sweep(themes: &[Theme]) -> Vec<String> {
    themes
        .iter()
        .flat_map(|theme| [Tone::Dark, Tone::Light].map(|tone| (theme, tone)))
        .filter_map(|(theme, tone)| {
            let failed = failures(Some(theme), tone);
            (!failed.is_empty())
                .then(|| format!("{} {tone:?}: {}", theme.to_text(), failed.join(", ")))
        })
        .collect()
}

#[test]
fn no_theme_is_the_measured_window_and_the_texts_ink_with_ink() {
    let palette = Palette::of(None, Tone::Dark);
    assert_eq!((palette.tint.a, palette.layer_alpha), (TINT, 0.));
    assert_eq!(palette.accent, palette.ink);
    assert_eq!(hex(palette.accent_label), INK);
    assert!(contrast(palette.accent_label, palette.accent) >= TEXT);
    for level in Transparency::ALL {
        set_transparency(level);
        let palette = Palette::of(None, Tone::Dark);
        assert_eq!(
            (palette.tint.a, palette.layer_alpha),
            (level.tint(true), 0.),
            "{level:?}: the window is never shaded"
        );
        assert_eq!(
            failures(None, Tone::Dark),
            Vec::<String>::new(),
            "{level:?}"
        );
    }
}

#[test]
fn a_light_window_is_white_over_the_material_with_ink() {
    let palette = Palette::of(None, Tone::Light);
    assert_eq!(
        (palette.tint, palette.layer_alpha),
        (
            Rgba {
                a: LIGHT_TINT,
                ..WHITE
            },
            0.
        )
    );
    assert_eq!(hex(palette.ink), INK);
    assert!(luminance(palette.accent) < luminance(Palette::of(None, Tone::Dark).accent));
    for level in Transparency::ALL {
        set_transparency(level);
        assert_eq!(
            failures(None, Tone::Light),
            Vec::<String>::new(),
            "{level:?}"
        );
    }
    set_transparency(Transparency::Standard);
    let violet = Palette::of(Some(&Theme::of_color(0x5a2a9a)), Tone::Light);
    assert_eq!(
        (violet.tint, violet.layer_alpha),
        (palette.tint, LIGHT_SPACE_TINT)
    );
}

#[test]
fn a_theme_only_fades_where_the_ink_needs_it() {
    let none = Palette::of(None, Tone::Dark);
    let black = Palette::of(Some(&Theme::at(0., 0.)), Tone::Dark);
    assert_eq!(
        (black.tint, black.underlay, black.layer_alpha),
        (none.tint, none.underlay, SPACE_TINT)
    );
    let violet = Palette::of(Some(&Theme::of_color(0x5a2a9a)), Tone::Dark);
    assert_eq!((violet.tint, violet.layer_alpha), (none.tint, SPACE_TINT));
    let pale = Theme::of_color(0xf0eae5);
    let palette = Palette::of(Some(&pale), Tone::Dark);
    let window = Window::of(&pale, Tone::Dark, START);
    assert_eq!(palette.tint, none.tint, "the pale theme shades the window");
    assert_eq!(palette.layer_alpha, window.alpha, "the pale theme is faded");
    let paper = rgb(PAPER);
    let reads = window.samples(palette.layer_alpha).iter().all(|&at| {
        contrast(paper, over(at, paper, GRAIN_SHIFT * pale.grain)) >= TEXT + BETWEEN
            && contrast(Tone::Dark.end(), at) >= GLYPH + BETWEEN
    });
    assert!(reads, "Paper doesn't read on the pale tint");
}

#[test]
fn a_themed_window_is_the_glass_of_one_without_under_its_tint() {
    let themes = grid(
        &[0., 60., 120., 180., 240., 300.],
        &[0., 0.4, 1.],
        &[0., 0.2, 0.45, 0.6, 0.8, 1.],
        &[0., crate::theme::DEFAULT_INTENSITY, 1.],
    );
    for level in Transparency::ALL {
        set_transparency(level);
        for tone in [Tone::Dark, Tone::Light] {
            let none = Palette::of(None, tone);
            for theme in &themes {
                let palette = Palette::of(Some(theme), tone);
                assert_eq!(
                    (palette.tint, palette.underlay),
                    (none.tint, none.underlay),
                    "{level:?} {tone:?} {}",
                    theme.to_text()
                );
                let main = rgb(theme.main_color());
                assert_eq!(
                    palette.window(),
                    none.window()
                        .map(|ground| over(ground, main, palette.layer_alpha)),
                    "{level:?} {tone:?} {}",
                    theme.to_text()
                );
            }
        }
    }
    set_transparency(Transparency::Standard);
}

#[test]
fn the_pickers_card_and_captures_menu_read() {
    let black = Palette::of(Some(&Theme::at(0., 0.)), Tone::Dark);
    assert_eq!(
        (hex(black.card), black.card.a),
        (0x303036, 0.92156863),
        "the floating fill over the black Space"
    );
    let none = Palette::of(None, Tone::Dark).card;
    assert_eq!(
        (hex(none), none.a),
        (0x303036, 0.92156863),
        "the floating fill with no theme"
    );
    let lay = |at: Rgba, colour: u32| over(at, rgb(colour >> 8), (colour & 0xff) as f32 / 255.);
    for light in [false, true] {
        let menu = crate::menu::Look {
            light,
            ..crate::menu::Look::dark()
        }
        .palette();
        let panel = rgb(menu.fill >> 8);
        let field = lay(panel, menu.line);
        assert!(
            contrast(lay(panel, menu.secondary), panel) >= GLYPH,
            "glyphs, light {light}"
        );
        assert!(
            contrast(lay(field, menu.label), field) >= TEXT,
            "Send To…, light {light}"
        );
    }
}

#[test]
fn the_selected_library_section_glyph_reads_without_moving_the_accent() {
    use crate::tokens::shell::library::{COLUMN, LIBRARY_PLATE};
    let none = Palette::of(None, Tone::Dark);
    let selected: Vec<Rgba> = (none.window_samples(None).iter())
        .map(|&at| over(over(at, none.ink, COLUMN), none.ink, LIBRARY_PLATE))
        .collect();
    let worst = |c: Rgba| {
        selected
            .iter()
            .map(|&at| contrast(c, at))
            .fold(f32::MAX, f32::min)
    };
    assert_eq!(none.accent, none.ink);
    assert!(
        worst(none.accent) >= GLYPH + BETWEEN,
        "the ink doesn't read there: {:.2}",
        worst(none.accent)
    );
    assert_eq!(none.section_glyph, none.accent);
    let violet = Palette::of(Some(&Theme::of_color(0x5a2a9a)), Tone::Dark);
    assert_eq!(violet.section_glyph, violet.accent);
}

#[test]
fn the_shown_spaces_icon_reads_on_the_footer_light_and_dark() {
    let themes = grid(
        &[0., 45., 90., 135., 180., 225., 270., 315.],
        &[0., 0.4, 1.],
        &[0., 0.3, 0.6, 1.],
        &[0., 1.],
    );
    let mut worst = (f32::MAX, String::new());
    for theme in themes
        .iter()
        .filter(|theme| theme.appearance != Appearance::Automatic)
    {
        let tone = if theme.appearance == Appearance::Light {
            Tone::Light
        } else {
            Tone::Dark
        };
        let palette = Palette::of(Some(theme), tone);
        let footer = fine_window(&palette);
        for at in footer
            .into_iter()
            .map(|at| over(at, palette.ink, GRAIN_SHIFT * theme.grain))
        {
            let ratio = contrast(palette.accent, at);
            if ratio < worst.0 {
                worst = (ratio, theme.to_text());
            }
        }
    }
    assert!(worst.0 >= GLYPH, "{:.2} on {}", worst.0, worst.1);
    let none = Palette::of(None, Tone::Dark);
    assert!(
        none.window_samples(None)
            .iter()
            .all(|&at| contrast(none.ink, at) >= GLYPH)
    );
}

#[test]
fn the_design_sweeps_worst_themes_pass() {
    let worst = [
        (3, 0., "dark", 340., 1., 0.5, 0.4),
        (3, 0., "dark", 340., 0.75, 0.9, 0.7),
        (1, 0., "automatic", 0., 0.05, 0.65, 0.9),
        (1, 0., "light", 350., 0.35, 0.4, 0.8),
        (3, 0., "automatic", 110., 0.05, 0.55, 1.),
        (3, 0., "automatic", 330., 1., 0.55, 0.4),
        (2, 1., "automatic", 60., 0.05, 0.35, 0.8),
        (2, 1., "automatic", 110., 0.1, 0.75, 0.5),
        (3, 1., "dark", 200., 0.2, 0.75, 0.2),
        (1, 1., "light", 320., 0.2, 0.5, 0.4),
        (1, 0., "light", 80., 0.35, 0.35, 0.9),
        (1, 0., "automatic", 90., 0.1, 0.15, 0.),
        (1, 0., "automatic", 280., 1., 0.95, 1.),
        (2, 0., "automatic", 270., 0.1, 0.15, 0.9),
        (2, 0., "dark", 300., 1., 0.45, 0.),
        (3, 1., "automatic", 180., 1., 0.95, 1.),
        (3, 1., "automatic", 300., 1., 0.95, 1.),
        (3, 1., "automatic", 60., 1., 0.95, 1.),
        (3, 0., "automatic", 270., 1., 0.15, 0.2),
        (1, 0., "automatic", 60., 1., 0.55, 0.),
        (1, 0., "automatic", 60., 1., 0.5, 0.),
        (1, 0., "automatic", 180., 0.05, 0.1, 0.),
        (1, 0., "automatic", 30., 0.5, 0.1, 0.),
        (2, 0., "automatic", 300., 0.35, 0.15, 0.3),
        (2, 0., "automatic", 90., 0.2, 0.15, 0.7),
    ];
    let themes: Vec<Theme> = worst
        .iter()
        .map(|&(n, g, app, hue, s, l, i)| theme(n, g, app, hue, s, l, i))
        .collect();
    let mut themes = themes;
    for color in [
        0xf0eae5, 0xe59eba, 0x9e749b, 0xe1676f, 0xef8c63, 0xf2d46c, 0x73e49b, 0x7eb6d5, 0x656786,
    ] {
        themes.push(Theme::of_color(color));
    }
    for color in [0x000000, 0xffffff, 0x808080, 0x00ff6a, 0xffff00, 0x0000ff] {
        themes.push(Theme::of_color(color));
    }
    assert_eq!(sweep(&themes), Vec::<String>::new());
}

#[test]
fn every_theme_of_a_coarse_sweep_reads() {
    let themes = grid(
        &[0., 60., 120., 180., 240., 300.],
        &[0., 0.4, 1.],
        &[0., 0.2, 0.45, 0.6, 0.8, 1.],
        &[0., crate::theme::DEFAULT_INTENSITY, 1.],
    );
    assert_eq!(sweep(&themes), Vec::<String>::new());
}

#[test]
fn a_pressed_accent_goes_darker_than_hovered() {
    let themes = grid(
        &[0., 60., 120., 180., 240., 300.],
        &[0.4, 1.],
        &[0.2, 0.45, 0.8],
        &[0.5],
    );
    let tones = [Tone::Dark, Tone::Light];
    for (theme, tone) in themes
        .iter()
        .flat_map(|theme| tones.map(|tone| (Some(theme), tone)))
    {
        let palette = Palette::of(theme, tone);
        let [hovered, _, _] = crate::theme::oklab(palette.accent_hovered().to_rgb());
        let [pressed, _, _] = crate::theme::oklab(palette.accent_pressed().to_rgb());
        assert!(pressed < hovered, "{theme:?} {tone:?}");
    }
}

#[test]
fn a_hovered_accent_goes_darker() {
    let themes = grid(
        &[0., 60., 120., 180., 240., 300.],
        &[0.4, 1.],
        &[0.2, 0.45, 0.8],
        &[0.5],
    );
    let tones = [Tone::Dark, Tone::Light];
    for (theme, tone) in themes
        .iter()
        .flat_map(|theme| tones.map(|tone| (Some(theme), tone)))
    {
        let palette = Palette::of(theme, tone);
        let hovered = palette.accent_hovered().to_rgb();
        for (rest, hovered) in [
            (palette.accent.r, hovered.r),
            (palette.accent.g, hovered.g),
            (palette.accent.b, hovered.b),
        ] {
            assert!((hovered - rest * 0.9).abs() < 0.005, "{theme:?} {tone:?}");
        }
    }
}

#[test]
fn an_ink_button_goes_toward_its_label_under_the_pointer() {
    use crate::tokens::palette::{INK_HOVER_MIX, INK_PRESSED_MIX};
    for tone in [Tone::Dark, Tone::Light] {
        for level in Transparency::ALL {
            set_transparency(level);
            let palette = Palette::of(None, tone);
            let (rest, label) = (palette.accent, palette.accent_label);
            let hovered = palette.accent_hovered().to_rgb();
            let pressed = palette.accent_pressed().to_rgb();
            let said = format!("{tone:?} {level:?}");
            assert_eq!(
                (hex(hovered), hex(pressed)),
                (
                    hex(over(rest, label, INK_HOVER_MIX)),
                    hex(over(rest, label, INK_PRESSED_MIX))
                ),
                "{said}"
            );
            let (tells, further) = (contrast(hovered, rest), contrast(pressed, rest));
            assert!(
                tells >= TELLS,
                "{said}: under the pointer tells at {tells:.3}"
            );
            assert!(further > tells, "{said}: pressed tells at {further:.3}");
            for (name, fill) in [("hovered", hovered), ("pressed", pressed)] {
                let reads = contrast(label, fill);
                assert!(
                    reads >= TEXT,
                    "{said}: the label on {name} reads {reads:.2}"
                );
            }
        }
        set_transparency(Transparency::Standard);
    }
}

#[test]
fn a_space_with_no_colour_wears_the_texts_ink() {
    use crate::tokens::palette::{NO_THEME_SELECTION, SELECTION};
    let other = |tone: Tone| match tone {
        Tone::Dark => Tone::Light.ink(),
        Tone::Light => Tone::Dark.ink(),
    };
    for tone in [Tone::Dark, Tone::Light] {
        for level in Transparency::ALL {
            set_transparency(level);
            let palette = Palette::of(None, tone);
            let said = format!("{tone:?} {level:?}");
            assert_eq!(
                (palette.accent, palette.accent_label),
                (tone.ink(), other(tone)),
                "{said}"
            );
            assert_eq!(
                (palette.section_glyph, palette.swatch.main()),
                (palette.ink, palette.ink),
                "{said}"
            );
            let label = contrast(palette.accent_label, palette.accent);
            assert!(
                label >= TEXT,
                "{said}: a label on the accent reads {label:.2}"
            );
            let grounds =
                (palette.window_samples(None).into_iter()).chain([palette.overlay, palette.dialog]);
            for at in grounds {
                let control = contrast(palette.accent, at);
                assert!(control >= TEXT, "{said}: the accent reads {control:.2}");
            }
            let selection = palette.selection();
            assert_eq!(
                selection,
                Hsla::from(palette.ink).opacity(NO_THEME_SELECTION),
                "{said}"
            );
            for at in [palette.overlay, palette.dialog] {
                let selected = contrast(palette.ink, over(at, palette.ink, selection.a));
                assert!(
                    selected >= TEXT,
                    "{said}: selected text reads {selected:.2}"
                );
            }
            assert_eq!(
                palette.accent_on_dark(),
                (Tone::Dark.ink(), Tone::Light.ink()),
                "{said}"
            );
        }
        set_transparency(Transparency::Standard);
        let violet = Palette::of(Some(&Theme::of_color(0x5a2a9a)), tone);
        assert_ne!(violet.accent, violet.ink, "{tone:?}");
        assert_eq!(
            violet.selection(),
            Hsla::from(violet.accent).opacity(SELECTION),
            "{tone:?}"
        );
        assert_eq!(
            violet.accent_on_dark(),
            (violet.accent, violet.accent_label),
            "{tone:?}"
        );
    }
}

#[test]
#[ignore]
fn full_sweep() {
    let hues: Vec<f32> = (0..36).map(|i| i as f32 * 10.).collect();
    let saturations = [0., 0.05, 0.1, 0.2, 0.35, 0.5, 0.75, 1.];
    let lightnesses: Vec<f32> = (0..=20).map(|i| i as f32 / 20.).collect();
    let intensities: Vec<f32> = (0..=10).map(|i| i as f32 / 10.).collect();
    let mut themes = grid(&hues, &saturations, &lightnesses, &intensities);
    if let Some((part, parts)) = std::env::var("SWEEP_PART").ok().and_then(|part| {
        let (part, parts) = part.split_once('/')?;
        Some((part.parse::<usize>().ok()?, parts.parse::<usize>().ok()?))
    }) {
        let size = themes.len().div_ceil(parts);
        themes = themes
            .into_iter()
            .skip((part - 1) * size)
            .take(size)
            .collect();
    }
    let threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let failed: Vec<String> = std::thread::scope(|scope| {
        let chunks: Vec<_> = themes
            .chunks(themes.len().div_ceil(threads))
            .map(|chunk| scope.spawn(move || sweep(chunk)))
            .collect();
        chunks
            .into_iter()
            .flat_map(|chunk| chunk.join().unwrap())
            .collect()
    });
    let palettes: Vec<Palette> = (themes.iter())
        .flat_map(|t| [Tone::Dark, Tone::Light].map(|tone| Palette::of(Some(t), tone)))
        .collect();
    let card = (palettes.iter())
        .filter(|p| p.card != Float::Picker.card())
        .count();
    let faded = (themes.iter().flat_map(|t| [t, t]))
        .zip(&palettes)
        .filter(|(t, p)| p.layer_alpha < layer_alpha(t, p.tone) - 1e-6)
        .count();
    eprintln!(
        "{} themes, {faded} faded, {card} with a darker card, {} failing",
        themes.len(),
        failed.len()
    );
    assert_eq!(
        failed.iter().take(20).collect::<Vec<_>>(),
        Vec::<&String>::new()
    );
}

#[test]
fn a_swatch_is_ringed_only_where_it_fades_into_its_ground() {
    let garden = Theme::of_color(0x00ff6a);
    assert_eq!(Palette::swatch_ring(Some(&garden), rgb(0x0b0b0b)), None);
    assert_eq!(
        Palette::swatch_ring(Some(&garden), rgb(0xfafaf9)).map(hex),
        Some(INK)
    );
    let night = Theme::of_color(0x110066);
    assert_eq!(
        Palette::swatch_ring(Some(&night), rgb(0x0b0b0b)).map(hex),
        Some(PAPER)
    );
}

#[test]
fn a_palette_takes_well_under_a_frame() {
    let theme = theme(3, 1., "automatic", 300., 1., 0.95, 1.);
    let fastest = (0..20)
        .map(|_| {
            let start = std::time::Instant::now();
            std::hint::black_box(Palette::of(Some(&theme), Tone::Dark));
            start.elapsed()
        })
        .min()
        .unwrap();
    assert!(fastest < std::time::Duration::from_millis(4), "{fastest:?}");
}

#[test]
fn a_shimmer_shows_however_far_the_floor_raises_the_text() {
    let palette = Palette::of(None, Tone::Dark);
    let rest = palette.text(0.5).a;
    eprintln!("the dark default's text floor puts 0.5 at {rest:.3}");
    assert!(
        rest > 0.8,
        "the dark default's floor no longer raises the text: {rest}"
    );
    assert_eq!(palette.lit(0.5, 1., 0.).a, rest);
    assert_eq!(palette.lit(0.5, 1., 1.).a, 1.);
    let half = palette.lit(0.5, 1., 0.5).a;
    assert!(
        (half - (rest + 1.) / 2.).abs() < 1e-4,
        "half lit is {half}, not half way from {rest}"
    );
}

#[test]
fn a_shimmer_draws_as_lit() {
    let palette = Palette::of(None, Tone::Dark);
    let peak = gpui::TextStyle {
        color: palette.lit(0.5, 1., 1.),
        ..Default::default()
    };
    for lit in [0., 0.25, 0.5, 1.] {
        let drawn = peak
            .clone()
            .highlight(palette.lit_highlight(0.5, 1., lit))
            .color
            .a;
        let meant = palette.lit(0.5, 1., lit).a;
        assert!(
            (drawn - meant).abs() < 1e-4,
            "{lit} lit drew {drawn}, not {meant}"
        );
    }
}

#[test]
fn a_two_colour_swatch_reads_as_its_main_colour() {
    let orange_blue = theme(2, 0., "automatic", 30., 1., 0.55, DEFAULT_INTENSITY);
    let [main, second] = [0, 1].map(|index| rgb(orange_blue.colors()[index]));
    let swatches = [
        ("a theme's", Swatch::of_theme(Some(&orange_blue))),
        ("a menu's", Swatch::of_two(main, second)),
    ];
    let distance = |a: Rgba, b: Rgba| (a.r - b.r).hypot(a.g - b.g).hypot(a.b - b.b);
    for (which, swatch) in swatches {
        assert_eq!((swatch.from, swatch.to, swatch.angle), (main, second, 135.));
        let toward_second =
            |along: f32| ((along - swatch.from_at) / (swatch.to_at - swatch.from_at)).clamp(0., 1.);
        let color = |along: f32| theme::mix_oklab(main, second, toward_second(along));
        let middle = color(0.5);
        assert!(
            distance(middle, main) < distance(middle, second),
            "{which} middle is nearer its second colour: {:06x}",
            hex(middle)
        );
        assert_eq!(hex(color(0.)), hex(main), "{which} top left");
        assert_eq!(hex(color(1.)), hex(second), "{which} bottom right");
        let points: Vec<f32> = (0..40)
            .flat_map(|i| {
                (0..40).map(move |j| ((i as f32 + 0.5) / 40. - 0.5, (j as f32 + 0.5) / 40. - 0.5))
            })
            .filter(|(x, y)| x.hypot(*y) <= 0.5)
            .map(|(x, y)| 0.5 + (x + y) * std::f32::consts::FRAC_1_SQRT_2)
            .collect();
        let main_share = points
            .iter()
            .filter(|&&along| distance(color(along), main) < distance(color(along), second))
            .count() as f32
            / points.len() as f32;
        assert!(
            main_share > 0.6,
            "{which} disc is {main_share:.2} its main colour"
        );
    }
}

#[test]
fn the_pickers_card_is_opaque_where_nothing_blurs_what_is_behind_it() {
    let bright = theme(3, 1., "automatic", 300., 1., 0.95, 1.);
    for tone in [Tone::Dark, Tone::Light] {
        for chosen in [None, Some(&bright)] {
            let palette = Palette::of(chosen, tone);
            assert!(
                palette.card.a < 1.,
                "{tone:?} {chosen:?}: the card isn't translucent"
            );
            assert_eq!(
                palette.card_where(true),
                palette.card,
                "{tone:?} {chosen:?}: blurred"
            );
            let opaque = palette.card_where(false);
            assert_eq!(
                opaque.a, 1.,
                "{tone:?} {chosen:?}: the card shows what's behind it"
            );
            assert_eq!(
                opaque,
                over(Float::Picker.colour(tone), palette.card, palette.card.a)
            );
        }
    }
}

#[test]
fn the_tab_shown_reads_on_every_space_colour_dark_and_light() {
    let mut themes = grid(
        &[
            0., 30., 60., 90., 120., 150., 180., 210., 240., 270., 300., 330.,
        ],
        &[0., 0.5, 1.],
        &[0., 0.25, 0.5, 0.75, 1.],
        &[0., crate::theme::DEFAULT_INTENSITY, 1.],
    );
    for color in [
        0xf0eae5, 0xe59eba, 0x9e749b, 0xe1676f, 0xef8c63, 0xf2d46c, 0x73e49b, 0x7eb6d5, 0x656786,
        0x7a70f4, 0xe8743b, 0x12a594, 0x000000, 0xffffff, 0xffff00, 0x0000ff,
    ] {
        themes.push(Theme::of_color(color));
    }
    let mut worst = (f32::MAX, String::new());
    for theme in &themes {
        for tone in [Tone::Dark, Tone::Light] {
            let palette = Palette::of(Some(theme), tone);
            let title = Rgba::from(palette.text(1.));
            for hover in [0., 1.] {
                let plate = Rgba::from(palette.shown(hover));
                for at in fine_window(&palette) {
                    let under = over(at, plate, plate.a);
                    let ratio = contrast(over(under, title, title.a), under);
                    if ratio < worst.0 {
                        worst = (ratio, format!("{} {tone:?} hover {hover}", theme.to_text()));
                    }
                }
            }
            let main = rgb(theme.main_color());
            let shown = palette
                .shown
                .expect("a Space with a colour has a shown colour");
            let [_, a, b] = crate::theme::oklab(main);
            let [_, sa, sb] = crate::theme::oklab(shown);
            if a.hypot(b) > 0.02 {
                let turned = (a * sb - b * sa).atan2(a * sa + b * sb).abs();
                assert!(turned < 0.2, "{} {tone:?} turned {turned}", theme.to_text());
            }
        }
    }
    assert!(worst.0 >= TEXT, "{:.2} on {}", worst.0, worst.1);
}

#[test]
fn secondary_text_reads_at_both_ends_of_each_window() {
    assert!(TEXT_TERTIARY < TEXT_SECONDARY && TEXT_SECONDARY < TEXT_PRIMARY);
    assert!(CARD_PLATE < FIELD_PLATE && FIELD_PLATE < BUTTON_PLATE);
    for tone in [Tone::Dark, Tone::Light] {
        let palette = Palette::of(None, tone);
        let text = Rgba::from(palette.text(TEXT_SECONDARY));
        for at in palette.window_samples(None) {
            let ratio = contrast(over(at, text, text.a), at);
            assert!(ratio >= TEXT - 1e-4, "{tone:?} {ratio:.2} on {at:?}");
        }
    }
}

#[test]
#[ignore]
fn secondary_text_unlifted() {
    for tone in [Tone::Dark, Tone::Light] {
        for ground in tone.grounds(tone.tint(START)) {
            let ink = tone.ink();
            let ratio = contrast(over(ground, ink, TEXT_SECONDARY), ground);
            println!("{tone:?} over {:06x}: {ratio:.2}", theme::packed(ground));
        }
    }
}

const MATERIAL_DARK: [u32; 4] = [0xadacac, 0x646464, 0x1f1f1f, 0x733e50];
const MATERIAL_LIGHT: [u32; 4] = [0xf5f5f4, 0xbcbcbb, 0x7c7c7c, 0xcf98ab];

const OPAQUE_MATERIAL_DARK: u32 = crate::tokens::palette::MATERIAL_SOLID;
const OPAQUE_MATERIAL_LIGHT: u32 = crate::tokens::palette::LIGHT_MATERIAL_SOLID;

fn material(tone: Tone) -> [u32; 4] {
    match tone {
        Tone::Dark => MATERIAL_DARK,
        Tone::Light => MATERIAL_LIGHT,
    }
}

fn least_on(
    surface: Float,
    tone: Tone,
    level: Transparency,
    grounds: &[u32],
    strength: f32,
) -> f32 {
    let fill = surface.fill_at(tone, Some(level));
    let text = surface.ink(tone);
    grounds
        .iter()
        .map(|&behind| {
            let ground = over(rgb(behind), fill, fill.a);
            contrast(over(ground, text, strength), ground)
        })
        .fold(f32::MAX, f32::min)
}

#[test]
fn each_transparency_level_holds_its_rule_over_any_page() {
    let mut failures = Vec::new();
    for surface in Float::ALL {
        for tone in [Tone::Dark, Tone::Light] {
            let grounds = material(surface.tone(tone));
            let quiet = match surface.tone(tone) {
                Tone::Dark => TEXT_SECONDARY,
                Tone::Light => LIGHT_TEXT_SECONDARY,
            };
            for level in Transparency::ALL {
                let rules: &[(&[u32], f32, f32)] = match level {
                    Transparency::Less => &[(&grounds[..3], quiet, TEXT)],
                    _ => &[(&grounds, 1., TEXT), (&grounds, 0.6, 3.)],
                };
                for &(on, strength, floor) in rules {
                    let ratio = least_on(surface, tone, level, on, strength);
                    if ratio < floor {
                        failures.push(format!(
                            "{surface:?} {tone:?} {level:?} at {strength}: {ratio:.2}"
                        ));
                    }
                }
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn each_transparency_level_shows_more_than_the_one_before() {
    use crate::tokens::floating::{FILL, LIGHT_FILL};
    for surface in Float::ALL {
        for tone in [Tone::Dark, Tone::Light] {
            let alphas = Transparency::ALL.map(|level| surface.fill_at(tone, Some(level)).a);
            if surface.fill_index() == 2 {
                let floating = match surface.tone(tone) {
                    Tone::Dark => rgba(FILL),
                    Tone::Light => rgba(LIGHT_FILL),
                };
                assert_eq!(alphas, [floating.a; 3], "{surface:?} {tone:?}");
                continue;
            }
            assert!(
                alphas.windows(2).all(|pair| pair[0] > pair[1]),
                "{surface:?} {tone:?}: {alphas:?}"
            );
        }
    }
}

#[test]
fn reduce_transparency_wins_at_every_level() {
    for surface in Float::ALL {
        for tone in [Tone::Dark, Tone::Light] {
            let ground = match surface.tone(tone) {
                Tone::Dark => OPAQUE_MATERIAL_DARK,
                Tone::Light => OPAQUE_MATERIAL_LIGHT,
            };
            for level in Transparency::ALL {
                let ratio = least_on(surface, tone, level, &[ground], 0.6);
                assert!(ratio >= TEXT, "{surface:?} {tone:?} {level:?}: {ratio:.2}");
            }
        }
    }
}

#[test]
fn what_floats_is_opaque_with_no_material_under_it() {
    for surface in Float::ALL {
        for tone in [Tone::Dark, Tone::Light] {
            let opaque = surface.fill_at(tone, None);
            assert_eq!(opaque.a, 1., "{surface:?} {tone:?}");
            for level in Transparency::ALL {
                let frosted = surface.fill_at(tone, Some(level));
                assert_eq!(
                    (frosted.r, frosted.g, frosted.b),
                    (opaque.r, opaque.g, opaque.b),
                    "{surface:?} {tone:?} {level:?}: the same colour"
                );
            }
            let ratio = contrast(over(opaque, surface.ink(tone), 0.6), opaque);
            assert!(ratio >= TEXT, "{surface:?} {tone:?}: {ratio:.2}");
        }
    }
}

#[test]
fn the_window_takes_the_users_level_and_shows_more_of_what_is_behind_it_at_each_step() {
    for tone in [Tone::Dark, Tone::Light] {
        let tints = Transparency::ALL.map(|level| {
            set_transparency(level);
            Palette::of(None, tone).tint.a
        });
        set_transparency(Transparency::Standard);
        assert!(
            tints.windows(2).all(|step| step[0] > step[1]),
            "{tone:?}: {tints:?}, from Less to More"
        );
        assert_eq!(
            tints[1],
            Palette::of(None, tone).tint.a,
            "{tone:?}: Standard is the window as it was"
        );
    }
}

#[test]
fn at_less_nothing_is_shaded_and_no_text_is_under_4_5() {
    set_transparency(Transparency::Less);
    for tone in [Tone::Dark, Tone::Light] {
        let palette = Palette::of(None, tone);
        assert_eq!(palette.ground_shades, [0.; Ground::ALL.len()], "{tone:?}");
        let window = fine_window(&palette);
        assert_eq!(
            failures_over(None, &palette, &window, TEXT),
            Vec::<String>::new(),
            "{tone:?}"
        );
    }
}

#[test]
fn reduce_transparency_holds_the_windows_text_at_every_level() {
    for tone in [Tone::Dark, Tone::Light] {
        let opaque = rgb(match tone {
            Tone::Dark => OPAQUE_MATERIAL_DARK,
            Tone::Light => OPAQUE_MATERIAL_LIGHT,
        });
        for level in Transparency::ALL {
            set_transparency(level);
            let palette = Palette::of(None, tone);
            let window = [over(opaque, palette.tint, palette.tint.a)];
            assert_eq!(
                failures_over(None, &palette, &window, TEXT),
                Vec::<String>::new(),
                "{tone:?} {level:?}"
            );
        }
    }
}

#[test]
fn the_selected_plate_reads_apart_from_the_hovered_one_at_every_level() {
    const APART: f32 = 1.15;
    for tone in [Tone::Dark] {
        for level in Transparency::ALL {
            set_transparency(level);
            let palette = Palette::of(None, tone);
            let selected = Rgba::from(palette.selected(0.));
            let hovered = Rgba::from(palette.hovered_row());
            let bright = (tone, level) == (Tone::Dark, Transparency::More);
            for at in fine_window(&palette) {
                let (selected, hovered) =
                    (over(at, selected, selected.a), over(at, hovered, hovered.a));
                let apart = luminance(selected) > luminance(hovered)
                    && contrast(selected, hovered) >= APART;
                assert!(
                    apart || (bright && contrast(selected, hovered) < 1.02),
                    "{tone:?} {level:?}: {:06x} beside {:06x}",
                    hex(selected),
                    hex(hovered)
                );
            }
        }
    }
}

#[test]
fn the_window_reckoned_over_greys_is_the_one_drawn() {
    for (theme, tone) in [
        (None, Tone::Dark),
        (Some(Theme::at(0., 0.)), Tone::Dark),
        (Some(Theme::of_color(0x5a2a9a)), Tone::Light),
    ] {
        let palette = Palette::of(theme.as_ref(), tone);
        let [black, ..] = palette.window_over_greys(0.).map(hex);
        let [.., white] = palette.window_over_greys(1.).map(hex);
        assert_eq!([black, white], palette.window().map(hex), "{tone:?}");
    }
}

#[test]
fn the_drop_line_shows_on_either_window() {
    for level in [
        Transparency::Less,
        Transparency::Standard,
        Transparency::More,
    ] {
        set_transparency(level);
        for tone in [Tone::Dark, Tone::Light] {
            for theme in [
                None,
                Some(Theme::at(0., 0.)),
                Some(Theme::of_color(0x5a2a9a)),
            ] {
                let palette = Palette::of(theme.as_ref(), tone);
                let line = palette.drop_line();
                let line = Rgba::from(line);
                for at in fine_window(&palette) {
                    let drawn = over(at, line, line.a);
                    assert!(
                        contrast(drawn, at) >= GLYPH,
                        "{level:?} {tone:?} {:06x} on {:06x}",
                        hex(drawn),
                        hex(at)
                    );
                }
            }
        }
    }
}

#[test]
fn secondary_text_reads_as_gray_beside_primary_at_every_level() {
    use crate::tokens::palette::{TEXT_PRIMARY, TEXT_SECONDARY};
    const APART: f32 = 1.15;
    for level in Transparency::ALL {
        set_transparency(level);
        for tone in [Tone::Dark, Tone::Light] {
            let palette = Palette::of(None, tone);
            let primary = Rgba::from(palette.text(TEXT_PRIMARY));
            let secondary = Rgba::from(palette.gray(TEXT_SECONDARY));
            for at in fine_window(&palette) {
                let (primary, secondary) = (
                    over(at, primary, primary.a),
                    over(at, secondary, secondary.a),
                );
                assert!(
                    contrast(secondary, at) >= gray_text(level) - 1e-4,
                    "{level:?} {tone:?} on {:06x}: {:.2}",
                    hex(at),
                    contrast(secondary, at)
                );
                assert!(
                    contrast(primary, at) > contrast(secondary, at)
                        && contrast(primary, secondary) >= APART,
                    "{level:?} {tone:?} on {:06x}: {:.3} apart",
                    hex(at),
                    contrast(primary, secondary)
                );
            }
        }
    }
}

const CARD_PLATE_DARK: [u32; 3] = [0x6b6a65, 0x696762, 0x6d6d6b];
const PAGE_PLATE_DARK_MORE: u32 = 0x706e69;

#[test]
fn gray_on_a_dark_plate_is_one_ink_that_reads_on_the_measured_card() {
    use crate::tokens::palette::PLATE_GRAY;
    use crate::tokens::shell::task::{PAGE_WORD, PAGE_WORD_WORKING, STATUS};
    let places = [
        STATUS,
        PAGE_WORD,
        PAGE_WORD_WORKING,
        crate::tokens::shell::SECONDARY,
    ];
    for level in Transparency::ALL {
        set_transparency(level);
        let dark = Palette::of(None, Tone::Dark);
        let inks = places.map(|alpha| dark.gray_on_plate(alpha));
        assert!(
            inks.iter().all(|&ink| ink == inks[0]),
            "{level:?}: {inks:?}"
        );
        let ink = Rgba::from(inks[0]);
        assert!(ink.a >= PLATE_GRAY && ink.a >= dark.gray_floor, "{level:?}");
        for plate in CARD_PLATE_DARK
            .into_iter()
            .chain([PAGE_PLATE_DARK_MORE])
            .map(rgb)
        {
            let ratio = contrast(over(plate, ink, ink.a), plate);
            assert!(
                ratio >= TEXT + BETWEEN,
                "{level:?} on {:06x}: {ratio:.2}",
                hex(plate)
            );
        }
        let light = Palette::of(None, Tone::Light);
        for alpha in places {
            assert_eq!(
                light.gray_on_plate(alpha),
                light.gray(alpha.max(LIGHT_PLATE_GRAY)),
                "{level:?}"
            );
        }
    }
}

#[test]
fn gray_on_a_dark_plate_reads_over_a_bright_window_at_every_level() {
    use crate::tokens::shell::task::STATUS;
    let themes = grid(
        &[0., 60., 120., 180., 240., 300.],
        &[0.4, 1.],
        &[0.2, 0.45, 0.8],
        &[crate::theme::DEFAULT_INTENSITY],
    );
    for level in Transparency::ALL {
        set_transparency(level);
        for theme in themes.iter().map(Some).chain([None]) {
            let palette = Palette::of(theme, Tone::Dark);
            let ink = Rgba::from(palette.gray_on_plate(STATUS));
            let plates = [
                ("shown", palette.shown(0.)),
                ("shown, under the pointer", palette.shown(1.)),
            ];
            for at in fine_window(&palette) {
                for (name, plate) in plates {
                    let plate = Rgba::from(plate);
                    let ground = over(at, plate, plate.a);
                    let ratio = contrast(over(ground, ink, ink.a), ground);
                    assert!(
                        ratio >= TEXT,
                        "{level:?} {theme:?} {name} on {:06x}: {ratio:.2}",
                        hex(ground)
                    );
                }
            }
        }
    }
}

#[test]
fn a_plate_under_the_pointer_tells_and_its_title_reads_at_every_level() {
    use crate::tokens::shell::{HOVERED, task::STATUS};
    let (tells, at_more) = (1.2, 4.2);
    let on_a_colour = 3.6;
    let least = |palette: &Palette, window: &[Rgba]| {
        let plate = Rgba::from(palette.hovered_plate());
        let gray = Rgba::from(palette.gray_on_plate(STATUS));
        window
            .iter()
            .fold((f32::MAX, f32::MAX), |(told, read), &at| {
                let ground = over(at, plate, plate.a);
                let title = contrast(palette.ink, ground);
                let word = match palette.tone {
                    Tone::Dark => contrast(over(ground, gray, gray.a), ground),
                    Tone::Light => title,
                };
                (told.min(contrast(ground, at)), read.min(title).min(word))
            })
    };
    let themes = grid(
        &[0., 60., 120., 180., 240., 300.],
        &[0.4, 1.],
        &[0.2, 0.45, 0.8],
        &[crate::theme::DEFAULT_INTENSITY],
    );
    for level in Transparency::ALL {
        set_transparency(level);
        let reads = match level {
            Transparency::More => at_more,
            _ => TEXT,
        };
        for tone in [Tone::Dark, Tone::Light] {
            let palette = Palette::of(None, tone);
            let (told, read) = least(&palette, &fine_window(&palette));
            assert!(
                told >= tells,
                "{level:?} {tone:?}: the plate tells at {told:.2}"
            );
            assert!(
                read >= reads,
                "{level:?} {tone:?}: its title reads {read:.2}"
            );
        }
        for theme in &themes {
            let dark = Palette::of(Some(theme), Tone::Dark);
            let (told, read) = least(&dark, &fine_window(&dark));
            assert!(
                told >= tells,
                "{level:?} {theme:?}: the plate tells at {told:.2}"
            );
            assert!(
                read >= on_a_colour,
                "{level:?} {theme:?}: its title reads {read:.2}"
            );
            let light = Palette::of(Some(theme), Tone::Light);
            assert_eq!(
                light.hovered_plate(),
                light.plate(HOVERED),
                "{level:?} {theme:?}"
            );
            let white: Vec<Rgba> = fine_window(&light).into_iter().skip(1).step_by(2).collect();
            let (told, read) = least(&light, &white);
            assert!(
                told >= tells,
                "{level:?} {theme:?} light: the plate tells at {told:.2}"
            );
            assert!(
                read >= TEXT,
                "{level:?} {theme:?} light: its title reads {read:.2}"
            );
        }
    }
}

#[test]
fn a_rows_plate_under_the_pointer_is_the_one_a_card_has_on_a_dark_window() {
    use crate::tokens::shell::HOVERED;
    let themes = grid(
        &[0., 60., 120., 180., 240., 300.],
        &[0.4, 1.],
        &[0.2, 0.45, 0.8],
        &[crate::theme::DEFAULT_INTENSITY],
    );
    for level in Transparency::ALL {
        set_transparency(level);
        for theme in themes.iter().map(Some).chain([None]) {
            let dark = Palette::of(theme, Tone::Dark);
            assert_eq!(
                dark.hovered_row(),
                dark.hovered_plate(),
                "{level:?} {theme:?}"
            );
            let light = Palette::of(theme, Tone::Light);
            assert_eq!(
                light.hovered_row(),
                light.ground_plate(Ground::Hovered, HOVERED),
                "{level:?} {theme:?}"
            );
        }
    }
}

#[test]
fn the_shown_plate_is_never_the_fainter_where_its_title_keeps_its_bar() {
    let ahead_at_more = 0.025;
    for level in Transparency::ALL {
        set_transparency(level);
        let palette = Palette::of(None, Tone::Dark);
        let window = fine_window(&palette);
        let least = |plate: Hsla| {
            let plate = Rgba::from(plate);
            window
                .iter()
                .fold((f32::MAX, f32::MAX), |(told, read), &at| {
                    let ground = over(at, plate, plate.a);
                    (
                        told.min(contrast(ground, at)),
                        read.min(contrast(palette.ink, ground)),
                    )
                })
        };
        let (pointed, _) = least(palette.hovered_row());
        let tells = match level {
            Transparency::More => TELLS.max(pointed - ahead_at_more),
            _ => TELLS.max(pointed),
        };
        for hover in [0., 1.] {
            let (told, read) = least(palette.shown(hover));
            assert!(
                told >= tells,
                "{level:?} hover {hover}: the shown plate tells at {told:.3}, one under the pointer at {pointed:.3}"
            );
            assert!(
                read >= TEXT,
                "{level:?} hover {hover}: its title reads {read:.4}"
            );
        }
    }
}

#[test]
fn the_library_search_placeholder_reads_on_its_field_at_every_level() {
    use crate::tokens::shell::library::{LIBRARY_PLATE, SEARCH_PLACEHOLDER};
    const WHOLE_INK: f32 = 3.6;
    let themes = grid(
        &[0., 60., 120., 180., 240., 300.],
        &[0.4, 1.],
        &[0.2, 0.45, 0.8],
        &[crate::theme::DEFAULT_INTENSITY],
    );
    let least = |palette: &Palette, ink: Hsla| {
        let ink = Rgba::from(ink);
        fine_window(palette)
            .into_iter()
            .map(|at| {
                let field = over(at, palette.ink, LIBRARY_PLATE);
                contrast(over(field, ink, ink.a), field)
            })
            .fold(f32::MAX, f32::min)
    };
    for level in Transparency::ALL {
        set_transparency(level);
        for theme in themes.iter().map(Some).chain([None]) {
            for tone in [Tone::Dark, Tone::Light] {
                let palette = Palette::of(theme, tone);
                let gray = palette.gray(SEARCH_PLACEHOLDER);
                let ratio = least(&palette, gray);
                let whole = (level, tone) == (Transparency::Less, Tone::Dark)
                    && theme.is_some()
                    && gray.a >= 1.
                    && ratio >= WHOLE_INK;
                assert!(
                    ratio >= gray_text(level) - 1e-4 || whole,
                    "{level:?} {tone:?} {theme:?}: {ratio:.2} at {:.2} of the ink",
                    gray.a
                );
            }
        }
        let (dark, light) = (
            Palette::of(None, Tone::Dark),
            Palette::of(None, Tone::Light),
        );
        for (palette, other) in [(&light, &dark), (&dark, &light)] {
            let ratio = least(palette, other.gray(SEARCH_PLACEHOLDER));
            assert!(
                ratio < gray_text(level),
                "{level:?} {:?}: the other look's gray reads {ratio:.2}",
                palette.tone
            );
        }
    }
}

#[test]
fn the_shown_rows_title_reads_on_the_plate_as_drawn_at_every_level() {
    for level in Transparency::ALL {
        set_transparency(level);
        let palette = Palette::of(None, Tone::Dark);
        let lifted = palette.window_over_greys(1.);
        let grounds = fine_window(&palette).into_iter().chain(lifted);
        for at in grounds {
            for hover in [0., 1.] {
                let plate = Rgba::from(palette.shown(hover));
                let shown = drawn(over(at, plate, plate.a));
                let reads = contrast(palette.ink, shown);
                assert!(
                    reads >= TEXT,
                    "{level:?} hover {hover}: the title reads {reads:.3} on #{:06x} over #{:06x}",
                    hex(shown),
                    hex(at)
                );
            }
        }
    }
    set_transparency(Transparency::Standard);
}

fn bar() -> impl Iterator<Item = f32> {
    (0..=100).map(|step| step as f32 / 100.)
}

fn gray_margin(palette: &Palette) -> f32 {
    let gray = Rgba::from(palette.gray(0.));
    let window = fine_window(palette);
    let worst = (window.iter())
        .map(|&at| contrast(over(at, gray, gray.a), at))
        .fold(f32::MAX, f32::min);
    worst - gray_text_at(palette.glass)
}

#[test]
fn a_spaces_glass_holds_every_floor_across_its_bar() {
    let colored = Theme::at(0.3, -0.5);
    let mut failed = Vec::new();
    for theme in [None, Some(&colored)] {
        for tone in [Tone::Dark, Tone::Light] {
            for glass in bar() {
                let palette = Palette::at(theme, tone, glass);
                let window = fine_window(&palette);
                let gray = gray_text_at(glass);
                let failures = failures_over(theme, &palette, &window, gray);
                let colour = if theme.is_some() { "coloured" } else { "none" };
                failed.extend(
                    failures
                        .into_iter()
                        .map(|each| format!("{tone:?} {colour} {glass}: {each}")),
                );
            }
        }
    }
    assert!(failed.is_empty(), "{failed:#?}");
}

fn gray_reads(theme: Option<&Theme>, tone: Tone, glass: f32) -> f32 {
    gray_margin(&Palette::at(theme, tone, glass)) + gray_text_at(glass)
}

#[test]
fn gray_text_holds_what_todays_level_did_where_it_sits() {
    for level in Transparency::ALL {
        assert_eq!(gray_text_at(of_level(level)), gray_text(level), "{level:?}");
    }
    assert_eq!(gray_text_at(0.), GRAY_TEXT_LESS);
    assert!(bar().all(|glass| gray_text_at(glass) >= GRAY_TEXT_MORE));
    assert!(GRAY_TEXT_LESS >= TEXT, "Less's gray holds 4.5");
}

#[test]
fn a_space_at_a_levels_place_is_that_levels_window() {
    let colored = Theme::at(0.3, -0.5);
    for level in Transparency::ALL {
        set_transparency(level);
        for theme in [None, Some(&colored)] {
            for tone in [Tone::Dark, Tone::Light] {
                let app = Palette::of(theme, tone);
                let space = Palette::at(theme, tone, of_level(level));
                assert_eq!(app.tint, space.tint, "{level:?} {tone:?}");
                assert_eq!(app.gray_floor, space.gray_floor, "{level:?} {tone:?}");
            }
        }
    }
    set_transparency(Transparency::Standard);
}

#[test]
fn a_spaces_glass_shows_more_further_along_its_bar() {
    for tone in [Tone::Dark, Tone::Light] {
        let tints: Vec<f32> = bar()
            .map(|glass| Palette::at(None, tone, glass).tint.a)
            .collect();
        assert_eq!(tints[0], 1., "{tone:?}: solid at 0");
        assert!(
            tints.windows(2).all(|step| step[0] > step[1]),
            "{tone:?}: {tints:?}"
        );
    }
}

#[test]
fn overlay_and_dialog_fills_dont_follow_a_spaces_glass() {
    for level in Transparency::ALL {
        set_transparency(level);
        for glass in [0., START, 1.] {
            for tone in [Tone::Dark, Tone::Light] {
                let (overlay, dialog) = tone.overlays();
                let palette = Palette::at(None, tone, glass);
                assert_eq!((palette.overlay, palette.dialog), (overlay, dialog));
            }
        }
    }
    set_transparency(Transparency::Standard);
}

#[test]
#[ignore]
fn gray_text_under_4_5_on_the_bar() {
    for tone in [Tone::Dark, Tone::Light] {
        for glass in [0., of_level(Transparency::Less), START, 1.] {
            let reads = gray_reads(None, tone, glass);
            println!(
                "{tone:?} at {glass}: gray reads {reads:.2}, target {}",
                gray_text_at(glass)
            );
        }
    }
}

fn page_colours() -> impl Iterator<Item = Rgba> {
    let levels = || (0..=255u32).step_by(5);
    let stepped = levels()
        .flat_map(move |r| levels().flat_map(move |g| levels().map(move |b| r << 16 | g << 8 | b)));
    let greys = (0..=255u32).map(|grey| grey << 16 | grey << 8 | grey);
    let near_middle = (100..=140u32).flat_map(|grey| {
        [(1, 0, 0), (0, 1, 0), (0, 0, 1), (3, 0, 2)]
            .map(|(r, g, b)| (grey + r) << 16 | (grey + g) << 8 | (grey + b))
    });
    stepped.chain(greys).chain(near_middle).map(rgb)
}

#[test]
fn text_on_a_pages_own_colour_reads_whatever_the_colour() {
    for window in [Tone::Dark, Tone::Light] {
        let palette = Palette::of(None, window);
        for fill in page_colours() {
            let on = palette.on_fill(fill);
            for (ink, bar) in [
                (on.text(0.), TEXT),
                (on.gray(0.), gray_text(transparency())),
                (on.glyph(0.), GLYPH),
            ] {
                let (color, alpha) = (Hsla { a: 1., ..ink }.to_rgb(), ink.a);
                let reads = contrast(drawn(over(fill, color, alpha)), drawn(fill));
                assert!(
                    reads >= bar,
                    "{:06x} on {:06x} at {alpha} reads {reads}, under {bar}",
                    hex(color),
                    hex(fill),
                );
            }
        }
    }
}

#[test]
fn the_ink_on_a_pages_colour_is_the_colours_alone_not_the_windows() {
    let (dark, light) = (
        Palette::of(None, Tone::Dark),
        Palette::of(None, Tone::Light),
    );
    for fill in page_colours() {
        let (on_dark, on_light) = (dark.on_fill(fill), light.on_fill(fill));
        assert_eq!(on_dark.ink, on_light.ink, "on {:06x}", hex(fill));
        assert_eq!(on_dark.tone, on_light.tone, "on {:06x}", hex(fill));
        let lit = luminance(on_dark.ink) > luminance(fill);
        assert_eq!(on_dark.tone == Tone::Dark, lit, "on {:06x}", hex(fill));
    }
    assert_eq!(dark.on_fill(rgb(0x101014)).ink, rgb(PAPER));
    assert_eq!(dark.on_fill(rgb(0xffffff)).ink, rgb(INK));
}

fn float_words() -> Vec<(&'static str, f32, f32)> {
    use crate::tokens::{
        command_bar, dialog, folder_preview, hover_card, menu, shell, site_controls,
    };
    let alpha = |colour: u32| (colour & 0xff) as f32 / 255.;
    vec![
        ("the menu's label", 1., 1.),
        (
            "the menu's secondary",
            alpha(menu::DARK_SECONDARY),
            alpha(menu::LIGHT_SECONDARY),
        ),
        (
            "Site Controls' text",
            site_controls::TEXT,
            site_controls::TEXT,
        ),
        (
            "Site Controls' secondary",
            site_controls::SECONDARY,
            site_controls::SECONDARY,
        ),
        (
            "the tab switcher's title",
            command_bar::TITLE,
            command_bar::TITLE,
        ),
        (
            "the tab switcher's host",
            command_bar::DIM,
            command_bar::DIM,
        ),
        (
            "the hover card's title",
            hover_card::TITLE,
            hover_card::TITLE,
        ),
        ("the hover card's host", hover_card::HOST, hover_card::HOST),
        (
            "the hover card's hint",
            folder_preview::HINT,
            folder_preview::HINT,
        ),
        (
            "the link preview's secondary",
            shell::SECONDARY,
            shell::SECONDARY,
        ),
        (
            "the dialog's subline",
            dialog::SUBLINE_TEXT,
            dialog::SUBLINE_TEXT,
        ),
        ("the dialog's detail", dialog::DETAIL, dialog::DETAIL),
        ("the dialog's Esc", dialog::ESC_TEXT, dialog::ESC_TEXT),
        (
            "the dialog's Cancel",
            dialog::CANCEL_TEXT,
            dialog::CANCEL_TEXT,
        ),
        ("the dialog's field", dialog::FIELD_TEXT, dialog::FIELD_TEXT),
        (
            "the dialog's placeholder",
            dialog::FIELD_PLACEHOLDER,
            dialog::FIELD_PLACEHOLDER,
        ),
    ]
}

const FLOAT_LEVELS: [Option<Transparency>; 4] = [
    None,
    Some(Transparency::Less),
    Some(Transparency::Standard),
    Some(Transparency::More),
];

#[test]
fn every_word_that_floats_reads_at_rest_and_under_the_pointer_at_every_level() {
    for level in FLOAT_LEVELS {
        for tone in [Tone::Dark, Tone::Light] {
            let ink = tone.ink();
            let float = float_ink(tone, level);
            for (fill, (ground, colour)) in float_grounds(tone, level).into_iter().enumerate() {
                let hovered = over(over(ground, ink, FLOAT_HOVERED), colour, float.shades[fill]);
                for (at, where_) in [(ground, "at rest"), (hovered, "under the pointer")] {
                    for (word, dark, light) in float_words() {
                        let alpha = match tone {
                            Tone::Dark => dark,
                            Tone::Light => light,
                        };
                        let alpha = match (word.starts_with("the menu's"), at == ground) {
                            (true, true) => float.word(ink, ground, fill, alpha),
                            (true, false) => 1.,
                            (false, _) => alpha.max(float.text),
                        };
                        let read = contrast(over(at, ink, alpha), at);
                        assert!(
                            read >= TEXT,
                            "{word} read {read:.2} {where_} on fill {fill} in {tone:?} at {level:?}"
                        );
                    }
                    let glyph = contrast(over(at, ink, float.glyph), at);
                    assert!(
                        glyph >= GLYPH,
                        "a glyph read {glyph:.2} {where_} at {level:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn the_worst_ground_under_a_float_is_the_panel_the_check_vm_measured() {
    for (tone, level, panel) in [
        (Tone::Dark, Transparency::Standard, 0x262520),
        (Tone::Dark, Transparency::More, 0x252421),
        (Tone::Light, Transparency::Standard, 0xdddcd8),
        (Tone::Light, Transparency::More, 0xbbbaba),
    ] {
        let warm = match tone {
            Tone::Dark => 0x1f1d17,
            Tone::Light => 0xf3f0e8,
        };
        let alpha = Float::SiteControls.fill_at(tone, Some(level)).a;
        let ground = over(float_worst(tone, Some(level)), rgb(warm), alpha);
        let measured = rgb(panel);
        for (ours, theirs) in [
            (ground.r, measured.r),
            (ground.g, measured.g),
            (ground.b, measured.b),
        ] {
            assert!(
                (ours - theirs).abs() <= 1.5 / 255.,
                "{tone:?} at {level:?}: {ground:?} against {measured:?}"
            );
        }
    }
}

#[test]
fn the_pickers_hint_and_labels_read_on_their_card_at_every_level() {
    for level in FLOAT_LEVELS {
        for tone in [Tone::Dark, Tone::Light] {
            let fill = Float::Picker.fill_at(tone, level);
            let card = over(float_worst(Tone::Dark, level), fill, fill.a);
            let segments = over(card, WHITE, rgba(CARD_SEGMENTS).a);
            let hint = contrast(over(card, WHITE, rgba(CARD_HINT).a), card);
            let label = contrast(rgb(CARD_LABEL), segments);
            assert!(
                hint >= TEXT && label >= TEXT,
                "{tone:?} at {level:?}: hint {hint:.2}, label {label:.2}"
            );
        }
    }
}

#[test]
fn off_the_material_the_plate_under_the_pointer_takes_no_shade() {
    for tone in [Tone::Dark, Tone::Light] {
        assert_eq!(float_ink(tone, None).shades, [0.; 3], "{tone:?}");
    }
}

#[test]
fn a_float_over_the_material_is_never_grayer_than_it_is_opaque() {
    for tone in [Tone::Dark, Tone::Light] {
        let opaque = float_ink(tone, None);
        for level in FLOAT_LEVELS {
            let float = float_ink(tone, level);
            assert!(float.text >= opaque.text && float.glyph >= opaque.glyph);
            for fill in 0..3 {
                assert!(float.rest[fill] <= float.text, "{tone:?} at {level:?}");
            }
        }
    }
}

#[test]
fn the_foots_plates_tell_from_the_window_at_every_level() {
    use crate::tokens::shell::{LIBRARY_OPEN_PLATE, LIGHT_LIBRARY_OPEN_PLATE, PLUS_PLATE};
    for level in Transparency::ALL {
        set_transparency(level);
        for tone in [Tone::Dark, Tone::Light] {
            let palette = Palette::of(None, tone);
            let open = match tone {
                Tone::Dark => LIBRARY_OPEN_PLATE,
                Tone::Light => LIGHT_LIBRARY_OPEN_PLATE,
            };
            let window = fine_window(&palette);
            for (name, alpha) in [
                ("the Library button's under the pointer", STATE_HOVERED),
                ("the Library button's while it's open", open),
                ("the +'s", PLUS_PLATE),
            ] {
                let plate = Rgba::from(palette.plate(alpha));
                let told = (window.iter())
                    .map(|&at| contrast(over(at, plate, plate.a), at))
                    .fold(f32::MAX, f32::min);
                assert!(
                    told >= TELLS,
                    "{level:?} {tone:?}: {name} tells at {told:.3}"
                );
            }
        }
    }
}

fn dark_solved(theme: Option<&Theme>, glass: f32) -> String {
    let palette = Palette::at(theme, Tone::Dark, glass);
    let colour = |c: Rgba| match hex(c) == INK && c.a == 1. {
        true => "ink".to_owned(),
        false => format!("{:06x}{:02x}", hex(c), (c.a * 255.).round() as u8),
    };
    let colours = [
        palette.tint,
        palette.underlay,
        palette.space_tint,
        palette.shown.unwrap_or(BLACK),
        palette.ink,
        palette.accent,
        palette.accent_label,
        palette.section_glyph,
        palette.overlay,
        palette.dialog,
        palette.page,
        palette.card,
        palette.swatch.main(),
    ]
    .map(colour)
    .join(" ");
    let numbers = [
        palette.layer_alpha,
        palette.text_floor,
        palette.glyph_floor,
        palette.gray_floor,
        palette.pointed_shade,
    ]
    .into_iter()
    .chain(palette.ground_shades)
    .map(|n| format!("{}", (n * 1000.).round() as i32))
    .collect::<Vec<_>>()
    .join(" ");
    format!("{colours} | {numbers}")
}

fn dark_floats() -> String {
    [None]
        .into_iter()
        .chain(Transparency::ALL.map(Some))
        .map(|level| {
            let ink = float_ink(Tone::Dark, level);
            [ink.rest[0], ink.rest[1], ink.text, ink.glyph]
                .into_iter()
                .chain(ink.shades)
                .map(|n| format!("{}", (n * 1000.).round() as i32))
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect::<Vec<_>>()
        .join(" | ")
}

#[test]
fn lights_pass_leaves_a_dark_windows_palette_as_it_was() {
    let themes: Vec<Option<Theme>> = [
        0xf0eae5, 0xe59eba, 0x9e749b, 0xe1676f, 0xef8c63, 0xf2d46c, 0x73e49b, 0x7eb6d5, 0x656786,
        0x000000, 0xffffff, 0x808080, 0x00ff6a, 0xffff00, 0x0000ff,
    ]
    .into_iter()
    .map(|color| Some(Theme::of_color(color)))
    .chain([None])
    .collect();
    let glasses = [0., 1.].into_iter().chain(Transparency::ALL.map(of_level));
    let mut all = dark_floats();
    all.push('\n');
    for glass in glasses {
        for theme in &themes {
            all.push_str(&dark_solved(theme.as_ref(), glass));
            all.push('\n');
        }
    }
    let pin = all.bytes().fold(0xcbf2_9ce4_8422_2325u64, |hash, byte| {
        (hash ^ byte as u64).wrapping_mul(0x0000_0100_0000_01b3)
    });
    assert_eq!(
        pin, 3_688_389_465_469_070_845,
        "a dark window's palette moved:\n{all}"
    );
}

fn light_plates_read() -> Vec<(&'static str, f32, f32)> {
    let themes: Vec<Option<Theme>> = [
        0xf0eae5, 0xe59eba, 0x9e749b, 0xe1676f, 0xef8c63, 0xf2d46c, 0x73e49b, 0x7eb6d5, 0x656786,
    ]
    .into_iter()
    .map(|color| Some(Theme::of_color(color)))
    .chain([None])
    .collect();
    let mut read = [
        "the shown plate's title",
        "the shown plate's gray",
        "a pointed row's title",
        "a pointed card's title",
        "a pointed row from its ground",
        "a pointed card from its ground",
        "the ink's shown plate, darker than its ground",
        "the ink's shown plate, darker than a pointed row",
    ]
    .map(|what| (what, f32::MAX, f32::MAX));
    for glass in bar() {
        for theme in &themes {
            let palette = Palette::at(theme.as_ref(), Tone::Light, glass);
            let shown = Rgba::from(palette.shown(0.));
            let gray = Rgba::from(palette.gray_on_plate(palette.secondary()));
            let title = Rgba::from(palette.text(1.));
            let (row, card) = (
                Rgba::from(palette.hovered_row()),
                Rgba::from(palette.hovered_plate()),
            );
            for (index, at) in fine_window(&palette).into_iter().enumerate() {
                let on = |plate: Rgba| over(at, plate, plate.a);
                let word = |ink: Rgba, ground: Rgba| contrast(over(ground, ink, ink.a), ground);
                let reads = [
                    word(title, on(shown)),
                    word(gray, on(shown)),
                    word(title, on(row)),
                    word(title, on(card)),
                    contrast(on(row), at),
                    contrast(on(card), at),
                    match theme {
                        None => (luminance(at) + 0.05) / (luminance(on(shown)) + 0.05),
                        Some(_) => f32::MAX,
                    },
                    match theme {
                        None => (luminance(on(row)) + 0.05) / (luminance(on(shown)) + 0.05),
                        Some(_) => f32::MAX,
                    },
                ];
                for (kept, now) in read.iter_mut().zip(reads) {
                    kept.1 = kept.1.min(now);
                    if index % 2 == 1 {
                        kept.2 = kept.2.min(now);
                    }
                }
            }
        }
    }
    read.to_vec()
}

#[test]
fn a_light_windows_plates_are_the_ink_and_hold_their_floors() {
    let read = light_plates_read();
    println!("{read:#?}");
    let floors = [TEXT, TEXT, TEXT, TEXT, TELLS, TELLS, 1., 1.];
    let failed: Vec<String> = read
        .iter()
        .zip(floors)
        .filter(|&(&(what, least, white), floor)| {
            let held = match what {
                "the shown plate's gray" => white,
                _ => least,
            };
            held < floor
        })
        .map(|(&(what, least, white), floor)| {
            format!("{what}: {least:.2}, {white:.2} over white, under {floor}")
        })
        .collect();
    assert!(failed.is_empty(), "{failed:#?}\nall: {read:#?}");
}

#[test]
fn a_light_windows_red_reads_as_words_on_what_floats_and_on_an_own_page() {
    use crate::tokens::menu::LIGHT_DESTRUCTIVE;
    let red = rgba(LIGHT_DESTRUCTIVE);
    assert_eq!(red.a, 1.);
    let floating = rgba(crate::tokens::floating::LIGHT_FILL);
    let on_float = over(rgb(LIGHT_FLOAT_MATERIAL), floating, floating.a);
    assert!(
        contrast(red, on_float) >= TEXT,
        "on what floats: {:.2}",
        contrast(red, on_float)
    );
    let page = rgba(crate::tokens::shell::LIGHT_OWN_PAGE);
    for glass in bar() {
        let palette = Palette::at(None, Tone::Light, glass);
        let [_, white] = palette.window();
        let ground = over(white, page, page.a);
        assert!(
            contrast(red, ground) >= TEXT,
            "on an own page at {glass}: {:.2}",
            contrast(red, ground)
        );
    }
}

#[test]
fn the_main_buttons_label_reads_on_its_ink_in_every_state() {
    for tone in [Tone::Dark, Tone::Light] {
        let palette = Palette::of(None, tone);
        let label = palette.other_ink();
        let (hovered, pressed) = ink_states(palette.ink, label);
        for (state, fill) in [
            ("rest", palette.ink),
            ("hovered", hovered),
            ("pressed", pressed),
        ] {
            assert!(
                contrast(label, fill) >= 4.5,
                "{tone:?} {state}: {:.2}",
                contrast(label, fill)
            );
        }
    }
}

#[test]
fn a_waiting_threads_amber_reads_as_words_on_the_sidebar() {
    for tone in [Tone::Dark, Tone::Light] {
        for glass in bar() {
            let palette = Palette::at(None, tone, glass);
            let amber = palette.needs_you;
            for ground in Window::of_none(tone, glass).samples(0.) {
                assert!(
                    contrast(amber, ground) >= TEXT,
                    "{tone:?} at {glass}: {:.2} on {ground:?}",
                    contrast(amber, ground)
                );
            }
        }
    }
}
