use gpui::SharedString;

use crate::agents::task::{TraceItem, TraceStep};

pub(crate) enum Paged<'a> {
    Item(&'a TraceItem),
    Page(Page<'a>),
}

pub(crate) struct Page<'a> {
    pub tab: Option<u64>,
    pub site: SharedString,
    pub title: SharedString,
    pub steps: Vec<&'a TraceStep>,
}

impl Page<'_> {
    pub fn shown(&self) -> impl Iterator<Item = &TraceStep> {
        let went = |step: &TraceStep| step.page.as_ref().is_some_and(|page| page.went);
        (self.steps.iter().copied()).filter(move |step| {
            !went(step) || step.failed || step.running || !step.under.is_empty()
        })
    }
}

pub(crate) fn paged(items: &[TraceItem]) -> Vec<Paged<'_>> {
    let mut paged: Vec<Paged> = Vec::new();
    for item in items {
        let on = match item {
            TraceItem::Step(step) => step.page.as_ref().map(|on| (step, on)),
            _ => None,
        };
        let Some((step, on)) = on else {
            paged.push(Paged::Item(item));
            continue;
        };
        match paged.last_mut() {
            Some(Paged::Page(page))
                if !on.went && (page.tab.is_none() || on.tab.is_none() || page.tab == on.tab) =>
            {
                page.tab = page.tab.or(on.tab);
                if !on.title.is_empty() {
                    page.title = on.title.clone();
                }
                page.steps.push(step);
            }
            _ => paged.push(Paged::Page(Page {
                tab: on.tab,
                site: on.site.clone(),
                title: on.title.clone(),
                steps: vec![step],
            })),
        }
    }
    paged
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::agents::task::{OnPage, Opens};

    fn step(key: usize, page: Option<(Option<u64>, &str, bool)>) -> TraceItem {
        TraceItem::Step(TraceStep {
            kind: Default::default(),
            key,
            glyph: "icons/globe.svg",
            title: format!("step {key}").into(),
            description: "".into(),
            running: false,
            failed: false,
            opens: Opens::Nothing,
            skill: None,
            under: "".into(),
            page: page.map(|(tab, site, went)| OnPage {
                tab,
                site: site.to_string().into(),
                title: "".into(),
                went,
            }),
            says: "".into(),
        })
    }

    fn keys(paged: &[Paged]) -> Vec<String> {
        (paged.iter())
            .map(|each| match each {
                Paged::Item(_) => "item".to_string(),
                Paged::Page(page) => format!(
                    "page {} [{}]",
                    page.site,
                    (page.steps.iter().map(|step| step.key.to_string()))
                        .collect::<Vec<_>>()
                        .join(" ")
                ),
            })
            .collect()
    }

    #[test]
    fn a_stretchs_steps_go_under_the_page_they_acted_on() {
        let items = [
            step(0, Some((None, "a.example", true))),
            step(1, Some((Some(4), "a.example", false))),
            step(2, Some((Some(4), "a.example", false))),
            step(3, None),
            step(4, Some((Some(4), "b.example", true))),
            step(5, Some((Some(4), "b.example", false))),
            step(6, Some((Some(7), "c.example", false))),
        ];
        assert_eq!(
            keys(&paged(&items)),
            [
                "page a.example [0 1 2]",
                "item",
                "page b.example [4 5]",
                "page c.example [6]"
            ]
        );
    }

    #[test]
    fn going_to_a_page_shows_only_when_it_failed_or_is_under_way() {
        let mut items = vec![
            step(0, Some((None, "a.example", true))),
            step(1, Some((Some(4), "a.example", false))),
        ];
        let shown = |items: &[TraceItem]| match &paged(items)[0] {
            Paged::Page(page) => page.shown().map(|step| step.key).collect::<Vec<_>>(),
            Paged::Item(..) => unreachable!(),
        };
        assert_eq!(shown(&items), [1]);
        for failed in [true, false] {
            if let TraceItem::Step(went) = &mut items[0] {
                went.failed = failed;
                went.running = !failed;
            }
            assert_eq!(shown(&items), [0, 1]);
        }
    }
}
