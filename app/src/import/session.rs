use std::collections::HashMap;
use std::path::Path;

use super::found::{Tab, opens_here};
use super::read::ReadError;

const SIGNATURE: &[u8] = b"SNSS";
const VERSION: i32 = 3;
const MARKER: u8 = 255;

const SET_TAB_WINDOW: u8 = 0;
const SET_TAB_INDEX_IN_WINDOW: u8 = 2;
const PRUNED_FROM_BACK: u8 = 5;
const UPDATE_TAB_NAVIGATION: u8 = 6;
const SET_SELECTED_NAVIGATION_INDEX: u8 = 7;
const SET_WINDOW_TYPE: u8 = 9;
const PRUNED_FROM_FRONT: u8 = 11;
const TAB_CLOSED: u8 = 16;
const WINDOW_CLOSED: u8 = 17;
const PRUNED: u8 = 24;

const NORMAL_WINDOW: i32 = 0;

pub fn open_tabs(profile: &Path) -> Result<Vec<Tab>, ReadError> {
    let dir = profile.join("Sessions");
    let entries = match std::fs::read_dir(&dir) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };
    let mut files: Vec<(u64, std::path::PathBuf)> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name();
            let time = name.to_str()?.strip_prefix("Session_")?.parse().ok()?;
            Some((time, entry.path()))
        })
        .collect();
    files.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, path) in files {
        if let Some(tabs) = parse(&std::fs::read(path)?) {
            return Ok(tabs);
        }
    }
    Ok(Vec::new())
}

#[derive(Default)]
struct SessionTab {
    window: i32,
    index: i32,
    pages: Vec<(i32, Tab)>,
    current: i32,
}

pub fn parse(bytes: &[u8]) -> Option<Vec<Tab>> {
    if bytes.get(..4)? != SIGNATURE || int(bytes, 4)? != VERSION {
        return None;
    }
    let mut tabs: HashMap<i32, SessionTab> = HashMap::new();
    let mut windows: HashMap<i32, i32> = HashMap::new();
    let mut marked = false;
    let mut at = 8;
    while let Some(size) = bytes.get(at..at + 2) {
        let size = u16::from_le_bytes([size[0], size[1]]) as usize;
        let Some(command) = bytes.get(at + 2..at + 2 + size).filter(|_| size > 0) else {
            break;
        };
        at += 2 + size;
        let (id, body) = (command[0], &command[1..]);
        let ints = |count: usize| {
            (0..count)
                .map(|n| int(body, n * 4))
                .collect::<Option<Vec<_>>>()
        };
        match id {
            MARKER => marked = true,
            SET_TAB_WINDOW => {
                if let Some([window, id]) = ints(2).as_deref() {
                    tab(&mut tabs, *id).window = *window;
                }
            }
            SET_TAB_INDEX_IN_WINDOW => {
                if let Some([id, index]) = ints(2).as_deref() {
                    tab(&mut tabs, *id).index = *index;
                }
            }
            SET_SELECTED_NAVIGATION_INDEX => {
                if let Some([id, index]) = ints(2).as_deref() {
                    tab(&mut tabs, *id).current = *index;
                }
            }
            SET_WINDOW_TYPE => {
                if let Some([id, kind]) = ints(2).as_deref() {
                    windows.insert(*id, *kind);
                }
            }
            TAB_CLOSED => {
                if let Some([id]) = ints(1).as_deref() {
                    tabs.remove(id);
                }
            }
            WINDOW_CLOSED => {
                if let Some([id]) = ints(1).as_deref() {
                    windows.remove(id);
                }
            }
            PRUNED_FROM_BACK => {
                if let Some([id, index]) = ints(2).as_deref() {
                    tab(&mut tabs, *id).pages.retain(|(each, _)| each < index);
                }
            }
            PRUNED_FROM_FRONT => {
                if let Some([id, count]) = ints(2).as_deref()
                    && *count > 0
                {
                    prune(tab(&mut tabs, *id), 0, *count);
                }
            }
            PRUNED => {
                if let Some([id, index, count]) = ints(3).as_deref()
                    && *index >= 0
                    && *count > 0
                {
                    prune(tab(&mut tabs, *id), *index, *count);
                }
            }
            UPDATE_TAB_NAVIGATION => {
                if let Some((id, index, page)) = navigation(body) {
                    let pages = &mut tab(&mut tabs, id).pages;
                    match pages.iter().position(|(each, _)| *each >= index) {
                        Some(at) if pages[at].0 == index => pages[at].1 = page,
                        Some(at) => pages.insert(at, (index, page)),
                        None => pages.push((index, page)),
                    }
                }
            }
            _ => {}
        }
    }
    if !marked {
        return None;
    }
    let mut open: Vec<(i32, i32, i32, SessionTab)> = tabs
        .into_iter()
        .filter(|(_, tab)| windows.get(&tab.window) == Some(&NORMAL_WINDOW))
        .map(|(id, tab)| (tab.window, tab.index, id, tab))
        .collect();
    open.sort_by_key(|&(window, index, id, _)| (window, index, id));
    Some(
        open.into_iter()
            .filter_map(|(_, _, _, tab)| {
                let at = tab
                    .pages
                    .iter()
                    .position(|(index, _)| *index >= tab.current);
                let (_, page) = at.map_or(tab.pages.last(), |at| tab.pages.get(at))?;
                opens_here(&page.url).then(|| page.clone())
            })
            .collect(),
    )
}

