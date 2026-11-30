use gpui::SharedString;

use crate::shell::MenuEntry;

#[derive(Clone, PartialEq, Debug)]
pub struct Login {
    pub site: SharedString,
    pub username: SharedString,
    pub never: bool,
    pub key: SharedString,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Key {
    Saved,
    Offer,
}

#[derive(Clone, PartialEq, Debug)]
pub enum Action {
    Remove(Login),
    Allow(Login),
    ShowAll,
}

pub fn state(logins: &[Login]) -> Option<(SharedString, bool)> {
    let saved: Vec<&Login> = logins.iter().filter(|login| !login.never).collect();
    match saved.as_slice() {
        [] if logins.is_empty() => None,
        [] => Some(("Never saved".into(), false)),
        [login] if !login.username.is_empty() => Some((login.username.clone(), true)),
        [_] => Some(("1 saved".into(), true)),
        saved => Some((format!("{} saved", saved.len()).into(), true)),
    }
}

pub fn menu(logins: &[Login]) -> Vec<(MenuEntry, Option<Action>)> {
    let item = |entry: MenuEntry, action: Action| (entry, Some(action));
    let remove = |login: &Login| MenuEntry::named(format!("Remove {}…", named(login)), true);
    let mut items: Vec<_> = (logins.iter().filter(|login| !login.never))
        .map(|login| item(remove(login), Action::Remove(login.clone())))
        .collect();
    items.extend((logins.iter().filter(|login| login.never)).map(|login| {
        item(
            MenuEntry::new("Offer to Save Passwords", true),
            Action::Allow(login.clone()),
        )
    }));
    items.push((MenuEntry::line(), None));
    items.push(item(
        MenuEntry::new("All Passwords…", true),
        Action::ShowAll,
    ));
    items
}

pub fn question(login: &Login) -> (String, String) {
    let message = match login.username.is_empty() {
        true => format!("Remove the password saved for {}?", login.site),
        false => format!(
            "Remove the password for “{}” on {}?",
            login.username, login.site
        ),
    };
    (
        message,
        format!("{} won't fill it in again.", env!("PRODUCT_NAME")),
    )
}

fn named(login: &Login) -> String {
    match login.username.is_empty() {
        true => "Password Without Username".into(),
        false => format!("“{}”", login.username),
    }
}

pub fn lines(login: &Login) -> (SharedString, Option<SharedString>) {
    match (login.never, login.username.is_empty()) {
        (true, _) => (login.site.clone(), None),
        (false, true) => (login.site.clone(), Some("No username".into())),
        (false, false) => (login.site.clone(), Some(login.username.clone())),
    }
}

pub fn describe(logins: &[Login]) -> String {
    let named: Vec<String> = (logins.iter())
        .map(|login| match login.never {
            true => format!("never {}", login.site),
            false if login.username.is_empty() => format!("{} (no username)", login.site),
            false => format!("{} {}", login.site, login.username),
        })
        .collect();
    match named.is_empty() {
        true => "none".into(),
        false => named.join(", "),
    }
}

#[cfg(test)]
mod tests;
