use gpui::{
    Bounds, Context, Entity, Hsla, Pixels, SharedString, Window, div, point, prelude::*, px, rgba,
};

use crate::agents::task::Card;
use crate::command_bar::CommandBar;
use crate::palette::{Palette, Tone};
use crate::shell::ShowStarted;
use crate::tokens::command_bar::{REST_HEIGHT as BAR_HEIGHT, REST_WIDTH as BAR_WIDTH};
use crate::tokens::shell::composer::*;

use super::super::Shell;

pub(in crate::shell) struct Resting {
    pub(in crate::shell) bar: Entity<CommandBar>,
    painted: bool,
    wants_keys: Owed,
    held_for_page: bool,
    space: u64,
    pub(super) recents: gpui::FocusHandle,
    pub(super) recent: usize,
}

fn hung_under(chip: Option<Bounds<Pixels>>, clicked: gpui::Point<Pixels>) -> gpui::Point<Pixels> {
    let Some(chip) = chip else {
        return clicked;
    };
    let names = crate::menu::PADDING + crate::menu::ROW_X + crate::menu::CHECK + crate::menu::GAP;
    chip.origin + point(px(CHIP_INSET - names), chip.size.height + px(MENU_DROP))
}

pub(in crate::shell) const SETTINGS: &str = "Settings…";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Owed {
    No,
    Shown,
    Asked,
}

impl Shell {
    pub(in crate::shell) fn rests_on_bar(&self) -> bool {
        self.selected == 0 && !self.welcome && self.little.is_none()
    }

    pub(in crate::shell) fn step_resting(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.rests_on_bar() {
            if let Some(resting) = self.resting.take() {
                let held = resting.bar.read(cx).field_focus(cx).is_focused(window)
                    || resting.recents.is_focused(window);
                if held {
                    let page_has =
                        self.page_keyboard.is_some() && self.page_has_keyboard(window, cx);
                    if page_has {
                        self.page_keyboard = Some(Some(self.focus_handle.downgrade()));
                    }
                    window.focus(&self.focus_handle, cx);
                    let users_page = self.selected != 0
                        && self.talk_agent().is_none()
                        && self.watched_task_page().is_none();
                    if resting.held_for_page && users_page && !page_has {
                        self.browser.focus_page(cx);
                        log!(
                            "browser: page {} takes the keys the field held",
                            self.selected
                        );
                    }
                }
                log!("browser: resting field dropped");
            }
            return;
        }
        let space = self.space();
        if let Some(resting) = &mut self.resting {
            if resting.space != space {
                resting.space = space;
                resting.wants_keys = Owed::Shown;
                resting.held_for_page = false;
                let bar = resting.bar.clone();
                bar.update(cx, |bar, cx| bar.space_changed(window, cx));
            }
            return self.give_resting_keys(window, cx);
        }
        let bar = self.browser.command_bar_in_place(window, cx);
        let private = self.private;
        bar.update(cx, |bar, cx| bar.rests_in_private(private, cx));
        self.resting = Some(Resting {
            bar,
            painted: false,
            wants_keys: Owed::Shown,
            held_for_page: false,
            space,
            recents: cx.focus_handle(),
            recent: 0,
        });
        cx.on_next_frame(window, |shell, _, cx| {
            if let Some(resting) = &mut shell.resting {
                resting.painted = true;
                cx.notify();
            }
        });
        log!("browser: resting field made");
        self.give_resting_keys(window, cx);
    }

    fn resting_uncovered(&self) -> bool {
        self.rests_on_bar() && self.task_area.is_none() && self.library.is_none()
    }

    pub(in crate::shell) fn keys_to_resting(&mut self, cx: &mut Context<Self>) -> bool {
        if !self.resting_uncovered() {
            return false;
        }
        let Some(resting) = &mut self.resting else {
            return false;
        };
        if self.browser.shown_now() != 0 {
            return false;
        }
        resting.wants_keys = Owed::Asked;
        resting.held_for_page = false;
        cx.notify();
        true
    }

    fn window_has_keys(&self, window: &Window) -> bool {
        if cfg!(target_os = "windows") {
            self.window_main
        } else {
            window.is_window_active()
        }
    }

