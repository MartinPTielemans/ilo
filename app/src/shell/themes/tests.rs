use std::rc::Rc;

use gpui::{Entity, TestAppContext, VisualTestContext, px, size};

use super::*;
use crate::shell::recorder::Recorder;
use crate::theme::DEFAULT_INTENSITY;

fn shell(
    color: Option<u32>,
    theme: Option<Theme>,
    cx: &mut TestAppContext,
) -> (Entity<Shell>, &mut VisualTestContext) {
    let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(Rc::new(Recorder::default()), cx));
    shell.update(cx, |shell, cx| {
        shell.set_spaces(vec![entry(color, theme)], cx);
        shell.set_space(1, cx);
    });
    cx.run_until_parked();
    shell.update(cx, |shell, _| shell.viewport = size(px(1800.), px(1130.)));
    (shell, cx)
}

fn entry(color: Option<u32>, theme: Option<Theme>) -> crate::shell::SpaceEntry {
    let text = theme.map_or(String::new(), |theme| theme.to_text());
    (
        1,
        "Space".into(),
        color,
        1,
        "".into(),
        "".into(),
        text.into(),
    )
}

fn rgb_of(color: Rgba) -> u32 {
    crate::theme::packed(color)
}

#[gpui::test]
fn a_theme_of_one_colour_at_its_start_looks_as_the_colour_alone(cx: &mut TestAppContext) {
    let theme = Theme::at(0.3, -0.5);
    let color = theme.main_color();
    let (alone, cx) = shell(Some(color), None, cx);
    let before = alone.update(cx, |shell, _| shell.window_fill());
    alone.update(cx, |shell, cx| {
        shell.set_spaces(vec![entry(Some(color), Some(theme))], cx)
    });
    let after = alone.update(cx, |shell, _| shell.window_fill());
    assert_eq!(before, after);
}

#[gpui::test]
fn a_spaces_colour_is_its_main_colour_flat_at_the_tint(cx: &mut TestAppContext) {
    let theme = Theme::at(0.6, 0.).with_count(2);
    let main = theme.colors()[0];
    let (shell, cx) = shell(Some(main), Some(theme), cx);
    shell.update(cx, |shell, cx| {
        let palette = shell.palette_of(1);
        let tint = shell.space_color_of(1);
        assert_eq!(tint, palette.space_tint);
        assert_eq!(rgb_of(tint), main);
        let alpha = match palette.tone {
            Tone::Dark => crate::tokens::palette::SPACE_TINT,
            Tone::Light => crate::tokens::palette::LIGHT_SPACE_TINT,
        };
        assert_eq!(tint.a, alpha);
        shell.set_sidebar_right(true, cx);
        assert_eq!(shell.space_color_of(1), tint);
    });
}

#[gpui::test]
fn intensity_washes_the_colours_out(cx: &mut TestAppContext) {
    let theme = Theme::at(0.3, 0.);
    let (shell, cx) = shell(Some(theme.main_color()), Some(theme), cx);
    shell.update(cx, |_, _| {
        let alpha = |intensity| {
            let theme = Theme { intensity, ..theme };
            Palette::of(Some(&theme), Tone::Dark).space_tint.a
        };
        assert!(alpha(0.) < alpha(0.24) && alpha(0.24) < alpha(DEFAULT_INTENSITY));
        assert!(alpha(DEFAULT_INTENSITY) < alpha(1.));
    });
}

#[gpui::test]
fn capture_mode_follows_the_windows_look(cx: &mut TestAppContext) {
    use crate::theme::Appearance;
    let host = Rc::new(Recorder::default());
    let browser = host.clone();
    let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
    let light = || host.capture_look.get().map(|(_, light)| light);
    for (system, theme, shown) in [
        (Tone::Dark, None, false),
        (Tone::Light, None, true),
        (
            Tone::Light,
            Some(Theme {
                appearance: Appearance::Dark,
                ..Theme::at(0.5, 0.)
            }),
            false,
        ),
        (Tone::Light, None, true),
    ] {
        shell.update(cx, |shell, cx| {
            shell.force_tone(Some(system));
            shell.set_spaces(
                vec![entry(theme.map(|theme| theme.main_color()), theme)],
                cx,
            );
            shell.set_space(1, cx);
        });
        cx.run_until_parked();
        assert_eq!(
            light(),
            Some(shown),
            "with the system {system:?} and the theme {theme:?}"
        );
    }
}

