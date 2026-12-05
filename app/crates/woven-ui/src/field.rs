use std::rc::Rc;
use std::sync::Arc;

use gpui::{
    App, Context, Entity, FocusHandle, Focusable, FontWeight, Hsla, KeyDownEvent, PathBuilder,
    Render, SharedString, Window, canvas, div, point, prelude::*, px, rgba,
};
use woven_text_input::{Colors, TextInput};

use crate::cell::{line, monogram};
use crate::glass;
use crate::icon::{Icon, icon};
use crate::layout::Rect;
use crate::model::{self, SurfaceStyle, TabInfo, Tier};
use crate::tokens::{Theme, radius, size, space, text};
use crate::view::theme_of;

pub const CHIPS: usize = 6;
pub const MENU_WIDTH: f32 = 240.;
pub const SUGGESTIONS: usize = 6;
pub const TREFOIL: f32 = 34.;
pub const TREFOIL_GAP: f32 = 46.;
pub const SEND: f32 = 30.;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FieldMode {
    #[default]
    Search,
    Ask,
}

impl FieldMode {
    pub const ALL: [FieldMode; 2] = [FieldMode::Search, FieldMode::Ask];

    pub fn toggled(self) -> FieldMode {
        match self {
            FieldMode::Search => FieldMode::Ask,
            FieldMode::Ask => FieldMode::Search,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            FieldMode::Search => "Search",
            FieldMode::Ask => "Ask",
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            FieldMode::Search => Icon::Search,
            FieldMode::Ask => Icon::Ask,
        }
    }

