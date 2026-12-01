use std::rc::Rc;

use gpui::{App, Context, Entity, Window, div, prelude::*, px};

use super::Step;
use super::card::Inks;
use crate::palette::Tone;
use crate::shell::Shell;
use crate::text_input::{Colors, TextInput};
use crate::theme::Theme;
use crate::theme_picker::{self, Also, Changed, Form, ThemePicker};
use crate::tokens::shell::onboarding::card as t;

pub(super) const FORM: Form = Form {
    padding: 0.,
    head: t::SPACE_EDITOR[1],
    pad_gap: t::SPACE_PAD[0],
    pad_height: t::SPACE_PAD[1],
    bars_gap: t::SPACE_PAD[2],
    bar_gap: t::SPACE_PAD[3],
    dots: t::SPACE_DOTS,
    note: false,
    glass: true,
};

const HOME: &str = "Home";

fn kept_name(typed: &str) -> String {
    let typed: String = typed.trim().chars().take(t::SPACE_NAME as usize).collect();
    if typed.is_empty() { HOME.into() } else { typed }
}

pub(in crate::shell) struct SpaceEditor {
    pub(super) space: u64,
    pub(super) name: Entity<TextInput>,
    pub(super) picker: Entity<ThemePicker>,
    light: bool,
    started: bool,
    picked: bool,
}

struct InCard;

impl theme_picker::Host for InCard {
    fn show(&self, _: u64, _: f32, _: f32, _: &[(f32, f32, f32)]) {}
    fn hide(&self) {}
    fn detent(&self) {}
}

fn started_look() -> Option<Theme> {
    let [palette, intensity, _, grain] = t::SPACE_START;
    let made = theme_picker::palette_theme(palette as usize, None)?;
    Some(Theme {
        intensity,
        grain,
        ..made
    })
}

impl Shell {
    fn space_editor_form(&self) -> Form {
        FORM.with_glass(self.blurred)
    }

    pub(super) fn space_editor(&mut self, light: bool, window: &Window, cx: &mut Context<Self>) {
        let tone = if light { Tone::Light } else { Tone::Dark };
        if let Some(editor) = self.onboarding.as_mut().and_then(|o| o.space.as_mut()) {
            if editor.light != light {
                editor.light = light;
                (editor.picker).update(cx, |picker, cx| picker.retone(tone, cx));
            }
            let (space, unpicked) = (editor.space, editor.started && !editor.picked);
            if unpicked && self.theme_preview.is_none_or(|(each, _)| each != space) {
                self.space_show_started(space, cx);
            }
            return;
        }
        let Some(entry) = self.spaces.first() else {
            return;
        };
        let space = entry.id;
        let name_text: gpui::SharedString = match self.spaces.len() > 1 {
            true => entry.name.clone().into(),
            false => HOME.into(),
        };
        let dark = self.tone_of(space) == Tone::Dark;
        let had = (entry.theme.map(|theme| theme.shown(dark)))
            .or_else(|| entry.color.map(Theme::of_color));
        let started = had.is_none();
        let theme = had.or_else(started_look);
        let glass = match started {
            true => t::SPACE_START[2],
            false => self.glass_of(space),
        };
        let Some(rest) = self.onboarding.as_ref().map(|o| o.focus.clone()) else {
            return;
        };
        let shell = cx.weak_entity();
        let changed: Changed = Rc::new(move |theme, done, cx| {
            let shell = shell.clone();
            cx.defer(move |cx| {
                (shell.update(cx, |shell, cx| {
                    shell.space_picked(done);
                    shell.theme_changed(space, theme, done, cx)
                }))
                .ok();
            });
        });
        let (glassed, cleared) = (cx.weak_entity(), cx.weak_entity());
        let also = Also {
            transparency: glass,
            glassed: Rc::new(move |value, done, cx| {
                let glassed = glassed.clone();
                cx.defer(move |cx| {
                    (glassed.update(cx, |shell, cx| {
                        shell.space_picked(done);
                        shell.glass_changed(space, value, done, cx)
                    }))
                    .ok();
                });
            }),
            cleared: Rc::new(move |cx| {
                let cleared = cleared.clone();
                cx.defer(move |cx| {
                    (cleared.update(cx, |shell, cx| {
                        shell.space_picked(true);
                        shell.remove_space_theme(space, cx)
                    }))
                    .ok();
                });
            }),
        };
        let picker = theme_picker::inline(
            Rc::new(InCard),
            self.space_editor_form(),
            tone,
            space,
            theme,
            also,
            changed,
            rest,
            cx,
        );
        let ink = Inks::of(light);
        let name = cx.new(|cx| {
            TextInput::new(HOME, cx)
                .follows(move |_: &App| Colors::placeholder(gpui::Hsla::from(ink.text(t::TEXT_3))))
                .spoken("Space name")
        });
        let caret = name_text.len();
        name.update(cx, |input, cx| input.set_text(name_text, caret, window, cx));
        if started {
            self.space_show_started(space, cx);
        }
        cx.observe(&picker, |_, _, cx| cx.notify()).detach();
        if let Some(onboarding) = self.onboarding.as_mut() {
            onboarding.space = Some(SpaceEditor {
                space,
                name,
                picker,
                light,
                started,
                picked: false,
            });
        }
    }