#[gpui::test]
fn the_apps_appearance_stands_in_for_the_systems(cx: &mut TestAppContext) {
    use crate::shell::commands::{Command, ShellHandle, bar_commands};
    use crate::theme::Appearance;
    let host = Rc::new(Recorder::default());
    let browser = host.clone();
    let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
    shell.update(cx, |shell, cx| {
        shell.set_spaces(vec![entry(None, None)], cx);
        shell.set_space(1, cx);
    });
    cx.update(|_, cx| cx.set_global(ShellHandle(shell.downgrade())));
    let tone = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        shell.read_with(cx, |shell, _| shell.palette.tone)
    };
    let system = tone(cx);
    for (appearance, shown) in [
        (Appearance::Dark, Tone::Dark),
        (Appearance::Light, Tone::Light),
        (Appearance::Automatic, system),
    ] {
        shell.update(cx, |shell, cx| {
            shell.run(Command::Appearance(appearance), "ui", cx)
        });
        assert_eq!(
            tone(cx),
            shown,
            "{appearance:?} drew the window {:?}",
            tone(cx)
        );
        assert_eq!(host.appearance.get(), Some(appearance));
        assert_eq!(host.menu_bar.borrow().appearance, appearance);
        let offered = cx.update(|_, cx| bar_commands("appearance", cx));
        let offered: Vec<Command> = offered.iter().map(|row| row.command).collect();
        let others: Vec<Command> = (Appearance::ALL.into_iter())
            .filter(|&each| each != appearance)
            .map(Command::Appearance)
            .collect();
        assert_eq!(offered, others);
    }
    let light = Theme {
        appearance: Appearance::Light,
        ..Theme::at(0.5, 0.)
    };
    shell.update(cx, |shell, cx| {
        shell.run(Command::Appearance(Appearance::Dark), "ui", cx);
        shell.set_spaces(vec![entry(Some(light.main_color()), Some(light))], cx);
    });
    assert_eq!(
        tone(cx),
        Tone::Light,
        "a theme's own appearance gave way to the app's"
    );
}

#[gpui::test]
fn the_window_is_opaque_where_nothing_blurs_what_is_behind_it(cx: &mut TestAppContext) {
    let (shell, cx) = shell(None, None, cx);
    let blurred = shell.update(cx, |shell, _| shell.blurred);
    assert_eq!(
        blurred,
        cfg!(target_os = "macos"),
        "only the Mac's material blurs"
    );
    for tone in [Tone::Dark, Tone::Light] {
        shell.update(cx, |shell, cx| {
            shell.force_tone(Some(tone));
            cx.notify();
        });
        cx.run_until_parked();
        shell.update(cx, |shell, _| {
            let tint = shell.palette.tint;
            assert!(tint.a < 1., "the {tone:?} tint is see-through: {tint:?}");
            shell.blurred = true;
            assert_eq!(shell.window_tint(), tint, "{tone:?}, blurred");
            shell.blurred = false;
            let ground = shell.window_tint();
            assert_eq!(ground.a, 1., "{tone:?}: {ground:?}");
            let fill = shell.window_fill().to_rgb();
            let channels = |c: Rgba| [c.r, c.g, c.b, c.a];
            let same = channels(ground)
                .iter()
                .zip(channels(fill))
                .all(|(a, b)| (a - b).abs() < 1e-3);
            assert!(
                same,
                "{tone:?}: the window {ground:?}, the rows over it {fill:?}"
            );
        });
    }
}

#[gpui::test]
fn the_window_draws_again_at_each_transparency_level(cx: &mut TestAppContext) {
    use crate::transparency::{self, Transparency};
    let dir = std::env::temp_dir().join(format!("ilo-themes-level-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    cx.update(|cx| transparency::kept_in(dir.to_string_lossy().into_owned(), cx));
    let (shell, cx) = shell(None, None, cx);
    let tint = |level, cx: &mut VisualTestContext| {
        cx.update(|_, cx| transparency::set(level, cx));
        cx.run_until_parked();
        shell.update(cx, |shell, _| shell.palette.tint.a)
    };
    let standard = tint(Transparency::Standard, cx);
    let more = tint(Transparency::More, cx);
    let less = tint(Transparency::Less, cx);
    assert!(
        less > standard && standard > more,
        "{less} {standard} {more}"
    );
    assert_eq!(tint(Transparency::Standard, cx), standard, "and back");
    _ = std::fs::remove_dir_all(&dir);
}
