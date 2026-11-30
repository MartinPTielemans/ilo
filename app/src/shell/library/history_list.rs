use std::{
    cell::Cell,
    collections::HashSet,
    rc::Rc,
    sync::atomic::{AtomicU64, Ordering},
};

use chrono::{Local, NaiveDate, TimeZone};
use gpui::{
    AnyElement, ClickEvent, Context, Modifiers, MouseButton, MouseDownEvent, Pixels, Point,
    SharedString, div, prelude::*, px, svg,
};
use std::time::Instant;

use super::{
    ARCHIVED_RADIUS, ARCHIVED_TEXT_END, ARCHIVED_TEXT_X, Item, MenuEntry, Only, POINTED_ROW,
    SECONDARY, STATE_PRESSED, Section, Shell, UNSELECTED_TITLE, favicon, text, text_line,
};
use crate::agent_history::{self, Past};
use crate::dialog::{Choice, Question, Return, Tone};
use crate::shell::access::Accessible;
use crate::shell::keystroke_label;
use crate::shell::noted::noted;
use crate::tokens::shell::library::{
    HISTORY_GAP, HISTORY_PAD, HISTORY_PITCH, HISTORY_POINTED_RIGHT, HISTORY_TIME_LINE,
    HISTORY_TIME_SIZE, HISTORY_TITLE_LINE, HISTORY_TITLE_SIZE, SEARCH_RIGHT, SEARCH_X,
};
use crate::tokens::shell::{CLOSE_GLYPH, CLOSE_HOVERED, CLOSE_SIZE, NAV_RADIUS};

fn selector(row: Item) -> Option<String> {
    match row {
        Item::Tab(index) => Some(format!("title archived-tab {index}")),
        _ => None,
    }
}

const PAGE: usize = 60;
const NEAR_END: usize = 10;

static REQUESTS: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Debug, PartialEq)]
pub struct Visited {
    pub url: SharedString,
    pub title: SharedString,
    pub visited: f64,
}

pub(super) struct Visit {
    pub(super) page: Visited,
    pub(super) day: Option<NaiveDate>,
    pub(super) by: Option<SharedString>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Pointed {
    Closed(u64),
    Visited(usize),
}

struct Asked {
    request: u64,
    older: bool,
    text: String,
}

#[derive(Default)]
pub(super) struct History {
    profile: Option<u64>,
    pub(super) pages: Vec<Visit>,
    listed: HashSet<(SharedString, Option<NaiveDate>)>,
    pub(super) opening: Option<Instant>,
    drawn: bool,
    asked: Option<Asked>,
    text: Option<String>,
    more: bool,
    stale: bool,
    pub(super) any: bool,
    pasts: Option<Vec<Past>>,
    pub(super) pointed: Option<Pointed>,
}

impl History {
    pub(super) fn new(profile: Option<u64>) -> Self {
        Self {
            profile,
            opening: Some(Instant::now()),
            ..Self::default()
        }
    }

    pub(super) fn found(&self, query: &str) -> bool {
        self.text.as_deref() == Some(query)
    }

