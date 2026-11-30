use std::cell::Cell;

use gpui::{App, ClipboardItem};

pub type Done = Box<dyn FnOnce(Option<String>, &mut App)>;

thread_local! {
    static READER: Cell<Option<fn(Done)>> = const { Cell::new(None) };
    static HOLDER: Cell<Option<fn() -> Option<String>>> = const { Cell::new(None) };
}

pub fn read_through(reader: fn(Done)) {
    READER.set(Some(reader));
}

pub fn read_text(cx: &mut App, done: impl FnOnce(Option<String>, &mut App) + 'static) {
    match READER.get() {
        Some(read) => read(Box::new(done)),
        None => {
            let text = cx.read_from_clipboard().and_then(|item| item.text());
            cx.defer(move |cx| done(text, cx));
        }
    }
}

pub fn read(cx: &mut App, done: impl FnOnce(Option<ClipboardItem>, &mut App) + 'static) {
    match READER.get() {
        Some(read) => read(Box::new(move |text, cx| {
            done(text.map(ClipboardItem::new_string), cx)
        })),
        None => {
            let item = cx.read_from_clipboard();
            cx.defer(move |cx| done(item, cx));
        }
    }
}

pub fn held_through(holder: fn() -> Option<String>) {
    HOLDER.set(Some(holder));
}

pub fn holds_own(cx: &App, text: &str) -> bool {
    match HOLDER.get() {
        Some(held) => held().as_deref() == Some(text),
        None => {
            cx.read_from_clipboard()
                .and_then(|item| item.text())
                .as_deref()
                == Some(text)
        }
    }
}
