use std::time::Instant;

use gpui::{Context, MouseButton, Pixels, Point, Stateful, Window, div, prelude::*, px, rgba};

use super::onboarding;
use super::{
    Command, SECONDARY, Shell,
    display_face::{cap_top, display_text},
    fade_at,
    keys::user_keys,
};
use crate::palette::{Palette, Tone};

pub(super) const FADE: f32 = 0.1;
use crate::product;
use crate::product::PRODUCT;
use crate::tokens::shell::empty::BUTTON_GAP;
use crate::tokens::shell::empty::KEYS_FILL;
use crate::tokens::shell::empty::KEYS_GAP;
use crate::tokens::shell::empty::KEYS_HEIGHT;
use crate::tokens::shell::empty::KEYS_INSET;
use crate::tokens::shell::empty::KEYS_RADIUS;
use crate::tokens::shell::empty::KEYS_SIZE;
use crate::tokens::shell::empty::MARK_GAP;
use crate::tokens::shell::empty::MARK_SIZE;
use crate::tokens::shell::empty::NAME;
use crate::tokens::shell::empty::NAME_GAP;
use crate::tokens::shell::empty::NAME_LINE;
use crate::tokens::shell::empty::NAME_SIZE;
use crate::tokens::shell::empty::WELCOME_LINE;
use crate::tokens::shell::empty::WELCOME_MARK;
use crate::tokens::shell::empty::WELCOME_SIZE;
use crate::tokens::shell::empty::WORDS_SIZE;

impl Shell {
    pub fn set_welcome(&mut self, cx: &mut Context<Self>) {
        self.welcome = true;
        cx.notify();
    }

    pub(super) fn step_empty(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.step_resting(window, cx);
        if self.selected != 0 {
            self.empty_since = None;
            self.empty_settled = false;
            self.welcome = false;
            self.drop_hint();
            self.card_back = None;
            return;
        }
        let now = cx.background_executor().now();
        let since = *self.empty_since.get_or_insert(now);
        if self.bar_over_card {
            return;
        }
        let since = self.card_back.map_or(since, |back| back.max(since));
        if now.saturating_duration_since(since).as_secs_f32() < FADE {
            window.request_animation_frame();
        } else if !std::mem::replace(&mut self.empty_settled, true) {
            log!("browser: empty card shown");
            if self.welcome {
                log!("browser: welcome shown");
            }
        }
    }

    pub(super) fn set_bar_over_card(&mut self, over: bool, cx: &mut Context<Self>) {
        if std::mem::replace(&mut self.bar_over_card, over) == over {
            return;
        }
        if !over && self.selected == 0 {
            self.card_back = Some(cx.background_executor().now());
            self.empty_settled = false;
        }
        log!(
            "browser: empty card {}",
            if over { "under the bar" } else { "back" }
        );
        cx.notify();
    }

    pub(super) fn empty_opacity(&self, now: Instant) -> f32 {
        let Some(since) = self.empty_since.filter(|_| self.selected == 0) else {
            return 0.;
        };
        fade_at(
            0.,
            1.,
            now.saturating_duration_since(since).as_secs_f32(),
            FADE,
        )
    }

    pub(super) fn card_opacity(&self, now: Instant) -> f32 {
        let flow = (self.onboarding.as_ref()).is_some_and(|flow| flow.ending.is_none());
        if self.bar_over_card || flow {
            return 0.;
        }
        let back = self.card_back.map_or(1., |back| {
            fade_at(
                0.,
                1.,
                now.saturating_duration_since(back).as_secs_f32(),
                FADE,
            )
        });
        self.empty_opacity(now).min(back)
    }

    pub(super) fn empty_card_hit(&self, at: Point<Pixels>) -> bool {
        self.selected == 0 && self.page_frame(self.viewport).0.contains(&at)
    }

