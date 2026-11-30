use gpui::{
    Context, Entity, FocusHandle, Modifiers, Render, TestAppContext, VisualTestContext,
    accesskit::{Action, Node, NodeId, Role, Toggled},
    point, size,
};

use super::*;
use crate::tokens::settings::SIDE_GAP;

const INSET: f32 = 20.;
const WIDTH: f32 = 640.;

struct Shown {
    chosen: Transparency,
    picks: Vec<Transparency>,
    focus: FocusHandle,
}

impl Render for Shown {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity().downgrade();
        div()
            .track_focus(&self.focus)
            .size_full()
            .p(px(INSET))
            .child(picker(
                self.chosen,
                &Look::settings(true),
                Rc::default(),
                move |level, _, cx| {
                    view.update(cx, |view, cx| {
                        view.chosen = level;
                        view.picks.push(level);
                        cx.notify();
                    })
                    .ok();
                },
            ))
    }
}

fn shown(chosen: Transparency, cx: &mut TestAppContext) -> (Entity<Shown>, &mut VisualTestContext) {
    let (view, cx) = cx.add_window_view(|_, cx| Shown {
        chosen,
        picks: Vec::new(),
        focus: cx.focus_handle(),
    });
    cx.simulate_resize(size(px(WIDTH), px(400.)));
    cx.update(|window, cx| {
        window.activate_window();
        let focus = view.read(cx).focus.clone();
        window.focus(&focus, cx);
    });
    cx.simulate_a11y_activation();
    cx.run_until_parked();
    (view, cx)
}

fn picks(view: &Entity<Shown>, cx: &mut VisualTestContext) -> Vec<Transparency> {
    view.read_with(cx, |view, _| view.picks.clone())
}

fn picture_at(level: Transparency) -> gpui::Point<gpui::Pixels> {
    let across = WIDTH - 2. * INSET - 2. * SIDE_ROOM;
    let each = (across - 2. * SIDE_GAP) / 3.;
    let x = INSET + SIDE_ROOM + level.index() as f32 * (each + SIDE_GAP) + each / 2.;
    let y = INSET + SIDE_ROOM + HEIGHT / 2.;
    point(px(x), px(y))
}

fn named(cx: &mut VisualTestContext, role: Role, label: &str) -> (NodeId, Node) {
    let tree = cx.a11y_tree().expect("no accessibility tree");
    let found =
        (tree.nodes.iter()).find(|(_, node)| node.role() == role && node.label() == Some(label));
    found
        .cloned()
        .unwrap_or_else(|| panic!("no {role:?} named {label}"))
}

fn showing(cx: &mut VisualTestContext) -> (Vec<Transparency>, String) {
    let chosen = Transparency::ALL
        .into_iter()
        .filter(|level| {
            named(cx, Role::RadioButton, level.title()).1.toggled() == Some(Toggled::True)
        })
        .collect();
    let (_, group) = named(cx, Role::RadioGroup, "Transparency");
    (chosen, group.description().unwrap_or_default().to_string())
}

#[gpui::test]
fn it_shows_the_level_it_is_given_and_what_that_level_does(cx: &mut TestAppContext) {
    for level in Transparency::ALL {
        let (_, cx) = shown(level, cx);
        assert_eq!(showing(cx), (vec![level], level.line().to_string()));
    }
}

#[gpui::test]
fn a_click_on_each_picture_picks_its_level_and_the_line_follows(cx: &mut TestAppContext) {
    let (view, cx) = shown(Transparency::Standard, cx);
    cx.simulate_click(picture_at(Transparency::Standard), Modifiers::none());
    assert_eq!(
        picks(&view, cx),
        [],
        "a click on the chosen one picked it again"
    );
    for level in [
        Transparency::More,
        Transparency::Less,
        Transparency::Standard,
    ] {
        cx.simulate_click(picture_at(level), Modifiers::none());
        cx.run_until_parked();
        assert_eq!(picks(&view, cx).last(), Some(&level));
        assert_eq!(showing(cx), (vec![level], level.line().to_string()));
    }
    assert_eq!(picks(&view, cx).len(), 3);
}

