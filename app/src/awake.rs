use std::rc::Rc;

use gpui::{App, Global};

use crate::agents::task::Dot;

pub const REASON: &str = "Running a thread";

pub trait Host {
    fn hold(&self, on: bool);
}

struct Awake {
    host: Rc<dyn Host>,
    held: bool,
}

impl Global for Awake {}

pub fn open(host: Rc<dyn Host>, cx: &mut App) {
    cx.set_global(Awake { host, held: false });
}

pub fn under_way(dot: Dot) -> bool {
    matches!(dot, Dot::Working | Dot::Waiting)
}

pub fn follow(dots: impl IntoIterator<Item = Dot>, cx: &mut App) {
    if !cx.has_global::<Awake>() {
        return;
    }
    let on = dots.into_iter().any(under_way);
    let state = cx.global_mut::<Awake>();
    if on == state.held {
        return;
    }
    state.held = on;
    crate::log!("browser: awake {}", if on { "held" } else { "let go" });
    state.host.hold(on);
}

#[cfg(test)]
mod tests;
