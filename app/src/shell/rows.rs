use std::{cell::Cell, time::Duration};

use super::Space;
use super::{
    BREATH_LOW, Command, EMOJI_SIZE, FAVICON_DRAWN, FAVICON_SIZE, NAME_HEIGHT, Naming, SECONDARY,
    Shell, favicon,
};
use crate::{
    palette::Palette,
    space_icon::{has_glyph, has_icon},
    tokens::shell::BLOCK_GAP,
};
use gpui::{AnyElement, Context, Global, SharedString, div, prelude::*, px, svg};

#[derive(Clone, Copy, Default)]
pub struct LoneSpaceHeader(pub bool);

impl Global for LoneSpaceHeader {}

pub(super) fn given_name(name: &str) -> bool {
    let number = name.strip_prefix("Space ").unwrap_or_default();
    !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())
}

impl Shell {
    pub(super) fn open_folder(&mut self, folder: u64, cx: &mut Context<Self>) {
        let Some(space) = self.shown_space() else {
            return;
        };
        let folders = std::iter::once(folder).chain(space.holders(folder));
        let shut: Vec<u64> = folders.filter(|&each| !space.is_open(each)).collect();
        for &each in &shut {
            self.browser.set_folder_open(each, true, cx);
        }
        self.revealing = (!shut.is_empty()).then_some(folder);
        self.scroll_to_row(folder);
    }

    pub(super) fn fold_folders(&mut self, open: bool, cx: &mut Context<Self>) {
        let Some(space) = self.shown_space() else {
            return;
        };
        let folders = space.folders.folders.keys().copied();
        let changed: Vec<u64> = folders
            .filter(|&folder| space.is_open(folder) != open)
            .collect();
        self.folding = (!changed.is_empty()).then_some(open);
        for folder in changed {
            self.browser.set_folder_open(folder, open, cx);
        }
    }

    pub(super) fn set_pinned_open(&mut self, open: bool, cx: &mut Context<Self>) {
        let command = if open {
            Command::ExpandPinned
        } else {
            Command::CollapsePinned
        };
        let shown = self.shown_space().filter(|_| self.offers(command));
        let Some(space) = shown.map(|space| space.id) else {
            return;
        };
        self.folding = Some(open);
        self.browser.set_pinned_open(space, open, cx);
    }

    pub(super) fn alt_on_close(&mut self, alt: bool, cx: &mut Context<Self>) {
        if let Some((_, held)) = self
            .on_split_close
            .as_mut()
            .filter(|(_, held)| *held != alt)
        {
            *held = alt;
            cx.notify();
        }
    }

    pub(super) fn toggle_mute(&mut self, tab: u64, cx: &mut Context<Self>) {
        if tab != 0 {
            let muted = self.page(tab).muted;
            self.browser.set_muted(tab, !muted, cx);
        }
    }

    pub(super) fn mute_all(&mut self, muted: bool, cx: &mut Context<Self>) {
        let tabs: Vec<u64> = (self.tabs.iter())
            .filter(|(_, tab)| tab.page.muted != muted)
            .map(|(&tab, _)| tab)
            .collect();
        for tab in tabs {
            self.browser.set_muted(tab, muted, cx);
        }
    }

    pub(super) fn tab_icon(&self, tab: u64) -> AnyElement {
        self.tab_icon_in(&self.palette, tab)
    }

    pub(super) fn tab_icon_in(&self, palette: &Palette, tab: u64) -> AnyElement {
        match self.tabs.get(&tab) {
            Some(each) if has_icon(&each.page.icon) => emoji(each.page.icon.clone()),
            Some(each)
                if each.favicon.is_none() && crate::boards::id_in(&each.page.url).is_some() =>
            {
                svg()
                    .path("icons/presentation.svg")
                    .size(px(FAVICON_DRAWN))
                    .text_color(palette.text(SECONDARY))
                    .into_any_element()
            }
            each => favicon(palette, each.and_then(|each| each.favicon.clone())),
        }
    }

    pub(super) fn show_row(&mut self, tab: u64, cx: &mut Context<Self>) {
        log!("browser: command select via sidebar");
        self.select(tab, cx);
        self.browser.focus_page(cx)
    }

    pub(super) fn lone_unnamed(&self) -> bool {
        let unnamed = |space: &Space| !has_glyph(&space.icon) && given_name(&space.name);
        !self.private && self.spaces.len() == 1 && self.shown_space().is_some_and(unnamed)
    }

    pub(super) fn name_row_hidden(&self) -> bool {
        let space = self.space;
        let naming = (self.renaming.as_ref())
            .is_some_and(|naming| naming.naming == Naming::Space(space) && !naming.in_library);
        !self.lone_header && self.lone_unnamed() && !naming
    }

    pub(super) fn list_head(&self) -> f32 {
        match self.name_row_hidden() {
            false => NAME_HEIGHT,
            true => BLOCK_GAP,
        }
    }

