use std::cell::RefCell;
use std::rc::Rc;

use gpui::{Context, Modifiers, Pixels, Point, TestAppContext, Window, div, prelude::*};

use super::{Look, Plus, Row};
use crate::menu::{Closed, EntriesMenu};
use crate::shell::MenuEntry;
use crate::text_input::Chosen;

struct Field {
    plus: Plus,
    rows: Rc<dyn Fn() -> Vec<Row>>,
}

impl Render for Field {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = Look {
            side: 24.,
            radius: 6.,
            glyph: 16.,
            ink: gpui::black(),
            open: gpui::white(),
            off: 0.26,
            drop: 4.,
            a11y: false,
        };
        let plus = self.plus.draw("plus", (self.rows)(), &look, cx.entity_id());
        div().size_full().p_4().child(plus)
    }
}

type Shown = Rc<RefCell<Option<(Vec<String>, Point<Pixels>, Chosen)>>>;

fn field<'a>(
    cx: &'a mut TestAppContext,
    names: &'static [&'static str],
    picked: Rc<RefCell<Vec<&'static str>>>,
) -> (Plus, &'a mut gpui::VisualTestContext, Shown) {
    let shown: Shown = Rc::default();
    let into = shown.clone();
    cx.update(|cx| {
        cx.set_global(EntriesMenu(Rc::new(move |items, at, _, _, chosen, _| {
            let titles = items.iter().map(|item| item.title.to_string()).collect();
            *into.borrow_mut() = Some((titles, at, chosen));
        })))
    });
    let plus = Plus::default();
    let drawn = plus.clone();
    let rows = Rc::new(move || {
        (names.iter())
            .map(|&name| {
                let picked = picked.clone();
                Row::new(MenuEntry::named(name, true), move |_, _| {
                    picked.borrow_mut().push(name)
                })
            })
            .collect()
    });
    let (_, cx) = cx.add_window_view(move |_, _| Field { plus: drawn, rows });
    cx.run_until_parked();
    (plus, cx, shown)
}

#[gpui::test]
fn a_plus_with_no_row_is_drawn_disabled_and_takes_no_press_or_key(cx: &mut TestAppContext) {
    let (plus, cx, shown) = field(cx, &[], Rc::default());
    let drawn = plus
        .drawn()
        .expect("a plus with nothing to add left its place");
    cx.simulate_click(drawn.center(), Modifiers::none());
    cx.simulate_keystrokes("enter space");
    assert!(shown.borrow().is_none(), "a menu with nothing to add");
}

#[gpui::test]
fn a_plus_shows_the_callers_rows_and_a_pick_runs_that_row(cx: &mut TestAppContext) {
    let picked: Rc<RefCell<Vec<&str>>> = Rc::default();
    let (plus, cx, shown) = field(cx, &["File or Folder", "Second"], picked.clone());
    let drawn = plus.drawn().expect("a plus with rows wasn't drawn");
    cx.simulate_click(drawn.center(), Modifiers::none());
    let (titles, at, chosen) = shown.borrow_mut().take().expect("the plus showed no menu");
    assert_eq!(titles, ["File or Folder", "Second"]);
    assert_eq!(at, gpui::point(drawn.left(), drawn.bottom() + gpui::px(4.)));
    cx.update(|window, cx| chosen(Closed::Chose(1), window, cx));
    assert_eq!(*picked.borrow(), ["Second"]);
}

#[gpui::test]
fn a_plus_menu_closed_without_a_pick_runs_nothing(cx: &mut TestAppContext) {
    let picked: Rc<RefCell<Vec<&str>>> = Rc::default();
    let (plus, cx, shown) = field(cx, &["File or Folder"], picked.clone());
    cx.simulate_click(plus.drawn().unwrap().center(), Modifiers::none());
    let (_, _, chosen) = shown.borrow_mut().take().expect("the plus showed no menu");
    cx.update(|window, cx| chosen(Closed::Otherwise, window, cx));
    assert!(picked.borrow().is_empty(), "a row ran without a pick");
}

#[gpui::test]
fn a_second_menus_row_that_picks_runs_at_the_close(cx: &mut TestAppContext) {
    let shown: Shown = Rc::default();
    let into = shown.clone();
    cx.update(|cx| {
        cx.set_global(EntriesMenu(Rc::new(move |items, at, _, _, chosen, _| {
            let titles = items.iter().map(|item| item.title.to_string()).collect();
            *into.borrow_mut() = Some((titles, at, chosen));
        })))
    });
    let picked: Rc<RefCell<Vec<&str>>> = Rc::default();
    let into = picked.clone();
    let rows = Rc::new(move || {
        let into = into.clone();
        let under = move |_: &mut gpui::App| {
            let all = Row::new(MenuEntry::named("All", true), move |_, _| {
                into.borrow_mut().push("All")
            });
            let one = MenuEntry::named("One", true).stays(|_| true);
            vec![all, Row::staying(one)]
        };
        vec![Row::over(MenuEntry::named("Tabs", true), under)]
    });
    let plus = Plus::default();
    let drawn = plus.clone();
    let (_, cx) = cx.add_window_view(move |_, _| Field { plus: drawn, rows });
    cx.run_until_parked();
    cx.simulate_click(plus.drawn().unwrap().center(), Modifiers::none());
    let (titles, _, chosen) = shown.borrow_mut().take().expect("the plus showed no menu");
    assert_eq!(titles, ["Tabs", "All", "One"]);
    cx.update(|window, cx| chosen(Closed::Chose(2), window, cx));
    assert!(picked.borrow().is_empty(), "a staying row ran at close");
    cx.simulate_click(plus.drawn().unwrap().center(), Modifiers::none());
    let (_, _, chosen) = shown.borrow_mut().take().expect("the plus showed no menu");
    cx.update(|window, cx| chosen(Closed::Chose(1), window, cx));
    assert_eq!(*picked.borrow(), ["All"]);
}

