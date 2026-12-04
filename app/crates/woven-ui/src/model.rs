use std::sync::Arc;

pub use woven_agents::TabInfo;

pub const RAIL_ANCHORS: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentState {
    Idle,
    Working,
    NeedsYou,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Agent {
    pub name: Arc<str>,
    pub state: AgentState,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Snapshot {
    pub space: Arc<str>,
    pub tabs: Vec<TabInfo>,
    pub selected: u64,
    pub agents: Vec<Agent>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AgentsRow {
    pub lead: Arc<str>,
    pub active: usize,
    pub needs_you: bool,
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

    pub fn agents_row(&self) -> Option<AgentsRow> {
        let active: Vec<&Agent> = (self.agents.iter())
            .filter(|agent| agent.state != AgentState::Idle)
            .collect();
        let needing = active
            .iter()
            .find(|agent| agent.state == AgentState::NeedsYou);
        let lead = needing.or(active.first())?;
        Some(AgentsRow {
            lead: lead.name.clone(),
            active: active.len(),
            needs_you: needing.is_some(),
        })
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

    fn agent(name: &str, state: AgentState) -> Agent {
        Agent {
            name: name.into(),
            state,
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
    fn the_agents_row_vanishes_when_every_agent_is_idle() {
        let mut snapshot = Snapshot::default();
        assert_eq!(snapshot.agents_row(), None);
        snapshot.agents = vec![
            agent("claude", AgentState::Idle),
            agent("codex", AgentState::Idle),
        ];
        assert_eq!(snapshot.agents_row(), None);
        snapshot.agents[1].state = AgentState::Working;
        let row = snapshot
            .agents_row()
            .expect("a working agent shows the row");
        assert_eq!(
            (row.lead.as_ref(), row.active, row.needs_you),
            ("codex", 1, false)
        );
        snapshot.agents[1].state = AgentState::Idle;
        assert_eq!(snapshot.agents_row(), None);
    }

    #[test]
    fn an_agent_that_needs_you_leads_the_row() {
        let snapshot = Snapshot {
            agents: vec![
                agent("claude", AgentState::Working),
                agent("codex", AgentState::NeedsYou),
                agent("helper", AgentState::Idle),
            ],
            ..Default::default()
        };
        let row = snapshot.agents_row().expect("active agents show the row");
        assert_eq!(
            (row.lead.as_ref(), row.active, row.needs_you),
            ("codex", 2, true)
        );
    }

    #[test]
    fn a_monogram_is_the_first_letter_or_digit_uppercased() {
        assert_eq!(monogram("  github — pulls"), "G");
        assert_eq!(monogram("ßtraße"), "SS");
        assert_eq!(monogram("9to5"), "9");
        assert_eq!(monogram("—"), "·");
    }
}
