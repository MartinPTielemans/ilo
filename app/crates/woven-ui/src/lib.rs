pub mod cell;
pub mod chrome;
pub mod glass;
pub mod layout;
pub mod model;
pub mod settings;
pub mod stage;
pub mod tokens;
pub mod view;

pub use chrome::Mode;
pub use model::{Agent, AgentState, Snapshot, TabInfo};
pub use view::{Host, WovenShell};

pub fn enabled() -> bool {
    std::env::var("BROWSER_UI").is_ok_and(|ui| ui.trim() == "2")
}
