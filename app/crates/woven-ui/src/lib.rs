pub mod agents_row;
pub mod button;
pub mod cell;
pub mod chrome;
pub mod cobrowse;
pub mod glass;
pub mod handoff;
pub mod layout;
pub mod model;
pub mod tokens;
pub mod view;

pub use agents_row::Answer;
pub use chrome::Mode;
pub use cobrowse::{CoBrowse, CoBrowseView};
pub use handoff::Move;
pub use model::{Agent, AgentState, Ask, Handover, LogLine, Snapshot, TabInfo, Tier};
pub use view::{Host, WovenShell};

pub fn enabled() -> bool {
    std::env::var("BROWSER_UI").is_ok_and(|ui| ui.trim() == "2")
}
