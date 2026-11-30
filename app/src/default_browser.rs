use std::rc::Rc;

use gpui::{Context, SharedString};

pub trait System {
    fn is_default(&self) -> bool;
    fn make_default(&self);
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Os {
    Mac,
    Windows,
    Linux,
    Flatpak,
}

impl Os {
    pub fn current() -> Self {
        if cfg!(target_os = "macos") {
            Os::Mac
        } else if cfg!(target_os = "windows") {
            Os::Windows
        } else if std::path::Path::new("/.flatpak-info").exists() {
            Os::Flatpak
        } else {
            Os::Linux
        }
    }
}

pub struct DefaultBrowser {
    system: Rc<dyn System>,
    os: Os,
    default: bool,
}

impl DefaultBrowser {
    pub fn new(system: Rc<dyn System>, os: Os) -> Self {
        let default = system.is_default();
        Self {
            system,
            os,
            default,
        }
    }

    pub fn check(&mut self, cx: &mut Context<Self>) {
        let default = self.system.is_default();
        if default != self.default {
            self.default = default;
            cx.notify();
        }
    }

    pub fn is_default(&self) -> bool {
        self.default
    }

    pub fn title(&self) -> SharedString {
        match self.default {
            false => concat!("Make ", env!("PRODUCT_NAME"), " your default browser").into(),
            true => concat!(env!("PRODUCT_NAME"), " is your default browser").into(),
        }
    }

    pub fn detail(&self) -> SharedString {
        detail(self.os, self.default).into()
    }

    pub fn offers(&self) -> bool {
        offers(self.os, self.default)
    }

    pub fn make_default(&self) {
        if self.offers() {
            self.system.make_default();
        }
    }
}

pub fn detail(os: Os, default: bool) -> &'static str {
    match (os, default) {
        (Os::Mac, false) => {
            "macOS asks you first. You can change it back in System Settings › Desktop & Dock."
        }
        (Os::Mac, true) => "You can change it in System Settings › Desktop & Dock.",
        (Os::Windows, false) => concat!(
            "Windows opens Settings › Default apps, where you choose ",
            env!("PRODUCT_NAME"),
            "."
        ),
        (Os::Windows, true) => "You can change it in Settings › Default apps.",
        (Os::Linux, false) => {
            "Your desktop's setting changes at once. You can change it back in its settings \
             for default apps."
        }
        (Os::Linux, true) => "You can change it in your desktop's settings for default apps.",
        (Os::Flatpak, _) => {
            "Your desktop sets it, in GNOME Settings › Default Apps or KDE System Settings › \
             Default Applications."
        }
    }
}

pub fn offers(os: Os, default: bool) -> bool {
    !default && os != Os::Flatpak
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use gpui::{AppContext, Entity, TestAppContext};

    use super::{DefaultBrowser, Os, System};

    #[derive(Default)]
    struct Setting {
        default: Cell<bool>,
        asked: Cell<usize>,
    }

    impl System for Setting {
        fn is_default(&self) -> bool {
            self.default.get()
        }

        fn make_default(&self) {
            self.asked.set(self.asked.get() + 1);
        }
    }

    fn row(setting: &Rc<Setting>, cx: &mut TestAppContext) -> Entity<DefaultBrowser> {
        let system = setting.clone();
        cx.new(|_| DefaultBrowser::new(system, Os::Mac))
    }

    #[gpui::test]
    fn the_row_offers_until_the_user_says_yes(cx: &mut TestAppContext) {
        let setting = Rc::new(Setting::default());
        let row = row(&setting, cx);
        row.read_with(cx, |row, _| {
            assert!(!row.is_default());
            assert!(row.title().starts_with("Make "));
            row.make_default();
        });
        assert_eq!(setting.asked.get(), 1);
        row.update(cx, |row, cx| row.check(cx));
        row.read_with(cx, |row, _| assert!(!row.is_default()));
        setting.default.set(true);
        row.update(cx, |row, cx| row.check(cx));
        row.read_with(cx, |row, _| {
            assert!(row.is_default());
            assert!(row.title().ends_with(" is your default browser"));
            row.make_default();
        });
        assert_eq!(setting.asked.get(), 1);
    }

    #[gpui::test]
    fn the_row_follows_a_change_made_in_system_settings(cx: &mut TestAppContext) {
        let setting = Rc::new(Setting {
            default: Cell::new(true),
            ..Setting::default()
        });
        let row = row(&setting, cx);
        let redrawn = Rc::new(Cell::new(0));
        let _watch = cx.update(|cx| {
            let redrawn = redrawn.clone();
            cx.observe(&row, move |_, _| redrawn.set(redrawn.get() + 1))
        });
        row.update(cx, |row, cx| row.check(cx));
        assert_eq!(redrawn.get(), 0);
        setting.default.set(false);
        row.update(cx, |row, cx| row.check(cx));
        cx.run_until_parked();
        assert_eq!(redrawn.get(), 1);
        row.read_with(cx, |row, _| assert!(!row.is_default()));
    }

    #[gpui::test]
    fn each_system_says_its_own_way(cx: &mut TestAppContext) {
        let setting = Rc::new(Setting::default());
        let details = [Os::Mac, Os::Windows, Os::Linux, Os::Flatpak].map(|os| {
            let system = setting.clone();
            let row = cx.new(|_| DefaultBrowser::new(system, os));
            row.read_with(cx, |row, _| {
                assert_eq!(row.offers(), os != Os::Flatpak, "{os:?}");
                row.make_default();
                (os, row.detail())
            })
        });
        assert_eq!(setting.asked.get(), 3);
        let detail = |os| {
            details
                .iter()
                .find(|(each, _)| *each == os)
                .unwrap()
                .1
                .clone()
        };
        assert!(detail(Os::Mac).starts_with("macOS asks you first."));
        assert!(detail(Os::Windows).starts_with("Windows opens Settings › Default apps, where"));
        assert!(detail(Os::Linux).contains("changes at once"));
        assert!(detail(Os::Flatpak).contains("GNOME Settings › Default Apps"));
        assert!(detail(Os::Flatpak).contains("KDE System Settings › Default Applications"));
        for (os, text) in &details {
            let others = details.iter().filter(|(other, _)| other != os);
            assert!(
                others.into_iter().all(|(_, other)| other != text),
                "{os:?} shares its text"
            );
        }
    }
}
