use std::{cell::RefCell, collections::HashMap, sync::Arc};

use gpui::{AnyElement, App, Image, ImageId, IntoElement, RenderImage, div, img, prelude::*, px};
use image::{Frame, RgbaImage};

use super::{
    SECONDARY, Shell,
    swap::{NONE, Swapped, UNDO},
};
use crate::{
    palette::Palette,
    tokens::shell::{RETURN_GLYPH, RETURN_NOTCH, RETURN_OUT},
};

#[derive(Clone)]
pub(super) enum Source {
    Encoded(Arc<Image>),
    Decoded(Arc<RenderImage>),
}

impl Source {
    pub(super) fn img(&self) -> gpui::Img {
        match self {
            Source::Encoded(image) => img(image.clone()),
            Source::Decoded(image) => img(image.clone()),
        }
    }
}

pub(super) struct Bitmap {
    pub(super) source: Source,
    pub(super) drawn: f32,
}

impl Shell {
    pub(super) fn with_return_mark(
        &self,
        palette: &Palette,
        tab: u64,
        side: f32,
        bitmap: Option<Bitmap>,
        icon: impl Fn() -> AnyElement,
        cx: &App,
    ) -> AnyElement {
        let away = self.page(tab).away_from_pinned_url;
        let what = Swapped::Away(tab);
        let open = match self.swaps.toward(what, UNDO, self.clock.now()) {
            Some(way) => crate::motion::scale(way, cx),
            None if away => 1.,
            None => return icon(),
        };
        let middle = side + RETURN_OUT - RETURN_NOTCH / 2.;
        let glyph = self.swaps.glyph(
            what,
            if away { UNDO } else { NONE },
            RETURN_GLYPH,
            palette.text(SECONDARY),
            cx,
        );
        let radius = RETURN_NOTCH / 2. * open;
        let at_rest = bitmap
            .filter(|_| open == 1.)
            .and_then(|bitmap| Some((cut_out(&bitmap, side, middle, radius, cx)?, bitmap.drawn)));
        let frame = div().relative().flex_none().size(px(side));
        let frame = match at_rest {
            Some((cut, drawn)) => frame
                .flex()
                .items_center()
                .justify_center()
                .child(img(cut).size(px(drawn))),
            None => frame.children(notched(
                side,
                middle,
                radius,
                f32::from(self.hairline()),
                &icon,
            )),
        };
        frame
            .child(
                div()
                    .absolute()
                    .left(px(middle - RETURN_NOTCH / 2.))
                    .top(px(middle - RETURN_NOTCH / 2.))
                    .size(px(RETURN_NOTCH))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(glyph),
            )
            .into_any_element()
    }
}

fn notched(
    side: f32,
    middle: f32,
    radius: f32,
    pixel: f32,
    icon: &dyn Fn() -> AnyElement,
) -> Vec<AnyElement> {
    let part = |top: f32, width: f32, height: f32| {
        div()
            .absolute()
            .left_0()
            .top(px(top))
            .w(px(width))
            .h(px(height))
            .overflow_hidden()
            .child(
                div()
                    .absolute()
                    .left_0()
                    .top(px(-top))
                    .size(px(side))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon()),
            )
            .into_any_element()
    };
    strips(side, middle, radius, pixel)
        .into_iter()
        .map(|(top, width, height)| part(top, width, height))
        .collect()
}

fn strips(side: f32, middle: f32, radius: f32, pixel: f32) -> Vec<(f32, f32, f32)> {
    if radius <= 0. {
        return vec![(0., side, side)];
    }
    let start = (((middle - radius) / pixel).floor() * pixel).clamp(0., side);
    let mut rects = vec![(0., side, start)];
    let mut top = start;
    while top < side {
        let bottom = (top + pixel).min(side);
        let nearest = middle.clamp(top, bottom) - middle;
        let reach = (radius * radius - nearest * nearest).max(0.).sqrt();
        rects.push((top, (middle - reach).clamp(0., side), bottom - top));
        top = bottom;
    }
    rects
}

#[derive(Clone, PartialEq, Eq, Hash)]
enum Key {
    Encoded(u64),
    Decoded(ImageId),
}

fn cut_out(
    bitmap: &Bitmap,
    side: f32,
    middle: f32,
    radius: f32,
    cx: &App,
) -> Option<Arc<RenderImage>> {
    const CUT_COPIES: usize = 512;
    thread_local! {
        static MADE: RefCell<HashMap<(Key, [u32; 4]), Option<Arc<RenderImage>>>> =
            RefCell::default();
    }
    let key = match &bitmap.source {
        Source::Encoded(image) => Key::Encoded(image.id),
        Source::Decoded(image) => Key::Decoded(image.id),
    };
    let shape = [side, bitmap.drawn, middle, radius].map(f32::to_bits);
    MADE.with_borrow_mut(|made| {
        if made.len() >= CUT_COPIES {
            made.clear();
        }
        made.entry((key, shape))
            .or_insert_with(|| {
                let image = match &bitmap.source {
                    Source::Encoded(image) => image.to_image_data(cx.svg_renderer()).ok()?,
                    Source::Decoded(image) => image.clone(),
                };
                let size = image.size(0);
                let (width, height) = (size.width.0 as u32, size.height.0 as u32);
                let mut data = image.as_bytes(0)?.to_vec();
                cut(
                    &mut data,
                    (width, height),
                    bitmap.drawn,
                    side,
                    middle,
                    radius,
                );
                let frame = Frame::new(RgbaImage::from_raw(width, height, data)?);
                Some(Arc::new(RenderImage::new(vec![frame])))
            })
            .clone()
    })
}

