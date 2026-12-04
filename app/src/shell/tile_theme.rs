use std::{cell::RefCell, collections::HashMap, rc::Rc, sync::Arc};

use gpui::{Image, RenderImage};
use image::{Frame, RgbaImage};

use crate::palette::Tone;
use crate::tokens::selected::pane::{GLOW_SATURATION, GLOW_SHARE, GLOW_VALUE};
use crate::tokens::shell::tile_theme::{COLOURFUL, LEGIBLE_ICON, OPAQUE};

const MAX_SIDE: usize = 32;

struct Icon {
    width: usize,
    height: usize,
    pixels: Vec<[f32; 4]>,
}

impl Icon {
    fn new(image: &RgbaImage) -> Icon {
        let (width, height) = (image.width() as usize, image.height() as usize);
        let pixels = image
            .pixels()
            .map(|pixel| pixel.0.map(|c| c as f32 / 255.))
            .collect();
        Icon {
            width,
            height,
            pixels,
        }
        .fitted()
    }

    fn fitted(self) -> Icon {
        let long = self.width.max(self.height);
        if long <= MAX_SIDE {
            return self;
        }
        let scale = MAX_SIDE as f32 / long as f32;
        let width = ((self.width as f32 * scale).round() as usize).max(1);
        let height = ((self.height as f32 * scale).round() as usize).max(1);
        let (across, down) = (
            self.width as f32 / width as f32,
            self.height as f32 / height as f32,
        );
        let mut pixels = Vec::with_capacity(width * height);
        for y in 0..height {
            for x in 0..width {
                let (mut sum, mut area) = ([0.; 4], 0.);
                let (from_x, to_x) = (x as f32 * across, (x + 1) as f32 * across);
                let (from_y, to_y) = (y as f32 * down, (y + 1) as f32 * down);
                for sy in from_y.floor() as usize..(to_y.ceil() as usize).min(self.height) {
                    for sx in from_x.floor() as usize..(to_x.ceil() as usize).min(self.width) {
                        let covered = ((sx + 1) as f32).min(to_x) - (sx as f32).max(from_x);
                        let covered =
                            covered * (((sy + 1) as f32).min(to_y) - (sy as f32).max(from_y));
                        let [r, g, b, a] = self.pixels[sy * self.width + sx];
                        for (sum, c) in sum.iter_mut().zip([r * a, g * a, b * a, a]) {
                            *sum += c * covered;
                        }
                        area += covered;
                    }
                }
                let alpha = sum[3] / area;
                let colour = |c: f32| if sum[3] > 0. { c / sum[3] } else { 0. };
                pixels.push([colour(sum[0]), colour(sum[1]), colour(sum[2]), alpha]);
            }
        }
        Icon {
            width,
            height,
            pixels,
        }
    }

    fn colour(&self) -> Option<([f32; 3], f32)> {
        let opaque: Vec<[f32; 3]> = self
            .pixels
            .iter()
            .filter(|pixel| pixel[3] >= OPAQUE)
            .map(|&[r, g, b, _]| [r, g, b])
            .collect();
        if opaque.is_empty() {
            return None;
        }
        let count = opaque.len() as f32;
        let mean: [f32; 3] =
            std::array::from_fn(|i| opaque.iter().map(|c| c[i]).sum::<f32>() / count);
        let distance = opaque
            .iter()
            .map(|c| (0..3).map(|i| (c[i] - mean[i]).powi(2)).sum::<f32>().sqrt())
            .sum::<f32>()
            / count;
        Some((mean, distance))
    }

    fn main_colour(&self) -> Option<[f32; 3]> {
        const BUCKETS: usize = 12;
        let mut buckets = [([0f32; 3], 0usize); BUCKETS];
        let mut opaque = 0;
        for &[r, g, b, a] in &self.pixels {
            if a < OPAQUE {
                continue;
            }
            opaque += 1;
            let (max, min) = (r.max(g).max(b), r.min(g).min(b));
            let saturation = if max > 0. { (max - min) / max } else { 0. };
            if saturation < GLOW_SATURATION || max < GLOW_VALUE {
                continue;
            }
            let chroma = max - min;
            let hue = if max == r {
                ((g - b) / chroma).rem_euclid(6.)
            } else if max == g {
                (b - r) / chroma + 2.
            } else {
                (r - g) / chroma + 4.
            } / 6.;
            let bucket = &mut buckets[((hue * BUCKETS as f32) as usize).min(BUCKETS - 1)];
            for (sum, c) in bucket.0.iter_mut().zip([r, g, b]) {
                *sum += c;
            }
            bucket.1 += 1;
        }
        let (sum, count) = buckets.into_iter().max_by_key(|bucket| bucket.1)?;
        (count > 0 && count as f32 >= GLOW_SHARE * opaque as f32)
            .then(|| sum.map(|c| c / count as f32))
    }
}

