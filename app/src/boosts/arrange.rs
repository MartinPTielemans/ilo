use serde_json::Value;

pub const SUFFIX: &str = ".arrange.json";
pub const MAX_BYTES: usize = 64 * 1024;
pub const MAX_CHANGES: usize = 64;
pub const MAX_STRING: usize = 2 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arranged {
    On,
    New,
    Changed,
    Refused,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub accent: u32,
    pub label: u32,
    pub ink: u32,
    pub line: f32,
    pub radius: f32,
    pub rest: f32,
    pub room_omega: f32,
    pub land_response: f32,
    pub land_damping: f32,
}

pub const KINDS: [(&str, &str); 39] = [
    ("article", "article"),
    ("aside", "side box"),
    ("complementary", "side box"),
    ("banner", "header"),
    ("header", "header"),
    ("button", "button"),
    ("contentinfo", "footer"),
    ("footer", "footer"),
    ("dialog", "dialog"),
    ("figure", "figure"),
    ("form", "form"),
    ("heading", "heading"),
    ("h1", "heading"),
    ("h2", "heading"),
    ("h3", "heading"),
    ("h4", "heading"),
    ("h5", "heading"),
    ("h6", "heading"),
    ("img", "picture"),
    ("image", "picture"),
    ("picture", "picture"),
    ("link", "link"),
    ("a", "link"),
    ("list", "list"),
    ("ul", "list"),
    ("ol", "list"),
    ("listitem", "list item"),
    ("li", "list item"),
    ("main", "main content"),
    ("navigation", "menu"),
    ("nav", "menu"),
    ("region", "section"),
    ("section", "section"),
    ("search", "search"),
    ("table", "table"),
    ("video", "video"),
    ("audio", "audio player"),
    ("iframe", "embed"),
    ("paragraph", "paragraph"),
];
pub const OTHER: &str = "part of the page";