fn tab(tabs: &mut HashMap<i32, SessionTab>, id: i32) -> &mut SessionTab {
    tabs.entry(id).or_default()
}

fn prune(tab: &mut SessionTab, index: i32, count: i32) {
    let end = index.saturating_add(count);
    if (index..end).contains(&tab.current) {
        tab.current = index - 1;
    } else if tab.current >= end {
        tab.current -= count;
    }
    tab.pages.retain(|(each, _)| !(index..end).contains(each));
    for (each, _) in &mut tab.pages {
        if *each >= index {
            *each -= count;
        }
    }
}

fn navigation(body: &[u8]) -> Option<(i32, i32, Tab)> {
    let mut pickle = Pickle::new(body)?;
    let id = pickle.int()?;
    let index = pickle.int()?;
    let url = String::from_utf8_lossy(pickle.string()?).into_owned();
    Some((
        id,
        index,
        Tab {
            url,
            name: String::new(),
        },
    ))
}

fn int(bytes: &[u8], at: usize) -> Option<i32> {
    let bytes = bytes.get(at..at + 4)?;
    Some(i32::from_le_bytes(bytes.try_into().ok()?))
}

struct Pickle<'a> {
    payload: &'a [u8],
    at: usize,
}

impl<'a> Pickle<'a> {
    fn new(data: &'a [u8]) -> Option<Pickle<'a>> {
        let size = int(data, 0)?.try_into().ok()?;
        let payload = data.get(4..)?.get(..size)?;
        Some(Pickle { payload, at: 0 })
    }

    fn int(&mut self) -> Option<i32> {
        let value = int(self.payload, self.at)?;
        self.at += 4;
        Some(value)
    }

    fn string(&mut self) -> Option<&'a [u8]> {
        let size: usize = self.int()?.try_into().ok()?;
        let bytes = self.payload.get(self.at..self.at.checked_add(size)?)?;
        self.at += size.next_multiple_of(4);
        Some(bytes)
    }
}

#[cfg(test)]
mod properties {
    use proptest::prelude::*;

    fn command() -> impl Strategy<Value = Vec<u8>> {
        (
            prop_oneof![
                Just(super::MARKER),
                Just(super::SET_TAB_WINDOW),
                Just(super::SET_TAB_INDEX_IN_WINDOW),
                Just(super::PRUNED_FROM_BACK),
                Just(super::UPDATE_TAB_NAVIGATION),
                Just(super::SET_SELECTED_NAVIGATION_INDEX),
                Just(super::SET_WINDOW_TYPE),
                Just(super::PRUNED_FROM_FRONT),
                Just(super::TAB_CLOSED),
                Just(super::WINDOW_CLOSED),
                Just(super::PRUNED),
                any::<u8>(),
            ],
            proptest::collection::vec(
                prop_oneof![
                    any::<i32>().prop_map(i32::to_le_bytes),
                    (-3i32..4).prop_map(i32::to_le_bytes),
                ],
                0..5,
            ),
            proptest::collection::vec(any::<u8>(), 0..4),
        )
            .prop_map(|(id, ints, tail)| {
                let mut body = vec![id];
                body.extend(ints.concat());
                body.extend(tail);
                let mut command = (body.len() as u16).to_le_bytes().to_vec();
                command.extend(body);
                command
            })
    }

    proptest! {
        #[test]
        fn any_session_file_reads_without_a_crash(
            commands in proptest::collection::vec(command(), 0..30),
            tail in proptest::collection::vec(any::<u8>(), 0..6),
        ) {
            let mut bytes = super::SIGNATURE.to_vec();
            bytes.extend(super::VERSION.to_le_bytes());
            bytes.extend(commands.concat());
            bytes.extend(tail);
            if let Some(tabs) = super::parse(&bytes) {
                for tab in tabs {
                    prop_assert!(super::opens_here(&tab.url));
                }
            }
        }
    }
}
