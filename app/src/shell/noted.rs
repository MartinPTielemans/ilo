#[cfg(test)]
thread_local! {
    static DRAWN: std::cell::RefCell<std::collections::HashMap<String, gpui::Bounds<gpui::Pixels>>> =
        std::cell::RefCell::default();
}

pub(super) fn noted(name: impl FnOnce() -> String) -> Option<gpui::Canvas<()>> {
    #[cfg(test)]
    {
        use gpui::Styled as _;
        let name = name();
        Some(
            gpui::canvas(
                |_, _, _| {},
                move |bounds, _, _, _| {
                    DRAWN.with_borrow_mut(|drawn| drawn.insert(name.clone(), bounds));
                },
            )
            .absolute()
            .inset_0(),
        )
    }
    #[cfg(not(test))]
    {
        let _ = name;
        None
    }
}

#[cfg(test)]
pub(super) fn drawn(name: &str) -> Option<gpui::Bounds<gpui::Pixels>> {
    DRAWN.with_borrow(|drawn| drawn.get(name).copied())
}

#[cfg(test)]
pub(super) fn forget() {
    DRAWN.with_borrow_mut(|drawn| drawn.clear());
}
