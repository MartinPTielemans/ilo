use std::{cell::Cell, rc::Rc, time::Duration};

use gpui::{
    App, Bounds, Context, KeyBinding, Pixels, Role, Window, actions, canvas, div, point,
    prelude::*, px,
};

use super::page_ends::StripStop;
use super::{Command, Shell, Slot, commands::Run};
use crate::tokens::shell::{KEYED, KEYED_RING};

pub(super) const CONTEXT: &str = "SidebarKeys";

const MENU_CONTEXT: &str = "MenuKeys";

const ATTENTION: Duration = Duration::from_millis(2500);

pub(super) const NEW_TAB: u64 = 0;

actions!(
    sidebar_keys,
    [
        KeyUp, KeyDown, KeyShow, KeyLeave, KeyOpen, KeyOut, KeyMenu, TabIn, BackTabIn, KeyTab,
        KeyBackTab, KeySpace
    ]
);

pub(super) fn bind(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("up", KeyUp, Some(CONTEXT)),
        KeyBinding::new("down", KeyDown, Some(CONTEXT)),
        KeyBinding::new("enter", KeyShow, Some(CONTEXT)),
        KeyBinding::new("space", KeySpace, Some(MENU_CONTEXT)),
        KeyBinding::new("escape", KeyLeave, Some(CONTEXT)),
        KeyBinding::new("right", KeyOpen, Some(CONTEXT)),
        KeyBinding::new("left", KeyOut, Some(CONTEXT)),
        KeyBinding::new("shift-f10", KeyMenu, Some(CONTEXT)),
        KeyBinding::new("menu", KeyMenu, Some(CONTEXT)),
        KeyBinding::new("tab", KeyTab, Some(CONTEXT)),
        KeyBinding::new("shift-tab", KeyBackTab, Some(CONTEXT)),
        KeyBinding::new("tab", TabIn, Some(super::KEY_CONTEXT)),
        KeyBinding::new("shift-tab", BackTabIn, Some(super::KEY_CONTEXT)),
    ]);
}

#[derive(Clone, Copy, PartialEq)]
enum Ring {
    Row(u64),
    Card(StripStop),
}

impl Shell {
    pub(super) fn focus_sidebar(&mut self, cx: &mut Context<Self>) {
        if !self.dock(cx) && self.sidebar_hidden {
            self.toggle_sidebar(cx);
        }
        let card = self.shown_card();
        if let Some(stop) =
            card.filter(|&stop| self.card_stops().iter().any(|&(each, _)| each == stop))
        {
            self.take_keyboard(cx);
            self.focus_keys = true;
            return self.key_strip(stop, cx);
        }
        let rows = self.key_rows();
        let shown =
            Some(self.row_of(self.selected)).filter(|row| *row != NEW_TAB && rows.contains(row));
        let Some(row) = shown.or_else(|| rows.first().copied()) else {
            return;
        };
        self.take_keyboard(cx);
        self.focus_keys = true;
        self.key_row(row, cx);
    }

    pub(super) fn tab_in(&mut self, reverse: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.onboarding.is_some() || !self.focus_handle.is_focused(window) {
            return cx.propagate();
        }
        if self.tab_into_library(cx) || self.tab_into_strip(reverse, cx) {
            return;
        }
        self.run(Command::FocusSidebar, "tab", cx);
    }

    pub(super) fn key_row(&mut self, row: u64, cx: &mut Context<Self>) {
        self.keyed = Some(row);
        self.keyed_strip = None;
        self.leave_menu_keys("sidebar", cx);
        match row {
            NEW_TAB => self.scroll_to_slot(Slot::NewTab, "new tab"),
            row => self.scroll_to_row(row),
        }
        log!("browser: sidebar keyed {row}");
        cx.notify();
    }

    fn key_step(&mut self, down: bool, cx: &mut Context<Self>) {
        if self.keyed_menu.is_some() {
            if down {
                self.key_open_menu(cx);
            }
            return;
        }
        let ring = self.key_ring();
        let keyed_card = (self.keyed_strip).filter(|stop| stop.at_foot());
        let at = match (keyed_card, self.keyed) {
            (Some(stop), _) => ring.iter().position(|&each| each == Ring::Card(stop)),
            (None, Some(row)) => ring.iter().position(|&each| each == Ring::Row(row)),
            (None, None) => return cx.propagate(),
        };
        let next = match at {
            Some(at) if down => ring.get(at + 1),
            Some(at) => at.checked_sub(1).and_then(|at| ring.get(at)),
            None => ring.first(),
        };
        match next {
            Some(&Ring::Row(row)) => self.key_row(row, cx),
            Some(&Ring::Card(stop)) => self.key_strip(stop, cx),
            None => {}
        }
    }

