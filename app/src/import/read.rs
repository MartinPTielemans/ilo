use std::path::{Path, PathBuf};
use std::time::Duration;
use std::time::{SystemTime, UNIX_EPOCH};

use super::extensions::Extension;
use super::found::{Address, Found, FromProfile, Node, Page, Space, SpaceFrom, Tab};
use super::sources::{Family, Profile, Source};
use super::{chromium, firefox, safari};

pub const BAR_ROWS: usize = 12;

pub const HISTORY_DAYS: u64 = 90;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Spaces,
    Favorites,
    Bookmarks,
    OpenTabs,
    ReadingList,
    History,
    Addresses,
    Extensions,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Spaces => "Spaces",
            Kind::Favorites => "Favorites",
            Kind::Bookmarks => "Bookmarks",
            Kind::OpenTabs => "Open tabs",
            Kind::Addresses => "Addresses",
            Kind::ReadingList => "Reading List",
            Kind::History => "History",
            Kind::Extensions => "Extensions",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum ReadError {
    NoAccess,
    Failed(String),
}

impl std::fmt::Display for ReadError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReadError::NoAccess => f.write_str("the system doesn't let this app read them"),
            ReadError::Failed(error) => f.write_str(error),
        }
    }
}

impl From<std::io::Error> for ReadError {
    fn from(error: std::io::Error) -> ReadError {
        match error.kind() {
            std::io::ErrorKind::PermissionDenied => ReadError::NoAccess,
            _ => ReadError::Failed(error.to_string()),
        }
    }
}

impl From<rusqlite::Error> for ReadError {
    fn from(error: rusqlite::Error) -> ReadError {
        ReadError::Failed(error.to_string())
    }
}

impl From<String> for ReadError {
    fn from(error: String) -> ReadError {
        ReadError::Failed(error)
    }
}

pub fn kinds(source: &Source) -> &'static [Kind] {
    match (source.browser.family, super::sidebar::has(source)) {
        (Family::Chromium, true) if source.browser.name == "Arc" => &[
            Kind::Spaces,
            Kind::OpenTabs,
            Kind::Favorites,
            Kind::History,
            Kind::Addresses,
            Kind::Extensions,
        ],
        (Family::Chromium, true) => &[
            Kind::Spaces,
            Kind::OpenTabs,
            Kind::Favorites,
            Kind::Bookmarks,
            Kind::History,
            Kind::Addresses,
            Kind::Extensions,
        ],
        (Family::Firefox, true) => &[
            Kind::Spaces,
            Kind::OpenTabs,
            Kind::Favorites,
            Kind::Bookmarks,
            Kind::History,
        ],
        (Family::Safari, _) => &[Kind::Bookmarks, Kind::ReadingList, Kind::History],
        (Family::Firefox, false) => &[Kind::Bookmarks, Kind::History],
        (Family::Chromium, false) => &[
            Kind::Bookmarks,
            Kind::OpenTabs,
            Kind::History,
            Kind::Addresses,
            Kind::Extensions,
        ],
    }
}

pub fn has_any(source: &Source) -> bool {
    let files: &[&str] = match source.browser.family {
        Family::Chromium => &["Bookmarks", "History"],
        Family::Firefox => &["places.sqlite"],
        Family::Safari => return true,
    };
    super::sidebar::has(source)
        || (source.profiles.iter())
            .any(|profile| files.iter().any(|file| profile.path.join(file).is_file()))
}

