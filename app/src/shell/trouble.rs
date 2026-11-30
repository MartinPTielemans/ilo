use std::time::Instant;

use gpui::{
    App, Bounds, Context, Div, FontWeight, Hsla, MouseButton, Pixels, Stateful, Window, div,
    prelude::*, px, rgb, svg,
};

use super::{
    SECONDARY, SPEAKER_DRAWN, SPEAKER_GAP, SPEAKER_SIZE, Shell, TITLE, Trouble,
    empty::FADE,
    fade_at,
    panes::pane_frames,
    permission::{BUTTONS_TOP, card_button, card_listener},
};

pub(super) const STOPPED: &str = "This page stopped";
pub const RELOAD: &str = "Reload";
pub const NOT_RESPONDING: &str = "Not responding";
pub const WAIT: &str = "Wait";
use crate::tokens::palette::NEEDS_YOU;
use crate::tokens::shell::trouble::BUTTON_INSET;
use crate::tokens::shell::trouble::LINE;
use crate::tokens::shell::trouble::WORDS_SIZE;
use crate::tokens::text;
pub(super) const CARD_GLYPH: &str = "icons/triangle-alert.svg";
pub(super) const MARK: &str = "icons/circle-alert.svg";

#[derive(Default)]
pub(super) struct CrashCard {
    since: Option<Instant>,
    settled: bool,
}

impl Shell {
    pub(super) fn trouble_changed(&mut self, tab: u64, trouble: Trouble, cx: &mut Context<Self>) {
        log!("browser: page {tab} trouble {}", name(trouble));
        match trouble {
            Trouble::Crashed => {
                self.crash_cards.entry(tab).or_default();
            }
            _ => {
                self.crash_cards.remove(&tab);
            }
        }
        self.note_hang(cx);
    }

    pub(super) fn note_hang(&mut self, cx: &mut Context<Self>) {
        let tab = self.selected;
        let hung = tab != 0 && self.page(tab).trouble == Trouble::Hung && self.browser.in_front();
        let hung = hung.then_some(tab);
        if hung == self.hang_noted {
            return;
        }
        if let Some(before) = std::mem::replace(&mut self.hang_noted, hung) {
            self.browser.hang_note(before, false, cx);
        }
        if let Some(tab) = hung {
            self.browser.hang_note(tab, true, cx);
        }
    }

    fn crash_shown(&self) -> u64 {
        match self.task_area {
            Some(_) => self.task_page_live().unwrap_or(0),
            None => self.selected,
        }
    }

    pub(super) fn step_crash_cards(&mut self, window: &mut Window) {
        if self.crash_cards.is_empty() {
            return;
        }
        let panes = self.panes(self.crash_shown());
        let now = Instant::now();
        for (&tab, card) in &mut self.crash_cards {
            if !panes.contains(&tab) {
                *card = CrashCard::default();
                continue;
            }
            let since = *card.since.get_or_insert(now);
            if now.duration_since(since).as_secs_f32() < FADE {
                window.request_animation_frame();
            } else if !std::mem::replace(&mut card.settled, true) {
                log!("browser: crash card shown {tab}");
            }
        }
    }

    pub(super) fn crash_cards(
        &self,
        frame: Bounds<Pixels>,
        cx: &mut Context<Self>,
    ) -> Vec<Stateful<Div>> {
        let shown = self.crash_shown();
        if self.crash_cards.is_empty() || shown == 0 {
            return Vec::new();
        }
        let panes = self.panes(shown);
        let (stacked, shares) = (self.stacked(shown), self.shares(shown));
        let now = Instant::now();
        pane_frames(frame, panes.len(), stacked, &shares)
            .into_iter()
            .zip(panes)
            .filter_map(|(bounds, tab)| {
                let card = self.crash_cards.get(&tab)?;
                let opacity = card.since.map_or(0., |since| {
                    fade_at(
                        0.,
                        1.,
                        now.saturating_duration_since(since).as_secs_f32(),
                        FADE,
                    )
                });
                let reload = card_button(&self.palette, "crash-reload", RELOAD)
                    .child(card_listener("crash reload", &self.crash_reload_drawn, tab))
                    .flex_none()
                    .px(px(BUTTON_INSET))
                    .on_click(cx.listener(move |shell, _, _, cx| {
                        log!("browser: crash card reload {tab}");
                        shell.browser.reload(tab, false, cx);
                    }));
                let words = div()
                    .text_size(px(WORDS_SIZE))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(self.palette.text(TITLE))
                    .child(STOPPED);
                Some(
                    div()
                        .id(("crash-card", tab))
                        .absolute()
                        .left(bounds.left())
                        .top(bounds.top())
                        .w(bounds.size.width)
                        .h(bounds.size.height)
                        .flex()
                        .flex_col()
                        .items_center()
                        .justify_center()
                        .text_size(px(text::BODY))
                        .line_height(px(LINE))
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |shell, _, _, cx| {
                                cx.stop_propagation();
                                if shell.watch_tile_shown() == Some(tab) {
                                    shell.press_watch_tile(cx);
                                } else {
                                    shell.page_pressed(tab, cx);
                                }
                                if shell.task_area.is_none() && shell.selected != tab {
                                    shell.select(tab, cx);
                                }
                            }),
                        )
                        .child(card_listener("crash card", &self.crash_drawn, tab))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .items_center()
                                .opacity(opacity)
                                .child(words)
                                .child(div().mt(px(BUTTONS_TOP)).flex().child(reload)),
                        ),
                )
            })
            .collect()
    }

    pub(super) fn trouble_mark(&self, tab: u64) -> Option<Div> {
        (matches!(self.page(tab).trouble, Trouble::Crashed | Trouble::Hung))
            .then(|| mark(self.palette.text(SECONDARY)))
    }

    pub(super) fn waiting_mark(&self, tab: u64) -> Option<Div> {
        self.waits(tab).then(|| mark(rgb(NEEDS_YOU).into()))
    }

    pub(super) fn waits(&self, tab: u64) -> bool {
        self.questions.contains_key(&tab) || self.page_dialogs.contains_key(&tab)
    }

    pub(super) fn note_waits(&self, tab: u64, cx: &mut App) {
        crate::needs_you::tab_waits(tab, self.waits(tab), cx);
    }
}

fn mark(color: Hsla) -> Div {
    div()
        .flex_none()
        .mr(px(SPEAKER_GAP))
        .size(px(SPEAKER_SIZE))
        .flex()
        .items_center()
        .justify_center()
        .child(svg().path(MARK).size(px(SPEAKER_DRAWN)).text_color(color))
}

fn name(trouble: Trouble) -> String {
    match trouble {
        Trouble::Fine => "fine".into(),
        Trouble::Crashed => "crashed".into(),
        Trouble::Hung => "hung".into(),
        Trouble::NetworkError(code) => format!("network {code}"),
    }
}

#[cfg(test)]
mod tests;
