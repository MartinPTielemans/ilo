use gpui::SharedString;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Closed {
    Chose(usize),
    Left,
    Otherwise,
}

impl Closed {
    pub fn chosen(self) -> Option<usize> {
        match self {
            Closed::Chose(item) => Some(item),
            _ => None,
        }
    }
}

const PROPER_NOUNS: [&str; 4] = ["Space", "Spaces", "Library", "Markdown"];

pub fn sentence_case(title: &str) -> String {
    let word = |(i, word): (usize, &str)| {
        let noun = word.trim_end_matches('…');
        let stem = noun.strip_suffix('s').unwrap_or(noun);
        let acronym = stem.len() > 1 && stem.chars().all(|c| c.is_ascii_uppercase());
        match i == 0 || acronym || PROPER_NOUNS.contains(&noun) {
            true => word.to_string(),
            false => word.to_lowercase(),
        }
    };
    title
        .split(' ')
        .enumerate()
        .map(word)
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn label_on(title: &'static str, off_the_mac: bool) -> SharedString {
    match off_the_mac {
        true => sentence_case(title).into(),
        false => title.into(),
    }
}
