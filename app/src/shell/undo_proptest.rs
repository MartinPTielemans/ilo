use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

use gpui::Entity;
use proptest::prelude::*;

use crate::shell::{Shell, recorder::Recorder};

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

struct Window {
    shell: Entity<Shell>,
    host: Rc<Recorder>,
    world: World,
}

struct Two {
    first: Window,
    second: Window,
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(32))]


}
