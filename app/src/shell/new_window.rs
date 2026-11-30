use std::time::Instant;

use gpui::{Context, Window};

use crate::shell::{Command, Shell};

mod life;

use life::{Actions, Event, Life};

#[derive(Clone, Copy)]
pub(crate) struct Opening {
    asked: Instant,
    life: Life,
}

impl Shell {
    pub fn in_window_full_screen(&self) -> bool {
        (self.full_screen || self.browser.full_screen_now()) && !self.page_fullscreen
    }

    pub fn open_bar_when_shown(&mut self, asked: Instant, full_screen: bool, drawn: bool) {
        self.opening = Some(Opening {
            asked,
            life: life::start(full_screen, drawn),
        });
    }

    pub(super) fn step_opening(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Opening { asked, mut life }) = self.opening else {
            return;
        };
        if !window.is_visible() {
            return;
        }
        if life == Life::Open {
            if self.window_main {
                self.opening = None;
                if self.selected() == 0 {
                    open_bar(window, cx);
                }
            }
            return;
        }
        loop {
            let frame = Event::Frame {
                full_screen: self.full_screen,
                on_space: self.browser.on_active_space(),
            };
            let (next, mut actions) = life::step(life, frame);
            life = next;
            if actions.has(Actions::ASK) {
                let already = self.browser.enter_full_screen(cx);
                log!(
                    "browser: new window asked for full screen, already {}",
                    already as u8
                );
                let (next, answer) = life::step(life, Event::Asked { already });
                life = next;
                actions = actions | answer;
            }
            self.opening = (life != Life::Open).then_some(Opening { asked, life });
            if actions.has(Actions::FIRST_FRAME) {
                let ms = asked.elapsed().as_secs_f64() * 1000.;
                log!("browser: new window first frame at {ms:.1} ms");
            }
            if actions.has(Actions::TAKE) {
                self.set_full_screen(true, cx);
                life = self.opening.map_or(Life::Open, |opening| opening.life);
            }
            if actions.has(Actions::WENT) {
                log!("browser: new window went full screen");
            }
            if actions.has(Actions::OPEN_BAR) {
                if self.window_main {
                    open_bar(window, cx);
                } else {
                    self.opening = Some(Opening { asked, life });
                    log!("browser: new window bar waits for the user to come back");
                }
            }
            if actions.has(Actions::NEXT_FRAME) {
                window.request_animation_frame();
            }
            if !actions.has(Actions::AGAIN) {
                return;
            }
        }
    }

    pub(super) fn opening_heard(&mut self, full_screen: bool, cx: &mut Context<Self>) {
        let Some(opening) = self.opening.as_mut() else {
            return;
        };
        let (life, actions) = life::step(opening.life, Event::Heard { full_screen });
        opening.life = life;
        if actions.has(Actions::NEXT_FRAME) {
            cx.notify();
        }
    }
}

fn open_bar(window: &mut Window, cx: &mut Context<Shell>) {
    cx.defer_in(window, |shell, _, cx| {
        shell.run(Command::NewTab, "new window", cx)
    });
}

#[cfg(test)]
mod tests {
    use std::{rc::Rc, time::Instant};

    use gpui::{Entity, TestAppContext, VisualTestContext};

    use crate::shell::{Folders, Shell, recorder::Recorder};

    fn window(cx: &mut TestAppContext) -> (Entity<Shell>, &mut VisualTestContext, Rc<Recorder>) {
        let host = Rc::new(Recorder::default());
        let browser = host.clone();
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
        shell.update(cx, |shell, cx| {
            let space = (1, "Space".into(), None, 1, "".into(), "".into(), "".into());
            shell.set_spaces(vec![space], cx);
            shell.set_space(1, cx);
            shell.set_tabs(
                1,
                Vec::new(),
                Vec::new(),
                Vec::new(),
                Folders::default(),
                cx,
            );
        });
        cx.update(|window, _| window.activate_window());
        cx.run_until_parked();
        cx.update(|window, cx| window.blur(cx));
        host.take();
        (shell, cx, host)
    }

