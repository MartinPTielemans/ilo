use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

use gpui::{AppContext, Entity, TestAppContext};
use proptest::prelude::*;

use super::{KEPT, Prop, Value};
use crate::shell::{Command, Folders, Shell, Split, recorder::Recorder};

const NAMES: [&str; 3] = ["Alpha", "Beta", "Gamma"];

#[derive(Clone, Debug)]
enum Op {
    Pin(usize),
    Unpin(usize),
    Reorder(usize, usize),
    IntoFolder(usize, usize, usize),
    Close(usize),
    CloseBelow(usize),
    Join(usize, usize, bool),
    Separate(usize),
    DeleteFolder(usize),
    RenameFolder(usize, usize),
    RenameTab(usize, usize),
    RenameSpace(usize),
    Select(usize),
    Clear,
    DeleteSpace,
    Undo,
    Redo,
    BesideClear,
    BesideDeleteSpace,
    BesideUndo,
    BesideRedo,
}

fn op() -> impl Strategy<Value = Op> {
    let pick = 0usize..64;
    prop_oneof![
        pick.clone().prop_map(Op::Pin),
        pick.clone().prop_map(Op::Unpin),
        (pick.clone(), pick.clone()).prop_map(|(a, b)| Op::Reorder(a, b)),
        (pick.clone(), pick.clone(), pick.clone()).prop_map(|(a, b, c)| Op::IntoFolder(a, b, c)),
        pick.clone().prop_map(Op::Close),
        pick.clone().prop_map(Op::CloseBelow),
        (pick.clone(), pick.clone(), any::<bool>()).prop_map(|(a, b, l)| Op::Join(a, b, l)),
        pick.clone().prop_map(Op::Separate),
        pick.clone().prop_map(Op::DeleteFolder),
        (pick.clone(), 0..NAMES.len()).prop_map(|(a, n)| Op::RenameFolder(a, n)),
        (pick.clone(), 0..NAMES.len()).prop_map(|(a, n)| Op::RenameTab(a, n)),
        (0..NAMES.len()).prop_map(Op::RenameSpace),
        pick.prop_map(Op::Select),
        Just(Op::Clear),
        Just(Op::DeleteSpace),
        Just(Op::Undo),
        Just(Op::Redo),
        Just(Op::BesideClear),
        Just(Op::BesideDeleteSpace),
        Just(Op::BesideUndo),
        Just(Op::BesideRedo),
    ]
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Row {
    Tab(u64),
    Folder(String, Vec<u64>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Shape {
    pinned: Vec<Row>,
    today: Vec<u64>,
    splits: BTreeSet<Vec<u64>>,
    names: BTreeMap<u64, String>,
    space: String,
}

#[derive(Default)]
struct World {
    space: u64,
    top: Vec<u64>,
    folders: Vec<(u64, String, Vec<u64>)>,
    today: Vec<u64>,
    splits: Vec<Vec<u64>>,
    selected: u64,
    space_name: String,
    original: HashMap<u64, u64>,
    closed: HashMap<u64, usize>,
    cleared: HashMap<u64, (Vec<(usize, u64)>, Vec<Vec<u64>>)>,
    deleted: Vec<u64>,
    fresh: u64,
}

fn number(word: Option<&str>) -> Result<u64, String> {
    word.and_then(|word| word.parse().ok())
        .ok_or_else(|| format!("no number in {word:?}"))
}

fn carry_name(host: &Recorder, from: u64, to: u64) {
    let name = host.names.borrow().get(&from).cloned();
    if let Some(name) = name {
        host.names.borrow_mut().insert(to, name);
    }
}

impl World {
    fn new(
        space: u64,
        top: Vec<u64>,
        folders: Vec<(u64, String, Vec<u64>)>,
        today: Vec<u64>,
    ) -> World {
        World {
            space,
            top,
            folders,
            today,
            space_name: "One".into(),
            fresh: 5000 + space * 1000,
            ..Default::default()
        }
    }

    fn canon(&self, tab: u64) -> u64 {
        self.original.get(&tab).copied().unwrap_or(tab)
    }

    fn is_folder(&self, id: u64) -> bool {
        self.folders.iter().any(|folder| folder.0 == id)
    }

    fn pinned_tabs(&self) -> Vec<u64> {
        let loose = self.top.iter().copied().filter(|&id| !self.is_folder(id));
        let held = self
            .folders
            .iter()
            .flat_map(|folder| folder.2.iter().copied());
        loose.chain(held).collect()
    }

    fn all_tabs(&self) -> Vec<u64> {
        let mut all = self.pinned_tabs();
        all.extend(&self.today);
        all
    }

    fn split_of(&self, tab: u64) -> Option<&Vec<u64>> {
        self.splits.iter().find(|split| split.contains(&tab))
    }

    fn loose_today(&self) -> Vec<u64> {
        (self.today.iter().copied())
            .filter(|&tab| self.split_of(tab).is_none())
            .collect()
    }

    fn outside_splits(&self, mut at: usize) -> usize {
        while at > 0 && at < self.today.len() {
            let (before, after) = (self.today[at - 1], self.today[at]);
            match self.split_of(before) {
                Some(split) if split.contains(&after) => at += 1,
                _ => break,
            }
        }
        at
    }

    fn leave_split(&mut self, tab: u64) {
        for split in &mut self.splits {
            split.retain(|&each| each != tab);
        }
        self.splits.retain(|split| split.len() > 1);
    }

    fn take_out(&mut self, tab: u64) -> bool {
        let known = self.all_tabs().contains(&tab);
        self.top.retain(|&each| each != tab);
        for folder in &mut self.folders {
            folder.2.retain(|&each| each != tab);
        }
        self.today.retain(|&each| each != tab);
        known
    }

    fn close(&mut self, tab: u64) -> Result<(), String> {
        if self.pinned_tabs().contains(&tab) {
            return Ok(());
        }
        let at = (self.today.iter().position(|&each| each == tab))
            .ok_or_else(|| format!("closed tab {tab} that isn't open"))?;
        self.today.remove(at);
        self.leave_split(tab);
        self.closed.insert(tab, at);
        Ok(())
    }

    fn apply(&mut self, edit: &str, names: &Rc<Recorder>) -> Result<(), String> {
        let words: Vec<&str> = edit.split(' ').collect();
        let word = |at: usize| words.get(at).copied();
        match (word(0), word(1)) {
            (Some("close"), Some("below")) => {
                let tab = number(word(2))?;
                let last = self.split_of(tab).and_then(|split| split.last().copied());
                let last = last.unwrap_or(tab);
                let at = (self.today.iter().position(|&each| each == last))
                    .ok_or_else(|| format!("closed below {tab}, which isn't in Today"))?;
                for below in self.today[at + 1..].to_vec().into_iter().rev() {
                    self.close(below)?;
                }
            }
            (Some("close"), _) => self.close(number(word(1))?)?,
            (Some("reopen"), _) => {
                let (closed, made) = (number(word(1))?, number(word(3))?);
                let at = (self.closed.remove(&closed))
                    .ok_or_else(|| format!("reopened {closed}, which never closed"))?;
                self.today.insert(at.min(self.today.len()), made);
                self.original.insert(made, self.canon(closed));
                carry_name(names, closed, made);
            }
            (Some("pinned"), Some("url")) => {}
            (Some("pinned"), _) => {
                let tab = number(word(1))?;
                if !self.take_out(tab) {
                    return Err(format!("pinned {tab}, which isn't open"));
                }
                self.leave_split(tab);
                match word(2) {
                    Some("true") => self.top.push(tab),
                    _ => self.today.insert(0, tab),
                }
            }
            (Some("move"), _) => {
                let tab = number(word(1))?;
                let (folder, index) = (number(word(3))?, number(word(4))? as usize);
                if !self.take_out(tab) {
                    return Err(format!("moved {tab}, which isn't open"));
                }
                match (word(2), folder) {
                    (Some("true"), 0) => self.top.insert(index.min(self.top.len()), tab),
                    (Some("true"), folder) => {
                        let rows = (self.folders.iter_mut().find(|each| each.0 == folder))
                            .ok_or_else(|| format!("moved {tab} into missing folder {folder}"))?;
                        rows.2.insert(index.min(rows.2.len()), tab);
                    }
                    _ => {
                        let at = self.outside_splits(index.min(self.today.len()));
                        self.today.insert(at, tab)
                    }
                }
            }
            (Some("split"), Some("stacked")) => {}
            (Some("split"), _) => {
                let (tab, with) = (number(word(1))?, number(word(2))?);
                let left = word(3) == Some("true");
                if !self.today.contains(&tab) || !self.today.contains(&with) {
                    return Err(format!("split {tab} with {with} outside Today"));
                }
                self.leave_split(tab);
                self.today.retain(|&each| each != tab);
                let at = self.today.iter().position(|&each| each == with).unwrap();
                self.today.insert(if left { at } else { at + 1 }, tab);
                match self.splits.iter_mut().find(|split| split.contains(&with)) {
                    Some(split) => {
                        let at = split.iter().position(|&each| each == with).unwrap();
                        split.insert(if left { at } else { at + 1 }, tab);
                    }
                    None if left => self.splits.push(vec![tab, with]),
                    None => self.splits.push(vec![with, tab]),
                }
            }
            (Some("separate"), _) => {
                let tab = number(word(1))?;
                let Some(split) = self.split_of(tab).cloned() else {
                    return Err(format!("separated {tab}, which is in no split"));
                };
                self.leave_split(tab);
                self.today.retain(|&each| each != tab);
                let last = split.iter().rev().find(|&&each| each != tab).unwrap();
                let at = self.today.iter().position(|each| each == last).unwrap();
                self.today.insert(at + 1, tab);
            }
            (Some("delete"), Some("folder")) => {
                let folder = number(word(2))?;
                let at = (self.top.iter().position(|&each| each == folder))
                    .ok_or_else(|| format!("deleted missing folder {folder}"))?;
                let held = self
                    .folders
                    .iter()
                    .position(|each| each.0 == folder)
                    .unwrap();
                let (_, _, rows) = self.folders.remove(held);
                self.top.splice(at..=at, rows);
            }
            (Some("delete"), Some("space")) => self.deleted.push(number(word(2))?),
            (Some("folder"), _) => {
                let (made, name) = (number(word(1))?, word(3).unwrap_or_default());
                let (parent, index) = (number(word(4))?, number(word(5))? as usize);
                if parent != 0 {
                    return Err(format!("made folder {made} inside {parent}"));
                }
                self.top.insert(index.min(self.top.len()), made);
                self.folders.push((made, name.into(), Vec::new()));
            }
            (Some("rename"), Some("folder")) => {
                let folder = number(word(2))?;
                let name = words[3..].join(" ");
                let found = (self.folders.iter_mut().find(|each| each.0 == folder))
                    .ok_or_else(|| format!("renamed missing folder {folder}"))?;
                found.1 = name;
            }
            (Some("rename"), Some("tab")) => {
                let tab = number(word(2))?;
                if !self.all_tabs().contains(&tab) {
                    return Err(format!("renamed tab {tab}, which isn't open"));
                }
            }
            (Some("rename"), Some("space")) => {
                if number(word(2))? == self.space {
                    self.space_name = words[3..].join(" ");
                }
            }
            (Some("clear"), Some("as")) => {
                let id = number(word(2))?;
                let keep: Vec<u64> = match self.split_of(self.selected) {
                    Some(split) => split.clone(),
                    None => vec![self.selected],
                };
                let gone: Vec<(usize, u64)> = (self.today.iter().copied().enumerate())
                    .filter(|(_, tab)| !keep.contains(tab))
                    .collect();
                let splits: Vec<Vec<u64>> = (self.splits.iter())
                    .filter(|split| !split.iter().any(|tab| keep.contains(tab)))
                    .cloned()
                    .collect();
                self.splits
                    .retain(|split| split.iter().any(|tab| keep.contains(tab)));
                self.today.retain(|tab| keep.contains(tab));
                self.cleared.insert(id, (gone, splits));
            }
            (Some("undo"), Some("clear")) => {
                let id = number(word(2))?;
                let (gone, splits) = (self.cleared.remove(&id))
                    .ok_or_else(|| format!("undid clear {id}, which this window never made"))?;
                let mut made = HashMap::new();
                for (at, tab) in gone {
                    self.fresh += 1;
                    made.insert(tab, self.fresh);
                    self.today.insert(at.min(self.today.len()), self.fresh);
                    self.original.insert(self.fresh, self.canon(tab));
                    carry_name(names, tab, self.fresh);
                }
                for split in splits {
                    self.splits
                        .push(split.iter().map(|tab| made[tab]).collect());
                }
            }
            (Some("undo"), Some("delete")) => {
                let space = number(word(3))?;
                let at =
                    (self.deleted.iter().position(|&each| each == space)).ok_or_else(|| {
                        format!("undid deleting space {space}, which this window never deleted")
                    })?;
                self.deleted.remove(at);
            }
            _ => return Err(format!("unmodelled edit {edit}")),
        }
        Ok(())
    }

    fn shape(&self, names: &Recorder) -> Shape {
        let pinned = (self.top.iter())
            .map(
                |&id| match self.folders.iter().find(|folder| folder.0 == id) {
                    Some((_, name, rows)) => Row::Folder(
                        name.clone(),
                        rows.iter().map(|&tab| self.canon(tab)).collect(),
                    ),
                    None => Row::Tab(self.canon(id)),
                },
            )
            .collect();
        let names = names.names.borrow();
        Shape {
            pinned,
            today: self.today.iter().map(|&tab| self.canon(tab)).collect(),
            splits: (self.splits.iter())
                .map(|split| split.iter().map(|&tab| self.canon(tab)).collect())
                .collect(),
            names: (self.all_tabs().into_iter())
                .filter_map(|tab| Some((self.canon(tab), names.get(&tab)?.clone())))
                .filter(|(_, name)| !name.is_empty())
                .collect(),
            space: self.space_name.clone(),
        }
    }
}

fn spaces(first: &str) -> Vec<crate::shell::SpaceEntry> {
    vec![
        (
            1,
            first.to_string().into(),
            None,
            1,
            "".into(),
            "".into(),
            "".into(),
        ),
        (2, "Two".into(), None, 1, "".into(), "".into(), "".into()),
        (3, "Three".into(), None, 2, "".into(), "".into(), "".into()),
    ]
}

struct Window {
    shell: Entity<Shell>,
    host: Rc<Recorder>,
    world: World,
}

impl Window {
    fn open(cx: &mut TestAppContext, host: Rc<Recorder>, world: World) -> Window {
        let shell = cx.new(|cx| Shell::new(host.clone(), cx));
        shell.update(cx, |shell, cx| {
            shell.set_spaces(spaces("One"), cx);
            shell.set_space(1, cx);
        });
        let mut window = Window { shell, host, world };
        window.world.selected = window.world.today[0];
        window.report(cx);
        window.shell.update(cx, |shell, cx| {
            shell.set_selected(window.world.selected, cx)
        });
        window.host.take();
        window.host.take_edits();
        window
    }

    fn report(&self, cx: &mut TestAppContext) {
        let world = &self.world;
        let mut pinned = Vec::new();
        let mut folders = Folders::default();
        for &id in &world.top {
            pinned.push(id);
            if let Some((_, name, rows)) = world.folders.iter().find(|folder| folder.0 == id) {
                folders.folders.insert(id, (name.clone().into(), true));
                for &row in rows {
                    pinned.push(row);
                    folders.parents.insert(row, id);
                }
            }
        }
        let splits = (world.splits.iter())
            .map(|tabs| Split {
                tabs: tabs.clone(),
                ..Default::default()
            })
            .collect();
        let (today, space) = (world.today.clone(), world.space_name.clone());
        self.shell.update(cx, |shell, cx| {
            shell.set_spaces(spaces(&space), cx);
            shell.set_tabs(1, pinned, today, splits, folders, cx);
        });
    }

    fn settle(&mut self, cx: &mut TestAppContext) -> Result<(), TestCaseError> {
        for edit in self.host.take_edits() {
            self.world
                .apply(&edit, &self.host)
                .map_err(TestCaseError::fail)?;
        }
        for call in self.host.take() {
            if let Some(tab) = call.strip_prefix("select ") {
                self.world.selected = tab.parse().unwrap_or(self.world.selected);
            }
        }
        let all = self.world.all_tabs();
        let lost = !all.contains(&self.world.selected);
        if lost {
            self.world.selected = (self.world.today.first().or(all.first()))
                .copied()
                .unwrap_or_default();
        }
        self.report(cx);
        if lost && self.world.selected != 0 {
            let tab = self.world.selected;
            self.shell
                .update(cx, |shell, cx| shell.set_selected(tab, cx));
            self.host.take();
        }
        let (undo, redo) = self.shell.read_with(cx, |shell, _| {
            (
                shell.history.stack.undos().len(),
                shell.history.stack.redos().len(),
            )
        });
        prop_assert!(undo <= KEPT, "{undo} steps kept to undo");
        prop_assert!(redo <= KEPT, "{redo} steps kept to redo");
        Ok(())
    }

    fn depth(&self, cx: &mut TestAppContext) -> usize {
        self.shell
            .read_with(cx, |shell, _| shell.history.stack.undos().len())
    }

    fn undo(&mut self, cx: &mut TestAppContext) -> Result<bool, TestCaseError> {
        let did = self.shell.update(cx, |shell, cx| shell.undo(cx));
        self.settle(cx)?;
        Ok(did)
    }

    fn redo(&mut self, cx: &mut TestAppContext) -> Result<bool, TestCaseError> {
        let did = self.shell.update(cx, |shell, cx| shell.redo(cx));
        self.settle(cx)?;
        Ok(did)
    }

    fn pick<T: Copy>(list: &[T], at: usize) -> Option<T> {
        (!list.is_empty()).then(|| list[at % list.len()])
    }

    fn act(&mut self, op: &Op, cx: &mut TestAppContext) -> bool {
        let world = &self.world;
        let loose = world.loose_today();
        let pinned = world.pinned_tabs();
        let folders: Vec<u64> = world.folders.iter().map(|folder| folder.0).collect();
        let shell = self.shell.clone();
        let run = |cx: &mut TestAppContext,
                   does: &dyn Fn(&mut Shell, &mut gpui::Context<Shell>)| {
            shell.update(cx, |shell, cx| does(shell, cx));
            true
        };
        match *op {
            Op::Pin(at) => match Self::pick(&loose, at) {
                Some(tab) => run(cx, &|shell, cx| shell.pin_tab(tab, true, cx)),
                None => false,
            },
            Op::Unpin(at) => match Self::pick(&pinned, at) {
                Some(tab) => run(cx, &|shell, cx| shell.pin_tab(tab, false, cx)),
                None => false,
            },
            Op::Reorder(at, to) => match Self::pick(&loose, at) {
                Some(tab) => {
                    let to = to % world.today.len();
                    run(cx, &|shell, cx| shell.move_tab_to(tab, false, 0, to, cx))
                }
                None => false,
            },
            Op::IntoFolder(at, into, to) => {
                let tabs: Vec<u64> = loose.iter().chain(&pinned).copied().collect();
                match (Self::pick(&tabs, at), Self::pick(&folders, into)) {
                    (Some(tab), Some(folder)) => {
                        let rows = world.folders.iter().find(|each| each.0 == folder).unwrap();
                        let to = to % (rows.2.len() + 1);
                        run(cx, &|shell, cx| {
                            shell.move_tab_to(tab, true, folder, to, cx)
                        })
                    }
                    _ => false,
                }
            }
            Op::Close(at) => match Self::pick(&loose, at) {
                Some(tab) => run(cx, &|shell, cx| shell.close_tab(tab, false, cx)),
                None => false,
            },
            Op::CloseBelow(at) => {
                let clean: Vec<u64> = (loose.iter().copied())
                    .filter(|tab| {
                        let from = world.today.iter().position(|each| each == tab).unwrap();
                        world.today[from..]
                            .iter()
                            .all(|each| world.split_of(*each).is_none())
                    })
                    .collect();
                match Self::pick(&clean, at) {
                    Some(tab) => run(cx, &|shell, cx| shell.close_tabs_below(tab, cx)),
                    None => false,
                }
            }
            Op::Join(at, with, left) => {
                let room: Vec<u64> = (world.today.iter().copied())
                    .filter(|tab| world.split_of(*tab).is_none_or(|split| split.len() < 3))
                    .collect();
                match (Self::pick(&loose, at), Self::pick(&room, with)) {
                    (Some(tab), Some(with)) if tab != with => run(cx, &|shell, cx| {
                        shell.join_split(tab, with, left, false, cx)
                    }),
                    _ => false,
                }
            }
            Op::Separate(at) => {
                let split: Vec<u64> = world.splits.iter().flatten().copied().collect();
                match Self::pick(&split, at) {
                    Some(tab) => run(cx, &|shell, cx| shell.separate_tab(tab, cx)),
                    None => false,
                }
            }
            Op::DeleteFolder(at) => match Self::pick(&folders, at) {
                Some(folder) => run(cx, &|shell, cx| shell.delete_folder_now(folder, cx)),
                None => false,
            },
            Op::RenameFolder(at, name) => match Self::pick(&folders, at) {
                Some(folder) => run(cx, &|shell, cx| {
                    let name = Value::Text(NAMES[name].into());
                    shell.change(Prop::FolderName(folder), name, cx)
                }),
                None => false,
            },
            Op::RenameTab(at, name) => match Self::pick(&world.all_tabs(), at) {
                Some(tab) => run(cx, &|shell, cx| {
                    shell.change(Prop::TabName(tab), Value::Text(NAMES[name].into()), cx)
                }),
                None => false,
            },
            Op::RenameSpace(name) => run(cx, &|shell, cx| {
                shell.change(Prop::SpaceName(1), Value::Text(NAMES[name].into()), cx)
            }),
            Op::Select(at) => {
                if let Some(tab) = Self::pick(&world.all_tabs(), at) {
                    self.world.selected = tab;
                    shell.update(cx, |shell, cx| shell.set_selected(tab, cx));
                }
                false
            }
            Op::Clear => run(cx, &|shell, cx| shell.run(Command::Clear, "ui", cx)),
            Op::DeleteSpace if !world.deleted.contains(&2) => {
                run(cx, &|shell, cx| shell.delete_space_now(2, cx))
            }
            _ => false,
        }
    }
}

struct Two {
    first: Window,
    second: Window,
}

impl Two {
    fn new(cx: &mut TestAppContext) -> Two {
        let world = World::new(
            1,
            vec![4, 5],
            vec![(5, "Reading".into(), vec![6, 7])],
            vec![10, 11, 12, 13, 14],
        );
        let first = Window::open(cx, Rc::new(Recorder::default()), world);
        let host = Rc::new(Recorder::beside(&first.host));
        let second = Window::open(
            cx,
            host,
            World::new(1, Vec::new(), Vec::new(), vec![20, 21, 22]),
        );
        Two { first, second }
    }

    fn run(&mut self, op: &Op, cx: &mut TestAppContext) -> Result<(), TestCaseError> {
        match op {
            Op::Undo => drop(self.first.undo(cx)?),
            Op::Redo => drop(self.first.redo(cx)?),
            Op::BesideUndo => drop(self.second.undo(cx)?),
            Op::BesideRedo => drop(self.second.redo(cx)?),
            Op::BesideClear => {
                let shell = self.second.shell.clone();
                shell.update(cx, |shell, cx| shell.run(Command::Clear, "ui", cx));
                self.second.settle(cx)?;
            }
            Op::BesideDeleteSpace => {
                if !self.second.world.deleted.contains(&3) {
                    let shell = self.second.shell.clone();
                    shell.update(cx, |shell, cx| shell.delete_space_now(3, cx));
                }
                self.second.settle(cx)?;
            }
            op => self.undone_and_done_again(op, cx)?,
        }
        Ok(())
    }

    fn undone_and_done_again(
        &mut self,
        op: &Op,
        cx: &mut TestAppContext,
    ) -> Result<(), TestCaseError> {
        let window = &mut self.first;
        let before = window.world.shape(&window.host);
        let second = self.second.world.shape(&self.second.host);
        let depth = window.depth(cx);
        if !window.act(op, cx) {
            return window.settle(cx);
        }
        window.settle(cx)?;
        if window.depth(cx) <= depth {
            return Ok(());
        }
        let done = window.world.shape(&window.host);
        prop_assert!(
            window.undo(cx)?,
            "{op:?} kept a step that couldn't be undone"
        );
        prop_assert_eq!(
            &window.world.shape(&window.host),
            &before,
            "undoing {:?}",
            op
        );
        prop_assert!(window.redo(cx)?, "{op:?} couldn't be done again");
        prop_assert_eq!(&window.world.shape(&window.host), &done, "redoing {:?}", op);
        prop_assert!(window.undo(cx)?, "{op:?} couldn't be undone twice");
        prop_assert_eq!(
            &window.world.shape(&window.host),
            &before,
            "undoing {:?} again",
            op
        );
        prop_assert!(window.redo(cx)?, "{op:?} couldn't be done a third time");
        prop_assert_eq!(
            &window.world.shape(&window.host),
            &done,
            "redoing {:?} again",
            op
        );
        prop_assert_eq!(
            self.second.world.shape(&self.second.host),
            second,
            "{:?} in the first window changed the second",
            op
        );
        Ok(())
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]

    #[test]
    fn every_step_undoes_to_where_it_was_and_redoes_to_where_it_went(
        ops in prop::collection::vec(op(), 5..25),
    ) {
        let mut cx = TestAppContext::single();
        let mut two = Two::new(&mut cx);
        for op in &ops {
            two.run(op, &mut cx)?;
        }
        while two.first.undo(&mut cx)? {}
        while two.second.undo(&mut cx)? {}
    }

    #[test]
    fn the_history_keeps_at_most_its_limit_and_undoes_each_kept_step(
        renames in 1usize..(KEPT + 40),
    ) {
        let mut cx = TestAppContext::single();
        let mut two = Two::new(&mut cx);
        for each in 0..renames {
            two.first.act(&Op::RenameTab(0, each % NAMES.len()), &mut cx);
            two.first.settle(&mut cx)?;
        }
        let kept = two.first.depth(&mut cx);
        prop_assert_eq!(kept, renames.min(KEPT));
        let mut undone = 0;
        while two.first.undo(&mut cx)? {
            undone += 1;
        }
        prop_assert_eq!(undone, kept);
    }
}

#[test]
fn a_folder_undone_after_its_tab_was_cleared_comes_back_without_it() {
    let mut cx = TestAppContext::single();
    let mut two = Two::new(&mut cx);
    for op in [Op::DeleteFolder(0), Op::Unpin(1), Op::Pin(1), Op::Clear] {
        two.run(&op, &mut cx).unwrap();
    }
    while two.first.undo(&mut cx).unwrap() {}
    let shape = two.first.world.shape(&two.first.host);
    assert_eq!(
        shape.pinned,
        [Row::Tab(4), Row::Folder("Reading".into(), vec![7])]
    );
}
