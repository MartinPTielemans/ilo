use super::{Onboarding, arrive, ease_in_out, lerp, t};
use crate::tokens::shell::onboarding::exit as x;

#[cfg(test)]
thread_local! {
    pub(super) static DRAWN: std::cell::RefCell<Vec<Option<(Plate, gpui::Rgba, (f32, f32, f32))>>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

pub(super) type Plate = (f32, f32, f32, f32, f32);

pub(super) struct Exit {
    pub(super) card: f32,
    pub(super) content: f32,
    pub(super) offset: (f32, f32),
    pub(super) tint: f32,
    pub(super) plate: Plate,
}

impl Onboarding {
    pub(super) fn exit_clock(&mut self, visible: bool) -> Option<f32> {
        let at = self.ending?;
        if !visible {
            self.ending = Some(self.clock.now());
            return Some(0.);
        }
        Some(self.secs_since(at))
    }

    pub(super) fn exit_length(&self, still: bool) -> f32 {
        match self.grown(still) {
            true => x::CONTENT + x::GROW,
            false => x::CROSS_FADE,
        }
    }

    pub(super) fn exit_ended(&self, at: f32, still: bool, size: (f32, f32)) -> bool {
        if at >= self.exit_length(still) {
            return true;
        }
        let grown = self.grown(still);
        let (_, _, w, h, _) = frame(at, grown, size).plate;
        grown && at > x::CONTENT && (size.0 - w).max(size.1 - h) / 2. <= x::REST
    }

    pub(super) fn grown(&self, still: bool) -> bool {
        !still && self.grows == Some(true)
    }
}

pub(super) fn frame(at: f32, grown: bool, size: (f32, f32)) -> Exit {
    let (width, height) = size;
    let offset = ((width - t::WIDTH) / 2., (height - t::HEIGHT) / 2.);
    if !grown {
        return Exit {
            card: 1. - (at / x::CROSS_FADE).min(1.),
            content: 1.,
            offset,
            tint: 0.,
            plate: (offset.0, offset.1, t::WIDTH, t::HEIGHT, t::RADIUS),
        };
    }
    let content = 1. - (at / x::CONTENT).min(1.);
    let since = (at - x::CONTENT).max(0.);
    let grown = arrive(since / x::GROW);
    let [from_radius, to_radius] = x::CORNERS;
    let (w, h) = (lerp(t::WIDTH, width, grown), lerp(t::HEIGHT, height, grown));
    Exit {
        card: 1.,
        content,
        offset,
        tint: ease_in_out(since / x::MATERIAL),
        plate: (
            (width - w) / 2.,
            (height - h) / 2.,
            w,
            h,
            lerp(from_radius, to_radius, grown),
        ),
    }
}

pub(super) fn crossed(from: gpui::Rgba, to: gpui::Rgba, at: f32) -> gpui::Rgba {
    gpui::Rgba {
        r: lerp(from.r, to.r, at),
        g: lerp(from.g, to.g, at),
        b: lerp(from.b, to.b, at),
        a: lerp(from.a, to.a, at),
    }
}
