use std::collections::BTreeSet;
use std::path::PathBuf;
use std::rc::Rc;

use gpui::{App, FontWeight, SharedString, Window, div, prelude::*, px, svg};

use crate::agents::Agents;
use crate::agents::ready::Ready;
use crate::agents::runner::Cli;
use crate::product::PRODUCT;
use crate::settings_column::Section;
use crate::settings_rows::{Look, SIGN_IN, assistant_name, button, frame, icon_button, text};
use crate::tokens::settings::overview as form;

pub const LOOSE_ENDS: &str = "Loose ends";
pub const LEFT_FROM_SETUP: &str = "Left from setup. Skip what you don't use.";
pub const ELSEWHERE: &str = "Links from other apps open somewhere else.";
pub const MAKE_DEFAULT: &str = "Make Default";
pub const PUT_AWAY_FILE: &str = "Loose ends put away";

pub const NOT_SIGNED_IN: &str = "Not signed in";

pub fn not_default() -> String {
    format!("{PRODUCT} isn't your default browser")
}

pub fn set_up() -> String {
    format!("How {PRODUCT} is set up")
}

pub fn search_note(find: &str) -> String {
    format!("Looking for one setting? Type its name in Search, or press {find}.")
}

pub fn notice_shows(default: &crate::default_browser::DefaultBrowser) -> bool {
    !default.is_default()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LooseEnd {
    SignIn(Cli),
}

impl LooseEnd {
    pub fn key(self) -> String {
        match self {
            LooseEnd::SignIn(cli) => format!("sign-in {}", cli.id()),
        }
    }

    pub fn title(self) -> String {
        match self {
            LooseEnd::SignIn(cli) => format!("Sign in to {}", assistant_name(cli)),
        }
    }

    pub fn line(self) -> &'static str {
        match self {
            LooseEnd::SignIn(_) => "Only if you use it. Your threads run fine without it.",
        }
    }

    pub fn action(self) -> &'static str {
        match self {
            LooseEnd::SignIn(_) => SIGN_IN,
        }
    }
}

pub fn loose_ends(agents: &Agents, put_away: &PutAway) -> Vec<LooseEnd> {
    if !agents.threads() {
        return Vec::new();
    }
    let found: Vec<(Cli, Ready)> = Cli::ALL
        .into_iter()
        .map(|cli| (cli, agents.found(cli)))
        .collect();
    let runs = found.iter().any(|&(_, ready)| ready == Ready::SignedIn);
    (found.into_iter())
        .filter(|&(_, ready)| runs && matches!(ready, Ready::SignedOut | Ready::NotFound))
        .map(|(cli, _)| LooseEnd::SignIn(cli))
        .filter(|end| !put_away.has(&end.key()))
        .collect()
}

pub const SHOW_DISMISSED: &str = "Show Dismissed";

#[derive(Debug, Default)]
pub struct PutAway {
    path: Option<PathBuf>,
    keys: BTreeSet<String>,
    order: Vec<String>,
}

impl PutAway {
    pub fn load(folder: impl Into<PathBuf>) -> PutAway {
        let path = folder.into().join(PUT_AWAY_FILE);
        let keys = (std::fs::read_to_string(&path).unwrap_or_default().lines())
            .map(str::trim)
            .filter(|key| !key.is_empty())
            .map(String::from)
            .collect();
        PutAway {
            path: Some(path),
            keys,
            order: Vec::new(),
        }
    }

    pub fn has(&self, key: &str) -> bool {
        self.keys.contains(key)
    }

    pub fn bring_back_last(&mut self) -> Option<String> {
        let key = self.order.pop()?;
        self.keys.remove(&key);
        self.save();
        Some(key)
    }

    pub fn bring_back_all(&mut self) {
        self.keys.clear();
        self.order.clear();
        self.save();
    }

    pub fn any(&self) -> bool {
        !self.keys.is_empty()
    }

