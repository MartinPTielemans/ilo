use std::io::Cursor;
use std::path::Path;
use std::sync::Arc;

use gpui::{ClipboardEntry, ClipboardItem, ImageFormat, SharedString};

use crate::agents::picture::{Kind, Picture};
use crate::agents::task::PickedPage;

pub const LONG_LINES: usize = 10;
pub const LONG_CHARS: usize = 800;
pub const MOST_IMAGES: usize = 20;
pub const MOST_BYTES: usize = 5 * 1024 * 1024;
const MOST_BYTES_SAID: &str = "5 MB";

pub const EXPAND_HELP: &str = "Press Return to expand";

pub fn is_long(text: &str) -> bool {
    text.lines().count() >= LONG_LINES || text.chars().count() >= LONG_CHARS
}

#[derive(Clone, Debug, PartialEq)]
pub enum Paste {
    Text(String),
    Image(Picture),
    Page {
        title: SharedString,
        site: SharedString,
        url: String,
    },
}

#[derive(Clone, Debug)]
pub struct Offered {
    pub bytes: Vec<u8>,
    pub size: usize,
    pub kind: Result<Kind, String>,
    pub name: Option<String>,
}

pub fn offered(item: &ClipboardItem) -> Vec<Offered> {
    let mut offered = Vec::new();
    for entry in item.entries() {
        match entry {
            ClipboardEntry::Image(image) => offered.push(Offered {
                bytes: image.bytes.clone(),
                size: image.bytes.len(),
                kind: kind_of_format(image.format),
                name: None,
            }),
            ClipboardEntry::ExternalPaths(paths) => {
                for path in paths.paths() {
                    let Some(kind) = kind_of_path(path) else {
                        continue;
                    };
                    let size = std::fs::metadata(path).map_or(0, |file| file.len() as usize);
                    let bytes = match size <= MOST_BYTES {
                        true => std::fs::read(path).unwrap_or_default(),
                        false => Vec::new(),
                    };
                    offered.push(Offered {
                        bytes,
                        size,
                        kind,
                        name: path.file_name().map(|name| name.to_string_lossy().into()),
                    });
                }
            }
            ClipboardEntry::String(_) => {}
        }
    }
    offered
}

fn kind_of_format(format: ImageFormat) -> Result<Kind, String> {
    match format {
        ImageFormat::Png => Ok(Kind::Png),
        ImageFormat::Jpeg => Ok(Kind::Jpeg),
        ImageFormat::Gif => Ok(Kind::Gif),
        ImageFormat::Webp => Ok(Kind::Webp),
        other => Err(format!("{other:?}").to_uppercase()),
    }
}

fn kind_of_path(path: &Path) -> Option<Result<Kind, String>> {
    let extension = path.extension()?.to_string_lossy().to_lowercase();
    Some(match extension.as_str() {
        "png" => Ok(Kind::Png),
        "jpg" | "jpeg" => Ok(Kind::Jpeg),
        "gif" => Ok(Kind::Gif),
        "webp" => Ok(Kind::Webp),
        "heic" | "heif" | "tif" | "tiff" | "bmp" | "svg" | "ico" | "avif" => {
            Err(extension.to_uppercase())
        }
        _ => return None,
    })
}

fn refused(offered: &Offered, takes: bool) -> Option<String> {
    let kind = match (&offered.kind, takes) {
        (Err(name), _) => return Some(format!("{name} images aren't supported")),
        (Ok(kind), false) => {
            let name = kind.mime().trim_start_matches("image/").to_uppercase();
            return Some(format!("{name} images aren't supported"));
        }
        (Ok(kind), true) => *kind,
    };
    if offered.size > MOST_BYTES {
        return Some(format!("Image is over the {MOST_BYTES_SAID} limit"));
    }
    let reads = image::ImageReader::new(Cursor::new(&offered.bytes))
        .with_guessed_format()
        .ok()
        .filter(|reader| reader.format().map(|format| format.to_mime_type()) == Some(kind.mime()))
        .and_then(|reader| reader.into_dimensions().ok())
        .is_some();
    (!reads).then(|| "Couldn't read this image".to_string())
}

#[derive(Clone, Debug, PartialEq)]
pub struct Chip {
    pub title: SharedString,
    pub spoken: SharedString,
    pub remove: SharedString,
    pub help: Option<&'static str>,
    pub image: bool,
    pub page: bool,
}

#[derive(Debug)]
struct Unfolded {
    at: usize,
    text: String,
    before: String,
    after: String,
}

#[derive(Debug, Default)]
pub struct Pastes {
    items: Vec<Paste>,
    hint: Option<SharedString>,
    unfolded: Option<Unfolded>,
}

impl Pastes {
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn items(&self) -> &[Paste] {
        &self.items
    }

