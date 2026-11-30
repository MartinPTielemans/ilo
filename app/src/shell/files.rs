use std::path::{Path, PathBuf};

use gpui::{AppContext, Context, PathPromptOptions};

use super::{Shell, file_url};

pub(super) const FOLDER_ROWS: usize = 100;
const FOLDER_DEPTH: usize = 8;
pub(super) const PANEL_PICKS_BOTH: bool = cfg!(target_os = "macos");

#[derive(Debug, Default, PartialEq)]
pub(super) struct Listing {
    pub name: String,
    pub folders: Vec<Listing>,
    pub files: Vec<String>,
}

pub(super) fn file_path(url: &str) -> Option<PathBuf> {
    let rest = url.strip_prefix("file://")?;
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    if !rest.starts_with('/') {
        return None;
    }
    let bytes = rest.as_bytes();
    let mut path = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let escaped = (bytes[at] == b'%')
            .then(|| bytes.get(at + 1..at + 3))
            .flatten()
            .and_then(|hex| std::str::from_utf8(hex).ok())
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match escaped {
            Some(byte) => {
                path.push(byte);
                at += 3;
            }
            None => {
                path.push(bytes[at]);
                at += 1;
            }
        }
    }
    let path = String::from_utf8(path).ok()?;
    if cfg!(windows) && path.as_bytes().get(2) == Some(&b':') {
        return Some(PathBuf::from(path[1..].replace('/', "\\")));
    }
    Some(PathBuf::from(path))
}

pub(super) fn folder_path(url: &str) -> Option<PathBuf> {
    file_path(url).filter(|path| path.is_dir())
}

pub(super) fn list(path: &Path, rows: &mut usize, depth: usize) -> Listing {
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned());
    let name = name.unwrap_or_else(|| path.display().to_string());
    let mut listing = Listing {
        name,
        ..Listing::default()
    };
    let Ok(entries) = std::fs::read_dir(path) else {
        return listing;
    };
    let mut entries: Vec<(String, PathBuf, bool)> = (entries.flatten())
        .filter_map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = entry.path();
            let meta = std::fs::metadata(&path).ok()?;
            let kept = !name.starts_with('.') && (meta.is_dir() || meta.is_file());
            kept.then_some((name, path, meta.is_dir()))
        })
        .collect();
    entries.sort_by_key(|(name, ..)| name.to_lowercase());
    let taken = entries.len().min(*rows);
    *rows -= taken;
    let (folders, files): (Vec<_>, Vec<_>) = entries.into_iter().take(taken).partition(|e| e.2);
    listing.files = files
        .iter()
        .map(|(_, path, _)| file_url(&path.to_string_lossy()))
        .collect();
    listing.folders = (folders.into_iter())
        .map(|(name, path, _)| match depth + 1 < FOLDER_DEPTH {
            true => list(&path, rows, depth + 1),
            false => Listing {
                name,
                ..Listing::default()
            },
        })
        .collect();
    listing
}

impl Shell {
    pub(super) fn add_folders(
        &mut self,
        paths: Vec<PathBuf>,
        parent: u64,
        index: usize,
        cx: &mut Context<Self>,
    ) {
        if paths.is_empty() {
            return;
        }
        let space = self.space;
        let listed = cx.background_spawn(async move {
            let list = |path: &PathBuf| list(path, &mut FOLDER_ROWS.clone(), 0);
            paths.iter().map(list).collect::<Vec<_>>()
        });
        cx.spawn(async move |shell, cx| {
            let listings = listed.await;
            shell
                .update(cx, |shell, cx| {
                    let (parent, index) = match shell.space == space {
                        true => (parent, index),
                        false => (0, usize::MAX),
                    };
                    for (at, listing) in listings.iter().enumerate() {
                        shell.make_folder(listing, parent, index.saturating_add(at), true, cx);
                    }
                })
                .ok();
        })
        .detach();
    }

    fn make_folder(
        &mut self,
        listing: &Listing,
        parent: u64,
        index: usize,
        open: bool,
        cx: &mut Context<Self>,
    ) -> u64 {
        let folder = self
            .browser
            .create_folder(self.space, &listing.name, parent, index, cx);
        if folder == 0 {
            return 0;
        }
        let (folders, files) = (listing.folders.len(), listing.files.len());
        log!(
            "browser: folder {folder} from disk {folders} {files} {}",
            listing.name
        );
        for (at, inner) in listing.folders.iter().enumerate() {
            self.make_folder(inner, folder, at, false, cx);
        }
        self.browser
            .open_behind(&listing.files, true, folder, folders, cx);
        if !open {
            self.browser.set_folder_open(folder, false, cx);
        }
        folder
    }

    pub(super) fn add_from_disk(&mut self, files: bool, folders: bool, cx: &mut Context<Self>) {
        if let Some(paths) = std::env::var_os("BROWSER_ADD_PATHS") {
            return self.add_paths(std::env::split_paths(&paths).collect(), cx);
        }
        let asked = cx.prompt_for_paths(PathPromptOptions {
            files,
            directories: folders,
            multiple: true,
            prompt: Some("Add".into()),
        });
        cx.spawn(async move |shell, cx| {
            let paths = asked
                .await
                .ok()
                .and_then(Result::ok)
                .flatten()
                .unwrap_or_default();
            shell
                .update(cx, |shell, cx| shell.add_paths(paths, cx))
                .ok();
        })
        .detach();
    }

    pub(super) fn add_paths(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        let (folders, files): (Vec<PathBuf>, Vec<PathBuf>) =
            paths.into_iter().partition(|path| path.is_dir());
        let url = |path: &PathBuf| file_url(&path.to_string_lossy());
        let urls: Vec<String> = files.iter().map(url).collect();
        log!(
            "browser: added {} files {} folders",
            urls.len(),
            folders.len()
        );
        if !urls.is_empty() {
            self.browser.open_at(&urls, false, 0, 0, cx);
        }
        self.add_folders(folders, 0, usize::MAX, cx);
    }

    pub(super) fn file_of_row(&self, tab: u64) -> Option<String> {
        if self.is_folder(tab) || self.panes(tab).len() != 1 {
            return None;
        }
        let path = file_path(&self.page(tab).url)?;
        path.is_file().then(|| path.to_string_lossy().into_owned())
    }
}

#[cfg(test)]
#[path = "files/tests.rs"]
mod tests;