    fn in_field(shell: &Entity<Shell>, cx: &mut VisualTestContext, host: &Recorder) -> bool {
        assert!(
            host.command_bars.take().is_empty(),
            "the new window opened the floating bar over its field"
        );
        cx.update(|window, cx| {
            let resting = shell.read(cx).resting.as_ref().expect("no field");
            resting.bar.read(cx).field_focus(cx).is_focused(window)
        })
    }

    fn leave(cx: &mut VisualTestContext) {
        cx.update(|window, cx| window.blur(cx));
    }

    fn frame(cx: &mut VisualTestContext) {
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
    }

    #[gpui::test]
    fn a_new_window_puts_the_caret_in_its_field_once_its_drawn(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx);
        shell.update(cx, |shell, _| {
            shell.open_bar_when_shown(Instant::now(), false, false)
        });
        frame(cx);
        assert!(in_field(&shell, cx, &host), "the caret isn't in the field");
        assert!(
            shell.read_with(cx, |shell, _| !shell.new_tab),
            "New Tab took the bar's plate"
        );
        leave(cx);
        frame(cx);
        assert!(
            !in_field(&shell, cx, &host),
            "the field took the caret again on the next frame"
        );
    }

    #[gpui::test]
    fn a_new_window_left_before_its_field_takes_the_caret_on_coming_back(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx);
        shell.update(cx, |shell, cx| {
            shell.open_bar_when_shown(Instant::now(), false, false);
            shell.set_window_main(false, cx);
        });
        for _ in 0..2 {
            frame(cx);
        }
        assert!(
            !in_field(&shell, cx, &host),
            "the field took the keys of a window the user had left"
        );
        shell.update(cx, |shell, cx| shell.set_window_main(true, cx));
        frame(cx);
        assert!(
            in_field(&shell, cx, &host),
            "the caret wasn't in the field as the user came back"
        );
        leave(cx);
        shell.update(cx, |shell, cx| shell.set_window_main(false, cx));
        frame(cx);
        shell.update(cx, |shell, cx| shell.set_window_main(true, cx));
        frame(cx);
        assert!(
            !in_field(&shell, cx, &host),
            "the field took the caret again on another return"
        );
    }

    #[gpui::test]
    fn a_new_window_left_before_its_field_keeps_a_page_shown_since(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx);
        shell.update(cx, |shell, cx| {
            shell.open_bar_when_shown(Instant::now(), false, false);
            shell.set_window_main(false, cx);
        });
        frame(cx);
        shell.update(cx, |shell, cx| shell.set_selected(7, cx));
        cx.run_until_parked();
        shell.update(cx, |shell, cx| shell.set_window_main(true, cx));
        cx.run_until_parked();
        assert!(
            host.command_bars.take().is_empty(),
            "the bar opened over the page shown since"
        );
        assert!(
            shell.read_with(cx, |shell, _| shell.opening.is_none()),
            "the window still owes the caret"
        );
    }

    #[gpui::test]
    fn a_new_window_drawn_as_it_came_on_screen_puts_the_caret_in_its_field(
        cx: &mut TestAppContext,
    ) {
        let (shell, cx, host) = window(cx);
        shell.update(cx, |shell, _| {
            shell.open_bar_when_shown(Instant::now(), false, true)
        });
        for _ in 0..2 {
            frame(cx);
        }
        assert!(
            in_field(&shell, cx, &host),
            "the drawn window's caret isn't in its field"
        );
    }

    #[gpui::test]
    fn a_window_is_full_screen_for_cmd_n_before_the_shell_hears(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx);
        host.full_screen.set(true);
        assert!(
            shell.read_with(cx, |shell, _| shell.in_window_full_screen()),
            "the window full screen wasn't, until the shell heard"
        );
        shell.update(cx, |shell, _| shell.page_fullscreen = true);
        assert!(
            shell.read_with(cx, |shell, _| !shell.in_window_full_screen()),
            "the window full screen for a page was full screen of its own"
        );
    }

    #[gpui::test]
    fn a_new_window_from_full_screen_goes_full_screen_before_its_field(cx: &mut TestAppContext) {
        let (shell, cx, host) = window(cx);
        shell.update(cx, |shell, _| {
            shell.open_bar_when_shown(Instant::now(), true, false)
        });
        frame(cx);
        assert!(
            !in_field(&shell, cx, &host),
            "the field took the caret before the window went full screen"
        );
        assert_eq!(
            host.take()
                .iter()
                .filter(|call| *call == "enter full screen")
                .count(),
            1,
            "the window didn't ask once to go full screen"
        );
        frame(cx);
        assert!(
            !host.take().iter().any(|call| call == "enter full screen"),
            "it asked again"
        );
        shell.update(cx, |shell, cx| shell.set_full_screen(true, cx));
        frame(cx);
        assert!(
            in_field(&shell, cx, &host),
            "the caret wasn't in the field once it was full screen"
        );
    }

    #[gpui::test]
    fn a_new_window_already_full_screen_puts_the_caret_in_its_field_at_once(
        cx: &mut TestAppContext,
    ) {
        let (shell, cx, host) = window(cx);
        host.full_screen.set(true);
        shell.update(cx, |shell, _| {
            shell.open_bar_when_shown(Instant::now(), true, false)
        });
        frame(cx);
        assert!(
            in_field(&shell, cx, &host),
            "the field waited for a full screen the window had"
        );
        assert!(
            shell.read_with(cx, |shell, _| shell.full_screen),
            "the shell didn't take the full screen the window had"
        );
        assert_eq!(
            (host.take().iter())
                .filter(|call| *call == "enter full screen")
                .count(),
            1,
            "it didn't ask once whether the window was full screen"
        );
    }

    #[gpui::test]
    fn a_new_window_heard_full_screen_before_its_frame_puts_the_caret_in_its_field_at_once(
        cx: &mut TestAppContext,
    ) {
        let (shell, cx, host) = window(cx);
        shell.update(cx, |shell, cx| {
            shell.open_bar_when_shown(Instant::now(), true, false);
            shell.set_full_screen(true, cx);
        });
        frame(cx);
        assert!(
            in_field(&shell, cx, &host),
            "the field waited for a full screen the shell had"
        );
        assert!(
            !host.take().iter().any(|call| call == "enter full screen"),
            "it asked for a full screen it had"
        );
        assert!(
            shell.read_with(cx, |shell, _| shell.full_screen && shell.opening.is_none()),
            "the shell lost the full screen or kept waiting"
        );
    }

    #[gpui::test]
    fn the_empty_card_draws_nothing_under_the_bar(cx: &mut TestAppContext) {
        use crate::shell::{Command, empty::FADE};
        use std::time::Duration;
        let (shell, cx, _) = window(cx);
        shell.update(cx, |shell, cx| shell.set_welcome(cx));
        let later = |cx: &mut VisualTestContext| cx.executor().now() + Duration::from_secs(1);
        cx.update(|window, _| window.refresh());
        cx.run_until_parked();
        let shown = |cx: &mut VisualTestContext| {
            let at = later(cx);
            shell.read_with(cx, |shell, _| shell.card_opacity(at))
        };
        assert!(shown(cx) > 0.99, "the empty card didn't show");
        for opens in [Command::NewTab, Command::EditUrl] {
            shell.update(cx, |shell, cx| shell.run(opens, "sidebar", cx));
            assert_eq!(
                shown(cx),
                0.,
                "{opens:?}'s bar left the card's content under it"
            );
            let at = later(cx);
            assert!(
                shell.read_with(cx, |shell, _| shell.empty_opacity(at)) > 0.99,
                "the URL field's words went with the card under {opens:?}'s bar"
            );
            shell.update(cx, |shell, cx| shell.command_bar_dismissed(cx));
            let now = cx.executor().now();
            let back = shell.read_with(cx, |shell, _| shell.card_opacity(now));
            assert!(
                back < 0.5,
                "the card came back at once, not fading in: {back}"
            );
            let after = now + Duration::from_secs_f32(FADE * 2.);
            let faded = shell.read_with(cx, |shell, _| shell.card_opacity(after));
            assert!(
                faded > 0.99,
                "the card didn't come back once the bar had gone"
            );
        }
    }
}
