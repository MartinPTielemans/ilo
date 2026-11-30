use gpui::Context;

use super::{Edit, Shell, What};

impl Shell {
    pub(super) fn move_chosen_to(
        &mut self,
        rows: Vec<u64>,
        held: u64,
        pinned: bool,
        gap: usize,
        depth: usize,
        cx: &mut Context<Self>,
    ) {
        let Some(space) = self.shown_space() else {
            return;
        };
        let (pinned_rows, today_rows) = self.rows();
        let listed = if pinned { pinned_rows } else { today_rows };
        let goes = |row: u64| rows.contains(&row) || space.holders(row).any(|f| rows.contains(&f));
        let before = (listed.iter())
            .filter(|&&row| row != held)
            .take(gap)
            .filter(|&&row| !goes(row))
            .count();
        let stay: Vec<u64> = listed.iter().copied().filter(|&row| !goes(row)).collect();
        let panes: Vec<Vec<u64>> = rows.iter().map(|&row| space.panes(row)).collect();
        let leaving: Vec<u64> = panes.concat();
        let (folder, index) = match pinned {
            true => self.pinned_place_without(&stay, before, depth, &leaving),
            false => (
                0,
                stay[..before]
                    .iter()
                    .map(|&row| space.panes(row).len())
                    .sum(),
            ),
        };
        let list: Vec<u64> = match pinned {
            true => (space.pinned.iter().copied())
                .filter(|&each| space.folder_of(each) == folder)
                .collect(),
            false => space.today.clone(),
        };
        let anchor = index.checked_sub(1).and_then(|above| {
            (list.iter().copied())
                .filter(|each| !leaving.contains(each))
                .nth(above)
        });
        let (at, after) = places(list.clone(), anchor, &panes);
        if after == list {
            self.settle_drag(cx);
            self.putting_back = true;
            return;
        }
        log!(
            "browser: dragged {held} with {} chosen to {} {gap}",
            rows.len() - 1,
            if pinned { "pinned" } else { "today" }
        );
        let mut edits = Vec::new();
        for (&row, at) in rows.iter().zip(at) {
            edits.extend(self.put_back(row));
            match self.is_folder(row) {
                true => self.browser.move_folder(row, folder, at, cx),
                false => self.browser.move_tab(row, pinned, folder, at, cx),
            }
        }
        self.keep(
            What::MOVE_TAB,
            (!edits.is_empty()).then_some(Edit::Many(edits)),
            cx,
        );
    }
}

fn places(mut list: Vec<u64>, anchor: Option<u64>, moving: &[Vec<u64>]) -> (Vec<usize>, Vec<u64>) {
    let mut placed = 0;
    let mut at = Vec::new();
    for entries in moving {
        list.retain(|entry| !entries.contains(entry));
        let after = anchor.and_then(|anchor| list.iter().position(|&entry| entry == anchor));
        let index = placed + after.map_or(0, |after| after + 1);
        list.splice(index..index, entries.iter().copied());
        placed += entries.len();
        at.push(index);
    }
    (at, list)
}

#[cfg(test)]
mod tests {
    use gpui::TestAppContext;

    use super::places;
    use crate::shell::Folders;
    use crate::shell::ROW_PITCH;
    use crate::shell::drag::detents::{X, drag_to, press, row_y, shell_with};

    #[gpui::test]
    fn a_chosen_row_dragged_takes_the_chosen_rows_with_it(cx: &mut TestAppContext) {
        let (shell, host) = shell_with(cx, &[], &[2, 3, 4, 5, 6], Folders::default());
        shell.update(cx, |shell, cx| {
            [2, 4, 6].map(|row| shell.choose_row(row, cx));
        });
        host.take_edits();
        let held = press(&shell, cx, 6);
        let three = shell.read_with(cx, |shell, _| row_y(shell, 3));
        drag_to(&shell, cx, X, held - 8.);
        drag_to(&shell, cx, X, three + ROW_PITCH / 2. + 2.);
        shell.update(cx, |shell, cx| shell.drop_row(cx));
        assert_eq!(
            host.take_edits(),
            ["move 2 false 0 1", "move 4 false 0 2", "move 6 false 0 3"]
        );
        let chosen = shell.read_with(cx, |shell, _| shell.chosen_in_order());
        assert_eq!(chosen, [2, 4, 6]);
    }

    #[gpui::test]
    fn only_a_chosen_row_takes_others_and_rows_already_together_stay(cx: &mut TestAppContext) {
        let (shell, host) = shell_with(cx, &[], &[2, 3, 4, 5, 6], Folders::default());
        shell.update(cx, |shell, cx| {
            [3, 4].map(|row| shell.choose_row(row, cx));
        });
        host.take_edits();
        let held = press(&shell, cx, 6);
        let two = shell.read_with(cx, |shell, _| row_y(shell, 2));
        drag_to(&shell, cx, X, held - 8.);
        drag_to(&shell, cx, X, two + ROW_PITCH / 2. + 2.);
        shell.update(cx, |shell, cx| shell.drop_row(cx));
        assert_eq!(host.take_edits(), ["move 6 false 0 1"]);

        let (shell, host) = shell_with(cx, &[], &[2, 3, 4, 5, 6], Folders::default());
        shell.update(cx, |shell, cx| {
            [3, 4].map(|row| shell.choose_row(row, cx));
        });
        let held = press(&shell, cx, 4);
        let two = shell.read_with(cx, |shell, _| row_y(shell, 2));
        drag_to(&shell, cx, X, held - 8.);
        drag_to(&shell, cx, X, two + ROW_PITCH / 2. + 2.);
        shell.update(cx, |shell, cx| shell.drop_row(cx));
        assert!(host.take_edits().is_empty());
    }

    #[test]
    fn rows_moved_in_turn_end_side_by_side() {
        let moving = [vec![2], vec![4], vec![6]];
        assert_eq!(
            places(vec![2, 3, 4, 5, 6], Some(5), &moving),
            (vec![3, 3, 4], vec![3, 5, 2, 4, 6])
        );
        let moving = [vec![2, 9], vec![6]];
        assert_eq!(
            places(vec![2, 9, 3, 6], None, &moving),
            (vec![0, 2], vec![2, 9, 6, 3])
        );
        assert_eq!(
            places(vec![1, 2, 3, 4], Some(1), &[vec![3], vec![4]]).0,
            [1, 2]
        );
    }
}
