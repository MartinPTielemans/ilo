use std::time::Instant;

use gpui::{Context, Hsla};

use super::{Command, Shell, Swipe, Switch};

const NEW_SPACE_READY: f32 = 22.7;
const EXIT: f32 = 0.1;

pub(super) struct CircleExit {
    space: u64,
    start: Instant,
    held: f32,
}

impl Shell {
    fn pull_ready(&self, swipe: &Swipe) -> bool {
        let beside = self.new_space_beside(swipe.from);
        beside && !swipe.library && self.swiped_to(swipe) <= -NEW_SPACE_READY
    }

    pub(super) fn new_space_beside(&self, space: u64) -> bool {
        let last = self.spaces.last().is_some_and(|last| last.id == space);
        last && !self.one_space()
    }

    pub(super) fn ready_new_space(&mut self, swipe: &mut Swipe, cx: &mut Context<Self>) {
        let ready = self.pull_ready(swipe);
        if ready == swipe.ready {
            return;
        }
        swipe.ready = ready;
        swipe.turned = Some(Instant::now());
        log!(
            "browser: new space {}",
            if ready { "ready" } else { "unready" }
        );
        self.browser.detent(cx);
    }

    pub(super) fn make_pulled_space(&mut self, held: f32, cx: &mut Context<Self>) {
        let _accent = self.circle_accent(self.space);
        self.run(Command::NewSpace, "swipe", cx);
        if let Some((Switch::Space(space), _)) = self.switching {
            let start = crate::motion::start(cx);
            self.circle_exit = Some(CircleExit { space, start, held });
        }
    }

    pub(super) fn pulled_space_shown(&mut self, space: u64) -> bool {
        self.circle_exit.take_if(|exit| exit.space != space);
        self.circle_exit.is_some()
    }

    pub(super) fn held_page(&self) -> Option<f32> {
        let exit = self.circle_exit.as_ref()?;
        let going = exit.start.elapsed().as_secs_f32() < EXIT;
        (exit.space != self.space && going).then_some(exit.held)
    }

    fn circle_accent(&self, space: u64) -> (Hsla, Hsla) {
        let palette = self.palette_of(space);
        (palette.accent.into(), palette.accent_label.into())
    }
}

pub(super) fn ease_out(t: f32) -> f32 {
    1. - (1. - t.clamp(0., 1.)).powi(3)
}