    fn key_ring(&self) -> Vec<Ring> {
        let cards = self.card_stops();
        if self.watched_task_page().is_some() {
            return cards
                .into_iter()
                .map(|(stop, _)| Ring::Card(stop))
                .collect();
        }
        let layout = self.layout();
        let mut top = f32::MIN;
        let mut ring: Vec<(f32, Ring)> = (self.key_rows().into_iter())
            .map(|row| {
                let slot = match row {
                    NEW_TAB => Slot::NewTab,
                    row => Slot::Tab(row),
                };
                top = layout.get(&slot).copied().unwrap_or(top);
                (top, Ring::Row(row))
            })
            .collect();
        ring.extend(cards.into_iter().map(|(stop, top)| (top, Ring::Card(stop))));
        ring.sort_by(|a, b| a.0.total_cmp(&b.0));
        ring.into_iter().map(|(_, stop)| stop).collect()
    }

    pub(super) fn key_rows(&self) -> Vec<u64> {
        let (pinned, today) = self.rows();
        let space = self.shown_space();
        let pinned = pinned
            .into_iter()
            .filter(|&row| !space.is_some_and(|space| space.shut(row)));
        [
            self.favorites.clone(),
            pinned.collect(),
            vec![NEW_TAB],
            today,
        ]
        .concat()
    }

    fn key_fold(&mut self, folder: u64, open: bool, cx: &mut Context<Self>) {
        if self.folder_open(folder) == open {
            return;
        }
        log!("browser: command toggle-folder via sidebar keys");
        self.folding = Some(open);
        self.browser.set_folder_open(folder, open, cx);
        cx.notify();
    }

    fn key_open(&mut self, cx: &mut Context<Self>) {
        let Some(keyed) = self.keyed else {
            return cx.propagate();
        };
        if self.is_folder(keyed) {
            self.key_fold(keyed, true, cx);
        }
    }

    fn key_out(&mut self, cx: &mut Context<Self>) {
        let Some(keyed) = self.keyed else {
            return cx.propagate();
        };
        if self.is_folder(keyed) && self.folder_open(keyed) {
            return self.key_fold(keyed, false, cx);
        }
        let holder = self.shown_space().map_or(0, |space| space.folder_of(keyed));
        if holder != 0 {
            self.key_row(holder, cx);
        }
    }

    fn key_run(&mut self, run: &Run, cx: &mut Context<Self>) {
        if run.0 == Command::FocusSidebar && self.keyed.is_some() {
            self.leave_keys("focus-sidebar", cx);
            return self.browser.focus_page(cx);
        }
        let Some(row) = self.keyed.filter(|_| run.0 == Command::CloseTab) else {
            return cx.propagate();
        };
        if row == NEW_TAB || self.is_folder(row) {
            return;
        }
        let rows = self.key_rows();
        let goes = self.today().contains(&row);
        log!("browser: command close-tab via sidebar keys");
        self.close_tab(row, true, cx);
        if goes {
            let left: Vec<u64> = rows.iter().copied().filter(|&each| each != row).collect();
            self.key_took_place(row, &rows, &left, cx);
        }
    }

    fn key_took_place(&mut self, row: u64, before: &[u64], now: &[u64], cx: &mut Context<Self>) {
        match crate::list_keys::took_place(&row, before, now) {
            Some(next) => self.key_row(next, cx),
            None => self.leave_keys("close", cx),
        }
    }

    fn key_menu(&mut self, cx: &mut Context<Self>) {
        let Some(row) = self.keyed else {
            return cx.propagate();
        };
        if row == NEW_TAB {
            return;
        }
        let drawn = self.keyed_drawn.get().filter(|&(drawn, _)| drawn == row);
        if let Some((_, bounds)) = drawn {
            self.tab_menu(row, point(bounds.left(), bounds.bottom()), cx);
            cx.defer(crate::menu::highlight_first);
        }
    }

    fn key_show(&mut self, cx: &mut Context<Self>) {
        if self.key_open_menu(cx) {
            return;
        }
        if let Some(stop) = self.keyed_strip {
            return self.key_strip_show(stop, cx);
        }
        if let Some(folder) = self.keyed.filter(|&row| self.is_folder(row)) {
            return self.key_fold(folder, !self.folder_open(folder), cx);
        }
        let Some(tab) = self.keyed.take() else {
            return cx.propagate();
        };
        if tab == NEW_TAB {
            cx.notify();
            return self.run(Command::NewTab, "sidebar keys", cx);
        }
        log!("browser: command select via sidebar keys");
        self.select(tab, cx);
        self.browser.focus_page(cx);
        cx.notify();
    }

