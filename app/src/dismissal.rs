use gpui::{App, ClickEvent, Entity, FocusHandle, WeakFocusHandle, Window};

use crate::text_input::TextInput;

pub fn submits<'a>(fields: impl IntoIterator<Item = &'a Entity<TextInput>>, cx: &App) -> bool {
    !composing(fields, cx)
}

fn composing<'a>(fields: impl IntoIterator<Item = &'a Entity<TextInput>>, cx: &App) -> bool {
    (fields.into_iter()).any(|field| field.read(cx).composing())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Why {
    Escape,
    Toggled,
    CloseCommand,
    PressOutside,
    FocusLeft,
    WindowLeft,
    PointerLeft,
    Chosen,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    Pointer,
    Keyboard,
    Code,
    Agent,
}

impl By {
    pub fn of(click: &ClickEvent) -> Self {
        match click.is_keyboard() {
            true => Self::Keyboard,
            false => Self::Pointer,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Close {
    pub why: Why,
    pub by: By,
}

impl Close {
    pub const fn new(why: Why, by: By) -> Self {
        Self { why, by }
    }

    pub fn escape_from<'a>(
        fields: impl IntoIterator<Item = &'a Entity<TextInput>>,
        cx: &App,
    ) -> Option<Self> {
        Self::escape(composing(fields, cx))
    }

    pub fn escape(composing: bool) -> Option<Self> {
        (!composing).then_some(Self::new(Why::Escape, By::Keyboard))
    }

    pub fn left(app_left: bool) -> Self {
        let why = if app_left {
            Why::WindowLeft
        } else {
            Why::PressOutside
        };
        Self::new(why, By::Pointer)
    }

    pub fn gives_back(&self) -> bool {
        matches!(
            self.why,
            Why::Escape | Why::Toggled | Why::CloseCommand | Why::Chosen
        )
    }
}

#[derive(Clone, Debug)]
enum Opener {
    Page,
    Ui(WeakFocusHandle),
}

#[derive(Clone, Debug, Default)]
pub struct FocusReturn {
    opener: Option<Opener>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Returned {
    Left,
    Opener,
    Page,
    Fallback,
}

impl FocusReturn {
    pub fn remember(from_page: bool, window: &Window, cx: &App) -> Self {
        let opener = match from_page {
            true => Some(Opener::Page),
            false => window
                .focused(cx)
                .map(|focused| Opener::Ui(focused.downgrade())),
        };
        Self { opener }
    }

    pub fn give_back(
        self,
        close: Close,
        own: &[&FocusHandle],
        fallback: &FocusHandle,
        window: &mut Window,
        cx: &mut App,
    ) -> Returned {
        let before = match &self.opener {
            Some(Opener::Ui(before)) => before.upgrade(),
            _ => None,
        };
        let remembered = match self.opener {
            None => Remembered::Nothing,
            Some(Opener::Page) => Remembered::Page,
            Some(Opener::Ui(_)) => Remembered::Ui {
                alive: before.is_some(),
            },
        };
        let own_focused = own.iter().any(|handle| handle.is_focused(window));
        let returned = returns_to(own_focused, close, remembered);
        match (returned, before) {
            (Returned::Left, _) => {}
            (Returned::Opener, Some(before)) => window.focus(&before, cx),
            _ => window.focus(fallback, cx),
        }
        let elsewhere = returned == Returned::Page
            && (cx.active_window()).is_some_and(|active| active != window.window_handle());
        if elsewhere {
            Returned::Fallback
        } else {
            returned
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Remembered {
    Nothing,
    Page,
    Ui { alive: bool },
}

pub fn returns_to(own_focused: bool, close: Close, opener: Remembered) -> Returned {
    if !own_focused {
        return Returned::Left;
    }
    match opener {
        _ if !close.gives_back() => Returned::Fallback,
        Remembered::Ui { alive: true } => Returned::Opener,
        Remembered::Page => Returned::Page,
        Remembered::Ui { alive: false } | Remembered::Nothing => Returned::Fallback,
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod focus_model {
    use std::collections::{HashSet, VecDeque};

    use super::{By, Close, Remembered, Returned, Why, returns_to};

    const WHYS: [Why; 8] = [
        Why::Escape,
        Why::Toggled,
        Why::CloseCommand,
        Why::PressOutside,
        Why::FocusLeft,
        Why::WindowLeft,
        Why::PointerLeft,
        Why::Chosen,
    ];

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    enum Surface {
        Root,
        Rename,
        Find,
        Page,
        Dialog(usize),
    }

    const DIALOGS: usize = 2;

    #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
    struct Window {
        focus: Surface,
        rename: bool,
        find: bool,
        open: [bool; DIALOGS],
        opener: [Surface; DIALOGS],
        composing: [bool; DIALOGS],
    }

    impl Window {
        fn alive(&self, surface: Surface) -> bool {
            match surface {
                Surface::Root | Surface::Page => true,
                Surface::Rename => self.rename,
                Surface::Find => self.find,
                Surface::Dialog(i) => self.open[i],
            }
        }

        fn remembered(&self, i: usize) -> Remembered {
            match self.opener[i] {
                Surface::Page => Remembered::Page,
                opener => Remembered::Ui {
                    alive: self.alive(opener),
                },
            }
        }

        fn close(&mut self, i: usize, why: Why) -> Option<Returned> {
            let close = match why {
                Why::Escape => Close::escape(self.composing[i])?,
                why => Close::new(why, By::Pointer),
            };
            let own_focused = self.focus == Surface::Dialog(i);
            let returned = returns_to(own_focused, close, self.remembered(i));
            self.open[i] = false;
            self.composing[i] = false;
            self.focus = match returned {
                Returned::Left => self.focus,
                Returned::Opener => self.opener[i],
                Returned::Page => Surface::Page,
                Returned::Fallback => Surface::Root,
            };
            Some(returned)
        }

        fn next(&self) -> Vec<(String, Window)> {
            let mut next = Vec::new();
            let mut add = |what: String, change: &dyn Fn(&mut Window)| {
                let mut window = *self;
                change(&mut window);
                next.push((what, window));
            };
            for i in 0..DIALOGS {
                if !self.open[i] {
                    add(format!("open {i}"), &|w| {
                        w.open[i] = true;
                        w.opener[i] = w.focus;
                        w.focus = Surface::Dialog(i);
                    });
                    continue;
                }
                add(format!("focus {i}"), &|w| w.focus = Surface::Dialog(i));
                if self.focus == Surface::Dialog(i) {
                    add(format!("compose in {i}"), &|w| w.composing[i] = true);
                }
                add(format!("commit in {i}"), &|w| w.composing[i] = false);
                for why in WHYS {
                    add(format!("close {i} {why:?}"), &|w| {
                        let before = *w;
                        let returned = w.close(i, why);
                        check(&before, w, i, why, returned);
                    });
                }
            }
            add("start renaming".into(), &|w| {
                w.rename = true;
                w.focus = Surface::Rename;
            });
            add("open find".into(), &|w| {
                w.find = true;
                w.focus = Surface::Find;
            });
            add("click a tab".into(), &|w| w.focus = Surface::Page);
            add("click the sidebar".into(), &|w| w.focus = Surface::Root);
            add("renaming ends".into(), &|w| {
                w.rename = false;
                if w.focus == Surface::Rename {
                    w.focus = Surface::Root;
                }
            });
            add("find closes".into(), &|w| {
                w.find = false;
                if w.focus == Surface::Find {
                    w.focus = Surface::Root;
                }
            });
            next
        }
    }

    fn check(before: &Window, after: &Window, i: usize, why: Why, returned: Option<Returned>) {
        let Some(returned) = returned else {
            assert!(before.composing[i] && why == Why::Escape);
            assert_eq!(before, after, "Escape while composing closed {i}");
            return;
        };
        if before.focus != Surface::Dialog(i) {
            assert_eq!(returned, Returned::Left);
            assert_eq!(
                after.focus, before.focus,
                "closing {i} by {why:?} took the keyboard from {:?}",
                before.focus
            );
            return;
        }
        let gives_back = Close::new(why, By::Pointer).gives_back();
        let expected = match before.opener[i] {
            _ if !gives_back => Surface::Root,
            Surface::Page => Surface::Page,
            opener if before.alive(opener) => opener,
            _ => Surface::Root,
        };
        assert_eq!(after.focus, expected, "closing {i} by {why:?}");
    }

    #[test]
    fn closing_a_surface_never_takes_the_keyboard_from_another() {
        let start = Window {
            focus: Surface::Root,
            rename: false,
            find: false,
            open: [false; DIALOGS],
            opener: [Surface::Root; DIALOGS],
            composing: [false; DIALOGS],
        };
        let mut seen = HashSet::from([start]);
        let mut queue = VecDeque::from([(start, Vec::<String>::new())]);
        while let Some((window, path)) = queue.pop_front() {
            for (what, next) in window.next() {
                if !next.alive(next.focus) {
                    panic!(
                        "the keyboard is on {:?}, which is gone, after: {}, {what}",
                        next.focus,
                        path.join(", ")
                    );
                }
                if seen.insert(next) {
                    let mut path = path.clone();
                    path.push(what);
                    queue.push_back((next, path));
                }
            }
        }
        let back_to = |surface| seen.iter().any(|w| w.focus == surface);
        assert!(back_to(Surface::Rename) && back_to(Surface::Find) && back_to(Surface::Page));
        assert!(seen.len() > 1000, "{} states", seen.len());
    }
}
