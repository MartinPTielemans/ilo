use crate::tokens::text;

use gpui::{App, Context, Focusable, SharedString, Window, div, prelude::*, px};

use super::{
    CancelName, FORM_TEXT, KeepName, NEW_FOLDER, Naming, PLATE_INSET, Renaming, Shell, field_opens,
    undo::{Prop, Value},
};
use crate::text_input::TextInput;

const BOARD: &str = "Board";

impl Shell {
    pub(super) fn rename_space(&mut self, space: u64, cx: &mut Context<Self>) {
        if self.one_space() {
            return;
        }
        let Some(name) = self
            .spaces
            .iter()
            .find(|each| each.id == space)
            .map(|each| &each.name)
        else {
            return;
        };
        let name = name.clone();
        self.show_space(space, cx);
        self.set_library(false, cx);
        log!("browser: rename space {space}");
        let colors = Self::form_colors(cx);
        let name = cx.new(|cx| {
            TextInput::new("Space name", cx)
                .follows(colors)
                .with_text(name)
        });
        self.renaming = Some(Renaming {
            opened: field_opens(),
            naming: Naming::Space(space),
            name,
            in_library: false,
            _watches: Vec::new(),
        });
        self.dock(cx);
        self.take_keyboard(cx);
        self.focus_renaming = true;
        cx.notify();
    }

    pub fn preview_rename_card(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(space) = self.spaces.first().map(|space| space.id) {
            self.rename_space_in_card(space, window, cx);
        }
    }

    pub(super) fn rename_space_in_card(
        &mut self,
        space: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(name) = self
            .spaces
            .iter()
            .find(|each| each.id == space)
            .map(|each| &each.name)
        else {
            return;
        };
        let name = name.clone();
        self.keep_name(window, cx);
        log!("browser: rename space {space} in library");
        let colors = Self::form_colors(cx);
        let name = cx.new(|cx| {
            TextInput::new("Space name", cx)
                .follows(colors)
                .with_text(name)
        });
        self.renaming = Some(Renaming {
            opened: field_opens(),
            naming: Naming::Space(space),
            name,
            in_library: true,
            _watches: Vec::new(),
        });
        self.take_keyboard(cx);
        self.focus_renaming = true;
        cx.notify();
    }

    pub(super) fn rename_tab(&mut self, tab: u64, cx: &mut Context<Self>) {
        let (naming, placeholder, text) = match self.split_of(tab) {
            Some((tabs, look)) => (Naming::Split(tabs[0]), "Split View", look.name),
            None => (Naming::Tab(tab), "Tab name", self.title(tab)),
        };
        match naming {
            Naming::Split(first) => log!("browser: rename split {first}"),
            _ => log!("browser: rename tab {tab}"),
        }
        let colors = Self::form_colors(cx);
        let name = cx.new(|cx| {
            TextInput::new(placeholder, cx)
                .follows(colors)
                .with_text(text)
        });
        self.renaming = Some(Renaming {
            opened: field_opens(),
            naming,
            name,
            in_library: false,
            _watches: Vec::new(),
        });
        self.dock(cx);
        self.take_keyboard(cx);
        self.focus_renaming = true;
        cx.notify();
    }

    pub(super) fn edit_pinned_url(&mut self, tab: u64, cx: &mut Context<Self>) {
        log!("browser: edit pinned url {tab}");
        let url = self.browser.pinned_url(tab);
        let colors = Self::form_colors(cx);
        let field = cx.new(|cx| {
            TextInput::new("Pinned URL", cx)
                .follows(colors)
                .with_text(url.into())
        });
        self.renaming = Some(Renaming {
            opened: field_opens(),
            naming: Naming::PinnedUrl(tab),
            name: field,
            in_library: false,
            _watches: Vec::new(),
        });
        self.dock(cx);
        self.take_keyboard(cx);
        self.focus_renaming = true;
        cx.notify();
    }

