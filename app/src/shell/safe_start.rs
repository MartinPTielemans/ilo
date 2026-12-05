use gpui::{Context, Font, FontWeight, SharedString, TextRun, WindowTextSystem, px};

use super::{FOOTER_HEIGHT, Shell, TITLE_END_INSET};
use crate::tokens::shell::task::{CHIP_GAP, CHIP_HEIGHT, CHIPS_TOP};
use crate::tokens::shell::{
    FAVICON_SIZE, FAVICON_X, PLATE_INSET, SAFE_START_DETAIL_LINE, SAFE_START_PAD,
    SAFE_START_TITLE_LINE, TITLE_GAP, UPDATE_BANNER_GAP,
};
use crate::tokens::text;

pub(super) const TITLE: &str = concat!(env!("PRODUCT_NAME"), " closed unexpectedly");
const OFF: &str = "Extensions and Boosts are off for now.";
const OFF_UNBLOCKED: &str = "Extensions and Boosts are off for now, so ads aren’t blocked.";

const DETAIL_TOP: f32 = 2.;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Shape {
    width: f32,
    ad_blocking: bool,
    title_lines: usize,
    detail_lines: usize,
}

impl Shape {
    fn height(&self) -> f32 {
        SAFE_START_PAD
            + self.title_lines as f32 * SAFE_START_TITLE_LINE
            + DETAIL_TOP
            + self.detail_lines as f32 * SAFE_START_DETAIL_LINE
            + CHIPS_TOP
            + CHIP_HEIGHT
            + CHIP_GAP
            + CHIP_HEIGHT
            + SAFE_START_PAD
    }
}

fn words_x() -> f32 {
    FAVICON_X - PLATE_INSET + FAVICON_SIZE + TITLE_GAP
}

fn detail(ad_blocking: bool) -> &'static str {
    match ad_blocking {
        true => OFF_UNBLOCKED,
        false => OFF,
    }
}

fn lines(text: &str, size: f32, weight: FontWeight, wrap: f32, system: &WindowTextSystem) -> usize {
    let run = TextRun {
        len: text.len(),
        font: Font {
            weight,
            ..gpui::font(crate::face::UI)
        },
        color: Default::default(),
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let text: SharedString = text.to_string().into();
    system
        .shape_text(text, px(size), &[run], Some(px(wrap)), None)
        .map_or(1, |shaped| {
            (shaped.iter())
                .map(|line| line.wrap_boundaries().len() + 1)
                .sum()
        })
}

impl Shell {
    pub(super) fn safe_start_shown(&self) -> bool {
        self.browser.safe_start()
    }

    pub(super) fn safe_start_room(&self) -> f32 {
        match (self.safe_start_shown(), self.safe_start) {
            (true, Some(shape)) => shape.height() + UPDATE_BANNER_GAP,
            _ => 0.,
        }
    }

    pub(super) fn over_safe_start(&self) -> f32 {
        FOOTER_HEIGHT + self.safe_start_room()
    }

    pub(super) fn shape_safe_start(&mut self, cx: &mut Context<Self>) {
        if !self.safe_start_shown() {
            return;
        }
        let width = self.width();
        let ad_blocking = self.browser.ad_blocking();
        if (self.safe_start)
            .is_some_and(|shape| shape.width == width && shape.ad_blocking == ad_blocking)
        {
            return;
        }
        let system = (self.text_system.take())
            .unwrap_or_else(|| WindowTextSystem::new(cx.text_system().clone()));
        let plate = width - 2. * PLATE_INSET;
        let wrap = plate - words_x() - TITLE_END_INSET;
        let shape = Shape {
            width,
            ad_blocking,
            title_lines: lines(TITLE, text::BODY, FontWeight::MEDIUM, wrap, &system),
            detail_lines: lines(
                detail(ad_blocking),
                text::SMALL,
                FontWeight::NORMAL,
                wrap,
                &system,
            ),
        };
        self.text_system = Some(system);
        if self.safe_start.is_none() {
            log!("browser: safe start card shown");
        }
        self.safe_start = Some(shape);
    }
}

#[cfg(test)]
mod tests;
