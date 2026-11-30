use std::{rc::Rc, sync::Arc};

use gpui::{Entity, Hsla, Image, TestAppContext, VisualTestContext};

use super::{Drawn, PANES, lift, stronger};
use crate::{
    palette::{Tone, composite, luminance, over},
    shell::{
        Command, Folders, PAGE_OUTLINES, Page, SHOWN_FILL, Shell, SidebarRight,
        browser::Split,
        favorites::{favorite_tint, tile_fill},
        recorder::Recorder,
        tile_theme::{MAIN_COLOURS_FOUND, main_colour},
    },
    theme::{self, Appearance},
    tokens::selected::pane::{DARK_TOP, HOVERED, LIGHT_FILL},
    tokens::shell::{
        FAVICON_SIZE, FAVICON_X, PAGE_OUTLINE, PAGE_OUTLINE_LIGHT, PLATE_HEIGHT, PLATE_INSET,
        TILE_TINT,
    },
};

const WHITE: u32 = 0xffffff;
const DARK: u32 = 0x1d1d21;
const BLUE: u32 = 0x336699;

fn window(cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext) {
    let host = Rc::new(Recorder::default());
    let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(host, cx));
    cx.update(|_, cx| cx.set_reduce_motion(true));
    shell.update(cx, |shell, cx| {
        shell.set_spaces(
            vec![(1, "One".into(), None, 1, "".into(), "".into(), "".into())],
            cx,
        );
        shell.set_space(1, cx);
        shell.set_favorites(vec![(20, 1)], cx);
        let split = Split {
            tabs: vec![12, 13],
            ..Split::default()
        };
        shell.set_tabs(
            1,
            vec![5],
            vec![10, 11, 12, 13],
            vec![split],
            Folders::default(),
            cx,
        );
        for (tab, rgb) in [
            (10, [220, 40, 50]),
            (11, [40, 90, 220]),
            (12, [30, 170, 80]),
            (13, [240, 150, 20]),
        ] {
            shell.set_favicon(tab, Some(disc(rgb)), cx);
        }
        shell.set_selected(10, cx);
    });
    cx.run_until_parked();
    (shell, cx)
}

fn icon(paint: impl Fn(u32, u32) -> [u8; 4]) -> Arc<Image> {
    let image = image::RgbaImage::from_fn(32, 32, |x, y| image::Rgba(paint(x, y)));
    let mut png = Vec::new();
    (image.write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)).expect("a PNG");
    Arc::new(Image::from_bytes(gpui::ImageFormat::Png, png))
}

fn disc([r, g, b]: [u8; 3]) -> Arc<Image> {
    icon(move |x, y| {
        let inside = (x as f32 - 15.5).hypot(y as f32 - 15.5) <= 13.;
        if inside { [r, g, b, 255] } else { [0; 4] }
    })
}

