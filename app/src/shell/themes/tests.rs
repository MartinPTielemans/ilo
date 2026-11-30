use std::rc::Rc;

use gpui::{Entity, TestAppContext, VisualTestContext, point, px, size};

use super::*;
use crate::shell::recorder::Recorder;
use crate::theme::DEFAULT_INTENSITY;

const BLUE: u32 = 0x3d81f9;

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
fn the_picker_s_theme_shows_at_once_and_gives_way_to_the_kept_one(cx: &mut TestAppContext) {
    let (shell, cx) = shell(Some(BLUE), None, cx);
    let made = Theme::at(-0.4, 0.2).with_count(2);
    shell.update(cx, |shell, cx| {
        shell.theme_changed(1, made, false, cx);
        assert_eq!(shell.theme_of(1), Some(made));
        shell.set_spaces(vec![entry(Some(made.main_color()), None)], cx);
        assert_eq!(shell.theme_of(1), Some(made));
        shell.set_spaces(vec![entry(Some(made.main_color()), Some(made))], cx);
        assert_eq!(shell.theme_preview, None);
        assert_eq!(
            shell.theme_of(1).map(|theme| theme.to_text()),
            Some(made.to_text())
        );
    });
}

#[gpui::test]
fn remove_theme_color_takes_the_space_back_to_the_accent(cx: &mut TestAppContext) {
    let host = Rc::new(Recorder::default());
    let browser = host.clone();
    let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
    let theme = Theme::at(0.5, 0.).with_count(2);
    shell.update(cx, |shell, cx| {
        shell.set_spaces(vec![entry(Some(theme.main_color()), Some(theme))], cx);
        shell.set_space(1, cx);
        shell.space_menu(1, point(px(100.), px(112.)), cx);
    });
    host.take();
    cx.update(|_, cx| host.choose("Remove Theme Color", cx));
    assert_eq!(host.take(), ["space theme 1 none", "space color 1 none"]);
    shell.update(cx, |shell, cx| {
        shell.set_spaces(vec![entry(None, None)], cx);
        assert_eq!(shell.theme_of(1), None);
        shell.space_menu(1, point(px(100.), px(112.)), cx);
    });
    let titles = host.menus.borrow().last().cloned().unwrap_or_default();
    assert!(titles.iter().any(|(title, _)| title == "Edit Theme Color…"));
    assert!(
        !titles
            .iter()
            .any(|(title, _)| title == "Remove Theme Color")
    );
}

