use crate::tokens::space_transparency::{LESS as SPACE_LESS, START as SPACE_START};
use crate::transparency::Transparency;

const KEY: &str = "transparency";

pub const START: f32 = SPACE_START;

pub fn of_level(level: Transparency) -> f32 {
    match level {
        Transparency::Less => SPACE_LESS,
        Transparency::Standard => SPACE_START,
        Transparency::More => 1.,
    }
}

pub fn read(text: &str) -> Option<f32> {
    text.split_whitespace()
        .filter_map(|pair| pair.split_once('='))
        .find(|(key, _)| *key == KEY)
        .and_then(|(_, value)| value.parse::<f32>().ok())
        .filter(|value| value.is_finite())
        .map(|value| value.clamp(0., 1.))
}

pub fn without(text: &str) -> String {
    let pairs = text.split_whitespace();
    let kept = pairs.filter(|pair| pair.split_once('=').is_none_or(|(key, _)| key != KEY));
    kept.collect::<Vec<_>>().join(" ")
}

pub fn with(text: &str, value: Option<f32>) -> String {
    let mut text = without(text);
    if let Some(value) = value {
        if !text.is_empty() {
            text.push(' ');
        }
        text += &format!("{KEY}={:.3}", value.clamp(0., 1.));
    }
    text
}

pub fn tint(value: f32, dark: bool) -> f32 {
    let stops = [
        (0., 1.),
        (SPACE_LESS, Transparency::Less.tint(dark)),
        (SPACE_START, Transparency::Standard.tint(dark)),
        (1., Transparency::More.tint(dark)),
    ];
    let value = value.clamp(0., 1.);
    let [.., (_, clearest)] = stops;
    let mut pairs = stops.windows(2);
    pairs
        .find(|pair| value <= pair[1].0)
        .map_or(clearest, |pair| {
            let [(from, at_from), (to, at_to)] = [pair[0], pair[1]];
            at_from + (at_to - at_from) * (value - from) / (to - from)
        })
}

pub fn solid_share(value: f32) -> f32 {
    (1. - value.clamp(0., 1.) / SPACE_LESS).max(0.)
}

pub fn carry_in(level: Transparency, spaces: &[(u64, String)]) -> Vec<(u64, String)> {
    if spaces.iter().any(|(_, text)| read(text).is_some()) {
        return Vec::new();
    }
    let value = Some(of_level(level));
    let carried = spaces.iter().map(|(id, text)| (*id, with(text, value)));
    carried.collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::Theme;

    #[test]
    fn a_value_is_kept_beside_the_theme_and_read_back() {
        let theme = Theme::at(0.3, -0.5).to_text();
        let kept = with(&theme, Some(0.6));
        assert_eq!(read(&kept), Some(0.6));
        assert_eq!(without(&kept), theme);
        assert_eq!(
            with(&kept, Some(0.25)),
            format!("{theme} transparency=0.250")
        );
        assert_eq!(with(&kept, None), theme);
        assert_eq!(with("", Some(0.4)), "transparency=0.400");
        assert_eq!(read(&theme), None);
        assert_eq!(read("transparency=7"), Some(1.));
        assert_eq!(read("transparency=clear"), None);
    }

    #[test]
    fn an_older_build_reads_each_space_as_before() {
        let theme = Theme::at(0.3, -0.5);
        assert_eq!(
            Theme::parse(&with(&theme.to_text(), Some(0.6))).map(|theme| theme.to_text()),
            Some(theme.to_text())
        );
        assert!(Theme::parse(&with("", Some(0.6))).is_none());
    }

    #[test]
    fn the_bar_meets_todays_levels_where_they_sit() {
        for dark in [true, false] {
            for level in Transparency::ALL {
                let at = tint(of_level(level), dark);
                assert!((at - level.tint(dark)).abs() < 1e-6, "{level:?} {dark}");
            }
            assert_eq!(tint(0., dark), 1., "solid at 0");
            assert_eq!(tint(-1., dark), 1.);
            assert_eq!(
                tint(2., dark),
                Transparency::More.tint(dark),
                "never clearer"
            );
            let steps: Vec<f32> = (0..=100).map(|n| tint(n as f32 / 100., dark)).collect();
            assert!(
                steps.windows(2).all(|pair| pair[1] <= pair[0]),
                "clearer all the way"
            );
        }
        assert_eq!(START, of_level(Transparency::Standard));
    }

    #[test]
    fn todays_level_carries_into_every_space_once() {
        let colored = Theme::at(0.3, -0.5).to_text();
        let spaces = vec![(1, colored.clone()), (2, String::new())];
        let carried = carry_in(Transparency::More, &spaces);
        assert_eq!(
            carried,
            [
                (1, format!("{colored} transparency=1.000")),
                (2, "transparency=1.000".to_string()),
            ]
        );
        assert!(carry_in(Transparency::More, &carried).is_empty(), "once");
        let one = vec![(1, colored), (2, with("", Some(0.15)))];
        assert!(
            carry_in(Transparency::Less, &one).is_empty(),
            "a value of its own"
        );
    }

    #[test]
    fn standard_carries_as_the_start_value() {
        let carried = carry_in(Transparency::Standard, &[(4, String::new())]);
        assert_eq!(carried, [(4, with("", Some(START)))]);
    }
}
