use std::collections::VecDeque;

use chrono::{DateTime, FixedOffset, NaiveDate};

pub const KEPT: usize = 500;

#[derive(Clone, Debug, PartialEq)]
pub struct Archived {
    pub tab: u64,
    pub space: u64,
    pub at: usize,
    pub title: String,
    pub url: String,
    pub closed: i64,
}

impl Archived {
    pub fn day(&self, offset: FixedOffset) -> Option<NaiveDate> {
        DateTime::from_timestamp(self.closed, 0).map(|utc| utc.with_timezone(&offset).date_naive())
    }

    pub fn matches(&self, query: &str) -> bool {
        let haystack = format!("{} {}", self.title, self.url).to_lowercase();
        let query = query.to_lowercase();
        query.split_whitespace().all(|word| haystack.contains(word))
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Archive {
    entries: VecDeque<Archived>,
}

impl Archive {
    pub fn close(&mut self, entry: Archived) {
        self.entries.retain(|kept| kept.tab != entry.tab);
        self.entries.push_front(entry);
        self.entries.truncate(KEPT);
    }

    pub fn undo(&mut self) -> Option<Archived> {
        self.entries.pop_front()
    }

    pub fn undo_in(&mut self, space: u64) -> Option<Archived> {
        let at = self.entries.iter().position(|entry| entry.space == space)?;
        self.entries.remove(at)
    }

    pub fn reopen(&mut self, tab: u64) -> Option<Archived> {
        let at = self.entries.iter().position(|entry| entry.tab == tab)?;
        self.entries.remove(at)
    }

    pub fn forget(&mut self, tab: u64) -> bool {
        self.reopen(tab).is_some()
    }

    pub fn clear_since(&mut self, since: i64) -> usize {
        let before = self.entries.len();
        self.entries.retain(|entry| entry.closed < since);
        before - self.entries.len()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn recent(&self, count: usize) -> Vec<Archived> {
        self.entries.iter().take(count).cloned().collect()
    }

    pub fn find(&self, query: &str) -> Vec<&Archived> {
        let query = query.trim();
        (self.entries.iter())
            .filter(|entry| query.is_empty() || entry.matches(query))
            .collect()
    }

    pub fn days(&self, offset: FixedOffset) -> Vec<(NaiveDate, Vec<&Archived>)> {
        let mut days: Vec<(NaiveDate, Vec<&Archived>)> = Vec::new();
        for entry in &self.entries {
            let Some(day) = entry.day(offset) else {
                continue;
            };
            match days.last_mut() {
                Some((last, entries)) if *last == day => entries.push(entry),
                _ => days.push((day, vec![entry])),
            }
        }
        days
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: i64 = 86_400;
    const NOON: i64 = 1_767_268_800;

    fn closed(tab: u64, space: u64, closed: i64) -> Archived {
        Archived {
            tab,
            space,
            at: tab as usize,
            title: format!("Tab {tab}"),
            url: format!("https://site{tab}.example"),
            closed,
        }
    }

    #[test]
    fn undo_reopens_the_last_closed_tab_first() {
        let mut archive = Archive::default();
        archive.close(closed(1, 1, NOON));
        archive.close(closed(2, 1, NOON + 1));
        assert_eq!(archive.undo().map(|entry| entry.tab), Some(2));
        assert_eq!(archive.undo().map(|entry| entry.tab), Some(1));
        assert_eq!(archive.undo(), None);
    }

    #[test]
    fn undo_in_a_space_skips_tabs_closed_in_other_spaces() {
        let mut archive = Archive::default();
        archive.close(closed(1, 1, NOON));
        archive.close(closed(2, 2, NOON + 1));
        assert_eq!(archive.undo_in(1).map(|entry| entry.tab), Some(1));
        assert_eq!(archive.len(), 1);
        assert_eq!(archive.undo_in(1), None);
    }

    #[test]
    fn closing_a_tab_twice_keeps_one_entry_and_the_archive_is_bounded() {
        let mut archive = Archive::default();
        archive.close(closed(1, 1, NOON));
        archive.close(closed(1, 1, NOON + 5));
        assert_eq!(archive.len(), 1);
        assert_eq!(archive.recent(1)[0].closed, NOON + 5);
        for tab in 0..(KEPT as u64 + 20) {
            archive.close(closed(tab, 1, NOON));
        }
        assert_eq!(archive.len(), KEPT);
    }

    #[test]
    fn a_reopened_or_forgotten_tab_leaves_the_archive() {
        let mut archive = Archive::default();
        archive.close(closed(1, 1, NOON));
        archive.close(closed(2, 1, NOON));
        assert_eq!(archive.reopen(1).map(|entry| entry.tab), Some(1));
        assert!(archive.forget(2));
        assert!(!archive.forget(2));
        assert!(archive.is_empty());
    }

    #[test]
    fn the_archive_groups_by_local_day_newest_first() {
        let mut archive = Archive::default();
        archive.close(closed(1, 1, NOON - DAY));
        archive.close(closed(2, 1, NOON - DAY + 60));
        archive.close(closed(3, 1, NOON));
        let utc = FixedOffset::east_opt(0).unwrap();
        let days = archive.days(utc);
        let tabs: Vec<Vec<u64>> = (days.iter())
            .map(|(_, entries)| entries.iter().map(|entry| entry.tab).collect())
            .collect();
        assert_eq!(tabs, [vec![3], vec![2, 1]]);
        assert!(days[0].0 > days[1].0);
        let far_east = FixedOffset::east_opt(13 * 3600).unwrap();
        assert_eq!(
            archive.days(far_east)[0].0,
            days[0].0.succ_opt().unwrap(),
            "a day is the user's day, not UTC's"
        );
    }

    #[test]
    fn finding_matches_title_or_url_and_clearing_today_keeps_earlier_days() {
        let mut archive = Archive::default();
        archive.close(closed(1, 1, NOON - DAY));
        archive.close(closed(2, 1, NOON));
        assert_eq!(archive.find("SITE2").len(), 1);
        assert_eq!(archive.find(" ").len(), 2);
        assert_eq!(archive.clear_since(NOON - 60), 1);
        assert_eq!(
            archive.recent(5).iter().map(|e| e.tab).collect::<Vec<_>>(),
            [1]
        );
    }
}
