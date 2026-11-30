use std::cell::Cell;
use std::rc::Rc;

use gpui::{
    AnyElement, App, Bounds, ClickEvent, Div, Hsla, InteractiveElement, IntoElement, ParentElement,
    Pixels, Role, SharedString, Stateful, StatefulInteractiveElement, Styled, Window, canvas, div,
    prelude::FluentBuilder, px, svg,
};

use crate::agents::tier::Tier;
use crate::shell::{MakerMark, MenuEntry};
use crate::tokens::command_bar::{
    CHIP_RADIUS, CHOICES_GAP, CHOICES_HEIGHT, CHOICES_LEFT, CHOICES_RIGHT, CHOICES_UNDER,
    MODEL_GAP, MODEL_LEFT, MODEL_MARK, START_ARROW, START_SIZE, START_SPACE, TRIGGER_CHEVRON,
    TRIGGER_GAP, TRIGGER_HEIGHT, TRIGGER_LINE, TRIGGER_TEXT, TRIGGER_X,
};

pub const NEVER_GETS: &str =
    "A thread never gets passwords or cookies, and sees your open tabs only as titles and sites.";

#[derive(Clone, Copy, Debug)]
pub struct Form {
    pub height: f32,
    pub under: f32,
    pub left: f32,
    pub right: f32,
    pub gap: f32,
    pub level_x: f32,
    pub text: f32,
    pub line: f32,
    pub mark: bool,
    pub model_dim: bool,
    pub round: f32,
    pub arrow: f32,
    pub square: f32,
    pub square_radius: f32,
    pub round_space: f32,
    pub model_word: bool,
}

