use gpui::{Div, ElementId, FontWeight, SharedString, Stateful, div, prelude::*, px, rgba};

use crate::icon::{Icon, icon};
use crate::tokens::{Theme, size, space, text};

#[cfg(test)]
thread_local! {
    pub(crate) static BUILT: std::cell::RefCell<Vec<String>> = std::cell::RefCell::default();
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weight {
    Ghost,
    Plain,
    Quiet,
    Strong,
}

pub fn button(
    id: impl Into<ElementId>,
    theme: &'static Theme,
    label: impl Into<SharedString>,
    weight: Weight,
) -> Stateful<Div> {
    let height = match weight {
        Weight::Strong => size::STRONG_BUTTON,
        _ => size::BUTTON,
    };
    let pad = match weight {
        Weight::Ghost => space::GHOST_PAD,
        Weight::Strong => space::STRONG_PAD,
        Weight::Plain | Weight::Quiet => space::BUTTON_PAD,
    };
    let label = label.into();
    #[cfg(test)]
    BUILT.with_borrow_mut(|built| built.push(label.to_string()));
    let button = div()
        .id(id.into())
        .flex_none()
        .h(px(height))
        .px(px(pad))
        .flex()
        .items_center()
        .rounded(px(height / 2.))
        .text_size(px(text::RIBBON))
        .whitespace_nowrap()
        .child(label);
    match weight {
        Weight::Ghost => button.text_color(rgba(theme.ink3)),
        Weight::Plain => button
            .text_color(rgba(theme.ink2))
            .font_weight(FontWeight::MEDIUM)
            .hover(|button| button.bg(rgba(theme.fill))),
        Weight::Quiet => button
            .bg(rgba(theme.fill2))
            .text_color(rgba(theme.ink))
            .font_weight(FontWeight::SEMIBOLD),
        Weight::Strong => button
            .bg(rgba(theme.button))
            .text_color(rgba(theme.button_ink))
            .font_weight(FontWeight::SEMIBOLD),
    }
}

pub fn icon_button(
    id: impl Into<ElementId>,
    theme: &'static Theme,
    shape: Icon,
    label: &'static str,
) -> Stateful<Div> {
    #[cfg(test)]
    BUILT.with_borrow_mut(|built| built.push(label.to_string()));
    #[cfg(not(test))]
    let _ = label;
    div()
        .id(id.into())
        .flex_none()
        .size(px(size::BUTTON - 4.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px((size::BUTTON - 4.) / 2.))
        .hover(|button| button.bg(rgba(theme.fill)))
        .child(icon(shape, size::ICON, theme.ink2))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_strong_button_stands_taller_than_the_ribbon_buttons_and_fits_the_need_bar() {
        const { assert!(size::BUTTON < size::STRONG_BUTTON) };
        const { assert!(size::STRONG_BUTTON < size::NEED && size::BUTTON < size::RIBBON) };
        assert_eq!((size::RIBBON - size::BUTTON) / 2., space::RIBBON_RIGHT);
    }
}