    pub(super) fn space_controls(&self, inks: Inks) -> gpui::Div {
        let Some(editor) = self.onboarding.as_ref().and_then(|o| o.space.as_ref()) else {
            return div();
        };
        let [_, head] = t::SPACE_EDITOR;
        let [radius, size, inset, gap] = t::SPACE_FIELD;
        let segments = 3. * crate::tokens::theme_panel::SEGMENT_WIDTH
            + 2. * crate::tokens::theme_panel::SEGMENT_INSET;
        let field = div()
            .id("onboarding-space-name")
            .absolute()
            .left_0()
            .top_0()
            .w(px(theme_picker::WIDTH - segments - gap))
            .h(px(head))
            .px(px(inset))
            .flex()
            .items_center()
            .rounded(px(radius))
            .bg(inks.field())
            .text_size(px(size))
            .text_color(inks.text(1.))
            .child(editor.name.clone())
            .relative()
            .children(self.place(Step::Space, "name"));
        div()
            .relative()
            .w(px(theme_picker::WIDTH))
            .h(px(self.space_editor_form().height()))
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .child(editor.picker.clone())
                    .children(self.place(Step::Space, "editor")),
            )
            .child(field)
    }

    pub(super) fn space_picture(&self, cx: &App) -> Option<gpui::Div> {
        let editor = self.onboarding.as_ref()?.space.as_ref()?;
        let name = kept_name(editor.name.read(cx).text());
        let piece = self.sidebar_piece(editor.space, name.into());
        Some(piece.children(self.place(Step::Space, "piece")))
    }

    pub(super) fn space_keep(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = self.onboarding.as_ref().and_then(|o| o.space.as_ref()) else {
            return;
        };
        let space = editor.space;
        let name = kept_name(&editor.name.read(cx).committed());
        let kept = self.spaces.iter().find(|each| each.id == space);
        if kept.is_some_and(|kept| kept.name != name) {
            log!("browser: onboarding space named");
            self.browser.rename_space(space, &name, cx);
        }
        self.space_leave(cx);
    }

    pub(super) fn space_leave(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = self.onboarding.as_ref().and_then(|o| o.space.as_ref()) else {
            return;
        };
        if !editor.started || editor.picked {
            return;
        }
        let space = editor.space;
        if self.theme_preview.is_some_and(|(each, _)| each == space) {
            self.theme_preview = None;
        }
        if self.glass_preview.is_some_and(|(each, _)| each == space) {
            self.glass_preview = None;
        }
        cx.notify();
    }

    fn space_show_started(&mut self, space: u64, cx: &mut Context<Self>) {
        if let Some(theme) = started_look() {
            self.theme_changed(space, theme, false, cx);
        }
        if self.blurred {
            self.glass_changed(space, t::SPACE_START[2], false, cx);
        }
    }

    fn space_picked(&mut self, done: bool) {
        if let Some(editor) = self.onboarding.as_mut().and_then(|o| o.space.as_mut()) {
            editor.picked |= done;
        }
    }

    pub(super) fn space_palette_by(&mut self, by: isize, cx: &mut Context<Self>) {
        if let Some(editor) = self.onboarding.as_ref().and_then(|o| o.space.as_ref()) {
            (editor.picker.clone()).update(cx, |picker, cx| picker.palette_by(by, cx));
        }
    }

    pub fn onboarding_pick_palette(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(editor) = self.onboarding.as_ref().and_then(|o| o.space.as_ref()) {
            (editor.picker.clone()).update(cx, |picker, cx| {
                picker.palette(index, cx);
            });
        }
    }
}
