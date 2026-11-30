use std::{cell::Cell, rc::Rc};

use gpui::{
    Bounds, Context, FontWeight, Hsla, KeyBinding, MouseButton, Pixels, SharedString, actions,
    canvas, div, prelude::*, px, svg,
};

use super::{
    KEY_CONTEXT, NAV_HOVERED, NAV_RADIUS, SECONDARY, Shell, TITLE,
    access::Accessible,
    commands::Command,
    header::TipSide,
    permission::{BESIDE_CLOSE, BUTTONS_TOP, Look, card_button_as, card_close, card_listener},
};
use crate::tokens::shell::header::{KEY_GAP, KEY_GLYPH, KEY_REACH};
use crate::tokens::shell::permission::{BUTTON_GAP, DETAIL};

#[cfg(target_os = "macos")]
const DEVICE: &str = "this Mac";
#[cfg(not(target_os = "macos"))]
const DEVICE: &str = "this computer";

const GLYPH: &str = "icons/languages.svg";

actions!(translate, [CloseCard]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Translation {
    Translating,
    Translated,
    Missing,
    Failed,
}

pub(super) fn escape_binding() -> KeyBinding {
    KeyBinding::new("escape", CloseCard, Some(KEY_CONTEXT))
}

pub(super) fn bind(cx: &mut gpui::App) {
    cx.bind_keys([escape_binding()]);
    cx.on_action(|_: &CloseCard, cx| {
        let shell = super::commands::key_shell(cx);
        let closed = shell.and_then(|shell| {
            shell
                .update(cx, |shell, cx| {
                    shell.close_translate_card(cx) || shell.close_portrait_card(cx)
                })
                .ok()
        });
        if !closed.unwrap_or(false) {
            cx.propagate();
        }
    });
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct AlwaysTranslated(pub Vec<SharedString>);

impl gpui::Global for AlwaysTranslated {}

fn primary(language: &str) -> String {
    let primary = language.split(['-', '_']).next().unwrap_or_default();
    primary.to_ascii_lowercase()
}

fn always(language: &str, cx: &gpui::App) -> bool {
    let primary = primary(language);
    (cx.try_global::<AlwaysTranslated>())
        .is_some_and(|always| always.0.iter().any(|each| each.as_ref() == primary))
}

impl Shell {
    pub fn set_page_language(&mut self, tab: u64, language: &str, cx: &mut Context<Self>) {
        let changed = match language.is_empty() {
            true => self.page_languages.remove(&tab).is_some(),
            false => {
                self.page_languages
                    .insert(tab, language.to_owned().into())
                    .as_deref()
                    != Some(language)
            }
        };
        let forgot = self.translations.remove(&tab).is_some();
        if self.translate_card == Some(tab) {
            self.translate_card = None;
        }
        if always(language, cx) {
            self.translate_tab(tab, cx);
        }
        if (changed || forgot) && tab == self.field_tab() {
            cx.notify();
        }
    }

    pub fn set_translation(&mut self, tab: u64, translation: Translation, cx: &mut Context<Self>) {
        if self.translations.get(&tab) != Some(&Translation::Translating) {
            return;
        }
        self.translations.insert(tab, translation);
        match translation {
            Translation::Translated => {
                if self.translate_card == Some(tab) {
                    self.translate_card = None;
                }
            }
            Translation::Missing | Translation::Failed => self.translate_card = Some(tab),
            Translation::Translating => {}
        }
        if tab == self.field_tab() {
            cx.notify();
        }
    }

    fn translatable(&self, tab: u64) -> Option<(SharedString, SharedString)> {
        let from = self.page_languages.get(&tab)?;
        let to = self.browser.translation_target()?;
        let space = self.spot_of(tab).map_or(self.space, |spot| spot.space);
        let agents = !self.browser.space_agent(space).is_empty();
        let known = !from.is_empty() && from.as_ref() != "und";
        let foreign = primary(from) != primary(&to) && !self.browser.reads_language(&primary(from));
        (tab != 0 && known && !agents && foreign).then(|| (from.clone(), to))
    }

    pub(super) fn translate_page(&mut self, cx: &mut Context<Self>) {
        self.translate_tab(self.field_tab(), cx);
    }

    fn translate_tab(&mut self, tab: u64, cx: &mut Context<Self>) {
        let Some((from, to)) = self.translatable(tab) else {
            return;
        };
        if let Some(Translation::Translating | Translation::Translated) =
            self.translations.get(&tab)
        {
            return;
        }
        self.translations.insert(tab, Translation::Translating);
        self.browser.translate(tab, &from, &to, cx);
        cx.notify();
    }

    pub(super) fn always_translate(&mut self, on: bool, cx: &mut Context<Self>) {
        let tab = self.field_tab();
        let Some((from, _)) = self.translatable(tab) else {
            return;
        };
        let language: SharedString = primary(&from).into();
        let mut languages = (cx.try_global::<AlwaysTranslated>())
            .map(|always| always.0.clone())
            .unwrap_or_default();
        languages.retain(|each| *each != language);
        if on {
            languages.push(language.clone());
        }
        log!(
            "browser: always translate {language} {}",
            if on { "on" } else { "off" }
        );
        self.browser.keep_always_translated(&languages, cx);
        cx.set_global(AlwaysTranslated(languages));
        if on {
            self.translate_tab(tab, cx);
        }
        cx.refresh_windows();
    }

    pub(super) fn use_original(&mut self, cx: &mut Context<Self>) {
        self.use_original_of(self.field_tab(), cx);
    }

    pub(super) fn translate_row(&self, tab: u64) -> Option<SharedString> {
        match self.translations.get(&tab) {
            Some(Translation::Translated | Translation::Translating) => Some("Use Original".into()),
            _ => {
                let (_, to) = self.translatable(tab)?;
                Some(format!("Translate to {}", self.browser.language_name(&to)).into())
            }
        }
    }

    pub(super) fn run_translate_row(&mut self, tab: u64, cx: &mut Context<Self>) {
        match self.translations.get(&tab) {
            Some(Translation::Translated | Translation::Translating) => {
                self.use_original_of(tab, cx)
            }
            _ => self.translate_tab(tab, cx),
        }
    }

    fn use_original_of(&mut self, tab: u64, cx: &mut Context<Self>) {
        if self.translations.remove(&tab).is_none() {
            return;
        }
        if self.translate_card == Some(tab) {
            self.translate_card = None;
        }
        self.browser.use_original(tab, cx);
        cx.notify();
    }

    pub(super) fn offers_translation(&self, command: Command) -> bool {
        let tab = self.field_tab();
        let shown = self.translations.get(&tab);
        match command {
            Command::TranslatePage => {
                self.translatable(tab).is_some()
                    && !matches!(
                        shown,
                        Some(Translation::Translated | Translation::Translating)
                    )
            }
            Command::UseOriginal => {
                matches!(
                    shown,
                    Some(Translation::Translated | Translation::Translating)
                )
            }
            _ => false,
        }
    }

    fn toggle_translate_card(&mut self, cx: &mut Context<Self>) {
        let tab = self.field_tab();
        log!("browser: translate mark {tab} clicked");
        self.translate_card = match self.translate_card == Some(tab) {
            true => None,
            false => Some(tab),
        };
        cx.notify();
    }

    pub(super) fn close_translate_card(&mut self, cx: &mut Context<Self>) -> bool {
        if self.translate_card.take().is_none() {
            return false;
        }
        cx.notify();
        true
    }

    pub(super) fn translate_mark(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let tab = self.field_tab();
        let translation = self.translations.get(&tab).copied();
        if translation.is_none() && self.translatable(tab).is_none() {
            self.translate_mark_drawn.set(None);
            return None;
        }
        let color: Hsla = match translation {
            Some(Translation::Translated) => self.palette.accent.into(),
            Some(Translation::Translating) => {
                let mut faint: Hsla = self.palette.accent.into();
                faint.a *= 0.5;
                faint
            }
            _ => {
                let mut quiet = self.palette.text(SECONDARY);
                quiet.a *= 0.6;
                quiet
            }
        };
        let words = match translation {
            Some(Translation::Translated) => "Translated",
            _ => "Translate",
        };
        let drawn = self.translate_mark_drawn.clone();
        let mark = div()
            .id("translate")
            .flex_none()
            .ml(px(KEY_GAP - KEY_REACH))
            .p(px(KEY_REACH))
            .when(self.a11y, |button| button.button_named(words));
        Some(
            self.with_tooltip(mark, Command::TranslatePage, TipSide::Under, cx)
                .rounded(px(NAV_RADIUS))
                .hover(|style| style.bg(self.palette.plate(NAV_HOVERED)))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|shell, _, _, cx| {
                        cx.stop_propagation();
                        shell.toggle_translate_card(cx);
                    }),
                )
                .relative()
                .child(svg().path(GLYPH).size(px(KEY_GLYPH)).text_color(color))
                .child(div().absolute().inset_0().child(mark_frame(drawn))),
        )
    }

    pub(super) fn translate_card(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let tab = self.field_tab();
        if self.translate_card != Some(tab) || tab == 0 {
            self.translate_card_drawn.set(None);
            return None;
        }
        let translation = self.translations.get(&tab).copied();
        let from = self.page_languages.get(&tab)?;
        let language = self.browser.language_name(from);
        let to = self.browser.translation_target().unwrap_or_default();
        let target = self.browser.language_name(&to);
        let palette = &self.palette;
        let button = |id: &'static str, label: &'static str, look: Look, command: Command| {
            card_button_as(palette, id, label, look)
                .on_click(cx.listener(move |shell, _, _, cx| shell.run(command, "card", cx)))
        };
        let not_now = card_button_as(palette, "translate-not-now", "Not Now", Look::Quiet)
            .on_click(cx.listener(|shell, _, _, cx| {
                shell.close_translate_card(cx);
            }));
        let always_on = always(from, cx);
        let further = match (translation, always_on) {
            (None | Some(Translation::Translated), false) => Some(
                card_button_as(
                    palette,
                    "translate-always",
                    format!("Always Translate {language}"),
                    Look::Text,
                )
                .on_click(cx.listener(|shell, _, _, cx| shell.always_translate(true, cx))),
            ),
            (Some(Translation::Translated), true) => Some(
                card_button_as(
                    palette,
                    "translate-always-off",
                    "Stop Always Translating",
                    Look::Text,
                )
                .on_click(cx.listener(|shell, _, _, cx| shell.always_translate(false, cx))),
            ),
            _ => None,
        };
        let (title, detail, buttons): (String, String, Vec<gpui::AnyElement>) = match translation {
            None => (
                "Translate this page?".into(),
                format!("From {language} to {target}, on {DEVICE}."),
                vec![
                    not_now.into_any_element(),
                    button(
                        "translate-page",
                        "Translate",
                        Look::Primary,
                        Command::TranslatePage,
                    )
                    .into_any_element(),
                ],
            ),
            Some(Translation::Translating) => (
                format!("Translating from {language}…"),
                format!("The page doesn't leave {DEVICE}."),
                vec![
                    button(
                        "translate-original",
                        "Use Original",
                        Look::Quiet,
                        Command::UseOriginal,
                    )
                    .into_any_element(),
                ],
            ),
            Some(Translation::Translated) => (
                format!("Translated from {language}"),
                match always_on {
                    true => format!("To {target}, on {DEVICE}, as every page in {language} is."),
                    false => format!("To {target}, on {DEVICE}."),
                },
                vec![
                    button(
                        "translate-original",
                        "Use Original",
                        Look::Quiet,
                        Command::UseOriginal,
                    )
                    .into_any_element(),
                ],
            ),
            Some(Translation::Missing) => (
                format!("{language} isn't on {DEVICE} yet"),
                "Add it in Translation Languages, then translate again.".into(),
                vec![
                    card_button_as(palette, "translate-settings", "Settings…", Look::Quiet)
                        .on_click(cx.listener(|shell, _, _, cx| {
                            shell.browser.translation_settings(cx);
                        }))
                        .into_any_element(),
                    button(
                        "translate-again",
                        "Translate",
                        Look::Primary,
                        Command::TranslatePage,
                    )
                    .into_any_element(),
                ],
            ),
            Some(Translation::Failed) => (
                "This page didn't translate".into(),
                format!("{DEVICE_UPPER} can't translate it from {language} to {target}."),
                vec![not_now.into_any_element()],
            ),
        };
        let close =
            card_close(palette, "translate-close").on_click(cx.listener(|shell, _, _, cx| {
                shell.close_translate_card(cx);
            }));
        let listener = card_listener("translate card", &self.translate_card_drawn, tab);
        Some(
            self.plate("translate-card")
                .child(listener)
                .child(
                    div()
                        .pr(px(BESIDE_CLOSE))
                        .text_color(palette.text(TITLE))
                        .font_weight(FontWeight::MEDIUM)
                        .child(title),
                )
                .child(div().text_color(palette.on_overlay(DETAIL)).child(detail))
                .child(
                    div()
                        .mt(px(BUTTONS_TOP))
                        .flex()
                        .gap(px(BUTTON_GAP))
                        .children(buttons),
                )
                .children(further.map(|button| div().mt(px(BUTTON_GAP)).flex().child(button)))
                .child(close),
        )
    }
}

#[cfg(target_os = "macos")]
const DEVICE_UPPER: &str = "This Mac";
#[cfg(not(target_os = "macos"))]
const DEVICE_UPPER: &str = "This computer";

fn mark_frame(drawn: Rc<Cell<Option<Bounds<Pixels>>>>) -> impl IntoElement {
    canvas(
        move |bounds, _, _| {
            if drawn.replace(Some(bounds)) != Some(bounds) {
                let at = bounds.center();
                log!(
                    "browser: translate mark drawn at {:.0} {:.0}",
                    f32::from(at.x),
                    f32::from(at.y)
                );
            }
        },
        |_, _, _, _| {},
    )
    .size_full()
}

#[cfg(test)]
mod tests;
