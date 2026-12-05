use gpui::{App, Pixels, Point, SharedString, Window};

use crate::shell::MenuEntry;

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
