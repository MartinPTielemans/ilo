use gpui::SharedString;

#[derive(Default)]
pub struct Suggestion {
    pub url: String,
    pub text: SharedString,
}
