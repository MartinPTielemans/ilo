use gpui::{Context, FontWeight, SharedString, div, point, prelude::*, px, size, svg};

use super::{
    Command, HAIRLINE, PLATE_INSET, PLATE_RADIUS, SECONDARY, Shell, TITLE, URL_BUTTON_GLYPH,
    URL_FIELD, URL_FIELD_HEIGHT, URL_FIELD_TEXT_X, URL_FIELD_TOP,
};
use crate::elevation::Level;
use crate::palette::Ground;
use crate::selectable::Selection;
use crate::tokens::shell::NAV;
use crate::tokens::shell::{NAV_SIZE, NAV_TOP, SIDEBAR_BUTTON_X, SIGN_IN_BAR};
use crate::tokens::text;

const LOCK_GAP: f32 = 6.;

pub(super) struct SignIn {
    pub(super) title: SharedString,
    pub(super) selection: Selection,
}

impl Shell {
    pub fn sign_in_window(
        browser: std::rc::Rc<dyn super::browser::Browser>,
        space: u64,
        profile: u64,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut shell = Self::little_window(browser, space, 0, profile, None, cx);
        let selection = Selection::new(cx);
        let keys = cx.weak_entity();
        selection.on_press(move |_, cx| {
            if let Some(shell) = keys.upgrade() {
                shell.update(cx, |shell, cx| shell.take_keyboard(cx));
            }
        });
        if let Some(little) = shell.little.as_mut() {
            little.sign_in = Some(SignIn {
                title: SharedString::default(),
                selection,
            });
        }
        shell
    }

    pub fn sign_in_title(&self) -> Option<SharedString> {
        let little = self.little.as_ref()?;
        little.sign_in.as_ref().map(|sign_in| sign_in.title.clone())
    }

    pub(super) fn is_sign_in(&self) -> bool {
        (self.little.as_ref()).is_some_and(|little| little.sign_in.is_some())
    }

    pub fn set_sign_in_title(&mut self, title: SharedString, cx: &mut Context<Self>) {
        let Some(sign_in) = (self.little.as_mut()).and_then(|little| little.sign_in.as_mut())
        else {
            return;
        };
        sign_in.title = title;
        self.update_title(cx);
        cx.notify();
    }

    pub(super) fn sign_in_bar(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let sign_in = self.little.as_ref()?.sign_in.as_ref()?;
        if self.page_fullscreen {
            return None;
        }
        let url = self.url(self.selected);
        let title = div()
            .id("sign-in-title")
            .absolute()
            .top(px(NAV_TOP))
            .left(px(SIDEBAR_BUTTON_X))
            .right(px(SIDEBAR_BUTTON_X))
            .h(px(NAV_SIZE))
            .flex()
            .items_center()
            .justify_center()
            .text_size(px(text::BODY))
            .font_weight(FontWeight::MEDIUM)
            .text_color(self.palette.text(TITLE))
            .child(div().min_w(px(0.)).truncate().child(sign_in.title.clone()));
        let lock = match url.starts_with("https://") {
            true => "icons/lock.svg",
            false => "icons/lock-open.svg",
        };
        sign_in.selection.begin_frame(self.palette.selection());
        let width = self.viewport.width - px(2. * PLATE_INSET);
        let bounds = gpui::Bounds::new(
            point(px(PLATE_INSET), px(URL_FIELD_TOP)),
            size(width, px(URL_FIELD_HEIGHT)),
        );
        let address = div()
            .id("sign-in-address")
            .absolute()
            .left(bounds.left())
            .top(bounds.top())
            .w(bounds.size.width)
            .h(bounds.size.height)
            .flex()
            .items_center()
            .gap(px(LOCK_GAP))
            .px(px(URL_FIELD_TEXT_X - PLATE_INSET))
            .rounded(px(PLATE_RADIUS))
            .block_mouse_except_scroll()
            .bg(self.palette.ground_plate(Ground::Field, URL_FIELD))
            .text_size(px(text::BODY))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(PLATE_RADIUS))
                    .border(px(HAIRLINE))
                    .border_color(Level::Resting.rim_in(&self.palette)),
            )
            .child(
                svg()
                    .flex_none()
                    .path(lock)
                    .size(px(URL_BUTTON_GLYPH))
                    .text_color(self.palette.glyph(NAV)),
            )
            .child(
                div()
                    .min_w(px(0.))
                    .flex_1()
                    .truncate()
                    .text_color(self.palette.text(SECONDARY))
                    .child(sign_in.selection.text(0, 0, url)),
            );
        let address = sign_in.selection.keys(address);
        let _ = cx;
        Some(
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(px(SIGN_IN_BAR))
                .child(title)
                .child(address),
        )
    }
}

pub(super) fn sign_in_runs(command: Command) -> bool {
    matches!(
        command,
        Command::NewWindow
            | Command::NewPrivateWindow
            | Command::CloseWindow
            | Command::CloseTab
            | Command::Undo
            | Command::Redo
            | Command::Find
            | Command::FindNext
            | Command::FindPrevious
            | Command::JumpToSelection
            | Command::Back
            | Command::Forward
            | Command::Reload
            | Command::ForceReload
            | Command::Stop
            | Command::ActualSize
            | Command::ZoomIn
            | Command::ZoomOut
            | Command::ToggleFullScreen
            | Command::Exit
    )
}
