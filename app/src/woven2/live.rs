use browser::navigator::{Navigator, Security, Tabs};
use browser::shell::{
    Archived as Closed, Browser, Command, Download as Fetch, DownloadAction, DownloadState,
    Folders, MediaAction, Page, Shell,
};
use gpui::{App, Entity};
use woven_ui::drag::Side;
use woven_ui::model::{Archived, Call, Download, Folder, Media};
use woven_ui::tokens::size;
use woven_ui::{AgentSummary, PageState, SecurityVerdict, SheetAction, Snapshot, SpaceSummary};

use crate::engine::Engine;

pub(super) fn verdict(security: Security) -> SecurityVerdict {
    match security {
        Security::Secure => SecurityVerdict::Secure,
        Security::NotSecure => SecurityVerdict::NotSecure,
        Security::Internal => SecurityVerdict::Internal,
    }
}

pub(super) fn host_of(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    let host = rest.split(['/', '?', '#']).next().unwrap_or(rest);
    let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
    host.strip_prefix("www.").unwrap_or(host)
}

pub(super) fn page_state(
    url: &str,
    page: &Page,
    fenced: &[String],
    extensions: Vec<std::sync::Arc<str>>,
) -> PageState {
    let call = (page.camera || page.microphone).then_some(Call {
        microphone: page.microphone,
        camera: page.camera,
        muted: page.muted,
    });
    PageState {
        host: host_of(url).into(),
        security: verdict(Security::of(url)),
        can_back: page.can_go_back,
        can_forward: page.can_go_forward,
        agents_blocked: browser::agents::fence::entry_for(fenced, url).is_some(),
        extensions,
        call,
        ..PageState::default()
    }
}

pub(super) fn downloads(fetches: &[Fetch]) -> Vec<Download> {
    (fetches.iter())
        .filter(|fetch| fetch.state != DownloadState::Cancelled)
        .take(size::TRAY_ROWS)
        .map(|fetch| Download {
            id: fetch.id,
            name: fetch.name.as_ref().into(),
            progress: match fetch.state {
                DownloadState::Running | DownloadState::Paused => Some(match fetch.total > 0 {
                    true => (fetch.received as f32 / fetch.total as f32).clamp(0., 1.),
                    false => 0.,
                }),
                _ => None,
            },
            received: fetch.received.max(0) as u64,
            total: fetch.total.max(0) as u64,
        })
        .collect()
}

pub(super) fn archive(closed: &[Closed]) -> Vec<Archived> {
    (closed.iter())
        .filter(|tab| !tab.little)
        .take(size::TRAY_ROWS)
        .enumerate()
        .map(|(at, tab)| Archived {
            tab: tab.id,
            space: tab.space,
            at,
            title: tab.title.to_string(),
            url: tab.url.to_string(),
            closed: tab.archived as i64,
        })
        .collect()
}

pub(super) fn folders(folders: &Folders, order: &[u64]) -> Vec<Folder> {
    let first = |folder: u64| {
        (order.iter())
            .position(|tab| folders.parents.get(tab) == Some(&folder))
            .unwrap_or(usize::MAX)
    };
    let mut listed: Vec<Folder> = (folders.folders.iter())
        .map(|(&id, (name, open))| Folder {
            id,
            name: name.as_ref().into(),
            tabs: (order.iter())
                .copied()
                .filter(|tab| folders.parents.get(tab) == Some(&id))
                .collect(),
            open: *open,
        })
        .collect();
    listed.sort_by_key(|folder| (first(folder.id), folder.id));
    listed
}

pub(super) fn media(tabs: &[(u64, String, &Page)]) -> Option<Media> {
    let (tab, title, page) = (tabs.iter())
        .find(|(_, _, page)| page.media && page.media_playing)
        .or_else(|| tabs.iter().find(|(_, _, page)| page.media))?;
    Some(Media {
        tab: *tab,
        title: match page.media_title.is_empty() {
            true => title.as_str().into(),
            false => page.media_title.as_ref().into(),
        },
        playing: page.media_playing,
    })
}

pub(super) fn spaces(tabs: &Tabs) -> Vec<SpaceSummary> {
    (tabs.spaces.iter())
        .map(|space| SpaceSummary {
            id: space.id,
            name: space.name.as_str().into(),
            tabs: (space.tabs.iter())
                .map(|tab| woven_ui::TabInfo {
                    id: tab.id,
                    title: tab.title.as_str().into(),
                    url: tab.url.as_str().into(),
                    pinned: tab.pinned,
                })
                .collect(),
            selected: match space.id == tabs.space {
                true => tabs.selected,
                false => space.tabs.first().map_or(0, |tab| tab.id),
            },
            ..SpaceSummary::default()
        })
        .collect()
}