    fn key_leave(&mut self, cx: &mut Context<Self>) {
        if self.keyed_menu.is_some() {
            return self.give_back_menu_keys("escape", cx);
        }
        if self.keyed_strip.is_some() {
            return self.leave_strip("escape", cx);
        }
        if self.keyed.is_none() {
            return cx.propagate();
        }
        self.leave_keys("escape", cx);
        self.browser.focus_page(cx);
    }

    pub fn leave_keys(&mut self, why: &str, cx: &mut Context<Self>) {
        if self.keyed.take().is_some() {
            log!("browser: sidebar keys left by {why}");
            cx.notify();
        }
    }

    pub(super) fn step_keys(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let gone = self.sidebar_hidden || self.library.is_some() || self.page_fullscreen;
        if gone {
            self.leave_keys("sidebar", cx);
            self.leave_strip("sidebar", cx);
            self.leave_menu_keys("sidebar", cx);
        }
        if let Some(keyed) = self.keyed {
            let rows = self.key_rows();
            if !rows.contains(&keyed) {
                let before = std::mem::take(&mut self.keyed_rows);
                self.key_took_place(keyed, &before, &rows, cx);
            }
            self.keyed_rows = rows;
        } else {
            self.keyed_rows.clear();
        }
        if let Some(stop) = self.keyed_strip
            && !self.ring_stops(cx).contains(&Some(stop))
            && !self.card_stops().iter().any(|&(each, _)| each == stop)
        {
            self.leave_strip("strip", cx);
        }
        let ringed = self.ring_up();
        if std::mem::take(&mut self.focus_keys) && ringed {
            window.focus(&self.sidebar_keys, cx);
        } else if ringed && !self.sidebar_keys.is_focused(window) {
            self.leave_keys("focus", cx);
            self.leave_strip("focus", cx);
            self.leave_menu_keys("focus", cx);
        }
        let ringed = self.ring_up();
        if !ringed && self.sidebar_keys.is_focused(window) {
            window.focus(&self.focus_handle, cx);
        }
    }

    fn ring_up(&self) -> bool {
        self.keyed.is_some() || self.keyed_strip.is_some() || self.keyed_menu.is_some()
    }

    pub(super) fn with_keys(
        &self,
        sidebar: gpui::Div,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        sidebar
            .id("sidebar")
            .when(self.a11y, |sidebar| {
                sidebar.role(Role::Group).aria_label("Sidebar")
            })
            .key_context({
                let mut context = gpui::KeyContext::default();
                context.add(CONTEXT);
                if self.keyed_menu.is_some() {
                    context.add(MENU_CONTEXT);
                }
                context
            })
            .track_focus(&self.sidebar_keys)
            .on_action(cx.listener(|shell, _: &KeyUp, _, cx| shell.key_step(false, cx)))
            .on_action(cx.listener(|shell, _: &KeyDown, _, cx| shell.key_step(true, cx)))
            .on_action(cx.listener(|shell, _: &KeyShow, _, cx| shell.key_show(cx)))
            .on_action(cx.listener(|shell, _: &KeySpace, window, cx| {
                if !(shell.sidebar_keys.is_focused(window) && shell.key_open_menu(cx)) {
                    cx.propagate()
                }
            }))
            .on_action(cx.listener(|shell, _: &KeyLeave, _, cx| shell.key_leave(cx)))
            .on_action(cx.listener(|shell, _: &KeyOpen, _, cx| shell.key_open(cx)))
            .on_action(cx.listener(|shell, _: &KeyOut, _, cx| shell.key_out(cx)))
            .on_action(cx.listener(|shell, _: &KeyMenu, _, cx| shell.key_menu(cx)))
            .on_action(cx.listener(|shell, _: &KeyTab, _, cx| shell.key_tab(false, cx)))
            .on_action(cx.listener(|shell, _: &KeyBackTab, _, cx| shell.key_tab(true, cx)))
            .on_action(cx.listener(|shell, run: &Run, _, cx| shell.key_run(run, cx)))
    }

    pub(super) fn keyed_ring(&self, tab: u64, radius: f32) -> Option<impl IntoElement + use<>> {
        if self.ringed() != Some(tab) {
            return None;
        }
        let drawn = self.keyed_drawn.clone();
        let frame = canvas(
            move |bounds, _, _| log_ring(&drawn, tab, bounds),
            |_, _, _, _| {},
        );
        Some(
            div()
                .absolute()
                .inset_0()
                .rounded(px(radius))
                .border(px(KEYED_RING))
                .border_color(self.palette.plate(KEYED))
                .child(frame.absolute().size_full()),
        )
    }

    pub(super) fn step_keyed_drawn(&self) {
        if self.ringed().is_none() && self.keyed_drawn.take().is_some() {
            log!("browser: sidebar ring hidden");
        }
    }

