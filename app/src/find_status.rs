use gpui::{
    Div, FontWeight, Stateful,
    accesskit::{Live, Role},
    div,
    prelude::*,
    px, rgb, rgba,
};

use crate::tokens::find_bar::{COUNT, COUNT_GAP, NOT_FOUND};
use crate::tokens::text;

#[derive(Clone, Default)]
pub struct Find {
    pub open: bool,
    pub text: String,
    pub matches: i32,
    pub selected: i32,
}

impl Find {
    pub fn found(&self) -> Option<(i32, i32)> {
        let looked = self.open && !self.text.is_empty() && self.matches >= 0;
        looked.then_some((self.selected, self.matches))
    }
}

pub fn count(found: Option<(i32, i32)>) -> String {
    match found {
        Some((_, 0)) => "NOT FOUND".to_string(),
        Some((selected, matches)) => format!("{selected}/{matches}"),
        None => String::new(),
    }
}

pub fn status(found: Option<(i32, i32)>, a11y: bool) -> Stateful<Div> {
    let said = match found {
        Some((_, 0)) => "Not found".to_string(),
        Some((selected, matches)) => format!("{selected} of {matches}"),
        None => String::new(),
    };
    let name = match said.is_empty() {
        true => "Matches".to_string(),
        false => format!("Matches, {said}"),
    };
    let live = !said.is_empty();
    let not_found = matches!(found, Some((_, 0)));
    div()
        .id("matches")
        .when(a11y, |status| {
            status
                .role(Role::Status)
                .aria_label(name)
                .aria_value(said)
                .when(live, |status| {
                    status.a11y_synthetic_children(|builder| {
                        builder.parent_node().set_live(Live::Polite)
                    })
                })
        })
        .flex_none()
        .mr(px(COUNT_GAP))
        .text_size(px(text::SMALL))
        .when(not_found, |status| {
            status
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(rgb(NOT_FOUND))
        })
        .when(!not_found, |status| status.text_color(rgba(COUNT)))
        .child(count(found))
}

#[cfg(test)]
mod tests;