#[gpui::test]
fn the_menu_takes_the_windows_look(cx: &mut TestAppContext) {
    use crate::menu::Highlight;
    use crate::theme::Appearance;
    let host = Rc::new(Recorder::default());
    let browser = host.clone();
    let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
    let themed = |appearance| Theme {
        appearance,
        ..Theme::at(0.5, 0.)
    };
    let shown = [
        (Appearance::Light, None, Tone::Light),
        (Appearance::Dark, None, Tone::Dark),
        (Appearance::Automatic, Some(Tone::Dark), Tone::Dark),
        (Appearance::Automatic, Some(Tone::Light), Tone::Light),
    ];
    for (appearance, system, _) in shown {
        let theme = themed(appearance);
        shell.update(cx, |shell, cx| {
            shell.force_tone(system);
            shell.set_spaces(vec![entry(Some(theme.main_color()), Some(theme))], cx);
            shell.set_space(1, cx);
        });
        cx.run_until_parked();
        shell.update(cx, |shell, cx| {
            shell.space_menu(1, point(px(100.), px(112.)), cx)
        });
    }
    let looks = host.menu_looks.borrow();
    let tones = shown.map(|(_, _, tone)| tone);
    assert_eq!(
        looks.iter().map(|look| look.light).collect::<Vec<_>>(),
        tones.map(|tone| tone == Tone::Light)
    );
    let accents = shown
        .map(|(appearance, _, tone)| Highlight::of(&Palette::of(Some(&themed(appearance)), tone)));
    assert_eq!(
        looks.iter().map(|look| look.accent).collect::<Vec<_>>(),
        accents
    );
    assert_ne!(
        accents[0].fill, accents[1].fill,
        "the light look's accent is the dark one's"
    );
    assert_ne!(
        accents[1].fill,
        Highlight::of(&Palette::default()).fill,
        "the theme's accent is a Space's with none"
    );
    let entries = host.entries.borrow();
    let [.., line, delete] = &entries[..] else {
        panic!("no menu")
    };
    assert_eq!(
        (line.title.as_ref(), delete.title.as_ref()),
        ("", "Delete Space")
    );
    assert!(delete.destructive && line.parent.is_none());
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

fn recorded(
    color: Option<u32>,
    theme: Option<Theme>,
    cx: &mut TestAppContext,
) -> (Entity<Shell>, Rc<Recorder>, &mut VisualTestContext) {
    let host = Rc::new(Recorder::default());
    let browser = host.clone();
    let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
    shell.update(cx, |shell, cx| {
        shell.set_spaces(vec![entry(color, theme)], cx);
        shell.set_space(1, cx);
    });
    host.take_edits();
    (shell, host, cx)
}

fn gives(theme: Option<Theme>) -> [String; 2] {
    match theme {
        Some(theme) => [
            format!("theme 1 {}", theme.to_text()),
            format!("color 1 Some({})", theme.main_color()),
        ],
        None => ["theme 1 none".into(), "color 1 None".into()],
    }
}

#[gpui::test]
fn a_picked_theme_undoes_to_the_accent_and_redoes(cx: &mut TestAppContext) {
    let (shell, host, cx) = recorded(None, None, cx);
    let made = Theme::at(-0.4, 0.2).with_count(2);
    shell.update(cx, |shell, cx| shell.theme_changed(1, made, true, cx));
    assert_eq!(host.take_edits(), gives(Some(made)));
    shell.update(cx, |shell, cx| {
        assert_eq!(shell.history.titles(), (Some("Change Theme Color"), None));
        shell.set_spaces(vec![entry(Some(made.main_color()), Some(made))], cx);
        assert!(shell.undo(cx));
    });
    assert_eq!(host.take_edits(), gives(None));
    shell.update(cx, |shell, cx| {
        shell.set_spaces(vec![entry(None, None)], cx);
        assert_eq!(shell.theme_of(1), None);
        assert!(shell.redo(cx));
    });
    assert_eq!(host.take_edits(), gives(Some(made)));
}

#[gpui::test]
fn a_drag_in_the_picker_undoes_as_one_step(cx: &mut TestAppContext) {
    let before = Theme::at(0.5, 0.).with_count(2);
    let (shell, host, cx) = recorded(Some(before.main_color()), Some(before), cx);
    let frames = [0.2, 0.3, 0.4].map(|intensity| Theme {
        intensity,
        ..before
    });
    shell.update(cx, |shell, cx| {
        for frame in frames {
            shell.theme_changed(1, frame, false, cx);
        }
        assert_eq!(shell.theme_of(1), Some(frames[2]));
        shell.theme_changed(1, frames[2], true, cx);
    });
    assert_eq!(host.take_edits(), gives(Some(frames[2])));
    shell.update(cx, |shell, cx| {
        shell.set_spaces(vec![entry(Some(before.main_color()), Some(frames[2]))], cx);
        assert!(shell.undo(cx));
        assert!(!shell.undo(cx));
    });
    assert_eq!(host.take_edits(), gives(Some(before)));
}

#[gpui::test]
fn remove_theme_color_undoes(cx: &mut TestAppContext) {
    let theme = Theme::at(0.5, 0.).with_count(3);
    let (shell, host, cx) = recorded(Some(theme.main_color()), Some(theme), cx);
    shell.update(cx, |shell, cx| {
        shell.space_menu(1, point(px(100.), px(112.)), cx)
    });
    cx.update(|_, cx| host.choose("Remove Theme Color", cx));
    assert_eq!(host.take_edits(), gives(None));
    shell.update(cx, |shell, cx| {
        assert_eq!(shell.history.titles(), (Some("Remove Theme Color"), None));
        shell.set_spaces(vec![entry(None, None)], cx);
        assert!(shell.undo(cx));
    });
    assert_eq!(host.take_edits(), gives(Some(theme)));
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

#[gpui::test]
fn developer_mode_leaves_the_shown_tabs_plate_as_it_is(cx: &mut TestAppContext) {
    use crate::shell::commands::Command;
    use crate::shell::{Folders, PLATE_RADIUS, Page, SHOWN_FILL, developer_outline};
    use crate::theme::Appearance;
    use crate::transparency::{self, Transparency};
    let dir = std::env::temp_dir().join(format!("ilo-themes-developer-{}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    cx.update(|cx| transparency::kept_in(dir.to_string_lossy().into_owned(), cx));
    let (shell, cx) = shell(None, None, cx);
    shell.update(cx, |shell, cx| {
        shell.set_tabs(1, Vec::new(), vec![1], Vec::new(), Folders::default(), cx);
        shell.set_selected(1, cx);
    });
    let laid = |developer_mode, cx: &mut VisualTestContext| {
        SHOWN_FILL.set(None);
        shell.update(cx, |shell, cx| {
            let page = Page {
                url: "http://localhost:3000/".into(),
                developer_mode,
                ..Page::default()
            };
            shell.set_page(1, page, cx);
            cx.notify();
        });
        cx.run_until_parked();
        SHOWN_FILL.take()
    };
    for (appearance, tone) in [
        (Appearance::Dark, Tone::Dark),
        (Appearance::Light, Tone::Light),
    ] {
        shell.update(cx, |shell, cx| {
            shell.run(Command::Appearance(appearance), "ui", cx)
        });
        for level in Transparency::ALL {
            cx.update(|_, cx| transparency::set(level, cx));
            cx.run_until_parked();
            let (on, off) = (laid(true, cx), laid(false, cx));
            let palette = shell.update(cx, |shell, _| shell.palette);
            assert_eq!(palette.tone, tone);
            assert_eq!(
                on,
                Some(palette.shown(0.)),
                "{tone:?} {level:?}, in the mode"
            );
            assert_eq!(off, None, "{tone:?} {level:?}, out of it");
            let mut outline = developer_outline(&palette, PLATE_RADIUS);
            assert!(outline.style().background.is_none(), "{tone:?} {level:?}");
        }
    }
    cx.update(|_, cx| transparency::set(Transparency::Standard, cx));
    _ = std::fs::remove_dir_all(&dir);
}