    pub(super) fn rename_folder(&mut self, folder: u64, cx: &mut Context<Self>) {
        let name = self.folder_name(folder);
        self.name_folder(folder, name, cx);
    }

    pub(super) fn name_folder(&mut self, folder: u64, name: SharedString, cx: &mut Context<Self>) {
        let colors = Self::form_colors(cx);
        let name = cx.new(|cx| {
            TextInput::new("Folder name", cx)
                .follows(colors)
                .with_text(name)
        });
        self.renaming = Some(Renaming {
            opened: field_opens(),
            naming: Naming::Folder(folder),
            name,
            in_library: false,
            _watches: Vec::new(),
        });
        self.dock(cx);
        self.take_keyboard(cx);
        self.focus_renaming = true;
        cx.notify();
    }

    pub(super) fn new_folder(&mut self, cx: &mut Context<Self>) {
        let name = SharedString::from(NEW_FOLDER);
        let folder = self
            .browser
            .create_folder(self.space, &name, 0, usize::MAX, cx);
        if folder != 0 {
            self.name_folder(folder, name, cx);
        }
    }

    pub(super) fn new_board(&mut self, cx: &mut Context<Self>) {
        self.new_board_with(crate::boards::new_id(), None, cx);
    }

    pub fn new_board_with(&mut self, id: String, capture: Option<Vec<u8>>, cx: &mut Context<Self>) {
        let shell = cx.entity().downgrade();
        let opened = Box::new(move |tab, cx: &mut App| {
            shell.update(cx, |shell, cx| shell.name_board(tab, cx)).ok();
        });
        self.browser.new_board(self.space, id, capture, opened, cx);
    }

    pub(super) fn name_board(&mut self, tab: u64, cx: &mut Context<Self>) {
        log!("browser: name board {tab}");
        let colors = Self::form_colors(cx);
        let name = cx.new(|cx| {
            TextInput::new("Board name", cx)
                .follows(colors)
                .with_text(BOARD.into())
        });
        self.renaming = Some(Renaming {
            opened: field_opens(),
            naming: Naming::Tab(tab),
            name,
            in_library: false,
            _watches: Vec::new(),
        });
        self.board_named = Some(tab);
        self.set_library(false, cx);
        self.dock(cx);
        self.take_keyboard(cx);
        self.focus_renaming = true;
        cx.notify();
    }

    pub(super) fn folder_icon(&self, folder: u64) -> SharedString {
        let space = self.spaces.iter().find(|space| space.is_folder(folder));
        space
            .and_then(|space| space.folders.icons.get(&folder).cloned())
            .unwrap_or_default()
    }

    pub(super) fn folder_name(&self, folder: u64) -> SharedString {
        let mut folders = self.spaces.iter().map(|space| &space.folders.folders);
        let folder = folders.find_map(|folders| folders.get(&folder));
        folder.map(|(name, _)| name.clone()).unwrap_or_default()
    }