    fn ringed(&self) -> Option<u64> {
        let shown = self.tab_asked();
        self.keyed.or_else(|| {
            self.attention
                .as_ref()
                .map(|&(tab, _)| tab)
                .filter(|&tab| tab == shown)
        })
    }

    pub(super) fn ring_for_attention(&mut self, tab: u64, cx: &mut Context<Self>) {
        let off = cx.spawn(async move |shell, cx| {
            cx.background_executor().timer(ATTENTION).await;
            shell
                .update(cx, |shell, cx| {
                    shell.attention = None;
                    cx.notify();
                })
                .ok();
        });
        self.attention = Some((tab, off));
    }
}

fn log_ring(drawn: &Rc<Cell<Option<(u64, Bounds<Pixels>)>>>, tab: u64, bounds: Bounds<Pixels>) {
    if drawn.replace(Some((tab, bounds))) != Some((tab, bounds)) {
        let (origin, size) = (bounds.origin, bounds.size);
        log!(
            "browser: sidebar ring {tab} at {} {} {} {}",
            f32::from(origin.x),
            f32::from(origin.y),
            f32::from(size.width),
            f32::from(size.height),
        );
    }
}

#[cfg(test)]
mod tests {
    use std::{collections::HashMap, rc::Rc, time::Duration};

    use gpui::{Entity, Role, TestAppContext, VisualTestContext};

    use super::NEW_TAB;
    use crate::shell::{
        Folders, Page, Shell,
        commands::{Command, bind_keys},
        recorder::Recorder,
    };

    fn window(cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext, Rc<Recorder>) {
        let host = Rc::new(Recorder::default());
        let browser = host.clone();
        cx.update(bind_keys);
        let (shell, cx) = crate::shell::recorder::shell_main_while_active(browser, cx);
        shell.update(cx, |shell, cx| {
            let space = (1, "Space".into(), None, 1, "".into(), "".into(), "".into());
            shell.set_spaces(vec![space], cx);
            shell.set_space(1, cx);
            shell.set_tabs(
                1,
                vec![10, 11],
                vec![20, 21],
                Vec::new(),
                Folders::default(),
                cx,
            );
            shell.set_selected(20, cx);
        });
        cx.update(|window, cx| window.focus(&shell.read(cx).focus_handle.clone(), cx));
        cx.run_until_parked();
        host.take();
        (shell, cx, host)
    }

    fn ringed(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> (Option<u64>, Option<u64>) {
        let drawn = |shell: &Shell| shell.keyed_drawn.get().map(|(tab, _)| tab);
        shell.read_with(cx, |shell, _| (shell.keyed, drawn(shell)))
    }

    #[gpui::test]
    fn tab_from_the_window_rings_the_tab_shown(cx: &mut TestAppContext) {
        for (key, end) in [("tab", "first"), ("shift-tab", "last")] {
            let (shell, cx, host) = window(cx);
            cx.simulate_keystrokes(key);
            cx.run_until_parked();
            assert_eq!(ringed(&shell, cx), (Some(20), Some(20)), "{key}");
            assert!(host.take().contains(&"focus ui".to_owned()), "{key}");
            cx.simulate_keystrokes("down");
            cx.simulate_keystrokes(key);
            cx.run_until_parked();
            assert_eq!(
                host.take(),
                [format!("focus page {end}")],
                "{key} from the ring"
            );
            assert_eq!(ringed(&shell, cx).0, None, "{key} took the ring off");
        }
    }

    #[gpui::test]
    fn tab_out_of_the_page_rings_its_row_and_back_in(cx: &mut TestAppContext) {
        for (reverse, back, end) in [(false, "shift-tab", "last"), (true, "tab", "first")] {
            let (shell, cx, host) = window(cx);
            let took = shell.update(cx, |shell, cx| shell.tab_focus_leaving(20, reverse, cx));
            cx.run_until_parked();
            assert!(took, "the app didn't take the keyboard");
            assert_eq!(
                ringed(&shell, cx),
                (Some(20), Some(20)),
                "reverse {reverse}"
            );
            assert_eq!(host.take(), ["focus ui"]);
            let focused = cx.update(|window, cx| shell.read(cx).sidebar_keys.is_focused(window));
            assert!(focused, "the ring hasn't the keyboard");
            cx.simulate_keystrokes(back);
            cx.run_until_parked();
            assert_eq!(host.take(), [format!("focus page {end}")]);
        }
    }

    #[gpui::test]
    fn a_page_with_nothing_to_focus_never_bounces(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx);
        cx.simulate_keystrokes("tab");
        cx.simulate_keystrokes("down");
        cx.run_until_parked();
        host.take();
        cx.simulate_keystrokes("tab");
        cx.run_until_parked();
        assert_eq!(host.take(), ["focus page first"]);
        let took = shell.update(cx, |shell, cx| shell.tab_focus_leaving(20, false, cx));
        cx.run_until_parked();
        assert!(took);
        assert_eq!(ringed(&shell, cx), (Some(21), Some(21)), "the ring moved");
        assert_eq!(host.take(), ["focus ui"], "it went back into the page");
    }

