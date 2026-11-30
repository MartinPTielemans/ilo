use gpui::{
    App, Context, KeyBinding, SharedString, Window, accesskit::Role, actions, div, prelude::*, px,
};

use crate::agents::task::ArchivedTask;
use crate::tokens::command_bar::{DIM, LINE_COLOR, TITLE};
use crate::tokens::shell::composer::*;
use crate::tokens::shell::{FAVICON_DRAWN, HAIRLINE};
use crate::tokens::text;

use super::super::noted::noted;
use super::super::{Shell, favicon, knot, library::Archived, library::history_when};

const CONTEXT: &str = "Recents";

actions!(recents, [RecentUp, RecentDown, RecentOpen, RecentLeave]);

pub(in crate::shell) fn bind(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("up", RecentUp, Some(CONTEXT)),
        KeyBinding::new("down", RecentDown, Some(CONTEXT)),
        KeyBinding::new("enter", RecentOpen, Some(CONTEXT)),
        KeyBinding::new("escape", RecentLeave, Some(CONTEXT)),
    ]);
}

#[derive(Clone, Debug, PartialEq)]
pub(in crate::shell) enum Recent {
    Tab {
        id: u64,
        url: SharedString,
        title: SharedString,
        at: f64,
    },
    Thread {
        agent: SharedString,
        title: SharedString,
        at: f64,
    },
}

impl Recent {
    fn at(&self) -> f64 {
        match self {
            Recent::Tab { at, .. } | Recent::Thread { at, .. } => *at,
        }
    }
}

pub(in crate::shell) fn recents(
    archive: &[Archived],
    tasks: &[ArchivedTask],
    profile_of: impl Fn(u64) -> Option<u64>,
    profile: u64,
    threads: bool,
) -> Vec<Recent> {
    let ours = |space: u64| space != 0 && profile_of(space) == Some(profile);
    let tabs = (archive.iter())
        .filter(|tab| !tab.little && ours(tab.space))
        .map(|tab| Recent::Tab {
            id: tab.id,
            url: tab.url.clone(),
            title: match tab.title.is_empty() {
                true => tab.url.clone(),
                false => tab.title.clone(),
            },
            at: tab.archived,
        });
    let tasks = (tasks.iter())
        .filter(|task| threads && ours(task.home))
        .map(|task| Recent::Thread {
            agent: task.agent.clone(),
            title: match task.title.is_empty() {
                true => task.asked.clone(),
                false => task.title.clone(),
            },
            at: task.ended,
        });
    let mut recents: Vec<Recent> = tabs.chain(tasks).collect();
    recents.sort_by(|a, b| b.at().total_cmp(&a.at()));
    recents.truncate(RECENTS as usize);
    recents
}

impl Shell {
    pub(in crate::shell) fn recents(&self, cx: &App) -> Vec<Recent> {
        let Some(profile) = self.learning_profile() else {
            return Vec::new();
        };
        let profile_of = |space: u64| {
            (self.spaces.iter())
                .find(|each| each.id == space)
                .map(|each| each.profile)
        };
        let threads = self.browser.threads(cx) == Some(true);
        recents(
            &self.archive,
            &self.archived_tasks,
            profile_of,
            profile,
            threads,
        )
    }

    pub(in crate::shell) fn into_recents(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.recents(cx).is_empty() {
            return;
        }
        let Some(resting) = &mut self.resting else {
            return;
        };
        resting.recent = 0;
        window.focus(&resting.recents, cx);
        log!("browser: recents have the keyboard");
        cx.notify();
    }

    fn step_recents(&mut self, down: bool, window: &mut Window, cx: &mut Context<Self>) {
        let count = self.recents(cx).len();
        let Some(resting) = &mut self.resting else {
            return;
        };
        match (down, resting.recent) {
            (false, 0) => return self.focus_resting(window, cx),
            (false, at) => resting.recent = at - 1,
            (true, at) => resting.recent = (at + 1).min(count.saturating_sub(1)),
        }
        cx.notify();
    }

    fn open_recent_row(&mut self, index: usize, cx: &mut Context<Self>) {
        match self.recents(cx).into_iter().nth(index) {
            Some(Recent::Tab { id, .. }) => {
                self.reopen_archived(id, cx);
            }
            Some(Recent::Thread { agent, .. }) => self.restore_archived_task(agent, cx),
            None => {}
        }
    }