impl Form {
    pub const BAR: Form = Form {
        height: CHOICES_HEIGHT,
        under: CHOICES_UNDER,
        left: CHOICES_LEFT,
        right: CHOICES_RIGHT,
        gap: CHOICES_GAP,
        level_x: TRIGGER_X,
        text: TRIGGER_TEXT,
        line: TRIGGER_LINE,
        mark: true,
        model_dim: false,
        round: START_SIZE,
        arrow: START_ARROW,
        square: 0.,
        square_radius: 0.,
        round_space: START_SPACE,
        model_word: false,
    };
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Round {
    Go { ready: bool },
    Stop,
}

#[derive(Clone, Copy)]
pub struct Inks {
    pub light: bool,
    pub text: Hsla,
    pub dim: Hsla,
    pub plate: Hsla,
    pub primary: Hsla,
    pub on_primary: Hsla,
}

pub type Click = Box<dyn Fn(&ClickEvent, &mut Window, &mut App) + 'static>;

pub struct Trigger {
    pub id: &'static str,
    pub at: Rc<Cell<Option<Bounds<Pixels>>>>,
    pub click: Option<Click>,
}

pub struct Row {
    pub form: Form,
    pub inks: Inks,
    pub a11y: bool,
    pub plus: Option<Stateful<Div>>,
    pub added: Vec<Added>,
    pub level: (Tier, Trigger),
    pub model: Option<(Option<MakerMark>, SharedString, SharedString, Trigger)>,
    pub model_least: f32,
    pub effort: Option<(SharedString, Trigger)>,
    pub held: Vec<AnyElement>,
    pub open: Option<&'static str>,
    pub round: (&'static str, SharedString, Round, Click),
    pub round_at: Option<Box<dyn Fn(Bounds<Pixels>) + 'static>>,
}

pub struct Added {
    pub said: SharedString,
    pub trigger: Trigger,
    pub gives_way: bool,
}

pub fn plus_look(dim: Hsla, plate: Hsla, glyph: f32, drop: f32, a11y: bool) -> crate::plus::Look {
    crate::plus::Look {
        side: TRIGGER_HEIGHT,
        radius: CHIP_RADIUS,
        glyph,
        ink: dim,
        open: plate,
        off: crate::tokens::command_bar::PLUS_OFF,
        drop,
        a11y,
    }
}

pub fn row(row: Row) -> gpui::Div {
    let Row {
        form,
        inks,
        a11y,
        plus,
        added,
        level: (tier, level),
        model,
        model_least,
        effort,
        held,
        open,
        round: (round_id, round_said, round, go),
        round_at,
    } = row;
    let words = |said: SharedString, color: Hsla| {
        div()
            .flex_none()
            .text_size(px(form.text))
            .line_height(px(form.line))
            .text_color(color)
            .child(said)
    };
    let trigger = |trigger: Trigger| {
        let Trigger { id, at, click } = trigger;
        let opens = click.is_some();
        div()
            .id(id)
            .relative()
            .h(px(TRIGGER_HEIGHT))
            .flex_none()
            .flex()
            .items_center()
            .rounded(px(CHIP_RADIUS))
            .when(open == Some(id), |shown| shown.bg(inks.plate))
            .child(drawn_at(id, at))
            .when_some(click, |trigger, click| trigger.on_click(click))
            .when(!opens, |trigger| trigger.cursor_default())
    };
    let added = added.into_iter().map(|added| {
        let Added {
            said,
            trigger: at,
            gives_way,
        } = added;
        trigger(at)
            .when(a11y, |added| {
                added.role(Role::Button).aria_label(said.clone())
            })
            .when(gives_way, |added| added.flex_shrink(1.).min_w_0())
            .px(px(TRIGGER_X))
            .gap(px(TRIGGER_GAP))
            .child(words(said, inks.text).when(gives_way, |words| {
                words.flex_shrink(1.).min_w_0().truncate()
            }))
            .child(glyph("icons/chevron-down.svg", TRIGGER_CHEVRON, inks.dim))
    });
    let level_said: SharedString = tier.label().into();
    let level = trigger(level)
        .when(a11y, |level| {
            level.role(Role::Button).aria_label(level_said.clone())
        })
        .px(px(form.level_x))
        .gap(px(TRIGGER_GAP))
        .child(words(level_said, inks.text))
        .child(glyph("icons/chevron-down.svg", TRIGGER_CHEVRON, inks.text));
    let model_ink = if form.model_dim { inks.dim } else { inks.text };
    let model = model.map(|(mark, said, word, model)| {
        let mark = mark.filter(|_| form.mark);
        let drawn = if form.model_word { word } else { said.clone() };
        let opens = model.click.is_some();
        let fewer = drawn != said;
        let left = if mark.is_some() {
            MODEL_LEFT
        } else {
            form.level_x
        };
        let least = left
            + form.level_x
            + model_least
            + mark.map_or(0., |_| MODEL_MARK + MODEL_GAP)
            + if opens {
                TRIGGER_GAP + TRIGGER_CHEVRON
            } else {
                0.
            };
        trigger(model)
            .when(a11y && opens, |model| {
                model.role(Role::Button).aria_label(said.clone())
            })
            .when(a11y && !opens && fewer, |model| {
                model.role(Role::Label).aria_label(said.clone())
            })
            .pl(px(left))
            .pr(px(form.level_x))
            .gap(px(TRIGGER_GAP))
            .ml_auto()
            .when(form.model_word, |model| {
                model.flex_shrink(1.).min_w(px(least))
            })
            .children(mark.map(|mark| {
                div().flex_none().mr(px(MODEL_GAP - TRIGGER_GAP)).child(
                    svg()
                        .path(mark.path)
                        .size(px(mark.size))
                        .m(px((MODEL_MARK - mark.size) / 2.))
                        .flex_none()
                        .text_color(mark.ink(inks.light)),
                )
            }))
            .child(words(drawn, model_ink).when(form.model_word, |words| {
                words.flex_shrink(1.).min_w(px(model_least)).truncate()
            }))
            .when(opens, |model| {
                model.child(glyph("icons/chevron-down.svg", TRIGGER_CHEVRON, inks.dim))
            })
    });
    let effort = effort.map(|(said, effort)| {
        trigger(effort)
            .when(a11y, |effort| {
                effort.role(Role::Button).aria_label(said.clone())
            })
            .px(px(TRIGGER_X))
            .gap(px(TRIGGER_GAP))
            .child(words(said, inks.dim))
            .child(glyph("icons/chevron-down.svg", TRIGGER_CHEVRON, inks.dim))
    });
    let round = round_button(
        form,
        inks,
        a11y,
        (round_id, round_said, round, go),
        round_at,
    )
    .ml(px(form.round_space));
    div()
        .h(px(form.height))
        .flex_none()
        .flex()
        .items_center()
        .pb(px(form.under))
        .pl(px(form.left))
        .pr(px(form.right))
        .gap(px(form.gap))
        .children(plus)
        .children(added)
        .child(level)
        .children(held)
        .when(model.is_none(), |row| row.child(div().flex_1()))
        .children(model)
        .children(effort)
        .child(round)
}

pub fn round_button(
    form: Form,
    inks: Inks,
    a11y: bool,
    (id, said, round, go): (&'static str, SharedString, Round, Click),
    at: Option<Box<dyn Fn(Bounds<Pixels>) + 'static>>,
) -> Stateful<Div> {
    let (fill, ink) = match round {
        Round::Go { ready: true } => (inks.primary, inks.on_primary),
        Round::Go { ready: false } => (inks.plate, inks.dim),
        Round::Stop => (gpui::transparent_black(), inks.text),
    };
    let face = match round {
        Round::Stop => div()
            .size(px(form.square))
            .rounded(px(form.square_radius))
            .bg(ink)
            .into_any_element(),
        Round::Go { .. } => glyph("icons/arrow-up.svg", form.arrow, ink),
    };
    div()
        .id(id)
        .when(a11y, |round| round.role(Role::Button).aria_label(said))
        .relative()
        .size(px(form.round))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .bg(fill)
        .when(round == Round::Stop, |stop| {
            stop.hover(move |stop| stop.bg(ink.opacity(crate::tokens::button::ICON_HOVERED)))
        })
        .on_click(go)
        .child(face)
        .when_some(at, |round, told| {
            round.child(
                canvas(move |bounds, _, _| told(bounds), |_, _, _, _| {})
                    .absolute()
                    .size_full(),
            )
        })
}

pub fn level_entries(current: Tier) -> Vec<MenuEntry> {
    let mut items: Vec<MenuEntry> = (Tier::ALL.into_iter())
        .map(|tier| MenuEntry {
            checked: tier == current,
            ..MenuEntry::named(tier.label(), true)
        })
        .collect();
    items.push(MenuEntry::line());
    items.push(MenuEntry::named(NEVER_GETS, false));
    items
}

pub fn drawn_at(id: &'static str, at: Rc<Cell<Option<Bounds<Pixels>>>>) -> impl IntoElement {
    canvas(
        move |bounds, _, _| {
            if at.get() != Some(bounds) {
                log!(
                    "browser: trigger {id} at {} {} {} {}",
                    f32::from(bounds.origin.x).round(),
                    f32::from(bounds.origin.y).round(),
                    f32::from(bounds.size.width).round(),
                    f32::from(bounds.size.height).round()
                );
            }
            at.set(Some(bounds))
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

fn glyph(path: &'static str, size: f32, color: Hsla) -> AnyElement {
    svg()
        .path(path)
        .size(px(size))
        .flex_none()
        .text_color(color)
        .into_any_element()
}

pub fn paste_chip(
    inks: Inks,
    a11y: bool,
    id: (&'static str, usize),
    chip: &crate::pastes::Chip,
    expand: Option<Click>,
    remove: Click,
) -> AnyElement {
    let crate::pastes::Chip {
        title,
        spoken,
        remove: remove_said,
        help,
        image,
        page,
    } = chip.clone();
    let icon = match (image, page) {
        (true, _) => "icons/image.svg",
        (false, true) => "icons/globe.svg",
        (false, false) => "icons/text-align-start.svg",
    };
    let opens = expand.is_some();
    let words = div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(TRIGGER_GAP))
        .min_w_0()
        .child(glyph(icon, MODEL_MARK, inks.dim))
        .child(
            div()
                .min_w_0()
                .truncate()
                .text_size(px(TRIGGER_TEXT))
                .line_height(px(TRIGGER_LINE))
                .text_color(inks.text)
                .child(title),
        )
        .when(a11y, |words| {
            let words = words.aria_label(spoken);
            match opens {
                true => words.role(Role::Button),
                false => words.role(Role::Label),
            }
            .when_some(help, |words, help| words.aria_description(help))
        })
        .when_some(expand, |words, expand| words.on_click(expand))
        .when(!opens, |words| words.cursor_default());
    let remove = div()
        .id((id.0, id.1 + 1_000_000))
        .flex_none()
        .child(glyph("icons/x.svg", TRIGGER_CHEVRON, inks.dim))
        .when(a11y, |remove| {
            remove.role(Role::Button).aria_label(remove_said)
        })
        .on_click(remove);
    div()
        .h(px(TRIGGER_HEIGHT))
        .flex_shrink(1.)
        .min_w_0()
        .flex()
        .items_center()
        .rounded(px(CHIP_RADIUS))
        .bg(inks.plate)
        .px(px(TRIGGER_X))
        .gap(px(TRIGGER_GAP))
        .child(words)
        .child(remove)
        .into_any_element()
}

pub fn paste_hint(inks: Inks, a11y: bool, hint: SharedString) -> AnyElement {
    div()
        .min_w_0()
        .truncate()
        .text_size(px(TRIGGER_TEXT))
        .line_height(px(TRIGGER_LINE))
        .text_color(inks.dim)
        .child(hint.clone())
        .id("paste-hint")
        .when(a11y, |line| line.role(Role::Label).aria_label(hint))
        .into_any_element()
}
