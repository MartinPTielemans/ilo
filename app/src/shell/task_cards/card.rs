use gpui::{
    AnyElement, FontWeight, Hsla, MouseButton, SharedString, Window, canvas, div, prelude::*, px,
    rgb,
};

use super::glyph::{self, Mark, MarkInks, State};
use super::{Form, SLOT, Shell, clock, drawn_listener};
use crate::agents::Step;
use crate::agents::task::{Card, Dot, NEEDS_YOU, Wait};
use crate::agents::tier::{Pause, Why};
use crate::motion::LOOP;
use crate::palette::Palette;
use crate::shell::knot::Knot;
use crate::shell::noted::noted;
use crate::shell::page_ends::StripStop;
use crate::shell::{PLATE_INSET, Slot, TILE, TITLE, dashed_plate};
use crate::tokens::shell::CLOSE_RIGHT;
use crate::tokens::shell::task::SLOT_DASH;
use crate::tokens::shell::task_card::{
    DOT, FROM_INK, FROM_MARK, GLYPH, GLYPH_GAP, LINE_X, NEEDS_LINE, ON_PRIMARY, ON_PRIMARY_LIGHT,
    RADIUS, TEXT_2, TEXT_2_LIGHT, TITLE_LINE,
};
use crate::tokens::text;

