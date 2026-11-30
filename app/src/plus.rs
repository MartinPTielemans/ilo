use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

use gpui::{
    App, Bounds, EntityId, Hsla, PathPromptOptions, Pixels, Role, SharedString, Window, canvas,
    div, point, prelude::*, px, svg,
};

use crate::menu::{Closed, EntriesMenu};
use crate::shell::{BarTab, MenuEntry};

pub const NAME: &str = "Add";
pub const ADD_TO_THREAD: &str = "Add to thread";
pub const FILE: &str = "File\u{2026}";
pub const FOLDER: &str = "Folder\u{2026}";
pub const NO_TAB_MATCHES: &str = "No tabs match \u{201c}{query}\u{201d}";
pub const NO_OPEN_TABS: &str = "No open tabs";
const FILE_ICON: &str = "icons/file.svg";
const FOLDER_ICON: &str = "icons/folder.svg";

type Under = Box<dyn FnOnce(&mut App) -> Vec<Row>>;

pub struct Row {
    entry: MenuEntry,
    picked: Option<Box<dyn FnOnce(&mut Window, &mut App)>>,
    under: Option<Under>,
}

impl Row {
    pub fn new(entry: MenuEntry, picked: impl FnOnce(&mut Window, &mut App) + 'static) -> Self {
        Row {
            entry,
            picked: Some(Box::new(picked)),
            under: None,
        }
    }

    pub fn over(entry: MenuEntry, under: impl FnOnce(&mut App) -> Vec<Row> + 'static) -> Self {
        Row {
            entry,
            picked: None,
            under: Some(Box::new(under)),
        }
    }

    pub fn staying(entry: MenuEntry) -> Self {
        Row {
            entry,
            picked: None,
            under: None,
        }
    }
}

pub type Added = Rc<dyn Fn(Vec<PathBuf>, &mut App)>;

pub struct Tabs {
    pub tabs: Vec<BarTab>,
    pub picked: Rc<dyn Fn(BarTab, &mut App)>,
}

pub fn rows(tabs: Option<Tabs>, added: Option<Added>, searched: bool) -> Vec<Row> {
    let mut rows = Vec::new();
    if searched {
        rows.push(Row::new(MenuEntry::search(ADD_TO_THREAD), |_, _| {}));
    }
    if let Some(Tabs { tabs, picked }) = tabs {
        let pages: Vec<BarTab> = (tabs.into_iter())
            .filter(|tab| tab.url.starts_with("https://") || tab.url.starts_with("http://"))
            .collect();
        if pages.is_empty() {
            rows.push(Row::new(
                MenuEntry::new(NO_OPEN_TABS, false).kept(),
                |_, _| {},
            ));
        } else if searched {
            rows.push(Row::new(MenuEntry::unmatched(NO_TAB_MATCHES), |_, _| {}));
        }
        for tab in pages {
            let picked = picked.clone();
            let entry = tab_entry(&tab);
            rows.push(Row::new(entry, move |_, cx| picked(tab, cx)));
        }
        if added.is_some() {
            rows.push(Row::new(MenuEntry::line(), |_, _| {}));
        }
    }
    if let Some(added) = added {
        rows.push(panel_row(FILE, FILE_ICON, false, added.clone()));
        rows.push(panel_row(FOLDER, FOLDER_ICON, true, added));
    }
    if !rows.iter().any(|row| row.entry.enabled) {
        rows.clear();
    }
    rows
}

pub fn titled(tab: &BarTab) -> (SharedString, SharedString) {
    let site: SharedString = crate::link_preview::site_of(&tab.url).to_string().into();
    match tab.title.trim().is_empty() {
        true => (site.clone(), site),
        false => (tab.title.clone(), site),
    }
}

fn tab_entry(tab: &BarTab) -> MenuEntry {
    let (title, site) = titled(tab);
    MenuEntry {
        page: true,
        favicon: tab.favicon.clone(),
        detail: Some(site.clone()),
        spoken: Some(format!("{title}, {site}, tab").into()),
        ..MenuEntry::named(title, true)
    }
}

fn panel_row(title: &'static str, icon: &'static str, folder: bool, added: Added) -> Row {
    let entry = MenuEntry::new(title, true).icon(icon).kept();
    Row::new(entry, move |_, cx| {
        let asked = cx.prompt_for_paths(PathPromptOptions {
            files: !folder,
            directories: folder,
            multiple: !folder,
            prompt: None,
        });
        cx.spawn(async move |cx| {
            let paths = (asked.await.ok())
                .and_then(Result::ok)
                .flatten()
                .unwrap_or_default();
            cx.update(|cx| added(paths, cx));
        })
        .detach();
    })
}

