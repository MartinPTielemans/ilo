use gpui::App;

const FILE: &str = "first-run-step";

struct Kept(String);

impl gpui::Global for Kept {}

struct Read;

impl gpui::Global for Read {}

#[cfg(test)]
pub(crate) fn kept_in(dir: String, cx: &mut App) {
    cx.set_global(Kept(dir));
    if cx.has_global::<Read>() {
        cx.remove_global::<Read>();
    }
}

fn path(cx: &App) -> Option<std::path::PathBuf> {
    let dir = match cx.try_global::<Kept>() {
        Some(kept) => kept.0.clone(),
        None if cfg!(test) => return None,
        None => crate::profile_dir(),
    };
    Some(std::path::Path::new(&dir).join(FILE))
}

pub fn waiting(dir: &str) -> bool {
    std::path::Path::new(dir).join(FILE).exists()
}

const FLOW: &str = "first-run";

pub fn due(dir: &str, restored: bool) -> Option<super::Flow> {
    use super::Flow;
    let file = std::path::Path::new(dir).join(FLOW);
    let had = std::fs::read_to_string(&file).ok();
    if !restored {
        if had.is_none() {
            _ = std::fs::write(&file, "new");
        }
        return Some(Flow::New);
    }
    match had.as_deref().map(str::trim) {
        None => Some(Flow::Moved),
        Some(had) => waiting(dir).then_some(match had {
            "moved" => Flow::Moved,
            _ => Flow::New,
        }),
    }
}

pub(super) fn moved(cx: &App) {
    if let Some(path) = path(cx) {
        _ = std::fs::write(path.with_file_name(FLOW), "moved");
    }
}

pub(super) fn read(cx: &mut App) -> Option<u8> {
    if cx.has_global::<Read>() {
        return None;
    }
    cx.set_global(Read);
    std::fs::read_to_string(path(cx)?).ok()?.trim().parse().ok()
}

pub(super) fn keep(place: u8, cx: &App) {
    if let Some(path) = path(cx) {
        _ = std::fs::write(path, place.to_string());
    }
}

pub(super) fn clear(cx: &App) {
    if let Some(path) = path(cx) {
        _ = std::fs::remove_file(path);
    }
}
