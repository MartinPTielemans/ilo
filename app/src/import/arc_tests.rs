use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use super::super::found::{Found, FromProfile, Node, Tab};
use super::super::plan::{self, Existing};
use super::super::read::{self, Kind};
use super::super::sources::{Os, Roots, Source};
use crate::theme::Appearance;

fn home() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src/import/fixture-cra")
}

fn arc_dir(home: &Path) -> PathBuf {
    home.join("Library/Application Support/Arc")
}

fn sidebar() -> Found {
    let json = fs::read_to_string(arc_dir(&home()).join("StorableSidebar.json")).unwrap();
    super::parse(&json, None).unwrap()
}

fn tab(url: &str, name: &str) -> Node {
    Node::Tab(Tab {
        url: url.into(),
        name: name.into(),
    })
}

fn arc(roots: &Roots) -> Source {
    let mut found = super::super::importable(roots);
    assert_eq!(found.len(), 1, "{found:?}");
    let arc = found.remove(0);
    assert_eq!(arc.browser.name, "Arc");
    arc
}

#[test]
fn the_sidebar_reads_as_its_spaces_folders_and_favorites() {
    let found = sidebar();
    let [home, work] = &found.spaces[..] else {
        panic!("{:?}", found.spaces)
    };
    assert_eq!(
        (home.name.as_str(), home.icon.as_str(), &home.profile),
        ("Home", "🏠", &FromProfile::Default)
    );
    assert_eq!(
        (work.name.as_str(), work.icon.as_str(), &work.profile),
        ("Work", "💼", &FromProfile::Custom("Profile 2".into()))
    );
    let reading = Node::Folder {
        name: "Reading".into(),
        children: vec![
            tab("https://example.com/news", ""),
            tab("https://example.com/blog", "My blog"),
        ],
    };
    assert_eq!(home.pinned, [reading]);
    assert!(work.pinned.is_empty(), "{:?}", work.pinned);
    let favorites = [
        Tab {
            url: "https://example.com/mail".into(),
            name: String::new(),
        },
        Tab {
            url: "https://example.com/calendar".into(),
            name: String::new(),
        },
    ];
    assert_eq!(
        found.favorites,
        [(FromProfile::Default, favorites.to_vec())]
    );
    assert!(found.link_rules.is_empty());
}

#[test]
fn a_spaces_colours_come_with_it() {
    let srgb = |red: f64, green: f64, blue: f64| {
        let channel = |value: f64| (value * 255.).round() as u32;
        channel(red) << 16 | channel(green) << 8 | channel(blue)
    };
    let found = sidebar();
    let home = found.spaces[0].theme.as_ref().expect("Home's theme");
    assert_eq!(home.main_color(), srgb(0.2, 0.4, 0.8));
    assert_eq!((home.count, home.appearance), (2, Appearance::Dark));
    assert_eq!((home.intensity, home.grain), (0.5, 0.2));
    assert!(home.dark.is_none());
    let work = found.spaces[1].theme.as_ref().expect("Work's theme");
    assert_eq!(work.main_color(), srgb(0.3, 0.7, 0.4));
    assert_eq!((work.count, work.appearance), (1, Appearance::Automatic));
    assert_eq!(work.grain, 0.);
    assert!(work.dark.is_some(), "Work's dark look");
}

#[test]
fn today_tabs_come_and_the_archive_stays_in_arc() {
    let arc = arc(&Roots::under(&home(), Os::Mac));
    let found = read::read(&arc, read::kinds(&arc), SystemTime::now()).unwrap();
    let today = |at: usize| -> Vec<&str> {
        (found.spaces[at].today.iter())
            .map(|tab| tab.url.as_str())
            .collect()
    };
    let home = ["1", "2", "3"].map(|n| format!("https://example.com/today/{n}"));
    assert_eq!(
        today(0),
        home.iter().map(String::as_str).collect::<Vec<_>>()
    );
    assert_eq!(
        today(1),
        ["https://example.com/docs", "https://example.com/tracker"]
    );
    assert_eq!(read::tally(&found, &arc).open_tabs, 5);
    let all = format!("{found:?}");
    assert!(!all.contains("example.com/old/"), "an archived tab came in");
}

#[test]
fn open_tabs_and_spaces_are_switched_apart() {
    let arc = arc(&Roots::under(&home(), Os::Mac));
    let now = SystemTime::now();
    let all = read::read(&arc, read::kinds(&arc), now).unwrap();
    for picked in [
        &[Kind::Spaces, Kind::Favorites][..],
        &[Kind::OpenTabs][..],
        &[Kind::Spaces, Kind::OpenTabs][..],
    ] {
        let read = read::read(&arc, picked, now).unwrap();
        assert_eq!(
            read::keep(&all, &arc, picked),
            Some(read.clone()),
            "{picked:?}"
        );
        let today = picked.contains(&Kind::OpenTabs);
        let spaces = picked.contains(&Kind::Spaces);
        assert_eq!(read.spaces.len(), 2, "{picked:?}");
        assert!(
            read.spaces
                .iter()
                .all(|space| space.today.is_empty() != today)
        );
        assert_eq!(read.spaces[0].pinned.is_empty(), !spaces, "{picked:?}");
    }
}

