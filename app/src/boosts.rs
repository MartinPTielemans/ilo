use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use crate::product::PRODUCT;
use gpui::SharedString;

pub mod arrange;
pub use arrange::Arranged;

pub const FOLDER: &str = "Boosts";
pub const OFF_FILE: &str = "Boosts off";
const ZAPPED: &str = "/* Zap */";

pub fn site_of(url: &str) -> Option<String> {
    let (scheme, rest) = url.split_once("://")?;
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return None;
    }
    let authority = rest.split(['/', '?', '#']).next()?;
    let host = authority
        .rsplit_once('@')
        .map_or(authority, |(_, host)| host);
    let host = host.split(':').next()?.to_ascii_lowercase();
    let host = match host.strip_prefix("www.") {
        Some(rest) if !rest.is_empty() => rest.to_owned(),
        _ => host,
    };
    let fits = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'.' || byte == b'-';
    let named = !host.is_empty() && !host.starts_with('.') && host.bytes().all(fits);
    named.then_some(host)
}

pub fn add_zap(css: &str, selector: &str) -> String {
    let mut css = css.to_owned();
    if !css.is_empty() && !css.ends_with('\n') {
        css.push('\n');
    }
    css.push_str(&format!(
        "{selector} {{ display: none !important; }} {ZAPPED}\n"
    ));
    css
}