fn tab(title: &str, url: &str) -> crate::shell::BarTab {
    crate::shell::BarTab {
        tab: 1,
        title: title.to_string().into(),
        url: url.to_string().into(),
        favicon: None,
        renamed: false,
        switched: 0.,
    }
}

fn add_rows(
    tabs: Vec<crate::shell::BarTab>,
    searched: bool,
    picked: Rc<RefCell<Vec<String>>>,
) -> Vec<MenuEntry> {
    let tabs = super::Tabs {
        tabs,
        picked: Rc::new(move |tab, _| picked.borrow_mut().push(tab.url.to_string())),
    };
    let added: super::Added = Rc::new(|_, _| {});
    (super::rows(Some(tabs), Some(added), searched).into_iter())
        .map(|row| row.entry)
        .collect()
}

fn searched(entries: &[MenuEntry], typed: &str) -> Vec<String> {
    let left = crate::menu::narrowed(entries, typed);
    (crate::menu::searched_for(crate::menu::kept_entries(entries, &left), typed).iter())
        .map(|entry| entry.title.to_string())
        .collect()
}

fn seats_and_hotel() -> Vec<crate::shell::BarTab> {
    vec![
        tab("Seats", "https://www.airline.test/seats"),
        tab("Lisbon stay", "https://hotel.test/lisbon"),
        tab("Settings", "chrome://settings/"),
    ]
}

#[gpui::test]
fn the_add_menu_lists_the_spaces_pages_then_file_and_folder(_: &mut TestAppContext) {
    let plus = add_rows(seats_and_hotel(), false, Rc::default());
    let titles: Vec<&str> = plus.iter().map(|entry| entry.title.as_ref()).collect();
    assert_eq!(
        titles,
        ["Seats", "Lisbon stay", "", "File\u{2026}", "Folder\u{2026}"]
    );
    let seats = &plus[0];
    assert!(seats.page && seats.enabled);
    assert_eq!(seats.detail.as_deref(), Some("airline.test"));
    assert_eq!(seats.spoken.as_deref(), Some("Seats, airline.test, tab"));
    let at = add_rows(seats_and_hotel(), true, Rc::default());
    assert!(at[0].field && at[0].title == super::ADD_TO_THREAD);
    assert_eq!(
        searched(&at, ""),
        [
            "Add to thread",
            "Seats",
            "Lisbon stay",
            "",
            "File\u{2026}",
            "Folder\u{2026}"
        ]
    );
}

#[gpui::test]
fn an_at_narrows_the_tabs_by_title_and_site_and_says_when_none_match(_: &mut TestAppContext) {
    let at = add_rows(seats_and_hotel(), true, Rc::default());
    let (file, folder) = ("File\u{2026}", "Folder\u{2026}");
    assert_eq!(
        searched(&at, "sea"),
        ["Add to thread", "Seats", "", file, folder]
    );
    assert_eq!(
        searched(&at, "hotel.test"),
        ["Add to thread", "Lisbon stay", "", file, folder]
    );
    assert_eq!(
        searched(&at, "AIRLINE"),
        ["Add to thread", "Seats", "", file, folder]
    );
    assert_eq!(
        searched(&at, "porto"),
        [
            "Add to thread",
            "No tabs match \u{201c}porto\u{201d}",
            "",
            file,
            folder
        ]
    );
}

#[gpui::test]
fn with_no_tab_open_the_menu_says_so(_: &mut TestAppContext) {
    let tabs = vec![tab("Settings", "chrome://settings/")];
    let at = add_rows(tabs, true, Rc::default());
    let (file, folder) = ("File\u{2026}", "Folder\u{2026}");
    let none = ["Add to thread", "No open tabs", "", file, folder];
    assert_eq!(searched(&at, ""), none);
    assert_eq!(searched(&at, "seats"), none);
    let plus = add_rows(Vec::new(), false, Rc::default());
    assert!(!plus[0].enabled && plus[0].title == super::NO_OPEN_TABS);
    let tabs = super::Tabs {
        tabs: Vec::new(),
        picked: Rc::new(|_, _| {}),
    };
    assert!(super::rows(Some(tabs), None, true).is_empty());
}

#[gpui::test]
fn only_an_at_typed_alone_opens_the_menu(_: &mut TestAppContext) {
    use super::at_typed;
    assert_eq!(at_typed("", "@", 1), Some(0));
    assert_eq!(at_typed("pack ", "pack @", 6), Some(5));
    assert_eq!(at_typed("pack\n", "pack\n@", 6), Some(5));
    assert_eq!(at_typed("pack trip", "pack @trip", 6), Some(5));
    assert_eq!(at_typed("me", "me@", 3), None);
    assert_eq!(at_typed("", "@a", 2), None);
    assert_eq!(at_typed("pack @", "pack @", 6), None);
    assert_eq!(at_typed("pack", "pack ", 5), None);
    let at = "\u{ff20}";
    assert_eq!(at_typed("", at, 3), Some(0));
    assert_eq!(at_typed("pack ", &format!("pack {at}"), 8), Some(5));
    assert_eq!(at_typed("pack\n", &format!("pack\n{at}"), 8), Some(5));
    assert_eq!(
        at_typed("旅\u{3000}", &format!("旅\u{3000}{at}"), 9),
        Some(6)
    );
    assert_eq!(at_typed("pack trip", &format!("pack {at}trip"), 8), Some(5));
    assert_eq!(at_typed("me", &format!("me{at}"), 5), None);
    assert_eq!(at_typed("旅", &format!("旅{at}"), 6), None);
}
