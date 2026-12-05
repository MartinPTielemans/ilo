use gpui::App;

use crate::tokens::palette::{
    LIGHT_TINT, LIGHT_TINT_LESS, LIGHT_TINT_MORE, OVERLAY_FILL, OVERLAY_FILL_LESS,
    OVERLAY_FILL_MORE, TINT, TINT_LESS, TINT_MORE,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Transparency {
    Less,
    #[default]
    Standard,
    More,
}

impl Transparency {
    pub const ALL: [Transparency; 3] = [
        Transparency::Less,
        Transparency::Standard,
        Transparency::More,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Transparency::Less => "less",
            Transparency::Standard => "standard",
            Transparency::More => "more",
        }
    }

    pub fn named(key: &str) -> Option<Transparency> {
        Transparency::ALL.into_iter().find(|each| each.key() == key)
    }

    pub fn tint(self, dark: bool) -> f32 {
        match (self, dark) {
            (Transparency::Less, true) => TINT_LESS,
            (Transparency::Standard, true) => TINT,
            (Transparency::More, true) => TINT_MORE,
            (Transparency::Less, false) => LIGHT_TINT_LESS,
            (Transparency::Standard, false) => LIGHT_TINT,
            (Transparency::More, false) => LIGHT_TINT_MORE,
        }
    }

    pub fn overlay_fill(self) -> f32 {
        match self {
            Transparency::Less => OVERLAY_FILL_LESS,
            Transparency::Standard => OVERLAY_FILL,
            Transparency::More => OVERLAY_FILL_MORE,
        }
    }
}

struct Kept {
    level: Transparency,
    dir: String,
}

impl gpui::Global for Kept {}

struct LastPick(Transparency);

impl gpui::Global for LastPick {}

const FILE: &str = "transparency";

pub fn stored_in(dir: &str) -> Transparency {
    std::fs::read_to_string(format!("{dir}/{FILE}"))
        .ok()
        .and_then(|key| Transparency::named(key.trim()))
        .unwrap_or_default()
}

fn keep_in(dir: String, cx: &mut App) {
    let level = stored_in(&dir);
    crate::palette::set_transparency(level);
    cx.set_global(Kept { level, dir });
}

#[cfg(test)]
pub(crate) fn kept_in(dir: String, cx: &mut App) {
    keep_in(dir, cx)
}

pub fn level(cx: &mut App) -> Transparency {
    if !cx.has_global::<Kept>() {
        keep_in(crate::profile_dir(), cx);
    }
    cx.global::<Kept>().level
}

pub fn set(level: Transparency, cx: &mut App) {
    if !cx.has_global::<Kept>() {
        keep_in(crate::profile_dir(), cx);
    }
    let kept = cx.global_mut::<Kept>();
    kept.level = level;
    crate::palette::set_transparency(level);
    let path = format!("{}/{FILE}", kept.dir);
    _ = match level {
        Transparency::Standard => std::fs::remove_file(path),
        _ => std::fs::write(path, level.key()),
    };
    cx.set_global(LastPick(level));
    cx.refresh_windows();
}

pub fn picked(cx: &App) -> Transparency {
    cx.try_global::<LastPick>()
        .map_or_else(Transparency::default, |picked| picked.0)
}

pub fn observe_picked<T: 'static>(
    cx: &mut gpui::Context<T>,
    picked: impl FnMut(&mut T, &mut gpui::Context<T>) + 'static,
) -> gpui::Subscription {
    cx.observe_global::<LastPick>(picked)
}
