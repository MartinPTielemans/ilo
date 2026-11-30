use gpui::Context;

use super::{Edit, Shell, What};
use crate::sort_by_site::{moves, sorted};

impl Shell {
    pub(super) fn today_rows(&self, space: u64) -> Vec<(u64, usize)> {
        let Some(entry) = self.spaces.iter().find(|entry| entry.id == space) else {
            return Vec::new();
        };
        let mut rows: Vec<(u64, usize)> = Vec::new();
        for &tab in &entry.today {
            let folder = entry.folder_of(tab);
            match rows.last_mut() {
                Some((row, tabs)) if folder != 0 && *row == folder => *tabs += 1,
                _ if folder != 0 => rows.push((folder, 1)),
                _ if entry.later(tab) => {}
                _ => rows.push((tab, entry.panes(tab).len())),
            }
        }
        rows
    }

    pub(super) fn sorted_by_site(&self, space: u64) -> Option<Vec<u64>> {
        let rows = self.today_rows(space);
        let sites: Vec<(u64, Option<String>)> = (rows.iter())
            .map(|&(row, tabs)| {
                (
                    row,
                    (tabs == 1 && !self.is_folder_anywhere(row))
                        .then(|| self.browser.url_site(&self.page(row).url))
                        .flatten(),
                )
            })
            .collect();
        let order = sorted(&sites);
        (!order.iter().eq(rows.iter().map(|(row, _)| row))).then_some(order)
    }

    pub(super) fn order_today(
        &mut self,
        space: u64,
        order: &[u64],
        cx: &mut Context<Self>,
    ) -> Option<Vec<u64>> {
        let rows = self.today_rows(space);
        let named = |row: &u64| order.contains(row);
        let was: Vec<u64> = rows.iter().map(|&(row, _)| row).filter(named).collect();
        let mut kept = order.iter().filter(|row| was.contains(row));
        let target: Vec<u64> = (rows.iter())
            .map(|&(row, _)| match named(&row) {
                true => kept.next().copied().unwrap_or(row),
                false => row,
            })
            .collect();
        let moves = moves(&rows, &target);
        if moves.is_empty() {
            return None;
        }
        for (row, index) in moves {
            match self.is_folder_anywhere(row) {
                true => {
                    let place = target.iter().position(|&each| each == row).unwrap_or(0);
                    self.browser.move_folder_to_today(row, place, cx);
                }
                false => self.browser.move_tab(row, false, 0, index, cx),
            }
        }
        Some(was)
    }

    pub(super) fn sort_by_site(&mut self, cx: &mut Context<Self>) {
        let space = self.space;
        let Some(order) = self.sorted_by_site(space) else {
            return;
        };
        let Some(rows) = self.order_today(space, &order, cx) else {
            return;
        };
        log!("browser: sorted by site {space}");
        self.keep(What::SORT_BY_SITE, Some(Edit::Order { space, rows }), cx);
    }
}
