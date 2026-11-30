use std::io::Cursor;

use base64::Engine as _;

use image::{DynamicImage, ImageFormat, ImageReader, Limits, RgbImage};

use super::words;

pub const MOST_PDF_BYTES: u64 = 200 * 1000 * 1000;
pub const MOST_PIXELS: u64 = 64 * 1000 * 1000;
pub const LONGEST_SIDE: u32 = 1568;
const JPEG_QUALITY: u8 = 80;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Text,
    Pdf,
    Image(ImageFormat),
    Heif,
    Other,
}

pub fn kind_of(head: &[u8]) -> Kind {
    if head.starts_with(b"%PDF-") {
        return Kind::Pdf;
    }
    let image = [
        (&b"\x89PNG\r\n\x1a\n"[..], ImageFormat::Png),
        (&b"\xff\xd8\xff"[..], ImageFormat::Jpeg),
        (&b"GIF87a"[..], ImageFormat::Gif),
        (&b"GIF89a"[..], ImageFormat::Gif),
    ];
    if let Some((_, format)) = image.iter().find(|(magic, _)| head.starts_with(magic)) {
        return Kind::Image(*format);
    }
    if head.len() >= 12 && &head[..4] == b"RIFF" && &head[8..12] == b"WEBP" {
        return Kind::Image(ImageFormat::WebP);
    }
    const HEIF: [&[u8; 4]; 8] = [
        b"heic", b"heix", b"hevc", b"hevx", b"heim", b"heis", b"mif1", b"msf1",
    ];
    if head.len() >= 12 && &head[4..8] == b"ftyp" && HEIF.iter().any(|brand| &head[8..12] == *brand)
    {
        return Kind::Heif;
    }
    match std::str::from_utf8(head) {
        Ok(text) if !text.contains('\0') => Kind::Text,
        _ => Kind::Other,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unread {
    Pixels,
    Bytes,
    Broken,
    Locked,
    Damaged,
    TimedOut,
    Stopped,
    Past { pages: usize, from: usize },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    pub jpeg: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

pub fn pdf_fits(size: u64) -> Result<(), Unread> {
    match size <= MOST_PDF_BYTES {
        true => Ok(()),
        false => Err(Unread::Bytes),
    }
}

pub fn picture(bytes: &[u8], format: ImageFormat) -> Result<Picture, Unread> {
    let reader = || ImageReader::with_format(Cursor::new(bytes), format);
    let (width, height) = reader().into_dimensions().map_err(|_| Unread::Broken)?;
    if u64::from(width) * u64::from(height) > MOST_PIXELS {
        return Err(Unread::Pixels);
    }
    let mut limits = Limits::default();
    limits.max_image_width = Some(width);
    limits.max_image_height = Some(height);
    limits.max_alloc = Some(MOST_PIXELS * 4 + (64 << 20));
    let mut decoding = reader();
    decoding.limits(limits);
    let decoded = decoding.decode().map_err(|_| Unread::Broken)?;
    let scaled = match width.max(height) > LONGEST_SIDE {
        true => decoded.thumbnail(LONGEST_SIDE, LONGEST_SIDE),
        false => decoded,
    };
    let flat = DynamicImage::ImageRgb8(on_white(&scaled));
    let mut jpeg = Vec::new();
    let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg, JPEG_QUALITY);
    flat.write_with_encoder(encoder)
        .map_err(|_| Unread::Broken)?;
    Ok(Picture {
        jpeg,
        width: flat.width(),
        height: flat.height(),
    })
}

fn on_white(image: &DynamicImage) -> RgbImage {
    let rgba = image.to_rgba8();
    RgbImage::from_fn(rgba.width(), rgba.height(), |x, y| {
        let [r, g, b, a] = rgba.get_pixel(x, y).0;
        let over = |channel: u8| {
            let alpha = u16::from(a);
            ((u16::from(channel) * alpha + 255 * (255 - alpha) + 127) / 255) as u8
        };
        image::Rgb([over(r), over(g), over(b)])
    })
}

pub const LINES: usize = 2000;
pub const MOST_PAGES: usize = 30;
pub const MOST_PICTURES: usize = 10;
pub const TEXT_ROOM: usize = crate::agents::tools::MAX_ANSWER - 200;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Pdf {
    pub result: i32,
    pub page_count: usize,
    pub pages: Vec<(String, Option<Vec<u8>>)>,
}

pub const PDF_READ: i32 = 0;
pub const PDF_LOCKED: i32 = 1;
pub const PDF_BROKEN: i32 = 2;
pub const PDF_TIMEOUT: i32 = 4;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PdfRead {
    pub text: String,
    pub pictures: Vec<String>,
    pub cut: Option<(usize, usize, usize)>,
}

pub fn pdf_answer(pdf: &Pdf, first: usize) -> Result<PdfRead, Unread> {
    match pdf.result {
        PDF_READ => {}
        PDF_LOCKED => return Err(Unread::Locked),
        PDF_BROKEN => return Err(Unread::Damaged),
        PDF_TIMEOUT => return Err(Unread::TimedOut),
        _ => return Err(Unread::Stopped),
    }
    let total = pdf.page_count;
    if first >= total {
        return Err(Unread::Past {
            pages: total,
            from: first + 1,
        });
    }
    let (mut text, mut pictures) = (String::new(), Vec::new());
    let mut read = 0;
    for (index, (words, picture)) in pdf.pages.iter().enumerate() {
        let number = first + index + 1;
        let mut page = format!("Page {number} of {total}\n\n");
        if !words.trim().is_empty() {
            page.push_str(&format!("{}\n\n", words.trim()));
        }
        if picture.is_some() {
            page.push_str(&format!(
                "[Its picture is picture {} below.]\n\n",
                pictures.len() + 1
            ));
        }
        let room = text.len() + page.len() > TEXT_ROOM;
        let crowded = picture.is_some() && pictures.len() >= MOST_PICTURES;
        if read > 0 && (room || crowded) {
            break;
        }
        text.push_str(&page);
        if let Some(jpeg) = picture {
            pictures.push(base64::engine::general_purpose::STANDARD.encode(jpeg));
        }
        read += 1;
    }
    let pages = (first + 1, first + read, total);
    let cut = (pages != (1, total, total)).then_some(pages);
    if let Some(pages) = cut {
        text.push_str(&words::pages_included(pages));
    }
    Ok(PdfRead {
        text: text.trim_end().to_string(),
        pictures,
        cut,
    })
}

#[cfg(test)]
mod tests;
