use std::ffi::{CStr, c_char, c_void};

use browser::log;
use gpui::{Menu, MenuItem};

use crate::{CX, MENUS, WINDOWS};

pub extern "C" fn run(ui_view: *mut c_void, title: *const c_char, bar: bool) -> bool {
    // SAFETY: the driver passes a C string it holds for the call.
    let Ok(title) = unsafe { CStr::from_ptr(title) }.to_str() else {
        return false;
    };
    let menus = MENUS.with_borrow(|menus| menus.build());
    if bar {
        let Some(menu) = menus.iter().find(|menu| menu.name.as_ref() == title) else {
            return false;
        };
        log!("browser: menu bar {title}: {}", titles(menu).join(", "));
        return true;
    }
    let Some(MenuItem::Action { action, .. }) = item(&menus, title) else {
        return false;
    };
    let Some(handle) = WINDOWS.with_borrow(|windows| {
        windows
            .iter()
            .find(|window| window.ui_view == ui_view)
            .map(|window| window.handle)
    }) else {
        return false;
    };
    let Some(cx) = CX.with_borrow(Clone::clone) else {
        return false;
    };
    cx.update(|cx| {
        handle.update(cx, |_, window, cx| {
            window.dispatch_action(action.boxed_clone(), cx)
        })
    })
    .is_ok()
}

pub extern "C" fn choose(label: *const c_char) -> bool {
    // SAFETY: the driver passes a C string it holds for the call.
    let Ok(label) = unsafe { CStr::from_ptr(label) }.to_str() else {
        return false;
    };
    CX.with_borrow(Clone::clone)
        .is_some_and(|cx| cx.update(|cx| browser::dialog::choose(label, cx)))
}

fn titles(menu: &Menu) -> Vec<String> {
    let mut titles = Vec::new();
    let mut add = |item: &MenuItem, prefix: &str| {
        if let MenuItem::Action {
            name,
            checked,
            disabled,
            ..
        } = item
        {
            let mut title = format!("{prefix}{name}");
            title += if *checked { " (checked)" } else { "" };
            title += if *disabled { " (disabled)" } else { "" };
            titles.push(title);
        }
    };
    for item in &menu.items {
        match item {
            MenuItem::Submenu(sub) => {
                let prefix = format!("{} › ", sub.name);
                sub.items.iter().for_each(|inner| add(inner, &prefix));
            }
            _ => add(item, ""),
        }
    }
    titles
}

fn item<'a>(menus: &'a [Menu], title: &str) -> Option<&'a MenuItem> {
    let (parent, title) = title
        .split_once(" › ")
        .map_or((None, title), |(parent, item)| (Some(parent), item));
    menus
        .iter()
        .find_map(|menu| find(&menu.items, parent, title, parent.is_none()))
}

fn find<'a>(
    items: &'a [MenuItem],
    parent: Option<&str>,
    title: &str,
    inside: bool,
) -> Option<&'a MenuItem> {
    items.iter().find_map(|item| match item {
        MenuItem::Action { name, .. } if inside && name.as_ref() == title => Some(item),
        MenuItem::Submenu(menu) => {
            let inside = inside || parent == Some(menu.name.as_ref());
            find(&menu.items, parent, title, inside)
        }
        _ => None,
    })
}
