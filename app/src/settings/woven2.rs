use std::rc::Rc;

use browser::default_browser::System as _;
use browser::settings_column::Section;
use browser::woven2_settings::{self, AppHost, AppSwitch, Services};
use gpui::{App, SharedString};

struct Glue;

impl AppHost for Glue {
    fn switch(&self, which: AppSwitch, cx: &App) -> bool {
        match which {
            AppSwitch::CleanLinks => super::clean_links_on(cx),
            AppSwitch::PinnedInNumberKeys => super::shell::user_keys(cx).favorites_numbered(),
            AppSwitch::LastTabOnNine => super::shell::user_keys(cx).last_tab_ninth(),
            AppSwitch::SignInPeek => crate::sign_in_close::sign_in_close(),
        }
    }

    fn set_switch(&self, which: AppSwitch, on: bool, cx: &mut App) {
        match which {
            AppSwitch::CleanLinks => super::set_clean_links(on, cx),
            AppSwitch::PinnedInNumberKeys => super::set_favorites_numbered(on, cx),
            AppSwitch::LastTabOnNine => super::set_last_tab_ninth(on, cx),
            AppSwitch::SignInPeek => super::set_sign_in_close(on, cx),
        }
    }

    fn show_classic(&self, section: Section, row: SharedString, cx: &mut App) {
        super::show_row(section, row, cx);
    }

    fn appearance_changed(&self, cx: &mut App) {
        super::look_followed(cx);
    }

    fn is_default_browser(&self) -> bool {
        super::System.is_default()
    }

    fn make_default_browser(&self) {
        super::System.make_default();
    }

    fn front_space(&self, cx: &App) -> u64 {
        super::front_shell().map_or(0, |shell| shell.read(cx).space())
    }
}

pub fn open(cx: &mut App) {
    let services = Services {
        app: Rc::new(Glue),
        account: super::browser_account(),
        link_rules: Rc::new(crate::link_rules_host::CoreLinkRules),
    };
    woven2_settings::open_settings_window(services, cx);
}
