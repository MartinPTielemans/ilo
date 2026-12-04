use gpui::{Context, EntityInputHandler, Window};

use super::TextInput;

#[derive(Clone, Copy, Debug)]
pub enum Ime {
    Mark(&'static str),
    Commit(&'static str),
}

use Ime::{Commit, Mark};

pub const HANGEUL: &[Ime] = &[
    Mark("ㅎ"),
    Mark("하"),
    Mark("한"),
    Commit("한"),
    Mark("ㄱ"),
    Mark("그"),
    Mark("글"),
];

pub const ANNYEONG: &[Ime] = &[
    Mark("ㅇ"),
    Mark("아"),
    Mark("안"),
    Commit("안"),
    Mark("ㄴ"),
    Mark("녀"),
    Mark("녕"),
    Commit("녕"),
    Mark("ㅎ"),
    Mark("하"),
    Mark("핫"),
    Commit("하"),
    Mark("세"),
    Mark("셍"),
    Commit("세"),
    Mark("요"),
];

impl Ime {
    pub fn apply(self, input: &mut TextInput, window: &mut Window, cx: &mut Context<TextInput>) {
        match self {
            Mark(text) => input.replace_and_mark_text_in_range(None, text, None, window, cx),
            Commit(text) => input.replace_text_in_range(None, text, window, cx),
        }
    }
}
