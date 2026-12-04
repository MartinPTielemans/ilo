use std::path::Path;

use gpui::{ClipboardEntry, ClipboardItem, ImageFormat};
use woven_agents::picture::Kind;

pub const LONG_LINES: usize = 10;
pub const LONG_CHARS: usize = 800;
pub const MOST_BYTES: usize = 5 * 1024 * 1024;

pub fn is_long(text: &str) -> bool {
    text.lines().count() >= LONG_LINES || text.chars().count() >= LONG_CHARS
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