    pub(super) fn keep_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(renaming) = self.renaming.take() else {
            return;
        };
        let name = renaming.name.read(cx).text().trim().to_string();
        match renaming.naming {
            Naming::Space(space) if !name.is_empty() => {
                self.change(Prop::SpaceName(space), Value::Text(name), cx)
            }
            Naming::Space(_) => {}
            Naming::Tab(tab) if *name == *self.title(tab) => {}
            Naming::Tab(tab) => self.change(Prop::TabName(tab), Value::Text(name), cx),
            Naming::Split(tab) => self.change(Prop::SplitName(tab), Value::Text(name), cx),
            Naming::PinnedUrl(tab) => {
                if let Some(url) = self.browser.typed_url(&name).filter(|_| !name.is_empty()) {
                    self.change(Prop::PinnedUrl(tab), Value::Text(url), cx)
                }
            }
            Naming::Folder(folder) if !name.is_empty() => {
                self.change(Prop::FolderName(folder), Value::Text(name), cx)
            }
            Naming::Folder(_) => {}
        }
        self.leave_name(&renaming, window, cx);
    }

    pub(super) fn name_left(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(renaming) = &self.renaming else {
            return;
        };
        let empty = renaming.name.read(cx).text().trim().is_empty();
        log!("browser: name field left");
        match renaming.naming {
            Naming::PinnedUrl(_) => self.cancel_name(window, cx),
            _ if empty => self.cancel_name(window, cx),
            _ => self.keep_name(window, cx),
        }
    }

    pub fn keyboard_left(
        &mut self,
        opened: u64,
        to_page: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let renaming = self.renaming.as_ref();
        if renaming.is_some_and(|renaming| renaming.opened > opened) {
            log!("browser: field opened after the page's press stays");
            return;
        }
        if !renaming.is_some_and(|renaming| renaming.name.read(cx).menu_shown()) {
            if renaming.is_some() {
                log!("browser: field lost the keyboard to the page");
            }
            self.name_left(window, cx)
        }
        if to_page {
            self.page_took_keyboard(window, cx);
        } else {
            self.ilo_keys_window_left("app", cx);
        }
    }

    pub(super) fn return_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let field = self.renaming.as_ref().map(|renaming| renaming.name.clone());
        if crate::dismissal::submits(&field, cx) {
            self.keep_name(window, cx);
        }
    }

    pub(super) fn escape_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let field = self.renaming.as_ref().map(|renaming| renaming.name.clone());
        if crate::dismissal::Close::escape_from(&field, cx).is_some() {
            self.cancel_name(window, cx);
        }
    }

    pub(super) fn cancel_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(renaming) = self.renaming.take() {
            log!("browser: rename cancelled");
            self.leave_name(&renaming, window, cx);
        }
    }

    fn leave_name(&mut self, renaming: &Renaming, window: &mut Window, cx: &mut Context<Self>) {
        let keys = renaming.name.focus_handle(cx).is_focused(window);
        let taken = !keys && window.focused(cx).is_some();
        match renaming.naming {
            _ if taken => log!("browser: field left the keyboard where it went"),
            Naming::Tab(tab) if self.board_named.take() == Some(tab) => {
                window.focus(&self.focus_handle, cx);
                if keys && tab == self.selected {
                    log!("browser: board {tab} has the keyboard");
                    self.browser.focus_page(cx);
                }
            }
            _ => window.focus(&self.focus_handle, cx),
        }
        cx.notify();
    }

    pub(super) fn naming_field(&self, renaming: &Renaming, cx: &mut Context<Self>) -> gpui::Div {
        let palette = self.palette;
        div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .items_center()
            .pr(px(PLATE_INSET))
            .key_context("Naming")
            .on_action(cx.listener(|shell, _: &KeepName, window, cx| shell.return_name(window, cx)))
            .on_action(
                cx.listener(|shell, _: &CancelName, window, cx| shell.escape_name(window, cx)),
            )
            .text_size(px(text::BODY))
            .text_color(palette.text(FORM_TEXT))
            .child(renaming.name.clone())
    }
}

#[cfg(test)]
mod folder_tests;

#[cfg(test)]
mod leave_tests;

