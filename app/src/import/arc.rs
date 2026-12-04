use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use serde_json::Value;

use super::found::{
    Destination, Found, FromProfile, LinkRule, Node, SPLIT_TABS, Space, SpaceFrom, Split, Tab,
    opens_here,
};
use super::read::ReadError;
use super::sources::Source;
use crate::link_rules::Condition;
use crate::theme::{Appearance, MAX_COLORS, Place, Texture, Theme, place_of};

pub fn files(source: &Source) -> Vec<PathBuf> {
    sidebar(source).into_iter().collect()
}

fn sidebar(source: &Source) -> Option<PathBuf> {
    let path = source.dir.parent()?.join("StorableSidebar.json");
    path.is_file().then_some(path)
}

pub fn read(source: &Source) -> Result<Option<Found>, ReadError> {
    let Some(path) = sidebar(source) else {
        return Ok(None);
    };
    let routing = link_routing(source).and_then(|routing| std::fs::read_to_string(routing).ok());
    Ok(Some(parse(
        &std::fs::read_to_string(&path)?,
        routing.as_deref(),
    )?))
}

fn link_routing(source: &Source) -> Option<PathBuf> {
    let dir = sidebar(source)?.parent()?.to_path_buf();
    let plain = dir.join("StorableLinkRouting.json");
    if plain.is_file() {
        return Some(plain);
    }
    let routing = |entry: &std::fs::DirEntry| {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        name.starts_with("StorableLinkRouting") && name.ends_with(".json")
    };
    (std::fs::read_dir(dir).ok()?.flatten())
        .filter(routing)
        .max_by_key(|entry| entry.metadata().and_then(|meta| meta.modified()).ok())
        .map(|entry| entry.path())
}

pub fn parse(json: &str, routing: Option<&str>) -> Result<Found, String> {
    let root: Value = serde_json::from_str(json).map_err(|error| error.to_string())?;
    let containers = root
        .pointer("/sidebar/containers")
        .and_then(Value::as_array);
    let container = containers
        .and_then(|all| all.iter().find(|each| each.get("spaces").is_some()))
        .ok_or("no Spaces in Arc's sidebar")?;
    let items: HashMap<&str, &Value> = objects(container.get("items"))
        .filter_map(|item| Some((item.get("id")?.as_str()?, item)))
        .collect();
    let reader = Reader { items };
    let spaces: Vec<&Value> = objects(container.get("spaces")).collect();
    let ids: Vec<&str> = spaces
        .iter()
        .map(|space| space.get("id").and_then(Value::as_str).unwrap_or_default())
        .collect();
    let spaces = spaces
        .into_iter()
        .map(|space| reader.space(space))
        .collect();
    let tops = container
        .get("topAppsContainerIDs")
        .and_then(Value::as_array);
    let favorites = tops
        .into_iter()
        .flat_map(|tops| tops.chunks(2))
        .filter_map(|pair| {
            let profile = profile(pair.first()?)?;
            let tabs = reader.tabs(pair.get(1)?.as_str()?);
            Some((profile, tabs))
        })
        .collect();
    let (link_rules, link_otherwise) = routing
        .map(|routing| link_rules(routing, &ids))
        .unwrap_or_default();
    Ok(Found {
        spaces,
        favorites,
        link_rules,
        link_otherwise,
        ..Found::default()
    })
}

fn link_rules(json: &str, spaces: &[&str]) -> (Vec<LinkRule>, Option<Destination>) {
    let Ok(root) = serde_json::from_str::<Value>(json) else {
        return (Vec::new(), None);
    };
    let rule = |rule: &Value| -> Option<LinkRule> {
        let [component] = rule.get("sourceComponents")?.as_array()?.as_slice() else {
            return None;
        };
        let url = component.pointer("/componentType/urlMatch")?;
        let condition = match only_key(url.get("_0")?)? {
            "contains" => Condition::Contains,
            "isEqualTo" | "exact" => Condition::Is,
            _ => return None,
        };
        Some(LinkRule {
            condition,
            text: url.get("_1")?.as_str()?.trim().into(),
            to: destination(rule.get("destination")?, spaces)?,
        })
    };
    let rules = root
        .get("rules")
        .and_then(Value::as_array)
        .into_iter()
        .flatten();
    let rules = rules
        .filter_map(rule)
        .filter(|rule| !rule.text.is_empty())
        .collect();
    let otherwise = root
        .get("defaultDestination")
        .and_then(|to| destination(to, spaces))
        .filter(|to| *to != Destination::Little);
    (rules, otherwise)
}

