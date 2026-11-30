use gpui::{App, ClickEvent, Entity, FocusHandle, WeakFocusHandle, Window};

use crate::text_input::TextInput;

pub fn submits<'a>(fields: impl IntoIterator<Item = &'a Entity<TextInput>>, cx: &App) -> bool {
    !composing(fields, cx)
}

fn composing<'a>(fields: impl IntoIterator<Item = &'a Entity<TextInput>>, cx: &App) -> bool {
    (fields.into_iter()).any(|field| field.read(cx).composing())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
        (!composing(fields, cx)).then_some(Self::new(Why::Escape, By::Keyboard))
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
        if !own.iter().any(|handle| handle.is_focused(window)) {
            return Returned::Left;
        }
        let opener = self.opener.filter(|_| close.gives_back());
        match opener {
            Some(Opener::Ui(before)) => match before.upgrade() {
                Some(before) => {
                    window.focus(&before, cx);
                    Returned::Opener
                }
                None => {
                    window.focus(fallback, cx);
                    Returned::Fallback
                }
            },
            Some(Opener::Page) => {
                window.focus(fallback, cx);
                let elsewhere =
                    (cx.active_window()).is_some_and(|active| active != window.window_handle());
                if elsewhere {
                    Returned::Fallback
                } else {
                    Returned::Page
                }
            }
            None => {
                window.focus(fallback, cx);
                Returned::Fallback
            }
        }
    }
}

#[cfg(test)]
mod tests;
