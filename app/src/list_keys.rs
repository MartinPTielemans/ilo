use std::time::{Duration, Instant};

use gpui::{App, KeyDownEvent, Window};

const TYPE_RESET: Duration = Duration::from_millis(1000);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Vertical,
    Horizontal,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ends {
    Stop,
    Wrap,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    To(usize),
    Choose(usize),
    Type(char),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListKeys {
    pub axis: Axis,
    pub ends: Ends,
    pub follows: bool,
    pub types: bool,
}

impl ListKeys {
    pub const fn list(axis: Axis, ends: Ends) -> Self {
        Self {
            axis,
            ends,
            follows: false,
            types: false,
        }
    }

    pub const fn radio(axis: Axis, ends: Ends) -> Self {
        Self {
            follows: true,
            ..Self::list(axis, ends)
        }
    }

    pub const fn typing(self) -> Self {
        Self {
            types: true,
            ..self
        }
    }

    pub fn step(&self, event: &KeyDownEvent, at: Option<usize>, count: usize) -> Option<Step> {
        let keys = &event.keystroke;
        let modifiers = &keys.modifiers;
        if count == 0 || modifiers.control || modifiers.platform || modifiers.shift {
            return None;
        }
        let (back, on) = match self.axis {
            Axis::Vertical => ("up", "down"),
            Axis::Horizontal => ("left", "right"),
        };
        let last = count - 1;
        let key = keys.key.as_str();
        let ends = modifiers.alt && self.axis == Axis::Vertical;
        let to = match key {
            _ if key == back && ends => 0,
            _ if key == on && ends => last,
            _ if modifiers.alt => return None,
            _ if key == back => match (at, self.ends) {
                (None, _) => last,
                (Some(0), Ends::Stop) => 0,
                (Some(0), Ends::Wrap) => last,
                (Some(at), _) => at.min(count) - 1,
            },
            _ if key == on => match (at, self.ends) {
                (None, _) => 0,
                (Some(at), Ends::Stop) => (at + 1).min(last),
                (Some(at), Ends::Wrap) if at >= last => 0,
                (Some(at), _) => at + 1,
            },
            "home" | "pageup" => 0,
            "end" | "pagedown" => last,
            "enter" | "space" => return at.filter(|&at| at < count).map(Step::Choose),
            _ => return self.typed(event),
        };
        Some(if self.follows {
            Step::Choose(to)
        } else {
            Step::To(to)
        })
    }

    fn typed(&self, event: &KeyDownEvent) -> Option<Step> {
        if !self.types
            || matches!(
                event.keystroke.key.as_str(),
                "left" | "right" | "up" | "down"
            )
        {
            return None;
        }
        let keys = &event.keystroke;
        let typed = keys.key_char.as_deref().unwrap_or(&keys.key);
        let mut chars = typed.chars();
        let c = chars
            .next()
            .filter(|c| !c.is_control() && chars.next().is_none())?;
        Some(Step::Type(c))
    }
}

#[derive(Clone, Debug, Default)]
pub struct TypeAhead {
    typed: String,
    at: Option<Instant>,
}

impl TypeAhead {
    pub fn find(
        &mut self,
        c: char,
        now: Instant,
        at: Option<usize>,
        titles: &[impl AsRef<str>],
    ) -> Option<usize> {
        if self.at.is_none_or(|at| now.duration_since(at) > TYPE_RESET) {
            self.typed.clear();
        }
        self.typed.push(c);
        self.at = Some(now);
        let typed = folded(&self.typed);
        let mut letters = typed.chars();
        let first = letters.next();
        let repeated = typed.chars().count() > 1 && letters.all(|each| Some(each) == first);
        let starts = |item: usize, with: &str| folded(titles[item].as_ref()).starts_with(with);
        if repeated {
            let with = first.map(String::from).unwrap_or_default();
            let start = at.map_or(0, |at| (at + 1).min(titles.len()));
            (start..titles.len())
                .chain(0..start)
                .find(|&item| starts(item, &with))
        } else {
            (0..titles.len()).find(|&item| starts(item, &typed))
        }
    }
}

pub fn took_place<T: PartialEq + Clone>(keyed: &T, before: &[T], now: &[T]) -> Option<T> {
    if now.contains(keyed) {
        return Some(keyed.clone());
    }
    let at = before.iter().position(|row| row == keyed)?;
    let kept = |row: &&T| now.contains(row);
    let after = before[at + 1..].iter().find(kept);
    after
        .or_else(|| before[..at].iter().rev().find(kept))
        .cloned()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Named {
    ByLine,
    ByRow,
}

pub fn removing<T: PartialEq + Clone>(
    row: &T,
    rows: &[T],
    named: Named,
    from_keys: bool,
    window: &mut Window,
    cx: &mut App,
) {
    if !from_keys {
        return;
    }
    let now: Vec<T> = rows.iter().filter(|each| *each != row).cloned().collect();
    let at = |row: &T| rows.iter().position(|each| each == row);
    match (took_place(row, rows, &now), named) {
        (Some(took), _) if at(&took) < at(row) => window.focus_prev(cx),
        (Some(_), Named::ByLine) => {}
        (Some(_), Named::ByRow) | (None, _) => window.focus_next(cx),
    }
}

pub fn folded(text: &str) -> String {
    const ACCENTED: [(&str, char); 8] = [
        ("àáâãäåā", 'a'),
        ("çćč", 'c'),
        ("èéêëēė", 'e'),
        ("ìíîïī", 'i'),
        ("ñń", 'n'),
        ("òóôõöøō", 'o'),
        ("ùúûüū", 'u'),
        ("ýÿ", 'y'),
    ];
    (text.chars().flat_map(char::to_lowercase))
        .map(|c| {
            ACCENTED
                .iter()
                .find(|(set, _)| set.contains(c))
                .map_or(c, |&(_, base)| base)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui::Keystroke;

    fn press(keys: &'static str) -> KeyDownEvent {
        KeyDownEvent {
            keystroke: Keystroke::parse(keys).unwrap(),
            is_held: false,
            prefer_character_input: false,
        }
    }

    fn walk(
        list: ListKeys,
        at: Option<usize>,
        count: usize,
        keys: &[&'static str],
    ) -> Option<usize> {
        keys.iter()
            .fold(at, |at, keys| match list.step(&press(keys), at, count) {
                Some(Step::To(to) | Step::Choose(to)) => Some(to),
                _ => at,
            })
    }

    const COLUMN: ListKeys = ListKeys::list(Axis::Vertical, Ends::Stop);
    const RING: ListKeys = ListKeys::list(Axis::Vertical, Ends::Wrap);
    const ROW: ListKeys = ListKeys::radio(Axis::Horizontal, Ends::Stop);

    #[test]
    fn the_arrows_on_its_axis_step_and_the_others_pass() {
        assert_eq!(walk(COLUMN, Some(1), 4, &["down", "down"]), Some(3));
        assert_eq!(walk(COLUMN, Some(3), 4, &["up", "up", "up"]), Some(0));
        assert_eq!(COLUMN.step(&press("left"), Some(1), 4), None);
        assert_eq!(COLUMN.step(&press("right"), Some(1), 4), None);
        assert_eq!(walk(ROW, Some(0), 3, &["right", "right"]), Some(2));
        assert_eq!(ROW.step(&press("down"), Some(0), 3), None);
    }

    #[test]
    fn a_first_move_starts_at_the_end_it_heads_from() {
        assert_eq!(walk(COLUMN, None, 4, &["down"]), Some(0));
        assert_eq!(walk(COLUMN, None, 4, &["up"]), Some(3));
    }

    #[test]
    fn a_stopping_list_stays_on_its_ends_and_takes_the_key() {
        assert_eq!(COLUMN.step(&press("down"), Some(3), 4), Some(Step::To(3)));
        assert_eq!(COLUMN.step(&press("up"), Some(0), 4), Some(Step::To(0)));
    }

    #[test]
    fn a_wrapping_list_comes_round() {
        assert_eq!(walk(RING, Some(3), 4, &["down"]), Some(0));
        assert_eq!(walk(RING, Some(0), 4, &["up"]), Some(3));
    }

    #[test]
    fn home_end_and_option_arrows_go_to_the_ends() {
        for (keys, to) in [
            ("home", 0),
            ("pageup", 0),
            ("alt-up", 0),
            ("end", 4),
            ("pagedown", 4),
            ("alt-down", 4),
        ] {
            assert_eq!(walk(COLUMN, Some(2), 5, &[keys]), Some(to), "{keys}");
        }
        assert_eq!(walk(ROW, Some(1), 3, &["end", "home"]), Some(0));
        for keys in ["alt-left", "alt-right"] {
            assert_eq!(ROW.step(&press(keys), Some(1), 3), None, "{keys}");
            assert_eq!(COLUMN.step(&press(keys), Some(2), 5), None, "{keys}");
        }
    }

    #[test]
    fn return_and_space_choose_what_has_the_keyboard() {
        for keys in ["enter", "space"] {
            assert_eq!(COLUMN.step(&press(keys), Some(2), 4), Some(Step::Choose(2)));
            assert_eq!(COLUMN.step(&press(keys), None, 4), None);
        }
    }

    #[test]
    fn in_a_radio_group_the_choice_follows_the_keys() {
        assert_eq!(ROW.step(&press("right"), Some(0), 3), Some(Step::Choose(1)));
        assert_eq!(ROW.step(&press("left"), Some(0), 3), Some(Step::Choose(0)));
        assert_eq!(ROW.step(&press("end"), Some(0), 3), Some(Step::Choose(2)));
    }

    #[test]
    fn shortcuts_and_empty_lists_pass_the_key_on() {
        for keys in ["cmd-down", "ctrl-down", "shift-down", "cmd-enter"] {
            assert_eq!(COLUMN.step(&press(keys), Some(1), 4), None, "{keys}");
        }
        assert_eq!(COLUMN.step(&press("down"), None, 0), None);
        assert_eq!(COLUMN.step(&press("escape"), Some(1), 4), None);
    }

    #[test]
    fn characters_select_only_where_the_list_types() {
        assert_eq!(COLUMN.step(&press("g"), Some(1), 4), None);
        let typing = COLUMN.typing();
        assert_eq!(typing.step(&press("g"), Some(1), 4), Some(Step::Type('g')));
        assert_eq!(typing.step(&press("tab"), Some(1), 4), None);
    }

    #[test]
    fn type_ahead_finds_by_prefix_ignoring_case_and_accents() {
        let titles = ["Copy", "Élan", "Edit", "Export", "Exit"];
        let now = Instant::now();
        let mut typing = TypeAhead::default();
        assert_eq!(typing.find('e', now, None, &titles), Some(1));
        assert_eq!(typing.find('x', now, Some(1), &titles), Some(3));
        assert_eq!(typing.find('i', now, Some(3), &titles), Some(4));
        let later = now + TYPE_RESET + Duration::from_millis(1);
        assert_eq!(typing.find('c', later, Some(4), &titles), Some(0));
    }

    #[test]
    fn the_same_letter_again_steps_through_its_items() {
        let titles = ["Edit", "Copy", "Export", "Exit"];
        let now = Instant::now();
        let mut typing = TypeAhead::default();
        let mut at = typing.find('e', now, None, &titles);
        assert_eq!(at, Some(0));
        for expected in [2, 3, 0] {
            at = typing.find('e', now, at, &titles);
            assert_eq!(at, Some(expected));
        }
    }

    #[test]
    fn the_keyboard_goes_to_the_row_that_took_the_removed_ones_place() {
        let rows = [1, 2, 3, 4];
        assert_eq!(
            took_place(&2, &rows, &[1, 3, 4]),
            Some(3),
            "the next row took its place"
        );
        assert_eq!(
            took_place(&4, &rows, &[1, 2, 3]),
            Some(3),
            "the last row's went before it"
        );
        assert_eq!(
            took_place(&2, &rows, &[1, 4]),
            Some(4),
            "two going together, the first after both"
        );
        assert_eq!(
            took_place(&3, &rows, &[0, 1, 2, 3, 4]),
            Some(3),
            "a row added keeps it"
        );
        assert_eq!(
            took_place(&2, &rows, &[9]),
            None,
            "a new list has nothing in its place"
        );
    }

    struct Controls {
        rows: Vec<u64>,
        named: Named,
        by_line: Vec<gpui::FocusHandle>,
        by_row: std::collections::HashMap<u64, gpui::FocusHandle>,
    }

    impl gpui::Render for Controls {
        fn render(
            &mut self,
            _: &mut Window,
            _: &mut gpui::Context<Self>,
        ) -> impl gpui::IntoElement {
            use gpui::{InteractiveElement, ParentElement, Styled};
            let controls = self.rows.iter().enumerate().map(|(line, row)| {
                let focus = match self.named {
                    Named::ByLine => &self.by_line[line],
                    Named::ByRow => &self.by_row[row],
                };
                gpui::div().h(gpui::px(20.)).track_focus(focus)
            });
            gpui::div().size_full().children(controls)
        }
    }

    fn stop(cx: &mut gpui::App) -> gpui::FocusHandle {
        cx.focus_handle().tab_index(0).tab_stop(true)
    }

    fn after_removing(named: Named, row: u64, cx: &mut gpui::TestAppContext) -> Option<u64> {
        let (view, cx) = cx.add_window_view(|_, cx| Controls {
            rows: vec![1, 2, 3],
            named,
            by_line: (0..3).map(|_| stop(cx)).collect(),
            by_row: (1..=3).map(|row| (row, stop(cx))).collect(),
        });
        cx.update(|window, cx| {
            let view = view.read(cx);
            let at = view.rows.iter().position(|&each| each == row).unwrap();
            let focus = match named {
                Named::ByLine => view.by_line[at].clone(),
                Named::ByRow => view.by_row[&row].clone(),
            };
            window.focus(&focus, cx);
        });
        cx.run_until_parked();
        cx.update(|window, cx| {
            let rows = view.read(cx).rows.clone();
            removing(&row, &rows, named, true, window, cx);
            view.update(cx, |view, cx| {
                view.rows.retain(|&each| each != row);
                cx.notify();
            });
        });
        cx.run_until_parked();
        cx.update(|window, cx| {
            let view = view.read(cx);
            let mut lines = view.rows.iter().enumerate();
            lines
                .find(|&(line, each)| match named {
                    Named::ByLine => view.by_line[line].is_focused(window),
                    Named::ByRow => view.by_row[each].is_focused(window),
                })
                .map(|(_, &each)| each)
        })
    }

    #[gpui::test]
    fn a_removed_rows_control_hands_the_keyboard_to_the_row_in_its_place(
        cx: &mut gpui::TestAppContext,
    ) {
        for named in [Named::ByLine, Named::ByRow] {
            assert_eq!(
                after_removing(named, 2, cx),
                Some(3),
                "{named:?}: the next row"
            );
            assert_eq!(
                after_removing(named, 3, cx),
                Some(2),
                "{named:?}: the last row's"
            );
        }
    }

    proptest::proptest! {
        #[test]
        fn a_key_only_ever_lands_inside_the_list(
            vertical in proptest::bool::ANY,
            wrap in proptest::bool::ANY,
            follows in proptest::bool::ANY,
            at in proptest::option::of(0usize..12),
            count in 0usize..10,
            keys in proptest::sample::select(vec![
                "up", "down", "left", "right", "alt-up", "alt-down", "home", "end",
                "pageup", "pagedown", "enter", "space", "a", "shift-down", "cmd-up",
            ]),
        ) {
            let list = ListKeys {
                axis: if vertical { Axis::Vertical } else { Axis::Horizontal },
                ends: if wrap { Ends::Wrap } else { Ends::Stop },
                follows,
                types: true,
            };
            match list.step(&press(keys), at, count) {
                Some(Step::To(to) | Step::Choose(to)) => proptest::prop_assert!(to < count),
                Some(Step::Type(_)) | None => {}
            }
        }

        #[test]
        fn a_wrapping_list_comes_round_to_where_it_started(count in 1usize..10, from in 0usize..10) {
            let from = from % count;
            let on = walk(RING, Some(from), count, &vec!["down"; count]);
            proptest::prop_assert_eq!(on, Some(from));
            let back = walk(RING, Some(from), count, &vec!["up"; count]);
            proptest::prop_assert_eq!(back, Some(from));
        }

        #[test]
        fn the_keyboard_goes_to_a_row_still_there(
            before in proptest::collection::vec(0u8..12, 0..10),
            keep in proptest::collection::vec(proptest::bool::ANY, 10),
            keyed in 0u8..12,
        ) {
            let now: Vec<u8> = (before.iter().zip(&keep)).filter(|(_, kept)| **kept).map(|(row, _)| *row).collect();
            match took_place(&keyed, &before, &now) {
                Some(row) => proptest::prop_assert!(now.contains(&row)),
                None => proptest::prop_assert!(!now.contains(&keyed) && (!before.contains(&keyed) || now.iter().all(|row| !before.contains(row)))),
            }
        }

        #[test]
        fn type_ahead_finds_only_a_title_it_names(
            typed in "\\PC{1,3}",
            titles in proptest::collection::vec("\\PC{0,6}", 0..8),
            at in proptest::option::of(0usize..10),
        ) {
            let mut ahead = TypeAhead::default();
            let now = Instant::now();
            for c in typed.chars() {
                if let Some(found) = ahead.find(c, now, at, &titles) {
                    proptest::prop_assert!(found < titles.len());
                }
            }
        }
    }
}
