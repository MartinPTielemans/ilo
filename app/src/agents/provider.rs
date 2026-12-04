use crate::shell::MakerMark;
use crate::tokens::menu::{
    CLAUDE_MARK, CLAUDE_MARK_INK, OPENAI_MARK, OPENAI_MARK_DARK, OPENAI_MARK_LIGHT,
};

pub use woven_agents::provider::*;

pub fn mark(id: &str) -> Option<MakerMark> {
    match id {
        "claude" => Some(MakerMark {
            path: "makers/claude-spark.svg",
            size: CLAUDE_MARK,
            light: CLAUDE_MARK_INK,
            dark: CLAUDE_MARK_INK,
        }),
        "codex" => Some(MakerMark {
            path: "makers/openai-blossom.svg",
            size: OPENAI_MARK,
            light: OPENAI_MARK_LIGHT,
            dark: OPENAI_MARK_DARK,
        }),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Group<'a> {
    pub mark: Option<MakerMark>,
    pub maker: &'a str,
    pub assistant: &'a str,
}

impl<'a> From<&'a Caps> for Group<'a> {
    fn from(caps: &'a Caps) -> Self {
        Group {
            mark: mark(caps.id),
            maker: caps.maker,
            assistant: caps.assistant,
        }
    }
}
