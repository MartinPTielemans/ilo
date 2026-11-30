use std::cell::{Cell, RefCell};
use std::rc::Rc;

use gpui::{
    Bounds, FocusHandle, FontWeight, Pixels, Rgba, ScrollHandle, SharedString, WeakFocusHandle,
    canvas, div, linear_color_stop, linear_gradient, point, prelude::*, px, rgba,
};

use crate::tokens::settings::{FADE, HELD_TITLE, PAGE_BOTTOM, PAGE_TOP, PAGE_X, TEXT_X};
use crate::tokens::shell::{CARD_INSET, CARD_RADIUS, LIGHT_OWN_PAGE, OWN_PAGE};

#[cfg(test)]
mod tests;

#[cfg(test)]
thread_local! {
    static PLANE: Cell<Option<(Bounds<Pixels>, Rgba)>> = const { Cell::new(None) };
}

#[derive(Default)]
pub struct Card {
    pub scroll: ScrollHandle,
    headings: Rc<RefCell<Vec<(SharedString, f32)>>>,
    top: Rc<Cell<f32>>,
    height: Rc<Cell<f32>>,
    revealing: Rc<Cell<bool>>,
    logged: RefCell<Option<SharedString>>,
    sight_logged: Rc<Cell<Option<(i32, i32)>>>,
    follow: Follow,
}

#[derive(Default)]
pub struct Follow {
    before: Rc<Cell<Option<Bounds<Pixels>>>>,
    followed: Rc<RefCell<Option<WeakFocusHandle>>>,
    placed: Rc<Cell<bool>>,
}

impl Follow {
    pub fn before(&self) -> gpui::Canvas<()> {
        let before = self.before.clone();
        canvas(
            |_, _, _| {},
            move |_, _, window, _| before.set(window.painted_focus_bounds()),
        )
        .absolute()
        .inset_0()
    }

    pub fn after(&self, scroll: ScrollHandle, top: f32, bottom: f32) -> gpui::Canvas<()> {
        let (before, followed) = (self.before.clone(), self.followed.clone());
        let placed = self.placed.clone();
        canvas(
            |_, _, _| {},
            move |view, _, window, cx| {
                let placed = placed.replace(false);
                let focus = window.painted_focus_bounds();
                let Some(control) = focus.filter(|_| focus != before.get()) else {
                    followed.replace(None);
                    return;
                };
                let focused = window.focused(cx);
                let kept = followed.replace(focused.as_ref().map(FocusHandle::downgrade));
                let same = match (&kept, &focused) {
                    (Some(kept), Some(focused)) => kept == focused,
                    (kept, focused) => kept.is_none() && focused.is_none(),
                };
                if same || placed {
                    return;
                }
                let by = into_sight(view, control, top, bottom);
                if by != 0. {
                    let most = f32::from(scroll.max_offset().y);
                    let mut offset = (f32::from(scroll.offset().y) + by).clamp(-most, 0.);
                    if by > 0. && offset > -top {
                        offset = 0.;
                    } else if by < 0. && offset < bottom - most {
                        offset = -most;
                    }
                    scroll.set_offset(point(px(0.), px(offset)));
                    window.request_animation_frame();
                }
            },
        )
        .absolute()
        .inset_0()
    }
}