fn cut(
    data: &mut [u8],
    (width, height): (u32, u32),
    drawn: f32,
    side: f32,
    middle: f32,
    radius: f32,
) {
    let pixel = (drawn / width as f32).min(drawn / height as f32);
    let left = (side - width as f32 * pixel) / 2.;
    let top = (side - height as f32 * pixel) / 2.;
    for (index, bgra) in data.chunks_exact_mut(4).enumerate() {
        let (i, j) = (index as u32 % width, index as u32 / width);
        let x = left + (i as f32 + 0.5) * pixel;
        let y = top + (j as f32 + 0.5) * pixel;
        let off = (x - middle).hypot(y - middle) - radius;
        let cover = (off / pixel + 0.5).clamp(0., 1.);
        bgra[3] = (bgra[3] as f32 * cover).round() as u8;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_notch_leaves_out_the_disc_and_nothing_else() {
        let (side, middle, radius) = (18., 15.5, 5.5);
        for scale in [1., 2.] {
            let pixel = 1. / scale;
            let rects = strips(side, middle, radius, pixel);
            let mut top = 0.;
            for &(y, _, height) in &rects {
                assert_eq!(y, top, "the strips meet");
                assert_eq!(
                    y * scale,
                    (y * scale).round(),
                    "a strip starts on a device pixel"
                );
                assert!(height >= pixel, "a strip is at least a device pixel tall");
                top += height;
            }
            assert_eq!(top, side, "the strips reach the bottom");
            let inside = |x: f32, y: f32| {
                rects
                    .iter()
                    .any(|&(ry, w, h)| y >= ry && y < ry + h && x < w)
            };
            let across = (side * scale) as usize;
            for i in 0..across {
                for j in 0..across {
                    let (x, y) = ((i as f32 + 0.5) * pixel, (j as f32 + 0.5) * pixel);
                    let off = (x - middle).hypot(y - middle) - radius;
                    if off.abs() >= pixel {
                        assert_eq!(inside(x, y), off >= 0., "at {x}, {y}, {scale}x");
                    }
                }
            }
            assert_eq!(
                strips(side, middle, 0., pixel),
                [(0., side, side)],
                "a closed notch cuts nothing"
            );
        }
    }

    #[test]
    fn the_cut_clears_the_disc_and_nothing_else() {
        let (side, drawn, middle, radius) = (18., 16., 15.5, 5.5);
        for (width, height) in [(32, 32), (48, 24)] {
            let mut data = vec![255u8; (width * height * 4) as usize];
            cut(&mut data, (width, height), drawn, side, middle, radius);
            let pixel = (drawn / width as f32).min(drawn / height as f32);
            let (left, top) = (
                (side - width as f32 * pixel) / 2.,
                (side - height as f32 * pixel) / 2.,
            );
            let mut cleared = 0;
            for j in 0..height {
                for i in 0..width {
                    let alpha = data[((j * width + i) * 4 + 3) as usize];
                    let (x, y) = (
                        left + (i as f32 + 0.5) * pixel,
                        top + (j as f32 + 0.5) * pixel,
                    );
                    let off = (x - middle).hypot(y - middle) - radius;
                    if off <= -pixel {
                        assert_eq!(alpha, 0, "inside at {i}, {j} of {width}x{height}");
                        cleared += 1;
                    } else if off >= pixel {
                        assert_eq!(alpha, 255, "outside at {i}, {j} of {width}x{height}");
                    }
                    let colour = &data[((j * width + i) * 4) as usize..][..3];
                    assert_eq!(colour, [255; 3], "the colour is kept");
                }
            }
            assert!(cleared > 0, "{width}x{height} has a notch");
        }
    }

    #[gpui::test]
    fn a_cut_copy_is_made_once(cx: &mut gpui::TestAppContext) {
        let pixels = RgbaImage::from_pixel(32, 32, image::Rgba([255, 0, 0, 255]));
        let image = Arc::new(RenderImage::new(vec![Frame::new(pixels)]));
        let bitmap = Bitmap {
            source: Source::Decoded(image),
            drawn: 16.,
        };
        cx.update(|cx| {
            let first = cut_out(&bitmap, 18., 15.5, 5.5, cx).expect("decoded");
            let again = cut_out(&bitmap, 18., 15.5, 5.5, cx).expect("decoded");
            assert!(Arc::ptr_eq(&first, &again));
            let other = cut_out(&bitmap, 14., 11.5, 5.5, cx).expect("decoded");
            assert!(!Arc::ptr_eq(&first, &other), "another size is another copy");
        });
    }
}