pub(super) fn snapshot(
    shell: &Entity<Shell>,
    engine: &Engine,
    agents: Vec<AgentSummary>,
    cx: &App,
) -> Snapshot {
    let tabs = engine.snapshot_tabs_and_spaces(cx);
    let shell = shell.read(cx);
    let order: Vec<u64> = (tabs.shown().into_iter())
        .flat_map(|space| space.tabs.iter().map(|tab| tab.id))
        .collect();
    let pages: Vec<(u64, String, &Page)> = (tabs.shown().into_iter())
        .flat_map(|space| &space.tabs)
        .map(|tab| (tab.id, tab.title.clone(), shell.page(tab.id)))
        .collect();
    let selected = shell.page(tabs.selected);
    let fenced: Vec<String> = browser::agents::global(cx)
        .map(|agents| agents.read(cx).fenced().to_vec())
        .unwrap_or_default();
    let extensions = shell.enabled_extensions();
    let viewport = shell.at_page_corner(0., 0., 0.).1;
    Snapshot {
        space_id: tabs.space,
        spaces: spaces(&tabs),
        folders: folders(&shell.folders(), &order),
        page: page_state(&selected.url, selected, &fenced, extensions),
        downloads: downloads(shell.downloads()),
        media: media(&pages),
        archive: archive(shell.archive()),
        window_width: viewport.width.into(),
        ..tabs.woven(agents)
    }
}

pub(super) fn act(shell: &Entity<Shell>, engine: &Engine, action: SheetAction, cx: &mut App) {
    match action {
        SheetAction::PinTab(tab) => {
            let pinned = shell.read(cx).pinned().contains(&tab);
            engine.set_pinned(tab, !pinned, cx);
        }
        SheetAction::CloseTab(tab) => Navigator::close_tab(engine, tab, cx),
        SheetAction::DuplicateTab(tab) => on_tab(shell, engine, tab, Command::DuplicateTab, cx),
        SheetAction::FavoriteTab(tab) => on_tab(shell, engine, tab, Command::FavoriteTab, cx),
        SheetAction::MoveTab(tab, space) => {
            on_tab(shell, engine, tab, Command::MoveToSpace(space), cx)
        }
        SheetAction::SplitTab(tab) => {
            let with = shell.read(cx).selected();
            if with != 0 && with != tab {
                engine.split_with(tab, with, false, cx);
            }
        }
        SheetAction::NewTab => Navigator::new_tab(engine, cx),
        SheetAction::NewSpace => {
            shell.update(cx, |shell, cx| shell.run(Command::NewSpace, "ui2", cx))
        }
        SheetAction::NewAgent => {
            let window = engine.window;
            cx.defer(move |cx| super::modal::field(window, None, cx));
        }
        SheetAction::SwitchSpace(space) => Navigator::select_space(engine, space, cx),
        SheetAction::StageOverview => {
            let window = engine.window;
            cx.defer(move |cx| super::modal::stage(window, cx));
        }
        SheetAction::FocusPage => unsafe { crate::bc::bc_window_focus_page(engine.window) },
        SheetAction::ToggleFolder(folder) => {
            let open =
                (shell.read(cx).folders().folders.get(&folder)).is_some_and(|(_, open)| *open);
            engine.set_folder_open(folder, !open, cx);
        }
        SheetAction::OpenDownload(download) => {
            engine.act_on_download(download, DownloadAction::Open, cx)
        }
        SheetAction::Downloads => open_downloads_folder(shell, cx),
        SheetAction::Reopen(tab) => {
            shell.update(cx, |shell, cx| _ = shell.reopen_archived(tab, cx))
        }
        SheetAction::History => {
            shell.update(cx, |shell, cx| shell.run(Command::ViewHistory, "ui2", cx))
        }
        SheetAction::PlayPause(tab) => {
            let step = match shell.read(cx).page(tab).media_playing {
                true => MediaAction::Pause,
                false => MediaAction::Play,
            };
            engine.media(tab, step, cx);
        }
        SheetAction::Settings => crate::settings::show(cx),
        SheetAction::DropZone(side) => engine.show_drop_targets(side.is_some(), cx),
        SheetAction::Split(tab, side) => {
            let with = shell.read(cx).selected();
            if with != 0 && with != tab {
                engine.split_with(tab, with, side == Side::Left, cx);
            }
        }
    }
}

fn on_tab(shell: &Entity<Shell>, engine: &Engine, tab: u64, command: Command, cx: &mut App) {
    Navigator::select_tab(engine, tab, cx);
    if shell.read(cx).selected() == tab {
        shell.update(cx, |shell, cx| shell.run(command, "ui2", cx));
    }
}