pub const AT_SIGNS: [char; 2] = ['@', '\u{ff20}'];

pub fn at_typed(before: &str, now: &str, caret: usize) -> Option<usize> {
    let sign = now.get(..caret)?.chars().next_back()?;
    let at = caret - sign.len_utf8();
    let typed = AT_SIGNS.contains(&sign) && now.len() == before.len() + sign.len_utf8();
    let added = typed && before.get(..at) == now.get(..at) && before.get(at..) == now.get(caret..);
    let alone = now[..at]
        .chars()
        .next_back()
        .is_none_or(char::is_whitespace);
    (added && alone).then_some(at)
}

pub fn after(rows: Vec<Row>, first: Rc<dyn Fn(&mut Window, &mut App)>) -> Vec<Row> {
    (rows.into_iter())
        .map(|mut row| {
            if let Some(picked) = row.picked.take() {
                let first = first.clone();
                row.picked = Some(Box::new(move |window, cx| {
                    first(window, cx);
                    picked(window, cx)
                }));
            }
            row
        })
        .collect()
}

pub struct Look {
    pub side: f32,
    pub radius: f32,
    pub glyph: f32,
    pub ink: Hsla,
    pub open: Hsla,
    pub off: f32,
    pub drop: f32,
    pub a11y: bool,
}

#[derive(Clone, Default)]
pub struct Plus {
    drawn: Rc<Cell<Option<Bounds<Pixels>>>>,
    open: Rc<Cell<bool>>,
}

impl Plus {
    pub fn draw(
        &self,
        id: &'static str,
        rows: Vec<Row>,
        look: &Look,
        view: EntityId,
    ) -> gpui::Stateful<gpui::Div> {
        let live = !rows.is_empty();
        let rows = RefCell::new(rows);
        let (plus, drawn) = (self.clone(), self.drawn.clone());
        let drop = look.drop;
        div()
            .id(id)
            .relative()
            .flex_none()
            .size(px(look.side))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(look.radius))
            .when(self.open.get(), |shown| shown.bg(look.open))
            .when(look.a11y, |plus| {
                plus.role(Role::Button)
                    .aria_label(NAME)
                    .when(!live, |plus| {
                        plus.a11y_synthetic_children(|builder| builder.parent_node().set_disabled())
                    })
            })
            .when(live, |plus_box| {
                plus_box.on_click(move |_, window, cx| {
                    plus.open(rows.take(), view, drop, window, cx);
                })
            })
            .child(
                svg()
                    .flex_none()
                    .path("icons/plus.svg")
                    .size(px(look.glyph))
                    .text_color(look.ink)
                    .when(!live, |glyph| glyph.opacity(look.off)),
            )
            .child(
                canvas(move |bounds, _, _| drawn.set(Some(bounds)), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            )
    }

    pub fn open(
        &self,
        rows: Vec<Row>,
        view: EntityId,
        drop: f32,
        window: &mut Window,
        cx: &mut App,
    ) {
        let (Some(drawn), Some(menu)) = (self.drawn.get(), cx.try_global::<EntriesMenu>()) else {
            return;
        };
        let menu = menu.0.clone();
        let (mut entries, mut picks) = (Vec::new(), Vec::new());
        for row in rows {
            let under = row.under.map(|list| list(cx));
            if under.as_ref().is_some_and(Vec::is_empty) {
                continue;
            }
            let parent = entries.len();
            entries.push(row.entry);
            picks.push(row.picked);
            for under in under.into_iter().flatten() {
                entries.push(MenuEntry {
                    parent: Some(parent),
                    ..under.entry
                });
                picks.push(under.picked);
            }
        }
        if entries.is_empty() {
            return;
        }
        self.open.set(true);
        cx.notify(view);
        let open = self.open.clone();
        let chosen = Box::new(move |closed: Closed, window: &mut Window, cx: &mut App| {
            open.set(false);
            cx.notify(view);
            let picked = closed.chosen().and_then(|at| picks.get_mut(at)?.take());
            if let Some(picked) = picked {
                picked(window, cx);
            }
        });
        let at = point(drawn.left(), drawn.bottom() + px(drop));
        menu(entries, at, false, window, chosen, cx);
    }

    pub fn drawn(&self) -> Option<Bounds<Pixels>> {
        self.drawn.get()
    }

    pub fn forget(&self) {
        self.drawn.set(None);
    }
}

#[cfg(test)]
mod tests;
