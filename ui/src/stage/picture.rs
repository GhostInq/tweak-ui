//! An image stage: the file decoded, scaled and blurred once, off the UI thread, into one texture.

use std::{path::Path, sync::Arc};

use gpui_kit::RenderImage;
use image::{DynamicImage, Frame, ImageDecoder, ImageReader, RgbImage, RgbaImage, imageops};
use tweak_theme::{Oklch, accent_of};

pub(super) struct Picture {
    pub image: Arc<RenderImage>,
    pub size: (u32, u32),
    /// The device area it was made to cover.
    made_for: (f32, f32),
}

impl Picture {
    /// A window grown well past the area reads the file again.
    pub(super) fn serves(&self, area: (f32, f32)) -> bool {
        area.0 <= self.made_for.0 * 1.25 && area.1 <= self.made_for.1 * 1.25
    }
}

/// `path` scaled to cover `area` at a texel of a quarter of `blur`, then blurred: the blur hides the coarse texels.
/// Device px both. With the accent its pixels suggest when `pick`.
pub(super) fn make(path: &Path, blur: f32, area: (f32, f32), pick: bool) -> Result<(Picture, Option<Option<Oklch>>), String> {
    let reader = ImageReader::open(path).and_then(|reader| reader.with_guessed_format()).map_err(|e| e.to_string())?;
    let mut decoder = reader.into_decoder().map_err(|e| e.to_string())?;
    let orientation = decoder.orientation().map_err(|e| e.to_string())?;
    let mut source = DynamicImage::from_decoder(decoder).map_err(|e| e.to_string())?;
    source.apply_orientation(orientation);
    // Transparent pixels are black under the dim, whatever color they hide.
    let source = match source.color().has_alpha() {
        true => {
            let rgba = source.into_rgba8();
            RgbImage::from_fn(rgba.width(), rgba.height(), |x, y| {
                let [r, g, b, a] = rgba.get_pixel(x, y).0;
                image::Rgb([r, g, b].map(|v| (v as u16 * a as u16 / 255) as u8))
            })
        }
        false => source.into_rgb8(),
    };
    let (w, h) = source.dimensions();
    let scale = (area.0 / w as f32).max(area.1 / h as f32).min(1.);
    let texel = (blur / 4.).max(1.);
    let side = |v: u32| ((v as f32 * scale / texel).round() as u32).max(1);
    let mut small = imageops::thumbnail(&source, side(w), side(h));
    if blur / texel >= 0.5 {
        small = imageops::fast_blur(&small, blur / texel);
    }
    let bgra = RgbaImage::from_fn(small.width(), small.height(), |x, y| {
        let [r, g, b] = small.get_pixel(x, y).0;
        image::Rgba([b, g, r, 255])
    });
    let accent = pick.then(|| accent_of(&imageops::thumbnail(&source, 64, 64).pixels().map(|pixel| pixel.0).collect::<Vec<_>>()));
    let size = bgra.dimensions();
    Ok((Picture { image: Arc::new(RenderImage::new([Frame::new(bgra)])), size, made_for: area }, accent))
}
