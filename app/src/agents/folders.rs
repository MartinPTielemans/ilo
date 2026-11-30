use std::path::Path;
use std::time::SystemTime;

use gpui::{Context, SharedString};
use serde_json::{Value, json};

use super::files::{self, Listed, Never, Row};
use super::wall::Granted;
use super::{Activity, Agents, LOG_LENGTH, entry_id};

pub const AGENT: &str = "folders";
pub const ADDED: &str = "folder_added";
pub const REMOVED: &str = "folder_removed";
pub const CAN_VIEW: &str = "Can view";
pub const CAN_EDIT: &str = "Can edit";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Folder {
    Thread,
    Added(SharedString),
}

#[derive(Clone, Default)]
pub struct Folders {
    view: Vec<Granted>,
    edit: Vec<Granted>,
}

impl Folders {
    fn row(&self, row: Row) -> &Vec<Granted> {
        match row {
            Row::Read => &self.view,
            Row::Change => &self.edit,
        }
    }

    fn row_mut(&mut self, row: Row) -> &mut Vec<Granted> {
        match row {
            Row::Read => &mut self.view,
            Row::Change => &mut self.edit,
        }
    }

    pub fn shown(&self, row: Row) -> Vec<Folder> {
        let thread = (row == Row::Change).then_some(Folder::Thread);
        let added = (self.row(row).iter()).map(|folder| Folder::Added(name_of(folder)));
        thread.into_iter().chain(added).collect()
    }

    fn add(&mut self, row: Row, folder: Granted) -> bool {
        if self.row(row).contains(&folder) {
            return false;
        }
        let other = match row {
            Row::Read => Row::Change,
            Row::Change => Row::Read,
        };
        self.row_mut(other).retain(|each| *each != folder);
        self.row_mut(row).push(folder);
        true
    }

    fn remove(&mut self, row: Row, index: usize) -> Option<Granted> {
        let index = match row {
            Row::Change => index.checked_sub(1)?,
            Row::Read => index,
        };
        let added = self.row_mut(row);
        (index < added.len()).then(|| added.remove(index))
    }

    pub fn listed(&self) -> Vec<Listed> {
        let view = (self.view.iter()).map(|folder| Listed::of(folder, Row::Read));
        let edit = (self.edit.iter()).map(|folder| Listed::of(folder, Row::Change));
        view.chain(edit).collect()
    }

    pub(super) fn saved(&self) -> Value {
        let paths = |row: &Vec<Granted>| -> Vec<String> {
            (row.iter())
                .map(|folder| folder.root().to_string_lossy().into_owned())
                .collect()
        };
        json!({ "view": paths(&self.view), "edit": paths(&self.edit) })
    }

    pub(super) fn read(saved: Option<&Value>, never: &Never) -> Folders {
        let mut folders = Folders::default();
        for row in [Row::Read, Row::Change] {
            let key = match row {
                Row::Read => "view",
                Row::Change => "edit",
            };
            let paths = (saved.and_then(|saved| saved.get(key)))
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str);
            for path in paths {
                match files::grant(Path::new(path), never) {
                    Some(folder) if folder.root() == Path::new(path) => {
                        folders.add(row, folder);
                    }
                    _ => crate::log!("browser: agents folders left one out"),
                }
            }
        }
        folders
    }
}

fn name_of(folder: &Granted) -> SharedString {
    files::shown_name(folder.root()).into()
}

fn row_name(row: Row) -> &'static str {
    match row {
        Row::Read => CAN_VIEW,
        Row::Change => CAN_EDIT,
    }
}

impl Agents {
    pub fn folders(&self, row: Row) -> Vec<Folder> {
        self.folders.shown(row)
    }

    pub fn listed_folders(&self) -> Vec<Listed> {
        self.folders.listed()
    }

    pub fn add_folder(&mut self, row: Row, picked: &Path, cx: &mut Context<Self>) -> bool {
        let never = Never::here(Some(self.tasks_dir()));
        let Some(folder) = files::grant(picked, &never) else {
            crate::log!("browser: agents folders refused one for {}", row_name(row));
            return false;
        };
        let name = name_of(&folder);
        if self.folders.add(row, folder) {
            self.note_folders(ADDED, row, &name);
            self.save();
            cx.notify();
        }
        true
    }

    pub fn remove_folder(&mut self, row: Row, index: usize, cx: &mut Context<Self>) {
        let Some(folder) = self.folders.remove(row, index) else {
            return;
        };
        self.note_folders(REMOVED, row, &name_of(&folder));
        self.save();
        cx.notify();
    }

    fn note_folders(&mut self, action: &str, row: Row, name: &str) {
        let target = format!("{}: {name}", row_name(row));
        crate::log!("browser: agents {action} to {}", row_name(row));
        let entry = Activity {
            at: SystemTime::now(),
            agent: AGENT.into(),
            connection: 0,
            action: SharedString::from(action.to_string()),
            site: SharedString::default(),
            target: target.into(),
            refused: SharedString::default(),
            steps: Vec::new(),
            by: SharedString::default(),
            id: entry_id(),
            url: SharedString::default(),
            sent: Vec::new(),
            said: SharedString::default(),
            tier: SharedString::default(),
            notes: SharedString::default(),
            strand: SharedString::default(),
            opened_in: None,
            call: 0,
            failed: None,
        };
        if self.log.len() >= LOG_LENGTH {
            self.log.remove(0);
        }
        self.log.push(entry);
    }
}
