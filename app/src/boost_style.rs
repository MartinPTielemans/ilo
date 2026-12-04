use crate::palette::{INK, PAPER};
use crate::theme;

pub const START: &str = "/* ilo's editor: start. Rewritten on each change. */";
pub const END: &str = "/* ilo's editor: end */";

pub const SMALLEST: u16 = 90;
pub const LARGEST: u16 = 150;
pub const SIZE_STEP: u16 = 10;

pub const ADJUST_STEP: u16 = 5;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Adjust {
    Contrast,
    Brightness,
    Saturation,
}

impl Adjust {
    pub const ALL: [Adjust; 3] = [Adjust::Contrast, Adjust::Brightness, Adjust::Saturation];

    pub fn title(self) -> &'static str {
        match self {
            Adjust::Contrast => "Contrast",
            Adjust::Brightness => "Brightness",
            Adjust::Saturation => "Saturation",
        }
    }

    fn name(self) -> &'static str {
        match self {
            Adjust::Contrast => "contrast",
            Adjust::Brightness => "brightness",
            Adjust::Saturation => "saturate",
        }
    }

    pub fn range(self) -> (u16, u16) {
        match self {
            Adjust::Saturation => (0, 200),
            _ => (50, 150),
        }
    }

    pub fn of(self, style: &Style) -> u16 {
        style.adjust[self as usize]
    }

    pub fn set(self, style: &mut Style, value: i32) {
        let (least, most) = self.range();
        let step = i32::from(ADJUST_STEP);
        let value =
            ((value + step / 2).div_euclid(step) * step).clamp(i32::from(least), i32::from(most));
        style.adjust[self as usize] = value as u16;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dot {
    pub x: f32,
    pub y: f32,
}

impl Dot {
    pub fn color(self) -> u32 {
        theme::color_at(self.x, self.y, 1.)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Face {
    Sans,
    Serif,
    Rounded,
    Mono,
}

impl Face {
    pub const ALL: [Face; 4] = [Face::Sans, Face::Serif, Face::Rounded, Face::Mono];

    pub fn name(self) -> &'static str {
        match self {
            Face::Sans => "sans",
            Face::Serif => "serif",
            Face::Rounded => "rounded",
            Face::Mono => "mono",
        }
    }

    fn named(name: &str) -> Option<Face> {
        Face::ALL.into_iter().find(|face| face.name() == name)
    }

    pub fn title(self) -> &'static str {
        match self {
            Face::Sans => "Sans",
            Face::Serif => "Serif",
            Face::Rounded => "Rounded",
            Face::Mono => "Mono",
        }
    }

    pub fn family(self) -> &'static str {
        match self {
            Face::Sans => "system-ui, sans-serif",
            Face::Serif => "ui-serif, serif",
            Face::Rounded => "ui-rounded, system-ui, sans-serif",
            Face::Mono => "ui-monospace, monospace",
        }
    }

    pub fn resolves(self) -> bool {
        self != Face::Rounded || cfg!(target_os = "macos")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Case {
    Lower,
    Upper,
}

impl Case {
    fn name(self) -> &'static str {
        match self {
            Case::Lower => "lowercase",
            Case::Upper => "uppercase",
        }
    }

    fn named(name: &str) -> Option<Case> {
        [Case::Lower, Case::Upper]
            .into_iter()
            .find(|case| case.name() == name)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Style {
    pub ground: Option<Dot>,
    pub links: Option<Dot>,
    pub invert: bool,
    pub face: Option<Face>,
    pub size: u16,
    pub case: Option<Case>,
    pub adjust: [u16; 3],
    pub advanced: bool,
    pub dragged: bool,
    pub name: Option<String>,
}

impl Default for Style {
    fn default() -> Self {
        Style {
            ground: None,
            links: None,
            invert: false,
            face: None,
            size: 100,
            case: None,
            adjust: [100; 3],
            advanced: false,
            dragged: false,
            name: None,
        }
    }
}

impl Style {
    pub fn block(&self) -> Option<String> {
        if *self == Style::default() {
            return None;
        }
        let mut out = format!("{START}\n/* {} */\n", self.state());
        let mut text = Vec::new();
        if let Some(ground) = self.ground {
            text.push(format!(
                "background-color: {} !important;",
                hex(ground.color())
            ));
            text.push(format!("color: {} !important;", hex(ink(ground.color()))));
        }
        if let Some(face) = self.face {
            text.push(format!("font-family: {} !important;", face.family()));
        }
        if let Some(case) = self.case {
            text.push(format!("text-transform: {} !important;", case.name()));
        }
        if !text.is_empty() {
            out += "html, body, body * {\n";
            text.iter().for_each(|line| out += &format!("  {line}\n"));
            out += "}\n";
        }
        if let Some(links) = self.links {
            out += &format!("a, a * {{ color: {} !important; }}\n", hex(links.color()));
        }
        let filter: Vec<String> = (self.invert)
            .then(|| "invert(1) hue-rotate(180deg)".to_owned())
            .into_iter()
            .chain(Adjust::ALL.into_iter().filter_map(|adjust| {
                let value = adjust.of(self);
                (value != 100).then(|| format!("{}({value}%)", adjust.name()))
            }))
            .collect();
        if !filter.is_empty() {
            out += &format!("html {{ filter: {} !important; }}\n", filter.join(" "));
        }
        if self.invert {
            out += "img, video, picture, canvas, svg image { filter: invert(1) hue-rotate(180deg) \
                    !important; }\n";
        }
        if self.size != 100 {
            out += &format!("html {{ font-size: {}% !important; }}\n", self.size);
        }
        Some(out + END)
    }

    pub fn shuffled(&self, seed: u64) -> Style {
        let mut state = seed.wrapping_add(0x9e3779b97f4a7c15);
        state = (state ^ (state >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        state = (state ^ (state >> 27)).wrapping_mul(0x94d049bb133111eb);
        state = (state ^ (state >> 31)) | 1;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state >> 40) as f32 / (1u64 << 24) as f32
        };
        let mut dot = |least: f32, most: f32| {
            let turn = next() * std::f32::consts::TAU;
            let distance = least + (most - least) * next().sqrt();
            Dot {
                x: distance * turn.cos(),
                y: distance * turn.sin(),
            }
        };
        let ground = dot(0., 1.);
        let links = dot(0.35, 0.75);
        let faces: Vec<Option<Face>> = std::iter::once(None)
            .chain(
                Face::ALL
                    .into_iter()
                    .filter(|face| face.resolves())
                    .map(Some),
            )
            .collect();
        let face = faces[(next() * faces.len() as f32) as usize % faces.len()];
        let cases = [None, None, Some(Case::Lower), Some(Case::Upper)];
        let case = cases[(next() * 4.) as usize % 4];
        Style {
            ground: Some(ground),
            links: Some(links),
            face,
            case,
            ..self.clone()
        }
    }

    pub fn state(&self) -> String {
        let dot =
            |name: &str, dot: Option<Dot>| dot.map(|Dot { x, y }| format!("{name} {x:.3} {y:.3}"));
        [
            dot("ground", self.ground),
            dot("links", self.links),
            self.invert.then(|| "invert".to_owned()),
            self.face.map(|face| format!("face {}", face.name())),
            (self.size != 100).then(|| format!("size {}", self.size)),
            self.case.map(|case| format!("case {}", case.name())),
        ]
        .into_iter()
        .chain(Adjust::ALL.into_iter().map(|adjust| {
            let value = adjust.of(self);
            (value != 100).then(|| format!("{} {value}", adjust.name()))
        }))
        .chain([
            self.advanced.then(|| "advanced".to_owned()),
            self.dragged.then(|| "dragged".to_owned()),
            self.name.as_deref().map(|name| format!("name {name}")),
        ])
        .flatten()
        .collect::<Vec<_>>()
        .join("; ")
    }

    pub fn of(css: &str) -> Style {
        let mut style = Style::default();
        let Some((block, _)) = block_in(css) else {
            return style;
        };
        let Some(state) = block.lines().nth(1).and_then(|line| {
            line.strip_prefix("/* ")
                .and_then(|line| line.strip_suffix(" */"))
        }) else {
            return style;
        };
        let (state, name) = match state.split_once("name ") {
            Some((state, name)) if state.is_empty() || state.ends_with("; ") => (state, Some(name)),
            _ => (state, None),
        };
        style.name = name.and_then(|name| named(name));
        for item in state.split("; ") {
            let words: Vec<&str> = item.split(' ').collect();
            let dot = || {
                let number = |at: usize| words.get(at)?.parse::<f32>().ok();
                Some(Dot {
                    x: number(1)?.clamp(-1., 1.),
                    y: number(2)?.clamp(-1., 1.),
                })
            };
            match words[0] {
                "ground" => style.ground = dot(),
                "links" => style.links = dot(),
                "invert" => style.invert = true,
                "face" => style.face = words.get(1).and_then(|name| Face::named(name)),
                "size" => {
                    let size = words.get(1).and_then(|size| size.parse().ok());
                    style.size = size.map_or(100, |size: u16| size.clamp(SMALLEST, LARGEST));
                }
                "case" => style.case = words.get(1).and_then(|name| Case::named(name)),
                "advanced" => style.advanced = true,
                "dragged" => style.dragged = true,
                name => {
                    let adjust = Adjust::ALL.into_iter().find(|each| each.name() == name);
                    let value = words.get(1).and_then(|value| value.parse::<i32>().ok());
                    if let (Some(adjust), Some(value)) = (adjust, value) {
                        adjust.set(&mut style, value);
                    }
                }
            }
        }
        style
    }

    pub fn into_file(&self, css: &str) -> String {
        let block = self.block();
        let Some((_, at)) = block_in(css) else {
            return match block {
                None => css.to_owned(),
                Some(block) if css.trim().is_empty() => block + "\n",
                Some(block) => {
                    let gap = if css.ends_with('\n') { "" } else { "\n" };
                    format!("{css}{gap}{block}\n")
                }
            };
        };
        let (before, after) = (&css[..at.start], &css[at.end..]);
        match block {
            Some(block) => format!("{before}{block}{after}"),
            None => format!("{before}{}", after.strip_prefix('\n').unwrap_or(after)),
        }
    }
}

pub fn named(name: &str) -> Option<String> {
    let mut name = name.replace(['\n', '\r'], " ");
    while name.contains("*/") || name.contains("/*") {
        name = name.replace("*/", "").replace("/*", "");
    }
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_owned())
}

fn block_in(css: &str) -> Option<(&str, std::ops::Range<usize>)> {
    let start = css.find(START)?;
    let end = start + css[start..].find(END)? + END.len();
    Some((&css[start..end], start..end))
}

pub fn ink(ground: u32) -> u32 {
    let channel = |shift: u32| {
        let c = ((ground >> shift) & 0xff) as f32 / 255.;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    let luminance = 0.2126 * channel(16) + 0.7152 * channel(8) + 0.0722 * channel(0);
    if luminance > 0.179 { INK } else { PAPER }
}

fn hex(color: u32) -> String {
    format!("#{color:06x}")
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod properties {
    use proptest::prelude::*;

    use super::*;

    const NAME_PIECES: &[&str] = &[
        "Calm", " ", "*", "/", "*/", "/*", "**//", "*\n/", "}", "{", ";", "; ", "name ", "\n",
        "\r", "\u{2028}", "é", "😀", START, END, "<style>",
    ];

    fn name() -> impl Strategy<Value = Option<String>> {
        prop::option::of(prop_oneof![
            4 => prop::collection::vec(prop::sample::select(NAME_PIECES), 0..10)
                .prop_map(|pieces| pieces.concat()),
            1 => any::<String>(),
        ])
    }

    fn dot() -> impl Strategy<Value = Option<Dot>> {
        prop::option::of((-1000i32..=1000, -1000i32..=1000).prop_map(|(x, y)| Dot {
            x: x as f32 / 1000.,
            y: y as f32 / 1000.,
        }))
    }

    fn style() -> impl Strategy<Value = Style> {
        (
            (
                dot(),
                dot(),
                any::<bool>(),
                prop::option::of(prop::sample::select(&Face::ALL[..])),
            ),
            (SMALLEST / SIZE_STEP..=LARGEST / SIZE_STEP).prop_map(|size| size * SIZE_STEP),
            prop::option::of(prop::sample::select(&[Case::Lower, Case::Upper][..])),
            (0u16..=40, 10u16..=30, 10u16..=30),
            (any::<bool>(), any::<bool>(), name()),
        )
            .prop_map(
                |((ground, links, invert, face), size, case, adjust, rest)| {
                    let mut style = Style {
                        ground,
                        links,
                        invert,
                        face,
                        size,
                        case,
                        adjust: [100; 3],
                        advanced: rest.0,
                        dragged: rest.1,
                        name: rest.2.and_then(|name| named(&name)),
                    };
                    Adjust::Saturation.set(&mut style, i32::from(adjust.0) * 5);
                    Adjust::Contrast.set(&mut style, i32::from(adjust.1) * 5);
                    Adjust::Brightness.set(&mut style, i32::from(adjust.2) * 5);
                    style
                },
            )
    }

    #[test]
    fn a_name_that_would_close_or_mark_its_comment_loses_the_marks() {
        assert_eq!(
            named("a **// } body { display: none } /* b").as_deref(),
            Some("a  } body { display: none }  b")
        );
        let style = Style {
            name: named("/* ilo's editor: end"),
            invert: true,
            ..Style::default()
        };
        let css = style.into_file("");
        assert_eq!(style.into_file(&css), css);
        assert_eq!(Style::of(&css), style);
    }

    fn comments_closed(css: &str) -> usize {
        css.matches("*/").count()
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(1024))]

        #[test]
        fn a_name_never_ends_its_comment(name in any::<String>(), pieces in prop::collection::vec(prop::sample::select(NAME_PIECES), 0..12)) {
            for name in [name, pieces.concat()] {
                if let Some(kept) = named(&name) {
                    let closes = kept.contains("*/") || kept.contains("/*");
                    prop_assert!(!closes && !kept.contains(['\n', '\r']), "{kept:?}");
                    prop_assert_eq!(kept.trim(), kept.as_str());
                    prop_assert_eq!(named(&kept), Some(kept.clone()));
                }
            }
        }

        #[test]
        fn a_style_reads_back_from_its_file(style in style(), before in "[ -~\n]{0,40}", after in "[ -~\n]{0,40}") {
            prop_assume!(!before.contains("/*") && !before.contains("*/") && !after.contains("/*") && !after.contains("*/"));
            let block = style.block();
            if let Some(block) = &block {
                prop_assert_eq!(comments_closed(block), 3);
                prop_assert_eq!(block.matches("/*").count(), 3);
                prop_assert!(block.starts_with(START) && block.ends_with(END));
            }
            let css = style.into_file(&format!("{before}\n"));
            prop_assert_eq!(&Style::of(&css), &style);
            let again = style.into_file(&css);
            prop_assert_eq!(&again, &css);
            let cleared = Style::default().into_file(&css);
            prop_assert!(!cleared.contains(START));
            let user = format!("{before}\n{after}");
            prop_assert_eq!(Style::of(&style.into_file(&user)), style);
        }

        #[test]
        fn any_css_reads_as_a_style_within_its_ranges(css in any::<String>(), state in "[ -~]{0,80}") {
            for css in [css, format!("{START}\n/* {state} */\n{END}")] {
                let style = Style::of(&css);
                prop_assert!((SMALLEST..=LARGEST).contains(&style.size));
                for adjust in Adjust::ALL {
                    let (least, most) = adjust.range();
                    prop_assert!((least..=most).contains(&adjust.of(&style)));
                }
                for dot in [style.ground, style.links].into_iter().flatten() {
                    prop_assert!((-1.0..=1.0).contains(&dot.x) && (-1.0..=1.0).contains(&dot.y));
                }
                if let Some(name) = &style.name {
                    prop_assert!(!name.contains("*/"));
                }
            }
        }
    }
}
