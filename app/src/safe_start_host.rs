use std::sync::OnceLock;
use std::time::Instant;

use browser::safe_start::{self, Mark};

use super::*;

static LAUNCH: OnceLock<Mark> = OnceLock::new();
static SHOWN: OnceLock<Instant> = OnceLock::new();

fn path() -> String {
    format!("{}/{}", profile_dir(), safe_start::MARK)
}

fn write(mark: Mark) {
    if let Err(error) = std::fs::write(path(), mark.line()) {
        log!("browser: launch mark not written: {error}");
    }
}

pub(crate) fn held() -> bool {
    LAUNCH.get().is_some_and(|mark| mark.is_safe())
}

pub(crate) fn prepare() -> String {
    let last = std::fs::read_to_string(path())
        .ok()
        .and_then(|text| Mark::read(&text));
    let mark = *LAUNCH.get_or_init(|| Mark::after(last));
    format!("{}={}", safe_start::SWITCH, u8::from(mark.is_safe()))
}

pub(crate) fn launching() {
    _ = SHOWN.set(Instant::now());
    let Some(&mark) = LAUNCH.get() else {
        return;
    };
    write(mark);
    let Mark::Launching(crashes) = mark else {
        return;
    };
    log!(
        "browser: safe start {} after {crashes} crashes at launch",
        if mark.is_safe() { "on" } else { "off" }
    );
    if mark.is_safe() {
        browser::boosts::with(|boosts| boosts.set_held(true));
    }
}

pub(crate) fn start(cx: &mut App) {
    let since = SHOWN.get().map_or(Duration::ZERO, Instant::elapsed);
    let after = safe_start::AT_LAUNCH.saturating_sub(since);
    cx.spawn(async move |cx| {
        cx.background_executor().timer(after).await;
        cx.update(|_| {
            write(Mark::Running);
            log!("browser: launch mark running");
        });
    })
    .detach();
}

pub(crate) fn stopping() {
    write(Mark::Quit);
}