pub fn read(source: &Source, picked: &[Kind], now: SystemTime) -> Result<Found, ReadError> {
    let mut found = Found::default();
    let wants = |kind| picked.contains(&kind);
    let sidebar = super::sidebar::has(source);
    if sidebar
        && [Kind::Spaces, Kind::OpenTabs, Kind::Favorites]
            .iter()
            .any(|kind| wants(*kind))
        && let Some(mut sidebar) = super::sidebar::read(source)?
    {
        keep_spaces(&mut sidebar, picked);
        found.spaces = sidebar.spaces;
        found.link_rules = sidebar.link_rules;
        found.link_otherwise = sidebar.link_otherwise;
        found.profiles = sidebar.profiles;
        found.left_out = sidebar.left_out;
        found.note = sidebar.note;
        if wants(Kind::Favorites) {
            found.favorites = sidebar.favorites;
        }
    }
    let name = source.browser.name;
    let since = now
        .checked_sub(Duration::from_secs(HISTORY_DAYS * 24 * 60 * 60))
        .unwrap_or(UNIX_EPOCH);
    let picked: Vec<Kind> = (picked.iter().copied())
        .filter(|kind| !sidebar || *kind != Kind::OpenTabs)
        .collect();
    for profile in &source.profiles {
        let read = match source.browser.family {
            Family::Chromium => chromium::read(&profile.path, &picked, since)?,
            Family::Firefox => firefox::read(&profile.path, &picked, since)?,
            Family::Safari => safari::read(&profile.path, &picked, since)?,
        };
        let from = from(profile);
        if !read.pinned.is_empty() || !read.today.is_empty() {
            found.spaces.push(Space {
                from: SpaceFrom::Bookmarks,
                name: if source.profiles.len() == 1 {
                    name.into()
                } else {
                    format!("{name} – {}", profile.name)
                },
                profile: from.clone(),
                icon: String::new(),
                theme: None,
                pinned: read.pinned,
                today: read.today,
            });
        }
        if !read.pages.is_empty() {
            found.history.push((from.clone(), read.pages));
        }
        if !read.addresses.is_empty() {
            found.addresses.push((from, read.addresses));
        }
        for extension in read.extensions {
            match found
                .extensions
                .iter_mut()
                .find(|each| each.id == extension.id)
            {
                Some(each) => each.pinned |= extension.pinned,
                None => found.extensions.push(extension),
            }
        }
    }
    Ok(found)
}

pub fn keep(found: &Found, source: &Source, picked: &[Kind]) -> Option<Found> {
    let wants = |kind| picked.contains(&kind);
    if source.browser.family == Family::Safari && wants(Kind::Bookmarks) != wants(Kind::ReadingList)
    {
        return None;
    }
    let mut found = found.clone();
    keep_spaces(&mut found, picked);
    if !wants(Kind::Favorites) {
        found.favorites.clear();
    }
    if !wants(Kind::History) {
        found.history.clear();
    }
    if !wants(Kind::Addresses) {
        found.addresses.clear();
    }
    if !wants(Kind::Extensions) {
        found.extensions.clear();
    }
    Some(found)
}

