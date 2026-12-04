pub const MOST: usize = 256 * 1024;

#[derive(Clone, PartialEq)]
pub enum Record {
    You(String),
    Chip(String),
    Said(String),
    Aside(String),
    Answer {
        text: String,
        at: String,
    },
    Fold {
        took: Option<u64>,
    },
    Page(String),
    Step {
        glyph: &'static str,
        words: String,
        came: String,
        failed: bool,
    },
    Ilo(String),
}

impl std::fmt::Debug for Record {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.kind())
    }
}

pub const GLYPHS: &[&str] = &[
    "icons/globe.svg",
    "icons/text-align-start.svg",
    "icons/mouse-pointer-2.svg",
    "icons/type.svg",
    "icons/chevrons-up-down.svg",
    "icons/keyboard.svg",
    "icons/arrow-down.svg",
    "icons/eye.svg",
    "icons/arrow-left-right.svg",
    "icons/clock.svg",
    "icons/text-search.svg",
    "icons/app-window.svg",
    "icons/pin.svg",
    "icons/circle-question-mark.svg",
    "icons/file.svg",
    "icons/ellipsis.svg",
    "icons/search.svg",
    "icons/x.svg",
];

pub fn known_glyph(glyph: &str) -> &'static str {
    (GLYPHS.iter())
        .find(|known| **known == glyph)
        .copied()
        .unwrap_or(GLYPHS[0])
}

impl Record {
    fn kind(&self) -> &'static str {
        match self {
            Record::You(_) => "you",
            Record::Chip(_) => "chip",
            Record::Said(_) => "said",
            Record::Aside(_) => "aside",
            Record::Answer { .. } => "answer",
            Record::Fold { .. } => "fold",
            Record::Page(_) => "page",
            Record::Step { .. } => "step",
            Record::Ilo(_) => "ilo",
        }
    }

    fn fields(&self) -> Vec<String> {
        let flag = |on: bool| if on { "1" } else { "0" }.to_string();
        match self {
            Record::You(text)
            | Record::Chip(text)
            | Record::Said(text)
            | Record::Aside(text)
            | Record::Page(text)
            | Record::Ilo(text) => vec![escape(text)],
            Record::Answer { text, at } => vec![escape(text), escape(at)],
            Record::Fold { took } => vec![took.map(|took| took.to_string()).unwrap_or_default()],
            Record::Step {
                glyph,
                words,
                came,
                failed,
            } => vec![
                known_glyph(glyph).to_string(),
                escape(words),
                escape(came),
                flag(*failed),
            ],
        }
    }

    fn parse(line: &str) -> Option<Record> {
        let mut fields = line.split('\t');
        let kind = fields.next()?;
        let fields: Vec<&str> = fields.collect();
        let text = |at: usize| unescape(fields.get(at)?);
        let record = match (kind, fields.len()) {
            ("you", 1) => Record::You(text(0)?),
            ("chip", 1) => Record::Chip(text(0)?),
            ("said", 1) => Record::Said(text(0)?),
            ("aside", 1) => Record::Aside(text(0)?),
            ("page", 1) => Record::Page(text(0)?),
            ("ilo", 1) => Record::Ilo(text(0)?),
            ("answer", 2) => Record::Answer {
                text: text(0)?,
                at: text(1)?,
            },
            ("fold", 1) => Record::Fold {
                took: match fields[0] {
                    "" => None,
                    took => Some(took.parse().ok()?),
                },
            },
            ("step", 4) => Record::Step {
                glyph: GLYPHS.iter().find(|known| **known == fields[0]).copied()?,
                words: text(1)?,
                came: text(2)?,
                failed: match fields[3] {
                    "0" => false,
                    "1" => true,
                    _ => return None,
                },
            },
            _ => return None,
        };
        Some(record)
    }
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for char in text.chars() {
        match char {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            char if char.is_control() => {}
            char => out.push(char),
        }
    }
    out
}

fn unescape(field: &str) -> Option<String> {
    let mut out = String::with_capacity(field.len());
    let mut chars = field.chars();
    while let Some(char) = chars.next() {
        match char {
            '\\' => match chars.next()? {
                'n' => out.push('\n'),
                '\\' => out.push('\\'),
                _ => return None,
            },
            char if char.is_control() => return None,
            char => out.push(char),
        }
    }
    Some(out)
}

pub fn write(records: &[Record]) -> Option<String> {
    let mut out = String::new();
    for record in records {
        out.push_str(record.kind());
        for field in record.fields() {
            out.push('\t');
            out.push_str(&field);
        }
        out.push('\n');
        if out.len() > MOST {
            return None;
        }
    }
    Some(out)
}

pub fn read(text: &str) -> Option<Vec<Record>> {
    if text.len() > MOST {
        return None;
    }
    let body = text.strip_suffix('\n').unwrap_or(text);
    if body.is_empty() {
        return Some(Vec::new());
    }
    body.split('\n').map(Record::parse).collect()
}

#[cfg(test)]
mod tests;
