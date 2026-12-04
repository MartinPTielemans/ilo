use gpui::App;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Security {
    Secure,
    NotSecure,
    #[default]
    Internal,
}

impl Security {
    pub fn of(url: &str) -> Self {
        let scheme = url.split_once(':').map_or("", |(scheme, _)| scheme);
        match scheme.to_ascii_lowercase().as_str() {
            "https" | "wss" => Security::Secure,
            "http" | "ws" | "ftp" => Security::NotSecure,
            _ => Security::Internal,
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TabState {
    pub id: u64,
    pub title: String,
    pub url: String,
    pub pinned: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SpaceState {
    pub id: u64,
    pub name: String,
    pub tabs: Vec<TabState>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tabs {
    pub spaces: Vec<SpaceState>,
    pub space: u64,
    pub selected: u64,
}

impl Tabs {
    pub fn shown(&self) -> Option<&SpaceState> {
        self.spaces.iter().find(|space| space.id == self.space)
    }

    pub fn tab(&self, tab: u64) -> Option<&TabState> {
        (self.spaces.iter())
            .flat_map(|space| &space.tabs)
            .find(|each| each.id == tab)
    }

    pub fn space_of(&self, tab: u64) -> Option<u64> {
        (self.spaces.iter())
            .find(|space| space.tabs.iter().any(|each| each.id == tab))
            .map(|space| space.id)
    }

    pub fn woven(&self, agents: Vec<woven_ui::AgentSummary>) -> woven_ui::Snapshot {
        let shown = self.shown();
        woven_ui::Snapshot {
            space: shown.map_or("", |space| space.name.as_str()).into(),
            tabs: (shown.into_iter())
                .flat_map(|space| &space.tabs)
                .map(|tab| woven_ui::TabInfo {
                    id: tab.id,
                    title: tab.title.as_str().into(),
                    url: tab.url.as_str().into(),
                    pinned: tab.pinned,
                })
                .collect(),
            selected: self.selected,
            agents,
            ..Default::default()
        }
    }
}

pub trait Navigator {
    fn open_url(&self, url: &str, cx: &mut App);
    fn new_tab(&self, cx: &mut App);
    fn select_tab(&self, tab: u64, cx: &mut App);
    fn close_tab(&self, tab: u64, cx: &mut App);
    fn select_space(&self, space: u64, cx: &mut App);
    fn reload(&self, tab: u64, cx: &mut App);
    fn stop_loading(&self, tab: u64, cx: &mut App);
    fn go_back(&self, tab: u64, cx: &mut App);
    fn go_forward(&self, tab: u64, cx: &mut App);
    fn find_in_page(&self, tab: u64, cx: &mut App);
    fn toggle_devtools(&self, tab: u64, cx: &mut App);
    fn new_window(&self, cx: &mut App);
    fn security_state(&self, tab: u64, cx: &App) -> Security;
    fn snapshot_tabs_and_spaces(&self, cx: &App) -> Tabs;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tab(id: u64, url: &str, pinned: bool) -> TabState {
        TabState {
            id,
            title: format!("Tab {id}"),
            url: url.into(),
            pinned,
        }
    }

    fn two_spaces() -> Tabs {
        Tabs {
            spaces: vec![
                SpaceState {
                    id: 1,
                    name: "Home".into(),
                    tabs: vec![
                        tab(10, "https://a.test/", true),
                        tab(11, "http://b.test/", false),
                    ],
                },
                SpaceState {
                    id: 2,
                    name: "Work".into(),
                    tabs: vec![tab(20, "about:blank", false)],
                },
            ],
            space: 2,
            selected: 20,
        }
    }

    #[test]
    fn security_follows_the_scheme() {
        assert_eq!(Security::of("https://a.test/"), Security::Secure);
        assert_eq!(Security::of("HTTPS://a.test/"), Security::Secure);
        assert_eq!(Security::of("http://a.test/"), Security::NotSecure);
        assert_eq!(Security::of("chrome://settings"), Security::Internal);
        assert_eq!(Security::of(""), Security::Internal);
    }

    #[test]
    fn tabs_find_a_tab_and_its_space() {
        let tabs = two_spaces();
        assert_eq!(
            tabs.tab(11).map(|tab| tab.url.as_str()),
            Some("http://b.test/")
        );
        assert_eq!(tabs.space_of(10), Some(1));
        assert_eq!(tabs.space_of(99), None);
    }

    #[test]
    fn woven_snapshot_shows_only_the_shown_space() {
        let mut tabs = two_spaces();
        let snapshot = tabs.woven(Vec::new());
        assert_eq!(snapshot.space.as_ref(), "Work");
        assert_eq!(
            snapshot.tabs.iter().map(|tab| tab.id).collect::<Vec<_>>(),
            [20]
        );
        tabs.space = 1;
        let snapshot = tabs.woven(Vec::new());
        assert_eq!(snapshot.tabs.len(), 2);
        assert!(snapshot.tabs[0].pinned);
        tabs.space = 9;
        assert!(tabs.woven(Vec::new()).tabs.is_empty());
    }
}
