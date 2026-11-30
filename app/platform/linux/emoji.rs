use std::{
    cell::OnceCell,
    ffi::{CStr, c_char},
};

use gpui::{App, TextRun, WindowTextSystem, font, px};

use browser::tokens::icon_picker::emoji::EMOJI_SIZE;

thread_local! {
    static TEXT: OnceCell<WindowTextSystem> = const { OnceCell::new() };
}

pub fn keep(cx: &App) {
    TEXT.with(|text| {
        text.get_or_init(|| WindowTextSystem::new(cx.text_system().clone()));
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn host_can_draw_emoji(emoji: *const c_char) -> bool {
    let emoji = unsafe { CStr::from_ptr(emoji) }.to_string_lossy();
    TEXT.with(|text| {
        let Some(text) = text.get() else {
            return true;
        };
        let run = TextRun {
            len: emoji.len(),
            font: font(browser::face::UI),
            ..Default::default()
        };
        let line = text.layout_line(&emoji, px(EMOJI_SIZE), &[run], None);
        let glyphs: Vec<_> = line.runs.iter().flat_map(|run| &run.glyphs).collect();
        let ends = glyphs
            .iter()
            .skip(1)
            .map(|glyph| glyph.position.x)
            .chain([line.width]);
        let wide = glyphs
            .iter()
            .zip(ends)
            .filter(|(glyph, end)| *end > glyph.position.x);
        wide.count() == 1 && glyphs.iter().all(|glyph| glyph.id.0 != 0)
    })
}
