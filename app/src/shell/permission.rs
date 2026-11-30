use std::{cell::Cell, rc::Rc};

use gpui::{
    Bounds, Context, Div, FontWeight, Pixels, SharedString, Stateful, canvas, div, prelude::*, px,
    svg,
};

use super::{
    CARD_INSET, NAV, NAV_RADIUS, PLATE_INSET, Shell, TITLE, URL_FIELD, URL_FIELD_HEIGHT,
    URL_FIELD_TOP,
};
use crate::tokens::shell::LITTLE_BAR;
use crate::{
    palette::{Palette, STATE_HOVERED, STATE_PRESSED},
    settling::Settling,
};

use crate::elevation::Level;
use crate::tokens::shell::permission::BUTTON_GAP;
use crate::tokens::shell::permission::BUTTON_HEIGHT;
pub(super) use crate::tokens::shell::permission::BUTTONS_TOP;
use crate::tokens::shell::permission::CLOSE;
use crate::tokens::shell::permission::CLOSE_GLYPH;
use crate::tokens::shell::permission::CLOSE_INSET;
use crate::tokens::shell::permission::DETAIL;
use crate::tokens::shell::permission::GAP;
use crate::tokens::shell::permission::LINE;
use crate::tokens::shell::permission::PADDING;
use crate::tokens::shell::permission::RADIUS;
use crate::tokens::text;
pub(super) const BESIDE_CLOSE: f32 = CLOSE + CLOSE_INSET - PADDING;

#[derive(Clone, PartialEq, Debug)]
pub struct Question {
    pub site: SharedString,
    pub permissions: Vec<SharedString>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Answer {
    Allow,
    Block,
    Dismiss,
}

impl Shell {
    pub fn set_question(&mut self, tab: u64, question: Option<Question>, cx: &mut Context<Self>) {
        let changed = self.questions.get(&tab) != question.as_ref();
        match question {
            Some(question) => self.questions.insert(tab, question),
            None => self.questions.remove(&tab),
        };
        self.note_waits(tab, cx);
        if tab == self.selected && changed {
            self.question_settling.replace(None);
        }
        if tab == self.selected && self.question().is_some() && self.can_reveal() {
            self.set_revealed(true, cx);
        }
        cx.notify();
    }

    pub(super) fn question(&self) -> Option<&Question> {
        self.questions.get(&self.selected)
    }

    fn answer(&mut self, answer: Answer, cx: &mut Context<Self>) {
        let tab = self.selected;
        let settled = (self.question_settling.borrow().as_ref())
            .is_some_and(|(shown, settling)| *shown == tab && settling.settled(cx));
        if answer != Answer::Dismiss && !settled {
            return;
        }
        if self.questions.remove(&tab).is_some() {
            self.note_waits(tab, cx);
            self.browser.answer_permission(tab, answer, cx);
            cx.notify();
        }
    }

    pub(super) fn question_card(&self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let Some(question) = self.question() else {
            self.question_drawn.set(None);
            self.question_settling.replace(None);
            return None;
        };
        let mut settling = self.question_settling.borrow_mut();
        if settling
            .as_ref()
            .is_none_or(|(shown, _)| *shown != self.selected)
        {
            let mut started = Settling::default();
            started.start(format!("question {}", self.selected), cx);
            *settling = Some((self.selected, started));
        }
        drop(settling);
        let button = |id: &'static str, label: &'static str, answer: Answer| {
            card_button(&self.palette, id, label)
                .on_click(cx.listener(move |shell, _, _, cx| shell.answer(answer, cx)))
        };
        let close = card_close(&self.palette, "question-close")
            .on_click(cx.listener(|shell, _, _, cx| shell.answer(Answer::Dismiss, cx)));
        let listener = card_listener("question", &self.question_drawn, self.selected);
        Some(
            self.plate("question")
                .child(listener)
                .child(
                    div()
                        .pr(px(BESIDE_CLOSE))
                        .text_color(self.palette.text(TITLE))
                        .font_weight(FontWeight::MEDIUM)
                        .child(crate::address_wrap::text(&format!(
                            "{} wants\u{a0}to",
                            question.site
                        ))),
                )
                .children(question.permissions.iter().map(|permission| {
                    div()
                        .text_color(self.palette.on_overlay(DETAIL))
                        .child(permission.clone())
                }))
                .child(
                    div()
                        .mt(px(BUTTONS_TOP))
                        .flex()
                        .gap(px(BUTTON_GAP))
                        .child(button("question-block", "Block", Answer::Block))
                        .child(button("question-allow", "Allow", Answer::Allow)),
                )
                .child(close),
        )
    }
}

pub(super) fn card_close(palette: &Palette, id: &'static str) -> Stateful<Div> {
    div()
        .id(id)
        .absolute()
        .top(px(CLOSE_INSET))
        .right(px(CLOSE_INSET))
        .size(px(CLOSE))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(NAV_RADIUS))
        .hover(|style| style.bg(palette.plate(STATE_HOVERED)))
        .active(|style| style.bg(palette.plate(STATE_PRESSED)))
        .child(
            svg()
                .path("icons/x.svg")
                .size(px(CLOSE_GLYPH))
                .text_color(palette.glyph(NAV)),
        )
}

