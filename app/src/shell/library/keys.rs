use gpui::{App, Context, Focusable, KeyBinding, Window, actions};

use super::{Item, Section, Shell};
use crate::dismissal::{By, Close, FocusReturn, Returned, Why};

const CARDS: &str = "LibraryCards";
pub(super) const ROWS: &str = "LibraryRows";
const PANEL: &str = "Library";

actions!(
    library_keys,
    [
        CardLeft,
        CardRight,
        CardShow,
        RowDown,
        RowUp,
        RowOpen,
        NextStop,
        PreviousStop
    ]
);

#[derive(Default)]
pub(in crate::shell) struct LibraryKeys {
    asked: bool,
    opened: Option<bool>,
    back: FocusReturn,
    closed: Option<Close>,
}

pub(in crate::shell) fn bind(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("left", CardLeft, Some(CARDS)),
        KeyBinding::new("right", CardRight, Some(CARDS)),
        KeyBinding::new("enter", CardShow, Some(CARDS)),
        KeyBinding::new("down", RowDown, Some(ROWS)),
        KeyBinding::new("up", RowUp, Some(ROWS)),
        KeyBinding::new("enter", RowOpen, Some(ROWS)),
        KeyBinding::new("tab", NextStop, Some(PANEL)),
        KeyBinding::new("shift-tab", PreviousStop, Some(PANEL)),
    ]);
}

fn by(from: &str) -> By {
    match from {
        "ui" | "page" => By::Keyboard,
        "sidebar" => By::Pointer,
        _ => By::Code,
    }
}

impl Shell {
    pub(in crate::shell) fn library_command(
        &mut self,
        from: &str,
        cx: &mut Context<Self>,
        run: impl FnOnce(&mut Self, &mut Context<Self>),
    ) {
        let open = self.library_open;
        run(self, cx);
        let keys = &mut self.library_keys;
        keys.asked = self.library_open;
        if !open && self.library_open {
            keys.opened = Some(from == "page");
        }
        keys.closed = (open && !self.library_open).then(|| Close::new(Why::Toggled, by(from)));
    }

    pub(in crate::shell) fn escape_library(&mut self, cx: &mut Context<Self>) {
        let search = (self.library.as_ref()).map(|library| library.search.clone());
        let Some(close) = Close::escape_from(&search, cx) else {
            return;
        };
        self.library_keys.closed = Some(close);
        self.set_library(false, cx);
    }

    pub(super) fn step_library_keys(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ids: Vec<u64> = self.spaces.iter().map(|space| space.id).collect();
        let first = ids.first().copied();
        let Some(library) = &self.library else {
            return;
        };
        let (search, cards) = (library.search.focus_handle(cx), library.cards.clone());
        let keys = &mut self.library_keys;
        let asked = std::mem::take(&mut keys.asked) && self.library_open;
        if let Some(from_page) = keys.opened.take().filter(|_| asked) {
            keys.back = FocusReturn::remember(from_page, window, cx);
        }
        if asked {
            self.take_keyboard(cx);
        }
        let Some(library) = &mut self.library else {
            return;
        };
        if asked {
            match self.section {
                Section::Spaces => {
                    library.keyed_card = first;
                    window.focus(&cards, cx);
                }
                _ => window.focus(&search, cx),
            }
        } else if library.keyed_card.is_some() && !cards.is_focused(window) {
            library.keyed_card = None;
        }
        if let Some(card) = library.keyed_card {
            library.keyed_card = crate::list_keys::took_place(&card, &library.cards_seen, &ids);
            library.cards_seen = ids;
        } else {
            library.cards_seen.clear();
        }
        if library.keyed_row.is_some() && !search.is_focused(window) {
            library.keyed_row = None;
            log!("browser: library rows ring ended");
        }
        if let Some(card) = library.keyed_card.filter(|_| asked) {
            log!("browser: library card keyed {card}");
        }
        if self.library_open {
            return;
        }
        let LibraryKeys { back, closed, .. } = std::mem::take(&mut self.library_keys);
        let close = closed.unwrap_or(Close::new(Why::FocusLeft, By::Code));
        let fallback = self.focus_handle.clone();
        match back.give_back(close, &[&search, &cards], &fallback, window, cx) {
            Returned::Page if self.shows_agents_page() => {
                log!("browser: library kept the keyboard from an agent's page");
            }
            Returned::Page => {
                self.browser.focus_page(cx);
                log!("browser: library gave the keyboard back to the page");
            }
            Returned::Left | Returned::Opener | Returned::Fallback => {}
        }
    }

    fn shows_agents_page(&self) -> bool {
        self.task_core != 0
    }

    fn row_stops(&self) -> Vec<(usize, usize)> {
        let Some(library) = &self.library else {
            return Vec::new();
        };
        let mut stops = Vec::new();
        for (line, item) in library.items.iter().enumerate() {
            match item {
                Item::Heading(_) | Item::Day(_) | Item::Clear | Item::PastSite(_) => {}
                Item::PastStep(past, step) => {
                    if self.past_step_opens(*past, *step) {
                        stops.push((line, 0));
                    }
                }
                Item::Media(tiles) => stops.extend(
                    (tiles.iter().enumerate())
                        .filter(|(_, tile)| tile.is_some())
                        .map(|(column, _)| (line, column)),
                ),
                _ => stops.push((line, 0)),
            }
        }
        stops
    }

    pub(super) fn past_step_opens(&self, past: usize, step: usize) -> bool {
        (self.agent_history.get(past))
            .and_then(|past| past.steps.get(step))
            .is_some_and(|each| !each.url.is_empty())
    }

