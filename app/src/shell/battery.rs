use std::rc::Rc;
use std::time::Duration;

use gpui::{App, Context};

use super::Shell;

const NOTICE_TIME: Duration = Duration::from_millis(4800);

pub fn notice(percent: i32) -> String {
    match percent {
        0.. => format!("Battery Saver is on at {percent}%"),
        _ => "Battery Saver is on".into(),
    }
}

pub const TURNED_OFF: &str = "Battery Saver is off until you plug in";

pub const PAUSED: &str = "Paused to save battery";

impl Shell {
    pub fn set_battery_saver(&mut self, on: Option<i32>, cx: &mut Context<Self>) {
        if self.battery_saver == on {
            return;
        }
        if on.is_none() && self.battery_leaf_drawn.take().is_some() {
            log!("browser: battery saver leaf hidden");
        }
        self.battery_saver = on;
        cx.notify();
    }

    pub fn battery_saver(&self) -> Option<i32> {
        self.battery_saver
    }

    pub fn show_battery_notice(&mut self, cx: &mut Context<Self>) {
        let Some(percent) = self.battery_saver else {
            return;
        };
        let shell = cx.entity().downgrade();
        let off = Rc::new(move |cx: &mut App| {
            shell
                .update(cx, |shell, cx| shell.turn_off_battery_saver(cx))
                .ok();
        });
        self.browser.toast_button(
            &notice(percent),
            ("Turn Off", "turn off battery saver"),
            off,
            NOTICE_TIME,
            cx,
        );
    }

    pub(super) fn turn_off_battery_saver(&mut self, cx: &mut Context<Self>) {
        if self.battery_saver.is_none() {
            return;
        }
        self.browser.battery_saver_off_for_now(cx);
        self.browser.toast(TURNED_OFF, None, NOTICE_TIME, cx);
    }

    pub fn set_tab_frozen(&mut self, tab: u64, frozen: bool, cx: &mut Context<Self>) {
        let changed = match frozen {
            true => self.frozen.insert(tab),
            false => self.frozen.remove(&tab),
        };
        if changed {
            cx.notify();
        }
    }

    pub(super) fn frozen(&self, tab: u64) -> bool {
        self.frozen.contains(&tab)
    }
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::*;
    use crate::hover_card;
    use crate::shell::{Command, Folders, Page, drag::detents::shell_with};

    #[gpui::test]
    fn the_notice_turns_battery_saver_off_for_now(cx: &mut TestAppContext) {
        let (shell, host) = shell_with(cx, &[], &[1], Folders::default());
        let offered = |cx: &mut TestAppContext| {
            shell.read_with(cx, |shell, _| shell.offers(Command::TurnOffBatterySaver))
        };
        assert!(!offered(cx), "Turn Off offered with Battery Saver off");
        shell.update(cx, |shell, cx| {
            shell.set_battery_saver(Some(19), cx);
            shell.show_battery_notice(cx);
        });
        assert!(offered(cx), "Turn Off not offered with Battery Saver on");
        assert_eq!(host.toasts.take(), ["Battery Saver is on at 19%"]);
        let (label, run) = host.toast_run.take().expect("the notice has no button");
        assert_eq!(label, "Turn Off");
        cx.update(|cx| run(cx));
        assert!(
            host.take()
                .contains(&"battery saver off for now".to_owned())
        );
        assert_eq!(host.toasts.take(), [TURNED_OFF]);
        shell.update(cx, |shell, cx| shell.set_battery_saver(None, cx));
        assert!(!offered(cx), "Turn Off offered once Battery Saver's off");
    }

    #[gpui::test]
    fn the_command_bar_turns_battery_saver_off_for_now(cx: &mut TestAppContext) {
        let (shell, host) = shell_with(cx, &[], &[1], Folders::default());
        shell.update(cx, |shell, cx| {
            shell.set_battery_saver(Some(12), cx);
            shell.run(Command::TurnOffBatterySaver, "ui", cx);
        });
        assert!(
            host.take()
                .contains(&"battery saver off for now".to_owned())
        );
        assert_eq!(host.toasts.take(), [TURNED_OFF]);
    }

    #[gpui::test]
    fn a_frozen_tabs_card_says_its_paused(cx: &mut TestAppContext) {
        let (shell, host) = shell_with(cx, &[], &[1, 2], Folders::default());
        shell.update(cx, |shell, cx| {
            let page = Page {
                url: "https://busy.test/".into(),
                ..Default::default()
            };
            shell.set_page(2, page, cx);
        });
        let paused = |cx: &mut TestAppContext| {
            shell.read_with(cx, |shell, _| shell.card(2).map(|card| card.paused))
        };
        assert_eq!(paused(cx), Some(false));
        shell.update(cx, |shell, cx| {
            shell.card_event(2, hover_card::Event::Shown, cx)
        });
        assert!(host.take().contains(&"card picture 2".to_owned()));
        shell.update(cx, |shell, cx| shell.set_tab_frozen(2, true, cx));
        assert_eq!(paused(cx), Some(true));
        host.take();
        shell.update(cx, |shell, cx| {
            shell.card_event(2, hover_card::Event::Shown, cx)
        });
        assert!(
            !host
                .take()
                .iter()
                .any(|call| call.starts_with("card picture")),
            "the frozen page's card took its picture again"
        );
        shell.update(cx, |shell, cx| shell.set_tab_frozen(2, false, cx));
        assert_eq!(paused(cx), Some(false));
    }

    #[test]
    fn the_notice_says_the_percent_once_the_battery_is_read() {
        assert_eq!(notice(19), "Battery Saver is on at 19%");
        assert_eq!(notice(-1), "Battery Saver is on");
    }
}
