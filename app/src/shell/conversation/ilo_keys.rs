use std::time::{Duration, Instant};

use gpui::{
    App, Bounds, Context, FocusHandle, Focusable, KeyBinding, Pixels, Task, Window, actions,
};

use super::super::agent_bar::Bar;
use super::TalkView;
use crate::agents::task::Line;
use crate::agents::task::ilo::{self, IloButton};
use crate::agents::tier::PROTECT;
use crate::tokens::shell::conversation::ilo::ARM;

actions!(ilo_keys, [IloPress, IloNext, IloBack, IloLeave]);

pub(super) const CONTEXT: &str = "IloLine";

pub(super) const MOST: usize = 3;

pub fn bind(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("enter", IloPress, Some(CONTEXT)),
        KeyBinding::new("space", IloPress, Some(CONTEXT)),
        KeyBinding::new("tab", IloNext, Some(CONTEXT)),
        KeyBinding::new("shift-tab", IloBack, Some(CONTEXT)),
        KeyBinding::new("escape", IloLeave, Some(CONTEXT)),
    ]);
}

pub(super) struct IloKeys {
    pub(super) line: usize,
    pub(super) at: usize,
    button: IloButton,
    page: bool,
    was: Option<FocusHandle>,
    pub(super) last: Instant,
    due: bool,
    leaving: Option<&'static str>,
    told: Told,
    wait: Option<Task<()>>,
}

