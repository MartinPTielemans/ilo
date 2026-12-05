use std::time::Instant;

use super::*;

fn item(list: LiveList, repo: &str, number: u32, state: PullState) -> LiveItem {
    LiveItem {
        list,
        repo: repo.to_string().into(),
        number,
        title: format!("Change {number}").into(),
        state,
    }
}

fn mine(number: u32) -> LiveItem {
    item(LiveList::Created, "harbor/web", number, PullState::Open)
}

fn shown(rows: &[LiveRow]) -> Vec<String> {
    (rows.iter())
        .map(|row| match row {
            LiveRow::Heading(LiveList::ReviewRequests) => "R".into(),
            LiveRow::Heading(LiveList::Created) => "C".into(),
            LiveRow::Item { item, new: true } => format!("{}*", item.number),
            LiveRow::Item { item, new: false } => item.number.to_string(),
            LiveRow::Tab(tab) => format!("tab {tab}"),
            LiveRow::SignIn => "sign in".into(),
        })
        .collect()
}

#[test]
fn a_list_with_no_rows_has_no_heading() {
    let mut folder = LiveFolder::default();
    folder.answer(LiveAnswer::Items(vec![mine(7)]), Instant::now());
    assert_eq!(shown(&folder.rows(|_| None)), ["C", "7"]);
    let open = mine(7).url();
    assert_eq!(
        shown(&folder.rows(|url| (url == open).then_some(30))),
        ["C", "tab 30"]
    );
    assert_eq!(folder.item_at(&open), Some(&mine(7)));
}

#[test]
fn an_item_that_leaves_the_lists_leaves_its_tab_a_plain_one() {
    let mut folder = LiveFolder::default();
    folder.answer(LiveAnswer::Items(vec![mine(7), mine(9)]), Instant::now());
    let gone = mine(9).url();
    assert_eq!(folder.item_at(&gone), Some(&mine(9)));
    folder.answer(LiveAnswer::Items(vec![mine(7)]), Instant::now());
    assert_eq!(folder.item_at(&gone), None);
    assert_eq!(
        shown(&folder.rows(|url| (url == gone).then_some(30))),
        ["C", "7"]
    );
}

#[test]
fn only_the_sites_pages_change_its_lists() {
    let source = LiveSource::PullRequests;
    assert!(source.changed_by("https://github.com/harbor/web/pull/7"));
    assert!(!source.changed_by("https://gist.github.com/x"));
    assert!(!source.changed_by("https://github.com.example/"));
    assert_eq!(mine(7).url(), "https://github.com/harbor/web/pull/7");
    assert_eq!(mine(7).place(), "harbor/web #7");
}
