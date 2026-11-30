use std::cell::RefCell;
use std::rc::Rc;

use gpui::{
    App, ClickEvent, Context, Entity, Focusable, MouseButton, Pixels, Point, SharedString,
    Subscription, Window, canvas, div, point, prelude::*, px, svg,
};

use crate::settings_rows::{
    Look, detailed_row, drawn, frame, group, icon_button, named_button, named_popup, popup,
};
use crate::shell::MenuEntry;
use crate::text_input::TextInput;
use crate::tokens::settings::{
    ADD_X, BUTTON_GLYPH, BUTTONS_TOP, CONTROL_HEIGHT, CONTROL_PADDING, CONTROL_RADIUS,
    FIELD_PADDING, GROUP_GAP, ROW_X, RULE_CONDITION, RULE_GAP, RULE_SPACE, SHORT_PADDING,
};

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Condition {
    Contains,
    Is,
}

impl Condition {
    pub const ALL: [Condition; 2] = [Condition::Contains, Condition::Is];

    pub fn title(self) -> &'static str {
        match self {
            Condition::Contains => "URL contains",
            Condition::Is => "URL is equal to",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Condition::Contains => "contains",
            Condition::Is => "is",
        }
    }
}

pub const LITTLE: u64 = u64::MAX;

const OTHERWISE: &str = "Everything else opens in";

fn rule_name(index: usize, part: &str) -> SharedString {
    format!("Rule {} {part}", index + 1).into()
}

const LITTLE_KEY: &str = "Little ilo";
const LITTLE_NAME: &str = "Little Window";
const LITTLE_OFF: &str = "Little Window is off";

pub const FRONT: u64 = u64::MAX - 1;

const FRONT_KEY: &str = "front";

const MEET: &str = "meet.google.com";

const SEEDED: &str = "seeded\tmeet";

#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    pub condition: Condition,
    pub text: String,
    pub space: u64,
}

impl Rule {
    pub fn matches(&self, url: &str) -> bool {
        let text = match self.condition {
            Condition::Contains => bare(&self.text),
            Condition::Is => host_and_path(&self.text),
        };
        !text.is_empty()
            && match self.condition {
                Condition::Contains => bare(url).contains(&text),
                Condition::Is => host_and_path(url) == text,
            }
    }
}

fn bare(url: &str) -> String {
    let url = url.trim().to_lowercase();
    let rest = match url.split_once("://") {
        Some((scheme, rest)) if is_scheme(scheme) => rest,
        _ => &url,
    };
    rest.strip_prefix("www.").unwrap_or(rest).to_string()
}

