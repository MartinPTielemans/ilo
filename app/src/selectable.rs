// `closest` is adapted from GPUI's `TextLayout::index_for_position`, in Zed's
// crates/gpui/src/elements/text.rs (https://github.com/zed-industries/zed, commit
// b36b283021c48f1712714b8a0e2ad6ffb578920b). Copyright Zed Industries, Inc. Licensed under the
// Apache License, Version 2.0. Changes: the character boundary nearest the point rather than the
// glyph under it, and a point past the text its nearest end.

use std::{cell::RefCell, ops::Range, rc::Rc};

use gpui::{
    App, Bounds, CursorStyle, DispatchPhase, Element, ElementId, FocusHandle, GlobalElementId,
    HighlightStyle, Hitbox, HitboxBehavior, Hsla, InspectorElementId, InteractiveElement,
    IntoElement, LayoutId, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    Point, SharedString, StyledText, TextLayout, Window, accesskit, actions,
};

actions!(selectable, [Copy, SelectAll]);

pub const CONTEXT: &str = "SelectableText";

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        crate::shell::view_binding("cmd-c", Box::new(Copy), CONTEXT, cx),
        crate::shell::view_binding("cmd-a", Box::new(SelectAll), CONTEXT, cx),
    ]);
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct Spot {
    pub piece: usize,
    pub at: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Unit {
    Char,
    Word,
    Piece,
}

struct Drawn {
    group: u64,
    piece: usize,
    text: SharedString,
    layout: TextLayout,
    joins: &'static str,
}

struct Selected {
    group: u64,
    anchor: Spot,
    head: Spot,
    texts: Vec<(usize, SharedString)>,
}

impl Selected {
    fn ends(&self) -> (Spot, Spot) {
        (self.anchor.min(self.head), self.anchor.max(self.head))
    }

    fn within(&self, piece: usize, text: &str) -> Option<Range<usize>> {
        let (start, end) = self.ends();
        if piece < start.piece || piece > end.piece {
            return None;
        }
        let from = if piece == start.piece { start.at } else { 0 };
        let to = if piece == end.piece {
            end.at
        } else {
            text.len()
        };
        let (from, to) = (boundary(text, from), boundary(text, to));
        (from < to).then_some(from..to)
    }
}

struct Press {
    at: usize,
    glyph: Option<usize>,
    clicks: usize,
    shift: bool,
}

struct Drag {
    group: u64,
    unit: Unit,
    origin: (Spot, Spot),
    down: Spot,
    glyph: Option<usize>,
    moved: bool,
}

#[derive(Default)]
struct State {
    color: Hsla,
    drawn: Vec<Drawn>,
    selected: Option<Selected>,
    drag: Option<Drag>,
    last: Option<u64>,
    took: bool,
    hovered: Option<(u64, usize, Option<usize>)>,
    on_press: Option<Rc<dyn Fn(&mut Window, &mut App)>>,
}

impl State {
    fn group(&self, group: u64) -> Vec<&Drawn> {
        let mut drawn: Vec<&Drawn> = self.drawn.iter().filter(|d| d.group == group).collect();
        drawn.sort_by_key(|d| d.piece);
        drawn
    }

    fn hit(&self, group: u64, position: Point<Pixels>) -> Option<Spot> {
        let drawn = self.group(group);
        for (index, each) in drawn.iter().enumerate() {
            let bounds = each.layout.bounds();
            if position.y < bounds.bottom() {
                let beside = (drawn[index + 1..].iter())
                    .take_while(|next| {
                        let next = next.layout.bounds();
                        next.top() < bounds.bottom() && next.left() > bounds.left()
                    })
                    .filter(|next| next.layout.bounds().left() <= position.x)
                    .last();
                let each = beside.unwrap_or(each);
                let bounds = each.layout.bounds();
                let at = match position.y < bounds.top() {
                    true => 0,
                    false => closest(&each.layout, &each.text, position),
                };
                return Some(Spot {
                    piece: each.piece,
                    at,
                });
            }
        }
        drawn.last().map(|last| Spot {
            piece: last.piece,
            at: last.text.len(),
        })
    }

    fn text(&self, group: u64, piece: usize) -> Option<&SharedString> {
        (self.drawn.iter())
            .find(|d| d.group == group && d.piece == piece)
            .map(|d| &d.text)
    }

    fn check(&mut self, group: u64, piece: usize, text: &str) {
        let changed = self.selected.as_ref().is_some_and(|selected| {
            selected.group == group
                && (selected.texts.iter()).any(|(each, was)| *each == piece && was.as_ref() != text)
        });
        if changed {
            self.selected = None;
            self.drag = None;
        }
    }

    fn press(&mut self, group: u64, piece: usize, text: &str, press: Press) {
        let Press {
            at,
            glyph,
            clicks,
            shift,
        } = press;
        let down = Spot { piece, at };
        self.last = Some(group);
        self.took = false;
        if shift && let Some(selected) = self.selected.as_mut().filter(|s| s.group == group) {
            selected.head = down;
            let anchor = selected.anchor;
            self.drag = Some(Drag {
                group,
                unit: Unit::Char,
                origin: (anchor, anchor),
                down,
                glyph,
                moved: true,
            });
            return;
        }
        let (unit, range) = match clicks {
            0 | 1 => (Unit::Char, at..at),
            2 => (Unit::Word, crate::text_input::words::at(text, at, false)),
            _ => (Unit::Piece, 0..text.len()),
        };
        let (start, end) = (
            Spot {
                piece,
                at: range.start,
            },
            Spot {
                piece,
                at: range.end,
            },
        );
        let texts = (self.group(group).into_iter())
            .map(|d| (d.piece, d.text.clone()))
            .collect();
        self.selected = Some(Selected {
            group,
            anchor: start,
            head: end,
            texts,
        });
        self.drag = Some(Drag {
            group,
            unit,
            origin: (start, end),
            down,
            glyph,
            moved: clicks >= 2,
        });
    }

    fn drag_to(&mut self, position: Point<Pixels>) -> bool {
        let Some(drag) = &self.drag else { return false };
        let Some(spot) = self.hit(drag.group, position) else {
            return false;
        };
        let (unit, origin) = (drag.unit, drag.origin);
        let reach = match unit {
            Unit::Char => (spot, spot),
            Unit::Word => {
                let text = self
                    .text(drag.group, spot.piece)
                    .cloned()
                    .unwrap_or_default();
                let word = crate::text_input::words::at(&text, spot.at, false);
                (
                    Spot {
                        piece: spot.piece,
                        at: word.start,
                    },
                    Spot {
                        piece: spot.piece,
                        at: word.end,
                    },
                )
            }
            Unit::Piece => {
                let len = (self.text(drag.group, spot.piece)).map_or(0, |text| text.len());
                (
                    Spot {
                        piece: spot.piece,
                        at: 0,
                    },
                    Spot {
                        piece: spot.piece,
                        at: len,
                    },
                )
            }
        };
        let (anchor, head) = match reach.0 < origin.0 {
            true => (origin.1, reach.0),
            false => (origin.0, reach.1.max(origin.1)),
        };
        let Some(selected) = self.selected.as_mut() else {
            return false;
        };
        let changed = (selected.anchor, selected.head) != (anchor, head);
        (selected.anchor, selected.head) = (anchor, head);
        if let Some(drag) = self.drag.as_mut() {
            drag.moved |= spot != drag.down;
        }
        changed
    }

    fn release(&mut self) -> Option<Option<usize>> {
        let drag = self.drag.take()?;
        let empty = (self.selected.as_ref()).is_none_or(|s| s.anchor == s.head);
        self.took = drag.moved && !empty;
        if empty {
            self.selected = None;
        }
        (!drag.moved).then_some(drag.glyph)
    }
}

#[derive(Clone)]
pub struct Selection {
    state: Rc<RefCell<State>>,
    focus: FocusHandle,
}

impl Selection {
    pub fn new(cx: &mut App) -> Self {
        Self {
            state: Default::default(),
            focus: cx.focus_handle(),
        }
    }

    pub fn on_press(&self, press: impl Fn(&mut Window, &mut App) + 'static) {
        self.state.borrow_mut().on_press = Some(Rc::new(press));
    }

    pub fn begin_frame(&self, color: Hsla) {
        let mut state = self.state.borrow_mut();
        state.color = color;
        state.drawn.clear();
    }

    pub fn text(&self, group: u64, piece: usize, text: impl Into<SharedString>) -> SelectableText {
        SelectableText {
            selection: self.clone(),
            group,
            piece,
            text: text.into(),
            highlights: Vec::new(),
            links: Vec::new(),
            on_link: None,
            on_hover: None,
            styled: None,
            joins: "\n",
        }
    }

    pub fn keys<E: InteractiveElement>(&self, element: E) -> E {
        let (copy, all) = (self.clone(), self.clone());
        element
            .track_focus(&self.focus)
            .key_context(CONTEXT)
            .on_action(move |_: &Copy, _, cx| match copy.copied() {
                Some(text) => cx.write_to_clipboard(gpui::ClipboardItem::new_string(text)),
                None => cx.propagate(),
            })
            .on_action(move |_: &SelectAll, window, cx| match all.select_all() {
                true => window.refresh(),
                false => cx.propagate(),
            })
    }

    pub fn focus_handle(&self) -> &FocusHandle {
        &self.focus
    }

    pub fn copied(&self) -> Option<String> {
        let state = self.state.borrow();
        let selected = state.selected.as_ref()?;
        let (mut copied, mut joins) = (String::new(), "");
        for (piece, text) in &selected.texts {
            let Some(within) = selected.within(*piece, text) else {
                continue;
            };
            copied.push_str(joins);
            copied.push_str(&text[within]);
            joins = (state.drawn.iter())
                .find(|d| (d.group, d.piece) == (selected.group, *piece))
                .map_or("\n", |d| d.joins);
        }
        (!copied.is_empty()).then_some(copied)
    }

    pub fn select_all(&self) -> bool {
        let mut state = self.state.borrow_mut();
        let group = (state.selected.as_ref()).map(|s| s.group).or(state.last);
        let Some(group) = group else { return false };
        let drawn = state.group(group);
        let (Some(first), Some(last)) = (drawn.first(), drawn.last()) else {
            return false;
        };
        let selected = Selected {
            group,
            anchor: Spot {
                piece: first.piece,
                at: 0,
            },
            head: Spot {
                piece: last.piece,
                at: last.text.len(),
            },
            texts: drawn.iter().map(|d| (d.piece, d.text.clone())).collect(),
        };
        state.selected = Some(selected);
        true
    }

    pub fn selected(&self) -> Option<(u64, Spot, Spot)> {
        let state = self.state.borrow();
        let selected = state.selected.as_ref()?;
        let (start, end) = selected.ends();
        Some((selected.group, start, end))
    }

    pub fn took_press(&self) -> bool {
        self.state.borrow().took
    }

    #[cfg(test)]
    pub fn drawn(&self, group: u64, piece: usize) -> Option<TextLayout> {
        let state = self.state.borrow();
        (state.drawn.iter())
            .find(|d| (d.group, d.piece) == (group, piece))
            .map(|d| d.layout.clone())
    }

    #[cfg(test)]
    pub fn drawn_text(&self, group: u64, piece: usize) -> Option<SharedString> {
        self.state.borrow().text(group, piece).cloned()
    }

    pub fn clear(&self) {
        let mut state = self.state.borrow_mut();
        state.selected = None;
        state.drag = None;
    }
}

type OnLink = Rc<dyn Fn(usize, &mut Window, &mut App)>;
type OnHover = Rc<dyn Fn(Option<usize>, &MouseMoveEvent, &mut Window, &mut App)>;

pub struct SelectableText {
    selection: Selection,
    group: u64,
    piece: usize,
    text: SharedString,
    highlights: Vec<(Range<usize>, HighlightStyle)>,
    links: Vec<Range<usize>>,
    on_link: Option<OnLink>,
    on_hover: Option<OnHover>,
    styled: Option<StyledText>,
    joins: &'static str,
}

impl SelectableText {
    pub fn highlights(mut self, highlights: Vec<(Range<usize>, HighlightStyle)>) -> Self {
        self.highlights = highlights;
        self
    }

    pub fn joins(mut self, joins: &'static str) -> Self {
        self.joins = joins;
        self
    }

    pub fn links(
        mut self,
        links: Vec<Range<usize>>,
        open: impl Fn(usize, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.links = links;
        self.on_link = Some(Rc::new(open));
        self
    }

    pub fn on_hover(
        mut self,
        hover: impl Fn(Option<usize>, &MouseMoveEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_hover = Some(Rc::new(hover));
        self
    }
}

impl IntoElement for SelectableText {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

impl Element for SelectableText {
    type RequestLayoutState = ();
    type PrepaintState = Hitbox;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn a11y_role(&self) -> Option<accesskit::Role> {
        (!self.links.is_empty()).then_some(accesskit::Role::Label)
    }

    fn write_a11y_info(&self, node: &mut accesskit::Node) {
        if !self.links.is_empty() {
            node.set_value(self.text.to_string());
        }
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let (selected, color) = {
            let mut state = self.selection.state.borrow_mut();
            state.check(self.group, self.piece, &self.text);
            let selected = (state.selected.as_ref())
                .filter(|selected| selected.group == self.group)
                .and_then(|selected| selected.within(self.piece, &self.text));
            (selected, state.color)
        };
        let mut highlights = std::mem::take(&mut self.highlights);
        if let Some(selected) = selected {
            highlights = with_selection(highlights, selected, color);
        }
        let mut styled = StyledText::new(self.text.clone()).with_highlights(highlights);
        let (layout, ()) = styled.request_layout(None, inspector_id, window, cx);
        self.styled = Some(styled);
        (layout, ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Hitbox {
        let styled = self.styled.as_mut().expect("laid out");
        styled.prepaint(None, inspector_id, bounds, &mut (), window, cx);
        let drawn = Drawn {
            group: self.group,
            piece: self.piece,
            text: self.text.clone(),
            layout: styled.layout().clone(),
            joins: self.joins,
        };
        let mut state = self.selection.state.borrow_mut();
        state
            .drawn
            .retain(|d| (d.group, d.piece) != (drawn.group, drawn.piece));
        state.drawn.push(drawn);
        window.insert_hitbox(bounds, HitboxBehavior::Normal)
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        hitbox: &mut Hitbox,
        window: &mut Window,
        cx: &mut App,
    ) {
        let styled = self.styled.as_mut().expect("laid out");
        let layout = styled.layout().clone();
        let (group, piece) = (self.group, self.piece);
        let links = Rc::new(std::mem::take(&mut self.links));
        let link_at = {
            let links = links.clone();
            move |at: usize| links.iter().position(|link| link.contains(&at))
        };
        let pointed = (hitbox.is_hovered(window))
            .then(|| layout.index_for_position(window.mouse_position()).ok())
            .flatten();
        let cursor = match pointed.and_then(&link_at) {
            Some(_) => CursorStyle::PointingHand,
            None => CursorStyle::IBeam,
        };
        window.set_cursor_style(cursor, hitbox);

        let (dragging, selected_here) = {
            let state = self.selection.state.borrow();
            let dragging = (state.drag.as_ref())
                .is_some_and(|drag| drag.group == group && drag.down.piece == piece);
            let selected = (state.selected.as_ref()).is_some_and(|s| s.group == group);
            (dragging, selected)
        };

        window.on_mouse_event({
            let (selection, hitbox, layout) =
                (self.selection.clone(), hitbox.clone(), layout.clone());
            let text = self.text.clone();
            move |event: &MouseDownEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble
                    || event.button != MouseButton::Left
                    || !hitbox.is_hovered(window)
                {
                    return;
                }
                let press = Press {
                    at: closest(&layout, &text, event.position),
                    glyph: layout.index_for_position(event.position).ok(),
                    clicks: event.click_count,
                    shift: event.modifiers.shift,
                };
                let press = {
                    let mut state = selection.state.borrow_mut();
                    state.press(group, piece, &text, press);
                    state.on_press.clone()
                };
                window.focus(&selection.focus, cx);
                if let Some(press) = press {
                    press(window, cx);
                }
                window.refresh();
            }
        });

        if selected_here {
            let selection = self.selection.clone();
            window.on_mouse_event(move |event: &MouseDownEvent, phase, window, _| {
                if phase != DispatchPhase::Capture {
                    return;
                }
                let mut state = selection.state.borrow_mut();
                let inside =
                    (state.drawn.iter()).any(|d| d.layout.bounds().contains(&event.position));
                if !inside {
                    state.selected = None;
                    state.drag = None;
                    window.refresh();
                }
            });
        }

        if dragging {
            let selection = self.selection.clone();
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble || event.pressed_button != Some(MouseButton::Left)
                {
                    return;
                }
                cx.stop_propagation();
                if selection.state.borrow_mut().drag_to(event.position) {
                    window.refresh();
                }
            });
            let (selection, hitbox, layout) =
                (self.selection.clone(), hitbox.clone(), layout.clone());
            let open = self.on_link.clone();
            window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble || event.button != MouseButton::Left {
                    return;
                }
                let clicked = selection.state.borrow_mut().release();
                window.refresh();
                let link = (clicked.flatten())
                    .filter(|_| hitbox.is_hovered(window))
                    .and_then(|down| {
                        let up = layout.index_for_position(event.position).ok()?;
                        let link = link_at(down)?;
                        (link_at(up) == Some(link)).then_some(link)
                    });
                if let (Some(link), Some(open)) = (link, open.as_ref()) {
                    open(link, window, cx);
                }
            });
        }

        if let Some(hover) = self.on_hover.take() {
            let (selection, hitbox, layout) =
                (self.selection.clone(), hitbox.clone(), layout.clone());
            window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                if phase != DispatchPhase::Bubble || !hitbox.is_hovered(window) {
                    return;
                }
                let at = layout.index_for_position(event.position).ok();
                let changed = {
                    let mut state = selection.state.borrow_mut();
                    let now = Some((group, piece, at));
                    std::mem::replace(&mut state.hovered, now) != now
                };
                if changed {
                    hover(at, event, window, cx);
                }
            });
        }

        styled.paint(None, inspector_id, bounds, &mut (), &mut (), window, cx);
    }
}