    pub(in crate::shell) fn recents_plate(
        &mut self,
        width: f32,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Stateful<gpui::Div>> {
        let recents = self.recents(cx);
        if recents.is_empty() {
            return None;
        }
        let resting = self.resting.as_ref()?;
        let focus = resting.recents.clone();
        let keyed = focus.is_focused(window).then_some(resting.recent);
        let palette = self.palette;
        let starts = self.browser.day_starts();
        let twelve = crate::clock::twelve_hour();
        let mut rows = Vec::new();
        for (index, recent) in recents.into_iter().enumerate() {
            if index > 0 {
                rows.push((div().h(px(HAIRLINE)).bg(palette.faint(LINE_COLOR))).into_any_element());
            }
            let (icon, title, site) = match &recent {
                Recent::Tab { url, title, .. } => {
                    if !self.page_favicons.contains_key(url) {
                        self.page_favicons.insert(url.clone(), None);
                        self.browser.page_favicon(url, cx);
                    }
                    let icon = favicon(&palette, self.page_favicons.get(url).cloned().flatten());
                    (icon, title.clone(), crate::agents::site(url))
                }
                Recent::Thread { title, .. } => (
                    div()
                        .child(knot::listed(&palette, palette.text(TITLE), None))
                        .children(noted(move || format!("knot recent-{index}")))
                        .into_any_element(),
                    title.clone(),
                    String::new(),
                ),
            };
            let when = match recent.at() {
                at if at > 0. => history_when(at, starts, twelve),
                _ => String::new(),
            };
            let row = div()
                .id(("recent", index))
                .debug_selector(move || format!("recent-{index}"))
                .when(self.a11y, |row| {
                    row.role(Role::Button).aria_label(title.clone())
                })
                .h(px(RECENT_HEIGHT))
                .px(px(RECENT_INSET))
                .flex()
                .items_center()
                .gap(px(RECENT_GAP))
                .text_size(px(text::BODY))
                .map(|row| match keyed == Some(index) {
                    true => row.bg(palette.flat_plate()),
                    false => row.hover(|style| style.bg(palette.plate(RECENT_HOVERED))),
                })
                .on_click(cx.listener(move |shell, _, _, cx| shell.open_recent_row(index, cx)))
                .child(
                    div()
                        .children(noted(move || format!("recent-icon {index}")))
                        .flex_none()
                        .size(px(FAVICON_DRAWN))
                        .child(icon),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_baseline()
                        .gap(px(RECENT_SITE_GAP))
                        .child(
                            div()
                                .min_w_0()
                                .whitespace_nowrap()
                                .truncate()
                                .text_color(palette.text(TITLE))
                                .children(noted(move || format!("recent-title {index}")))
                                .child(title),
                        )
                        .when(!site.is_empty(), |line| {
                            line.child(
                                div()
                                    .flex_none()
                                    .text_size(px(text::SMALL))
                                    .text_color(palette.gray(DIM))
                                    .child(site),
                            )
                        }),
                )
                .child(
                    div()
                        .flex_none()
                        .text_size(px(text::SMALL))
                        .text_color(palette.gray(DIM))
                        .child(when),
                );
            rows.push(row.into_any_element());
        }
        Some(
            div()
                .id("recents")
                .debug_selector(|| "resting-recents".into())
                .track_focus(&focus)
                .key_context(CONTEXT)
                .when(self.a11y, |plate| plate.role(Role::List))
                .on_action(cx.listener(|shell, _: &RecentDown, window, cx| {
                    shell.step_recents(true, window, cx)
                }))
                .on_action(cx.listener(|shell, _: &RecentUp, window, cx| {
                    shell.step_recents(false, window, cx)
                }))
                .on_action(cx.listener(|shell, _: &RecentOpen, _, cx| {
                    let at = shell.resting.as_ref().map_or(0, |resting| resting.recent);
                    shell.open_recent_row(at, cx)
                }))
                .on_action(
                    cx.listener(|shell, _: &RecentLeave, window, cx| {
                        shell.focus_resting(window, cx)
                    }),
                )
                .w(px(width))
                .mt(px(RECENTS_GAP))
                .flex()
                .flex_col()
                .rounded(px(RECENTS_RADIUS))
                .bg(palette.plate(RECENTS_FILL))
                .border_1()
                .border_color(super::composer::rim(&palette, RECENTS_RIM))
                .overflow_hidden()
                .children(rows),
        )
    }
}