fn destination(to: &Value, spaces: &[&str]) -> Option<Destination> {
    match only_key(to)? {
        "littleArc" => Some(Destination::Little),
        "space" => {
            let space = to.pointer("/space/_0")?;
            let id = match only_key(space)? {
                "mostRecent" => return Some(Destination::Front),
                "specific" => {
                    let id = space.pointer("/specific/_0")?;
                    id.as_str().or_else(|| id.get("_0")?.as_str())?
                }
                key => key,
            };
            let at = spaces
                .iter()
                .position(|each| !each.is_empty() && *each == id)?;
            Some(Destination::Space(at))
        }
        _ => None,
    }
}

fn only_key(value: &Value) -> Option<&str> {
    let object = value.as_object()?;
    (object.len() == 1).then(|| object.keys().next().map(String::as_str))?
}

fn objects(array: Option<&Value>) -> impl Iterator<Item = &Value> {
    array
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter(|each| each.is_object())
}

fn profile(value: &Value) -> Option<FromProfile> {
    if value.get("default").is_some() {
        return Some(FromProfile::Default);
    }
    let dir = value.pointer("/custom/_0/directoryBasename")?.as_str()?;
    Some(FromProfile::of(dir))
}

const DEEPEST: usize = 64;

struct Reader<'a> {
    items: HashMap<&'a str, &'a Value>,
}

impl Reader<'_> {
    fn space(&self, space: &Value) -> Space {
        let name = space
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let info = space.get("customInfo");
        Space {
            from: SpaceFrom::Sidebar,
            name: if name.trim().is_empty() {
                "Space".into()
            } else {
                name.into()
            },
            profile: space
                .get("profile")
                .and_then(profile)
                .unwrap_or(FromProfile::Default),
            icon: info
                .and_then(|info| info.get("iconType"))
                .map(icon)
                .unwrap_or_default(),
            theme: info
                .and_then(|info| info.get("windowTheme"))
                .and_then(theme),
            pinned: container(space, "pinned")
                .map(|id| self.nodes(id, &mut HashSet::new(), 0))
                .unwrap_or_default(),
            today: container(space, "unpinned")
                .map(|id| self.tabs(id))
                .unwrap_or_default(),
        }
    }

    fn nodes(&self, id: &str, seen: &mut HashSet<String>, depth: usize) -> Vec<Node> {
        if depth > DEEPEST || !seen.insert(id.into()) {
            return Vec::new();
        }
        let children = self.items.get(id).and_then(|item| item.get("childrenIds"));
        let children = children.and_then(Value::as_array).into_iter().flatten();
        let mut nodes = Vec::new();
        for child in children.filter_map(Value::as_str) {
            let Some(item) = self.items.get(child) else {
                continue;
            };
            let Some(data) = item.get("data") else {
                continue;
            };
            if let Some(tab) = data.get("tab") {
                nodes.extend(self.tab(item, tab).map(Node::Tab));
            } else if seen.contains(child) {
                continue;
            } else if data.get("list").is_some() {
                let name = item
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                let name = if name.trim().is_empty() {
                    "Folder"
                } else {
                    name
                };
                nodes.push(Node::Folder {
                    name: name.into(),
                    children: self.nodes(child, seen, depth + 1),
                });
            } else if let Some(view) = data.get("splitView") {
                nodes.extend(self.split(item, view, self.nodes(child, seen, depth + 1)));
            }
        }
        nodes
    }

    fn split(&self, item: &Value, view: &Value, children: Vec<Node>) -> Vec<Node> {
        let mut tabs: Vec<Tab> = (children.into_iter())
            .filter_map(|node| match node {
                Node::Tab(tab) => Some(tab),
                _ => None,
            })
            .collect();
        if tabs.len() < 2 {
            return tabs.into_iter().map(Node::Tab).collect();
        }
        let after = tabs.split_off(tabs.len().min(SPLIT_TABS));
        let name = item
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let icon = (item.pointer("/customInfo/iconType"))
            .map(icon)
            .filter(|icon| !icon.starts_with("glyph:"))
            .unwrap_or_default();
        let stacked = view.get("layoutOrientation").and_then(Value::as_str) == Some("vertical");
        let split = Node::Split(Split {
            tabs,
            name: name.trim().into(),
            icon,
            stacked,
        });
        std::iter::once(split)
            .chain(after.into_iter().map(Node::Tab))
            .collect()
    }

    fn tabs(&self, id: &str) -> Vec<Tab> {
        fn flatten(nodes: Vec<Node>, tabs: &mut Vec<Tab>) {
            for node in nodes {
                match node {
                    Node::Tab(tab) => tabs.push(tab),
                    Node::Folder { children, .. } => flatten(children, tabs),
                    Node::Split(split) => tabs.extend(split.tabs),
                }
            }
        }
        let mut tabs = Vec::new();
        flatten(self.nodes(id, &mut HashSet::new(), 0), &mut tabs);
        tabs
    }

    fn tab(&self, item: &Value, tab: &Value) -> Option<Tab> {
        let url = ["savedURL", "currentURL"]
            .iter()
            .filter_map(|key| tab.get(*key)?.as_str())
            .find(|url| !url.is_empty())?;
        if !opens_here(url) {
            return None;
        }
        let name = item
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or_default();
        Some(Tab {
            url: url.into(),
            name: name.trim().into(),
        })
    }
}