    pub(super) fn empty_card(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Stateful<gpui::Div>> {
        if self.selected != 0 {
            return None;
        }
        let (frame, _) = self.page_frame(self.viewport);
        let page = match self.rests_on_bar() {
            true => self.resting_page(frame, window, cx),
            false => None,
        };
        if let Some(page) = page {
            let opacity = self.empty_opacity(cx.background_executor().now());
            return Some(
                div()
                    .id("empty-card")
                    .absolute()
                    .left(frame.left())
                    .top(frame.top())
                    .w(frame.size.width)
                    .h(frame.size.height)
                    .on_click(cx.listener(|shell, _, window, cx| shell.focus_resting(window, cx)))
                    .child(page.opacity(opacity)),
            );
        }
        let sign = match self.welcome {
            true => welcome(&self.palette, cx),
            false => self.sign(cx),
        };
        Some(
            div()
                .id("empty-card")
                .absolute()
                .left(frame.left())
                .top(frame.top())
                .w(frame.size.width)
                .h(frame.size.height)
                .flex()
                .items_center()
                .justify_center()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|shell, _, _, cx| shell.pressed_bar_target(cx)),
                )
                .on_click(cx.listener(|shell, _, _, cx| {
                    shell.clicked_bar_target(Command::NewTab, "card", cx)
                }))
                .child(sign.opacity(self.card_opacity(cx.background_executor().now())))
                .children(self.welcome_hint(
                    f32::from(frame.top()),
                    f32::from(frame.size.width),
                    cx,
                )),
        )
    }

    fn sign(&self, cx: &mut Context<Self>) -> gpui::Div {
        let keys = user_keys(cx).label(Command::NewTab).map(|keys| {
            div()
                .h(px(KEYS_HEIGHT))
                .px(px(KEYS_INSET))
                .flex()
                .items_center()
                .rounded(px(KEYS_RADIUS))
                .bg(self.palette.plate(rgba(KEYS_FILL).a))
                .text_size(px(KEYS_SIZE))
                .child(keys)
        });
        let line = div()
            .flex()
            .items_center()
            .gap(px(KEYS_GAP))
            .text_color(self.palette.gray(SECONDARY))
            .child(div().text_size(px(WORDS_SIZE)).child("New Tab"))
            .children(keys);
        let sign = div()
            .flex()
            .flex_col()
            .items_center()
            .child(product::mark(MARK_SIZE, &self.palette));
        match self
            .shown_space()
            .map(|space| space.name.clone())
            .filter(|name| !name.is_empty())
        {
            Some(name) => sign
                .child(
                    display_text(name, NAME_SIZE, NAME_LINE, cx)
                        .mt(px(MARK_GAP - cap_top(NAME_SIZE, NAME_LINE)))
                        .text_color(self.palette.text(rgba(NAME).a)),
                )
                .child(line.mt(px(NAME_GAP))),
            None => sign.child(line.mt(px(MARK_GAP))),
        }
    }
}

fn welcome(palette: &Palette, cx: &mut Context<Shell>) -> gpui::Div {
    let keys = user_keys(cx).label(Command::NewTab).map(Into::into);
    let button = div()
        .id("welcome-button")
        .debug_selector(|| "welcome-button".into())
        .mt(px(BUTTON_GAP))
        .child("Open a new tab");
    div()
        .flex()
        .flex_col()
        .items_center()
        .child(product::mark(MARK_SIZE * WELCOME_MARK, palette))
        .child(
            display_text(
                format!("Welcome to {PRODUCT}"),
                WELCOME_SIZE,
                WELCOME_LINE,
                cx,
            )
            .debug_selector(|| "welcome-title".into())
            .mt(px(MARK_GAP - cap_top(WELCOME_SIZE, WELCOME_LINE)))
            .text_color(palette.text(rgba(NAME).a)),
        )
        .child(onboarding::main_button(
            button,
            keys,
            palette.tone == Tone::Light,
        ))
}

pub(super) mod composer;
mod hint;
pub(super) mod recents;
pub use hint::field_typed;
#[cfg(test)]
mod tests;
