pub mod address;
pub mod answer;
pub mod definition;
pub mod store;
pub mod table;

#[cfg(test)]
mod tests;

pub use address::{Refused, address};
pub use answer::{Answered, Broken, Outcome, Row, outcome, read};
pub use definition::{Column, Definition, Kind, Param, Type, Wrong};
pub use store::{Refusal, Saved, State, Store};

pub const VALUE_KEPT: usize = 500;

pub const ROWS_KEPT: usize = 500;

pub fn text(value: &str, kept: usize) -> String {
    let mut out = String::with_capacity(value.len().min(kept * 4));
    let mut space = false;
    for c in value.chars() {
        if crate::agents::request::invisible(c) {
            continue;
        }
        if c.is_whitespace() || c.is_control() || crate::agents::request::blank(c) {
            space = !out.is_empty();
            continue;
        }
        if space {
            out.push(' ');
            space = false;
        }
        out.push(c);
    }
    crate::agents::page::clip(&out, kept)
}