fn container<'a>(space: &'a Value, kind: &str) -> Option<&'a str> {
    let after = |key: &str, is: &dyn Fn(&Value) -> bool| {
        let ids = space.get(key)?.as_array()?;
        let at = ids.iter().position(is)?;
        ids.get(at + 1)?.as_str()
    };
    after("containerIDs", &|each| each.as_str() == Some(kind))
        .or_else(|| after("newContainerIDs", &|each| each.get(kind).is_some()))
}

fn icon(icon: &Value) -> String {
    if let Some(emoji) = icon.get("emoji_v2").and_then(Value::as_str) {
        return emoji.into();
    }
    if let Some(code) = icon.get("emoji").and_then(Value::as_u64) {
        return (u32::try_from(code).ok())
            .and_then(char::from_u32)
            .map(String::from)
            .unwrap_or_default();
    }
    let Some(name) = icon.get("icon").and_then(Value::as_str) else {
        return String::new();
    };
    let ours = match name {
        "flash" | "bolt" => "bolt",
        "musicalNote" | "music" => "music",
        "restaurant" | "forkKnife" => "fork-knife",
        "airplane" | "plane" => "airplane",
        "envelope" | "mail" => "envelope",
        "book" | "books" => "book",
        "pawprint" | "paw" => "paw",
        "flame" | "campfire" => "campfire",
        "person2" | "people" => "people",
        "message" | "bubble" => "chat",
        "doc" | "page" => "page",
        "terminal" => "terminal",
        "wrench" | "hammer" => "tools",
        other => other,
    };
    let known = crate::space_icon::GLYPHS
        .iter()
        .position(|(each, _)| *each == ours);
    known.map(crate::space_icon::glyph).unwrap_or_default()
}

