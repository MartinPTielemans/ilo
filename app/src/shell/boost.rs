use std::rc::Rc;

use gpui::{Context, FontWeight, KeyBinding, actions, div, point, prelude::*, px};

use super::{
    KEY_CONTEXT, Shell, TITLE,
    commands::Command,
    permission::{BESIDE_CLOSE, BUTTONS_TOP, Look, card_button_as, card_close, card_listener},
};
use crate::tokens::shell::permission::{BUTTON_GAP, DETAIL};
use crate::tokens::shell::{URL_FIELD_HEIGHT, URL_FIELD_TOP};
use crate::{
    boost_editor::{self, Request},
    boosts,
    card_outline::At,
    palette::{Palette, Tone},
};

actions!(boost, [Escape, ArrangeOuter, ArrangeInner]);

pub(super) fn escape_binding() -> KeyBinding {
    KeyBinding::new("escape", Escape, Some(KEY_CONTEXT))
}

pub(super) fn bind(cx: &mut gpui::App) {
    cx.bind_keys([
        escape_binding(),
        KeyBinding::new("up", ArrangeOuter, Some(KEY_CONTEXT)),
        KeyBinding::new("down", ArrangeInner, Some(KEY_CONTEXT)),
    ]);
    cx.on_action(|_: &Escape, cx| {
        let shell = super::commands::key_shell(cx);
        let done =
            shell.and_then(|shell| shell.update(cx, |shell, cx| shell.escape_boost(cx)).ok());
        if !done.unwrap_or(false) {
            cx.propagate();
        }
    });
    cx.on_action(|_: &ArrangeOuter, cx| arrange_key("up", cx));
    cx.on_action(|_: &ArrangeInner, cx| arrange_key("down", cx));
}

fn arrange_key(keystroke: &str, cx: &mut gpui::App) {
    let shell = super::commands::key_shell(cx);
    let done = shell.and_then(|shell| {
        shell
            .update(cx, |shell, cx| {
                shell.run_arrange_key(shell.field_tab(), keystroke, cx)
            })
            .ok()
    });
    if !done.unwrap_or(false) {
        cx.propagate();
    }
}

impl Shell {
    pub(super) fn boost_site(&self, tab: u64) -> Option<(u64, String)> {
        let agents = !self.browser.space_agent(self.space).is_empty();
        if tab == 0 || self.private || agents || self.page(tab).system_engine {
            return None;
        }
        let profile = self.shown_space()?.profile;
        Some((profile, boosts::site_of(&self.url(tab))?))
    }

    pub(super) fn shown_boost(
        &self,
        cx: &mut gpui::App,
    ) -> Option<(u64, String, Option<boosts::Boost>)> {
        let (profile, site) = self.boost_site(self.field_tab())?;
        self.read_profile_boosts(profile, cx);
        let (off, boost) = boosts::with(|boosts| (boosts.all_off(), boosts.get(profile, &site)));
        (!off).then_some((profile, site, boost))
    }

    pub fn boost_state(&self, tab: u64) -> (bool, Option<bool>) {
        let Some((profile, site)) = self.boost_site(tab) else {
            return (false, None);
        };
        boosts::with(|boosts| match boosts.all_off() {
            true => (false, None),
            false => (true, boosts.get(profile, &site).map(|boost| boost.on)),
        })
    }

    pub fn set_tab_boost_on(&mut self, tab: u64, on: bool, cx: &mut Context<Self>) {
        if let Some((profile, site)) = self.boost_site(tab) {
            self.set_boost_on(profile, &site, on, cx);
        }
    }

    pub(super) fn offers_boost(&self, command: Command) -> bool {
        let (all_off, boost) = boosts::with(|boosts| {
            let site = self.boost_site(self.field_tab());
            let boost = site.map(|(profile, site)| boosts.get(profile, &site).is_some());
            (boosts.all_off(), boost)
        });
        match command {
            _ if all_off => false,
            Command::NewBoost => boost == Some(false),
            Command::EditBoost => boost == Some(true),
            Command::ViewBoosts => !self.private && self.browser.space_agent(self.space).is_empty(),
            _ => false,
        }
    }