    pub(super) fn clears_last(&self) -> bool {
        self.shown_space()
            .is_some_and(|space| space.clears_last(self.selected))
    }
}

pub(super) fn speaker_glyph(muted: bool) -> &'static str {
    if muted {
        "icons/volume-x.svg"
    } else {
        "icons/volume-2.svg"
    }
}

const LOADING_FRAME: Duration = Duration::from_millis(30);

#[derive(Default)]
pub(super) struct Breath {
    drawn: Cell<bool>,
    breathing: Cell<bool>,
    pending: Cell<bool>,
    still: Cell<bool>,
}

impl Breath {
    pub(super) fn keep(&self) {
        self.drawn.set(true);
    }

    #[cfg(test)]
    pub(super) fn pending(&self) -> bool {
        self.pending.get()
    }

    pub(super) fn arm(&self, cx: &mut Context<Shell>) {
        self.still.set(crate::motion::still(cx));
        let (drawn, breathing) = (self.drawn.take(), self.breathing.take());
        let moves = if self.still.get() { breathing } else { drawn };
        if !moves || self.pending.replace(true) {
            return;
        }
        cx.spawn(async move |shell, cx| {
            cx.background_executor().timer(LOADING_FRAME).await;
            shell
                .update(cx, |shell, cx| {
                    shell.breath.pending.set(false);
                    cx.notify();
                })
                .ok();
        })
        .detach();
    }
}

pub(super) fn breath_strength(phase: f32) -> f32 {
    BREATH_LOW + (1. - BREATH_LOW) * (1. - (std::f32::consts::TAU * phase).cos()) / 2.
}

