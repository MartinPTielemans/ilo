use std::{rc::Rc, time::Duration};

use gpui::{App, Global};

use crate::toast;

const SHOWN: Duration = Duration::from_secs(5);
const RESET: &str = "reset";

struct Zoomed {
    tab: u64,
    text: String,
}

impl Global for Zoomed {}

pub fn text(percent: i32) -> String {
    format!("Zoom {percent}%")
}

pub fn show(tab: u64, percent: i32, reset: Rc<dyn Fn(&mut App)>, cx: &mut App) {
    let text = text(percent);
    let buttons = match percent {
        100 => Vec::new(),
        _ => vec![toast::Button {
            label: toast::Label::Text("Reset".into()),
            name: RESET,
            run: Rc::new(move |_, cx| reset(cx)),
        }],
    };
    toast::show_with_buttons(&text, buttons, SHOWN, cx);
    cx.set_global(Zoomed { tab, text });
}

pub fn tab_shown(tab: u64, cx: &mut App) {
    let Some(text) = (cx.try_global::<Zoomed>())
        .filter(|zoomed| zoomed.tab != tab)
        .map(|zoomed| zoomed.text.clone())
    else {
        return;
    };
    toast::hide(&text, cx);
}

#[cfg(test)]
mod tests;