fn theme(window_theme: &Value) -> Option<Theme> {
    let background = window_theme.get("background")?;
    let single = background.pointer("/single/_0").and_then(look);
    let based = background.get("appearanceBased");
    let light = single.or_else(|| based?.get("light").and_then(look));
    let dark = match single {
        Some(_) => None,
        None => based.and_then(|based| based.get("dark")).and_then(look),
    };
    let (main, style) = light.or(dark)?;
    let two = light.is_some() && dark.is_some();
    let appearance = window_appearance(window_theme.get("windowAppearance")).unwrap_or(if two {
        Appearance::Automatic
    } else {
        style
    });
    Some(match (appearance, light, dark) {
        (Appearance::Automatic, Some(_), Some((dark, _))) => Theme {
            dark: Some(dark.look()),
            ..main
        },
        (Appearance::Dark, _, Some((dark, _))) => Theme { appearance, ..dark },
        _ => Theme { appearance, ..main },
    })
}

fn window_appearance(value: Option<&Value>) -> Option<Appearance> {
    let named = |value: Option<&Value>| match value?.as_str()? {
        "light" => Some(Appearance::Light),
        "dark" => Some(Appearance::Dark),
        _ => None,
    };
    let value = value?;
    if let Some(single) = named(value.pointer("/single/_0")) {
        return Some(single);
    }
    let based = value.get("appearanceBased")?;
    let (light, dark) = (named(based.get("light"))?, named(based.get("dark"))?);
    Some(if light == dark {
        light
    } else {
        Appearance::Automatic
    })
}

fn look(background: &Value) -> Option<(Theme, Appearance)> {
    let style = background.pointer("/style/color/_0")?;
    let (colors, config) = if let Some(gradient) = style.pointer("/blendedGradient/_0") {
        let mut colors: Vec<u32> = gradient
            .get("baseColors")?
            .as_array()?
            .iter()
            .filter_map(color)
            .collect();
        let overlay = gradient.get("overlayColors").and_then(Value::as_array);
        if let Some(third) = overlay.and_then(|overlay| overlay.get(1)).and_then(color) {
            colors.push(third);
        }
        (colors, gradient)
    } else {
        let single = style
            .pointer("/blendedSingleColor/_0")
            .or_else(|| style.pointer("/basicColor/_0"))?;
        (vec![color(single.get("color")?)?], single)
    };
    let main = *colors.first()?;
    let basic = style.get("basicColor").is_some();
    let factor = |key: &str| {
        config
            .get("modifiers")?
            .get(key)?
            .as_f64()
            .map(|value| value.clamp(0., 1.) as f32)
    };
    let appearance = match config.get("translucencyStyle").and_then(Value::as_str) {
        Some("dark") => Appearance::Dark,
        Some("light") => Appearance::Light,
        _ => Appearance::Automatic,
    };
    let theme = Theme::of_color(main).with_count(colors.len().min(MAX_COLORS));
    let overlay = config
        .get("modifiers")
        .and_then(|modifiers| modifiers.get("overlay"));
    let theme = Theme {
        intensity: factor("intensityFactor").unwrap_or(theme.intensity),
        grain: if basic {
            0.
        } else {
            factor("noiseFactor").unwrap_or(0.)
        },
        texture: overlay
            .and_then(Value::as_str)
            .map_or(Texture::Noise, texture),
        third: colors.get(2).copied().filter(|_| theme.count == MAX_COLORS),
        places: places(&theme, &colors),
        ..theme
    };
    Some((theme, appearance))
}

fn places(theme: &Theme, colors: &[u32]) -> Option<[Place; 2]> {
    let place = |index: usize| match colors.get(index) {
        Some(&color) => {
            let at = Theme::of_color(color);
            place_of(theme.x, theme.y, at.x, at.y)
        }
        None => theme.place(index),
    };
    (theme.count > 1).then(|| [place(1), place(2)])
}

fn texture(name: &str) -> Texture {
    match name {
        "sand" => Texture::Dust,
        "denim" => Texture::Weave,
        "tweed" => Texture::Fleck,
        _ => Texture::Noise,
    }
}

fn color(color: &Value) -> Option<u32> {
    let channel = |key: &str| {
        let value = color.get(key)?.as_f64()?;
        Some((value.clamp(0., 1.) * 255.).round() as u32)
    };
    Some(channel("red")? << 16 | channel("green")? << 8 | channel("blue")?)
}

#[cfg(test)]
#[path = "arc_tests.rs"]
mod tests;