#[cfg(test)]
thread_local! {
    pub(in crate::shell) static LINES: std::cell::RefCell<Vec<(SharedString, Form)>> =
        const { std::cell::RefCell::new(Vec::new()) };
    pub(in crate::shell) static KNOTS: std::cell::RefCell<Vec<(SharedString, Option<f32>)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

fn at_site(words: &str, site: &str) -> SharedString {
    match site.is_empty() {
        true => words.into(),
        false => format!("{words} · {site}").into(),
    }
}

fn waiting(wait: Wait, site: &str) -> SharedString {
    match wait {
        Wait::Asked => "Asked a question".into(),
        Wait::Step(Step::SignIn) | Wait::Refused(Why::SignIn, _) => at_site("Sign in", site),
        Wait::Step(Step::Files { many: false }) => at_site("Choose a file", site),
        Wait::Step(Step::Files { many: true }) => at_site("Choose files", site),
        Wait::Step(Step::HandOff) => at_site("Your step", site),
        Wait::Paused(pause) => match pause {
            Pause::Order => "Paused before an order",
            Pause::Paying => "Paused before paying",
            Pause::Message => "Paused before sending",
            Pause::Download => "Paused before downloading",
            Pause::Discard => "Paused before discarding text",
        }
        .into(),
        Wait::Refused(Why::SignInSensitive, _) => at_site("Sensitive site", site),
        Wait::Refused(Why::Fenced | Why::Never, _) => at_site(NEEDS_YOU, site),
        Wait::Refused(_, Some(level)) => format!("Needs {}", level.label()).into(),
        Wait::Refused(_, None) => "Needs more access".into(),
        Wait::Step(Step::Back) | Wait::Other => at_site(NEEDS_YOU, site),
    }
}

pub(super) const UNREAD: &str = "Unread";

pub(super) const THREAD: &str = "Thread";

pub(super) const ARCHIVE_THREAD: &str = "Archive Thread";

pub(super) fn spoken(card: &Card, form: Form, site: &str) -> SharedString {
    match form {
        Form::Working => card.word.after_name().into(),
        Form::Waits => second_line(card, form, site),
        Form::Unseen => UNREAD.into(),
        Form::Rest => SharedString::default(),
    }
}

pub(super) fn second_line(card: &Card, form: Form, site: &str) -> SharedString {
    match form {
        Form::Waits => waiting(card.wait, site),
        _ => SharedString::default(),
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Look {
    pub(super) mark: Option<Mark>,
    pub(super) needs: bool,
    pub(super) dot: bool,
    pub(super) from: bool,
}

pub(in crate::shell) fn from_mark(palette: &Palette) -> impl IntoElement + use<> {
    let colour = Hsla::from(palette.ink).opacity(FROM_INK);
    canvas(
        |_, _, _| {},
        move |bounds, _, window, _| glyph::paint_from_mark(bounds, colour, window),
    )
    .flex_none()
    .size(px(FROM_MARK))
}

pub(super) fn outside(card: &Card) -> bool {
    !card.replies
}

pub(super) fn look(card: &Card, form: Form) -> Look {
    Look {
        mark: mark(card.dot),
        needs: form == Form::Waits,
        dot: form == Form::Unseen,
        from: outside(card),
    }
}

pub(super) fn says(form: Form) -> Option<Knot> {
    match form {
        Form::Working => Some(Knot::Working),
        Form::Waits => Some(Knot::Waiting),
        Form::Unseen | Form::Rest => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Framed {
    Own,
    Plain,
}

fn mark(dot: Dot) -> Option<Mark> {
    match dot {
        Dot::Working => Some(Mark::Ring { turns: 0. }),
        Dot::Waiting => Some(Mark::Pause),
        Dot::Done | Dot::Ended => None,
    }
}

impl Shell {
    fn mark_inks(&self) -> MarkInks {
        MarkInks {
            ink: Hsla::from(self.palette.ink),
            on_primary: self.on_primary(),
            needs_you: Hsla::from(self.palette.needs_you),
        }
    }

    fn on_primary(&self) -> Hsla {
        rgb(self.palette.toned(ON_PRIMARY, ON_PRIMARY_LIGHT)).into()
    }

    fn ring_turns(&self) -> f32 {
        match self.task_list.still {
            true => 0.,
            false => {
                let gone = clock().saturating_duration_since(self.task_list.epoch);
                (gone.as_secs_f32() / LOOP).fract()
            }
        }
    }

    pub(super) fn card_mark(&self, dot: Dot) -> AnyElement {
        let mark = match mark(dot) {
            Some(Mark::Ring { .. }) => Mark::Ring {
                turns: self.ring_turns(),
            },
            Some(mark) => mark,
            None => {
                let look = glyph::Look::of(State::from(dot));
                let inks = self.glyph_inks();
                let paint = move |bounds, _, window: &mut Window, _: &mut gpui::App| {
                    glyph::paint(look, bounds, inks, false, window)
                };
                return canvas(|_, _, _| {}, paint)
                    .flex_none()
                    .size(px(GLYPH))
                    .into_any_element();
            }
        };
        self.mark_canvas(mark)
    }

    pub(super) fn mark_canvas(&self, mark: Mark) -> AnyElement {
        let inks = self.mark_inks();
        canvas(
            |_, _, _| {},
            move |bounds, _, window, _| glyph::paint_mark(mark, bounds, inks, window),
        )
        .flex_none()
        .size(px(GLYPH))
        .into_any_element()
    }

    fn rest_ink(&self) -> Hsla {
        let palette = &self.palette;
        palette.text(palette.toned(TEXT_2, TEXT_2_LIGHT))
    }

    pub(in crate::shell) fn task_card(&self, n: u64, cx: &mut Context<Self>) -> AnyElement {
        let placed = (self.shown_space())
            .and_then(|space| space.placed.iter().find(|card| card.n == n))
            .cloned();
        let block = div()
            .id(("task-card", n))
            .flex_none()
            .relative()
            .top(px(self.slide(Slot::Task(n))));
        let Some(placed) = placed else {
            return block.into_any_element();
        };
        let block = block.h(px(placed.room));
        if n == SLOT {
            return (block.px(px(PLATE_INSET)))
                .child(self.slot_plate())
                .into_any_element();
        }
        let Some(card) = self
            .task_cards
            .iter()
            .find(|card| card.agent == placed.agent)
        else {
            return block.px(px(PLATE_INSET)).into_any_element();
        };
        let framed = self.card_framed(card);
        let block = block.px(px(PLATE_INSET));
        let now = clock();
        let coming = self.task_list.coming.get(&card.agent);
        let rest = self.slide(Slot::Task(n)) == 0. && coming.is_none_or(|ease| !ease.moving(now));
        let opacity = coming.map_or(1., |ease| ease.at(now));
        let agent = card.agent.clone();
        let hovered = self.task_list.hovered == Some(n) && !self.page_keyed;
        let close = hovered.then(|| self.thread_close(n, agent.clone(), cx));
        let body = self.card_line_with(card, placed.form, framed == Framed::Own, close);
        let mut name = card.title.to_string();
        if outside(card) {
            name = format!("{name}, {}", card.name);
        }
        let said = self.said(card, placed.form);
        if !said.is_empty() {
            name = format!("{name}, {said}");
        }
        let name = SharedString::from(name);
        let tip = outside(card).then(|| card.name.clone());
        let frame = div()
            .id(("task-plate", n))
            .relative()
            .h(px(placed.room))
            .rounded(px(RADIUS))
            .opacity(opacity)
            .cursor_pointer();
        let frame = match framed {
            Framed::Own => {
                let look = crate::shell::pane::Pane {
                    tone: self.palette.tone,
                    glow: None,
                    hovered: 0.,
                };
                let shape = crate::shell::pane::pane(look, RADIUS, 1.);
                frame.child(div().absolute().inset_0().child(shape))
            }
            Framed::Plain => {
                let hover = self.palette.hovered_row();
                frame.hover(move |style| style.bg(hover))
            }
        };
        let taking = self
            .drag
            .as_ref()
            .is_some_and(|drag| drag.onto_card == Some(n));
        let frame = match taking {
            true => frame.bg(self.palette.hovered_row()),
            false => frame,
        };
        let drawn = drawn_listener(
            &self.task_list.plates_drawn,
            &self.task_list.rested,
            n,
            rest,
        );
        let frame = self
            .strip_stop(frame, StripStop::Header(n), name, RADIUS)
            .when(self.a11y, |frame| {
                frame.a11y_synthetic_children(|builder| {
                    builder.parent_node().set_role_description(THREAD)
                })
            })
            .child(drawn)
            .child(body)
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .on_mouse_down(
                MouseButton::Right,
                cx.listener({
                    let agent = agent.clone();
                    move |shell, event: &gpui::MouseDownEvent, _, cx| {
                        cx.stop_propagation();
                        shell.thread_menu(agent.clone(), event.position, cx)
                    }
                }),
            )
            .on_hover(cx.listener(move |shell, hovered: &bool, _, cx| {
                shell.hover_thread(n, *hovered, cx);
                let Some(tip) = &tip else { return };
                let drawn = shell.task_list.plates_drawn.borrow().get(&n).copied();
                let tip = drawn.filter(|_| *hovered).map(|frame| {
                    let anchor = crate::tooltip::Anchor::under(frame, shell.viewport);
                    (crate::tooltip::Tip::named(tip.clone()), anchor)
                });
                shell.hover_tip(tip, cx);
            }))
            .on_click(cx.listener(move |shell, _, _, cx| {
                log!("browser: command show-task via task card");
                shell.show_line(agent.clone(), cx)
            }));
        block.child(frame).into_any_element()
    }

    fn hover_thread(&mut self, n: u64, hovered: bool, cx: &mut Context<Self>) {
        let list = &mut self.task_list;
        match hovered {
            true => list.hovered = Some(n),
            false if list.hovered == Some(n) => list.hovered = None,
            false => return,
        }
        cx.notify();
    }

    fn thread_close(
        &self,
        n: u64,
        agent: SharedString,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<gpui::Div> {
        let glyph = crate::shell::assets::bars_path(45.);
        self.row_end_button(("close-thread", n), ARCHIVE_THREAD, glyph, &self.palette)
            .mr(px(CLOSE_RIGHT - LINE_X))
            .on_click(cx.listener(move |shell, _, _, cx| {
                cx.stop_propagation();
                log!("browser: command archive-thread via sidebar");
                shell.dismiss_task(agent.clone(), cx)
            }))
    }

    pub(in crate::shell) fn thread_menu(
        &mut self,
        agent: SharedString,
        position: gpui::Point<gpui::Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.end_hovers(cx);
        let action: crate::shell::menus::MenuAction = Box::new(move |shell, cx| {
            log!("browser: command archive-thread via thread menu");
            shell.dismiss_task(agent.clone(), cx)
        });
        let items = vec![(crate::shell::MenuEntry::new(ARCHIVE_THREAD, true), action)];
        self.show_menu(items, position, None, cx);
    }

    pub(super) fn card_framed(&self, card: &Card) -> Framed {
        match self.beside_page_area() && self.talk_agent().as_ref() == Some(&card.agent) {
            true => Framed::Own,
            false => Framed::Plain,
        }
    }

    fn said(&self, card: &Card, form: Form) -> SharedString {
        let site = self.waiting_site(card);
        spoken(card, form, &site)
    }

    fn waiting_site(&self, card: &Card) -> String {
        (self.waiting_page(card))
            .map(|tab| crate::agents::site(&self.page(tab).url))
            .unwrap_or_default()
    }

    fn slot_plate(&self) -> impl IntoElement + use<> {
        let (fill, dashed) = self.landing_slot(clock());
        let dashes = (dashed > 0.).then(|| {
            let color = self.palette.glyph(SLOT_DASH);
            dashed_plate(color.opacity(dashed), RADIUS)
                .absolute()
                .inset_0()
        });
        let rest = !self.task_list.fill.moving(clock());
        let drawn = drawn_listener(
            &self.task_list.plates_drawn,
            &self.task_list.rested,
            SLOT,
            rest,
        );
        div()
            .relative()
            .h(px(super::slot_room()))
            .rounded(px(RADIUS))
            .bg(self.palette.plate(TILE).opacity(fill))
            .children(dashes)
            .child(drawn)
    }

    fn card_title(&self, card: &Card, weight: FontWeight, ink: Hsla) -> impl IntoElement + use<> {
        div()
            .flex_1()
            .min_w_0()
            .truncate()
            .text_size(px(text::BODY))
            .line_height(px(TITLE_LINE))
            .font_weight(weight)
            .text_color(ink)
            .children(noted({
                let n = super::number(&card.agent);
                move || format!("title task-{n}")
            }))
            .child(card.title.clone())
    }

    pub(in crate::shell) fn card_line(&self, card: &Card, form: Form, shown: bool) -> AnyElement {
        self.card_line_with(card, form, shown, None)
    }

    fn card_line_with(
        &self,
        card: &Card,
        form: Form,
        shown: bool,
        close: Option<gpui::Stateful<gpui::Div>>,
    ) -> AnyElement {
        #[cfg(test)]
        LINES.with_borrow_mut(|lines| lines.push((card.title.clone(), form)));
        let weight = match shown {
            true => FontWeight::SEMIBOLD,
            false => FontWeight::NORMAL,
        };
        let ink = match form == Form::Rest && !shown {
            true => self.rest_ink(),
            false => self.palette.text(TITLE),
        };
        let dot = match form {
            Form::Unseen => Some(Hsla::from(self.palette.ink)),
            Form::Waits if !outside(card) => Some(Hsla::from(self.palette.needs_you)),
            _ => None,
        }
        .filter(|_| close.is_none());
        let n = super::number(&card.agent);
        let dot = dot.map(|ink| {
            (div().flex_none().size(px(DOT)).rounded_full().bg(ink))
                .children(noted(move || format!("dot task-{n}")))
        });
        let from = outside(card).then(|| from_mark(&self.palette));
        let mark = match outside(card) {
            true => self.card_mark(card.dot),
            false => {
                let strength = (self.task_list.knots.borrow_mut())
                    .entry(card.agent.clone())
                    .or_default()
                    .strength(says(form), clock(), !self.task_list.still);
                #[cfg(test)]
                KNOTS.with_borrow_mut(|knots| knots.push((card.agent.clone(), strength)));
                (div().flex_none())
                    .child(crate::shell::knot::listed(&self.palette, ink, strength))
                    .children(noted(move || format!("knot task-{n}")))
                    .into_any_element()
            }
        };
        let first = div()
            .h(px(TITLE_LINE))
            .flex()
            .items_center()
            .gap(px(GLYPH_GAP))
            .child(mark)
            .child(self.card_title(card, weight, ink))
            .children(dot)
            .children(from)
            .children(close);
        let needs = look(card, form).needs.then(|| {
            let words = second_line(card, form, &self.waiting_site(card));
            div()
                .h(px(NEEDS_LINE))
                .pl(px(GLYPH + GLYPH_GAP))
                .truncate()
                .text_size(px(text::SMALL))
                .line_height(px(NEEDS_LINE))
                .text_color(Hsla::from(self.palette.needs_you))
                .child(words)
        });
        div()
            .size_full()
            .px(px(LINE_X))
            .flex()
            .flex_col()
            .justify_center()
            .child(first)
            .children(needs)
            .into_any_element()
    }
}