#[cfg(test)]
mod split_tests;

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use gpui::{Entity, TestAppContext, VisualTestContext};

    use crate::shell::{Shell, recorder::Recorder};

    fn renaming(cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext, Rc<Recorder>) {
        cx.update(|cx| {
            crate::shell::commands::bind_keys(cx);
            crate::text_input::bind_keys(cx);
        });
        let host = Rc::new(Recorder::default());
        let browser = host.clone();
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
        cx.update(|window, _| window.activate_window());
        shell.update(cx, |shell, cx| {
            shell.set_spaces(
                vec![(1, "Home".into(), None, 1, "".into(), "".into(), "".into())],
                cx,
            );
            shell.set_space(1, cx);
            shell.rename_space(1, cx);
        });
        cx.run_until_parked();
        (shell, cx, host)
    }

    #[gpui::test]
    fn leaving_the_name_for_the_sidebar_keeps_it(cx: &mut TestAppContext) {
        let (shell, cx, host) = renaming(cx);
        cx.simulate_input("Work");
        shell.update_in(cx, |shell, window, cx| {
            window.focus(&shell.focus_handle, cx)
        });
        cx.run_until_parked();
        assert!(
            shell.read_with(cx, |shell, _| shell.renaming.is_none()),
            "the field stayed"
        );
        assert_eq!(host.take_edits(), ["rename space 1 Work"]);
    }

    #[gpui::test]
    fn return_and_escape_while_composing_are_the_compositions(cx: &mut TestAppContext) {
        use gpui::EntityInputHandler as _;
        let (shell, cx, host) = renaming(cx);
        cx.simulate_input("Work");
        let field = shell.read_with(cx, |shell, _| shell.renaming.as_ref().unwrap().name.clone());
        let input_method = |commit: Option<&str>, cx: &mut VisualTestContext| {
            cx.update(|window, cx| {
                field.update(cx, |field, cx| match commit {
                    None => field.replace_and_mark_text_in_range(None, "ぴ", None, window, cx),
                    Some(text) => field.replace_text_in_range(None, text, window, cx),
                })
            });
            cx.run_until_parked();
        };
        input_method(None, cx);
        cx.simulate_keystrokes("enter");
        assert!(host.take_edits().is_empty(), "↩ renamed while composing");
        cx.simulate_keystrokes("escape");
        assert!(
            shell.read_with(cx, |shell, _| shell.renaming.is_some()),
            "esc left the field while composing"
        );
        let marked = field.read_with(cx, |field, _| (field.text().to_string(), field.composing()));
        assert_eq!(marked, ("Workぴ".into(), true));
        input_method(Some("ぴ"), cx);
        cx.simulate_keystrokes("enter");
        assert_eq!(host.take_edits(), ["rename space 1 Workぴ"]);
    }

    #[gpui::test]
    fn a_space_typed_in_a_sidebar_name_is_a_space(cx: &mut TestAppContext) {
        use crate::shell::Folders;

        let (shell, cx, host) = renaming(cx);
        cx.simulate_keystrokes("a space b enter");
        assert_eq!(host.take_edits(), ["rename space 1 a b"]);
        shell.update(cx, |shell, cx| {
            shell.set_tabs(1, Vec::new(), vec![3], Vec::new(), Folders::default(), cx);
            shell.set_selected(3, cx);
            shell.rename_tab(3, cx);
        });
        cx.run_until_parked();
        cx.simulate_keystrokes("cmd-a c space d enter");
        assert_eq!(host.take_edits(), ["rename tab 3 c d"]);
    }

    #[gpui::test]
    fn an_edited_pinned_url_is_kept_and_undone(cx: &mut TestAppContext) {
        use crate::shell::{Command, Folders};

        let (shell, cx, host) = renaming(cx);
        cx.simulate_keystrokes("escape");
        host.pinned_urls
            .borrow_mut()
            .insert(2, "https://old.test/".into());
        let edit = |cx: &mut VisualTestContext| {
            shell.update(cx, |shell, cx| shell.edit_pinned_url(2, cx));
            cx.run_until_parked();
        };
        shell.update(cx, |shell, cx| {
            shell.set_tabs(1, vec![2], vec![3], Vec::new(), Folders::default(), cx);
            shell.set_selected(3, cx);
        });
        edit(cx);
        cx.simulate_input("new.test");
        cx.simulate_keystrokes("enter");
        assert!(
            shell.read_with(cx, |shell, _| shell.renaming.is_none()),
            "the field stayed"
        );
        assert_eq!(host.take_edits(), ["pinned url 2 https://new.test/"]);
        shell.update(cx, |shell, cx| shell.run(Command::Undo, "ui", cx));
        assert_eq!(host.take_edits(), ["pinned url 2 https://old.test/"]);
        edit(cx);
        cx.simulate_keystrokes("backspace enter");
        assert!(
            host.take_edits().is_empty(),
            "an empty field changed the pinned URL"
        );
    }
}