    pub fn hint(&self) -> Option<SharedString> {
        self.hint.clone()
    }

    pub fn key(&mut self) -> bool {
        self.hint.take().is_some()
    }

    pub fn add_text(&mut self, text: String) -> SharedString {
        self.unfolded = None;
        let added = format!("Pasted text added, {}", measure(&text));
        self.items.push(Paste::Text(text));
        added.into()
    }

    pub fn add_images(&mut self, offered: Vec<Offered>, takes: bool) -> Option<SharedString> {
        if offered.is_empty() {
            return None;
        }
        self.unfolded = None;
        let mut why = Vec::new();
        let mut past_most = false;
        let mut added = 0;
        for each in &offered {
            if let Some(refused) = refused(each, takes) {
                why.push(refused);
                continue;
            }
            if self.images() >= MOST_IMAGES {
                past_most = true;
                continue;
            }
            let Ok(kind) = each.kind.clone() else {
                continue;
            };
            self.items.push(Paste::Image(Picture {
                kind,
                bytes: Arc::from(each.bytes.as_slice()),
                name: each.name.clone(),
            }));
            added += 1;
        }
        self.hint = match (past_most, why.len()) {
            (true, _) => Some(format!("You can add up to {MOST_IMAGES} images").into()),
            (false, 0) => None,
            (false, 1) => Some(why.remove(0).into()),
            (false, refused) => Some(format!("{refused} images couldn't be added").into()),
        };
        match (&self.hint, added) {
            (Some(hint), _) => Some(hint.clone()),
            (None, 0) => None,
            (None, _) => Some("Image added".into()),
        }
    }

    pub fn add_page(&mut self, title: SharedString, site: SharedString, url: String) {
        let held = |item: &Paste| matches!(item, Paste::Page { url: held, .. } if *held == url);
        if self.items.iter().any(held) {
            return;
        }
        self.unfolded = None;
        self.items.push(Paste::Page { title, site, url });
    }

    pub fn pages(&self) -> Vec<String> {
        (self.picked_pages().into_iter())
            .map(|page| page.url)
            .collect()
    }

    pub fn picked_pages(&self) -> Vec<PickedPage> {
        (self.items.iter())
            .filter_map(|item| match item {
                Paste::Page { title, site, url } => Some(PickedPage {
                    url: url.clone(),
                    title: title.clone(),
                    site: site.clone(),
                }),
                _ => None,
            })
            .collect()
    }

    fn images(&self) -> usize {
        (self.items.iter())
            .filter(|item| matches!(item, Paste::Image(_)))
            .count()
    }

    pub fn remove(&mut self, at: usize) -> Option<SharedString> {
        if at >= self.items.len() {
            return None;
        }
        let spoken = match &self.items[at] {
            Paste::Page { title, .. } => title.clone(),
            _ => self.chip(at).spoken,
        };
        self.items.remove(at);
        self.unfolded = None;
        Some(format!("Removed {spoken}").into())
    }

    pub fn expand(&mut self, at: usize, typed: &str) -> Option<String> {
        let Some(Paste::Text(text)) = self.items.get(at).cloned() else {
            return None;
        };
        self.items.remove(at);
        let after = match typed.is_empty() {
            true => text.clone(),
            false => format!("{typed}\n{text}"),
        };
        self.unfolded = Some(Unfolded {
            at,
            text,
            before: typed.to_string(),
            after: after.clone(),
        });
        Some(after)
    }

    pub fn fold(&mut self, now: &str) -> Option<String> {
        let unfolded = self.unfolded.take_if(|unfolded| unfolded.after == now)?;
        let at = unfolded.at.min(self.items.len());
        self.items.insert(at, Paste::Text(unfolded.text));
        Some(unfolded.before)
    }

    pub fn message(&self, typed: &str) -> String {
        let mut parts: Vec<&str> = Vec::new();
        if !typed.is_empty() {
            parts.push(typed);
        }
        parts.extend(self.items.iter().filter_map(|item| match item {
            Paste::Text(text) => Some(text.as_str()),
            Paste::Image(_) | Paste::Page { .. } => None,
        }));
        parts.join("\n\n")
    }

    pub fn pictures(&self) -> Vec<Picture> {
        (self.items.iter())
            .filter_map(|item| match item {
                Paste::Image(picture) => Some(picture.clone()),
                _ => None,
            })
            .collect()
    }

