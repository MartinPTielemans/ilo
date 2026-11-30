use std::collections::HashMap;

use gpui::{
    AnyElement, App, Context, MouseButton, MouseDownEvent, MouseUpEvent, Point, div, prelude::*, px,
};

#[cfg(test)]
use gpui::canvas;

use super::{
    Command, FOOTER_HEIGHT, LIST_TOP, PLATE_INSET, Shell, TILE_HEIGHT, URL_FIELD_HEIGHT,
    URL_FIELD_TOP, drag::in_sidebar,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum AtRest {
    Field,
    CopyUrl,
    SiteControls,
    DevTools,
    Action,
    Tile(u64),
}

impl Shell {
    pub(super) fn top_offset(&self) -> f32 {
        let pages = self.pages();
        match pages.len() {
            0 | 1 => 0.,
            _ => pages
                .iter()
                .find(|&&(space, _)| space == self.space)
                .map_or(0., |&(_, x)| x),
        }
    }

    pub(super) fn with_page(&self, part: impl IntoElement) -> AnyElement {
        let x = self.top_offset();
        if x == 0. {
            return part.into_any_element();
        }
        let page = div()
            .absolute()
            .top_0()
            .bottom_0()
            .left(px(x))
            .w(px(self.width()))
            .child(part);
        div()
            .absolute()
            .size_full()
            .overflow_hidden()
            .child(page)
            .into_any_element()
    }

    pub(super) fn beside_pages(&self, cx: &App) -> Vec<gpui::Div> {
        let width = self.width();
        let pages = self
            .pages()
            .into_iter()
            .filter(|&(space, _)| space != self.space);
        pages
            .filter_map(|(space, x)| {
                let space = self.spaces.iter().find(|other| other.id == space)?;
                let tab = self.browser.space_tab(space.id);
                let favorites = self.favorites_of(space);
                let rows = div()
                    .absolute()
                    .top(px(self.list_top_with(favorites.len())))
                    .left_0()
                    .w(px(width))
                    .bottom(px(FOOTER_HEIGHT))
                    .overflow_hidden()
                    .child(self.still_page(space, 0., cx));
                let page = div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .left(px(x))
                    .w(px(width))
                    .child(self.still_url_field(tab))
                    .child(rows)
                    .children(self.still_tiles(&favorites, tab, cx));
                Some(div().absolute().size_full().overflow_hidden().child(page))
            })
            .collect()
    }

    fn top_at(&self, at: Point<f32>, x: f32, tiles: &HashMap<u64, [f32; 3]>) -> Option<AtRest> {
        let width = self.width();
        if !(0. ..width).contains(&at.x) {
            return None;
        }
        let x = at.x - x;
        let field = (URL_FIELD_TOP..URL_FIELD_TOP + URL_FIELD_HEIGHT).contains(&at.y);
        if field && (PLATE_INSET..width - PLATE_INSET).contains(&x) {
            return Some(self.field_part_at(x - PLATE_INSET));
        }
        let top = self.tiles_top();
        let mut tiles = tiles.iter().filter(|_| at.y >= LIST_TOP);
        tiles.find_map(|(&tab, &[left, tile_top, tile_width])| {
            let over = (left..left + tile_width).contains(&x)
                && (top + tile_top..top + tile_top + TILE_HEIGHT).contains(&at.y);
            over.then_some(AtRest::Tile(tab))
        })
    }

    pub(super) fn press_top_at_rest(
        &mut self,
        event: &MouseDownEvent,
        cx: &mut Context<Self>,
    ) -> bool {
        let busy = self.swipe.is_some() || self.form().is_some() || self.renaming.is_some();
        if busy || self.dragging().is_some() || (self.settle.is_some() && self.drag.is_some()) {
            return false;
        }
        let resting = self.resting_tiles();
        let at = in_sidebar(event.position, self.sidebar_origin.get());
        let (rest, drawn) = {
            let (x, tiles) = &*self.drawn_top.borrow();
            if *x == 0. && *tiles == resting {
                return false;
            }
            (self.top_at(at, 0., &resting), self.top_at(at, *x, tiles))
        };
        match (rest, event.button) {
            (None, _) if drawn.is_none() => return false,
            (None, _) => self.browser.tooltip(None, cx),
            (Some(AtRest::Tile(tab)), MouseButton::Left) => self.pressed_tile(tab, event, cx),
            (Some(AtRest::Tile(tab)), MouseButton::Right) => self.tab_menu(tab, event.position, cx),
            (Some(AtRest::Field), MouseButton::Left) => self.pressed_bar_target(cx),
            (Some(AtRest::SiteControls), MouseButton::Left) => {
                self.run(Command::SiteControls, "sidebar", cx)
            }
            (Some(AtRest::CopyUrl | AtRest::DevTools), MouseButton::Left) => {}
            _ => return false,
        }
        self.rest_press = rest.filter(|_| event.button == MouseButton::Left);
        true
    }

    pub(super) fn release_at_rest(&mut self, event: &MouseUpEvent, cx: &mut Context<Self>) {
        let Some(pressed) = self.rest_press.take() else {
            return;
        };
        let at = in_sidebar(event.position, self.sidebar_origin.get());
        let resting = self.resting_tiles();
        if event.button != MouseButton::Left || self.top_at(at, 0., &resting) != Some(pressed) {
            return;
        }
        match pressed {
            AtRest::Field => self.clicked_bar_target(Command::EditUrl, "sidebar", cx),
            AtRest::CopyUrl => self.copy_url_from_button(cx),
            AtRest::DevTools => self.run(Command::DevTools, "sidebar", cx),
            AtRest::Tile(tab) => self.clicked_tile(tab, cx),
            AtRest::SiteControls | AtRest::Action => {}
        }
    }

    #[cfg(test)]
    pub(super) fn beside_framed(&self, tab: u64, outset: f32) -> impl IntoElement + use<> {
        let frames = self.beside_frames.clone();
        canvas(
            move |bounds, _, _| _ = frames.borrow_mut().insert(tab, bounds),
            |_, _, _, _| {},
        )
        .absolute()
        .inset(px(-outset))
    }
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;
    use std::time::Duration;

    use gpui::{
        Entity, Modifiers, MouseButton, Point, TestAppContext, VisualTestContext, point, px,
    };

    use super::AtRest;
    use crate::shell::{
        PLATE_INSET, Shell, TILE_HEIGHT, URL_FIELD_HEIGHT, URL_FIELD_TOP, recorder::Recorder,
    };

    fn sliding_back(
        cx: &mut TestAppContext,
    ) -> (Entity<Shell>, Rc<Recorder>, &mut VisualTestContext) {
        let host = Rc::new(Recorder::default());
        let browser = host.clone();
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
        shell.update(cx, |shell, cx| {
            let space = |id: u64| {
                (
                    id,
                    format!("Space {id}").into(),
                    None,
                    id,
                    "".into(),
                    "".into(),
                    "".into(),
                )
            };
            shell.set_spaces(vec![space(1), space(2)], cx);
            shell.set_favorites(vec![(10, 1), (11, 1), (20, 2)], cx);
            shell.set_space(2, cx);
            if let Some(settle) = &mut shell.settle {
                settle.start -= Duration::from_secs(1);
            }
        });
        cx.run_until_parked();
        shell.update(cx, |shell, cx| shell.set_space(1, cx));
        cx.run_until_parked();
        assert!(
            shell.read_with(cx, |shell, _| shell.settle.is_some()),
            "the Space didn't slide"
        );
        host.take();
        (shell, host, cx)
    }

    fn slide_until(
        shell: &Entity<Shell>,
        cx: &mut VisualTestContext,
        at: Point<f32>,
        rest: AtRest,
        drawn: Option<AtRest>,
    ) {
        loop {
            let found = shell.read_with(cx, |shell, _| {
                let (x, tiles) = &*shell.drawn_top.borrow();
                let rests = shell.top_at(at, 0., &shell.resting_tiles());
                assert_eq!(rests, Some(rest), "the press isn't where it rests");
                shell.top_at(at, *x, tiles) == drawn && *x != 0.
            });
            if found {
                return;
            }
            shell.update(cx, |shell, cx| {
                let settle = shell.settle.as_mut().expect("the slide ended first");
                settle.start -= Duration::from_millis(4);
                cx.notify();
            });
            cx.run_until_parked();
        }
    }

    fn click_mid_slide(shell: &Entity<Shell>, cx: &mut VisualTestContext, at: Point<f32>) {
        let origin = shell.read_with(cx, |shell, _| shell.sidebar_origin.get());
        let at = origin + point(px(at.x), px(at.y));
        cx.simulate_mouse_move(at, None, Modifiers::none());
        cx.simulate_mouse_down(at, MouseButton::Left, Modifiers::none());
        shell.update(cx, |shell, cx| {
            if let Some(settle) = &mut shell.settle {
                settle.start -= Duration::from_millis(48);
            }
            cx.notify();
        });
        cx.run_until_parked();
        cx.simulate_mouse_up(at, MouseButton::Left, Modifiers::none());
        cx.run_until_parked();
    }

    #[gpui::test]
    fn a_click_while_spaces_slide_shows_the_favorite_at_rest(cx: &mut TestAppContext) {
        let (shell, host, cx) = sliding_back(cx);
        let at = shell.read_with(cx, |shell, _| {
            let [left, top, width] = shell.resting_tiles()[&10];
            point(
                left + width / 2.,
                shell.tiles_top() + top + TILE_HEIGHT / 2.,
            )
        });
        slide_until(&shell, cx, at, AtRest::Tile(10), Some(AtRest::Tile(11)));
        click_mid_slide(&shell, cx, at);
        let calls = host.take();
        assert!(calls.contains(&"select 10".to_string()), "{calls:?}");
        assert!(!calls.contains(&"select 11".to_string()), "{calls:?}");
    }

    #[gpui::test]
    fn a_click_while_spaces_slide_opens_the_url_field_at_rest(cx: &mut TestAppContext) {
        let (shell, host, cx) = sliding_back(cx);
        let at = shell.read_with(cx, |shell, _| {
            point(
                shell.width() - PLATE_INSET - 8.,
                URL_FIELD_TOP + URL_FIELD_HEIGHT / 2.,
            )
        });
        slide_until(&shell, cx, at, AtRest::Field, None);
        host.command_bars.borrow_mut().clear();
        click_mid_slide(&shell, cx, at);
        assert!(
            cx.update(|window, cx| shell.read(cx).field_asked(window, cx)),
            "the click mid-slide wasn't the shown Space's field's"
        );
        assert!(host.command_bars.borrow().is_empty());
    }
}
