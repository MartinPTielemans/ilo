use gpui::{Context, canvas, div, prelude::*, px};

use super::{NAV_RADIUS, Shell};
use crate::tokens::shell::{KEYED, KEYED_RING};

impl Shell {
    pub(super) fn menu_reaches(&self) -> bool {
        self.menu_control
            && self.library.is_none()
            && !self.page_fullscreen
            && self.little().is_none()
    }

    pub(super) fn focus_menu(&mut self, from_page: bool, cx: &mut Context<Self>) {
        if self.keyed_menu.is_some() {
            return self.give_back_menu_keys("focus-menu", cx);
        }
        if !self.menu_reaches() {
            return;
        }
        if !self.dock(cx) && self.sidebar_hidden {
            self.toggle_sidebar(cx);
        }
        self.leave_keys("menu", cx);
        self.leave_strip("menu", cx);
        self.take_keyboard(cx);
        self.focus_keys = true;
        self.keyed_menu = Some(from_page);
        log!("browser: menu keyed");
        cx.notify();
    }

    pub(super) fn key_open_menu(&mut self, cx: &mut Context<Self>) -> bool {
        if self.leave_menu_keys("open", cx).is_none() {
            return false;
        }
        self.app_menu(cx);
        cx.defer(crate::menu::highlight_first);
        true
    }

    pub(super) fn give_back_menu_keys(&mut self, why: &str, cx: &mut Context<Self>) {
        if self.leave_menu_keys(why, cx) == Some(true) {
            self.browser.focus_page(cx);
        }
    }

    pub(super) fn leave_menu_keys(&mut self, why: &str, cx: &mut Context<Self>) -> Option<bool> {
        let from_page = self.keyed_menu.take();
        self.menu_ring_drawn.set(false);
        if from_page.is_some() {
            log!("browser: menu keys left by {why}");
            cx.notify();
        }
        from_page
    }

    pub(super) fn menu_ring(&self) -> Option<impl IntoElement + use<>> {
        let drawn = self.menu_ring_drawn.clone();
        let frame = crate::draws_logged().then(|| {
            canvas(
                move |bounds, _, _| {
                    if !drawn.replace(true) {
                        let (origin, size) = (bounds.origin, bounds.size);
                        log!(
                            "browser: menu ring at {} {} {} {}",
                            f32::from(origin.x),
                            f32::from(origin.y),
                            f32::from(size.width),
                            f32::from(size.height),
                        );
                    }
                },
                |_, _, _, _| {},
            )
        });
        self.keyed_menu.is_some().then(|| {
            div()
                .absolute()
                .inset_0()
                .rounded(px(NAV_RADIUS))
                .border(px(KEYED_RING))
                .border_color(self.palette.plate(KEYED))
                .children(frame.map(|frame| frame.absolute().size_full()))
        })
    }
}