    pub(super) fn horizon(&self) -> Option<f64> {
        match self.more && self.text.is_some() {
            true => self.pages.last().map(|visit| visit.page.visited),
            false => None,
        }
    }
}

pub(super) const CLEAR_SPANS: [&str; 4] =
    ["Last hour", "Today", "Today and yesterday", "All history"];

pub(super) fn clear_since(chosen: usize, now: chrono::DateTime<Local>) -> Option<i64> {
    let midnight = |days| {
        let day = now.date_naive().checked_sub_days(chrono::Days::new(days))?;
        day_span(day).map(|(begin, _)| begin)
    };
    match chosen {
        0 => Some((now - chrono::TimeDelta::hours(1)).timestamp_micros()),
        1 => midnight(0),
        2 => midnight(1),
        _ => Some(0),
    }
}

pub(super) fn day(at: f64) -> Option<NaiveDate> {
    Local
        .timestamp_millis_opt(at as i64)
        .single()
        .map(|time| time.date_naive())
}

pub(super) fn day_span(day: NaiveDate) -> Option<(i64, i64)> {
    let start = |day: NaiveDate| {
        (0..3)
            .find_map(|hour| {
                Local
                    .from_local_datetime(&day.and_hms_opt(hour, 0, 0)?)
                    .earliest()
            })
            .map(|time| time.timestamp_micros())
    };
    Some((start(day)?, start(day.succ_opt()?)?))
}

pub(in crate::shell) fn history_when(at: f64, starts: [f64; 4], twelve: bool) -> String {
    let Some(time) = Local.timestamp_millis_opt(at as i64).single() else {
        return String::new();
    };
    let hour = crate::clock::hour_minute(twelve);
    let format = match starts.iter().position(|&start| at >= start) {
        Some(0 | 1) => hour.to_string(),
        Some(_) => format!("%a {hour}"),
        None => "%-d %b".to_string(),
    };
    time.format(&format).to_string()
}

pub(super) fn history_time(at: f64, twelve: bool) -> String {
    match Local.timestamp_millis_opt(at as i64).single() {
        Some(time) => time.format(crate::clock::hour_minute(twelve)).to_string(),
        None => String::new(),
    }
}

pub(super) fn history_text(
    title: SharedString,
    about: SharedString,
    palette: &crate::palette::Palette,
) -> gpui::Div {
    let on_plate = palette.gray_on_plate(SECONDARY);
    div()
        .flex_1()
        .min_w_0()
        .h_full()
        .flex()
        .flex_col()
        .justify_center()
        .pl(px(ARCHIVED_TEXT_X))
        .pr(px(ARCHIVED_TEXT_END))
        .child(text_line(
            title,
            text::BODY,
            17.,
            palette.text(UNSELECTED_TITLE),
        ))
        .child(
            text_line(about, text::SMALL, 15., palette.gray(SECONDARY))
                .group_hover(POINTED_ROW, move |style| style.text_color(on_plate)),
        )
}

fn visited_by(pasts: &[Past], page: &Visited) -> Option<SharedString> {
    let at = page.visited;
    (pasts.iter())
        .find(|past| {
            let (started, ended) = (past.started as f64 * 1000., (past.ended + 1) as f64 * 1000.);
            started <= at && at < ended && past.pages.iter().any(|(_, url)| *url == *page.url)
        })
        .map(|past| past.agent.clone().into())
}

impl Shell {
    pub(super) fn point_history(&mut self, row: Pointed, hovered: bool, cx: &mut Context<Self>) {
        let Some(library) = &mut self.library else {
            return;
        };
        let pointed = &mut library.history.pointed;
        let now = match hovered {
            true => Some(row),
            false => pointed.filter(|on| *on != row),
        };
        if *pointed != now {
            *pointed = now;
            match now {
                Some(Pointed::Closed(id)) => log!("browser: history pointed closed {id}"),
                Some(Pointed::Visited(line)) => log!("browser: history pointed visited {line}"),
                None => log!("browser: history pointed none"),
            }
            cx.notify();
        }
    }

