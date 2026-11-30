use std::time::Duration;
use std::time::Instant;

use gpui::{Context, Role, SharedString, Stateful, div, prelude::*, px};

use super::{Shell, agent_bar::Bar, sidebar_keys::NEW_TAB};
use crate::tokens::shell::{KEYED, KEYED_RING};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum StripStop {
    Header(u64),
    Page,
    Return,
    Stop,
    Open,
}

const SAME_PRESS: Duration = Duration::from_millis(200);

#[cfg(test)]
thread_local! {
    pub(super) static STOPS_DRAWN: std::cell::RefCell<std::collections::HashMap<StripStop, gpui::Bounds<gpui::Pixels>>> =
        Default::default();
}

fn stop_drawn(stop: StripStop) -> Option<gpui::AnyElement> {
    #[cfg(test)]
    return Some(
        gpui::canvas(
            move |bounds, _, _| STOPS_DRAWN.with(|drawn| drawn.borrow_mut().insert(stop, bounds)),
            |_, _, _, _| {},
        )
        .absolute()
        .size_full()
        .into_any_element(),
    );
    #[cfg(not(test))]
    {
        let _ = stop;
        None
    }
}

#[derive(Default)]
pub(super) struct PageEnds {
    pub(super) entered: Option<(Instant, Option<StripStop>, u64)>,
}

impl StripStop {
    pub(super) fn at_foot(self) -> bool {
        matches!(self, StripStop::Header(_))
    }
}

impl Shell {
    pub fn tab_focus_leaving(&mut self, tab: u64, reverse: bool, cx: &mut Context<Self>) -> bool {
        if !self.ring_reaches(tab) {
            log!("browser: tab {tab} focus left its page with no row to ring");
            return false;
        }
        self.take_keyboard(cx);
        self.focus_keys = true;
        let entered = self.page_ends.entered.take();
        if let Some((_, strip, row)) = entered.filter(|(at, ..)| at.elapsed() < SAME_PRESS) {
            log!("browser: tab {tab} has nothing to focus");
            match strip {
                Some(stop) => self.key_strip(stop, cx),
                None => self.key_row_or_first(row, cx),
            }
            return true;
        }
        let stops = self.ring_stops(cx);
        let at = stops.iter().position(|&stop| stop == Some(StripStop::Page));
        let next = at.map(|at| match reverse {
            false => stops[(at + 1) % stops.len()],
            true => stops[(at + stops.len() - 1) % stops.len()],
        });
        match next.flatten() {
            Some(stop) => self.key_strip(stop, cx),
            None => self.key_row_or_first(self.row_of(tab), cx),
        }
        true
    }

    pub fn key_tab(&mut self, reverse: bool, cx: &mut Context<Self>) {
        let here = match (self.keyed, self.keyed_strip) {
            (Some(_), _) => None,
            (None, Some(stop)) => Some(stop),
            (None, None) => return cx.propagate(),
        };
        let stops = self.ring_stops(cx);
        let header = || {
            let at_foot = here.is_some_and(StripStop::at_foot);
            let header = |stop: &Option<StripStop>| matches!(stop, Some(StripStop::Header(_)));
            stops.iter().position(header).filter(|_| at_foot)
        };
        let Some(at) = (stops.iter().position(|&stop| stop == here)).or_else(header) else {
            return self.key_ring_start(cx);
        };
        let next = match reverse {
            false => stops[(at + 1) % stops.len()],
            true => stops[(at + stops.len() - 1) % stops.len()],
        };
        match next {
            Some(StripStop::Page) if !self.agents_page_watched() => {
                self.enter_page(reverse, here, cx)
            }
            Some(stop) => self.key_strip(stop, cx),
            None => self.key_ring_start(cx),
        }
    }

    pub fn tab_into_strip(&mut self, reverse: bool, cx: &mut Context<Self>) -> bool {
        let Some((_, tab)) = self.watched_task_page() else {
            return false;
        };
        if !self.ring_reaches(tab) {
            return false;
        }
        let stops = self.ring_stops(cx);
        let stop = match reverse {
            false => stops.first(),
            true => stops.last(),
        };
        let Some(&Some(stop)) = stop else {
            return false;
        };
        self.take_keyboard(cx);
        self.focus_keys = true;
        self.key_strip(stop, cx);
        true
    }

    pub(super) fn key_strip_show(&mut self, stop: StripStop, cx: &mut Context<Self>) {
        match stop {
            StripStop::Header(_) => self.key_card_show(stop, cx),
            StripStop::Page => {}
            StripStop::Return => {
                let (Some(agent), Some((_, tab))) =
                    (self.task_strip_agent(), self.watched_task_page())
                else {
                    return;
                };
                log!("browser: command return-tab via strip keys");
                self.leave_strip("return", cx);
                let action = crate::agents::task::TaskAction::ReturnTab(tab);
                self.browser.task(agent, action, cx);
            }
            StripStop::Stop => {
                if let Some(agent) = self.task_strip_agent() {
                    log!("browser: command stop-task via strip keys");
                    self.browser
                        .task(agent, crate::agents::task::TaskAction::Stop, cx);
                }
            }
            StripStop::Open => {
                if let (Some(agent), Some((_, tab))) =
                    (self.task_strip_agent(), self.watched_task_page())
                {
                    self.leave_strip("open", cx);
                    log!("browser: command open-task-pages via strip keys");
                    let from = self.task_list.strip_open.get();
                    self.open_task_pages(agent, Some(tab), from, cx);
                }
            }
        }
    }