pub fn undo_zap(css: &str) -> Option<String> {
    let lines: Vec<&str> = css.lines().collect();
    let last = lines
        .iter()
        .rposition(|line| line.trim_end().ends_with(ZAPPED))?;
    let kept: Vec<&str> = (lines.iter().enumerate())
        .filter(|(index, _)| *index != last)
        .map(|(_, line)| *line)
        .collect();
    Some(match kept.is_empty() {
        true => String::new(),
        false => kept.join("\n") + "\n",
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub zaps: usize,
    pub lines: usize,
    pub arranges: usize,
}

impl Summary {
    pub fn of(css: &str) -> Summary {
        let mut summary = Summary::default();
        for line in css.lines().map(str::trim) {
            if line.ends_with(ZAPPED) {
                summary.zaps += 1;
            } else if !line.is_empty() && !(line.starts_with("/*") && line.ends_with("*/")) {
                summary.lines += 1;
            }
        }
        summary
    }

    pub fn describe(self) -> String {
        let plural = |count: usize, one: &str, many: &str| match count {
            1 => format!("1 {one}"),
            _ => format!("{count} {many}"),
        };
        let said: Vec<String> = [
            (self.zaps > 0).then(|| format!("hides {}", plural(self.zaps, "thing", "things"))),
            (self.arranges > 0).then(|| format!("arranges {}", self.arranges)),
            (self.lines > 0)
                .then(|| format!("adds {} of your CSS", plural(self.lines, "line", "lines"))),
        ]
        .into_iter()
        .flatten()
        .collect();
        let sentence = match said.as_slice() {
            [] => return "Empty. Zap what you don't want to see, or add your own CSS.".into(),
            [one] => one.clone(),
            [first @ .., last] => format!("{} and {last}", first.join(", ")),
        };
        let mut chars = sentence.chars();
        let first = chars.next().map(|first| first.to_ascii_uppercase());
        format!(
            "{}{}.",
            first.into_iter().collect::<String>(),
            chars.as_str()
        )
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Gone {
    site: String,
    css: Option<String>,
    arrangement: Option<String>,
    script: Option<String>,
    off: bool,
}

impl Gone {
    pub fn site(&self) -> &str {
        &self.site
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub profile: u64,
    pub site: String,
    pub shows: Shows,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shows {
    Css(String),
    Arrangement(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Arrangement {
    pub changes: Option<Vec<arrange::Change>>,
    pub state: Option<Arranged>,
    pub misfits: Vec<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Boost {
    pub site: SharedString,
    pub summary: Summary,
    pub on: bool,
    pub arrangement: Option<Arrangement>,
}

#[derive(Default)]
pub struct Boosts {
    profiles: HashMap<u64, Kept>,
    all_off: bool,
    held: bool,
}

thread_local! {
    static BOOSTS: RefCell<Boosts> = RefCell::new(Boosts::default());
}

pub fn with<R>(change: impl FnOnce(&mut Boosts) -> R) -> R {
    BOOSTS.with_borrow_mut(change)
}

#[derive(Default)]
struct Kept {
    folder: PathBuf,
    sites: BTreeMap<String, String>,
    off: BTreeSet<String>,
    shown: BTreeMap<String, String>,
    arranged: BTreeMap<String, String>,
    arranged_as: BTreeMap<String, Arranged>,
    misfits: BTreeMap<String, Vec<usize>>,
    shown_arranged: BTreeMap<String, String>,
}

impl Kept {
    fn boosts(&self) -> PathBuf {
        self.folder.join(FOLDER)
    }

    fn path(&self, site: &str) -> PathBuf {
        self.boosts().join(format!("{site}.css"))
    }

    fn arrangement_path(&self, site: &str) -> PathBuf {
        self.boosts().join(format!("{site}{}", arrange::SUFFIX))
    }

    fn script_path(&self, site: &str) -> PathBuf {
        self.boosts().join(format!("{site}.js"))
    }

    fn read(&mut self) {
        self.sites = read_folder(&self.boosts());
        let arranged = read_arrangements(&self.boosts());
        (self.misfits).retain(|site, _| arranged.get(site) == self.arranged.get(site));
        (self.arranged_as).retain(|site, _| arranged.get(site) == self.arranged.get(site));
        self.arranged = arranged;
        let off = std::fs::read_to_string(self.folder.join(OFF_FILE)).unwrap_or_default();
        self.off = off.lines().filter_map(site_of_line).collect();
    }

    fn save_off(&self) {
        let path = self.folder.join(OFF_FILE);
        let saved = match self.off.is_empty() {
            true => std::fs::remove_file(&path).or_else(|error| match error.kind() {
                std::io::ErrorKind::NotFound => Ok(()),
                _ => Err(error),
            }),
            false => std::fs::write(
                &path,
                self.off
                    .iter()
                    .map(|site| site.clone() + "\n")
                    .collect::<String>(),
            ),
        };
        if let Err(error) = saved {
            crate::log!("couldn't save the Boosts turned off: {error}");
        }
    }

    fn write_arrangement(&mut self, site: &str, bytes: &str) -> bool {
        let path = self.arrangement_path(site);
        let written = match bytes.is_empty() {
            true => std::fs::remove_file(path).or_else(|error| match error.kind() {
                std::io::ErrorKind::NotFound => Ok(()),
                _ => Err(error),
            }),
            false => {
                std::fs::create_dir_all(self.boosts()).and_then(|_| std::fs::write(path, bytes))
            }
        };
        if let Err(error) = written {
            crate::log!("couldn't save the arrangement for {site}: {error}");
            return false;
        }
        match bytes.is_empty() {
            true => self.arranged.remove(site),
            false => self.arranged.insert(site.to_owned(), bytes.to_owned()),
        };
        true
    }

    fn write(&mut self, site: &str, css: &str) -> bool {
        let written = std::fs::create_dir_all(self.boosts())
            .and_then(|_| std::fs::write(self.path(site), css));
        match written {
            Ok(()) => {
                self.sites.insert(site.to_owned(), css.to_owned());
                true
            }
            Err(error) => {
                crate::log!("couldn't save the Boost for {site}: {error}");
                false
            }
        }
    }
}

fn first_line(site: &str) -> String {
    format!("/* {site}: your CSS for its pages, shown as you save. */\n\n")
}

fn first_script_line(site: &str) -> String {
    format!(
        "// {site}: your script for its pages, which runs once you turn it on in {PRODUCT}.\n\n"
    )
}

fn site_of_line(line: &str) -> Option<String> {
    let line = line.trim();
    site_of(&format!("https://{line}/")).filter(|site| site == line)
}

pub fn read_folder(folder: &Path) -> BTreeMap<String, String> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return BTreeMap::new();
    };
    (entries.flatten())
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let site = site_of_line(name.strip_suffix(".css")?)?;
            Some((site, std::fs::read_to_string(entry.path()).ok()?))
        })
        .collect()
}

fn read_arrangements(folder: &Path) -> BTreeMap<String, String> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return BTreeMap::new();
    };
    (entries.flatten())
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let site = site_of_line(name.strip_suffix(arrange::SUFFIX)?)?;
            let small = (entry.metadata().ok()?.len()) <= arrange::MAX_BYTES as u64;
            let bytes = small.then(|| std::fs::read_to_string(entry.path()).ok());
            Some((site, bytes.flatten().unwrap_or_default()))
        })
        .collect()
}

impl Boosts {
    pub fn loaded(&self, profile: u64) -> bool {
        self.profiles.contains_key(&profile)
    }

    pub fn load(&mut self, profile: u64, folder: PathBuf) -> Vec<Change> {
        let kept = self.profiles.entry(profile).or_default();
        kept.folder = folder;
        kept.read();
        self.changes(profile)
    }

    pub fn reload(&mut self, profile: u64) -> Vec<Change> {
        let Some(kept) = self.profiles.get_mut(&profile) else {
            return Vec::new();
        };
        kept.read();
        self.changes(profile)
    }

    pub fn folder(&self, profile: u64) -> Option<PathBuf> {
        Some(self.profiles.get(&profile)?.boosts())
    }

    pub fn all_off(&self) -> bool {
        self.all_off || self.held
    }

    pub fn set_held(&mut self, held: bool) -> Vec<Change> {
        self.held = held;
        self.every_change()
    }

    pub fn set_all_off(&mut self, off: bool) -> Vec<Change> {
        self.all_off = off;
        self.every_change()
    }

    fn every_change(&mut self) -> Vec<Change> {
        let profiles: Vec<u64> = self.profiles.keys().copied().collect();
        profiles
            .into_iter()
            .flat_map(|profile| self.changes(profile))
            .collect()
    }

    pub fn get(&self, profile: u64, site: &str) -> Option<Boost> {
        let kept = self.profiles.get(&profile)?;
        let css = kept.sites.get(site);
        let arrangement = kept.arranged.get(site).map(|bytes| Arrangement {
            changes: arrange::read(bytes),
            state: kept.arranged_as.get(site).copied(),
            misfits: kept.misfits.get(site).cloned().unwrap_or_default(),
        });
        if css.is_none() && arrangement.is_none() {
            return None;
        }
        let arranges = (arrangement.as_ref())
            .and_then(|arrangement| arrangement.changes.as_ref())
            .map_or(0, Vec::len);
        Some(Boost {
            site: site.to_owned().into(),
            summary: Summary {
                arranges,
                ..Summary::of(css.map_or("", String::as_str))
            },
            on: !kept.off.contains(site),
            arrangement,
        })
    }

    pub fn list(&self, profile: u64) -> Vec<Boost> {
        let Some(kept) = self.profiles.get(&profile) else {
            return Vec::new();
        };
        let sites: BTreeSet<&String> = kept.sites.keys().chain(kept.arranged.keys()).collect();
        (sites.into_iter())
            .filter_map(|site| self.get(profile, site))
            .collect()
    }

    pub fn set_on(&mut self, profile: u64, site: &str, on: bool) -> Vec<Change> {
        let Some(kept) = self.profiles.get_mut(&profile) else {
            return Vec::new();
        };
        let changed = match on {
            true => kept.off.remove(site),
            false => kept.off.insert(site.to_owned()),
        };
        if changed {
            kept.save_off();
        }
        self.changes(profile)
    }

    pub fn zap(&mut self, profile: u64, site: &str, selector: &str) -> Vec<Change> {
        let Some(kept) = self.profiles.get_mut(&profile) else {
            return Vec::new();
        };
        let css = add_zap(kept.sites.get(site).map_or("", String::as_str), selector);
        if kept.write(site, &css) && kept.off.remove(site) {
            kept.save_off();
        }
        self.changes(profile)
    }

    pub fn undo_zap(&mut self, profile: u64, site: &str) -> Vec<Change> {
        let Some(kept) = self.profiles.get_mut(&profile) else {
            return Vec::new();
        };
        if let Some(css) = kept.sites.get(site).and_then(|css| undo_zap(css)) {
            kept.write(site, &css);
        }
        self.changes(profile)
    }

    pub fn style(&self, profile: u64, site: &str) -> crate::boost_style::Style {
        let css = (self.profiles.get(&profile))
            .and_then(|kept| kept.sites.get(site))
            .map_or("", String::as_str);
        crate::boost_style::Style::of(css)
    }

    pub fn set_style(
        &mut self,
        profile: u64,
        site: &str,
        style: &crate::boost_style::Style,
        kept: bool,
    ) -> Vec<Change> {
        let Some(kept_boosts) = self.profiles.get_mut(&profile) else {
            return Vec::new();
        };
        let before = kept_boosts.sites.get(site).cloned();
        let css = style.into_file(&before.unwrap_or_else(|| first_line(site)));
        let written = match kept {
            true => kept_boosts.write(site, &css),
            false => {
                kept_boosts.sites.insert(site.to_owned(), css);
                true
            }
        };
        if written && kept_boosts.off.remove(site) {
            kept_boosts.save_off();
        }
        self.changes(profile)
    }

    pub fn delete(&mut self, profile: u64, site: &str) -> Vec<Change> {
        let Some(kept) = self.profiles.get_mut(&profile) else {
            return Vec::new();
        };
        if let Err(error) = std::fs::remove_file(kept.path(site))
            && error.kind() != std::io::ErrorKind::NotFound
        {
            crate::log!("couldn't delete the Boost for {site}: {error}");
            return Vec::new();
        }
        kept.sites.remove(site);
        if !kept.write_arrangement(site, "") {
            return self.changes(profile);
        }
        kept.arranged_as.remove(site);
        kept.misfits.remove(site);
        if let Err(error) = std::fs::remove_file(kept.script_path(site))
            && error.kind() != std::io::ErrorKind::NotFound
        {
            crate::log!("couldn't delete the Boost script for {site}: {error}");
        }
        if kept.off.remove(site) {
            kept.save_off();
        }
        self.changes(profile)
    }

    pub fn gone(&self, profile: u64, site: &str) -> Option<Gone> {
        let kept = self.profiles.get(&profile)?;
        let gone = Gone {
            site: site.to_owned(),
            css: kept.sites.get(site).cloned(),
            arrangement: (kept.arranged.get(site).cloned()).filter(|bytes| !bytes.is_empty()),
            script: std::fs::read_to_string(kept.script_path(site)).ok(),
            off: kept.off.contains(site),
        };
        (gone.css.is_some() || gone.arrangement.is_some() || gone.script.is_some()).then_some(gone)
    }

    pub fn restore(&mut self, profile: u64, gone: &Gone) -> Vec<Change> {
        let Some(kept) = self.profiles.get_mut(&profile) else {
            return Vec::new();
        };
        let site = gone.site.as_str();
        if let Some(css) = &gone.css
            && !kept.write(site, css)
        {
            return Vec::new();
        }
        if let Some(bytes) = &gone.arrangement {
            kept.write_arrangement(site, bytes);
        }
        if let Some(script) = &gone.script
            && let Err(error) = std::fs::create_dir_all(kept.boosts())
                .and_then(|_| std::fs::write(kept.script_path(site), script))
        {
            crate::log!("couldn't write the Boost script for {site} back: {error}");
        }
        if gone.off && kept.off.insert(site.to_owned()) {
            kept.save_off();
        }
        self.changes(profile)
    }

    pub fn save_arrangement(&mut self, profile: u64, site: &str, bytes: &str) -> Vec<Change> {
        let Some(kept) = self.profiles.get_mut(&profile) else {
            return Vec::new();
        };
        if !bytes.is_empty() && arrange::read(bytes).is_none() {
            crate::log!("refused an arrangement for {site} that isn't of its shape");
            return Vec::new();
        }
        if kept.write_arrangement(site, bytes) {
            kept.misfits.remove(site);
            if bytes.is_empty() {
                kept.shown_arranged.remove(site);
                kept.arranged_as.remove(site);
                return self.changes(profile);
            }
            (kept.shown_arranged).insert(site.to_owned(), bytes.to_owned());
            kept.arranged_as.insert(site.to_owned(), Arranged::On);
            if kept.off.remove(site) {
                kept.save_off();
            }
        }
        self.changes(profile)
    }

    pub fn without(&self, profile: u64, site: &str, index: usize) -> Option<String> {
        let kept = self.profiles.get(&profile)?;
        if kept.arranged_as.get(site) != Some(&Arranged::On) {
            return None;
        }
        let left = arrange::without(kept.arranged.get(site)?, index)?;
        let empty = arrange::read(&left).is_some_and(|changes| changes.is_empty());
        Some(if empty { String::new() } else { left })
    }

    pub fn put_back(&mut self, profile: u64, site: &str, index: usize, left: &str) -> Vec<Change> {
        let Some(kept) = self.profiles.get_mut(&profile) else {
            return Vec::new();
        };
        if !kept.write_arrangement(site, left) {
            return Vec::new();
        }
        if let Some(misfits) = kept.misfits.get_mut(site) {
            misfits.retain(|each| *each != index);
            (misfits.iter_mut())
                .filter(|each| **each > index)
                .for_each(|each| *each -= 1);
        }
        if left.is_empty() {
            kept.arranged_as.remove(site);
            kept.misfits.remove(site);
        } else {
            kept.shown_arranged.insert(site.to_owned(), left.to_owned());
        }
        self.changes(profile)
    }

    pub fn arrangement(&self, profile: u64, site: &str) -> Option<String> {
        let bytes = self.profiles.get(&profile)?.arranged.get(site)?;
        arrange::read(bytes).map(|_| bytes.clone())
    }

    pub fn set_arranged(&mut self, profile: u64, site: &str, state: Arranged) {
        if let Some(kept) = self.profiles.get_mut(&profile) {
            kept.arranged_as.insert(site.to_owned(), state);
        }
    }

    pub fn set_misfits(&mut self, profile: u64, site: &str, misfits: Vec<usize>) {
        if let Some(kept) = self.profiles.get_mut(&profile) {
            match misfits.is_empty() {
                true => kept.misfits.remove(site),
                false => kept.misfits.insert(site.to_owned(), misfits),
            };
        }
    }

    pub fn file(&mut self, profile: u64, site: &str) -> Option<PathBuf> {
        let kept = self.profiles.get_mut(&profile)?;
        if !kept.sites.contains_key(site) {
            if !kept.write(site, &first_line(site)) {
                return None;
            }
        }
        Some(kept.path(site))
    }

    pub fn script_file(&mut self, profile: u64, site: &str) -> Option<PathBuf> {
        self.file(profile, site)?;
        let kept = self.profiles.get_mut(&profile)?;
        let path = kept.script_path(site);
        if !path.exists() {
            let written = std::fs::create_dir_all(kept.boosts())
                .and_then(|_| std::fs::write(&path, first_script_line(site)));
            if let Err(error) = written {
                crate::log!("couldn't start the script for {site}: {error}");
                return None;
            }
        }
        Some(path)
    }

    fn changes(&mut self, profile: u64) -> Vec<Change> {
        let all_off = self.all_off();
        let Some(kept) = self.profiles.get_mut(&profile) else {
            return Vec::new();
        };
        let sites: BTreeSet<String> =
            (kept.sites.keys().chain(kept.shown.keys()).cloned()).collect();
        let mut changes = Vec::new();
        for site in sites {
            let css = match kept.sites.get(&site) {
                Some(css) if !all_off && !kept.off.contains(&site) => css.clone(),
                _ => String::new(),
            };
            if kept.shown.get(&site).map_or("", String::as_str) == css {
                continue;
            }
            match css.is_empty() {
                true => kept.shown.remove(&site),
                false => kept.shown.insert(site.clone(), css.clone()),
            };
            changes.push(Change {
                profile,
                site,
                shows: Shows::Css(css),
            });
        }
        let sites: BTreeSet<String> = (kept
            .arranged
            .keys()
            .chain(kept.shown_arranged.keys())
            .cloned())
        .collect();
        for site in sites {
            let bytes = match kept.arranged.get(&site) {
                Some(bytes) if !all_off && !kept.off.contains(&site) => {
                    arrange::read(bytes).map_or(String::new(), |_| bytes.clone())
                }
                _ => String::new(),
            };
            if kept.shown_arranged.get(&site).map_or("", String::as_str) == bytes {
                continue;
            }
            match bytes.is_empty() {
                true => kept.shown_arranged.remove(&site),
                false => kept.shown_arranged.insert(site.clone(), bytes.clone()),
            };
            changes.push(Change {
                profile,
                site,
                shows: Shows::Arrangement(bytes),
            });
        }
        changes
    }
}

pub fn watch(folder: PathBuf, changed: impl Fn() + Send + 'static) -> bool {
    if let Err(error) = std::fs::create_dir_all(&folder) {
        crate::log!("couldn't make the Boosts folder: {error}");
        return false;
    }
    let watch = match Watch::start(&folder) {
        Ok(watch) => watch,
        Err(error) => {
            crate::log!("couldn't watch the Boosts folder: {error}");
            return false;
        }
    };
    let started = std::thread::Builder::new()
        .name("boosts".into())
        .spawn(move || watch.wait(&folder, changed));
    started.is_ok()
}

pub fn watch_in(
    folder: PathBuf,
    cx: &mut gpui::App,
    changed: impl Fn(&mut gpui::App) + 'static,
) -> bool {
    use futures::StreamExt;
    let (told, mut changes) = futures::channel::mpsc::unbounded::<()>();
    if !watch(folder, move || _ = told.unbounded_send(())) {
        return false;
    }
    cx.spawn(async move |cx| {
        while changes.next().await.is_some() {
            cx.update(|cx| changed(cx));
        }
    })
    .detach();
    true
}

#[cfg(target_os = "linux")]
struct Watch(i32);

#[cfg(target_os = "linux")]
impl Watch {
    fn start(folder: &Path) -> std::io::Result<Self> {
        use std::os::unix::ffi::OsStrExt;
        let path = std::ffi::CString::new(folder.as_os_str().as_bytes())?;
        let fd = unsafe { libc::inotify_init1(libc::IN_CLOEXEC) };
        if fd < 0 {
            return Err(std::io::Error::last_os_error());
        }
        let mask = libc::IN_CLOSE_WRITE | libc::IN_MOVED_TO | libc::IN_MOVED_FROM | libc::IN_DELETE;
        if unsafe { libc::inotify_add_watch(fd, path.as_ptr(), mask) } < 0 {
            let error = std::io::Error::last_os_error();
            unsafe { libc::close(fd) };
            return Err(error);
        }
        Ok(Self(fd))
    }

    fn wait(self, _: &Path, changed: impl Fn()) {
        let mut events = [0u8; 4096];
        loop {
            let read = unsafe { libc::read(self.0, events.as_mut_ptr().cast(), events.len()) };
            if read < 0 && std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted
            {
                continue;
            }
            if read <= 0 {
                break;
            }
            changed();
        }
        unsafe { libc::close(self.0) };
    }
}

#[cfg(target_os = "macos")]
struct Watch {
    queue: i32,
    folder: i32,
    files: Vec<i32>,
}

#[cfg(target_os = "macos")]
impl Watch {
    fn start(folder: &Path) -> std::io::Result<Self> {
        let queue = unsafe { libc::kqueue() };
        if queue < 0 {
            return Err(std::io::Error::last_os_error());
        }
        match Self::hold(queue, folder) {
            Ok(held) => Ok(Self {
                queue,
                folder: held,
                files: Self::hold_files(queue, folder),
            }),
            Err(error) => {
                unsafe { libc::close(queue) };
                Err(error)
            }
        }
    }

    fn hold(queue: i32, path: &Path) -> std::io::Result<i32> {
        use std::os::unix::ffi::OsStrExt;
        let path = std::ffi::CString::new(path.as_os_str().as_bytes())?;
        let fd = unsafe { libc::open(path.as_ptr(), libc::O_EVTONLY | libc::O_CLOEXEC) };
        if fd < 0 {
            return Err(std::io::Error::last_os_error());
        }
        let watch = libc::kevent {
            ident: fd as usize,
            filter: libc::EVFILT_VNODE,
            flags: libc::EV_ADD | libc::EV_CLEAR,
            fflags: libc::NOTE_WRITE
                | libc::NOTE_EXTEND
                | libc::NOTE_DELETE
                | libc::NOTE_RENAME
                | libc::NOTE_ATTRIB,
            data: 0,
            udata: std::ptr::null_mut(),
        };
        let added =
            unsafe { libc::kevent(queue, &watch, 1, std::ptr::null_mut(), 0, std::ptr::null()) };
        if added < 0 {
            let error = std::io::Error::last_os_error();
            unsafe { libc::close(fd) };
            return Err(error);
        }
        Ok(fd)
    }

    fn hold_files(queue: i32, folder: &Path) -> Vec<i32> {
        (std::fs::read_dir(folder).into_iter().flatten().flatten())
            .filter(|entry| entry.file_type().is_ok_and(|kind| !kind.is_dir()))
            .filter_map(|entry| Self::hold(queue, &entry.path()).ok())
            .collect()
    }

    fn wait(mut self, folder: &Path, changed: impl Fn()) {
        let mut event: libc::kevent = unsafe { std::mem::zeroed() };
        loop {
            let got = unsafe {
                libc::kevent(
                    self.queue,
                    std::ptr::null(),
                    0,
                    &mut event,
                    1,
                    std::ptr::null(),
                )
            };
            if got < 0 {
                let error = std::io::Error::last_os_error();
                if error.kind() == std::io::ErrorKind::Interrupted {
                    continue;
                }
                crate::log!("the Boosts folder's watch stopped: {error}");
                break;
            }
            if got > 0 {
                let files = Self::hold_files(self.queue, folder);
                for fd in std::mem::replace(&mut self.files, files) {
                    unsafe { libc::close(fd) };
                }
                changed();
            }
        }
        for fd in self.files.into_iter().chain([self.folder, self.queue]) {
            unsafe { libc::close(fd) };
        }
    }
}

#[cfg(target_os = "windows")]
struct Watch(windows_sys::Win32::Foundation::HANDLE);

#[cfg(target_os = "windows")]
unsafe impl Send for Watch {}

#[cfg(target_os = "windows")]
impl Watch {
    fn start(folder: &Path) -> std::io::Result<Self> {
        use std::os::windows::ffi::OsStrExt;
        use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
        use windows_sys::Win32::Storage::FileSystem::{
            FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE,
            FindFirstChangeNotificationW,
        };
        let path: Vec<u16> = folder.as_os_str().encode_wide().chain([0]).collect();
        let filter = FILE_NOTIFY_CHANGE_FILE_NAME | FILE_NOTIFY_CHANGE_LAST_WRITE;
        let handle = unsafe { FindFirstChangeNotificationW(path.as_ptr(), 0, filter) };
        if handle == INVALID_HANDLE_VALUE {
            return Err(std::io::Error::last_os_error());
        }
        Ok(Self(handle))
    }

    fn wait(self, _: &Path, changed: impl Fn()) {
        use windows_sys::Win32::Foundation::WAIT_OBJECT_0;
        use windows_sys::Win32::Storage::FileSystem::{
            FindCloseChangeNotification, FindNextChangeNotification,
        };
        use windows_sys::Win32::System::Threading::{INFINITE, WaitForSingleObject};
        while unsafe { WaitForSingleObject(self.0, INFINITE) } == WAIT_OBJECT_0 {
            changed();
            if unsafe { FindNextChangeNotification(self.0) } == 0 {
                break;
            }
        }
        unsafe { FindCloseChangeNotification(self.0) };
    }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
struct Watch;

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
impl Watch {
    fn start(_: &Path) -> std::io::Result<Self> {
        Err(std::io::ErrorKind::Unsupported.into())
    }

    fn wait(self, _: &Path, _: impl Fn()) {}
}

#[cfg(test)]
mod tests;