    pub(super) fn read_profile_boosts(&self, profile: u64, cx: &mut gpui::App) {
        if !boosts::with(|boosts| boosts.loaded(profile)) {
            self.browser.load_boosts(profile, cx);
        }
    }

    pub(super) fn read_boosts_of(&self, tab: u64, cx: &mut gpui::App) {
        if let Some((profile, _)) = self.boost_site(tab) {
            self.read_profile_boosts(profile, cx);
        }
    }

    pub(super) fn boost_entry(&self, tab: u64) -> Option<&'static str> {
        let (profile, site) = self.boost_site(tab)?;
        boosts::with(|boosts| match boosts.all_off() {
            true => None,
            false if boosts.get(profile, &site).is_some() => Some("Edit Boost…"),
            false => Some("New Boost…"),
        })
    }

    pub(super) fn open_boost_for(&mut self, tab: u64, cx: &mut Context<Self>) {
        if tab == self.field_tab() {
            return self.open_boost(cx);
        }
        self.boost_pending = Some(tab);
        self.browser.select(tab, cx);
    }

    pub(super) fn open_boost(&mut self, cx: &mut Context<Self>) {
        let tab = self.field_tab();
        if self.shown_boost(cx).is_none() {
            return;
        }
        log!("browser: boost card {tab} opened");
        self.boost_card = Some(tab);
        cx.notify();
    }

    fn customize_boost(&mut self, cx: &mut Context<Self>) {
        let Some((profile, site, boost)) = self.shown_boost(cx) else {
            return;
        };
        self.close_boost_card(cx);
        let style = boosts::with(|boosts| boosts.style(profile, &site));
        let on = boost.is_none_or(|boost| boost.on);
        let shell = cx.weak_entity();
        let editing = site.clone();
        let requested: boost_editor::Requested = Rc::new(move |request, cx| {
            shell
                .update(cx, |shell, cx| {
                    shell.boost_requested(profile, &editing, request, cx)
                })
                .ok();
        });
        let anchor = point(self.page_edge_x(), URL_FIELD_TOP + URL_FIELD_HEIGHT / 2.);
        let height = f32::from(self.viewport.height);
        let theme = self.spaces.iter().find(|each| each.id == self.space);
        let palette = Palette::of(theme.and_then(|each| each.theme).as_ref(), Tone::Dark);
        self.browser.hover_card(crate::hover_card::Hover::Close, cx);
        let window = self.browser.window();
        let icon = (self.tabs.get(&self.field_tab()))
            .and_then(|each| each.favicon.clone())
            .map(
                |favicon| match super::tile_theme::ink_copy(&favicon, Tone::Dark) {
                    Some(copy) => gpui::ImageSource::from(copy),
                    None => gpui::ImageSource::from(favicon),
                },
            );
        boost_editor::show(
            window,
            site,
            icon,
            style,
            on,
            At::Row(anchor),
            self.right,
            height,
            palette,
            requested,
            cx,
        );
    }

    fn boost_requested(
        &mut self,
        profile: u64,
        site: &str,
        request: Request,
        cx: &mut Context<Self>,
    ) {
        match request {
            Request::Style(style, kept) => {
                let changes = boosts::with(|boosts| boosts.set_style(profile, site, &style, kept));
                self.browser.show_boosts(changes, cx);
                if kept {
                    self.boosts_changed(cx);
                }
            }
            Request::On(on) => self.set_boost_on(profile, site, on, cx),
            Request::EditCss => self.edit_boost_file(profile, site, cx),
            Request::EditScript => self.edit_boost_script_file(profile, site, cx),
            Request::Zap => {
                self.boost_card = Some(self.field_tab());
                self.start_zap(cx);
            }
            Request::Delete => self.delete_boost(profile, site, cx),
        }
    }

    pub(super) fn close_boost_card(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(tab) = self.boost_card.take() else {
            return false;
        };
        log!("browser: boost card {tab} closed");
        if self.zapping == Some(tab) {
            self.stop_zap(cx);
        }
        cx.notify();
        true
    }

    pub fn escape_boost(&mut self, cx: &mut Context<Self>) -> bool {
        let tab = self.field_tab();
        if self.arranging(tab) {
            self.stop_arrange(cx);
            return true;
        }
        match self.zapping == Some(tab) && tab != 0 {
            true => {
                self.stop_zap(cx);
                true
            }
            false if self.boost_card == Some(tab) => self.close_boost_card(cx),
            false => false,
        }
    }

    pub fn zapping(&self, tab: u64) -> bool {
        tab != 0 && self.zapping == Some(tab)
    }

    fn start_zap(&mut self, cx: &mut Context<Self>) {
        let tab = self.field_tab();
        if self.shown_boost(cx).is_none() || self.zapping == Some(tab) {
            return;
        }
        self.stop_zap(cx);
        self.stop_arrange(cx);
        self.zapping = Some(tab);
        self.browser.zap(tab, true, cx);
        cx.notify();
    }

    fn stop_zap(&mut self, cx: &mut Context<Self>) {
        if let Some(tab) = self.zapping.take() {
            self.browser.zap(tab, false, cx);
            cx.notify();
        }
    }

    pub fn boost_zapped(&mut self, tab: u64, selector: Option<&str>, cx: &mut Context<Self>) {
        let hiding = self.zapping == Some(tab) || self.arranging == Some(tab);
        let Some(selector) = selector.filter(|_| hiding) else {
            return;
        };
        let Some((profile, site)) = self.boost_site(tab) else {
            return;
        };
        let changes = boosts::with(|boosts| boosts.zap(profile, &site, selector));
        self.browser.show_boosts(changes, cx);
        if self.arranging == Some(tab) {
            self.arrange_mode.kept(super::arrange::Undoable::Hide);
        }
        cx.notify();
    }

    pub fn boost_zap_ended(&mut self, tab: u64, cx: &mut Context<Self>) {
        if self.zapping == Some(tab) {
            self.zapping = None;
            cx.notify();
        }
    }

    pub(super) fn undo_zap(&mut self, cx: &mut Context<Self>) {
        let Some((profile, site, _)) = self.shown_boost(cx) else {
            return;
        };
        let changes = boosts::with(|boosts| boosts.undo_zap(profile, &site));
        self.browser.show_boosts(changes, cx);
        cx.notify();
    }

    fn edit_boost_css(&mut self, cx: &mut Context<Self>) {
        let Some((profile, site, _)) = self.shown_boost(cx) else {
            return;
        };
        self.edit_boost_file(profile, &site, cx);
    }

    pub(super) fn edit_boost_script_file(
        &mut self,
        profile: u64,
        site: &str,
        cx: &mut Context<Self>,
    ) {
        let Some(path) = boosts::with(|boosts| boosts.script_file(profile, site)) else {
            return;
        };
        log!("browser: boost edit script {site}");
        let changes = boosts::with(|boosts| boosts.reload(profile));
        self.browser.show_boosts(changes, cx);
        self.browser.edit_file(&path, cx);
        cx.notify();
    }

    pub(super) fn edit_boost_file(&mut self, profile: u64, site: &str, cx: &mut Context<Self>) {
        let Some(path) = boosts::with(|boosts| boosts.file(profile, site)) else {
            return;
        };
        log!("browser: boost edit {site}");
        let changes = boosts::with(|boosts| boosts.reload(profile));
        self.browser.show_boosts(changes, cx);
        self.browser.edit_file(&path, cx);
        cx.notify();
    }

    pub fn boosts_changed(&mut self, cx: &mut Context<Self>) {
        if self.library.is_some() && self.section == super::library::Section::Boosts {
            self.list_boosts(cx);
        }
        self.update_menus(cx);
        cx.notify();
    }

    pub(super) fn boost_card(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let tab = self.field_tab();
        let shown = (self.boost_card == Some(tab))
            .then(|| self.shown_boost(cx))
            .flatten();
        let Some((_, site, boost)) = shown else {
            self.boost_card_drawn.set(None);
            return None;
        };
        let palette = &self.palette;
        let quiet = |id: &'static str, label: &'static str| {
            card_button_as(palette, id, label, Look::Quiet).debug_selector(move || id.into())
        };
        let edit = quiet("boost-edit", "Edit CSS…")
            .on_click(cx.listener(|shell, _, _, cx| shell.edit_boost_css(cx)));
        let zap = card_button_as(palette, "boost-zap", "Zap", Look::Primary)
            .debug_selector(|| "boost-zap".into())
            .on_click(cx.listener(|shell, _, _, cx| shell.start_zap(cx)));
        let customize = quiet("boost-customize", "Customize…")
            .on_click(cx.listener(|shell, _, _, cx| shell.customize_boost(cx)));
        let arrange = quiet("boost-arrange", "Arrange")
            .on_click(cx.listener(|shell, _, _, cx| shell.start_arrange(cx)));
        let zaps = boost.as_ref().map_or(0, |boost| boost.summary.zaps);
        let zapping = self.zapping == Some(tab);
        let second = (!zapping)
            .then(|| [customize.into_any_element(), arrange.into_any_element()])
            .into_iter()
            .flatten();
        let arranged = (boost.as_ref())
            .and_then(|boost| boost.arrangement.as_ref())
            .filter(|_| !zapping)
            .map(|arrangement| self.arranged_list(arrangement, cx));
        let (title, detail, buttons): (String, String, Vec<gpui::AnyElement>) =
            match (self.zapping == Some(tab), boost) {
                (true, _) => (
                    "Click what to hide".into(),
                    "Each click hides it now and from now on. Esc when you're done.".into(),
                    (zaps > 0)
                        .then(|| {
                            quiet("boost-undo", "Undo")
                                .on_click(cx.listener(|shell, _, _, cx| shell.undo_zap(cx)))
                                .into_any_element()
                        })
                        .into_iter()
                        .chain(
                            [card_button_as(palette, "boost-done", "Done", Look::Primary)
                                .when(zaps == 0, |done| done.col_span_full())
                                .on_click(cx.listener(|shell, _, _, cx| shell.stop_zap(cx)))
                                .into_any_element()],
                        )
                        .collect(),
                ),
                (false, None) => (
                    site,
                    "A new Boost. Zap what you don't want to see, or style it with your own CSS."
                        .into(),
                    vec![edit.into_any_element(), zap.into_any_element()],
                ),
                (false, Some(boost)) => (
                    site,
                    match boost.on {
                        true => boost.summary.describe(),
                        false => format!("{} Off on this site.", boost.summary.describe()),
                    },
                    vec![edit.into_any_element(), zap.into_any_element()],
                ),
            };
        let close = card_close(palette, "boost-close").on_click(cx.listener(|shell, _, _, cx| {
            shell.close_boost_card(cx);
        }));
        let listener = card_listener("boost card", &self.boost_card_drawn, tab);
        Some(
            self.plate("boost-card")
                .children(listener)
                .child(
                    div()
                        .pr(px(BESIDE_CLOSE))
                        .text_color(palette.text(TITLE))
                        .font_weight(FontWeight::MEDIUM)
                        .child(title),
                )
                .child(div().text_color(palette.on_overlay(DETAIL)).child(detail))
                .children(arranged)
                .child(
                    div()
                        .mt(px(BUTTONS_TOP))
                        .grid()
                        .grid_cols(2)
                        .gap(px(BUTTON_GAP))
                        .children(buttons)
                        .children(second),
                )
                .child(close),
        )
    }
}

#[cfg(test)]
mod tests;