pub(super) fn card_button(
    palette: &Palette,
    id: impl Into<gpui::ElementId>,
    label: impl IntoElement,
) -> Stateful<Div> {
    card_button_as(palette, id, label, Look::Quiet)
}

pub(super) fn card_button_wrapping(
    palette: &Palette,
    id: impl Into<gpui::ElementId>,
    label: impl Into<gpui::SharedString>,
) -> Stateful<Div> {
    card_button(palette, id, div().min_w_0().child(label.into())).min_w_0()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Look {
    Primary,
    Quiet,
    Text,
}

pub(super) fn card_button_as(
    palette: &Palette,
    id: impl Into<gpui::ElementId>,
    label: impl IntoElement,
    look: Look,
) -> Stateful<Div> {
    let button = div()
        .id(id)
        .flex_1()
        .min_h(px(BUTTON_HEIGHT))
        .py(px((BUTTON_HEIGHT - LINE) / 2.))
        .px(px(BUTTON_GAP))
        .flex()
        .items_center()
        .justify_center()
        .text_center()
        .rounded(px(NAV_RADIUS))
        .font_weight(FontWeight::MEDIUM);
    let (hovered, pressed) = (palette.accent_hovered(), palette.accent_pressed());
    match look {
        Look::Quiet => button
            .bg(palette.plate(URL_FIELD))
            .hover(|style| style.bg(palette.state(URL_FIELD, STATE_HOVERED)))
            .active(|style| style.bg(palette.state(URL_FIELD, STATE_PRESSED)))
            .text_color(palette.text(TITLE)),
        Look::Primary => button
            .bg(palette.accent)
            .hover(move |style| style.bg(hovered))
            .active(move |style| style.bg(pressed))
            .text_color(palette.accent_label),
        Look::Text => button
            .hover(|style| style.bg(palette.plate(STATE_HOVERED)))
            .active(|style| style.bg(palette.plate(STATE_PRESSED)))
            .text_color(palette.text(TITLE)),
    }
    .child(label)
}

impl Shell {
    pub(super) fn plate_at(&self) -> (f32, f32) {
        match self.little.is_some() {
            true => (LITTLE_BAR, CARD_INSET),
            false => (URL_FIELD_TOP + URL_FIELD_HEIGHT + GAP, PLATE_INSET),
        }
    }

    pub(super) fn plate(&self, id: &'static str) -> Stateful<Div> {
        let (top, left) = self.plate_at();
        div()
            .id(id)
            .absolute()
            .top(px(top))
            .left(px(left))
            .w(px(self.width() - 2. * PLATE_INSET))
            .p(px(PADDING))
            .rounded(px(RADIUS))
            .bg(self.window_fill())
            .border_1()
            .border_color(Level::Popover.rim())
            .shadow(Level::Popover.shadow())
            .block_mouse_except_scroll()
            .text_size(px(text::BODY))
            .line_height(px(LINE))
    }
}

pub(super) fn card_listener(
    what: &'static str,
    drawn: &Rc<Cell<Option<Bounds<Pixels>>>>,
    tab: u64,
) -> impl IntoElement + use<> {
    let drawn = drawn.clone();
    canvas(
        move |bounds, window, _| {
            if logged_at(what, &drawn, tab, bounds) {
                window.on_next_frame(|window, _| window.refresh());
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

pub(super) fn part_listener(
    what: String,
    drawn: &Rc<Cell<Option<Bounds<Pixels>>>>,
    tab: u64,
) -> impl IntoElement + use<> {
    let drawn = drawn.clone();
    canvas(
        move |bounds, _, _| {
            logged_at(&what, &drawn, tab, bounds);
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

pub(super) fn logged_at(
    what: &str,
    drawn: &Rc<Cell<Option<Bounds<Pixels>>>>,
    tab: u64,
    bounds: Bounds<Pixels>,
) -> bool {
    if drawn.get() == Some(bounds) {
        return false;
    }
    drawn.set(Some(bounds));
    log!(
        "browser: {what} {tab} at {:.0} {:.0} {:.0} {:.0}",
        f32::from(bounds.origin.x),
        f32::from(bounds.origin.y),
        f32::from(bounds.size.width),
        f32::from(bounds.size.height)
    );
    true
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc};

    use gpui::{
        Bounds, Context, IntoElement, Modifiers, ParentElement, Pixels, Point, Render, Styled,
        TestAppContext, Window, canvas, div, point, px,
    };

    use super::{BUTTON_HEIGHT, LINE, card_button_wrapping};
    use crate::{
        palette::Palette,
        settling::SETTLING,
        shell::{Folders, Question, Shell, recorder::Recorder},
    };

    #[gpui::test]
    fn the_card_takes_no_answer_for_good_for_its_first_moment(cx: &mut TestAppContext) {
        let host = Rc::new(Recorder::default());
        let browser = host.clone();
        let (shell, cx) = cx.add_window_view(|_, cx| Shell::new(browser, cx));
        let ask = |shell: &mut Shell, cx: &mut gpui::Context<Shell>| {
            let permissions = vec!["Use your camera".into()];
            shell.set_question(
                10,
                Some(Question {
                    site: "example.com".into(),
                    permissions,
                }),
                cx,
            );
        };
        shell.update(cx, |shell, cx| {
            let space = (1, "Space".into(), None, 1, "".into(), "".into(), "".into());
            shell.set_spaces(vec![space], cx);
            shell.set_space(1, cx);
            shell.set_tabs(1, Vec::new(), vec![10], Vec::new(), Folders::default(), cx);
            shell.set_selected(10, cx);
            ask(shell, cx);
        });
        cx.run_until_parked();
        let at = |shell: &Shell| -> (Point<Pixels>, Point<Pixels>) {
            let card = shell
                .question_drawn
                .get()
                .expect("the question wasn't drawn");
            let (right, bottom) = (
                card.origin.x + card.size.width,
                card.origin.y + card.size.height,
            );
            let allow = point(card.origin.x + card.size.width * 0.75, bottom - px(26.));
            (allow, point(right - px(18.), card.origin.y + px(18.)))
        };
        let (allow, close) = shell.read_with(cx, |shell, _| at(shell));
        host.take();
        cx.simulate_click(allow, Modifiers::none());
        cx.run_until_parked();
        assert_eq!(host.take(), Vec::<String>::new());
        cx.executor().advance_clock(SETTLING);
        cx.simulate_click(allow, Modifiers::none());
        cx.run_until_parked();
        assert_eq!(host.take(), ["answer 10 Allow"]);
        shell.update(cx, |shell, cx| ask(shell, cx));
        cx.run_until_parked();
        cx.simulate_click(allow, Modifiers::none());
        cx.run_until_parked();
        assert_eq!(host.take(), Vec::<String>::new());
        cx.simulate_click(close, Modifiers::none());
        cx.run_until_parked();
        assert_eq!(host.take(), ["answer 10 Dismiss"]);
    }

    #[gpui::test]
    fn a_buttons_long_label_wraps_inside_its_row(cx: &mut TestAppContext) {
        const ROW: f32 = 120.;
        struct Row(Rc<Cell<Option<Bounds<Pixels>>>>);
        impl Render for Row {
            fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
                let drawn = self.0.clone();
                let probe = canvas(move |bounds, _, _| drawn.set(Some(bounds)), |_, _, _, _| {});
                let label = "Open in Default Browser, not private";
                let button = card_button_wrapping(&Palette::default(), "button", label);
                div()
                    .w(px(ROW))
                    .flex()
                    .items_start()
                    .child(button.child(probe.absolute().size_full()))
            }
        }
        let drawn = Rc::new(Cell::new(None));
        let (_, cx) = cx.add_window_view(|_, _| Row(drawn.clone()));
        cx.run_until_parked();
        let button = drawn.get().expect("the button wasn't drawn");
        assert!(
            button.size.width <= px(ROW),
            "the button ran past its row: {button:?}"
        );
        assert!(
            button.size.height >= px(BUTTON_HEIGHT + LINE),
            "the long label didn't wrap: {button:?}"
        );
    }
}
