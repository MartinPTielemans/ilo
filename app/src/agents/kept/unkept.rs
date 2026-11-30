use std::collections::HashMap;

#[derive(Default)]
struct Page {
    marked: bool,
    fresh: bool,
    url: Option<String>,
    loading: bool,
}

#[derive(Default)]
pub struct Unkept {
    pages: HashMap<u64, Page>,
}

impl Unkept {
    pub fn mark(&mut self, tab: u64) {
        let page = self.pages.entry(tab).or_default();
        page.marked = true;
        page.fresh = false;
    }

    pub fn state(&mut self, tab: u64, url: &str, loading: bool, holding: bool) {
        let Some(page) = self.pages.get_mut(&tab) else {
            return;
        };
        if page.url.as_deref() != Some(url) {
            page.url = Some(url.into());
            page.marked = true;
            if !loading {
                page.fresh = false;
            }
        }
        if loading && !page.loading && !holding {
            page.fresh = true;
        }
        page.loading = loading;
    }

    pub fn loaded(&mut self, tab: u64, holding: bool) {
        let Some(page) = self.pages.get_mut(&tab) else {
            return;
        };
        if page.fresh && !holding {
            page.marked = false;
        }
        page.fresh = false;
    }

    pub fn closed(&mut self, tab: u64) {
        self.pages.remove(&tab);
    }

    pub fn marked(&self, tab: u64) -> bool {
        self.pages.get(&tab).is_some_and(|page| page.marked)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TAB: u64 = 7;

    fn held_then_loaded() -> Unkept {
        let mut unkept = Unkept::default();
        unkept.state(TAB, "https://shop.example/basket", false, false);
        unkept.mark(TAB);
        assert!(unkept.marked(TAB));
        unkept.state(TAB, "https://shop.example/basket", false, false);
        assert!(unkept.marked(TAB), "letting go is no new document");
        unkept.state(TAB, "https://shop.example/basket", true, false);
        unkept.state(TAB, "https://shop.example/paid", true, false);
        unkept.state(TAB, "https://shop.example/paid", false, false);
        unkept.loaded(TAB, false);
        unkept
    }

    #[test]
    fn a_page_no_one_held_keeps_its_picture() {
        let mut unkept = Unkept::default();
        unkept.state(TAB, "https://shop.example/", true, false);
        unkept.loaded(TAB, false);
        unkept.state(TAB, "https://shop.example/#top", false, false);
        assert!(!unkept.marked(TAB));
    }

    #[test]
    fn a_new_document_after_the_hold_keeps_its_picture() {
        assert!(!held_then_loaded().marked(TAB));
    }

    #[test]
    fn a_same_document_navigation_keeps_the_mark() {
        let mut unkept = Unkept::default();
        unkept.state(TAB, "https://shop.example/basket", false, false);
        unkept.mark(TAB);
        unkept.state(TAB, "https://shop.example/basket#pay", false, false);
        unkept.state(TAB, "https://shop.example/pay", false, false);
        assert!(unkept.marked(TAB));
        unkept.state(TAB, "https://shop.example/pay", true, false);
        unkept.state(TAB, "https://shop.example/thanks", true, false);
        unkept.loaded(TAB, false);
        assert!(!unkept.marked(TAB));
    }

    #[test]
    fn a_page_brought_back_without_a_load_is_marked_again() {
        let mut unkept = held_then_loaded();
        unkept.state(TAB, "https://shop.example/basket", false, false);
        assert!(unkept.marked(TAB));
    }

    #[test]
    fn the_held_documents_own_load_clears_nothing() {
        let mut unkept = Unkept::default();
        unkept.state(TAB, "https://shop.example/basket", true, false);
        unkept.mark(TAB);
        unkept.loaded(TAB, false);
        assert!(unkept.marked(TAB));
        unkept.state(TAB, "https://shop.example/basket", false, true);
        unkept.state(TAB, "https://shop.example/basket", true, true);
        unkept.state(TAB, "https://shop.example/paid", true, true);
        unkept.loaded(TAB, true);
        assert!(unkept.marked(TAB));
    }

    #[test]
    fn a_load_with_no_document_clears_nothing() {
        let mut unkept = Unkept::default();
        unkept.state(TAB, "https://shop.example/basket", false, false);
        unkept.mark(TAB);
        unkept.state(TAB, "https://shop.example/basket", true, false);
        unkept.state(TAB, "https://shop.example/basket", false, false);
        assert!(unkept.marked(TAB));
    }

    #[test]
    fn a_closed_tab_is_forgotten() {
        let mut unkept = Unkept::default();
        unkept.mark(TAB);
        unkept.closed(TAB);
        assert!(!unkept.marked(TAB));
        assert!(unkept.pages.is_empty());
    }
}
