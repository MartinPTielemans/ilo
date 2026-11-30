use gpui::{
    AnyElement, BoxShadow, Hsla, IntoElement, ParentElement as _, Pixels, Rgba, Size, Styled, div,
    point, px, rgba,
};

use crate::palette::Palette;
use crate::tokens::elevation as t;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Resting,
    Popover,
    Modal,
}

pub const WINDOW_MARGIN: f32 = t::WINDOW_MARGIN;

pub const PANEL_SHADOW_IN_WINDOW: bool = cfg!(target_os = "windows");

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HostShadow {
    pub outline_opacity: f32,
    pub outline_radius: f64,
    pub shadow_opacity: f32,
    pub shadow_radius: f64,
    pub shadow_drop: f64,
}

fn alpha(color: u32) -> f32 {
    (color & 0xff) as f32 / 255.
}

pub(crate) fn sigma(blur: f32) -> f32 {
    blur / 2.
}

fn invisible_past(color: u32, blur: f32) -> f32 {
    let sigma = sigma(blur);
    let tail = |z: f32| {
        let x = z / std::f32::consts::SQRT_2;
        0.5 / (1. + (0.278393 + (0.230389 + (0.000972 + 0.078108 * x) * x) * x) * x).powi(4)
    };
    let mut distance = 0.;
    while alpha(color) * tail(distance / sigma) >= 0.5 / 255. {
        distance += 0.25;
    }
    distance
}

fn box_shadow(color: u32, y: f32, blur: f32) -> BoxShadow {
    BoxShadow {
        color: rgba(color).into(),
        offset: point(px(0.), px(y)),
        blur_radius: px(sigma(blur)),
        spread_radius: px(0.),
        inset: false,
    }
}

fn reach_of(color: u32, y: f32, blur: f32) -> Reach {
    let sides = invisible_past(color, blur);
    Reach {
        above: (sides - y).max(0.),
        below: sides + y,
        sides,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reach {
    pub above: f32,
    pub below: f32,
    pub sides: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lift {
    pub rim: u32,
    pub outline: u32,
    pub shadow: u32,
    pub outline_blur: f32,
    pub shadow_y: f32,
    pub shadow_blur: f32,
}

impl Level {
    pub fn rim(self) -> Rgba {
        rgba(self.rim_token())
    }

    fn rim_token(self) -> u32 {
        match self {
            Level::Resting => t::RESTING_RIM,
            Level::Popover => t::POPOVER_RIM,
            Level::Modal => t::MODAL_RIM,
        }
    }

    pub fn lift(self) -> Lift {
        let (shadow, shadow_y, shadow_blur) = self.drop();
        Lift {
            rim: self.rim_token(),
            outline: t::OUTLINE,
            shadow,
            outline_blur: t::OUTLINE_BLUR,
            shadow_y,
            shadow_blur,
        }
    }

    pub fn rim_in(self, palette: &Palette) -> Hsla {
        palette.faint(self.rim().a)
    }

    fn drop(self) -> (u32, f32, f32) {
        match self {
            Level::Resting => (
                t::RESTING_SHADOW,
                t::RESTING_SHADOW_Y,
                t::RESTING_SHADOW_BLUR,
            ),
            Level::Popover => (
                t::POPOVER_SHADOW,
                t::POPOVER_SHADOW_Y,
                t::POPOVER_SHADOW_BLUR,
            ),
            Level::Modal => (t::MODAL_SHADOW, t::MODAL_SHADOW_Y, t::MODAL_SHADOW_BLUR),
        }
    }

    pub fn shadow(self) -> Vec<BoxShadow> {
        vec![
            self.drop_shadow(),
            box_shadow(t::OUTLINE, 0., t::OUTLINE_BLUR),
        ]
    }

    pub fn drop_shadow(self) -> BoxShadow {
        let (color, y, blur) = self.drop();
        box_shadow(color, y, blur)
    }

    pub fn host_shadow(self) -> HostShadow {
        let (color, y, blur) = self.drop();
        HostShadow {
            outline_opacity: alpha(t::OUTLINE),
            outline_radius: f64::from(sigma(t::OUTLINE_BLUR)),
            shadow_opacity: alpha(color),
            shadow_radius: f64::from(sigma(blur)),
            shadow_drop: f64::from(y),
        }
    }

    pub fn reach(self) -> Reach {
        let (color, y, blur) = self.drop();
        reach_of(color, y, blur)
    }

    pub fn panel_margin(self) -> Reach {
        self.margin_if(PANEL_SHADOW_IN_WINDOW)
    }

    fn margin_if(self, in_window: bool) -> Reach {
        let reach = self.reach();
        match in_window {
            true => Reach {
                above: reach.above.ceil(),
                below: reach.below.ceil(),
                sides: reach.sides.ceil(),
            },
            false => Reach {
                above: 0.,
                below: 0.,
                sides: 0.,
            },
        }
    }

    pub fn in_window(self, panel: impl IntoElement + Styled) -> AnyElement {
        self.in_room_of(self, panel)
    }

    pub fn in_room_of(self, room: Level, panel: impl IntoElement + Styled) -> AnyElement {
        self.in_window_if(PANEL_SHADOW_IN_WINDOW, room, panel)
    }

    fn in_window_if(
        self,
        in_window: bool,
        room: Level,
        panel: impl IntoElement + Styled,
    ) -> AnyElement {
        if !in_window {
            return panel.into_any_element();
        }
        let margin = room.margin_if(true);
        div()
            .size_full()
            .pt(px(margin.above))
            .px(px(margin.sides))
            .pb(px(margin.below))
            .child(panel.shadow(self.shadow()))
            .into_any_element()
    }
}

pub fn menu_shadow() -> Vec<BoxShadow> {
    use crate::tokens::floating as f;
    let shadow = |color: u32, y: f32, blur: f32| BoxShadow {
        color: rgba(color).into(),
        offset: point(px(0.), px(y)),
        blur_radius: px(sigma(blur)),
        spread_radius: px(0.),
        inset: false,
    };
    vec![
        shadow(f::SHADOW, f::SHADOW_Y, f::SHADOW_BLUR),
        shadow(f::CONTACT, f::CONTACT_Y, f::CONTACT_BLUR),
        shadow(t::OUTLINE, 0., t::OUTLINE_BLUR),
    ]
}

pub fn menu_reach() -> Reach {
    use crate::tokens::floating as f;
    let wide = reach_of(f::SHADOW, f::SHADOW_Y, f::SHADOW_BLUR);
    let contact = reach_of(f::CONTACT, f::CONTACT_Y, f::CONTACT_BLUR);
    Reach {
        above: wide.above.max(contact.above),
        below: wide.below.max(contact.below),
        sides: wide.sides.max(contact.sides),
    }
}

impl Reach {
    pub fn around(self, size: Size<Pixels>) -> Size<Pixels> {
        gpui::size(
            size.width + px(2. * self.sides),
            size.height + px(self.above + self.below),
        )
    }
}

#[cfg(test)]
mod tests;