    #[gpui::test]
    fn with_no_row_to_ring_the_page_wraps(cx: &mut TestAppContext) {
        type Set = fn(&mut Shell);
        let cases: [(&str, u64, Set); 4] = [
            ("sidebar hidden", 20, |shell| shell.sidebar_hidden = true),
            ("full screen", 20, |shell| shell.page_fullscreen = true),
            ("another window's tab", 99, |_| {}),
            ("a tab not shown", 21, |_| {}),
        ];
        for (what, tab, set) in cases {
            let (shell, cx, host) = window(cx);
            let took = shell.update(cx, |shell, cx| {
                set(shell);
                shell.tab_focus_leaving(tab, false, cx)
            });
            assert!(!took, "{what}");
            assert!(host.take().is_empty(), "{what}");
            assert_eq!(ringed(&shell, cx).0, None, "{what}");
        }
    }

    #[gpui::test]
    fn tab_in_an_empty_space_rings_new_tab(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx);
        cx.simulate_a11y_activation();
        shell.update(cx, |shell, cx| {
            let none = Folders::default();
            shell.set_tabs(1, Vec::new(), Vec::new(), Vec::new(), none, cx);
            shell.set_selected(0, cx);
        });
        cx.run_until_parked();
        host.take();
        cx.simulate_keystrokes("tab");
        cx.run_until_parked();
        assert_eq!(ringed(&shell, cx), (Some(NEW_TAB), Some(NEW_TAB)));
        let tree = cx.a11y_tree().expect("GPUI built a tree");
        let (_, node) = (tree.nodes.iter())
            .find(|(id, _)| *id == tree.focus)
            .expect("something has the keyboard");
        assert_eq!(
            (node.role(), node.label().unwrap_or_default().to_string()),
            (Role::Button, "New Tab".into()),
            "what a screen reader says"
        );
        cx.simulate_keystrokes("down up shift-f10 cmd-w");
        cx.run_until_parked();
        assert_eq!(ringed(&shell, cx).0, Some(NEW_TAB));
        let calls = host.take();
        assert!(
            !calls.iter().any(|call| call.starts_with("close")),
            "{calls:?}"
        );
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert!(
            cx.update(|window, cx| shell.read(cx).field_asked(window, cx)),
            "return opened no new tab"
        );
        assert_eq!(ringed(&shell, cx), (None, None));
    }

    fn shows(
        shell: &Entity<Shell>,
        pinned: &[u64],
        today: &[u64],
        tab: u64,
        cx: &mut VisualTestContext,
    ) {
        shell.update(cx, |shell, cx| {
            let none = Folders::default();
            shell.set_tabs(1, pinned.to_vec(), today.to_vec(), Vec::new(), none, cx);
            shell.set_selected(tab, cx);
        });
        cx.run_until_parked();
    }

    #[gpui::test]
    fn a_new_tab_ends_the_ring(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx);
        shell.update(cx, |shell, cx| shell.run(Command::FocusSidebar, "ui", cx));
        cx.run_until_parked();
        assert_eq!(ringed(&shell, cx).0, Some(20));
        cx.simulate_keystrokes("cmd-t");
        cx.run_until_parked();
        assert!(host.bar_open.take(), "the shortcut opened no new tab");
        assert_eq!(ringed(&shell, cx), (None, None));
        shows(&shell, &[10, 11], &[30, 20, 21], 30, cx);
        cx.simulate_keystrokes("tab");
        cx.run_until_parked();
        assert_eq!(ringed(&shell, cx), (Some(30), Some(30)));

        shows(&shell, &[], &[], 0, cx);
        shell.update(cx, |shell, cx| shell.run(Command::FocusSidebar, "ui", cx));
        cx.run_until_parked();
        assert_eq!(ringed(&shell, cx).0, Some(NEW_TAB));
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert!(
            cx.update(|window, cx| shell.read(cx).field_asked(window, cx)),
            "return opened no new tab"
        );
        assert_eq!(ringed(&shell, cx), (None, None));
        shows(&shell, &[], &[31], 31, cx);
        cx.simulate_keystrokes("tab");
        cx.run_until_parked();
        assert_eq!(ringed(&shell, cx), (Some(31), Some(31)));
    }

    #[gpui::test]
    fn escape_from_a_new_tab_leaves_tab_a_row_to_ring(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx);
        shell.update(cx, |shell, cx| shell.run(Command::FocusSidebar, "ui", cx));
        cx.run_until_parked();
        cx.simulate_keystrokes("up");
        cx.run_until_parked();
        assert_eq!(ringed(&shell, cx).0, Some(NEW_TAB));
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert!(host.bar_open.take(), "return opened no new tab");
        shell.update(cx, |shell, cx| shell.command_bar_dismissed(cx));
        cx.run_until_parked();
        let root = cx.update(|window, cx| shell.read(cx).focus_handle.is_focused(window));
        assert!(root, "the window doesn't hold the keyboard");
        cx.simulate_keystrokes("tab");
        cx.run_until_parked();
        assert_eq!(ringed(&shell, cx), (Some(20), Some(20)));
    }

    #[gpui::test]
    fn the_arrows_move_the_ring_and_return_shows_its_tab(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx);
        shell.update(cx, |shell, cx| shell.run(Command::FocusSidebar, "ui", cx));
        cx.run_until_parked();
        assert_eq!(ringed(&shell, cx), (Some(20), Some(20)));
        assert!(host.take().contains(&"focus ui".to_owned()));
        cx.simulate_keystrokes("down down");
        assert_eq!(
            ringed(&shell, cx),
            (Some(21), Some(21)),
            "the ring went past the last row"
        );
        cx.simulate_keystrokes("up up");
        assert_eq!(
            ringed(&shell, cx),
            (Some(NEW_TAB), Some(NEW_TAB)),
            "New Tab is a row"
        );
        cx.simulate_keystrokes("up up up");
        assert_eq!(
            ringed(&shell, cx),
            (Some(10), Some(10)),
            "the ring went past the first row"
        );
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        let calls = host.take();
        assert!(calls.contains(&"select 10".to_owned()), "{calls:?}");
        assert!(calls.contains(&"focus page".to_owned()), "{calls:?}");
        assert_eq!(ringed(&shell, cx), (None, None));
        cx.simulate_keystrokes("down");
        assert_eq!(ringed(&shell, cx), (None, None));
    }

    #[gpui::test]
    fn close_and_keep_pinned_shows_the_tab_before_and_rings_it(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx);
        let show = |cx: &mut VisualTestContext, tab| {
            shell.update(cx, |shell, cx| shell.set_selected(tab, cx));
            cx.run_until_parked();
        };
        let close = |cx: &mut VisualTestContext| {
            host.take();
            shell.update(cx, |shell, cx| shell.run(Command::CloseTab, "ui", cx));
            let calls = host.take();
            let asked = calls
                .iter()
                .filter(|call| call.starts_with("select") || call.starts_with("close"));
            asked.cloned().collect::<Vec<_>>()
        };
        show(cx, 11);
        show(cx, 10);
        assert_eq!(close(cx), ["select 11", "close 10"]);
        show(cx, 11);
        assert_eq!(ringed(&shell, cx), (None, Some(11)));
        cx.executor().advance_clock(Duration::from_millis(2400));
        cx.run_until_parked();
        assert_eq!(ringed(&shell, cx), (None, Some(11)));
        cx.executor().advance_clock(Duration::from_millis(100));
        cx.run_until_parked();
        assert_eq!(ringed(&shell, cx), (None, None), "the moment is over");

        shell.update(cx, |shell, cx| {
            let page = Page {
                unloaded: true,
                ..shell.page(10).clone()
            };
            shell.set_page(10, page, cx);
        });
        assert_eq!(close(cx), ["select 20", "close 11"]);
        show(cx, 20);
        assert_eq!(ringed(&shell, cx), (None, Some(20)));
        show(cx, 21);
        assert_eq!(ringed(&shell, cx), (None, None), "another tab shows");
    }

    #[gpui::test]
    fn f6_focuses_the_sidebar(cx: &mut TestAppContext) {
        let (shell, cx, _) = window(cx);
        cx.simulate_keystrokes("f6");
        cx.run_until_parked();
        assert_eq!(ringed(&shell, cx), (Some(20), Some(20)));
    }

    #[gpui::test]
    fn escape_leaves_and_collapsed_pinned_rows_are_skipped(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx);
        let shut = Folders {
            pinned_shut: true,
            ..Folders::default()
        };
        shell.update(cx, |shell, cx| {
            shell.set_tabs(1, vec![10, 11], vec![20, 21], Vec::new(), shut, cx);
            shell.run(Command::FocusSidebar, "ui", cx);
        });
        cx.run_until_parked();
        cx.simulate_keystrokes("up up");
        assert_eq!(
            ringed(&shell, cx).0,
            Some(NEW_TAB),
            "the ring went to a collapsed row"
        );
        host.take();
        cx.simulate_keystrokes("escape");
        cx.run_until_parked();
        let calls = host.take();
        assert!(calls.contains(&"focus page".to_owned()), "{calls:?}");
        assert!(
            !calls.iter().any(|call| call.starts_with("select")),
            "{calls:?}"
        );
        assert_eq!(ringed(&shell, cx), (None, None));
    }

    #[gpui::test]
    fn focus_sidebar_again_gives_the_page_the_keyboard(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx);
        shell.update(cx, |shell, cx| {
            shell.set_tabs(
                1,
                Vec::new(),
                vec![20, 21],
                Vec::new(),
                Folders::default(),
                cx,
            );
            shell.run(Command::FocusSidebar, "ui", cx);
        });
        cx.run_until_parked();
        assert!(
            ringed(&shell, cx).0.is_some(),
            "Focus Sidebar didn't ring a row"
        );
        host.take();
        cx.simulate_keystrokes("f6");
        cx.run_until_parked();
        let calls = host.take();
        assert!(calls.contains(&"focus page".to_owned()), "{calls:?}");
        assert!(
            !calls.iter().any(|call| call.starts_with("select")),
            "{calls:?}"
        );
        assert_eq!(ringed(&shell, cx), (None, None));
    }

    #[gpui::test]
    fn folders_take_the_ring_and_the_arrows_open_and_close_them(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx);
        let folders = |open: bool| Folders {
            folders: HashMap::from([(5, ("Reading".into(), open))]),
            parents: HashMap::from([(12, 5)]),
            ..Folders::default()
        };
        let set = |shell: &Entity<Shell>, open: bool, cx: &mut VisualTestContext| {
            shell.update(cx, |shell, cx| {
                shell.set_tabs(
                    1,
                    vec![10, 5, 12, 11],
                    vec![20, 21],
                    Vec::new(),
                    folders(open),
                    cx,
                );
            });
            cx.run_until_parked();
        };
        set(&shell, false, cx);
        shell.update(cx, |shell, cx| shell.run(Command::FocusSidebar, "ui", cx));
        cx.run_until_parked();
        cx.simulate_keystrokes("up up");
        assert_eq!(
            ringed(&shell, cx).0,
            Some(11),
            "the ring went into a closed folder"
        );
        cx.simulate_keystrokes("up");
        assert_eq!(ringed(&shell, cx), (Some(5), Some(5)));
        host.take();
        cx.simulate_keystrokes("left");
        assert!(
            host.take().is_empty(),
            "left asked to close a closed folder"
        );
        cx.simulate_keystrokes("right");
        assert_eq!(host.take(), ["folder open 5 true"]);
        set(&shell, true, cx);
        cx.simulate_keystrokes("down");
        assert_eq!(ringed(&shell, cx).0, Some(12));
        cx.simulate_keystrokes("left");
        assert_eq!(
            ringed(&shell, cx).0,
            Some(5),
            "left didn't go up to the folder"
        );
        assert!(host.take().is_empty());
        cx.simulate_keystrokes("left");
        assert_eq!(host.take(), ["folder open 5 false"]);
        set(&shell, false, cx);
        cx.simulate_keystrokes("enter");
        cx.run_until_parked();
        assert_eq!(host.take(), ["folder open 5 true"]);
        assert_eq!(
            ringed(&shell, cx),
            (Some(5), Some(5)),
            "return on a folder left the ring"
        );
    }

    #[gpui::test]
    fn close_tab_closes_the_ringed_row(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx);
        shell.update(cx, |shell, cx| shell.run(Command::FocusSidebar, "ui", cx));
        cx.run_until_parked();
        host.take();
        cx.simulate_keystrokes("cmd-w");
        assert_eq!(host.take(), ["close 20"]);
        assert_eq!(ringed(&shell, cx).0, Some(21));
        shell.update(cx, |shell, cx| {
            shell.set_tabs(
                1,
                vec![10, 11],
                vec![21],
                Vec::new(),
                Folders::default(),
                cx,
            );
        });
        cx.run_until_parked();
        cx.simulate_keystrokes("cmd-w");
        assert_eq!(host.take(), ["close 21"]);
        assert_eq!(ringed(&shell, cx).0, Some(NEW_TAB));
        cx.simulate_keystrokes("cmd-w");
        assert!(
            host.take().is_empty(),
            "Close Tab on New Tab closed something"
        );
        cx.simulate_keystrokes("up cmd-w");
        assert_eq!(host.take(), ["close 11"]);
        assert_eq!(
            ringed(&shell, cx).0,
            Some(11),
            "the ring left a pinned row that stays"
        );
        cx.simulate_keystrokes("escape");
        shell.update(cx, |shell, cx| shell.set_selected(10, cx));
        cx.run_until_parked();
        host.take();
        cx.simulate_keystrokes("cmd-w");
        assert!(host.take().contains(&"close 10".to_owned()));
    }

    #[gpui::test]
    fn close_tab_that_comes_as_a_tab_opens_closes_that_tab(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx);
        let mut platform = cx.test_window(gpui::VisualContext::window_handle(cx));
        let keystroke = gpui::Keystroke::parse("cmd-w").unwrap();
        shell.update(cx, |shell, cx| {
            let today = vec![20, 21, 22];
            shell.set_tabs(1, vec![10, 11], today, Vec::new(), Folders::default(), cx);
            shell.set_selected(22, cx);
            platform.simulate_input(gpui::PlatformInput::KeyDown(gpui::KeyDownEvent {
                keystroke: keystroke.clone(),
                is_held: false,
                prefer_character_input: false,
            }));
            platform.simulate_input(gpui::PlatformInput::KeyUp(gpui::KeyUpEvent { keystroke }));
        });
        cx.run_until_parked();
        let closed: Vec<_> = (host.take().into_iter())
            .filter(|call| call.starts_with("close "))
            .collect();
        assert_eq!(closed, ["close 22"]);
    }

    #[gpui::test]
    fn the_menu_key_opens_the_ringed_rows_menu(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx);
        shell.update(cx, |shell, cx| shell.run(Command::FocusSidebar, "ui", cx));
        cx.run_until_parked();
        cx.simulate_keystrokes("down shift-f10");
        let ring = shell
            .read_with(cx, |shell, _| shell.keyed_drawn.get())
            .expect("a ring")
            .1;
        assert_eq!(
            host.menu_at.get(),
            Some(gpui::point(ring.left(), ring.bottom()))
        );
        let menu = host.menus.borrow().last().cloned().expect("a menu");
        assert!(
            menu.iter()
                .any(|(title, _)| title.as_ref() == "Archive Tab"),
            "{menu:?}"
        );
        host.take();
        cx.update(|_, cx| host.choose("Archive Tab", cx));
        cx.run_until_parked();
        assert!(host.take().contains(&"close 21".to_owned()));
    }

    #[gpui::test]
    fn a_ringed_row_closed_elsewhere_gives_the_ring_to_the_row_in_its_place(
        cx: &mut TestAppContext,
    ) {
        let (shell, cx, _) = window(cx);
        let today = |tabs: Vec<u64>, shell: &Entity<Shell>, cx: &mut VisualTestContext| {
            shell.update(cx, |shell, cx| {
                shell.set_tabs(1, vec![10, 11], tabs, Vec::new(), Folders::default(), cx)
            });
            cx.run_until_parked();
        };
        today(vec![20, 21, 22], &shell, cx);
        shell.update(cx, |shell, cx| shell.run(Command::FocusSidebar, "ui", cx));
        cx.run_until_parked();
        assert_eq!(ringed(&shell, cx).0, Some(20));
        today(vec![21, 22], &shell, cx);
        assert_eq!(
            ringed(&shell, cx),
            (Some(21), Some(21)),
            "the next row didn't take it"
        );
        cx.simulate_keystrokes("down");
        today(vec![21], &shell, cx);
        assert_eq!(
            ringed(&shell, cx).0,
            Some(21),
            "the last row's ring went nowhere"
        );
        cx.simulate_keystrokes("down");
        assert_eq!(
            ringed(&shell, cx).0,
            Some(21),
            "the ring didn't stop at the end"
        );
    }

    #[gpui::test]
    fn a_choice_in_the_ringed_rows_menu_leaves_the_ring_on_it(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx);
        shell.update(cx, |shell, cx| shell.run(Command::FocusSidebar, "ui", cx));
        cx.run_until_parked();
        cx.simulate_keystrokes("down shift-f10");
        cx.update(|_, cx| host.choose("Duplicate", cx));
        cx.run_until_parked();
        assert_eq!(ringed(&shell, cx).0, Some(21));
        assert!(
            cx.update(|window, cx| shell.read(cx).sidebar_keys.is_focused(window)),
            "the ring's row lost the keyboard"
        );
    }

    #[gpui::test]
    fn a_press_or_hiding_the_sidebar_ends_the_ring(cx: &mut TestAppContext) {
        let (shell, cx, _) = window(cx);
        shell.update(cx, |shell, cx| shell.run(Command::FocusSidebar, "ui", cx));
        cx.run_until_parked();
        cx.simulate_click(
            gpui::point(gpui::px(600.), gpui::px(300.)),
            gpui::Modifiers::none(),
        );
        assert_eq!(ringed(&shell, cx), (None, None));

        shell.update(cx, |shell, cx| shell.run(Command::FocusSidebar, "ui", cx));
        cx.run_until_parked();
        assert_eq!(ringed(&shell, cx).0, Some(20));
        shell.update(cx, |shell, cx| shell.run(Command::ToggleSidebar, "ui", cx));
        cx.run_until_parked();
        assert_eq!(ringed(&shell, cx), (None, None));
    }
}