fn with_selection(
    highlights: Vec<(Range<usize>, HighlightStyle)>,
    selected: Range<usize>,
    color: Hsla,
) -> Vec<(Range<usize>, HighlightStyle)> {
    let marked = |style: HighlightStyle| HighlightStyle {
        background_color: Some(color),
        ..style
    };
    let cut = |from: usize, to: usize| (from < to).then_some(from..to);
    let mut out = Vec::new();
    let mut at = selected.start;
    for (range, style) in highlights {
        out.extend(cut(range.start, range.end.min(selected.start)).map(|r| (r, style)));
        out.extend(cut(at, range.start.min(selected.end)).map(|r| (r, marked(Default::default()))));
        if let Some(over) = cut(range.start.max(selected.start), range.end.min(selected.end)) {
            at = over.end;
            out.push((over, marked(style)));
        }
        at = at.max(range.end.min(selected.end));
        out.extend(cut(range.start.max(selected.end), range.end).map(|r| (r, style)));
    }
    out.extend(cut(at, selected.end).map(|r| (r, marked(Default::default()))));
    out
}

fn closest(layout: &TextLayout, text: &str, position: Point<Pixels>) -> usize {
    let bounds = layout.bounds();
    if position.y < bounds.top() {
        return 0;
    }
    let line_height = layout.line_height();
    let mut origin = bounds.origin;
    let mut start = 0;
    for line in layout.line_layouts() {
        let bottom = origin.y + line.size(line_height).height;
        if position.y <= bottom {
            let within = (line.closest_index_for_position(position - origin, line_height))
                .unwrap_or_else(|at| at);
            let at = boundary(text, start + within);
            let before = text[..at].char_indices().next_back().map(|(i, _)| i);
            let nearer_before =
                before
                    .zip(layout.position_for_index(at))
                    .is_some_and(|(i, end)| {
                        (layout.position_for_index(i)).is_some_and(|start| {
                            start.y == end.y
                                && (position.x - start.x).abs() < (end.x - position.x).abs()
                        })
                    });
            return match nearer_before {
                true => before.unwrap(),
                false => at,
            };
        }
        origin.y = bottom;
        start += line.len() + 1;
    }
    text.len()
}

fn boundary(text: &str, at: usize) -> usize {
    let mut at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    at
}

#[cfg(test)]
mod tests;