    pub fn put_away(&mut self, key: &str) {
        if !self.keys.insert(key.into()) {
            return;
        }
        self.order.push(key.into());
        self.save();
    }

    fn save(&self) {
        let Some(path) = &self.path else {
            return;
        };
        let saved = match self.keys.is_empty() {
            true => std::fs::remove_file(path).or_else(|error| match error.kind() {
                std::io::ErrorKind::NotFound => Ok(()),
                _ => Err(error),
            }),
            false => std::fs::write(
                path,
                self.keys
                    .iter()
                    .map(|key| format!("{key}\n"))
                    .collect::<String>(),
            ),
        };
        if let Err(error) = saved {
            crate::log!("browser: loose ends not kept: {error}");
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    pub edge: bool,
    pub zoom: Option<f64>,
    pub archive: Option<String>,
    pub profiles: usize,
    pub spaces: usize,
    pub level: Option<SharedString>,
    pub ads_blocked: bool,
    pub nothing_sent: bool,
    pub saved_and_filled: bool,
    pub logins: Option<(usize, SharedString)>,
    pub signed_in: bool,
    pub signed_out: bool,
    pub devices: Option<usize>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    pub section: Section,
    pub title: &'static str,
    pub glyph: &'static str,
    pub lines: Vec<String>,
}

fn counted(n: usize, one: &str, many: &str) -> String {
    match n {
        1 => format!("1 {one}"),
        n => format!("{n} {many}"),
    }
}

pub fn tiles(facts: &Facts) -> [Tile; 6] {
    let line = |on: bool, words: &str| on.then(|| words.to_string());
    let tile = |section, title, glyph, lines: [Option<String>; 2]| Tile {
        section,
        title,
        glyph,
        lines: lines.into_iter().flatten().collect(),
    };
    let places = format!(
        "{}, {}",
        counted(facts.profiles, "profile", "profiles"),
        counted(facts.spaces, "Space", "Spaces")
    );
    [
        tile(
            Section::Window,
            "Window",
            Section::Window.glyph(),
            [
                line(facts.edge, "Sidebar shows at the edge"),
                (facts.zoom).map(|zoom| format!("Pages at {:.0}%", zoom * 100.)),
            ],
        ),
        tile(
            Section::TabsAndSpaces,
            "Tabs & Spaces",
            Section::TabsAndSpaces.glyph(),
            [
                (facts.archive.as_ref()).map(|after| format!("Today tabs archive after {after}")),
                (facts.profiles > 0).then_some(places),
            ],
        ),
        tile(
            Section::Threads,
            "Agents",
            "icons/sparkles.svg",
            [
                None,
                (facts.level.as_ref()).map(|level| format!("New threads start at {level}")),
            ],
        ),
        tile(
            Section::Privacy,
            "Privacy",
            Section::Privacy.glyph(),
            [
                line(facts.ads_blocked, "Ads and trackers blocked"),
                line(facts.nothing_sent, "Nothing is sent to us"),
            ],
        ),
        tile(
            Section::Passwords,
            "Passwords",
            Section::Passwords.glyph(),
            [
                line(facts.saved_and_filled, "Saved and filled"),
                (facts.logins.as_ref()).map(|(count, profile)| {
                    format!("{} in {profile}", counted(*count, "login", "logins"))
                }),
            ],
        ),
        tile(
            Section::SyncImport,
            "Sync",
            Section::SyncImport.glyph(),
            [
                line(facts.signed_in, "Signed in").or(line(facts.signed_out, NOT_SIGNED_IN)),
                (facts.devices.filter(|_| facts.signed_in)).map(|devices| {
                    format!(
                        "{}, end-to-end encrypted",
                        counted(devices, "device", "devices")
                    )
                }),
            ],
        ),
    ]
}

pub fn loose_end_row(
    look: &Look,
    index: usize,
    end: LooseEnd,
    a11y: bool,
    act: Rc<dyn Fn(&mut Window, &mut App)>,
    put_away: Rc<dyn Fn(&mut Window, &mut App)>,
) -> gpui::Div {
    let ring = svg()
        .flex_none()
        .path("icons/circle.svg")
        .size(px(form::LOOSE_RING))
        .mr(px(form::LOOSE_GAP))
        .text_color(look.detail);
    let action = button(look, ("loose-end", index), end.action())
        .when(a11y, |action| {
            crate::settings_rows::named_button(action, end.title())
        })
        .on_click(move |_, window, cx| act(window, cx));
    let close = icon_button(look, ("loose-end-away", index), "icons/x.svg")
        .size(px(form::CLOSE_BOX))
        .when(a11y, |close| {
            crate::settings_rows::named_button(close, format!("Dismiss {}", end.title()))
        })
        .on_click(move |_, window, cx| put_away(window, cx));
    frame()
        .min_h(px(form::LOOSE))
        .pl(px(form::LOOSE_LEFT))
        .pr(px(form::LOOSE_RIGHT))
        .gap(px(form::LOOSE_GAP))
        .child(ring)
        .child(text(look, end.title(), Some(end.line().into())))
        .child(action)
        .child(close)
}

pub fn tile_card(
    look: &Look,
    tile: &Tile,
    a11y: bool,
    open: Rc<dyn Fn(&mut Window, &mut App)>,
) -> gpui::Stateful<gpui::Div> {
    let head = div()
        .flex()
        .items_center()
        .gap(px(form::TILE_HEAD_GAP))
        .child(
            svg()
                .flex_none()
                .path(tile.glyph)
                .size(px(form::TILE_GLYPH))
                .text_color(look.glyph),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(form::TILE_TITLE))
                .line_height(px(form::TILE_TITLE_LINE))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(look.ink)
                .child(tile.title),
        );
    let lines = (tile.lines.iter()).map(|line| div().child(line.clone()));
    let title = tile.title;
    div()
        .id(("overview-tile", tile.section as usize))
        .when(a11y, |card| {
            let said = tile.lines.join(", ");
            crate::settings_rows::named_button(card, title)
                .when(!said.is_empty(), |card| card.aria_description(said))
        })
        .flex_1()
        .min_w_0()
        .min_h(px(form::TILE))
        .py(px(form::TILE_Y))
        .px(px(form::TILE_X))
        .rounded(px(form::TILE_RADIUS))
        .bg(look.surface)
        .when_some(look.edge, |card, edge| card.border_1().border_color(edge))
        .flex()
        .flex_col()
        .gap(px(form::TILE_GAP))
        .cursor_pointer()
        .child(head)
        .child(
            div()
                .text_size(px(form::TILE_BODY))
                .line_height(px(form::TILE_BODY_LINE))
                .text_color(look.detail)
                .children(lines),
        )
        .on_click(move |_, window, cx| open(window, cx))
}

pub fn tiles_grid(cards: Vec<gpui::Stateful<gpui::Div>>) -> gpui::Div {
    let mut cards = cards.into_iter();
    let row = |cards: Vec<gpui::Stateful<gpui::Div>>| {
        div().flex().gap(px(form::TILE_GAP)).children(cards)
    };
    let first: Vec<_> = cards.by_ref().take(3).collect();
    let second: Vec<_> = cards.collect();
    div()
        .flex()
        .flex_col()
        .gap(px(form::TILE_GAP))
        .child(row(first))
        .child(row(second))
}

pub fn note(look: &Look, find: &str) -> gpui::Div {
    div()
        .pt(px(form::NOTE_TOP))
        .px(px(form::NOTE_X))
        .text_size(px(form::TILE_BODY))
        .line_height(px(form::TILE_BODY_LINE))
        .text_color(look.detail)
        .child(search_note(find))
}

#[cfg(test)]
mod tests;
