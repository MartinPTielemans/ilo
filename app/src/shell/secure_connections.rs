use gpui::App;

use super::Shell;

impl Shell {
    pub fn secure_connections(&self) -> Option<bool> {
        let profile = self.shown_space()?.profile;
        self.browser.secure_connections(profile)
    }

    pub fn set_secure_connections(&self, on: bool, cx: &mut App) -> Option<bool> {
        let profile = self.shown_space()?.profile;
        self.browser.set_secure_connections(profile, on, cx);
        self.browser.secure_connections(profile)
    }
}