pub(super) fn emoji(icon: SharedString) -> AnyElement {
    div()
        .text_size(px(EMOJI_SIZE))
        .line_height(px(FAVICON_SIZE))
        .child(icon)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use gpui::{Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext, point, px};

    use super::super::{
        Folders, Shell,
        commands::{Command, bind_keys},
        recorder::Recorder,
    };

    fn report(shell: &Entity<Shell>, cx: &mut VisualTestContext, today: Vec<u64>, shown: u64) {
        shell.update(cx, |shell, cx| {
            shell.set_tabs(1, Vec::new(), today, Vec::new(), Folders::default(), cx);
            shell.set_selected(shown, cx);
        });
        cx.run_until_parked();
    }

    #[gpui::test]
    fn clear_closes_the_shown_tab_when_it_is_todays_last_and_undo_brings_it_back(
        cx: &mut TestAppContext,
    ) {
        let host = Rc::new(Recorder::default());
        let browser = host.clone();
        cx.update(bind_keys);
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
        shell.update(cx, |shell, cx| {
            let space = (1, "Space".into(), None, 1, "".into(), "".into(), "".into());
            shell.set_spaces(vec![space], cx);
            shell.set_space(1, cx);
        });
        cx.update(|window, cx| window.focus(&shell.read(cx).focus_handle.clone(), cx));
        report(&shell, cx, vec![2, 3], 2);

        cx.simulate_keystrokes("shift-cmd-k");
        assert!(host.take().contains(&"clear".to_string()));
        assert_eq!(
            shell.read_with(cx, |shell, _| shell.clearing.clone()),
            vec![3]
        );
        report(&shell, cx, vec![2], 2);

        cx.simulate_keystrokes("shift-cmd-k");
        assert!(host.take().contains(&"clear".to_string()));
        assert_eq!(
            shell.read_with(cx, |shell, _| shell.clearing.clone()),
            vec![2]
        );
        report(&shell, cx, Vec::new(), 0);

        cx.simulate_keystrokes("cmd-z");
        assert!(host.take().contains(&"undo clear".to_string()));
    }

    fn window(
        cx: &mut TestAppContext,
        pinned: Vec<u64>,
        today: Vec<u64>,
        shown: u64,
    ) -> (Entity<Shell>, &mut VisualTestContext, Rc<Recorder>) {
        window_with(cx, pinned, today, shown, Folders::default())
    }

    fn window_with(
        cx: &mut TestAppContext,
        pinned: Vec<u64>,
        today: Vec<u64>,
        shown: u64,
        folders: Folders,
    ) -> (Entity<Shell>, &mut VisualTestContext, Rc<Recorder>) {
        let host = Rc::new(Recorder::default());
        let browser = host.clone();
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
        shell.update(cx, |shell, cx| {
            let space = (1, "Space".into(), None, 1, "".into(), "".into(), "".into());
            shell.set_spaces(vec![space], cx);
            shell.set_space(1, cx);
            shell.set_tabs(1, pinned, today, Vec::new(), folders, cx);
            shell.set_selected(shown, cx);
        });
        cx.run_until_parked();
        (shell, cx, host)
    }

    fn pressed(position: gpui::Point<gpui::Pixels>) -> gpui::PlatformInput {
        gpui::PlatformInput::MouseDown(gpui::MouseDownEvent {
            button: MouseButton::Left,
            position,
            modifiers: Modifiers::none(),
            click_count: 1,
            first_mouse: false,
        })
    }

    fn released(position: gpui::Point<gpui::Pixels>) -> gpui::PlatformInput {
        gpui::PlatformInput::MouseUp(gpui::MouseUpEvent {
            button: MouseButton::Left,
            position,
            modifiers: Modifiers::none(),
            click_count: 1,
        })
    }

    fn moved(
        position: gpui::Point<gpui::Pixels>,
        button: Option<MouseButton>,
    ) -> gpui::PlatformInput {
        gpui::PlatformInput::MouseMove(gpui::MouseMoveEvent {
            position,
            pressed_button: button,
            modifiers: Modifiers::none(),
        })
    }

    #[test]
    fn held_input_waits_for_a_press_or_a_key_and_what_follows_it() {
        let at = point(px(10.), px(10.));
        let key = gpui::PlatformInput::KeyDown(gpui::KeyDownEvent {
            keystroke: gpui::Keystroke::parse("a").unwrap(),
            is_held: false,
            prefer_character_input: false,
        });
        let mut held = gpui::HeldInput::default();
        assert!(held.hold(moved(at, None)).is_some());
        assert!(held.is_empty());
        assert!(held.hold(key).is_none());
        assert!(held.hold(moved(at, None)).is_none());
        let mut held = gpui::HeldInput::default();
        assert!(held.hold(pressed(at)).is_none());
        assert!(held.hold(moved(at, Some(MouseButton::Left))).is_none());
        assert!(held.hold(released(at)).is_none());
        assert!(!held.is_empty());
    }

    #[gpui::test]
    fn expand_and_collapse_all_fold_only_the_folders_that_change(cx: &mut TestAppContext) {
        let docs = [(20, ("Docs".into(), true)), (22, ("Work".into(), false))];
        let folders = Folders {
            folders: docs.into(),
            ..Default::default()
        };
        let (shell, cx, host) = window_with(cx, vec![20, 21, 22, 23], vec![4], 4, folders);
        let folds = |command, cx: &mut VisualTestContext| {
            host.take();
            shell.update(cx, |shell, cx| shell.run(command, "ui", cx));
            let calls = host.take();
            let folds = calls
                .into_iter()
                .filter(|call| call.starts_with("folder open"));
            (
                folds.collect::<Vec<_>>(),
                shell.read_with(cx, |shell, _| shell.folding),
            )
        };
        assert_eq!(
            folds(Command::ExpandFolders, cx),
            (vec!["folder open 22 true".into()], Some(true))
        );
        assert_eq!(
            folds(Command::CollapseFolders, cx),
            (vec!["folder open 20 false".into()], Some(false))
        );
    }

    #[gpui::test]
    fn a_folder_opened_elsewhere_lets_go_of_its_kept_tabs(cx: &mut TestAppContext) {
        let (shell, cx, _) = window_with(cx, vec![10, 11, 3, 6], vec![4], 3, work_and_plans());
        shell.update(cx, |shell, cx| shell.set_selected(4, cx));
        let fold = |open, cx: &mut VisualTestContext| {
            let mut folders = work_and_plans();
            folders.folders.insert(10, ("Work".into(), open));
            shell.update(cx, |shell, cx| {
                shell.set_tabs(1, vec![10, 11, 3, 6], vec![4], Vec::new(), folders, cx)
            });
            cx.run_until_parked();
        };
        fold(true, cx);
        fold(false, cx);
        let listed = shell.read_with(cx, |shell, _| {
            let space = shell.shown_space().unwrap();
            space.pinned_rows(false).collect::<Vec<_>>()
        });
        assert_eq!(listed, [10]);
    }

    fn work_and_plans() -> Folders {
        Folders {
            folders: [(10, ("Work".into(), false)), (11, ("Plans".into(), false))].into(),
            parents: [(11, 10), (3, 11), (6, 10)].into(),
            ..Default::default()
        }
    }

    #[gpui::test]
    fn the_brace_keys_show_the_next_and_previous_tab(cx: &mut TestAppContext) {
        cx.update(bind_keys);
        let (shell, cx, host) = window(cx, vec![2, 3], vec![4], 3);
        cx.update(|window, cx| window.focus(&shell.read(cx).focus_handle.clone(), cx));
        for (key, tab) in [
            ("shift-cmd-}", 4),
            ("shift-cmd-]", 4),
            ("shift-cmd-{", 2),
            ("shift-cmd-[", 2),
        ] {
            shell.update(cx, |shell, cx| shell.set_selected(3, cx));
            host.take();
            cx.simulate_keystrokes(key);
            cx.run_until_parked();
            assert!(host.take().contains(&format!("select {tab}")), "{key}");
        }
    }

    #[derive(Clone, Copy, Debug)]
    enum Back {
        Click,
        Key,
        PageKey,
    }
}
