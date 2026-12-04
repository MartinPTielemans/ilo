pub fn made_up_site(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    if !matches!(scheme, "http" | "https") {
        return None;
    }
    let host = rest.split(['/', '?', '#', ':']).next()?;
    let labels: Vec<&str> = host.split('.').collect();
    let site = labels[labels.len().saturating_sub(2)..].join(".");
    (!site.is_empty()).then_some(site)
}

pub fn sorted(rows: &[(u64, Option<String>)]) -> Vec<u64> {
    let mut placed: Vec<&str> = Vec::new();
    let mut order = Vec::with_capacity(rows.len());
    for (row, site) in rows {
        let Some(site) = site.as_deref() else {
            order.push(*row);
            continue;
        };
        if placed.contains(&site) {
            continue;
        }
        placed.push(site);
        let same = rows
            .iter()
            .filter(|(_, each)| each.as_deref() == Some(site));
        order.extend(same.map(|(row, _)| *row));
    }
    order
}

pub fn moves(rows: &[(u64, usize)], order: &[u64]) -> Vec<(u64, usize)> {
    let mut now = rows.to_vec();
    let mut moves = Vec::new();
    for (place, &row) in order.iter().enumerate() {
        let Some(at) = now.iter().position(|&(each, _)| each == row) else {
            continue;
        };
        if at != place {
            let moved = now.remove(at);
            now.insert(place, moved);
            moves.push((row, now[..place].iter().map(|&(_, tabs)| tabs).sum()));
        }
    }
    moves
}

#[cfg(test)]
mod tests {
    use super::{made_up_site, moves, sorted};
    use proptest::prelude::*;

    fn arbitrary_rows() -> impl Strategy<Value = Vec<(u64, Option<String>)>> {
        proptest::collection::vec(proptest::option::of("[a-c]{1,2}"), 0..24).prop_map(|sites| {
            (sites.into_iter().enumerate())
                .map(|(at, site)| (at as u64, site))
                .collect()
        })
    }

    proptest! {
        #[test]
        fn sorting_keeps_every_tab_exactly_once(list in arbitrary_rows()) {
            let mut got = sorted(&list);
            got.sort_unstable();
            let want: Vec<u64> = list.iter().map(|(row, _)| *row).collect();
            prop_assert_eq!(got, want);
        }

        #[test]
        fn sorting_twice_changes_nothing(list in arbitrary_rows()) {
            let once = sorted(&list);
            let again: Vec<_> = (once.iter())
                .map(|&row| list[row as usize].clone())
                .collect();
            let order: Vec<u64> = again.iter().map(|(row, _)| *row).collect();
            prop_assert_eq!(sorted(&again), order);
        }

        #[test]
        fn a_site_sits_in_one_run(list in arbitrary_rows()) {
            let sites: Vec<Option<&str>> = (sorted(&list).iter())
                .map(|&row| list[row as usize].1.as_deref())
                .collect();
            for (at, site) in sites.iter().enumerate() {
                if site.is_some() && at > 0 && sites[at - 1] != *site {
                    prop_assert!(!sites[..at - 1].contains(site));
                }
            }
        }

        #[test]
        fn any_url_makes_a_site_or_none_without_panicking(url in "\\PC{0,40}") {
            let _ = made_up_site(&url);
        }

        #[test]
        fn web_urls_make_a_site_of_their_last_two_labels(host in "[a-z]{1,5}(\\.[a-z]{1,5}){0,3}") {
            let site = made_up_site(&format!("https://{host}/path")).unwrap();
            let labels: Vec<&str> = host.split('.').collect();
            prop_assert_eq!(site, labels[labels.len().saturating_sub(2)..].join("."));
        }
    }

    fn rows(sites: &[&str]) -> Vec<(u64, Option<String>)> {
        (sites.iter().enumerate())
            .map(|(at, site)| (at as u64, (!site.is_empty()).then(|| site.to_string())))
            .collect()
    }

    #[test]
    fn each_site_gathers_at_its_first_tabs_place() {
        let list = rows(&["a", "b", "a", "c", "", "b", "a", "d"]);
        assert_eq!(sorted(&list), [0, 2, 6, 1, 5, 3, 4, 7]);
    }

    #[test]
    fn sites_already_together_stay_as_they_are() {
        for sites in [
            &["a", "a", "b", "c", "c"][..],
            &["a", "b", "c"],
            &["", "a", "a", ""],
            &[],
        ] {
            let list = rows(sites);
            let order: Vec<u64> = list.iter().map(|(row, _)| *row).collect();
            assert_eq!(sorted(&list), order, "{sites:?}");
        }
        let list = rows(&["a", "b", "a", "b"]);
        let once = sorted(&list);
        let again: Vec<_> = (once.iter())
            .map(|&row| list[row as usize].clone())
            .collect();
        assert_eq!(sorted(&again), once);
    }

    #[test]
    fn the_moves_give_the_order() {
        let rows = [(10, 1), (20, 1), (30, 2), (40, 1), (50, 1)];
        for order in [
            vec![10, 40, 20, 30, 50],
            vec![50, 40, 30, 20, 10],
            vec![10, 20, 30, 40, 50],
            vec![30, 10, 20, 40, 50],
        ] {
            let mut tabs: Vec<u64> = (rows.iter())
                .flat_map(|&(row, count)| (0..count as u64).map(move |pane| row + pane))
                .collect();
            for (row, index) in moves(&rows, &order) {
                let count = rows.iter().find(|(each, _)| *each == row).unwrap().1 as u64;
                let panes: Vec<u64> = (row..row + count).collect();
                tabs.retain(|tab| !panes.contains(tab));
                tabs.splice(index..index, panes);
            }
            let got: Vec<u64> = tabs.into_iter().filter(|tab| tab % 10 == 0).collect();
            assert_eq!(got, order);
        }
        assert!(moves(&rows, &[10, 20, 30, 40, 50]).is_empty());
        assert_eq!(moves(&rows, &[10, 40, 20, 30, 50]), [(40, 1)]);
    }
}