pub(super) fn place((line, button): (usize, IloButton), bounds: Bounds<Pixels>) -> String {
    format!(
        "browser: ilo line {line} {} at {:.0} {:.0} {:.0} {:.0}",
        super::words::button(button),
        f32::from(bounds.origin.x),
        f32::from(bounds.origin.y),
        f32::from(bounds.size.width),
        f32::from(bounds.size.height)
    )
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Guard {
    last: Instant,
    stood: Option<Option<Instant>>,
}

impl Guard {
    pub(super) fn of(last: Instant, button: IloButton, since: Option<Instant>) -> Self {
        Self {
            last,
            stood: button.widens().then_some(since),
        }
    }

    fn passed(self, now: Instant) -> bool {
        now.saturating_duration_since(self.last) >= PROTECT
            && (self.stood).is_none_or(|stood| stood.is_some_and(|since| super::armed(since, now)))
    }

    fn ends(self) -> Option<Instant> {
        let protect = self.last + PROTECT;
        match self.stood {
            None => Some(protect),
            Some(since) => Some(protect.max(since? + Duration::from_secs_f32(ARM))),
        }
    }
}

#[derive(Default)]
pub(super) struct Told {
    of: Option<Guard>,
    ready: bool,
}

#[derive(Debug, PartialEq)]
pub(super) enum Tell {
    Ready,
    Wait(Instant),
    Nothing,
}

impl Told {
    pub(super) fn step(&mut self, guard: Guard, now: Instant, woke: bool) -> Tell {
        let same = self.of == Some(guard);
        if same && self.ready {
            return Tell::Nothing;
        }
        self.of = Some(guard);
        self.ready = guard.passed(now);
        if self.ready {
            return Tell::Ready;
        }
        if same && !woke {
            return Tell::Nothing;
        }
        match guard.ends() {
            Some(end) => Tell::Wait(end.max(now + Duration::from_millis(1))),
            None => Tell::Nothing,
        }
    }
}

pub(super) struct Left {
    to: Option<FocusHandle>,
}

impl TalkView {
    fn keyed_line(&self, beside: Option<u64>) -> Option<(usize, Option<u64>, Vec<IloButton>)> {
        (self.shown.as_ref()?.lines.iter().rev()).find_map(|line| match line {
            Line::Ilo(line) => {
                let buttons = ilo::drawn(line, beside);
                (!buttons.is_empty()).then(|| (line.key, ilo::tab(&line.kind), buttons))
            }
            _ => None,
        })
    }

    pub(super) fn focus_ilo(
        &mut self,
        page: bool,
        beside: Option<u64>,
        cx: &mut Context<Self>,
    ) -> bool {
        if let Some(keys) = &mut self.ilo_keys {
            keys.leaving = Some("key");
            cx.notify();
            return true;
        }
        let Some((line, _, buttons)) = self.keyed_line(beside) else {
            return false;
        };
        log!("browser: ilo keys on {line} {:?}", buttons[0]);
        self.ilo_keys = Some(IloKeys {
            line,
            at: 0,
            button: buttons[0],
            page,
            was: None,
            last: Instant::now(),
            due: true,
            leaving: None,
            told: Told::default(),
            wait: None,
        });
        cx.notify();
        true
    }

    pub(super) fn ilo_keys_left(&mut self, why: &'static str, cx: &mut Context<Self>) {
        let Some(keys) = self.ilo_keys.take() else {
            return;
        };
        log!("browser: ilo keys left by {why}");
        let field = !keys.page && why != "page";
        self.ilo_left = Some(Left {
            to: field.then(|| keys.was.unwrap_or_else(|| self.reply.focus_handle(cx))),
        });
        cx.notify();
    }

    pub(super) fn ilo_keys_undrawn(&mut self, why: &'static str) {
        if self.ilo_keys.take().is_some() {
            log!("browser: ilo keys left by {why}");
        }
        self.ilo_left = None;
    }

    fn ilo_stop_focused(&self, window: &Window) -> bool {
        self.ilo_stops.iter().any(|stop| stop.is_focused(window))
    }

    fn ilo_focus_left(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(left) = self.ilo_left.take() else {
            return;
        };
        if !self.ilo_stop_focused(window) {
            return;
        }
        match (left.to, self.shell.upgrade()) {
            (Some(to), _) => window.focus(&to, cx),
            (None, Some(shell)) => window.focus(&shell.read(cx).focus_handle.clone(), cx),
            (None, None) => {}
        }
    }

    pub(super) fn ilo_keys_leave(&mut self, why: &'static str, cx: &mut Context<Self>) {
        if let Some(keys) = &mut self.ilo_keys {
            keys.leaving = Some(why);
            cx.notify();
        }
    }

    pub(super) fn ilo_ring(&self, line: usize) -> Option<usize> {
        (self.ilo_keys.as_ref())
            .filter(|keys| keys.line == line && keys.leaving.is_none())
            .map(|keys| keys.at)
    }

    pub(super) fn step_ilo_keys(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ilo_focus_left(window, cx);
        let keyed = self.keyed_line(self.beside(cx));
        let Some(keys) = &mut self.ilo_keys else {
            return;
        };
        let why = match keyed {
            _ if keys.leaving.is_some() => keys.leaving.unwrap_or("key"),
            Some((line, _, buttons)) if line == keys.line => {
                keys.at = keys.at.min(buttons.len() - 1);
                keys.button = buttons[keys.at];
                let ringed = &self.ilo_stops[keys.at];
                if std::mem::take(&mut keys.due) {
                    keys.was = window.focused(cx);
                    window.focus(ringed, cx);
                } else if !self.ilo_stops.iter().any(|stop| stop.is_focused(window)) {
                    self.ilo_keys = None;
                    log!("browser: ilo keys left by focus");
                }
                if crate::checked() {
                    cx.defer_in(window, |view, _, cx| view.tell_ilo_keys_ready(None, cx));
                }
                return;
            }
            _ => "line",
        };
        let Some(keys) = self.ilo_keys.take() else {
            return;
        };
        log!("browser: ilo keys back by {why}");
        if keys.page {
            if let Some(shell) = self.shell.upgrade() {
                shell.update(cx, |shell, cx| {
                    window.focus(&shell.focus_handle, cx);
                    shell.browser.focus_page(cx);
                });
            }
            return;
        }
        match keys.was {
            Some(was) => window.focus(&was, cx),
            None => window.focus(&self.reply.focus_handle(cx), cx),
        }
    }

    pub(super) fn ilo_guard(&self) -> Option<Guard> {
        let keys = self
            .ilo_keys
            .as_ref()
            .filter(|keys| keys.leaving.is_none())?;
        let drawn = self.ilo_drawn.borrow();
        let since = drawn
            .get(&(keys.line, keys.button))
            .map(|(_, since)| *since);
        Some(Guard::of(keys.last, keys.button, since))
    }

    fn tell_ilo_keys_ready(&mut self, woke: Option<Guard>, cx: &mut Context<Self>) {
        let Some(guard) = self.ilo_guard() else {
            return;
        };
        let Some(keys) = &mut self.ilo_keys else {
            return;
        };
        match keys.told.step(guard, Instant::now(), woke == Some(guard)) {
            Tell::Ready => log!("browser: ilo keys ready on {}", keys.line),
            Tell::Wait(end) => {
                let wait = end.saturating_duration_since(Instant::now());
                keys.wait = Some(cx.spawn(async move |view, cx| {
                    cx.background_executor().timer(wait).await;
                    (view.update(cx, |view, cx| view.tell_ilo_keys_ready(Some(guard), cx))).ok();
                }));
            }
            Tell::Nothing => {}
        }
    }

    fn ilo_key_counts(&mut self) -> bool {
        let Some(keys) = &mut self.ilo_keys else {
            return false;
        };
        let now = Instant::now();
        let after = now.saturating_duration_since(keys.last);
        keys.last = now;
        if after < PROTECT {
            log!(
                "browser: ilo key ignored, {} ms after the last",
                after.as_millis()
            );
            return false;
        }
        true
    }

    fn ringed_line(&mut self, cx: &mut Context<Self>) -> Option<(Option<u64>, Vec<IloButton>)> {
        let keyed = self.keyed_line(self.beside(cx));
        let keys = self.ilo_keys.as_ref()?;
        match keyed {
            Some((line, tab, buttons))
                if line == keys.line && buttons.get(keys.at) == Some(&keys.button) =>
            {
                Some((tab, buttons))
            }
            _ => {
                self.ilo_keys_leave("line", cx);
                None
            }
        }
    }

    pub(super) fn ilo_press(&mut self, _: &IloPress, _: &mut Window, cx: &mut Context<Self>) {
        let Some((tab, _)) = self.ringed_line(cx) else {
            return;
        };
        if !self.ilo_key_counts() {
            return;
        }
        let Some(keys) = &self.ilo_keys else {
            return;
        };
        let (line, button) = (keys.line, keys.button);
        log!("browser: ilo key pressed {button:?}");
        self.press_ilo((line, button), tab, cx);
    }

    fn ilo_move(&mut self, by: isize, window: &mut Window, cx: &mut Context<Self>) {
        let Some((_, buttons)) = self.ringed_line(cx) else {
            return;
        };
        let Some(keys) = &mut self.ilo_keys else {
            return;
        };
        keys.at = (keys.at as isize + by).rem_euclid(buttons.len() as isize) as usize;
        keys.button = buttons[keys.at];
        keys.last = Instant::now();
        window.focus(&self.ilo_stops[keys.at], cx);
        cx.notify();
    }

    pub(super) fn ilo_next(&mut self, _: &IloNext, window: &mut Window, cx: &mut Context<Self>) {
        self.ilo_move(1, window, cx);
    }

    pub(super) fn ilo_back(&mut self, _: &IloBack, window: &mut Window, cx: &mut Context<Self>) {
        self.ilo_move(-1, window, cx);
    }

    pub(super) fn ilo_leave(&mut self, _: &IloLeave, _: &mut Window, cx: &mut Context<Self>) {
        self.ilo_keys_leave("escape", cx);
    }
}

impl super::super::Shell {
    fn talk_drawn(&self) -> bool {
        (self.talk.as_ref()).is_some_and(|talk| self.task_open() == Some(talk.space))
            && (self.task_page_drawn().is_none() || self.task_standing())
    }

    pub(in crate::shell) fn focus_agent_question(&mut self, from: &str, cx: &mut Context<Self>) {
        if from == "ui" && self.browser.key_repeated() {
            return;
        }
        let Some(view) = self.talk.as_ref().map(|talk| talk.view.clone()) else {
            return;
        };
        let page = from == "page"
            || (self.browser.page_has_keyboard(cx)).unwrap_or(self.page_keyboard.is_some());
        if !self.talk_drawn() {
            self.focus_key_leaves_page(page, cx);
            return;
        }
        let beside = self.watched_task_page().map(|(_, tab)| tab);
        if view.update(cx, |view, cx| view.focus_ilo(page, beside, cx)) {
            self.take_keyboard(cx);
            return;
        }
        if beside.is_none() {
            return;
        }
        if view.read(cx).takes_reply() {
            self.take_keyboard(cx);
            self.focus_talk = true;
            cx.notify();
        } else {
            self.focus_key_leaves_page(page, cx);
        }
    }

    fn focus_key_leaves_page(&mut self, page: bool, cx: &mut Context<Self>) {
        let held = matches!(self.agent_bar(), Some(Bar::Held { .. }));
        if let Some((_, tab)) = self.watched_task_page().filter(|_| !page && !held) {
            log!("browser: focus key leaves task page {tab}");
            self.task_page_back(cx);
        }
    }

    pub fn run_ilo_page_key(
        &mut self,
        keystroke: &str,
        repeat: bool,
        cx: &mut Context<Self>,
    ) -> bool {
        use super::super::{commands::Command, keys::user_keys};
        if !self.talk_drawn()
            || user_keys(cx).command_for(keystroke, false) != Some(Command::FocusAgentQuestion)
        {
            return false;
        }
        if !repeat {
            self.run(Command::FocusAgentQuestion, "page", cx);
        }
        true
    }

    pub(in crate::shell) fn step_ilo_keys_drawn(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(talk) = (self.talk.as_ref()).filter(|_| !self.talk_drawn()) else {
            return;
        };
        let view = talk.view.read(cx);
        let stray = view.ilo_stop_focused(window);
        if view.ilo_keys.is_none() && view.ilo_left.is_none() && !stray {
            return;
        }
        let why = match self.task_open() == Some(talk.space) {
            true => "watch",
            false => "area",
        };
        (talk.view.clone()).update(cx, |view, _| view.ilo_keys_undrawn(why));
        if stray {
            window.focus(&self.focus_handle, cx);
        }
    }

    pub fn leave_ilo_keys(&mut self, cx: &mut Context<Self>) {
        self.leave_ilo_keys_by("page", cx);
    }

    pub(in crate::shell) fn ilo_keys_window_inactive(&mut self, cx: &mut Context<Self>) {
        match self.browser.app_active() {
            true => self.leave_ilo_keys_by("window", cx),
            false => self.ilo_keys_window_left("window", cx),
        }
    }

    fn leave_ilo_keys_by(&mut self, why: &'static str, cx: &mut Context<Self>) {
        if let Some(talk) = &self.talk {
            talk.view.update(cx, |view, cx| view.ilo_keys_left(why, cx));
        }
    }

    pub(in crate::shell) fn ilo_keys_window_left(
        &mut self,
        why: &'static str,
        cx: &mut Context<Self>,
    ) {
        if let Some(talk) = &self.talk {
            talk.view
                .update(cx, |view, cx| view.ilo_keys_leave(why, cx));
        }
    }
}