fn is_scheme(text: &str) -> bool {
    let mut chars = text.chars();
    chars
        .next()
        .is_some_and(|first| first.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

fn host_and_path(url: &str) -> String {
    let rest = bare(url);
    let rest = &rest[..rest.find(['?', '#']).unwrap_or(rest.len())];
    let (host, path) = rest.split_at(rest.find('/').unwrap_or(rest.len()));
    let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
    let host = host.strip_prefix("www.").unwrap_or(host);
    format!("{host}{}", path.trim_end_matches('/'))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Rules {
    pub rules: Vec<Rule>,
    pub otherwise: u64,
}

impl Default for Rules {
    fn default() -> Rules {
        Rules {
            rules: vec![Rule::meet()],
            otherwise: LITTLE,
        }
    }
}

impl Rule {
    fn meet() -> Rule {
        Rule {
            condition: Condition::Contains,
            text: MEET.to_string(),
            space: FRONT,
        }
    }
}

impl Rules {
    pub fn route(&self, url: &str, spaces: &[u64]) -> (u64, Option<usize>) {
        self.route_with(url, spaces, true)
    }

    pub fn route_with(&self, url: &str, spaces: &[u64], little: bool) -> (u64, Option<usize>) {
        let there = |space: u64| (space == LITTLE && little) || spaces.contains(&space);
        let rule = self.rules.iter().position(|rule| {
            (rule.space == FRONT || rule.space == LITTLE || there(rule.space)) && rule.matches(url)
        });
        match rule {
            Some(index) => match self.rules[index].space {
                FRONT => (0, Some(index)),
                LITTLE if !little => (0, Some(index)),
                space => (space, Some(index)),
            },
            None => (
                if there(self.otherwise) {
                    self.otherwise
                } else {
                    0
                },
                None,
            ),
        }
    }

    pub fn preview_route(&self, url: &str, spaces: &[u64], shown: u64) -> Option<(u64, usize)> {
        match self.route(url, spaces) {
            (space, Some(rule)) if space != shown && space != LITTLE && space != 0 => {
                Some((space, rule))
            }
            _ => None,
        }
    }

    pub fn parse(text: &str, spaces: &[u64]) -> Rules {
        let space = |place: &str| match place {
            LITTLE_KEY => Some(LITTLE),
            FRONT_KEY => Some(FRONT),
            place => {
                let place = place.parse::<usize>().ok()?;
                spaces.get(place.wrapping_sub(1)).copied()
            }
        };
        let mut rules = Rules {
            rules: Vec::new(),
            ..Rules::default()
        };
        let mut seeded = false;
        for line in text.lines() {
            if line == SEEDED {
                seeded = true;
                continue;
            }
            let mut fields = line.splitn(4, '\t');
            match (fields.next(), fields.next(), fields.next(), fields.next()) {
                (Some("rule"), Some(key), Some(place), Some(text)) => {
                    let Some(condition) = Condition::ALL.into_iter().find(|c| c.key() == key)
                    else {
                        continue;
                    };
                    let space = space(place).unwrap_or(0);
                    rules.rules.push(Rule {
                        condition,
                        text: text.to_string(),
                        space,
                    });
                }
                (Some("otherwise"), Some(place), None, None) => {
                    rules.otherwise = space(place).unwrap_or(0);
                }
                _ => {}
            }
        }
        if !seeded {
            rules.rules.push(Rule::meet());
        }
        rules
    }

    pub fn to_text(&self, spaces: &[u64]) -> String {
        let place = |space: u64| match spaces.iter().position(|&each| each == space) {
            _ if space == LITTLE => LITTLE_KEY.to_string(),
            _ if space == FRONT => FRONT_KEY.to_string(),
            Some(index) => (index + 1).to_string(),
            None => "-".to_string(),
        };
        let mut text = String::new();
        for rule in &self.rules {
            let line = rule.text.replace(['\t', '\n', '\r'], " ");
            let key = rule.condition.key();
            text.push_str(&format!("rule\t{key}\t{}\t{line}\n", place(rule.space)));
        }
        if self.otherwise != LITTLE {
            text.push_str(&format!("otherwise\t{}\n", place(self.otherwise)));
        }
        text.push_str(SEEDED);
        text.push('\n');
        text
    }

    pub fn describe(&self, spaces: &[(u64, SharedString)]) -> String {
        let rules: Vec<String> = (self.rules.iter())
            .map(|rule| {
                let (condition, text) = (rule.condition.title(), &rule.text);
                format!(
                    "{condition} \"{text}\" → {}",
                    space_name(rule.space, spaces)
                )
            })
            .collect();
        let rules = if rules.is_empty() {
            "none".to_string()
        } else {
            rules.join(", ")
        };
        format!(
            "{rules}; everything else {}",
            otherwise_name(self.otherwise, spaces)
        )
    }
}

fn space_name(space: u64, spaces: &[(u64, SharedString)]) -> SharedString {
    match spaces.iter().find(|(id, _)| *id == space) {
        _ if space == LITTLE => LITTLE_NAME.into(),
        _ if space == FRONT => otherwise_name(0, spaces),
        Some((_, name)) => name.clone(),
        None => "No Space".into(),
    }
}

fn otherwise_name(space: u64, spaces: &[(u64, SharedString)]) -> SharedString {
    match spaces.iter().find(|(id, _)| *id == space) {
        _ if space == LITTLE => LITTLE_NAME.into(),
        Some((_, name)) => name.clone(),
        None => MenuEntry::label("The Space in Front"),
    }
}

pub trait Host {
    fn spaces(&self) -> Vec<(u64, SharedString)>;
    fn rules(&self) -> Rules;
    fn set_rules(&self, rules: &Rules);
    fn show_menu(
        &self,
        items: Vec<MenuEntry>,
        at: Point<Pixels>,
        light: bool,
        window: &Window,
        picked: Box<dyn FnOnce(Option<usize>, &mut App)>,
        cx: &mut App,
    );
    fn little_windows(&self) -> bool {
        true
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Popup {
    Condition(usize),
    Space(usize),
    Otherwise,
}

struct RuleDrag(usize);

struct DraggedRule(SharedString, Look);

impl Render for DraggedRule {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let look = self.1;
        div()
            .h(px(CONTROL_HEIGHT))
            .px(px(CONTROL_PADDING))
            .flex()
            .items_center()
            .rounded(px(CONTROL_RADIUS))
            .bg(look.control)
            .text_color(look.ink)
            .child(self.0.clone())
    }
}

pub struct LinkRulesView {
    host: Rc<dyn Host>,
    look: Look,
    rules: Rules,
    fields: Vec<Entity<TextInput>>,
    choosing: Option<Popup>,
    popup_texts: Rc<RefCell<Vec<(Popup, Point<Pixels>)>>>,
    focus: Option<usize>,
    drawn: Option<String>,
    drawn_at: crate::settings_rows::Drawn,
    removed: Vec<(usize, Rule)>,
    _typed: Vec<Subscription>,
}

impl LinkRulesView {
    pub fn new(host: Rc<dyn Host>, cx: &mut Context<Self>) -> LinkRulesView {
        let mut view = LinkRulesView {
            rules: host.rules(),
            host,
            look: Look::settings(true),
            fields: Vec::new(),
            choosing: None,
            popup_texts: Rc::default(),
            focus: None,
            drawn: None,
            drawn_at: Rc::default(),
            removed: Vec::new(),
            _typed: Vec::new(),
        };
        view.make_fields(cx);
        view
    }

    pub fn set_look(&mut self, look: Look, cx: &mut Context<Self>) {
        if self.look == look {
            return;
        }
        self.look = look;
        cx.notify();
    }

    fn make_fields(&mut self, cx: &mut Context<Self>) {
        self.fields = (self.rules.rules.iter().enumerate())
            .map(|(index, rule)| {
                let colors = crate::settings_rows::field_colors(cx, |rules: &Self| rules.look);
                cx.new(|cx| {
                    TextInput::new("example.com", cx)
                        .follows(colors)
                        .with_text(rule.text.clone().into())
                        .spoken(rule_name(index, "Text"))
                })
            })
            .collect();
        self._typed = (self.fields.iter())
            .map(|field| cx.observe(field, |view, field, cx| view.typed(&field, cx)))
            .collect();
    }

    fn typed(&mut self, field: &Entity<TextInput>, cx: &mut Context<Self>) {
        let Some(index) = self.fields.iter().position(|each| each == field) else {
            return;
        };
        let field = field.read(cx);
        if field.composing() || field.text() == self.rules.rules[index].text {
            return;
        }
        self.rules.rules[index].text = field.text().to_string();
        self.keep(cx);
    }

    fn keep(&mut self, cx: &mut Context<Self>) {
        self.host.set_rules(&self.rules);
        cx.notify();
    }

    pub fn add(&mut self, cx: &mut Context<Self>) {
        let rule = Rule {
            condition: Condition::Contains,
            text: String::new(),
            space: FRONT,
        };
        self.rules.rules.push(rule);
        self.make_fields(cx);
        self.focus = Some(self.rules.rules.len() - 1);
        self.keep(cx);
    }

    pub fn remove(&mut self, index: usize, cx: &mut Context<Self>) {
        if index < self.rules.rules.len() {
            let rule = self.rules.rules.remove(index);
            if !rule.text.trim().is_empty() {
                self.removed.push((index, rule));
            }
            self.make_fields(cx);
            self.keep(cx);
        }
    }

    pub fn undo(&mut self, cx: &mut Context<Self>) -> bool {
        let Some((index, rule)) = self.removed.pop() else {
            return false;
        };
        let index = index.min(self.rules.rules.len());
        self.rules.rules.insert(index, rule);
        self.make_fields(cx);
        self.keep(cx);
        true
    }

    pub fn forget_removed(&mut self) {
        self.removed.clear();
    }

    pub fn move_rule(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        let count = self.rules.rules.len();
        if from == to || from >= count || to >= count {
            return;
        }
        let rule = self.rules.rules.remove(from);
        self.rules.rules.insert(to, rule);
        let field = self.fields.remove(from);
        self.fields.insert(to, field);
        for (index, field) in self.fields.iter().enumerate() {
            field.update(cx, |field, cx| {
                field.set_spoken(Some(rule_name(index, "Text").into()), cx)
            });
        }
        self.keep(cx);
    }

    fn set_condition(&mut self, index: usize, condition: Condition, cx: &mut Context<Self>) {
        if let Some(rule) = self.rules.rules.get_mut(index) {
            rule.condition = condition;
            self.keep(cx);
        }
    }

    fn set_space(&mut self, which: Popup, space: u64, cx: &mut Context<Self>) {
        match which {
            Popup::Space(index) if index < self.rules.rules.len() => {
                self.rules.rules[index].space = space;
            }
            Popup::Otherwise => self.rules.otherwise = space,
            _ => return,
        }
        self.keep(cx);
    }

    fn choose(&mut self, which: Popup, window: &Window, cx: &mut Context<Self>) {
        let entry = |title: SharedString, on: bool| MenuEntry {
            checked: on,
            over: on,
            ..MenuEntry::named(title, true)
        };
        let spaces = self.host.spaces();
        let targets: Vec<u64> = spaces
            .iter()
            .map(|(space, _)| *space)
            .chain(self.host.little_windows().then_some(LITTLE))
            .collect();
        let items: Vec<MenuEntry> = match which {
            Popup::Condition(index) => {
                let chosen = self.rules.rules.get(index).map(|rule| rule.condition);
                (Condition::ALL.iter())
                    .map(|&condition| entry(condition.title().into(), Some(condition) == chosen))
                    .collect()
            }
            Popup::Space(index) => {
                let chosen = self.rules.rules.get(index).map_or(0, |rule| rule.space);
                std::iter::once(entry(space_name(FRONT, &spaces), chosen == FRONT))
                    .chain(
                        (targets.iter())
                            .map(|&space| entry(space_name(space, &spaces), space == chosen)),
                    )
                    .collect()
            }
            Popup::Otherwise => {
                let chosen = self.rules.otherwise;
                let front = !targets.contains(&chosen);
                std::iter::once(entry(otherwise_name(0, &spaces), front))
                    .chain(
                        (targets.iter())
                            .map(|&space| entry(otherwise_name(space, &spaces), space == chosen)),
                    )
                    .collect()
            }
        };
        let view = cx.weak_entity();
        let picked = Box::new(move |picked: Option<usize>, cx: &mut App| {
            view.update(cx, |view, cx| {
                view.choosing = None;
                match (which, picked) {
                    (Popup::Condition(index), Some(picked)) => {
                        view.set_condition(index, Condition::ALL[picked], cx)
                    }
                    (Popup::Space(_), Some(0)) => view.set_space(which, FRONT, cx),
                    (Popup::Otherwise, Some(0)) => view.set_space(which, 0, cx),
                    (Popup::Space(_) | Popup::Otherwise, Some(picked)) => {
                        view.set_space(which, targets[picked - 1], cx)
                    }
                    (_, None) => cx.notify(),
                }
            })
            .ok();
        });
        let texts = self.popup_texts.borrow();
        let Some(at) = texts
            .iter()
            .find(|&&(each, _)| each == which)
            .map(|&(_, at)| at)
        else {
            return;
        };
        drop(texts);
        self.choosing = Some(which);
        cx.notify();
        self.host
            .show_menu(items, at, self.look.light(), window, picked, cx);
    }

    fn popup(
        &self,
        which: Popup,
        label: SharedString,
        width: f32,
        a11y: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let texts = self.popup_texts.clone();
        let at = canvas(
            |_, _, _| {},
            move |bounds, _, _, _| {
                let text = point(bounds.origin.x + px(CONTROL_PADDING), bounds.origin.y);
                let mut texts = texts.borrow_mut();
                texts.retain(|&(each, _)| each != which);
                texts.push((which, text));
            },
        )
        .absolute()
        .inset_0();
        let name = match which {
            Popup::Condition(index) => format!("link condition {index}"),
            Popup::Space(index) => format!("link space {index}"),
            Popup::Otherwise => "link otherwise".into(),
        };
        let spoken = match which {
            Popup::Condition(index) => rule_name(index, "Condition"),
            Popup::Space(index) => rule_name(index, "Space"),
            Popup::Otherwise => OTHERWISE.into(),
        };
        popup(
            &self.look,
            label.clone(),
            width,
            self.choosing == Some(which),
        )
        .relative()
        .id(SharedString::from(name.clone()))
        .when(a11y, |control| named_popup(control, spoken, label))
        .child(at)
        .child(drawn(name, self.drawn_at.clone()))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |view, _, window, cx| {
                cx.stop_propagation();
                view.choose(which, window, cx)
            }),
        )
        .on_click(cx.listener(move |view, event: &ClickEvent, window, cx| {
            if event.is_keyboard() {
                view.choose(which, window, cx)
            }
        }))
    }

    fn rule_row(
        &self,
        index: usize,
        rule: &Rule,
        spaces: &[(u64, SharedString)],
        a11y: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let look = self.look;
        let condition = self.popup(
            Popup::Condition(index),
            rule.condition.title().into(),
            RULE_CONDITION,
            a11y,
            cx,
        );
        let field = div()
            .flex_1()
            .min_w_0()
            .h(px(CONTROL_HEIGHT))
            .px(px(FIELD_PADDING))
            .flex()
            .items_center()
            .rounded(px(CONTROL_RADIUS))
            .bg(look.control)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(self.fields[index].clone());
        let name = match rule.space == LITTLE && !self.host.little_windows() {
            true => LITTLE_OFF.into(),
            false => space_name(rule.space, spaces),
        };
        let space = self.popup(Popup::Space(index), name, RULE_SPACE, a11y, cx);
        let remove = icon_button(&look, ("remove-link-rule", index), "icons/trash.svg")
            .when(a11y, |remove| {
                named_button(remove, format!("Remove Rule {}", index + 1))
            })
            .relative()
            .child(drawn(format!("link remove {index}"), self.drawn_at.clone()))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_click(cx.listener(move |view, _, _, cx| view.remove(index, cx)));
        let label: SharedString = format!("{} {}", rule.condition.title(), rule.text).into();
        let row = div()
            .id(("link-rule", index))
            .px(px(ROW_X))
            .py(px(SHORT_PADDING))
            .flex()
            .items_center()
            .gap(px(RULE_GAP))
            .on_drag(RuleDrag(index), move |_, _, _, cx| {
                cx.new(|_| DraggedRule(label.clone(), look))
            })
            .drag_over::<RuleDrag>(move |style, _, _, _| style.bg(look.control))
            .on_drop(
                cx.listener(move |view, drag: &RuleDrag, _, cx| view.move_rule(drag.0, index, cx)),
            )
            .child(condition)
            .child(field)
            .child(
                div()
                    .relative()
                    .child(
                        svg()
                            .path("icons/arrow-right.svg")
                            .size(px(BUTTON_GLYPH))
                            .text_color(look.detail),
                    )
                    .child(drawn(format!("link arrow {index}"), self.drawn_at.clone())),
            )
            .child(space)
            .child(remove);
        div().child(row)
    }
}

impl Render for LinkRulesView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let spaces = self.host.spaces();
        let described = self.rules.describe(&spaces);
        if self.drawn.as_ref() != Some(&described) {
            crate::log!("browser: link rules drawn {described}");
            self.drawn = Some(described);
        }
        if let Some(index) = self.focus.take()
            && let Some(field) = self.fields.get(index)
        {
            window.focus(&field.focus_handle(cx), cx);
            crate::log!("browser: link rule {index} field has the keyboard");
        }
        let look = self.look;
        let a11y = window.is_a11y_active();
        let rows: Vec<gpui::Div> = (self.rules.rules.iter().enumerate())
            .map(|(index, rule)| self.rule_row(index, rule, &spaces, a11y, cx))
            .collect();
        let rules = match rows.is_empty() {
            true => group(
                &look,
                [frame()
                    .text_color(look.detail)
                    .child("Rules send links from other apps to the Space they belong in.")],
            ),
            false => group(&look, rows),
        };
        let add = icon_button(&look, "add-link-rule", "icons/plus.svg")
            .when(a11y, |add| named_button(add, "Add Rule"))
            .relative()
            .child(drawn("link add".into(), self.drawn_at.clone()))
            .on_click(cx.listener(|view, _, _, cx| view.add(cx)));
        let otherwise = match self.rules.otherwise == LITTLE && !self.host.little_windows() {
            true => otherwise_name(0, &spaces),
            false => otherwise_name(self.rules.otherwise, &spaces),
        };
        let otherwise = self.popup(Popup::Otherwise, otherwise, RULE_SPACE, a11y, cx);
        let otherwise = detailed_row(
            &look,
            OTHERWISE,
            "Links no rule matches.",
            Some(otherwise.into_any_element()),
        );
        div()
            .text_color(look.ink)
            .child(rules)
            .child(div().mt(px(BUTTONS_TOP)).ml(px(ADD_X)).flex().child(add))
            .child(group(&look, [otherwise]).mt(px(GROUP_GAP)))
    }
}