fn luminance([r, g, b]: [f32; 3]) -> f32 {
    let linear = |c: f32| {
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
}

fn render_image(width: usize, height: usize, data: Vec<u8>) -> Arc<RenderImage> {
    let image = RgbaImage::from_raw(width as u32, height as u32, data).expect("sized to fit");
    Arc::new(RenderImage::new(vec![Frame::new(image)]))
}

struct Decoded {
    main: Option<[f32; 3]>,
    plain: Option<Plain>,
}

struct Plain {
    mean: [f32; 3],
    width: usize,
    height: usize,
    alphas: Vec<u8>,
}

impl Decoded {
    fn read(image: &RgbaImage) -> Decoded {
        let icon = Icon::new(image);
        let plain = (icon.colour())
            .filter(|(_, distance)| *distance < COLOURFUL)
            .map(|(mean, _)| Plain {
                mean,
                width: image.width() as usize,
                height: image.height() as usize,
                alphas: image.pixels().map(|pixel| pixel.0[3]).collect(),
            });
        Decoded {
            main: icon.main_colour(),
            plain,
        }
    }
}

fn decoded(favicon: &Image) -> Option<Rc<Decoded>> {
    const DECODED: usize = 512;
    thread_local! {
        static READ: RefCell<HashMap<u64, Option<Rc<Decoded>>>> = RefCell::default();
    }
    READ.with_borrow_mut(|read| {
        if read.len() >= DECODED {
            read.clear();
        }
        (read.entry(favicon.id))
            .or_insert_with(|| {
                #[cfg(test)]
                MAIN_COLOURS_FOUND.set(MAIN_COLOURS_FOUND.get() + 1);
                let image = image::load_from_memory(&favicon.bytes).ok()?.into_rgba8();
                Some(Rc::new(Decoded::read(&image)))
            })
            .clone()
    })
}

pub(super) fn main_colour(favicon: &Image) -> Option<[f32; 3]> {
    decoded(favicon)?.main
}

#[cfg(test)]
thread_local! {
    pub(super) static MAIN_COLOURS_FOUND: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub(super) fn ink_copy(favicon: &Image, tone: Tone) -> Option<Arc<RenderImage>> {
    const INK_COPIES: usize = 512;
    thread_local! {
        static MADE: RefCell<HashMap<(u64, Tone), Option<Arc<RenderImage>>>> = RefCell::default();
    }
    MADE.with_borrow_mut(|made| {
        if made.len() >= INK_COPIES {
            made.clear();
        }
        made.entry((favicon.id, tone))
            .or_insert_with(|| make_ink_copy(favicon, tone))
            .clone()
    })
}

fn make_ink_copy(favicon: &Image, tone: Tone) -> Option<Arc<RenderImage>> {
    let decoded = decoded(favicon)?;
    let plain = decoded.plain.as_ref()?;
    let ink = tone.ink();
    faint(plain.mean, tone).then(|| template(plain, [ink.r, ink.g, ink.b, ink.a]))
}

fn faint(colour: [f32; 3], tone: Tone) -> bool {
    let shade = luminance(colour) + 0.05;
    let contrast = match tone {
        Tone::Dark => shade / 0.05,
        Tone::Light => 1.05 / shade,
    };
    contrast < LEGIBLE_ICON
}

fn template(plain: &Plain, [r, g, b, a]: [f32; 4]) -> Arc<RenderImage> {
    let byte = |c: f32| (c * 255.).round() as u8;
    let mut data = Vec::with_capacity(plain.alphas.len() * 4);
    for &alpha in &plain.alphas {
        data.extend([byte(b), byte(g), byte(r), (alpha as f32 * a).round() as u8]);
    }
    render_image(plain.width, plain.height, data)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn icon(pixels: Vec<[f32; 4]>) -> Icon {
        Icon {
            width: pixels.len(),
            height: 1,
            pixels,
        }
    }

    fn solid(colour: [f32; 3], count: usize) -> Icon {
        icon(vec![[colour[0], colour[1], colour[2], 1.]; count])
    }

    fn greys(spread: f32) -> Icon {
        let (dark, light) = (0.5 - spread, 0.5 + spread);
        icon(vec![[dark, dark, dark, 1.], [light, light, light, 1.]])
    }

    fn spread(icon: &Icon) -> Option<f32> {
        icon.colour().map(|(_, distance)| distance)
    }

    #[test]
    fn many_colours_are_far_from_their_mean() {
        let red_and_blue = icon(vec![[1., 0., 0., 1.], [0., 0., 1., 1.]]);
        assert!(spread(&red_and_blue).unwrap() >= COLOURFUL);
    }

    #[test]
    fn one_colour_has_its_mean_colour() {
        let (mean, distance) = solid([0.8, 0.1, 0.2], 9).colour().expect("a colour");
        assert!(
            mean.iter()
                .zip([0.8, 0.1, 0.2])
                .all(|(a, b)| (a - b).abs() < 1e-5)
        );
        assert!(distance < 1e-5);
    }

    #[test]
    fn the_threshold_is_a_mean_distance_of_0_055() {
        assert!(spread(&greys(0.03)).unwrap() < COLOURFUL);
        assert!(spread(&greys(0.035)).unwrap() >= COLOURFUL);
    }

    #[test]
    fn an_icon_with_no_opaque_pixel_has_no_colour() {
        assert_eq!(icon(vec![[1., 0., 0., 0.]; 6]).colour(), None);
        assert_eq!(icon(vec![[1., 0., 0., 0.97]; 6]).colour(), None);
    }

    #[test]
    fn pixels_under_0_975_alpha_do_not_count() {
        let faint = icon(vec![[1., 0., 0., 1.], [1., 0., 0., 1.], [0., 0., 1., 0.97]]);
        assert!(spread(&faint).unwrap() < COLOURFUL);
        let solid_enough = icon(vec![[1., 0., 0., 1.], [1., 0., 0., 1.], [0., 0., 1., 0.98]]);
        assert!(spread(&solid_enough).unwrap() >= COLOURFUL);
    }

    #[test]
    fn a_big_icon_is_judged_at_32_px() {
        let big = Icon {
            width: 128,
            height: 64,
            pixels: vec![[0.2, 0.4, 0.6, 1.]; 128 * 64],
        };
        let fitted = big.fitted();
        assert_eq!((fitted.width, fitted.height), (32, 16));
        assert!(
            fitted
                .pixels
                .iter()
                .all(|p| (p[0] - 0.2).abs() < 1e-4 && (p[3] - 1.).abs() < 1e-4)
        );
    }

    #[test]
    fn shrinking_keeps_the_colour_of_pixels_beside_transparent_ones() {
        let mut pixels = vec![[1., 0., 0., 1.]; 32 * 64];
        pixels.extend(vec![[0., 0., 0., 0.]; 32 * 64]);
        let halved = Icon {
            width: 64,
            height: 64,
            pixels,
        }
        .fitted();
        let [r, _, _, a] = halved.pixels[0];
        assert!((r - 1.).abs() < 1e-4 && (a - 1.).abs() < 1e-4);
        let [r, _, _, a] = halved.pixels[halved.pixels.len() - 1];
        assert!(r == 0. && a == 0.);
    }

    #[test]
    fn a_dark_icon_is_faint_on_a_dark_sidebar_and_a_light_one_on_a_light_sidebar() {
        assert!(faint([0., 0., 0.], Tone::Dark));
        assert!(faint([0.1, 0.1, 0.25], Tone::Dark));
        assert!(!faint([0.5, 0.5, 0.5], Tone::Dark));
        assert!(!faint([0., 0., 0.], Tone::Light));
        assert!(faint([1., 1., 1.], Tone::Light));
        assert!(faint([0.8, 0.8, 0.8], Tone::Light));
        assert!(!faint([0.4, 0.4, 0.4], Tone::Light));
    }
}
