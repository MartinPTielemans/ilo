use std::ffi::{CStr, CString};
use std::io::{self, Write};
#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use super::{Wall, WallRefused};

pub const CAP: usize = 64;
pub const CONTROL: &CStr = c"ilo.mark.control";
pub const ROOT: &str = ".tmp";

pub(super) const PREFIX: &str = "ilo.mark.";
pub(super) const OUTSIDE: &str = "the program isn't inside its wall";

pub struct Mark(CString);

impl Mark {
    fn new() -> Mark {
        Mark::parse(&format!("{PREFIX}{}", hex::<16>())).expect("a mark's shape")
    }

    fn parse(text: &str) -> Option<Mark> {
        let digits = text.strip_prefix(PREFIX)?;
        let shaped = digits.len() == 32
            && digits
                .bytes()
                .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        shaped.then(|| Mark(CString::new(text).expect("hex holds no zero byte")))
    }

    pub fn as_cstr(&self) -> &CStr {
        &self.0
    }
}

impl std::fmt::Debug for Mark {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Mark")
    }
}

fn hex<const N: usize>() -> String {
    let mut bytes = [0u8; N];
    getrandom::fill(&mut bytes).expect("the system has no random numbers");
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub trait System {
    fn pids(&self) -> io::Result<Vec<u32>>;
    fn holds(&self, pid: u32, mark: &CStr, control: &CStr) -> Option<bool>;
    fn kill(&self, pid: u32);
    fn end_group(&self, leader: u32);
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Swept {
    pub ended: usize,
    pub walks: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SweepFailed {
    Cap,
    Missing,
    Unlisted,
}

pub fn sweep_by(system: &impl System, mark: &Mark) -> Result<Swept, SweepFailed> {
    let own = std::process::id();
    let mut ended = 0;
    for walks in 1..=CAP {
        let mut found = false;
        for pid in system.pids().map_err(|_| SweepFailed::Unlisted)? {
            if pid <= 1 || pid == own {
                continue;
            }
            match system.holds(pid, mark.as_cstr(), CONTROL) {
                None => return Err(SweepFailed::Missing),
                Some(true) => {
                    system.kill(pid);
                    ended += 1;
                    found = true;
                }
                Some(false) => {}
            }
        }
        if !found {
            return Ok(Swept { ended, walks });
        }
    }
    Err(SweepFailed::Cap)
}

pub struct Os;

impl System for Os {
    fn pids(&self) -> io::Result<Vec<u32>> {
        os::pids()
    }

    fn holds(&self, pid: u32, mark: &CStr, control: &CStr) -> Option<bool> {
        os::holds(pid, mark, control)
    }

    fn kill(&self, pid: u32) {
        signal(pid, false);
    }

    fn end_group(&self, leader: u32) {
        signal(leader, true);
    }
}

#[cfg(target_os = "macos")]
mod os {
    pub use super::super::walk_mac::{holds, pids};
}

#[cfg(not(target_os = "macos"))]
mod os {
    use std::ffi::CStr;
    use std::io;

    pub fn pids() -> io::Result<Vec<u32>> {
        Ok(Vec::new())
    }

    pub fn holds(_pid: u32, _mark: &CStr, _control: &CStr) -> Option<bool> {
        Some(false)
    }
}

#[cfg(unix)]
fn signal(pid: u32, group: bool) {
    let Ok(pid @ 2..) = libc::pid_t::try_from(pid) else {
        return;
    };
    if pid as u32 == std::process::id() {
        return;
    }
    // SAFETY: a signal to one process, or to the group a walled start made for its program.
    unsafe { libc::kill(if group { -pid } else { pid }, libc::SIGKILL) };
}

#[cfg(not(unix))]
fn signal(_pid: u32, _group: bool) {}

pub fn sweep(mark: &Mark) -> Result<Swept, SweepFailed> {
    sweep_by(&Os, mark)
}

pub struct Place {
    tmp: PathBuf,
    mark: Mark,
}

impl std::fmt::Debug for Place {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Place").finish_non_exhaustive()
    }
}

impl Place {
    pub fn make(root: &Path) -> io::Result<Place> {
        folder(true).create(root)?;
        let tmp = root.join(hex::<8>());
        let mark = Mark::new();
        let mark_file = tmp.with_extension("mark");
        let mut file = std::fs::OpenOptions::new();
        file.write(true).create_new(true);
        #[cfg(unix)]
        file.mode(0o600);
        let mut file = file.open(&mark_file)?;
        file.write_all(mark.as_cstr().to_bytes())?;
        drop(file);
        if let Err(error) = folder(false).create(&tmp) {
            _ = std::fs::remove_file(&mark_file);
            return Err(error);
        }
        Ok(Place { tmp, mark })
    }

    pub fn tmp(&self) -> &Path {
        &self.tmp
    }

    pub fn discard(self) {
        remove(&self.tmp);
        remove(&self.tmp.with_extension("mark"));
    }

    pub fn mark(&self) -> &Mark {
        &self.mark
    }

    pub fn name(&self) -> Option<&str> {
        self.tmp.file_name()?.to_str().filter(|name| is_name(name))
    }
}

pub fn is_name(name: &str) -> bool {
    name.len() == 16 && name.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn folder(recursive: bool) -> std::fs::DirBuilder {
    let mut folder = std::fs::DirBuilder::new();
    folder.recursive(recursive);
    #[cfg(unix)]
    folder.mode(0o700);
    folder
}

impl Wall {
    pub fn in_place(mut self, place: std::sync::Arc<Place>) -> Wall {
        self.tmp = Some(place.tmp().to_path_buf());
        self.place = Some(place);
        self
    }

    pub fn control(&self, pid: u32) -> Result<(), WallRefused> {
        control_by(&Os, self.place.as_deref(), pid)
    }

    pub fn sweep_after(&self) -> Option<Result<Swept, SweepFailed>> {
        let answer = sweep(self.place.as_ref()?.mark());
        match answer {
            Ok(Swept { ended: 0, .. }) => {}
            Ok(Swept { ended, walks }) => {
                log!("browser: a walled task left {ended} running, ended over {walks} walks");
            }
            Err(failed) => {
                log!("browser: what a walled task left running wasn't ended: {failed:?}")
            }
        }
        Some(answer)
    }

    pub fn place_name(&self) -> Option<String> {
        Some(self.place.as_ref()?.name()?.to_string())
    }
}

fn control_by(system: &impl System, place: Option<&Place>, pid: u32) -> Result<(), WallRefused> {
    let inside = |place: &Place| system.holds(pid, place.mark().as_cstr(), CONTROL) == Some(true);
    if place.is_some_and(inside) {
        return Ok(());
    }
    system.end_group(pid);
    Err(WallRefused::Failed(OUTSIDE.into()))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Left {
    name: String,
    mark: bool,
    folder: bool,
}

pub fn left_in(root: &Path) -> Vec<Left> {
    let Ok(entries) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut left: Vec<Left> = Vec::new();
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name) = name.to_str() else { continue };
        let (stem, mark) = match name.strip_suffix(".mark") {
            Some(stem) => (stem, true),
            None => (name, false),
        };
        if !is_name(stem) {
            continue;
        }
        let at = match left.iter().position(|each| each.name == stem) {
            Some(at) => at,
            None => {
                left.push(Left {
                    name: stem.into(),
                    mark: false,
                    folder: false,
                });
                left.len() - 1
            }
        };
        if mark {
            left[at].mark = true;
        } else {
            left[at].folder = true;
        }
    }
    left
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Cleaned {
    pub ended: usize,
    pub removed: usize,
    pub kept: usize,
    pub clean: Vec<(String, usize)>,
}

pub fn clean_up(root: &Path, left: &[Left]) -> Cleaned {
    clean_up_by(&Os, root, left)
}

fn clean_up_by(system: &impl System, root: &Path, left: &[Left]) -> Cleaned {
    let mut cleaned = Cleaned::default();
    for place in left {
        let tmp = root.join(&place.name);
        let mark_file = tmp.with_extension("mark");
        let mark = place.mark.then(|| read_mark(&mark_file)).flatten();
        if let Some(mark) = mark {
            match sweep_by(system, &mark) {
                Ok(swept) => {
                    cleaned.ended += swept.ended;
                    cleaned.clean.push((place.name.clone(), swept.ended));
                }
                Err(_) => {
                    cleaned.kept += 1;
                    continue;
                }
            }
        }
        if place.folder {
            remove(&tmp);
        }
        if place.mark {
            remove(&mark_file);
        }
        cleaned.removed += 1;
    }
    cleaned
}

fn read_mark(file: &Path) -> Option<Mark> {
    let meta = std::fs::symlink_metadata(file).ok()?;
    if !meta.is_file() || meta.len() > 64 {
        return None;
    }
    Mark::parse(&std::fs::read_to_string(file).ok()?)
}

fn remove(path: &Path) {
    match std::fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() => _ = std::fs::remove_dir_all(path),
        Ok(_) => _ = std::fs::remove_file(path),
        Err(_) => {}
    }
}

#[cfg(test)]
mod tests;