fn into_sight(view: Bounds<Pixels>, control: Bounds<Pixels>, top: f32, bottom: f32) -> f32 {
    let (from, to) = (
        f32::from(view.origin.y) + top,
        f32::from(view.bottom()) - bottom,
    );
    let (y, end) = (f32::from(control.origin.y), f32::from(control.bottom()));
    if y <= from && end >= to {
        0.
    } else if y < from {
        from - y
    } else if end > to {
        -(end - to).min(y - from)
    } else {
        0.
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Paging {
    Down,
    Up,
    Top,
    Bottom,
}

impl Paging {
    pub fn space(keys: &gpui::Keystroke) -> Option<Paging> {
        let held = keys.modifiers.platform || keys.modifiers.control || keys.modifiers.alt;
        (keys.key == "space" && !held).then_some(match keys.modifiers.shift {
            true => Paging::Up,
            false => Paging::Down,
        })
    }
}

pub struct Colors {
    pub line: Rgba,
    pub name: Rgba,
    pub heading: Rgba,
}

impl Card {
    pub fn reset(&self) {
        self.scroll.set_offset(point(px(0.), px(0.)));
        self.headings.borrow_mut().clear();
    }

    pub fn mark(&self, heading: SharedString) -> gpui::Canvas<()> {
        let headings = self.headings.clone();
        canvas(
            |_, _, _| {},
            move |bounds, _, _, _| {
                headings
                    .borrow_mut()
                    .push((heading.clone(), f32::from(bounds.origin.y)));
            },
        )
        .absolute()
        .inset_0()
    }

    pub fn reveal_next(&self) {
        self.revealing.set(true);
    }

    pub fn page(&self, to: Paging) -> bool {
        let (offset, most) = (
            f32::from(self.scroll.offset().y),
            f32::from(self.scroll.max_offset().y),
        );
        let sight = (self.height.get() - HELD_TITLE - FADE).max(0.);
        let next = match to {
            Paging::Down => offset - sight,
            Paging::Up => offset + sight,
            Paging::Top => 0.,
            Paging::Bottom => -most,
        }
        .clamp(-most, 0.);
        if next == offset {
            return false;
        }
        self.scroll.set_offset(point(px(0.), px(next)));
        true
    }

    pub fn reveal(&self) -> gpui::Canvas<()> {
        let (scroll, top, height) = (self.scroll.clone(), self.top.clone(), self.height.clone());
        let (revealing, placed) = (self.revealing.clone(), self.follow.placed.clone());
        canvas(
            |_, _, _| {},
            move |bounds, _, window, _| {
                if !revealing.replace(false) {
                    return;
                }
                let (row, card) = (f32::from(bounds.origin.y), top.get());
                let bottom = row + f32::from(bounds.size.height);
                if row >= card + HELD_TITLE && bottom <= card + height.get() - FADE {
                    return;
                }
                let offset = f32::from(scroll.offset().y) - (row - card - HELD_TITLE - PAGE_TOP);
                let most = f32::from(scroll.max_offset().y);
                scroll.set_offset(point(px(0.), px(offset.clamp(-most, 0.))));
                placed.set(true);
                window.refresh();
            },
        )
        .absolute()
        .inset_0()
    }

    pub fn held(&self, section: &str) -> Option<SharedString> {
        if f32::from(self.scroll.offset().y) >= 0. {
            return None;
        }
        let under = self.top.get() + HELD_TITLE;
        let headings = self.headings.borrow();
        let passed = headings.iter().filter(|(_, y)| *y < under).next_back();
        Some(match passed {
            Some((heading, _)) => format!("{section} › {heading}").into(),
            None => section.to_string().into(),
        })
    }

    pub fn draw(
        &self,
        section: &str,
        page: impl IntoElement,
        dark: bool,
        colors: Colors,
    ) -> gpui::Div {
        let offset = self.scroll.offset();
        let most = f32::from(self.scroll.max_offset().y);
        let kept = px(f32::from(offset.y).clamp(-most, 0.));
        if kept != offset.y {
            self.scroll.set_offset(point(offset.x, kept));
        }
        let held = self.held(section);
        if *self.logged.borrow() != held {
            crate::log!(
                "browser: settings held {}",
                held.as_deref().unwrap_or("none")
            );
            self.logged.replace(held.clone());
        }
        self.headings.borrow_mut().clear();
        let fill = rgba(if dark { OWN_PAGE } else { LIGHT_OWN_PAGE });
        let (offset, max) = (self.scroll.offset().y, self.scroll.max_offset().y);
        let shows = (held.is_some(), -offset < max - px(1.));
        let scroll = self.scroll.clone();
        let after = canvas(
            |_, _, _| {},
            move |_, _, window, _| {
                let (offset, max) = (scroll.offset().y, scroll.max_offset().y);
                if (f32::from(offset) < 0., -offset < max - px(1.)) != shows {
                    window.request_animation_frame();
                }
            },
        )
        .absolute()
        .inset_0();
        let held = held.map(|held| {
            let (name, heading) = match held.split_once(" › ") {
                Some((name, heading)) => (name.to_string(), Some(format!(" › {heading}"))),
                None => (held.to_string(), None),
            };
            div()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .h(px(HELD_TITLE))
                .px(px(PAGE_X + TEXT_X))
                .flex()
                .items_center()
                .bg(fill)
                .border_b_1()
                .border_color(colors.line)
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(colors.name)
                        .child(name),
                )
                .children(heading.map(|heading| {
                    div()
                        .min_w_0()
                        .truncate()
                        .text_color(colors.heading)
                        .child(heading)
                }))
        });
        let fade = shows.1.then(|| {
            div()
                .absolute()
                .left_0()
                .right_0()
                .bottom_0()
                .h(px(FADE))
                .bg(linear_gradient(
                    180.,
                    linear_color_stop(fill.opacity(0.), 0.),
                    linear_color_stop(fill, 1.),
                ))
        });
        let (top, height) = (self.top.clone(), self.height.clone());
        let sight_logged = self.sight_logged.clone();
        let at = canvas(
            |_, _, _| {},
            move |bounds, _, _, _| {
                #[cfg(test)]
                PLANE.set(Some((bounds, fill)));
                top.set(f32::from(bounds.origin.y));
                height.set(f32::from(bounds.size.height));
                let card = f32::from(bounds.origin.y);
                let (held, more) = shows;
                let sight = (
                    (card + if held { HELD_TITLE } else { 0. }).round() as i32,
                    (card + f32::from(bounds.size.height) - if more { FADE } else { 0. }).round()
                        as i32,
                );
                if sight_logged.replace(Some(sight)) != Some(sight) {
                    crate::log!("browser: settings card shows {} to {}", sight.0, sight.1);
                }
            },
        )
        .absolute()
        .inset_0();
        div()
            .flex_1()
            .min_w_0()
            .mt(px(CARD_INSET))
            .mr(px(CARD_INSET))
            .mb(px(CARD_INSET))
            .relative()
            .rounded(px(CARD_RADIUS))
            .bg(fill)
            .overflow_hidden()
            .child(at)
            .child(self.follow.before())
            .child(
                div()
                    .id("card")
                    .tab_group()
                    .tab_index(2)
                    .tab_stop(false)
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .pt(px(PAGE_TOP))
                    .pb(px(PAGE_BOTTOM))
                    .px(px(PAGE_X))
                    .child(page),
            )
            .child(after)
            .child(self.follow.after(self.scroll.clone(), HELD_TITLE, FADE))
            .children(held)
            .children(fade)
    }
}