pub(super) fn open_downloads_folder(shell: &Entity<Shell>, cx: &mut App) {
    let space = shell.read(cx).space();
    let profile = unsafe { crate::bc::bc_space_profile(space) };
    let folder = crate::name(crate::bc::bc_profile_download_folder, profile);
    if !folder.is_empty() {
        cx.open_with_system(std::path::Path::new(folder.as_ref()));
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use browser::navigator::{SpaceState, TabState};

    use super::*;

    fn fetch(id: u64, state: DownloadState, received: i64, total: i64) -> Fetch {
        Fetch {
            id,
            name: format!("file-{id}.pdf").into(),
            url: "https://files.example/".into(),
            path: "".into(),
            received,
            total,
            state,
            open_when_done: false,
            held: false,
            started: 0.,
            profile: 1,
            private: false,
        }
    }

    #[test]
    fn only_running_downloads_carry_progress_and_cancelled_ones_drop() {
        let shown = downloads(&[
            fetch(1, DownloadState::Running, 25, 100),
            fetch(2, DownloadState::Done, 100, 100),
            fetch(3, DownloadState::Cancelled, 0, 100),
            fetch(4, DownloadState::Paused, 5, 0),
        ]);
        let progress: Vec<(u64, Option<f32>)> = shown.iter().map(|d| (d.id, d.progress)).collect();
        assert_eq!(progress, [(1, Some(0.25)), (2, None), (4, Some(0.))]);
        assert!(shown[0].active() && !shown[1].active());
        assert_eq!((shown[0].received, shown[0].total), (25, 100));
        assert_eq!((shown[2].received, shown[2].total), (5, 0));
    }

    #[test]
    fn the_archive_keeps_order_skips_little_windows_and_caps_at_the_tray() {
        let closed: Vec<Closed> = (0..20)
            .map(|id| Closed {
                id,
                url: format!("https://site.example/{id}").into(),
                title: format!("Closed {id}").into(),
                archived: 1000. + id as f64,
                little: id == 1,
                space: 7,
            })
            .collect();
        let shown = archive(&closed);
        assert_eq!(shown.len(), size::TRAY_ROWS.min(19));
        assert_eq!((shown[0].tab, shown[1].tab), (0, 2));
        assert_eq!((shown[1].at, shown[1].space, shown[1].closed), (1, 7, 1002));
    }

    #[test]
    fn folders_list_their_tabs_in_sidebar_order() {
        let folders_in = Folders {
            folders: HashMap::from([
                (50, ("Later".into(), false)),
                (40, ("Reading".into(), true)),
            ]),
            parents: HashMap::from([(12, 40), (11, 40), (13, 50)]),
            ..Folders::default()
        };
        let shown = folders(&folders_in, &[10, 11, 12, 13]);
        assert_eq!(
            shown,
            [
                Folder {
                    id: 40,
                    name: "Reading".into(),
                    tabs: vec![11, 12],
                    open: true
                },
                Folder {
                    id: 50,
                    name: "Later".into(),
                    tabs: vec![13],
                    open: false
                },
            ]
        );
    }

    #[test]
    fn the_page_reads_its_host_verdict_and_call_from_the_shell() {
        assert_eq!(host_of("https://www.example.com/a?b#c"), "example.com");
        assert_eq!(
            host_of("https://me@mail.example:8443/x"),
            "mail.example:8443"
        );
        assert_eq!(host_of("about:blank"), "about:blank");
        let quiet = page_state(
            "http://shop.example/cart",
            &Page::default(),
            &[],
            Vec::new(),
        );
        assert_eq!(quiet.security, SecurityVerdict::NotSecure);
        assert_eq!(quiet.call, None);
        assert!(!quiet.agents_blocked);
        let blocked = page_state(
            "https://bank.example/account",
            &Page::default(),
            &["bank.example".into()],
            vec!["1Password".into()],
        );
        assert!(blocked.agents_blocked);
        assert_eq!(blocked.extensions, [std::sync::Arc::from("1Password")]);
        let calling = Page {
            microphone: true,
            muted: true,
            ..Page::default()
        };
        let call = page_state("https://meet.example/", &calling, &[], Vec::new()).call;
        assert_eq!(
            call,
            Some(Call {
                microphone: true,
                camera: false,
                muted: true
            })
        );
    }

    #[test]
    fn the_media_row_prefers_what_is_playing() {
        let paused = Page {
            media: true,
            media_title: "Podcast".into(),
            ..Page::default()
        };
        let playing = Page {
            media: true,
            media_playing: true,
            ..Page::default()
        };
        let quiet = Page::default();
        let tabs = [
            (1, "Quiet".to_string(), &quiet),
            (2, "Paused".to_string(), &paused),
            (3, "Song".to_string(), &playing),
        ];
        assert_eq!(
            media(&tabs),
            Some(Media {
                tab: 3,
                title: "Song".into(),
                playing: true
            })
        );
        assert_eq!(media(&tabs[..2]).map(|m| m.title), Some("Podcast".into()));
        assert_eq!(media(&tabs[..1]), None);
    }

    #[test]
    fn every_space_names_its_shown_tab() {
        let tab = |id: u64| TabState {
            id,
            title: format!("Tab {id}"),
            url: "https://a.example/".into(),
            pinned: false,
        };
        let tabs = Tabs {
            spaces: vec![
                SpaceState {
                    id: 1,
                    name: "Home".into(),
                    tabs: vec![tab(10), tab(11)],
                },
                SpaceState {
                    id: 2,
                    name: "Work".into(),
                    tabs: vec![tab(20)],
                },
            ],
            space: 1,
            selected: 11,
        };
        let shown: Vec<(u64, u64)> = spaces(&tabs).iter().map(|s| (s.id, s.selected)).collect();
        assert_eq!(shown, [(1, 11), (2, 20)]);
    }
}