#[gpui::test]
fn arrows_move_the_choice_once_the_picker_has_the_keyboard(cx: &mut TestAppContext) {
    let (view, cx) = shown(Transparency::Standard, cx);
    cx.simulate_keystrokes("right");
    assert_eq!(picks(&view, cx), [], "→ picked with the picker not focused");
    cx.update(|window, cx| window.focus_next(cx));
    cx.run_until_parked();
    cx.simulate_keystrokes("cmd-right alt-left");
    assert_eq!(picks(&view, cx), [], "a held key's arrow moved the choice");
    cx.simulate_keystrokes("right");
    assert_eq!(picks(&view, cx), [Transparency::More]);
    cx.simulate_keystrokes("right");
    assert_eq!(picks(&view, cx), [Transparency::More], "→ past More picked");
    cx.simulate_keystrokes("left left");
    assert_eq!(
        picks(&view, cx),
        [
            Transparency::More,
            Transparency::Standard,
            Transparency::Less
        ]
    );
    cx.simulate_keystrokes("left");
    assert_eq!(picks(&view, cx).len(), 3, "← past Less picked");
    assert_eq!(
        showing(cx),
        (
            vec![Transparency::Less],
            Transparency::Less.line().to_string()
        )
    );
}

#[gpui::test]
fn voiceover_presses_a_level(cx: &mut TestAppContext) {
    let (view, cx) = shown(Transparency::Less, cx);
    let (more, _) = named(cx, Role::RadioButton, "More");
    cx.simulate_a11y_action(more, Action::Click);
    cx.run_until_parked();
    assert_eq!(picks(&view, cx), [Transparency::More]);
    assert_eq!(showing(cx).0, [Transparency::More]);
}

#[test]
fn a_level_reads_back_from_its_key() {
    for level in Transparency::ALL {
        assert_eq!(Transparency::named(level.key()), Some(level));
    }
    assert_eq!(Transparency::named(""), None);
}

#[test]
fn each_level_lets_more_through_than_the_last() {
    for dark in [true, false] {
        let tints = Transparency::ALL.map(|level| level.tint(dark));
        assert!(tints[0] > tints[1] && tints[1] > tints[2], "{tints:?}");
    }
    let fills = Transparency::ALL.map(Transparency::overlay_fill);
    assert!(fills[0] > fills[1] && fills[1] > fills[2], "{fills:?}");
}

#[test]
fn the_drawn_material_gives_its_measured_colours() {
    for (dark, white, black) in [
        (true, MATERIAL_OVER_WHITE, MATERIAL_OVER_BLACK),
        (false, LIGHT_MATERIAL_OVER_WHITE, LIGHT_MATERIAL_OVER_BLACK),
    ] {
        let fill = material(dark);
        for (under, measured) in [(1., white), (0., black)] {
            let got = under * (1. - fill.a) + fill.r * fill.a;
            assert!(
                (got - rgb(measured).r).abs() < 0.002,
                "{dark} {under}: {got}"
            );
        }
    }
}

struct Settings {
    glass: bool,
}

impl Render for Settings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = crate::settings_rows::Look::settings(true);
        div()
            .size_full()
            .p(px(INSET))
            .children(row(&look, self.glass, Rc::default(), cx))
    }
}

fn folder(name: &str) -> String {
    let dir = std::env::temp_dir().join(format!("ilo-transparency-{}-{name}", std::process::id()));
    _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.to_string_lossy().into_owned()
}

fn settings<'a>(dir: &str, glass: bool, cx: &'a mut TestAppContext) -> &'a mut VisualTestContext {
    let dir = dir.to_string();
    cx.update(|cx| keep_in(dir, cx));
    let (_, cx) = cx.add_window_view(|_, _| Settings { glass });
    cx.simulate_resize(size(px(WIDTH), px(400.)));
    cx.simulate_a11y_activation();
    cx.run_until_parked();
    cx
}

#[gpui::test]
fn the_row_shows_the_stored_level(cx: &mut TestAppContext) {
    let dir = folder("shows");
    std::fs::write(format!("{dir}/transparency"), "more").unwrap();
    let cx = settings(&dir, true, cx);
    assert_eq!(showing(cx).0, [Transparency::More]);
}

