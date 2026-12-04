use std::sync::Arc;

pub use woven_agents::TabInfo;
pub use woven_agents::tier::Tier;

pub const RAIL_ANCHORS: usize = 6;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum AgentState {
    #[default]
    Idle,
    Working,
    Waiting,
    Handoff,
}

impl AgentState {
    pub fn needs_you(self) -> bool {
        matches!(self, AgentState::Waiting | AgentState::Handoff)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ask {
    pub line: Arc<str>,
    pub lift: Tier,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Handover {
    pub tab: u64,
    pub line: Arc<str>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct LogLine {
    pub action: Arc<str>,
    pub site: Arc<str>,
    pub refused: Arc<str>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Agent {
    pub id: Arc<str>,
    pub name: Arc<str>,
    pub state: AgentState,
    pub doing: Arc<str>,
    pub tab: Option<u64>,
    pub ask: Option<Ask>,
    pub handover: Option<Handover>,
    pub log: Vec<LogLine>,
}

impl Agent {
    pub fn new(id: &str, name: &str, state: AgentState) -> Self {
        Agent {
            id: id.into(),
            name: name.into(),
            state,
            ..Default::default()
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub space: Arc<str>,
    pub tabs: Vec<TabInfo>,
    pub selected: u64,
    pub agents: Vec<Agent>,
}

impl Snapshot {
    pub fn kept(&self) -> impl Iterator<Item = &TabInfo> {
        self.tabs.iter().filter(|tab| tab.pinned)
    }

    pub fn open(&self) -> impl Iterator<Item = &TabInfo> {
        self.tabs.iter().filter(|tab| !tab.pinned)
    }

    pub fn anchors(&self) -> impl Iterator<Item = &TabInfo> {
        self.kept().take(RAIL_ANCHORS)
    }

    pub fn page_shown(&self) -> bool {
        self.tabs
            .iter()
            .any(|tab| tab.id == self.selected && !tab.url.is_empty())
    }

    pub fn agent(&self, id: &str) -> Option<&Agent> {
        self.agents.iter().find(|agent| agent.id.as_ref() == id)
    }
}

pub fn monogram(title: &str) -> String {
    title
        .chars()
        .find(|c| c.is_alphanumeric())
        .map_or_else(|| "·".into(), |c| c.to_uppercase().collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tab(id: u64, title: &str, url: &str, pinned: bool) -> TabInfo {
        TabInfo {
            id,
            title: title.into(),
            url: url.into(),
            pinned,
        }
    }

    #[test]
    fn kept_tabs_and_open_tabs_split_by_pin_and_keep_their_order() {
        let snapshot = Snapshot {
            tabs: vec![
                tab(1, "Mail", "https://mail.example", true),
                tab(2, "Docs", "https://docs.example", false),
                tab(3, "Chat", "https://chat.example", true),
                tab(4, "News", "https://news.example", false),
            ],
            ..Default::default()
        };
        let ids = |tabs: Vec<&TabInfo>| tabs.iter().map(|tab| tab.id).collect::<Vec<_>>();
        assert_eq!(ids(snapshot.kept().collect()), [1, 3]);
        assert_eq!(ids(snapshot.open().collect()), [2, 4]);
    }

    #[test]
    fn the_rail_anchors_at_most_a_two_by_three_grid_of_kept_tabs() {
        let snapshot = Snapshot {
            tabs: (1..=9)
                .map(|id| tab(id, "Kept", "https://example.com", true))
                .collect(),
            ..Default::default()
        };
        assert_eq!(snapshot.anchors().count(), 6);
        assert_eq!(snapshot.kept().count(), 9);
    }

    #[test]
    fn a_page_is_shown_only_when_the_selected_tab_has_a_url() {
        let mut snapshot = Snapshot {
            tabs: vec![
                tab(1, "New Tab", "", false),
                tab(2, "Docs", "https://d.example", false),
            ],
            selected: 1,
            ..Default::default()
        };
        assert!(!snapshot.page_shown());
        snapshot.selected = 2;
        assert!(snapshot.page_shown());
        snapshot.selected = 7;
        assert!(!snapshot.page_shown());
    }

    #[test]
    fn an_agent_is_found_by_its_id_and_only_waits_and_handoffs_need_you() {
        let snapshot = Snapshot {
            agents: vec![
                Agent::new("task-1", "Claude", AgentState::Working),
                Agent::new("task-2", "Codex", AgentState::Handoff),
            ],
            ..Default::default()
        };
        assert_eq!(
            snapshot.agent("task-2").map(|agent| agent.name.as_ref()),
            Some("Codex")
        );
        assert_eq!(snapshot.agent("task-3"), None);
        let needs: Vec<bool> = [
            AgentState::Idle,
            AgentState::Working,
            AgentState::Waiting,
            AgentState::Handoff,
        ]
        .map(AgentState::needs_you)
        .into();
        assert_eq!(needs, [false, false, true, true]);
    }

    #[test]
    fn a_monogram_is_the_first_letter_or_digit_uppercased() {
        assert_eq!(monogram("  github — pulls"), "G");
        assert_eq!(monogram("ßtraße"), "SS");
        assert_eq!(monogram("9to5"), "9");
        assert_eq!(monogram("—"), "·");
    }
}
