use gpui::{Context, SharedString};

use crate::agents::Agents;
use crate::agents::access::ACCESS_ACTION;
use crate::agents::files::Given;
use crate::agents::lines::Happened;

pub(in crate::agents) fn revoked_told(by_user: bool, attached: bool) -> String {
    let who = match by_user {
        true => "The user revoked this task's folder.",
        false => concat!(env!("PRODUCT_NAME"), " revoked this task's folder."),
    };
    let mut told = format!(
        "{who} You can no longer read or change anything in it. Don't try to reach it another \
         way: carry on with the rest, and say what you couldn't finish. Only the user can give a \
         task a folder."
    );
    if attached {
        told.push_str(" The files attached to this task are still there.");
    }
    told
}

pub const REVOKED_LOGGED: &str = "You revoked its folder";

#[derive(Clone, PartialEq)]
pub struct FolderInUse {
    pub agent: SharedString,
    pub task: SharedString,
    pub folder: SharedString,
}

impl std::fmt::Debug for FolderInUse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FolderInUse")
            .field("agent", &self.agent)
            .finish()
    }
}

impl Agents {
    pub fn folders_in_use(&self) -> Vec<FolderInUse> {
        (self.tasks.tasks.iter().rev())
            .filter(|task| task.holds_files())
            .filter(|task| task.files.folder.is_some())
            .filter_map(|task| {
                Some(FolderInUse {
                    agent: task.agent.clone().into(),
                    task: task.title.clone(),
                    folder: task.names.folder.clone()?.into(),
                })
            })
            .collect()
    }

    pub fn revoke_folder(&mut self, agent: &str, cx: &mut Context<Self>) {
        let Some(task) = self.task_mut(agent).filter(|task| task.holds_files()) else {
            return;
        };
        let Some(folder) = task.files.folder.take() else {
            return;
        };
        let (runs, attached) = (task.cli().is_some(), task.files.attached.is_some());
        let files = Given {
            folder: Some(folder),
            attached: None,
        };
        self.place_in(agent, Happened::Revoked { files });
        self.note_on(agent, 0, ACCESS_ACTION, "", REVOKED_LOGGED, "");
        if runs {
            self.tell_task(agent, revoked_told(true, attached), false, cx);
        }
        cx.notify();
    }
}