    pub fn placeholder(self) -> &'static str {
        match self {
            FieldMode::Search => "Search or enter address…",
            FieldMode::Ask => "Ask an agent to do something",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Placement {
    NewTab,
    EmptySpace,
    Address,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldAnchor {
    Center,
    Top,
}

impl Placement {
    pub fn anchor(self) -> FieldAnchor {
        match self {
            Placement::NewTab | Placement::EmptySpace => FieldAnchor::Center,
            Placement::Address => FieldAnchor::Top,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Suggestion {
    pub title: Arc<str>,
    pub url: Arc<str>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ModelChoice {
    pub provider: Arc<str>,
    pub id: Arc<str>,
    pub label: Arc<str>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Effort {
    Low,
    #[default]
    Medium,
    High,
}

impl Effort {
    pub const ALL: [Effort; 3] = [Effort::Low, Effort::Medium, Effort::High];

    pub fn label(self) -> &'static str {
        match self {
            Effort::Low => "Low effort",
            Effort::Medium => "Medium effort",
            Effort::High => "High effort",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pill {
    Model,
    Effort,
    Tier,
}

pub const PILLS: [Pill; 3] = [Pill::Model, Pill::Effort, Pill::Tier];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Composer {
    pub model: usize,
    pub effort: Effort,
    pub tier: Tier,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Submit {
    Search(String),
    Ask {
        prompt: String,
        model: ModelChoice,
        effort: Effort,
        tier: Tier,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct ComposerState {
    pub models: Vec<ModelChoice>,
    pub composer: Composer,
    pub menu: Option<Pill>,
}

impl ComposerState {
    pub fn new(models: Vec<ModelChoice>, composer: Composer) -> Self {
        let model = composer.model.min(models.len().saturating_sub(1));
        Self {
            models,
            composer: Composer { model, ..composer },
            menu: None,
        }
    }

    pub fn model(&self) -> Option<&ModelChoice> {
        self.models.get(self.composer.model)
    }

    pub fn label(&self, pill: Pill) -> String {
        match pill {
            Pill::Model => (self.model()).map_or_else(
                || "Connect a provider".into(),
                |model| model.label.to_string(),
            ),
            Pill::Effort => self.composer.effort.label().into(),
            Pill::Tier => self.composer.tier.label().into(),
        }
    }

    pub fn options(&self, pill: Pill) -> Vec<(String, String)> {
        match pill {
            Pill::Model => (self.models.iter())
                .map(|model| (model.label.to_string(), model.provider.to_string()))
                .collect(),
            Pill::Effort => (Effort::ALL.iter())
                .map(|effort| (effort.label().into(), String::new()))
                .collect(),
            Pill::Tier => (Tier::ALL.iter())
                .map(|tier| (tier.label().into(), String::new()))
                .collect(),
        }
    }

    pub fn chosen(&self, pill: Pill) -> usize {
        let effort = self.composer.effort;
        let tier = self.composer.tier;
        match pill {
            Pill::Model => self.composer.model,
            Pill::Effort => Effort::ALL.iter().position(|e| *e == effort).unwrap_or(0),
            Pill::Tier => Tier::ALL.iter().position(|t| *t == tier).unwrap_or(0),
        }
    }

    pub fn toggle(&mut self, pill: Pill) {
        if self.options(pill).is_empty() {
            self.menu = None;
            return;
        }
        self.menu = match self.menu == Some(pill) {
            true => None,
            false => Some(pill),
        };
    }

    pub fn choose(&mut self, pill: Pill, at: usize) -> bool {
        let chosen = match pill {
            Pill::Model => (at < self.models.len()).then(|| self.composer.model = at),
            Pill::Effort => (Effort::ALL.get(at)).map(|effort| self.composer.effort = *effort),
            Pill::Tier => Tier::ALL.get(at).map(|tier| self.composer.tier = *tier),
        };
        self.menu = None;
        chosen.is_some()
    }
}

pub fn submit(mode: FieldMode, typed: &str, composer: &ComposerState) -> Option<Submit> {
    let typed = typed.trim();
    if typed.is_empty() {
        return None;
    }
    match mode {
        FieldMode::Search => Some(Submit::Search(typed.into())),
        FieldMode::Ask => Some(Submit::Ask {
            prompt: typed.into(),
            model: composer.model()?.clone(),
            effort: composer.composer.effort,
            tier: composer.composer.tier,
        }),
    }
}

pub fn can_send(mode: FieldMode, typed: &str, composer: &ComposerState) -> bool {
    submit(mode, typed, composer).is_some()
}

pub fn frame(
    anchor: FieldAnchor,
    viewport_width: f32,
    viewport_height: f32,
    page_left: f32,
    pill_top: f32,
) -> Rect {
    let page = (viewport_width - page_left).max(0.);
    let width = (page - 2. * space::FIELD_PAD).clamp(0., size::FIELD_WIDTH);
    let y = match anchor {
        FieldAnchor::Top => pill_top,
        FieldAnchor::Center => ((viewport_height - size::FIELD) / 2.).max(space::TOP),
    };
    Rect {
        x: page_left + (page - width) / 2.,
        y,
        width,
        height: size::FIELD,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum FieldAction {
    Submit(Submit),
    Dismiss,
    OpenPinned(u64),
    ConnectProvider,
}

pub trait FieldHost {
    fn field(&self, action: FieldAction, cx: &mut App);
}

pub struct OneField {
    host: Rc<dyn FieldHost>,
    input: Entity<TextInput>,
    mode: FieldMode,
    placement: Placement,
    composer: ComposerState,
    pinned: Vec<TabInfo>,
    space_name: SharedString,
    suggestions: Vec<Suggestion>,
    picked: Option<usize>,
    surface: SurfaceStyle,
    focus_handle: FocusHandle,
}

fn trefoil(color: u32) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| {
            let side = f32::from(bounds.size.width);
            let k = side / 6.6;
            let centre = (side / 2., side / 2. + 0.28 * k);
            let at = |t: f32| {
                let x = t.sin() + 2. * (2. * t).sin();
                let y = t.cos() - 2. * (2. * t).cos();
                point(
                    bounds.origin.x + px(centre.0 + x * k),
                    bounds.origin.y + px(centre.1 - y * k),
                )
            };
            let steps = 144;
            let points: Vec<_> = (0..steps)
                .map(|step| at(step as f32 * std::f32::consts::TAU / steps as f32))
                .collect();
            let mut builder = PathBuilder::stroke(px(side / 11.));
            builder.add_polygon(&points, true);
            if let Ok(path) = builder.build() {
                window.paint_path(path, rgba(color));
            }
        },
    )
    .flex_none()
    .size(px(TREFOIL))
}

fn empty_header(theme: &'static Theme, space_name: SharedString) -> gpui::Div {
    div()
        .flex_none()
        .h(px(TREFOIL + TREFOIL_GAP))
        .w_full()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(8.))
        .child(trefoil(theme.ink3))
        .when(!space_name.is_empty(), |head| {
            head.child(
                div()
                    .text_size(px(text::LABEL))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgba(theme.ink3))
                    .child(space_name),
            )
        })
}

pub fn empty_canvas(
    dark: bool,
    space_name: SharedString,
    pinned: Vec<TabInfo>,
    on_open: impl Fn(FieldMode, &mut Window, &mut App) + 'static,
    on_open_pinned: impl Fn(u64, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let theme = Theme::of(dark);
    let open = Rc::new(on_open);
    let open_bar = open.clone();
    let open_ask = open;
    let open_pinned = Rc::new(on_open_pinned);
    let toggle = div()
        .flex_none()
        .flex()
        .p(px(2.))
        .gap(px(2.))
        .rounded(px(radius::PILL))
        .bg(rgba(theme.fill))
        .child(
            div()
                .id("woven-empty-mode-search")
                .h(px(size::COMPOSER - 4.))
                .px(px(space::CELL_PAD + 2.))
                .flex()
                .items_center()
                .rounded(px(radius::PILL))
                .text_size(px(text::CUE))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgba(theme.ink))
                .bg(rgba(theme.lift))
                .shadow(vec![line(theme.lift_line)])
                .child(FieldMode::Search.label()),
        )
        .child(
            div()
                .id("woven-empty-mode-ask")
                .h(px(size::COMPOSER - 4.))
                .px(px(space::CELL_PAD + 2.))
                .flex()
                .items_center()
                .rounded(px(radius::PILL))
                .text_size(px(text::CUE))
                .font_weight(FontWeight::MEDIUM)
                .text_color(rgba(theme.ink3))
                .hover(|segment| segment.text_color(rgba(theme.ink2)))
                .child(FieldMode::Ask.label())
                .on_mouse_down(gpui::MouseButton::Left, move |_, window, cx| {
                    cx.stop_propagation();
                    open_ask(FieldMode::Ask, window, cx);
                }),
        );
    let send = div()
        .flex_none()
        .size(px(SEND))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(SEND / 2.))
        .bg(rgba(theme.fill))
        .text_size(px(text::LABEL))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgba(theme.ink4))
        .child("↩");
    let chips = (!pinned.is_empty()).then(|| {
        div()
            .absolute()
            .left_0()
            .right_0()
            .top(px(size::FIELD + space::SHEET_SECTION))
            .flex()
            .flex_wrap()
            .justify_center()
            .gap(px(space::DETACHED))
            .children(pinned.into_iter().take(CHIPS).map(|tab| {
                let id = tab.id;
                let open_pinned = open_pinned.clone();
                div()
                    .id(("woven-empty-chip", tab.id))
                    .h(px(size::CELL))
                    .max_w(px(180.))
                    .px(px(space::CELL_PAD + 2.))
                    .flex()
                    .items_center()
                    .gap(px(space::CELL_GAP))
                    .rounded(px(size::CELL / 2.))
                    .bg(rgba(theme.well))
                    .shadow(vec![line(theme.well_line)])
                    .hover(|chip| chip.bg(rgba(theme.fill)))
                    .text_size(px(text::LABEL))
                    .text_color(rgba(theme.ink))
                    .child(monogram(theme, size::ICON, model::monogram(&tab.title)))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .child(SharedString::from(tab.title.to_string())),
                    )
                    .on_click(move |_, window, cx| open_pinned(id, window, cx))
            }))
    });
    div()
        .relative()
        .size_full()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .child(
            div()
                .relative()
                .w(px(size::FIELD_WIDTH))
                .max_w_full()
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .right_0()
                        .top(px(-(TREFOIL + TREFOIL_GAP)))
                        .child(empty_header(theme, space_name)),
                )
                .child(
                    div()
                        .id("woven-empty-field")
                        .w_full()
                        .h(px(size::FIELD))
                        .pl(px(space::FIELD_PAD + 2.))
                        .pr(px(space::PILL_PAD + 4.))
                        .rounded(px(radius::FIELD))
                        .bg(rgba(theme.glass_solid))
                        .shadow(glass::shadows(theme))
                        .hover(|bar| bar.bg(rgba(theme.lift)))
                        .flex()
                        .items_center()
                        .gap(px(space::PILL_GAP + 2.))
                        .child(icon(Icon::Search, size::ICON + 2., theme.ink2))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_size(px(text::FIELD))
                                .text_color(rgba(theme.ink3))
                                .child(FieldMode::Search.placeholder()),
                        )
                        .child(OneField::keycap(theme))
                        .child(toggle)
                        .child(send)
                        .on_click(move |_, window, cx| open_bar(FieldMode::Search, window, cx)),
                )
                .children(chips),
        )
}

pub(crate) fn placeholder_ink(input: &Entity<TextInput>, theme: &Theme, cx: &mut App) {
    let ink: Hsla = rgba(theme.ink3).into();
    if input.read(cx).placeholder_hsla() != ink {
        input.update(cx, |input, cx| {
            input.wear(Colors {
                placeholder: ink,
                ..input.colors()
            });
            cx.notify();
        });
    }
}

impl OneField {
    pub fn new(
        host: Rc<dyn FieldHost>,
        placement: Placement,
        composer: ComposerState,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| TextInput::new(FieldMode::Search.placeholder(), cx));
        cx.observe(&input, |_, _, cx| cx.notify()).detach();
        Self {
            host,
            input,
            mode: FieldMode::Search,
            placement,
            composer,
            pinned: Vec::new(),
            space_name: SharedString::default(),
            suggestions: Vec::new(),
            picked: None,
            surface: SurfaceStyle::default(),
            focus_handle: cx.focus_handle(),
        }
    }

    pub fn mode(&self) -> FieldMode {
        self.mode
    }

    pub fn placement(&self) -> Placement {
        self.placement
    }

    pub fn anchor(&self) -> FieldAnchor {
        self.placement.anchor()
    }

    pub fn set_suggestions(&mut self, suggestions: Vec<Suggestion>, cx: &mut Context<Self>) {
        self.suggestions = suggestions;
        self.picked = None;
        cx.notify();
    }

    pub fn can_send(&self, cx: &App) -> bool {
        can_send(self.mode, self.input.read(cx).text(), &self.composer)
    }

    pub fn composer(&self) -> &ComposerState {
        &self.composer
    }

    pub fn input(&self) -> &Entity<TextInput> {
        &self.input
    }

    pub fn set_pinned(
        &mut self,
        pinned: Vec<TabInfo>,
        surface: SurfaceStyle,
        cx: &mut Context<Self>,
    ) {
        self.pinned = pinned;
        self.surface = surface;
        cx.notify();
    }

    pub fn set_space_name(&mut self, name: SharedString, cx: &mut Context<Self>) {
        if self.space_name == name {
            return;
        }
        self.space_name = name;
        cx.notify();
    }

    pub fn set_models(&mut self, models: Vec<ModelChoice>, cx: &mut Context<Self>) {
        self.composer = ComposerState::new(models, self.composer.composer);
        cx.notify();
    }

    pub fn show(
        &mut self,
        placement: Placement,
        mode: FieldMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.placement = placement;
        self.set_mode(mode, cx);
        self.input
            .update(cx, |input, cx| input.reset("".into(), window, cx));
        let focus = self.input.focus_handle(cx);
        window.focus(&focus, cx);
    }

    pub fn set_mode(&mut self, mode: FieldMode, cx: &mut Context<Self>) {
        self.mode = mode;
        self.picked = None;
        self.composer.menu = None;
        self.input.update(cx, |input, cx| {
            input.set_placeholder(mode.placeholder().into(), cx)
        });
        cx.notify();
    }

    pub fn choose(&mut self, pill: Pill, at: usize, cx: &mut Context<Self>) {
        self.composer.choose(pill, at);
        cx.notify();
    }

    pub fn toggle_menu(&mut self, pill: Pill, cx: &mut Context<Self>) {
        if pill == Pill::Model && self.composer.models.is_empty() {
            self.composer.menu = None;
            cx.notify();
            self.host.field(FieldAction::ConnectProvider, cx);
            return;
        }
        self.composer.toggle(pill);
        cx.notify();
    }

    pub fn enter(&mut self, cx: &mut Context<Self>) {
        if self.mode == FieldMode::Search
            && self.anchor() == FieldAnchor::Top
            && let Some(suggestion) = self.picked.and_then(|at| self.suggestions.get(at))
        {
            let url = suggestion.url.to_string();
            self.host
                .field(FieldAction::Submit(Submit::Search(url)), cx);
            return;
        }
        let typed = self.input.read(cx).text().to_string();
        if let Some(submitted) = submit(self.mode, &typed, &self.composer) {
            self.host.field(FieldAction::Submit(submitted), cx);
        }
    }

    fn key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let keys = &event.keystroke;
        if self.input.read(cx).composing() {
            return;
        }
        let count = match self.mode == FieldMode::Search && self.anchor() == FieldAnchor::Top {
            true => self.suggestions.len().min(SUGGESTIONS),
            false => 0,
        };
        match keys.key.as_str() {
            "tab" if !keys.modifiers.platform && !keys.modifiers.control => {
                self.set_mode(self.mode.toggled(), cx)
            }
            "down" if count > 0 => {
                self.picked = Some(self.picked.map_or(0, |at| (at + 1) % count));
                cx.notify();
            }
            "up" if count > 0 => {
                self.picked = Some(self.picked.map_or(count - 1, |at| (at + count - 1) % count));
                cx.notify();
            }
            "enter" => self.enter(cx),
            "escape" if self.composer.menu.is_some() => {
                self.composer.menu = None;
                cx.notify();
            }
            "escape" => self.host.field(FieldAction::Dismiss, cx),
            _ => return,
        }
        cx.stop_propagation();
    }

    fn keycap(theme: &'static Theme) -> impl IntoElement {
        div()
            .flex_none()
            .h(px(size::KEYCAP))
            .px(px(7.))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(radius::KEYCAP))
            .bg(rgba(theme.fill))
            .text_size(px(text::CUE - 1.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(rgba(theme.ink3))
            .child("Tab")
    }

    fn toggle(&self, theme: &'static Theme, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        div()
            .flex_none()
            .flex()
            .p(px(2.))
            .gap(px(2.))
            .rounded(px(radius::PILL))
            .bg(rgba(theme.fill))
            .children(FieldMode::ALL.into_iter().map(|mode| {
                let picked = mode == self.mode;
                div()
                    .id(("woven-field-mode", mode as usize))
                    .h(px(size::COMPOSER - 4.))
                    .px(px(space::CELL_PAD + 2.))
                    .flex()
                    .items_center()
                    .rounded(px(radius::PILL))
                    .text_size(px(text::CUE))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(rgba(match picked {
                        true => theme.ink,
                        false => theme.ink3,
                    }))
                    .when(picked, |segment| {
                        segment
                            .bg(rgba(theme.lift))
                            .shadow(vec![line(theme.lift_line)])
                    })
                    .child(mode.label())
                    .on_click(cx.listener(move |field, _, _, cx| field.set_mode(mode, cx)))
            }))
    }

    fn composer_pills(
        &self,
        theme: &'static Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let surface = self.surface;
        div()
            .mt(px(space::DETACHED))
            .flex()
            .justify_center()
            .gap(px(space::DETACHED))
            .children(PILLS.into_iter().enumerate().map(|(at, pill)| {
                let label = self.composer.label(pill);
                let connect = pill == Pill::Model && self.composer.models.is_empty();
                #[cfg(test)]
                crate::button::BUILT.with_borrow_mut(|built| built.push(label.clone()));
                div()
                    .id(("woven-composer", at))
                    .h(px(size::COMPOSER))
                    .px(px(space::CELL_PAD + 3.))
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .rounded(px(radius::PILL))
                    .bg(glass::fill(theme, surface))
                    .shadow(glass::shadows(theme))
                    .hover(|row| row.bg(rgba(theme.lift)))
                    .text_size(px(text::CUE))
                    .text_color(rgba(match connect {
                        true => theme.ink,
                        false => theme.ink2,
                    }))
                    .when(connect, |row| row.child(icon(Icon::Plus, 11., theme.ink2)))
                    .child(label)
                    .when(!connect, |row| {
                        row.child(icon(Icon::ChevronDown, 11., theme.ink3))
                    })
                    .on_click(cx.listener(move |field, _, _, cx| field.toggle_menu(pill, cx)))
            }))
    }

    fn menu(
        &self,
        theme: &'static Theme,
        pill: Pill,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let chosen = self.composer.chosen(pill);
        div()
            .mt(px(space::DETACHED))
            .mx_auto()
            .w(px(MENU_WIDTH))
            .p(px(space::PILL_PAD))
            .flex()
            .flex_col()
            .gap(px(space::LIST_GAP))
            .rounded(px(radius::CARD))
            .bg(glass::fill(theme, self.surface))
            .shadow(glass::shadows(theme))
            .children(self.composer.options(pill).into_iter().enumerate().map(
                |(at, (label, detail))| {
                    div()
                        .id(("woven-composer-option", at))
                        .h(px(size::CELL - 4.))
                        .px(px(space::CELL_PAD))
                        .flex()
                        .items_center()
                        .gap(px(space::CELL_GAP))
                        .rounded(px(radius::CELL))
                        .when(at == chosen, |row| row.bg(rgba(theme.fill)))
                        .hover(|row| row.bg(rgba(theme.fill)))
                        .text_size(px(text::LABEL))
                        .text_color(rgba(theme.ink))
                        .child(div().flex_1().child(label))
                        .child(
                            div()
                                .text_size(px(text::CUE))
                                .text_color(rgba(theme.ink3))
                                .child(detail),
                        )
                        .on_click(cx.listener(move |field, _, _, cx| field.choose(pill, at, cx)))
                },
            ))
    }

    fn send(&self, theme: &'static Theme, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let ready = self.can_send(cx);
        #[cfg(test)]
        crate::button::BUILT.with_borrow_mut(|built| {
            built.push(format!("Send {}", if ready { "ready" } else { "dim" }))
        });
        div()
            .id("woven-field-send")
            .flex_none()
            .size(px(SEND))
            .flex()
            .items_center()
            .justify_center()
            .rounded(px(SEND / 2.))
            .text_size(px(text::LABEL))
            .font_weight(FontWeight::SEMIBOLD)
            .map(|send| match ready {
                true => send
                    .bg(rgba(theme.button))
                    .text_color(rgba(theme.button_ink))
                    .on_click(cx.listener(|field, _, _, cx| field.enter(cx))),
                false => send.bg(rgba(theme.fill)).text_color(rgba(theme.ink4)),
            })
            .child("↩")
    }

    fn suggestions(
        &self,
        theme: &'static Theme,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        div()
            .mt(px(space::DETACHED))
            .p(px(space::PILL_PAD))
            .flex()
            .flex_col()
            .gap(px(space::LIST_GAP))
            .rounded(px(radius::CARD))
            .bg(glass::fill(theme, self.surface))
            .shadow(glass::shadows(theme))
            .children(self.suggestions.iter().take(SUGGESTIONS).enumerate().map(
                |(at, suggestion)| {
                    let url = suggestion.url.to_string();
                    #[cfg(test)]
                    crate::button::BUILT
                        .with_borrow_mut(|built| built.push(suggestion.title.to_string()));
                    div()
                        .id(("woven-field-suggestion", at))
                        .h(px(size::CELL))
                        .px(px(space::CELL_PAD))
                        .flex()
                        .items_center()
                        .gap(px(space::CELL_GAP))
                        .rounded(px(radius::CELL))
                        .when(self.picked == Some(at), |row| row.bg(rgba(theme.fill)))
                        .hover(|row| row.bg(rgba(theme.fill)))
                        .text_size(px(text::LABEL))
                        .text_color(rgba(theme.ink))
                        .child(icon(Icon::Globe, size::ICON, theme.ink3))
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .child(SharedString::from(suggestion.title.to_string())),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_size(px(text::CUE))
                                .text_color(rgba(theme.ink3))
                                .child(SharedString::from(suggestion.url.to_string())),
                        )
                        .on_click(cx.listener(move |field, _, _, cx| {
                            let go = FieldAction::Submit(Submit::Search(url.clone()));
                            field.host.field(go, cx)
                        }))
                },
            ))
    }

    fn chips(&self, theme: &'static Theme, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        div()
            .mt(px(space::SHEET_SECTION))
            .flex()
            .flex_wrap()
            .justify_center()
            .gap(px(space::DETACHED))
            .children(self.pinned.iter().take(CHIPS).map(|tab| {
                let id = tab.id;
                div()
                    .id(("woven-field-chip", tab.id))
                    .h(px(size::CELL))
                    .max_w(px(180.))
                    .px(px(space::CELL_PAD + 2.))
                    .flex()
                    .items_center()
                    .gap(px(space::CELL_GAP))
                    .rounded(px(size::CELL / 2.))
                    .bg(rgba(theme.well))
                    .shadow(vec![line(theme.well_line)])
                    .hover(|chip| chip.bg(rgba(theme.fill)))
                    .text_size(px(text::LABEL))
                    .text_color(rgba(theme.ink))
                    .child(monogram(theme, size::ICON, model::monogram(&tab.title)))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .child(SharedString::from(tab.title.to_string())),
                    )
                    .on_click(cx.listener(move |field, _, _, cx| {
                        field.host.field(FieldAction::OpenPinned(id), cx)
                    }))
            }))
    }
}

impl Focusable for OneField {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.input.focus_handle(cx)
    }
}

impl Render for OneField {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = theme_of(window);
        placeholder_ink(&self.input, theme, cx);
        let bar = div()
            .rounded(px(radius::FIELD))
            .bg(rgba(theme.glass_solid))
            .shadow(glass::shadows(theme))
            .h(px(size::FIELD))
            .w_full()
            .pl(px(space::FIELD_PAD + 2.))
            .pr(px(space::PILL_PAD + 4.))
            .flex()
            .items_center()
            .gap(px(space::PILL_GAP + 2.))
            .child(icon(self.mode.icon(), size::ICON + 2., theme.ink2))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_size(px(text::FIELD))
                    .text_color(rgba(theme.ink))
                    .child(self.input.clone()),
            )
            .child(Self::keycap(theme))
            .child(self.toggle(theme, cx))
            .child(self.send(theme, cx));
        let asking = self.mode == FieldMode::Ask;
        let menu = (self
            .composer
            .menu
            .filter(|pill| asking && !self.composer.options(*pill).is_empty()))
        .map(|pill| self.menu(theme, pill, cx));
        let empty_space = self.placement == Placement::EmptySpace;
        let chips = (empty_space && !self.pinned.is_empty()).then(|| self.chips(theme, cx));
        let suggestions = (self.anchor() == FieldAnchor::Top && !self.suggestions.is_empty())
            .then(|| self.suggestions(theme, cx));
        let knot = empty_space.then(|| {
            #[cfg(test)]
            crate::button::BUILT.with_borrow_mut(|built| built.push("trefoil".into()));
            empty_header(theme, self.space_name.clone())
        });
        div()
            .id("woven-field")
            .track_focus(&self.focus_handle)
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .capture_key_down(cx.listener(Self::key_down))
            .children(knot)
            .child(bar)
            .children(suggestions)
            .when(asking, |field| field.child(self.composer_pills(theme, cx)))
            .children(menu)
            .children(chips)
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui::{TestAppContext, VisualTestContext};

    use super::*;

    fn models() -> Vec<ModelChoice> {
        vec![
            ModelChoice {
                provider: "Anthropic".into(),
                id: "claude-opus-5-5".into(),
                label: "Opus 5.5".into(),
            },
            ModelChoice {
                provider: "OpenAI".into(),
                id: "gpt-6".into(),
                label: "GPT-6".into(),
            },
        ]
    }

    #[test]
    fn tab_flips_between_search_and_ask_and_back() {
        assert_eq!(FieldMode::default(), FieldMode::Search);
        assert_eq!(FieldMode::Search.toggled(), FieldMode::Ask);
        assert_eq!(FieldMode::Ask.toggled().toggled(), FieldMode::Ask);
    }

    #[test]
    fn the_composer_picks_a_model_across_providers_never_a_provider() {
        let mut state = ComposerState::new(models(), Composer::default());
        let labels: Vec<String> = PILLS.iter().map(|pill| state.label(*pill)).collect();
        assert_eq!(labels[0], "Opus 5.5");
        assert_eq!(labels[1], "Medium effort");
        assert_eq!(labels[2], Tier::default().label());
        for label in &labels {
            assert!(!label.contains('|'), "{label} reads as a provider toggle");
        }
        let providers: Vec<String> = (state.options(Pill::Model).into_iter())
            .map(|(_, provider)| provider)
            .collect();
        assert_eq!(
            providers,
            ["Anthropic", "OpenAI"],
            "one list across providers"
        );
        state.toggle(Pill::Model);
        assert_eq!(state.menu, Some(Pill::Model));
        assert!(state.choose(Pill::Model, 1));
        assert_eq!(state.menu, None);
        assert_eq!(state.label(Pill::Model), "GPT-6");
        assert!(!state.choose(Pill::Model, 9));
        assert!(state.choose(Pill::Effort, 2));
        assert_eq!(state.composer.effort, Effort::High);
        assert!(state.choose(Pill::Tier, 0));
        assert_eq!(state.composer.tier, Tier::Look);
    }

    #[test]
    fn submitting_needs_words_and_asking_needs_a_model() {
        let state = ComposerState::new(models(), Composer::default());
        assert_eq!(submit(FieldMode::Search, "  ", &state), None);
        assert_eq!(
            submit(FieldMode::Search, " woven ", &state),
            Some(Submit::Search("woven".into()))
        );
        let Some(Submit::Ask { prompt, model, .. }) = submit(FieldMode::Ask, "book it", &state)
        else {
            panic!("asking with a model connected submits");
        };
        assert_eq!(
            (prompt.as_str(), model.label.as_ref()),
            ("book it", "Opus 5.5")
        );
        let none = ComposerState::new(Vec::new(), Composer::default());
        assert_eq!(none.label(Pill::Model), "Connect a provider");
        assert_eq!(submit(FieldMode::Ask, "book it", &none), None);
    }

    #[test]
    fn new_tab_and_empty_space_share_dead_centre_and_the_address_grows_out_of_the_pill() {
        assert_eq!(Placement::NewTab.anchor(), FieldAnchor::Center);
        assert_eq!(Placement::EmptySpace.anchor(), FieldAnchor::Center);
        assert_eq!(Placement::Address.anchor(), FieldAnchor::Top);
        let pill_top = crate::capsule::pill_top(48.);
        let centre = frame(FieldAnchor::Center, 1400., 900., 56., pill_top);
        let top = frame(FieldAnchor::Top, 1400., 900., 56., pill_top);
        assert_eq!(
            centre.y + centre.height / 2.,
            450.,
            "dead centre of the window"
        );
        assert_eq!(top.y, pill_top, "it opens where the pill was");
        assert_eq!((top.width, top.height), (centre.width, centre.height));
        assert_eq!(top.x, centre.x);
        assert!(((top.x - 56.) - (1400. - top.right())).abs() < 0.01);
        let new_tab = frame(Placement::NewTab.anchor(), 1400., 900., 56., pill_top);
        let empty = frame(Placement::EmptySpace.anchor(), 1400., 900., 56., pill_top);
        assert_eq!(
            new_tab, empty,
            "never jumps between New Tab and Empty Space"
        );
        let narrow = frame(FieldAnchor::Top, 500., 900., 56., pill_top);
        assert!(narrow.right() <= 500. - space::FIELD_PAD + 0.01);
    }

    #[test]
    fn send_stays_dim_until_there_is_something_to_send() {
        let state = ComposerState::new(models(), Composer::default());
        assert!(!can_send(FieldMode::Search, "", &state));
        assert!(!can_send(FieldMode::Search, "   ", &state));
        assert!(can_send(FieldMode::Search, "woven", &state));
        let none = ComposerState::new(Vec::new(), Composer::default());
        assert!(!can_send(FieldMode::Ask, "book it", &none));
    }

    #[derive(Default)]
    struct Recorder {
        actions: RefCell<Vec<FieldAction>>,
    }

    impl FieldHost for Recorder {
        fn field(&self, action: FieldAction, _: &mut App) {
            self.actions.borrow_mut().push(action);
        }
    }

    fn open(
        placement: Placement,
        cx: &mut TestAppContext,
    ) -> (Entity<OneField>, Rc<Recorder>, &mut VisualTestContext) {
        cx.update(woven_text_input::bind_keys);
        let host = Rc::new(Recorder::default());
        let field_host: Rc<dyn FieldHost> = host.clone();
        let (field, cx) = cx.add_window_view(|_, cx| {
            OneField::new(
                field_host,
                placement,
                ComposerState::new(models(), Composer::default()),
                cx,
            )
        });
        field.update_in(cx, |field, window, cx| {
            field.show(placement, FieldMode::Search, window, cx)
        });
        cx.run_until_parked();
        (field, host, cx)
    }

    fn drawn(label: &str, view: &Entity<OneField>, cx: &mut VisualTestContext) -> bool {
        crate::button::BUILT.take();
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        crate::button::BUILT
            .take()
            .iter()
            .any(|built| built == label)
    }

    #[gpui::test]
    fn typing_then_enter_searches_and_escape_dismisses(cx: &mut TestAppContext) {
        let (field, host, cx) = open(Placement::Address, cx);
        cx.simulate_input("rust gpui");
        cx.simulate_keystrokes("enter");
        cx.simulate_keystrokes("escape");
        assert_eq!(
            *host.actions.borrow(),
            [
                FieldAction::Submit(Submit::Search("rust gpui".into())),
                FieldAction::Dismiss
            ]
        );
        assert!(!drawn("Opus 5.5", &field, cx), "search shows no composer");
    }

    #[gpui::test]
    fn tab_turns_the_field_to_ask_with_detached_composer_pills(cx: &mut TestAppContext) {
        let (field, host, cx) = open(Placement::EmptySpace, cx);
        cx.simulate_input("find me a train");
        cx.simulate_keystrokes("tab");
        assert_eq!(field.read_with(cx, |field, _| field.mode()), FieldMode::Ask);
        assert!(drawn("Opus 5.5", &field, cx) && drawn("Medium effort", &field, cx));
        assert_eq!(
            field.read_with(cx, |field, cx| field.input().read(cx).text().to_string()),
            "find me a train",
            "switching mode keeps what you typed"
        );
        field.update(cx, |field, cx| field.choose(Pill::Effort, 2, cx));
        cx.simulate_keystrokes("enter");
        let actions = host.actions.borrow();
        let Some(FieldAction::Submit(Submit::Ask { prompt, effort, .. })) = actions.first() else {
            panic!("no ask went out: {actions:?}");
        };
        assert_eq!(
            (prompt.as_str(), *effort),
            ("find me a train", Effort::High)
        );
    }

    #[gpui::test]
    fn japanese_ime_composition_is_never_cut_short_by_enter(cx: &mut TestAppContext) {
        let (field, host, cx) = open(Placement::Address, cx);
        field.update_in(cx, |field, window, cx| {
            field.input().update(cx, |input, cx| {
                use gpui::EntityInputHandler;
                input.replace_and_mark_text_in_range(None, "にほんご", None, window, cx);
            })
        });
        cx.run_until_parked();
        cx.simulate_keystrokes("enter");
        assert!(
            host.actions.borrow().is_empty(),
            "enter committed the IME, not the field"
        );
    }

    #[gpui::test]
    fn empty_space_hangs_the_knot_and_send_lights_up_when_typed(cx: &mut TestAppContext) {
        let (field, _, cx) = open(Placement::EmptySpace, cx);
        assert!(drawn("trefoil", &field, cx));
        assert!(drawn("Send dim", &field, cx));
        cx.simulate_input("woven");
        assert!(drawn("Send ready", &field, cx));
        field.update_in(cx, |field, window, cx| {
            field.show(Placement::NewTab, FieldMode::Search, window, cx)
        });
        assert!(
            !drawn("trefoil", &field, cx),
            "New Tab keeps the field alone"
        );
        assert!(
            drawn("Send dim", &field, cx),
            "showing again clears the input"
        );
    }

    #[gpui::test]
    fn suggestions_hang_under_the_address_field_only(cx: &mut TestAppContext) {
        let (field, _, cx) = open(Placement::Address, cx);
        let suggestions = vec![Suggestion {
            title: "woven".into(),
            url: "https://github.com/tielemans-dev/woven".into(),
        }];
        field.update(cx, |field, cx| field.set_suggestions(suggestions, cx));
        assert!(drawn("woven", &field, cx));
        field.update_in(cx, |field, window, cx| {
            field.show(Placement::NewTab, FieldMode::Search, window, cx)
        });
        assert!(!drawn("woven", &field, cx));
    }

    #[gpui::test]
    fn clicking_connect_provider_with_no_models_asks_host_instead_of_opening_empty_menu(
        cx: &mut TestAppContext,
    ) {
        let (field, host, cx) = open(Placement::EmptySpace, cx);
        field.update(cx, |field, cx| {
            field.set_models(Vec::new(), cx);
            field.set_mode(FieldMode::Ask, cx);
            field.toggle_menu(Pill::Model, cx);
        });
        assert_eq!(field.read_with(cx, |field, _| field.composer().menu), None);
        assert_eq!(*host.actions.borrow(), [FieldAction::ConnectProvider]);
    }

    #[gpui::test]
    fn down_and_up_arrows_pick_suggestions_before_enter(cx: &mut TestAppContext) {
        let (field, host, cx) = open(Placement::Address, cx);
        field.update(cx, |field, cx| {
            field.set_suggestions(
                vec![
                    Suggestion {
                        title: "First".into(),
                        url: "https://first.example".into(),
                    },
                    Suggestion {
                        title: "Second".into(),
                        url: "https://second.example".into(),
                    },
                ],
                cx,
            );
        });
        cx.simulate_keystrokes("down down enter");
        assert_eq!(
            *host.actions.borrow(),
            [FieldAction::Submit(Submit::Search(
                "https://second.example".into()
            ))]
        );
    }
}