    fn give_resting_keys(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let still = self.swipe.is_none() && self.settle.is_none();
        let free = self.window_has_keys(window)
            && !self.browser.command_bar_open(cx)
            && self.resting_uncovered();
        let root = self.focus_handle.clone();
        let Some(resting) =
            (self.resting.as_mut()).filter(|resting| resting.wants_keys != Owed::No)
        else {
            return;
        };
        if !(still && free) {
            return;
        }
        let focus = resting.bar.read(cx).field_focus(cx);
        let elsewhere = window
            .focused(cx)
            .is_some_and(|at| at != root && at != focus);
        let owed = std::mem::replace(&mut resting.wants_keys, Owed::No);
        if owed == Owed::Shown && elsewhere {
            return;
        }
        window.focus(&focus, cx);
        let hold = self.browser.shown_now() == 0;
        if let Some(resting) = &mut self.resting {
            resting.held_for_page = hold && owed == Owed::Shown;
        }
        if hold {
            self.hold_keyboard_for_page(cx);
        }
        log!("browser: resting field has the keyboard");
    }

    #[cfg(test)]
    pub(in crate::shell) fn field_asked(&self, window: &Window, cx: &gpui::App) -> bool {
        self.resting.as_ref().is_some_and(|resting| {
            resting.wants_keys == Owed::Asked
                || resting.bar.read(cx).field_focus(cx).is_focused(window)
        })
    }

    pub(in crate::shell) fn focus_resting(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(resting) = &mut self.resting {
            resting.held_for_page = false;
            let focus = resting.bar.read(cx).field_focus(cx);
            window.focus(&focus, cx);
        }
    }

    pub(in crate::shell) fn assistants_learned(&mut self, cx: &mut Context<Self>) {
        let private = self.private;
        if let Some(resting) = &self.resting {
            resting.bar.update(cx, |bar, cx| {
                bar.rests_in_private(private, cx);
                bar.agents_changed(cx);
            });
        }
    }

    pub fn bar_starting(&mut self) {
        self.show_started = Some(ShowStarted::Asked {
            home: self.space(),
            over: self.selected,
        });
    }

    pub fn composed_started(&mut self, agent: Option<SharedString>) {
        let Some(ShowStarted::Asked { over, .. }) = self.show_started else {
            return;
        };
        self.show_started = agent.map(|agent| ShowStarted::Task { agent, over });
    }

    pub(in crate::shell) fn show_started_task(
        &mut self,
        was: Option<&[SharedString]>,
        cx: &mut Context<Self>,
    ) {
        let started = |card: &&Card| match &self.show_started {
            Some(ShowStarted::Asked { home, .. }) => {
                card.home == *home && was.is_some_and(|was| !was.contains(&card.agent))
            }
            Some(ShowStarted::Task { agent, .. }) => card.agent == *agent,
            None => false,
        };
        let Some(card) = self.task_cards.iter().find(started) else {
            return;
        };
        let over = self.show_started.as_ref().map_or(0, ShowStarted::over);
        let (agent, home, space) = (card.agent.clone(), card.home, card.space);
        if space != 0 && self.task_space(space).is_none() {
            self.show_started = Some(ShowStarted::Task { agent, over });
            return;
        }
        self.show_started = None;
        if self.selected == over && self.space() == home {
            self.show_task(agent, cx);
        }
    }

    pub(in crate::shell) fn resting_page(
        &mut self,
        frame: Bounds<Pixels>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Div> {
        let width = f32::from(frame.size.width);
        let resting = self.resting.as_ref()?;
        let (bar, painted) = (resting.bar.clone(), resting.painted);
        let top = group_top(f32::from(frame.size.height));
        let bar_width = BAR_WIDTH.min(width - 2. * FIELD_GUTTER).max(0.);
        let idle = {
            let bar = bar.read(cx);
            bar.typed_text(cx).is_empty() && !bar.composing_thread()
        };
        let recents = (painted && idle)
            .then(|| self.recents_plate(bar_width, window, cx))
            .flatten();
        let bar = div()
            .debug_selector(|| "resting-bar".into())
            .absolute()
            .top(px(top))
            .left(px((width - bar_width) / 2.))
            .w(px(bar_width))
            .on_action(
                cx.listener(|shell, _: &crate::command_bar::Next, window, cx| {
                    shell.into_recents(window, cx)
                }),
            )
            .child(bar);
        let hint = self.landing_hint(top, width, cx);
        Some(
            div()
                .size_full()
                .relative()
                .flex()
                .flex_col()
                .items_center()
                .pt(px(top + BAR_HEIGHT))
                .children(hint)
                .children(recents)
                .child(bar),
        )
    }
}

pub(in crate::shell) fn group_top(height: f32) -> f32 {
    (height * COLUMN_DOWN).max(TOP)
}

pub(super) fn rim(palette: &Palette, dark: u32) -> Hsla {
    match palette.tone {
        Tone::Dark => rgba(dark).into(),
        Tone::Light => palette.plate(LIGHT_RIM),
    }
}