fn keep_spaces(found: &mut Found, picked: &[Kind]) {
    let wants = |kind| picked.contains(&kind);
    let spaces = wants(Kind::Spaces);
    let bookmarks = wants(Kind::Bookmarks) || wants(Kind::ReadingList);
    for space in &mut found.spaces {
        let pinned = match space.from {
            SpaceFrom::Sidebar => spaces,
            SpaceFrom::Bookmarks => bookmarks,
        };
        if !pinned {
            space.pinned.clear();
        }
        if !wants(Kind::OpenTabs) {
            space.today.clear();
        }
    }
    found.spaces.retain(|space| match space.from {
        SpaceFrom::Sidebar => spaces || !space.today.is_empty(),
        SpaceFrom::Bookmarks => !space.pinned.is_empty() || !space.today.is_empty(),
    });
    if !spaces {
        found.link_rules.clear();
        found.link_otherwise = None;
    }
    if !(spaces || wants(Kind::OpenTabs) || wants(Kind::Favorites)) {
        found.left_out.clear();
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tally {
    pub spaces: usize,
    pub pinned: usize,
    pub folders: usize,
    pub link_rules: usize,
    pub favorites: usize,
    pub bookmarks: usize,
    pub bookmark_folders: usize,
    pub open_tabs: usize,
    pub reading_list: usize,
    pub pages: usize,
    pub addresses: usize,
    pub extensions: usize,
}

pub fn tally(found: &Found, source: &Source) -> Tally {
    fn count(nodes: &[Node], tally: &mut (usize, usize)) {
        for node in nodes {
            match node {
                Node::Tab(_) => tally.0 += 1,
                Node::Split(split) => tally.0 += split.tabs.len(),
                Node::Folder { children, .. } => {
                    tally.1 += 1;
                    count(children, tally);
                }
            }
        }
    }
    let mut tally = Tally {
        link_rules: found.link_rules.len() + usize::from(found.link_otherwise.is_some()),
        favorites: found.favorites.iter().map(|(_, tabs)| tabs.len()).sum(),
        pages: found.history.iter().map(|(_, pages)| pages.len()).sum(),
        addresses: found.addresses.iter().map(|(_, each)| each.len()).sum(),
        extensions: found
            .extensions
            .iter()
            .filter(|each| !each.blocks_ads())
            .count(),
        ..Tally::default()
    };
    let safari = source.browser.family == Family::Safari;
    for space in &found.spaces {
        let mut pinned = &space.pinned[..];
        if safari
            && let Some((Node::Folder { name, children }, rest)) = pinned.split_last()
            && name == "Reading List"
        {
            tally.reading_list += children.len();
            pinned = rest;
        }
        let mut counted = (0, 0);
        count(pinned, &mut counted);
        match space.from {
            SpaceFrom::Sidebar => {
                tally.spaces += 1;
                (tally.pinned, tally.folders) =
                    (tally.pinned + counted.0, tally.folders + counted.1);
            }
            SpaceFrom::Bookmarks => {
                tally.bookmarks += counted.0;
                tally.bookmark_folders += counted.1;
            }
        }
        tally.open_tabs += space.today.len();
    }
    tally
}

pub fn bar_name(family: Family) -> &'static str {
    match family {
        Family::Chromium => "Bookmarks Bar",
        Family::Firefox => "Bookmarks Toolbar",
        Family::Safari => "Favorites Bar",
    }
}

pub fn folders(source: &Source, now: SystemTime) -> Result<Vec<String>, ReadError> {
    let found = read(source, &[Kind::Bookmarks], now)?;
    let bar = bar_name(source.browser.family);
    let mut names: Vec<String> = Vec::new();
    for node in found.spaces.iter().flat_map(|space| &space.pinned) {
        let name = match node {
            Node::Tab(_) | Node::Split(_) => bar,
            Node::Folder { name, .. } => name,
        };
        if !names.iter().any(|each| each == name) {
            names.push(name.into());
        }
    }
    Ok(names)
}

pub fn leave_out(found: &mut Found, left_out: &[String], family: Family) {
    if left_out.is_empty() {
        return;
    }
    let out = |name: &str| left_out.iter().any(|each| each == name);
    let bar = out(bar_name(family));
    for space in &mut found.spaces {
        space.pinned.retain(|node| match node {
            Node::Tab(_) | Node::Split(_) => !bar,
            Node::Folder { name, .. } => !out(name),
        });
    }
    found.spaces.retain(|space| !space.pinned.is_empty());
}

#[derive(Default)]
pub struct Read {
    pub pinned: Vec<Node>,
    pub today: Vec<Tab>,
    pub pages: Vec<Page>,
    pub addresses: Vec<Address>,
    pub extensions: Vec<Extension>,
}

pub(super) fn from(profile: &Profile) -> FromProfile {
    if profile.default {
        FromProfile::Default
    } else {
        FromProfile::Custom(profile.dir.clone())
    }
}

pub fn pinned(bar: Option<(String, Vec<Node>)>, folders: Vec<(String, Vec<Node>)>) -> Vec<Node> {
    let mut pinned = Vec::new();
    if let Some((name, children)) = bar.filter(|(_, children)| !children.is_empty()) {
        if children.len() <= BAR_ROWS {
            pinned = children;
        } else {
            pinned.push(Node::Folder { name, children });
        }
    }
    for (name, children) in folders {
        if !children.is_empty() {
            pinned.push(Node::Folder { name, children });
        }
    }
    pinned
}

pub fn folder_name(name: &str) -> String {
    match name.trim() {
        "" => "Folder".into(),
        name => name.into(),
    }
}

pub struct Copy {
    dir: PathBuf,
    pub path: PathBuf,
}

impl Copy {
    pub fn of(path: &Path) -> Result<Copy, ReadError> {
        use std::sync::atomic::{AtomicU32, Ordering};
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let dir = std::env::temp_dir().join(format!(
            "ilo-import-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir)?;
        let copy = Copy {
            path: dir.join(path.file_name().unwrap_or_default()),
            dir,
        };
        std::fs::copy(path, &copy.path)?;
        let mut wal = path.as_os_str().to_owned();
        wal.push("-wal");
        let wal = PathBuf::from(wal);
        if wal.is_file() {
            let mut to = copy.path.as_os_str().to_owned();
            to.push("-wal");
            std::fs::copy(&wal, to)?;
        }
        Ok(copy)
    }

    pub fn open(&self) -> Result<rusqlite::Connection, ReadError> {
        Ok(rusqlite::Connection::open(&self.path)?)
    }
}

impl Drop for Copy {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.dir).ok();
    }
}

pub fn micros(time: SystemTime) -> i64 {
    time.duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_micros() as i64)
}