    fn row_step(&mut self, down: bool, cx: &mut Context<Self>) {
        let stops = self.row_stops();
        let Some(library) = &mut self.library else {
            return;
        };
        if stops.is_empty() {
            return cx.propagate();
        }
        let count = stops.len();
        let at = (library.keyed_row).and_then(|keyed| stops.iter().position(|&stop| stop == keyed));
        let next = match (at, down) {
            (Some(at), true) => (at + 1) % count,
            (Some(at), false) => (at + count - 1) % count,
            (None, true) => 0,
            (None, false) => count - 1,
        };
        let (line, column) = stops[next];
        library.keyed_row = Some((line, column));
        library.list.scroll_to_reveal_item(line);
        log!("browser: library row keyed {line} {column}");
        cx.notify();
    }

    pub fn preview_ring_library_row(&mut self, rows: usize, cx: &mut Context<Self>) -> bool {
        if self.row_stops().is_empty() {
            return false;
        }
        for _ in 0..rows {
            self.row_step(true, cx);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use gpui::{Entity, TestAppContext, VisualTestContext};

    use crate::shell::{Command, Folders, Section, Shell, commands::bind_keys, recorder::Recorder};

    fn window(
        section: Section,
        cx: &mut TestAppContext,
    ) -> (Entity<Shell>, Rc<Recorder>, &mut VisualTestContext) {
        let host = Rc::new(Recorder::default());
        let browser = host.clone();
        cx.update(|cx| {
            bind_keys(cx);
            crate::text_input::bind_keys(cx);
        });
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
        cx.update(|window, _| window.activate_window());
        cx.simulate_a11y_activation();
        shell.update(cx, |shell, cx| {
            let space = |id: u64| {
                (
                    id,
                    format!("Space {id}").into(),
                    None,
                    0,
                    "".into(),
                    "".into(),
                    "".into(),
                )
            };
            shell.set_spaces(vec![space(1), space(2), space(3)], cx);
            shell.set_tabs(1, Vec::new(), vec![10], Vec::new(), Folders::default(), cx);
            shell.set_space(1, cx);
            shell.set_selected(10, cx);
            shell.section = section;
        });
        cx.update(|window, cx| window.focus(&shell.read(cx).focus_handle.clone(), cx));
        cx.run_until_parked();
        host.take();
        (shell, host, cx)
    }

    fn run(shell: &Entity<Shell>, command: Command, cx: &mut VisualTestContext) {
        run_from(shell, command, "test", cx);
    }

    fn run_from(shell: &Entity<Shell>, command: Command, from: &str, cx: &mut VisualTestContext) {
        shell.update(cx, |shell, cx| {
            shell.run(command, from, cx);
            settle(shell);
        });
        cx.run_until_parked();
    }

    fn settle(shell: &mut Shell) {
        shell.library_motion = None;
        shell.sidebar_fade = None;
    }

    fn root_keyed(shell: &Entity<Shell>, cx: &mut VisualTestContext) -> bool {
        cx.update(|window, cx| shell.read(cx).focus_handle.is_focused(window))
    }

    #[gpui::test]
    fn the_rows_ring_goes_in_reading_order(cx: &mut TestAppContext) {
        use crate::shell::library::{Item, Medium};
        let (shell, _, cx) = window(Section::Media, cx);
        run(&shell, Command::ViewLibrary, cx);
        let went = shell.update(cx, |shell, cx| {
            let library = shell.library.as_mut().unwrap();
            let tile = |index| Some(Medium::Capture(index));
            library.items = vec![
                Item::Heading("Today"),
                Item::Clear,
                Item::Media([tile(0), tile(1), tile(2)]),
                Item::PastSite(0),
                Item::Media([tile(3), None, None]),
            ];
            library.keyed_row = None;
            let mut went = Vec::new();
            for down in [true, true, true, true, true, false] {
                shell.row_step(down, cx);
                went.push(shell.library.as_ref().unwrap().keyed_row.unwrap());
            }
            went
        });
        assert_eq!(went, [(2, 0), (2, 1), (2, 2), (4, 0), (2, 0), (4, 0)]);
    }

    #[gpui::test]
    fn a_click_or_the_uis_key_never_gives_the_page_the_keyboard(cx: &mut TestAppContext) {
        let (shell, host, cx) = window(Section::Archive, cx);
        run_from(&shell, Command::ViewLibrary, "page", cx);
        shell.update(cx, |shell, cx| {
            shell.set_library(false, cx);
            settle(shell);
        });
        cx.run_until_parked();
        assert!(!host.take().contains(&"focus page".to_owned()));
        assert!(root_keyed(&shell, cx));

        run_from(&shell, Command::ViewLibrary, "ui", cx);
        run(&shell, Command::ViewLibrary, cx);
        assert!(!host.take().contains(&"focus page".to_owned()));
        assert!(root_keyed(&shell, cx));
    }

    #[gpui::test]
    fn the_page_shown_since_gets_the_keyboard(cx: &mut TestAppContext) {
        let (shell, host, cx) = window(Section::Archive, cx);
        shell.update(cx, |shell, cx| {
            shell.set_tabs(
                1,
                Vec::new(),
                vec![10, 11],
                Vec::new(),
                Folders::default(),
                cx,
            );
        });
        run_from(&shell, Command::ViewLibrary, "page", cx);
        shell.update(cx, |shell, cx| shell.set_selected(11, cx));
        cx.run_until_parked();
        host.take();
        run(&shell, Command::ViewLibrary, cx);
        assert!(host.take().contains(&"focus page".to_owned()));
    }

    #[gpui::test]
    fn a_swipe_moves_no_keyboard(cx: &mut TestAppContext) {
        let (shell, host, cx) = window(Section::Archive, cx);
        shell.update(cx, |shell, cx| shell.set_library(true, cx));
        cx.run_until_parked();
        assert!(!host.take().contains(&"focus ui".to_owned()));
    }
}