    pub(super) fn ring_stops(&self, cx: &gpui::App) -> Vec<Option<StripStop>> {
        let Some((_, tab)) = self.watched_task_page() else {
            return vec![None, Some(StripStop::Page)];
        };
        let row = self.page_row_shown(tab, cx);
        let said = (row.case.as_ref()).and_then(|case| case.said()).is_some();
        let page = (said || self.strip_held()).then_some(StripStop::Page);
        let button = row.case.as_ref().and_then(|case| case.button());
        let back = row.back.then_some(StripStop::Return);
        let stop = row.stop.then_some(StripStop::Stop);
        let header = self
            .task_strip_agent()
            .filter(|agent| self.card_listed(agent))
            .map(|agent| StripStop::Header(super::task_cards::number(&agent)));
        header
            .into_iter()
            .chain(page)
            .chain(button)
            .chain(back)
            .chain(stop)
            .map(Some)
            .collect()
    }

    pub(super) fn agents_page_watched(&self) -> bool {
        self.watched_task_page().is_some() && !self.strip_held()
    }

    fn strip_held(&self) -> bool {
        matches!(self.agent_bar(), Some(Bar::Held { .. }))
    }

    pub(super) fn strip_stop(
        &self,
        element: Stateful<gpui::Div>,
        stop: StripStop,
        name: SharedString,
        radius: f32,
    ) -> Stateful<gpui::Div> {
        let keyed = self.keyed_strip == Some(stop);
        let ring = keyed.then(|| {
            div()
                .absolute()
                .inset_0()
                .rounded(px(radius))
                .border(px(KEYED_RING))
                .border_color(self.palette.plate(KEYED))
        });
        element
            .relative()
            .children(stop_drawn(stop))
            .children(ring)
            .when(self.a11y, |element| {
                let role = match stop {
                    StripStop::Page => Role::Group,
                    _ => Role::Button,
                };
                element
                    .role(role)
                    .aria_label(name)
                    .when(keyed, |element| element.aria_active_descendant())
            })
    }

    fn ring_reaches(&self, tab: u64) -> bool {
        let shown = match self.task_area.is_some() {
            true => self.agent_page_shows(tab),
            false => {
                let asked = self.tab_asked();
                tab == asked
                    || self
                        .split_of(asked)
                        .is_some_and(|(tabs, _)| tabs.contains(&tab))
            }
        };
        let room = !self.sidebar_hidden
            && !self.page_fullscreen
            && self.little().is_none()
            && self.library.is_none()
            && self.onboarding.is_none();
        shown && room
    }

    fn enter_page(&mut self, reverse: bool, from: Option<StripStop>, cx: &mut Context<Self>) {
        let row = self.keyed.unwrap_or_else(|| self.row_of(self.selected));
        self.page_ends.entered = Some((Instant::now(), from, row));
        self.keyed_strip = None;
        self.leave_keys("tab", cx);
        log!(
            "browser: ring gave the page its {} control",
            if reverse { "last" } else { "first" }
        );
        self.browser.focus_page_end(reverse, cx);
        cx.notify();
    }

    pub(super) fn key_strip(&mut self, stop: StripStop, cx: &mut Context<Self>) {
        self.keyed = None;
        self.leave_menu_keys("strip", cx);
        self.keyed_strip = Some(stop);
        log!("browser: strip keyed {}", strip_stop_name(stop));
        cx.notify();
    }

    pub(super) fn leave_strip(&mut self, why: &str, cx: &mut Context<Self>) {
        if self.keyed_strip.take().is_some() {
            log!("browser: strip keys left by {why}");
            cx.notify();
        }
    }

    fn key_row_or_first(&mut self, row: u64, cx: &mut Context<Self>) {
        self.keyed_strip = None;
        let rows = self.key_rows();
        let row = Some(row).filter(|row| rows.contains(row));
        if let Some(row) = row.or_else(|| rows.first().copied()) {
            self.key_row(row, cx);
        }
    }

    fn key_ring_start(&mut self, cx: &mut Context<Self>) {
        let shown = Some(self.row_of(self.selected)).filter(|row| *row != NEW_TAB);
        self.key_row_or_first(shown.unwrap_or(NEW_TAB), cx);
    }
}

fn strip_stop_name(stop: StripStop) -> &'static str {
    match stop {
        StripStop::Header(_) => "header",
        StripStop::Page => "page",
        StripStop::Return => "return",
        StripStop::Stop => "stop",
        StripStop::Open => "open",
    }
}