    pub fn put_back(&mut self, pictures: Vec<Picture>) {
        self.unfolded = None;
        let room = MOST_IMAGES.saturating_sub(self.images());
        let back = pictures.into_iter().take(room).map(Paste::Image);
        self.items.splice(0..0, back);
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn chips(&self) -> Vec<Chip> {
        (0..self.items.len()).map(|at| self.chip(at)).collect()
    }

    pub fn chip(&self, at: usize) -> Chip {
        let same = |item: &Paste| match (&self.items[at], item) {
            (Paste::Text(_), Paste::Text(_)) => true,
            (Paste::Image(one), Paste::Image(other)) => one.name.is_none() && other.name.is_none(),
            _ => false,
        };
        let of = self.items.iter().filter(|item| same(item)).count();
        let nth = self.items[..at].iter().filter(|item| same(item)).count() + 1;
        let number = match of {
            1 => String::new(),
            _ => format!(" {nth}"),
        };
        match &self.items[at] {
            Paste::Text(text) => {
                let length = measure(text);
                Chip {
                    title: format!("Pasted text{number} \u{b7} {length}").into(),
                    spoken: format!("Pasted text{number}, {length}").into(),
                    remove: format!("Remove pasted text{number}").into(),
                    help: Some(EXPAND_HELP),
                    image: false,
                    page: false,
                }
            }
            Paste::Image(Picture {
                name: Some(name), ..
            }) => Chip {
                title: name.clone().into(),
                spoken: format!("Image, {name}").into(),
                remove: format!("Remove {name}").into(),
                help: None,
                image: true,
                page: false,
            },
            Paste::Page { title, site, .. } => page_chip(title, site),
            Paste::Image(Picture { name: None, .. }) => Chip {
                title: format!("Image{number}").into(),
                spoken: format!("Image{number}").into(),
                remove: format!("Remove image{number}").into(),
                help: None,
                image: true,
                page: false,
            },
        }
    }
}

pub fn page_chip(title: &SharedString, site: &SharedString) -> Chip {
    Chip {
        title: title.clone(),
        spoken: format!("{title}, {site}, tab").into(),
        remove: format!("Remove {title}").into(),
        help: None,
        image: false,
        page: true,
    }
}

pub fn image_chips(pictures: &[Picture]) -> Vec<Chip> {
    let mut pastes = Pastes::default();
    pastes.put_back(pictures.to_vec());
    pastes.chips()
}

fn measure(text: &str) -> String {
    match text.lines().count() {
        0 | 1 => format!("{} characters", text.chars().count()),
        lines => format!("{lines} lines"),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn png() -> Vec<u8> {
        let mut bytes = Cursor::new(Vec::new());
        image::RgbaImage::new(1, 1)
            .write_to(&mut bytes, image::ImageFormat::Png)
            .unwrap();
        bytes.into_inner()
    }

    pub(crate) fn offered(
        bytes: Vec<u8>,
        kind: Result<Kind, String>,
        name: Option<&str>,
    ) -> Offered {
        Offered {
            size: bytes.len(),
            bytes,
            kind,
            name: name.map(String::from),
        }
    }

    fn lines(n: usize) -> String {
        (1..=n)
            .map(|line| format!("line {line}"))
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn titles(pastes: &Pastes) -> Vec<(String, String, String)> {
        (pastes.chips().into_iter())
            .map(|chip| (chip.title.into(), chip.spoken.into(), chip.remove.into()))
            .collect()
    }

    #[test]
    fn a_paste_is_long_from_ten_lines_or_eight_hundred_characters() {
        assert!(!is_long(&lines(9)));
        assert!(is_long(&lines(10)));
        assert!(!is_long(&"a".repeat(799)));
        assert!(is_long(&"a".repeat(800)));
    }

    #[test]
    fn a_long_paste_is_a_chip_said_by_its_lines() {
        let mut pastes = Pastes::default();
        assert_eq!(pastes.add_text(lines(12)), "Pasted text added, 12 lines");
        assert_eq!(
            titles(&pastes),
            [(
                "Pasted text \u{b7} 12 lines".into(),
                "Pasted text, 12 lines".into(),
                "Remove pasted text".into()
            )]
        );
        assert_eq!(pastes.chip(0).help, Some("Press Return to expand"));
        assert_eq!(
            pastes.add_text("a".repeat(900)),
            "Pasted text added, 900 characters"
        );
        assert_eq!(
            titles(&pastes),
            [
                (
                    "Pasted text 1 \u{b7} 12 lines".into(),
                    "Pasted text 1, 12 lines".into(),
                    "Remove pasted text 1".into()
                ),
                (
                    "Pasted text 2 \u{b7} 900 characters".into(),
                    "Pasted text 2, 900 characters".into(),
                    "Remove pasted text 2".into()
                ),
            ]
        );
        assert_eq!(pastes.remove(0).unwrap(), "Removed Pasted text 1, 12 lines");
        assert_eq!(titles(&pastes)[0].0, "Pasted text \u{b7} 900 characters");
    }

    #[test]
    fn a_long_paste_goes_after_the_words() {
        let mut pastes = Pastes::default();
        assert_eq!(pastes.message("Sum these"), "Sum these");
        pastes.add_text(lines(10));
        assert_eq!(
            pastes.message("Sum these"),
            format!("Sum these\n\n{}", lines(10))
        );
        assert_eq!(pastes.message(""), lines(10));
    }

    #[test]
    fn an_expanded_paste_folds_back_until_the_field_changes() {
        let mut pastes = Pastes::default();
        pastes.add_text(lines(10));
        let after = pastes.expand(0, "Sum").unwrap();
        assert_eq!(after, format!("Sum\n{}", lines(10)));
        assert!(pastes.is_empty());
        assert_eq!(pastes.fold("changed"), None);
        pastes.add_text(lines(11));
        let after = pastes.expand(0, "").unwrap();
        assert_eq!(pastes.fold(&after).as_deref(), Some(""));
        assert_eq!(titles(&pastes)[0].0, "Pasted text \u{b7} 11 lines");
        assert_eq!(pastes.fold(""), None, "once");
    }

    #[test]
    fn a_pasted_image_is_a_chip_by_its_name_or_number() {
        let mut pastes = Pastes::default();
        let one = vec![offered(png(), Ok(Kind::Png), None)];
        assert_eq!(pastes.add_images(one.clone(), true).unwrap(), "Image added");
        assert_eq!(
            titles(&pastes),
            [("Image".into(), "Image".into(), "Remove image".into())]
        );
        pastes.add_images(one, true);
        let named = vec![offered(png(), Ok(Kind::Png), Some("plan.png"))];
        pastes.add_images(named, true);
        assert_eq!(
            titles(&pastes),
            [
                ("Image 1".into(), "Image 1".into(), "Remove image 1".into()),
                ("Image 2".into(), "Image 2".into(), "Remove image 2".into()),
                (
                    "plan.png".into(),
                    "Image, plan.png".into(),
                    "Remove plan.png".into()
                ),
            ]
        );
        assert_eq!(pastes.pictures().len(), 3);
        assert_eq!(pastes.message(""), "", "no words of their own");
        assert_eq!(pastes.remove(2).unwrap(), "Removed Image, plan.png");
    }

    #[test]
    fn a_refused_image_says_why_and_makes_no_chip() {
        let refused = |offered: Vec<Offered>, takes: bool| {
            let mut pastes = Pastes::default();
            let said = pastes.add_images(offered, takes);
            assert_eq!(said, pastes.hint(), "the line is what's said");
            (pastes.hint().unwrap().to_string(), pastes.chips().len())
        };
        let big = Offered {
            size: MOST_BYTES + 1,
            ..offered(Vec::new(), Ok(Kind::Png), None)
        };
        assert_eq!(
            refused(vec![big], true),
            ("Image is over the 5 MB limit".into(), 0)
        );
        let heic = offered(png(), Err("HEIC".into()), Some("IMG_1.heic"));
        assert_eq!(
            refused(vec![heic.clone()], true),
            ("HEIC images aren't supported".into(), 0)
        );
        let broken = offered(b"not a png".to_vec(), Ok(Kind::Png), None);
        assert_eq!(
            refused(vec![broken.clone()], true),
            ("Couldn't read this image".into(), 0)
        );
        let good = offered(png(), Ok(Kind::Png), None);
        assert_eq!(
            refused(vec![heic, broken, good.clone()], true),
            ("2 images couldn't be added".into(), 1)
        );
        assert_eq!(
            refused(vec![good.clone(); MOST_IMAGES + 1], true),
            ("You can add up to 20 images".into(), MOST_IMAGES)
        );
        assert_eq!(
            refused(vec![good], false),
            ("PNG images aren't supported".into(), 0)
        );
        let mut pastes = Pastes::default();
        pastes.add_images(vec![offered(Vec::new(), Ok(Kind::Png), None)], true);
        assert!(pastes.key());
        assert_eq!(pastes.hint(), None);
        assert!(!pastes.key());
    }

    #[test]
    fn a_copied_image_file_is_offered_by_its_name() {
        let dir = std::env::temp_dir().join(format!("ilo-pastes-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (image, notes) = (dir.join("plan.png"), dir.join("notes.txt"));
        std::fs::write(&image, png()).unwrap();
        std::fs::write(&notes, "notes").unwrap();
        let item = ClipboardItem {
            entries: vec![ClipboardEntry::ExternalPaths(gpui::ExternalPaths(
                vec![image, notes].into(),
            ))],
        };
        let got = super::offered(&item);
        _ = std::fs::remove_dir_all(&dir);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].name.as_deref(), Some("plan.png"));
        assert_eq!(got[0].kind, Ok(Kind::Png));
        assert_eq!(got[0].bytes, png());
    }
}