#[gpui::test]
fn a_pick_in_the_row_is_kept_and_shown(cx: &mut TestAppContext) {
    let dir = folder("keeps");
    let cx = settings(&dir, true, cx);
    assert_eq!(
        showing(cx).0,
        [Transparency::Standard],
        "none kept is Standard"
    );
    for level in [
        Transparency::Less,
        Transparency::More,
        Transparency::Standard,
    ] {
        let (id, _) = named(cx, Role::RadioButton, level.title());
        cx.simulate_a11y_action(id, Action::Click);
        cx.run_until_parked();
        assert_eq!(stored_in(&dir), level);
        assert_eq!(showing(cx), (vec![level], level.line().to_string()));
        assert_eq!(cx.update(|_, cx| super::level(cx)), level);
    }
    assert!(
        !std::path::Path::new(&format!("{dir}/transparency")).exists(),
        "Standard left a file"
    );
}

#[gpui::test]
fn the_row_is_absent_where_the_host_has_no_glass(cx: &mut TestAppContext) {
    let dir = folder("absent");
    let cx = settings(&dir, false, cx);
    let tree = cx.a11y_tree().expect("no accessibility tree");
    assert!(
        !tree
            .nodes
            .iter()
            .any(|(_, node)| node.label() == Some(NAME)),
        "a Transparency control was drawn"
    );
}

fn through(layers: [Rgba; 2], under: Rgba) -> [f32; 3] {
    layers
        .into_iter()
        .fold([under.r, under.g, under.b], |under, layer| {
            let top = [layer.r, layer.g, layer.b];
            std::array::from_fn(|channel| top[channel] * layer.a + under[channel] * (1. - layer.a))
        })
}

fn lines_through(dark: bool) -> [f32; 3] {
    Transparency::ALL.map(|level| {
        let ground = through(glass(level, dark), rgb(BRIGHT));
        [BRIGHT_LINE_FIRST, BRIGHT_LINE]
            .map(|line| {
                let line = through(glass(level, dark), rgb(line));
                (0..3)
                    .map(|channel| ground[channel] - line[channel])
                    .sum::<f32>()
                    / 3.
            })
            .into_iter()
            .fold(f32::MAX, f32::min)
    })
}

#[test]
fn the_back_windows_lines_tell_the_levels_apart_through_the_glass() {
    for dark in [true, false] {
        let seen = lines_through(dark);
        for step in seen.windows(2) {
            assert!(step[1] - step[0] >= STEP, "dark {dark}: {seen:?}");
        }
    }
}

const STEP: f32 = 5. / 255.;

struct Centred {
    chosen: Transparency,
    width: f32,
    height: Rc<std::cell::Cell<f32>>,
}

impl Render for Centred {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let height = self.height.clone();
        let picker = picker(
            self.chosen,
            &Look::settings(true),
            Rc::default(),
            |_, _, _| {},
        );
        let measure = gpui::canvas(
            move |bounds, _, _| height.set(f32::from(bounds.size.height)),
            |_, _, _, _| {},
        );
        div().child(
            div()
                .relative()
                .w(px(self.width))
                .child(picker.centred())
                .child(measure.absolute().inset_0()),
        )
    }
}

#[gpui::test]
fn centred_it_is_as_tall_at_every_level_at_any_width(cx: &mut TestAppContext) {
    let height = Rc::new(std::cell::Cell::new(0.));
    let (view, cx) = cx.add_window_view(|_, _| Centred {
        chosen: Transparency::Standard,
        width: WIDTH,
        height: height.clone(),
    });
    cx.simulate_resize(size(px(WIDTH + 2. * INSET), px(800.)));
    for width in (200..=600).step_by(10) {
        let heights = Transparency::ALL.map(|level| {
            view.update(cx, |view, cx| {
                view.chosen = level;
                view.width = width as f32;
                cx.notify();
            });
            cx.run_until_parked();
            height.get()
        });
        assert!(heights[0] > 0., "the picker is drawn at {width}");
        assert!(
            heights.iter().all(|&each| each == heights[0]),
            "at {width} wide, the levels' heights were {heights:?}"
        );
    }
}