#[test]
fn arc_is_found_on_the_mac_and_in_windows_store_folder() {
    let mac = arc(&Roots::under(&home(), Os::Mac));
    let mut names: Vec<(String, String)> = (mac.profiles.iter())
        .map(|profile| (profile.dir.clone(), profile.name.clone()))
        .collect();
    names.sort();
    assert_eq!(
        names,
        [
            ("Default".to_string(), "Personal".to_string()),
            ("Profile 2".to_string(), "Client".to_string())
        ]
    );
    let now = SystemTime::now();
    let on_mac = read::read(&mac, read::kinds(&mac), now).unwrap();

    let windows = std::env::temp_dir().join(format!("ilo-arc-cra-{}", std::process::id()));
    _ = fs::remove_dir_all(&windows);
    let store = windows.join("AppData/Local/Packages/TheBrowserCompany.Arc_ttt1ap7aakyb4");
    copy(&arc_dir(&home()), &store.join("LocalCache/Local/Arc"));
    let on_windows = arc(&Roots::under(&windows, Os::Windows));
    let read_there = read::read(&on_windows, read::kinds(&on_windows), now).unwrap();
    assert_eq!(read_there, on_mac);
    fs::remove_dir_all(windows).unwrap();

    let existing = Existing {
        profiles: vec![(1, "Default".into())],
        ..Existing::default()
    };
    let plan = plan::plan(&on_mac, &names, &existing);
    assert_eq!(plan.new_profiles, ["Client"]);
    assert_eq!(plan.counts().spaces, 2);
    assert_eq!(plan.counts().pinned, 2);
    assert_eq!(plan.counts().favorites, 2);
}

#[test]
fn extensions_from_outside_the_web_store_stay_out() {
    let arc = arc(&Roots::under(&home(), Os::Mac));
    let profiles = arc_dir(&home()).join("User Data");
    for (profile, ids) in [
        (
            "Default",
            [
                "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                "dddddddddddddddddddddddddddddddd",
            ],
        ),
        (
            "Profile 2",
            [
                "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
                "cccccccccccccccccccccccccccccccc",
            ],
        ),
    ] {
        for id in ids {
            let manifest = profiles
                .join(profile)
                .join("Extensions")
                .join(id)
                .join("1.0_0/manifest.json");
            assert!(manifest.is_file(), "{manifest:?}");
        }
    }
    let found = read::read(&arc, &[Kind::Extensions], SystemTime::now()).unwrap();
    assert!(found.extensions.is_empty(), "{:?}", found.extensions);
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap().flatten() {
        let path = entry.path();
        let into = to.join(entry.file_name());
        match path.is_dir() {
            true => copy(&path, &into),
            false => {
                fs::copy(&path, &into).unwrap();
            }
        }
    }
}

#[test]
fn a_sidebar_folded_deeper_than_any_browser_keeps_reading() {
    let depth = 100_000;
    let mut items = Vec::new();
    for at in 0..depth {
        items.push(serde_json::json!({
            "id": format!("f{at}"),
            "title": "Deep",
            "data": { "list": {} },
            "childrenIds": [format!("f{}", at + 1)],
        }));
    }
    items.push(serde_json::json!({
        "id": "pins",
        "data": { "list": {} },
        "childrenIds": ["f0"],
    }));
    let json = serde_json::json!({
        "sidebar": { "containers": [{
            "spaces": [{ "id": "s", "title": "Home", "containerIDs": ["pinned", "pins"] }],
            "items": items,
        }]}
    });
    let found = super::parse(&json.to_string(), None).unwrap();
    let mut deepest = 0;
    let mut nodes = &found.spaces[0].pinned;
    while let [Node::Folder { children, .. }] = nodes.as_slice() {
        deepest += 1;
        nodes = children;
    }
    assert!((1..100).contains(&deepest), "{deepest}");
}

mod properties {
    use proptest::prelude::*;

    use super::super::super::found::Node;

    fn item(count: usize) -> impl Strategy<Value = serde_json::Value> {
        (
            0..count,
            prop_oneof![Just("list"), Just("tab"), Just("splitView"), Just("other")],
            proptest::collection::vec(0..count + 2, 0..4),
            any::<Option<u64>>(),
        )
            .prop_map(|(id, kind, children, emoji)| {
                let data = match kind {
                    "tab" => serde_json::json!({ "tab": { "savedURL": format!("https://example.com/{id}") } }),
                    kind => serde_json::json!({ kind: {} }),
                };
                serde_json::json!({
                    "id": format!("i{id}"),
                    "title": format!("Item {id}"),
                    "data": data,
                    "customInfo": { "iconType": { "emoji": emoji } },
                    "childrenIds": children.iter().map(|child| format!("i{child}")).collect::<Vec<_>>(),
                })
            })
    }

    fn tabs(nodes: &[Node]) -> usize {
        (nodes.iter())
            .map(|node| match node {
                Node::Tab(_) => 1,
                Node::Folder { children, .. } => tabs(children),
                Node::Split(split) => split.tabs.len(),
            })
            .sum()
    }

    proptest! {
        #[test]
        fn any_sidebar_with_loops_and_shared_items_reads_to_a_finite_tree(
            items in proptest::collection::vec(item(12), 0..24),
            pinned in 0usize..14,
            emoji in prop_oneof![
                any::<u64>(),
                (1u64..16, 0x20u64..0xD7FF).prop_map(|(high, low)| high << 32 | low),
            ],
        ) {
            let json = serde_json::json!({
                "sidebar": { "containers": [{
                    "spaces": [{
                        "id": "s",
                        "containerIDs": ["pinned", format!("i{pinned}"), "unpinned", "i0"],
                        "customInfo": { "iconType": { "emoji": emoji } },
                    }],
                    "items": items,
                    "topAppsContainerIDs": [{ "default": true }, "i1"],
                }]}
            });
            let found = super::super::parse(&json.to_string(), None).unwrap();
            let space = &found.spaces[0];
            prop_assert!(tabs(&space.pinned) <= 24);
            prop_assert!(space.today.len() <= 24);
            let icon = space.icon.chars().count();
            prop_assert!(icon <= 1);
            if emoji > u64::from(u32::MAX) {
                prop_assert_eq!(icon, 0);
            }
        }
    }
}
