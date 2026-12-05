#[cfg(test)]
thread_local! {
    static DRAWN: std::cell::RefCell<std::collections::HashMap<String, gpui::Bounds<gpui::Pixels>>> =
        std::cell::RefCell::default();
}