pub fn kind_word(role: &str) -> &'static str {
    let found = KINDS.iter().find(|(token, _)| *token == role);
    found.map_or(OTHER, |(_, word)| word)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pin {
    Screen,
    Page,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Thing {
    pub name: String,
    pub role: String,
}

impl Thing {
    fn said(&self) -> String {
        match self.name.is_empty() {
            true => format!("the {}", kind_word(&self.role)),
            false => format!("“{}”", self.name),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Move {
    Settle { before: bool, other: Thing },
    Trade { with: Thing },
    Float { pin: Pin },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub thing: Thing,
    pub moved: Move,
}

impl Change {
    pub fn title(&self) -> String {
        if !self.thing.name.is_empty() {
            return self.thing.name.clone();
        }
        let word = kind_word(&self.thing.role);
        let mut chars = word.chars();
        let first = chars.next().map(|first| first.to_ascii_uppercase());
        first.into_iter().chain(chars).collect()
    }

    pub fn describe(&self) -> String {
        match &self.moved {
            Move::Settle {
                before: true,
                other,
            } => format!("Before {}", other.said()),
            Move::Settle {
                before: false,
                other,
            } => format!("After {}", other.said()),
            Move::Trade { with } => format!("Traded with {}", with.said()),
            Move::Float { pin: Pin::Screen } => "Floats, stays on screen".into(),
            Move::Float { pin: Pin::Page } => "Floats, scrolls with the page".into(),
        }
    }
}

pub fn read(bytes: &str) -> Option<Vec<Change>> {
    let file = parse(bytes)?;
    let changes = file.get("changes")?.as_array()?;
    changes.iter().map(change).collect()
}

pub fn without(bytes: &str, index: usize) -> Option<String> {
    read(bytes)?;
    let mut file = parse(bytes)?;
    let changes = file.get_mut("changes")?.as_array_mut()?;
    (index < changes.len()).then(|| changes.remove(index))?;
    let mut text = serde_json::to_string_pretty(&file).ok()?;
    text.push('\n');
    Some(text)
}

fn parse(bytes: &str) -> Option<Value> {
    if bytes.len() > MAX_BYTES {
        return None;
    }
    let file: Value = serde_json::from_str(bytes).ok()?;
    let fits = within(&file) && file.get("version")?.as_u64()? == 1;
    let changes = file.get("changes")?.as_array()?;
    (fits && changes.len() <= MAX_CHANGES).then_some(file)
}

fn within(value: &Value) -> bool {
    match value {
        Value::String(text) => text.len() <= MAX_STRING,
        Value::Array(each) => each.iter().all(within),
        Value::Object(fields) => {
            (fields.iter()).all(|(key, value)| key.len() <= MAX_STRING && within(value))
        }
        _ => true,
    }
}

fn thing(value: &Value) -> Option<Thing> {
    let role = match value.get("role") {
        None => String::new(),
        Some(role) => role.as_str()?.to_owned(),
    };
    Some(Thing {
        name: value.get("name")?.as_str()?.to_owned(),
        role,
    })
}

fn change(change: &Value) -> Option<Change> {
    let moved = match change.get("kind")?.as_str()? {
        "settle" => match (change.get("before"), change.get("after")) {
            (Some(other), None) => Move::Settle {
                before: true,
                other: thing(other)?,
            },
            (None, Some(other)) => Move::Settle {
                before: false,
                other: thing(other)?,
            },
            _ => return None,
        },
        "trade" => Move::Trade {
            with: thing(change.get("with")?)?,
        },
        "float" => Move::Float {
            pin: match change.get("pin")?.as_str()? {
                "screen" => Pin::Screen,
                "page" => Pin::Page,
                _ => return None,
            },
        },
        _ => return None,
    };
    Some(Change {
        thing: thing(change)?,
        moved,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    Outer,
    Inner,
    Undo,
    Hide,
    PutBack,
    StaysOnScreen,
    ScrollsWithPage,
    Reset,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Step {
    #[default]
    Pointing,
    Carrying,
    Preview,
    Selected,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Outcome {
    #[default]
    None,
    Settles,
    Trades,
    Floats,
    Refused,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Refused {
    #[default]
    Fits,
    DoesntFit,
    NotShown,
    Covered,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Element {
    pub kind: String,
    pub name: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub step: Step,
    pub element: Element,
    pub change: Outcome,
    pub before: Element,
    pub after: Element,
    pub refused: Refused,
    pub on_screen: bool,
    pub can_undo: bool,
    pub can_reset: bool,
    pub selection: Option<[f32; 4]>,
}

impl Element {
    fn said(&self) -> String {
        match self.name.is_empty() {
            true => format!("the {}", kind_word(&self.kind)),
            false => self.name.clone(),
        }
    }
}

const FREE_KEY: &str = if cfg!(target_os = "macos") {
    "⌘"
} else {
    "Ctrl"
};

fn capital(line: String) -> String {
    let mut chars = line.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => line,
    }
}

pub fn foot_line(state: &State) -> String {
    let thing = state.element.said();
    let (before, after) = (&state.before, &state.after);
    let between = match (before.kind.is_empty(), after.kind.is_empty()) {
        (false, false) => format!("between {} and {}", before.said(), after.said()),
        (false, true) => format!("after {}", before.said()),
        (true, false) => format!("before {}", after.said()),
        (true, true) => "here".into(),
    };
    let pick = "↑ ↓ pick the box around it or inside it.";
    let line = match (state.step, state.change) {
        (Step::Pointing, _) => format!("Point at what to move. {pick}"),
        (Step::Carrying, Outcome::Settles) => format!("Settles {between}"),
        (Step::Carrying, Outcome::Trades) => format!("Trades places with {}", before.said()),
        (Step::Carrying, Outcome::Floats) => {
            format!("{FREE_KEY} held: stays where you let go, over the page")
        }
        (Step::Carrying | Step::Preview, Outcome::Refused) => match state.refused {
            Refused::NotShown => "The page doesn't show it there".into(),
            _ => "Doesn't fit there".into(),
        },
        (Step::Carrying | Step::Preview, Outcome::None) => "Let go where it goes".into(),
        (Step::Preview, Outcome::Settles) => "Shown as it would settle. Let go to keep it.".into(),
        (Step::Preview, Outcome::Trades) => "Shown as it would trade. Let go to keep it.".into(),
        (Step::Preview, Outcome::Floats) => "Shown as it would float. Let go to keep it.".into(),
        (Step::Selected, Outcome::Settles) => format!("Moved {thing} {between}"),
        (Step::Selected, Outcome::Trades) => format!("Traded {thing} with {}", before.said()),
        (Step::Selected, Outcome::Floats) if state.on_screen => {
            format!("{thing} stays on screen, over the page")
        }
        (Step::Selected, Outcome::Floats) => format!("{thing} scrolls with the page, over it"),
        (Step::Selected, _) => format!("{thing} selected. {pick}"),
    };
    let line = capital(line);
    match state.refused == Refused::Covered && state.step == Step::Selected {
        true => format!("{line}. The page may draw over it."),
        false => line,
    }
}

#[cfg(test)]
mod tests;