    pub(super) fn history_row(
        &self,
        plate: gpui::Stateful<gpui::Div>,
        row: Item,
        icon: impl IntoElement,
        title: SharedString,
        end: Vec<AnyElement>,
        pointed: bool,
    ) -> gpui::Div {
        let right = match pointed {
            true => HISTORY_POINTED_RIGHT,
            false => HISTORY_PAD,
        };
        div()
            .h(px(HISTORY_PITCH))
            .pl(px(SEARCH_X))
            .pr(px(SEARCH_RIGHT))
            .child(
                plate
                    .map(|plate| self.library_row(plate, row, 0, ARCHIVED_RADIUS))
                    .size_full()
                    .relative()
                    .flex()
                    .items_center()
                    .gap(px(HISTORY_GAP))
                    .pl(px(HISTORY_PAD))
                    .pr(px(right))
                    .rounded(px(ARCHIVED_RADIUS))
                    .block_mouse_except_scroll()
                    .group(POINTED_ROW)
                    .child(div().flex_none().flex().items_center().child(icon))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(HISTORY_TITLE_SIZE))
                            .line_height(px(HISTORY_TITLE_LINE))
                            .text_color(self.palette.text(UNSELECTED_TITLE))
                            .children(selector(row).and_then(|name| noted(|| name)))
                            .child(title),
                    )
                    .children(end),
            )
    }

    pub(super) fn history_end_words(&self, words: SharedString) -> AnyElement {
        let on_plate = self.palette.gray_on_plate(SECONDARY);
        div()
            .flex_none()
            .text_size(px(HISTORY_TIME_SIZE))
            .line_height(px(HISTORY_TIME_LINE))
            .text_color(self.palette.gray(SECONDARY))
            .group_hover(POINTED_ROW, move |style| style.text_color(on_plate))
            .child(words)
            .into_any_element()
    }

    pub(super) fn history_trash(
        &self,
        id: impl Into<gpui::ElementId>,
        name: &'static str,
        remove: impl Fn(&mut Shell, &mut Context<Shell>) + 'static,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        div()
            .id(id)
            .when(self.a11y, |button| button.button_named(name))
            .flex_none()
            .size(px(CLOSE_SIZE))
            .rounded(px(NAV_RADIUS))
            .hover(|style| style.bg(self.palette.plate(CLOSE_HOVERED)))
            .flex()
            .items_center()
            .justify_center()
            .child(
                svg()
                    .path("icons/trash.svg")
                    .size(px(CLOSE_GLYPH))
                    .text_color(self.palette.text(SECONDARY)),
            )
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |shell, _, _, cx| {
                cx.stop_propagation();
                remove(shell, cx)
            }))
    }

    pub(super) fn library_drawn(&mut self, cx: &mut Context<Self>) {
        let Some(library) = &mut self.library else {
            return;
        };
        library.history.drawn = true;
        if self.section == Section::Archive {
            self.filter(true, cx);
        }
    }

    pub(super) fn ask_visited(&mut self, cx: &mut Context<Self>) {
        let profile = self.learning_profile();
        let Some(library) = &mut self.library else {
            return;
        };
        let query = library.search.read(cx).text().trim().to_lowercase();
        let history = &mut library.history;
        if history.profile != profile {
            let drawn = history.drawn;
            *history = History {
                drawn,
                ..History::new(profile)
            };
            history.opening = None;
        }
        let Some(profile) = profile.filter(|_| history.drawn) else {
            return;
        };
        let asking = history.asked.as_ref().filter(|asked| !asked.older);
        let current = match asking {
            Some(asked) => asked.text == query,
            None => history.found(&query) && !history.stale,
        };
        if current {
            return;
        }
        let max = match history.stale {
            true => PAGE.max(history.pages.len()),
            false => PAGE,
        };
        let request = REQUESTS.fetch_add(1, Ordering::Relaxed);
        if self
            .browser
            .list_history(profile, request, 0, &query, max, cx)
        {
            history.stale = false;
            history.asked = Some(Asked {
                request,
                older: false,
                text: query,
            });
        }
    }

    fn ask_older_visited(&mut self, cx: &mut Context<Self>) {
        let Some(library) = &mut self.library else {
            return;
        };
        let history = &mut library.history;
        let (Some(profile), Some(text)) = (history.profile, history.text.clone()) else {
            return;
        };
        if !history.more || history.asked.is_some() || history.stale || text != library.query {
            return;
        }
        let Some(oldest) = history.pages.last() else {
            return;
        };
        let before = (oldest.page.visited * 1000.).round() as i64;
        let request = REQUESTS.fetch_add(1, Ordering::Relaxed);
        if self
            .browser
            .list_history(profile, request, before, &text, PAGE, cx)
        {
            history.asked = Some(Asked {
                request,
                older: true,
                text,
            });
        }
    }

    pub fn history_listed(
        &mut self,
        profile: u64,
        request: u64,
        pages: Vec<Visited>,
        more: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(library) = &mut self.library else {
            return;
        };
        let history = &mut library.history;
        if history.profile != Some(profile)
            || history
                .asked
                .as_ref()
                .is_none_or(|asked| asked.request != request)
        {
            return;
        }
        let Some(asked) = history.asked.take() else {
            return;
        };
        let browser = self.browser.clone();
        let pasts = history.pasts.get_or_insert_with(|| {
            let pasts = agent_history::read(&browser.agent_history(profile));
            agent_history::living(pasts, crate::usage::now())
        });
        if !asked.older {
            history.pages.clear();
            history.listed.clear();
        }
        for page in pages {
            let day = day(page.visited);
            if !history.listed.insert((page.url.clone(), day)) {
                continue;
            }
            let by = visited_by(pasts, &page);
            history.pages.push(Visit { page, day, by });
        }
        history.any |= !history.pages.is_empty();
        history.more = more;
        history.text = Some(asked.text);
        log!("browser: history listed {}", history.pages.len());
        library.drawn.borrow_mut().clear();
        self.filter(true, cx);
    }

    pub fn history_forgotten(&mut self, profile: u64, cx: &mut Context<Self>) {
        let Some(library) = &mut self.library else {
            return;
        };
        if library.history.profile != Some(profile) {
            return;
        }
        library.history.stale = true;
        if self.section == Section::Archive {
            self.filter(true, cx);
        }
    }

    pub(in crate::shell) fn history_space_shown(&mut self, cx: &mut Context<Self>) {
        let profile = self.learning_profile();
        if self.section == Section::Archive
            && (self.library.as_ref()).is_some_and(|library| library.history.profile != profile)
        {
            self.filter(true, cx);
        }
    }

    pub(super) fn history_row_drawn(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(library) = &self.library else {
            return;
        };
        if self.section == Section::Archive
            && index + NEAR_END >= library.items.len()
            && matches!(self.archive_only(), Only::All | Only::Visited)
        {
            self.ask_older_visited(cx);
        }
    }

    pub(super) fn visited_item(&mut self, index: usize, cx: &mut Context<Self>) -> AnyElement {
        let Some(library) = &self.library else {
            return div().into_any_element();
        };
        let Some(visit) = library.history.pages.get(index) else {
            return div().into_any_element();
        };
        let url = visit.page.url.clone();
        let title = match visit.page.title.is_empty() {
            true => url.clone(),
            false => visit.page.title.clone(),
        };
        let when = history_time(visit.page.visited, crate::clock::twelve_hour());
        let when = match &visit.by {
            Some(agent) => format!("{agent} · {when}"),
            None => when,
        };
        let day = visit.day;
        let pointed = library.history.pointed == Some(Pointed::Visited(index));
        let drawn =
            crate::settings_rows::drawn(format!("library visited {index}"), library.drawn.clone());
        if !self.page_favicons.contains_key(&url) {
            self.page_favicons.insert(url.clone(), None);
            self.browser.page_favicon(&url, cx);
        }
        let icon = favicon(
            &self.palette,
            self.page_favicons.get(&url).cloned().flatten(),
        );
        let (open, menu, removed) = (url.clone(), url.clone(), url);
        let trash = pointed.then(|| {
            let remove = move |shell: &mut Shell, cx: &mut Context<Shell>| {
                shell.remove_visited(&removed, day, cx)
            };
            self.history_trash(("visited-trash", index), "Remove from History", remove, cx)
        });
        let plate = div()
            .id(("visited", index))
            .on_hover(cx.listener(move |shell, hovered: &bool, _, cx| {
                shell.point_history(Pointed::Visited(index), *hovered, cx)
            }))
            .hover(|style| style.bg(self.palette.hovered_plate()))
            .active(|style| style.bg(self.palette.plate(STATE_PRESSED)))
            .on_click(cx.listener(move |shell, event: &ClickEvent, _, cx| {
                shell.open_visited(open.clone(), event.position(), event.modifiers(), cx)
            }))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |shell, event: &MouseDownEvent, _, cx| {
                    shell.visited_menu(menu.clone(), day, event.position, cx)
                }),
            )
            .child(drawn);
        let mut end = vec![self.history_end_words(when.into())];
        end.extend(trash.map(IntoElement::into_any_element));
        self.history_row(plate, Item::Visit(index), icon, title, end, pointed)
            .into_any_element()
    }

    pub(super) fn open_visited(
        &mut self,
        url: SharedString,
        at: Point<Pixels>,
        modifiers: Modifiers,
        cx: &mut Context<Self>,
    ) {
        let web = url.starts_with("https://") || url.starts_with("http://");
        let page = self.preview_page().filter(|_| {
            web && self.selected != 0 && !modifiers.secondary(cx) && self.browser.link_previews()
        });
        let Some(page) = page else {
            return self.open_visited_tab(&url, cx);
        };
        log!("browser: history page in preview");
        self.browser.open_preview(self.selected, url, at, page, cx);
    }

    fn open_visited_tab(&mut self, url: &str, cx: &mut Context<Self>) {
        log!("browser: history open");
        self.browser.open_at(&[url.to_string()], false, 0, 0, cx);
        self.set_library(false, cx);
    }

    pub(super) fn visited_menu(
        &mut self,
        url: SharedString,
        day: Option<NaiveDate>,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let entries = vec![
            MenuEntry::new("Open in New Tab", true),
            MenuEntry::new("Copy URL", true),
            MenuEntry::line(),
            MenuEntry::new("Remove from History", true).destructive(),
        ];
        let shell = cx.weak_entity();
        self.browser.context_menu(
            entries,
            position,
            false,
            self.menu_look(),
            Box::new(move |chosen, cx| {
                shell
                    .update(cx, |shell, cx| match chosen {
                        Some(0) => shell.open_visited_tab(&url, cx),
                        Some(1) => {
                            let link = shell.copied_link(&url);
                            shell.copy(&link, "Copied URL", cx)
                        }
                        Some(3) => shell.remove_visited(&url, day, cx),
                        _ => {}
                    })
                    .ok();
            }),
            cx,
        );
    }

    pub(super) fn history_to_clear(&self) -> bool {
        let none = (self.library.as_ref())
            .is_some_and(|library| library.history.found("") && library.history.pages.is_empty());
        self.learning_profile().is_some() && !none
    }

    pub(in crate::shell) fn ask_clear_history(&mut self, cx: &mut Context<Self>) {
        let Some(profile) = self.learning_profile() else {
            return;
        };
        let chosen = Rc::new(Cell::new(0));
        let undo = keystroke_label("cmd-z");
        let question = Question {
            icon: None,
            message: "Clear history?".into(),
            detail: format!(
                "Pages you visited in this profile are removed from History and address bar \
                 suggestions. Cookies, passwords, open tabs and the Archive stay. You can undo with \
                 {undo} until this window closes."
            )
            .into(),
            list: Vec::new(),
            action: "Clear History".into(),
            cancel: "Cancel".into(),
            tone: Tone::Destructive,
            also: None,
            fields: Vec::new(),
            check: None,
            choice: Some(Choice {
                label: "Clear:".into(),
                options: CLEAR_SPANS.map(Into::into).to_vec(),
                chosen: chosen.clone(),
            }),
            on_return: Return::Action,
        };
        let shell = cx.weak_entity();
        let cleared = Box::new(move |_: Vec<String>, cx: &mut gpui::App| {
            if let Some(begin) = clear_since(chosen.get(), Local::now()) {
                (shell.update(cx, |shell, cx| shell.clear_history(profile, begin, cx))).ok();
            }
        });
        self.browser.tell(question, cleared, cx);
    }

    fn remove_visited(&mut self, url: &str, day: Option<NaiveDate>, cx: &mut Context<Self>) {
        let Some(library) = &mut self.library else {
            return;
        };
        let history = &mut library.history;
        let (Some(profile), Some((begin, end))) = (history.profile, day.and_then(day_span)) else {
            return;
        };
        if !(self.browser).remove_history(profile, url, begin, end, cx) {
            return;
        }
        history
            .pages
            .retain(|visit| !(visit.page.url == url && visit.day == day));
        log!("browser: history removed a page");
        self.filter(true, cx);
    }
}