fn drawn(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> (Vec<Drawn>, Option<Hsla>) {
    PANES.take();
    SHOWN_FILL.set(None);
    shell.update(cx, |_, cx| cx.notify());
    cx.run_until_parked();
    let mut panes = PANES.take();
    panes.dedup();
    (panes, SHOWN_FILL.take())
}

fn the_pane(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> Drawn {
    let (panes, plain) = drawn(shell, cx);
    assert_eq!(panes.len(), 1, "one pane, not {panes:?}");
    assert_eq!(plain, None, "a plain plate with the pane");
    panes[0]
}

fn select(shell: &Entity<Shell>, cx: &mut VisualTestContext, tab: u64) {
    shell.update(cx, |shell, cx| shell.set_selected(tab, cx));
}

fn show(shell: &Entity<Shell>, cx: &mut VisualTestContext, tab: u64, color: Option<u32>) {
    shell.update(cx, |shell, cx| {
        shell.set_selected(tab, cx);
        shell.set_tab_background(tab, color, cx);
    });
}

fn hex(color: Hsla) -> u32 {
    theme::packed(color.to_rgb())
}

fn is([r, g, b]: [f32; 3], rgb: [u8; 3]) -> bool {
    [r, g, b]
        .iter()
        .zip(rgb)
        .all(|(c, want)| (c * 255. - want as f32).abs() <= 1.)
}

const ICON_MIDDLE: f32 = FAVICON_X - PLATE_INSET + FAVICON_SIZE / 2.;

#[gpui::test]
fn the_open_tabs_line_is_the_pane_in_its_plates_place_in_either_look(cx: &mut TestAppContext) {
    let (shell, cx) = window(cx);
    for appearance in [Appearance::Dark, Appearance::Light] {
        shell.update(cx, |shell, cx| {
            shell.run(Command::Appearance(appearance), "ui", cx)
        });
        cx.run_until_parked();
        let pane = the_pane(&shell, cx);
        let (width, page, tone) = shell.read_with(cx, |shell, _| {
            (shell.width(), shell.card_left(), shell.palette.tone)
        });
        assert_eq!(pane.look.tone, tone, "{appearance:?}");
        assert_eq!(f32::from(pane.shape.left()), PLATE_INSET, "{appearance:?}");
        assert_eq!(f32::from(pane.shape.right()), width - PLATE_INSET);
        assert!(f32::from(pane.shape.right()) < page);
        assert_eq!(f32::from(pane.shape.size.height), PLATE_HEIGHT);
    }
}

#[gpui::test]
fn only_the_open_tabs_line_is_the_pane_as_tabs_switch(cx: &mut TestAppContext) {
    let (shell, cx) = window(cx);
    let first = the_pane(&shell, cx);
    select(&shell, cx, 11);
    let second = the_pane(&shell, cx);
    assert!(second.shape.top() > first.shape.top());
    assert_eq!(second.shape.size, first.shape.size);
    assert!(is(second.look.glow.expect("its light").0, [40, 90, 220]));
}

#[gpui::test]
fn an_open_pinned_line_is_the_pane_as_a_tabs_is(cx: &mut TestAppContext) {
    let (shell, cx) = window(cx);
    select(&shell, cx, 5);
    let pane = the_pane(&shell, cx);
    let width = shell.read_with(cx, |shell, _| shell.width());
    assert_eq!(f32::from(pane.shape.left()), PLATE_INSET);
    assert_eq!(f32::from(pane.shape.right()), width - PLATE_INSET);
}

#[gpui::test]
fn an_open_split_views_line_is_the_pane_with_no_light(cx: &mut TestAppContext) {
    let (shell, cx) = window(cx);
    for tab in [12, 13] {
        select(&shell, cx, tab);
        let pane = the_pane(&shell, cx);
        assert_eq!(pane.look.glow, None, "tab {tab}");
        assert_eq!(f32::from(pane.shape.left()), PLATE_INSET, "tab {tab}");
    }
}

#[gpui::test]
fn the_light_is_the_icons_main_colour_behind_the_icon(cx: &mut TestAppContext) {
    let (shell, cx) = window(cx);
    let (colour, middle) = the_pane(&shell, cx).look.glow.expect("its light");
    assert!(is(colour, [220, 40, 50]), "{colour:?}");
    assert_eq!(middle, ICON_MIDDLE);
    shell.update(cx, |shell, cx| {
        let page = Page {
            icon: "🍋".into(),
            ..Page::default()
        };
        shell.set_page(10, page, cx);
    });
    assert_eq!(the_pane(&shell, cx).look.glow, None);
}

#[gpui::test]
fn an_icon_of_no_colour_gives_no_light(cx: &mut TestAppContext) {
    let (shell, cx) = window(cx);
    for rgb in [[0, 0, 0], [255, 255, 255], [128, 128, 128], [30, 32, 36]] {
        shell.update(cx, |shell, cx| shell.set_favicon(10, Some(disc(rgb)), cx));
        let pane = the_pane(&shell, cx);
        assert_eq!(pane.look.glow, None, "{rgb:?}");
    }
    shell.update(cx, |shell, cx| shell.set_favicon(10, None, cx));
    assert_eq!(the_pane(&shell, cx).look.glow, None);
}

#[test]
fn the_main_colour_is_the_most_common_hue_not_the_mean() {
    let dotted = icon(
        |x, y| match (x % 4 == 0 && y % 4 == 0, x > 1 && x < 30 && y > 1) {
            (true, true) => [30, 60, 230, 255],
            (false, true) => [210, 30, 40, 255],
            _ => [0; 4],
        },
    );
    let colour = main_colour(&dotted).expect("a main colour");
    assert!(is(colour, [210, 30, 40]), "{colour:?}");
    let scattered = icon(|x, y| {
        let hue = ((x + y * 32) % 12) as f32 / 12. + 1. / 24.;
        let rgb = gpui::hsla(hue, 1., 0.5, 1.).to_rgb();
        let [r, g, b] = [rgb.r, rgb.g, rgb.b].map(|c| (c * 255.).round() as u8);
        [r, g, b, 255]
    });
    assert_eq!(main_colour(&scattered), None);
}

#[gpui::test]
fn switching_tabs_decodes_each_icon_once(cx: &mut TestAppContext) {
    let (shell, cx) = window(cx);
    drawn(&shell, cx);
    select(&shell, cx, 11);
    drawn(&shell, cx);
    let found = MAIN_COLOURS_FOUND.get();
    for _ in 0..5 {
        for tab in [10, 11] {
            select(&shell, cx, tab);
            drawn(&shell, cx);
        }
    }
    assert_eq!(MAIN_COLOURS_FOUND.get(), found);
}

#[gpui::test]
fn under_the_pointer_the_pane_is_a_step_stronger(_: &mut TestAppContext) {
    for color in [DARK_TOP, LIGHT_FILL] {
        let rest = stronger(color, 0., 1.);
        let under = stronger(color, 1., 1.);
        assert_eq!(Hsla::from(gpui::rgba(color)), rest);
        assert!((under.a - rest.a - HOVERED).abs() < 1e-6);
        assert_eq!((under.h, under.s, under.l), (rest.h, rest.s, rest.l));
    }
}

#[gpui::test]
fn a_line_the_page_isnt_beside_keeps_the_plain_plate(cx: &mut TestAppContext) {
    let (shell, cx) = window(cx);
    assert_eq!(drawn(&shell, cx).0.len(), 1);
    shell.update(cx, |shell, cx| {
        let page = Page {
            url: "http://localhost:3000/".into(),
            developer_mode: true,
            ..Page::default()
        };
        shell.set_page(10, page, cx);
    });
    let shown = shell.read_with(cx, |shell, _| shell.palette.shown(0.));
    assert_eq!(drawn(&shell, cx), (vec![], Some(shown)));
    shell.update(cx, |shell, cx| shell.set_page(10, Page::default(), cx));
    assert_eq!(drawn(&shell, cx).0.len(), 1);
    shell.update(cx, |shell, cx| shell.run(Command::ToggleSidebar, "key", cx));
    cx.run_until_parked();
    assert!(!shell.read_with(cx, |shell, _| shell.pane_shows()));
    assert_eq!(drawn(&shell, cx).0, vec![]);
}

#[gpui::test]
fn with_the_sidebar_on_the_right_the_pane_keeps_both_its_insets(cx: &mut TestAppContext) {
    let (shell, cx) = window(cx);
    cx.update(|_, cx| cx.set_global(SidebarRight(true)));
    let pane = the_pane(&shell, cx);
    let (left, width) = shell.read_with(cx, |shell, _| (shell.column_x(), shell.width()));
    assert_eq!(f32::from(pane.shape.left()), left + PLATE_INSET);
    assert_eq!(f32::from(pane.shape.right()), left + width - PLATE_INSET);
    assert_eq!(pane.look.glow.map(|glow| glow.1), Some(ICON_MIDDLE));
}

#[gpui::test]
fn a_pages_colour_doesnt_reach_its_tabs_line(cx: &mut TestAppContext) {
    let (shell, cx) = window(cx);
    let plain = the_pane(&shell, cx);
    for color in [WHITE, DARK, BLUE] {
        show(&shell, cx, 10, Some(color));
        assert_eq!(the_pane(&shell, cx), plain, "{color:06x}");
    }
}

#[gpui::test]
fn nothing_of_the_page_area_moves_for_its_tabs_pane(cx: &mut TestAppContext) {
    let (shell, cx) = window(cx);
    let viewport = cx.update(|window, _| window.viewport_size());
    for right in [false, true] {
        cx.update(|_, cx| cx.set_global(SidebarRight(right)));
        for color in [None, Some(WHITE), Some(DARK), Some(BLUE)] {
            show(&shell, cx, 10, color);
            PAGE_OUTLINES.take();
            drawn(&shell, cx);
            let lines = PAGE_OUTLINES.take();
            let (frame, corner, radius, tone) = shell.read_with(cx, |shell, _| {
                let (frame, corner) = shell.page_frame(viewport);
                (frame, corner, shell.card_radius(), shell.palette.tone)
            });
            assert_eq!(corner, radius, "{color:?}, right {right}");
            let line: Hsla = match tone {
                Tone::Dark => gpui::rgba(PAGE_OUTLINE).into(),
                Tone::Light => gpui::rgba(PAGE_OUTLINE_LIGHT).into(),
            };
            assert_eq!(
                lines,
                [(frame, radius, Some(right), line)],
                "{color:?}, right {right}"
            );
        }
    }
}

fn red_player() -> Arc<Image> {
    icon(|x, y| {
        let (x, y) = (x as f32, y as f32);
        let in_box = (2.0..30.).contains(&x) && (7.0..25.).contains(&y);
        let mark = x >= 12. && x <= 21. && (y - 16.).abs() <= (21. - x) / 2.;
        match (in_box, mark) {
            (true, true) => [255, 255, 255, 255],
            (true, false) => [255, 0, 0, 255],
            _ => [0; 4],
        }
    })
}

fn four_colours() -> Arc<Image> {
    icon(|x, y| match (x < 18, y < 16) {
        (true, _) => [66, 133, 244, 255],
        (false, true) => [234, 67, 53, 255],
        (false, false) if y < 24 => [251, 188, 5, 255],
        _ => [52, 168, 83, 255],
    })
}

fn monochrome() -> Arc<Image> {
    icon(|x, y| {
        let d = (x as f32 - 15.5).hypot(y as f32 - 15.5);
        match d {
            d if d <= 7. => [255, 255, 255, 255],
            d if d <= 14. => [24, 23, 23, 255],
            _ => [0; 4],
        }
    })
}

#[test]
fn the_main_colour_of_a_red_player_a_four_colour_icon_and_a_black_mark() {
    let red = main_colour(&red_player()).expect("the player's red");
    assert!(is(red, [255, 0, 0]), "{red:?}");
    let blue = main_colour(&four_colours()).expect("the most common colour");
    assert!(is(blue, [66, 133, 244]), "{blue:?}");
    assert_eq!(main_colour(&monochrome()), None);
}

fn away(shell: &mut Shell, tab: u64, away: bool, cx: &mut gpui::Context<Shell>) {
    let page = Page {
        away_from_pinned_url: away,
        ..shell.page(tab).clone()
    };
    shell.set_page(tab, page, cx);
}

#[gpui::test]
fn a_favorites_tint_stays_its_pinned_pages_as_the_site_swaps_favicons(cx: &mut TestAppContext) {
    let (shell, cx) = window(cx);
    for appearance in [Appearance::Light, Appearance::Dark] {
        shell.update(cx, |shell, cx| {
            shell.run(Command::Appearance(appearance), "ui", cx);
            shell
                .browser
                .set_pinned_url(20, &format!("https://a-{appearance:?}.test/"), cx);
            shell.set_favicon(20, None, cx);
            shell.set_favicon(20, Some(disc([40, 90, 220])), cx);
            away(shell, 20, false, cx);
            shell.set_selected(20, cx);
        });
        let tile =
            |cx: &mut VisualTestContext| shell.read_with(cx, |shell, _| shell.resting_tile(20).0);
        let site = tile(cx);
        shell.update(cx, |shell, cx| {
            away(shell, 20, true, cx);
            shell.set_favicon(20, Some(disc([250, 204, 21])), cx);
        });
        assert_eq!(
            tile(cx),
            site,
            "{appearance:?}: a swapped favicon on another page"
        );
        shell.update(cx, |shell, cx| {
            shell
                .browser
                .set_pinned_url(20, &format!("https://b-{appearance:?}.test/"), cx);
            away(shell, 20, false, cx);
        });
        let moved = tile(cx);
        assert_ne!(
            moved, site,
            "{appearance:?}: a new pinned page, a new site colour"
        );
    }
}

#[gpui::test]
fn a_favorite_restored_away_takes_its_colour_on_returning_to_its_pinned_page(
    cx: &mut TestAppContext,
) {
    let (shell, cx) = window(cx);
    shell.update(cx, |shell, cx| {
        shell.browser.set_pinned_url(20, "https://a.test/", cx);
        away(shell, 20, true, cx);
        shell.set_favicon(20, Some(disc([40, 90, 220])), cx);
        shell.set_selected(20, cx);
    });
    let tile =
        |cx: &mut VisualTestContext| shell.read_with(cx, |shell, _| shell.resting_tile(20).0);
    let plain = shell.read_with(cx, |shell, _| Hsla::from(lift(shell.palette.tone, 0.)));
    assert_eq!(tile(cx), plain);
    shell.update(cx, |shell, cx| away(shell, 20, false, cx));
    assert_ne!(tile(cx), plain);
}

#[gpui::test]
fn the_shown_favorite_is_tinted_by_its_icon_and_the_others_are_plain(cx: &mut TestAppContext) {
    let (shell, cx) = window(cx);
    shell.update(cx, |shell, cx| {
        shell.set_favorites(vec![(20, 1), (21, 1)], cx);
        shell.set_favicon(21, Some(disc([40, 90, 220])), cx);
    });
    let red = [255, 0, 0];
    let yellow = [250, 204, 21];
    let cases = [
        (Appearance::Light, red),
        (Appearance::Dark, yellow),
        (Appearance::Dark, red),
    ];
    for (n, (appearance, colour)) in cases.into_iter().enumerate() {
        shell.update(cx, |shell, cx| {
            shell.run(Command::Appearance(appearance), "ui", cx);
            shell
                .browser
                .set_pinned_url(20, &format!("https://{n}.test/"), cx);
            shell.set_favicon(20, Some(disc(colour)), cx);
            away(shell, 20, false, cx);
            shell.set_selected(20, cx);
        });
        cx.run_until_parked();
        let (shown, other, plain, idle, backdrops) = shell.read_with(cx, |shell, _| {
            (
                shell.resting_tile(20),
                shell.resting_tile(21),
                Hsla::from(lift(shell.palette.tone, 0.)),
                tile_fill(&shell.palette, false, 0.),
                shell.palette.over_backdrops(shell.space_color()),
            )
        });
        let case = format!("{appearance:?} {colour:?}");
        assert_eq!(shown.2.a, 0., "{case}: the shown favourite has no ring");
        assert_eq!(other.0, idle, "{case}: a favourite not shown is plain");
        assert_ne!(shown.0, plain, "{case}: the shown favourite is tinted");
        let icon = gpui::rgb(u32::from_be_bytes([0, colour[0], colour[1], colour[2]]));
        for backdrop in backdrops {
            let on = |fill: Hsla| Hsla::from(backdrop).blend(fill).to_rgb();
            let (tile, pane) = (on(shown.0), on(plain));
            assert_ne!(
                hex(tile.into()),
                hex(icon.into()),
                "{case}: never the raw colour"
            );
            let towards =
                |c: gpui::Rgba| (c.r - icon.r).abs() + (c.g - icon.g).abs() + (c.b - icon.b).abs();
            assert!(
                towards(tile) < towards(pane),
                "{case}: {tile:?} on {backdrop:?}"
            );
            let (lit, unshown) = (luminance(tile), luminance(on(other.0)));
            assert!(
                lit >= unshown,
                "{case}: shown {lit:.3} under {unshown:.3} on {backdrop:?}"
            );
        }
    }
    shell.update(cx, |shell, cx| {
        shell.browser.set_pinned_url(20, "https://mono.test/", cx);
        shell.set_favicon(20, Some(monochrome()), cx);
        away(shell, 20, false, cx);
    });
    let (shown, plain) = shell.read_with(cx, |shell, _| {
        (
            shell.resting_tile(20).0,
            Hsla::from(lift(shell.palette.tone, 0.)),
        )
    });
    assert_eq!(shown, plain);
}

#[gpui::test]
fn a_shown_favorite_is_never_darker_than_the_others(cx: &mut TestAppContext) {
    let (shell, cx) = window(cx);
    shell.update(cx, |shell, cx| {
        shell.set_favorites(vec![(20, 1), (21, 1)], cx);
        shell.set_favicon(21, Some(disc([40, 90, 220])), cx);
    });
    let mut sites = 0;
    for appearance in [Appearance::Dark, Appearance::Light] {
        for (name, icon) in [("white mark", monochrome()), ("red player", red_player())] {
            sites += 1;
            shell.update(cx, |shell, cx| {
                shell.run(Command::Appearance(appearance), "ui", cx);
                shell
                    .browser
                    .set_pinned_url(20, &format!("https://{sites}.test/"), cx);
                shell.set_favicon(20, Some(icon), cx);
                away(shell, 20, false, cx);
                shell.set_selected(20, cx);
            });
            cx.run_until_parked();
            shell.read_with(cx, |shell, _| {
                let (shown, other) = (shell.resting_tile(20).0, shell.resting_tile(21).0);
                for backdrop in shell.palette.over_backdrops(shell.space_color()) {
                    let on = |fill: Hsla| luminance(Hsla::from(backdrop).blend(fill).to_rgb());
                    assert!(
                        on(shown) >= on(other),
                        "{appearance:?}, {name}: shown {:.3} under {:.3} on {backdrop:?}",
                        on(shown),
                        on(other)
                    );
                }
            });
        }
    }
}

#[gpui::test]
fn every_tint_leaves_the_tile_lifted_and_red_lights_a_dark_tile_fully(cx: &mut TestAppContext) {
    let (shell, cx) = window(cx);
    for appearance in [Appearance::Dark, Appearance::Light] {
        shell.update(cx, |shell, cx| {
            shell.run(Command::Appearance(appearance), "ui", cx)
        });
        cx.run_until_parked();
        shell.read_with(cx, |shell, _| {
            let palette = &shell.palette;
            let backdrops = palette.over_backdrops(shell.space_color());
            let (shown, idle) = (lift(palette.tone, 0.), tile_fill(palette, false, 0.));
            let mut tinted = 0;
            for hue in 0..36 {
                for (s, l) in [(1., 0.5), (0.7, 0.4), (0.9, 0.65), (0.5, 0.3)] {
                    let colour = gpui::hsla(hue as f32 / 36., s, l, 1.).to_rgb();
                    let rgb = [colour.r, colour.g, colour.b];
                    let Some(amount) = favorite_tint(rgb, palette, backdrops) else {
                        continue;
                    };
                    tinted += 1;
                    for backdrop in backdrops {
                        let tile = over(composite(backdrop, shown), colour, amount);
                        let floor = luminance(composite(backdrop, idle.to_rgb()));
                        assert!(luminance(tile) >= floor, "{appearance:?} {colour:?}");
                    }
                }
            }
            assert!(tinted > 0, "{appearance:?}: some colours tint");
            let red = favorite_tint([1., 0., 0.], palette, backdrops);
            match appearance {
                Appearance::Dark => assert_eq!(red, Some(TILE_TINT), "dark"),
                _ => assert!(red.is_some_and(|red| red < 0.1), "light: {red:?}"),
            }
        });
    }
}

#[gpui::test]
fn the_colour_is_found_once_per_icon_when_it_arrives(cx: &mut TestAppContext) {
    let (shell, cx) = window(cx);
    let before = MAIN_COLOURS_FOUND.get();
    shell.update(cx, |shell, cx| {
        shell.set_favicon(11, Some(red_player()), cx)
    });
    assert_eq!(MAIN_COLOURS_FOUND.get(), before + 1);
    shell.update(cx, |shell, cx| {
        shell.set_favorites(vec![(20, 1)], cx);
        shell.set_favicon(20, Some(red_player()), cx);
    });
    assert_eq!(MAIN_COLOURS_FOUND.get(), before + 1);
    let found = MAIN_COLOURS_FOUND.get();
    for _ in 0..5 {
        for tab in [10, 11, 20, 12, 5] {
            select(&shell, cx, tab);
            drawn(&shell, cx);
        }
    }
    assert_eq!(MAIN_COLOURS_FOUND.get(), found);
}
