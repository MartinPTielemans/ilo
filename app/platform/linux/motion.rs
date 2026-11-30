use std::{
    cell::RefCell,
    ffi::c_void,
    time::{Duration, Instant},
};

use gpui::{Pixels, Point, RootLook, Window, point, px};

#[derive(Clone, Copy)]
pub(crate) struct Curve(pub f32, pub f32, pub f32, pub f32);

pub(crate) const LINEAR: Curve = Curve(0., 0., 1., 1.);
pub(crate) const EASE_IN: Curve = Curve(0.42, 0., 1., 1.);
pub(crate) const EASE_OUT: Curve = Curve(0., 0., 0.58, 1.);

#[derive(Clone, Copy)]
pub(crate) struct Track {
    pub from: f32,
    pub to: f32,
    pub seconds: f32,
    pub curve: Curve,
}

impl Track {
    pub(crate) fn at(value: f32) -> Self {
        Track {
            from: value,
            to: value,
            seconds: 0.,
            curve: LINEAR,
        }
    }

    fn value(self, elapsed: f32) -> f32 {
        if elapsed >= self.seconds {
            return self.to;
        }
        let Curve(x1, y1, x2, y2) = self.curve;
        let progress = browser::shell::cubic_bezier(x1, y1, x2, y2, elapsed / self.seconds);
        self.from + (self.to - self.from) * progress
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Motion {
    pub scale: Track,
    pub origin: Point<Pixels>,
    pub opacity: Track,
}

impl Motion {
    pub(crate) fn fade(opacity: Track) -> Self {
        Motion {
            scale: Track::at(1.),
            origin: point(px(0.), px(0.)),
            opacity,
        }
    }

    fn look(self, elapsed: f32) -> RootLook {
        RootLook {
            scale: self.scale.value(elapsed),
            origin: self.origin,
            opacity: self.opacity.value(elapsed),
            moving: [self.scale, self.opacity]
                .iter()
                .any(|track| track.from != track.to && elapsed < track.seconds),
        }
    }
}

thread_local! {
    static MOVING: RefCell<Vec<(usize, Motion, Instant)>> = const { RefCell::new(Vec::new()) };
    static BLURRED: RefCell<Vec<usize>> = const { RefCell::new(Vec::new()) };
}

pub(crate) fn blur(view: *mut c_void) {
    BLURRED.with_borrow_mut(|all| all.push(view as usize));
    gpui_linux::set_overlay_blur(view, true);
}

fn now(view: usize) -> RootLook {
    let look = MOVING.with_borrow(|moving| {
        (moving.iter().find(|(each, ..)| *each == view))
            .map(|(_, motion, started)| motion.look(started.elapsed().as_secs_f32()))
    });
    look.unwrap_or(RootLook {
        scale: 1.,
        origin: point(px(0.), px(0.)),
        opacity: 1.,
        moving: false,
    })
}

pub(crate) fn attach(view: *mut c_void) {
    crate::update_app_later(move |cx| {
        crate::overlays::update_window(view, cx, |window, _| attach_to(window, view));
    });
}

pub(crate) fn attach_to(window: &mut Window, view: *mut c_void) {
    let view = view as usize;
    window.set_root_look(Some(Box::new(move || now(view))));
}

pub(crate) fn opacity(view: *mut c_void) -> f32 {
    now(view as usize).opacity
}

pub(crate) fn start(view: *mut c_void, mut motion: Motion) {
    if !gpui_linux::overlays_blend() {
        motion.opacity = Track::at(1.);
    }
    let started = Instant::now();
    MOVING.with_borrow_mut(|moving| {
        moving.retain(|(each, ..)| *each != view as usize);
        moving.push((view as usize, motion, started));
    });
    if BLURRED.with_borrow(|all| all.contains(&(view as usize))) {
        let rests = motion.scale.to == 1. && motion.opacity.to == 1.;
        let moving = motion.look(0.).moving;
        gpui_linux::set_overlay_blur(view, rests && !moving);
        if rests && moving {
            let seconds = motion.scale.seconds.max(motion.opacity.seconds);
            after(seconds, move || {
                let same = MOVING.with_borrow(|moving| {
                    (moving.iter()).any(|&(each, _, at)| each == view as usize && at == started)
                });
                if same {
                    gpui_linux::set_overlay_blur(view, true);
                }
            });
        }
    }
    crate::update_app_later(move |cx| {
        crate::overlays::update_window(view, cx, |window, _| window.refresh());
    });
}

pub(crate) fn hold(view: *mut c_void, look: RootLook) {
    let motion = Motion {
        scale: Track::at(look.scale),
        origin: look.origin,
        opacity: Track::at(look.opacity),
    };
    start(view, motion);
}

pub(crate) fn after(seconds: f32, then: impl FnOnce() + 'static) {
    if let Some(cx) = crate::CX.with_borrow(Clone::clone) {
        let timer = cx
            .background_executor()
            .timer(Duration::from_secs_f32(seconds));
        cx.foreground_executor()
            .spawn(async move {
                timer.await;
                then();
            })
            .detach();
    }
}
