use std::rc::Rc;

use gpui::{
    App, Entity, Focusable, FontWeight, MouseButton, Rgba, SharedString, Window, actions, div,
    prelude::*, px, svg,
};

use crate::settings_column::Section;
use crate::settings_rows::{Look, group};
use crate::shell;
use crate::text_input::TextInput;
use crate::tokens::settings::{
    BUTTONS_TOP, HEADING_BOTTOM, HEADING_TOP, PAGE_WIDTH, SEARCH_CLEAR, SEARCH_CLEAR_FILL,
    SEARCH_CLEAR_GLYPH, SEARCH_CLEAR_INK, SEARCH_HINT, TEXT_X,
};
use crate::tokens::shell::PLATE_INSET;
use crate::tokens::shell::library::{
    LIBRARY_PLATE, SEARCH_GLYPH, SEARCH_GLYPH_X, SEARCH_HEIGHT, SEARCH_PLACEHOLDER, SEARCH_RADIUS,
    SEARCH_TEXT_X,
};
use crate::tokens::text;

#[cfg(test)]
mod tests;

actions!(
    settings_search,
    [
        Search,
        EndSearch,
        NextControl,
        PreviousControl,
        PageDown,
        PageUp,
        PageTop,
        PageBottom
    ]
);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        shell::view_binding("cmd-f", Box::new(Search), "Settings", cx),
        gpui::KeyBinding::new("escape", EndSearch, Some("Settings")),
        gpui::KeyBinding::new("tab", NextControl, Some("Settings")),
        gpui::KeyBinding::new("shift-tab", PreviousControl, Some("Settings")),
        gpui::KeyBinding::new("pagedown", PageDown, Some("Settings")),
        gpui::KeyBinding::new("pageup", PageUp, Some("Settings")),
        gpui::KeyBinding::new("home", PageTop, Some("Settings")),
        gpui::KeyBinding::new("end", PageBottom, Some("Settings")),
    ]);
}

#[derive(Clone, Debug)]
pub struct Entry {
    pub section: Section,
    pub group: Option<SharedString>,
    pub under: Option<SharedString>,
    pub name: SharedString,
    pub line: Option<SharedString>,
    pub keys: Option<String>,
}

pub fn also(name: &str) -> &'static [&'static str] {
    match name {
        "Peek" => &["link preview"],
        "Mini Player" => &["picture in picture", "pip"],
        concat!("Little ", env!("APP_NAME")) => &["little arc", "small window"],
        "Block ads and trackers" => &["ad blocker", "content blocker"],
        "Relay calls" => &["webrtc", "ip leak"],
        "Reopen your windows and tabs" => &["restore session"],
        "Page zoom" => &["text size", "font size"],
        "Let sites ask to send notifications" => &["notifications"],
        "Show unseen notifications on favorites" => &["badges", "notification count"],
        "Ask where to save each file" => &["downloads"],
        "Appearance" => &["dark mode", "light mode"],
        "Show the hidden sidebar at the window's edge" => &["edge reveal", "auto hide"],
        "Sidebar position" => &[
            "sidebar on the left",
            "left sidebar",
            "sidebar on the right",
            "right sidebar",
        ],
        "Show what's new after an update" => &["release notes", "changelog"],
        "Check for updates automatically" => &["auto update", "software update"],
        "Battery Saver" => &["energy saver", "low power"],
        _ => &[],
    }
}

pub fn find(typed: &str, entries: &[Entry]) -> Vec<usize> {
    let found = named(typed, entries);
    if !found.is_empty() || typed.trim().is_empty() {
        return found;
    }
    let read =
        |text: Option<&str>| text.is_some_and(|text| shell::shortcut_found(typed, text, None));
    let lined = |entry: &Entry| read(entry.line.as_deref()) || read(entry.group.as_deref());
    (0..entries.len())
        .filter(|&index| lined(&entries[index]))
        .collect()
}

pub fn named(typed: &str, entries: &[Entry]) -> Vec<usize> {
    if typed.trim().is_empty() {
        return Vec::new();
    }
    let named = |entry: &Entry| {
        shell::shortcut_found(typed, &entry.name, entry.keys.as_deref())
            || also(&entry.name)
                .iter()
                .any(|other| shell::shortcut_found(typed, other, None))
    };
    (0..entries.len())
        .filter(|&index| named(&entries[index]))
        .collect()
}

pub fn sections(found: &[&Entry]) -> Vec<Section> {
    let mut sections: Vec<Section> = found.iter().map(|entry| entry.section).collect();
    sections.dedup();
    sections
}

pub type Show = Rc<dyn Fn(Section, SharedString, &mut Window, &mut App)>;

