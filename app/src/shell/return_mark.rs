use std::sync::Arc;

use gpui::{Image, RenderImage, img};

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