pub fn results(
    look: &Look,
    found: Vec<(Entry, gpui::Div)>,
    mut under: Vec<(Section, gpui::Div)>,
    show: Show,
    drawn: impl Fn(String) -> gpui::Canvas<()>,
) -> gpui::Div {
    let page = div().w_full().max_w(px(PAGE_WIDTH)).flex().flex_col();
    if found.is_empty() {
        let none = div()
            .relative()
            .px(px(TEXT_X))
            .text_color(look.detail)
            .child("Nothing found")
            .child(drawn("nothing found".into()));
        return page.child(none);
    }
    let mut runs: Vec<(Entry, Vec<gpui::Div>)> = Vec::new();
    for (entry, row) in found {
        match runs.last_mut() {
            Some((first, rows)) if first.section == entry.section && first.under == entry.under => {
                rows.push(row)
            }
            _ => runs.push((entry, vec![row])),
        }
    }
    let (heading, detail, ink) = (look.heading, look.detail, look.ink);
    let last: Vec<bool> = (0..runs.len())
        .map(|index| {
            runs.get(index + 1)
                .is_none_or(|(next, _)| next.section != runs[index].0.section)
        })
        .collect();
    let runs = runs.into_iter().enumerate().map(|(index, (first, rows))| {
        let buttons = match last[index] {
            true => under
                .iter()
                .position(|(section, _)| *section == first.section)
                .map(|at| under.remove(at).1),
            false => None,
        };
        let (section, row) = (first.section, first.name.clone());
        let show = show.clone();
        let under = first.under.clone().map(|under| {
            div()
                .text_color(detail)
                .font_weight(FontWeight::NORMAL)
                .child(format!(" › {under}"))
        });
        let name = div()
            .id(SharedString::from(format!("found-{index}")))
            .relative()
            .flex()
            .px(px(TEXT_X))
            .mb(px(HEADING_BOTTOM))
            .font_weight(FontWeight::MEDIUM)
            .text_color(heading)
            .cursor_pointer()
            .hover(move |name| name.text_color(ink))
            .child(div().relative().child(section.name()).child(drawn(format!(
                "found {} {}",
                section.name(),
                first.name
            ))))
            .children(under)
            .on_click(move |_, window, cx| show(section, row.clone(), window, cx));
        div()
            .when(index > 0, |run| run.mt(px(HEADING_TOP)))
            .child(name)
            .child(group(look, rows))
            .children(buttons.map(|buttons| div().mt(px(BUTTONS_TOP)).child(buttons)))
    });
    page.children(runs)
}

pub fn field(
    input: &Entity<TextInput>,
    base: Rgba,
    drawn: gpui::Canvas<()>,
    clear: impl Fn(&mut Window, &mut App) + 'static,
    cx: &App,
) -> gpui::Div {
    let typed = !input.read(cx).text().is_empty();
    let focus = input.read(cx).focus_handle(cx);
    let end = match typed {
        false => div()
            .flex_none()
            .ml(px(8.))
            .text_size(px(text::SMALL))
            .text_color(base.opacity(SEARCH_HINT))
            .child(shell::keystroke_label("cmd-f"))
            .into_any_element(),
        true => div()
            .id("clear-search")
            .flex_none()
            .ml(px(8.))
            .size(px(SEARCH_CLEAR))
            .flex()
            .items_center()
            .justify_center()
            .rounded_full()
            .bg(base.opacity(SEARCH_CLEAR_FILL))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(move |_, window, cx| clear(window, cx))
            .child(
                svg()
                    .path("icons/x.svg")
                    .size(px(SEARCH_CLEAR_GLYPH))
                    .text_color(base.opacity(SEARCH_CLEAR_INK)),
            )
            .into_any_element(),
    };
    div()
        .relative()
        .flex_none()
        .h(px(SEARCH_HEIGHT))
        .mx(px(PLATE_INSET))
        .pl(px(SEARCH_TEXT_X))
        .pr(px((SEARCH_HEIGHT - SEARCH_CLEAR) / 2.))
        .flex()
        .items_center()
        .rounded(px(SEARCH_RADIUS))
        .bg(base.opacity(LIBRARY_PLATE))
        .text_size(px(text::BODY))
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            cx.stop_propagation();
            window.focus(&focus, cx);
        })
        .child(
            svg()
                .path("icons/search.svg")
                .absolute()
                .left(px(SEARCH_GLYPH_X))
                .top(px((SEARCH_HEIGHT - SEARCH_GLYPH) / 2.))
                .size(px(SEARCH_GLYPH))
                .text_color(base.opacity(SEARCH_PLACEHOLDER)),
        )
        .child(div().flex_1().min_w_0().child(input.clone()))
        .child(end)
        .child(drawn)
}

pub fn typed(input: &Entity<TextInput>, cx: &App) -> String {
    input.read(cx).committed()
}

pub fn end(input: &Entity<TextInput>, window: &mut Window, cx: &mut App) -> bool {
    let input_read = input.read(cx);
    if input_read.text().is_empty() || input_read.composing() {
        return false;
    }
    input.update(cx, |input, cx| input.reset("".into(), window, cx));
    true
}
