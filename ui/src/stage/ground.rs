//! The theme's own stage: its color, the accent's soft blobs and a dot or line pattern.

use std::sync::Arc;

use gpui_kit::{Bounds, Corners, Edges, ElementId, Hsla, Pixels, RenderImage, Rgba, Size, Window, fill, point, px, size};
use image::{Frame, RgbaImage};

use crate::{self as kit, Pattern, StageLook};

/// The look over `bounds`; keeps its picture under `id`.
pub(super) fn paint(id: ElementId, look: &Arc<StageLook<Hsla>>, bounds: Bounds<Pixels>, window: &mut Window) {
    paint_ground(id, look, bounds, window);
    // One layer orders the whole pattern at once; a pattern quad over the window would shade every pixel.
    window.paint_layer(|window| match look.pattern {
        Some(Pattern::Dots { step, color }) => {
            let mut y = bounds.top() + px(step / 2. - 1.);
            while y < bounds.bottom() {
                let mut x = bounds.left() + px(step / 2. - 1.);
                while x < bounds.right() {
                    window.paint_quad(fill(Bounds::new(point(x, y), size(px(2.), px(2.))), color).corner_radii(px(1.)));
                    x += px(step);
                }
                y += px(step);
            }
        }
        Some(Pattern::Grid { step, color }) => paint_grid(window, bounds, step, color),
        None => {}
    });
}

/// A 1 px line every `step` px over `bounds`: GPUI has no repeating backgrounds.
pub(crate) fn paint_grid(window: &mut Window, bounds: Bounds<Pixels>, step: f32, color: Hsla) {
    let mut x = bounds.left() + px(step - 1.);
    while x < bounds.right() {
        window.paint_quad(fill(Bounds::new(point(x, bounds.top()), size(px(1.), bounds.size.height)), color));
        x += px(step);
    }
    let mut y = bounds.top() + px(step - 1.);
    while y < bounds.bottom() {
        window.paint_quad(fill(Bounds::new(point(bounds.left(), y), size(bounds.size.width, px(1.))), color));
        y += px(step);
    }
}

/// Takes the picture under `id` out of the atlas: the stage shows media.
pub(super) fn release(id: ElementId, window: &mut Window) {
    window.with_global_id(id, |id, window| {
        window.with_element_state(id, |ground: Option<Option<Ground>>, window| {
            if let Some(stale) = ground.flatten() {
                let _ = window.drop_image(stale.image);
            }
            ((), None::<Ground>)
        })
    })
}

/// The base and its blobs as one coarse picture, drawn again only for a new look or size: a blob as a blurred shadow
/// costs the GPU its whole area every frame.
struct Ground {
    look: Arc<StageLook<Hsla>>,
    size: Size<Pixels>,
    cell: Size<Pixels>,
    image: Arc<RenderImage>,
}

fn paint_ground(id: ElementId, look: &Arc<StageLook<Hsla>>, bounds: Bounds<Pixels>, window: &mut Window) {
    let drawn = window.with_global_id(id, |id, window| {
        window.with_element_state(id, |ground: Option<Option<Ground>>, window| {
            let ground = match ground.flatten() {
                Some(ground) if Arc::ptr_eq(&ground.look, look) && ground.size == bounds.size => Some(ground),
                stale => {
                    // An image left in the atlas stays there until the window closes.
                    if let Some(stale) = stale {
                        let _ = window.drop_image(stale.image);
                    }
                    (!look.blobs.is_empty()).then(|| {
                        let (cell, image) = picture(look, bounds.size);
                        Ground { look: look.clone(), size: bounds.size, cell, image }
                    })
                }
            };
            (ground.as_ref().map(|ground| (ground.cell, ground.image.clone())), ground)
        })
    });
    let Some((cell, image)) = drawn else {
        return window.paint_quad(fill(bounds, look.base));
    };
    // Its outer texels lie outside `bounds`: filtering at the window's edge reads them, not the atlas's neighbors.
    let (x, y) = (cell.width, cell.height);
    let image_bounds = bounds.extend(Edges { top: y, right: x, bottom: y, left: x });
    if window.paint_image(bounds, image_bounds, Corners::default(), image, 0, false).is_err() {
        window.paint_quad(fill(bounds, look.base));
    }
}

/// The picture of `look` over `area`, a texel per cell and a texel beyond each edge, as BGRA like GPUI's images.
fn picture(look: &StageLook<Hsla>, area: Size<Pixels>) -> (Size<Pixels>, Arc<RenderImage>) {
    let (w, h) = (area.width.as_f32(), area.height.as_f32());
    let blobs: Vec<Blob> = look.blobs.iter().map(|blob| Blob::new(blob, w, h)).collect();
    // Linear filtering between texels a sixth of the narrowest blur apart stays within a level of 8-bit color.
    let pitch = blobs.iter().map(|blob| blob.sigma).fold(f32::INFINITY, f32::min) / 6.;
    let (cols, rows) = ((w / pitch).ceil().max(1.), (h / pitch).ceil().max(1.));
    let cell = (w / cols, h / rows);
    let Rgba { r, g, b, .. } = look.base.into();
    let texels = RgbaImage::from_fn(cols as u32 + 2, rows as u32 + 2, |col, row| {
        let at = ((col as f32 - 0.5) * cell.0, (row as f32 - 0.5) * cell.1);
        let [r, g, b] = blobs.iter().fold([r, g, b], |under, blob| blob.over(under, at));
        let byte = |v: f32| (v * 255.).round() as u8;
        image::Rgba([byte(b), byte(g), byte(r), 255])
    });
    (size(px(cell.0), px(cell.1)), Arc::new(RenderImage::new([Frame::new(texels)])))
}

/// A blob as the shadow of an ellipse at 0.8 of its radii, blurred by 0.4 of the smaller: a blur wider than its core
/// spreads the color too thin to see.
struct Blob {
    center: (f32, f32),
    half: (f32, f32),
    corner: f32,
    sigma: f32,
    color: Rgba,
}

impl Blob {
    fn new(blob: &kit::Blob<Hsla>, w: f32, h: f32) -> Self {
        let (rx, ry) = (blob.radii.0 * w, blob.radii.1 * h);
        let half = (rx * 0.4, ry * 0.4);
        let center = (blob.at.0 * w, blob.at.1 * h);
        Self { center, half, corner: half.0.min(half.1), sigma: rx.min(ry) * 0.4, color: blob.color.into() }
    }

    fn over(&self, [r, g, b]: [f32; 3], at: (f32, f32)) -> [f32; 3] {
        let a = self.color.a * self.coverage((at.0 - self.center.0, at.1 - self.center.1));
        let mix = |under: f32, over: f32| under + (over - under) * a;
        [mix(r, self.color.r), mix(g, self.color.g), mix(b, self.color.b)]
    }

    /// The shadow shader's coverage (`shadow_fragment`), the same 4 samples, at `p` from the center.
    fn coverage(&self, (x, y): (f32, f32)) -> f32 {
        let (half, sigma) = (self.half, self.sigma);
        if x.abs() > half.0 + 3. * sigma || y.abs() > half.1 + 3. * sigma {
            return 0.;
        }
        let (start, end) = ((-3. * sigma).max(y - half.1).min(y + half.1), (3. * sigma).max(y - half.1).min(y + half.1));
        let step = (end - start) / 4.;
        (0..4)
            .map(|i| {
                let s = start + step * (i as f32 + 0.5);
                self.along_x(x, y - s) * gaussian(s, sigma) * step
            })
            .sum()
    }

    fn along_x(&self, x: f32, y: f32) -> f32 {
        let (half, corner) = (self.half, self.corner);
        let delta = (half.1 - corner - y.abs()).min(0.);
        let curved = half.0 - corner + (corner * corner - delta * delta).max(0.).sqrt();
        let k = 0.5f32.sqrt() / self.sigma;
        0.5 * (erf((x + curved) * k) - erf((x - curved) * k))
    }
}

fn gaussian(x: f32, sigma: f32) -> f32 {
    (-(x * x) / (2. * sigma * sigma)).exp() / ((2. * std::f32::consts::PI).sqrt() * sigma)
}

/// The shader's approximation.
fn erf(x: f32) -> f32 {
    let a = x.abs();
    let r = 1. + (0.278393 + (0.230389 + (0.000972 + 0.078108 * a) * a) * a) * a;
    let r2 = r * r;
    x.signum() * (1. - 1. / (r2 * r2))
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc, sync::Arc};

    use gpui_kit::{Context, ElementId, IntoElement, Render, RenderImage, Styled, Window, canvas};
    use tweak_theme::{Knobs, Motion, Stage, Surface};

    use super::*;
    use crate::{testing, tokens};

    struct GroundView(Rc<RefCell<Option<Arc<RenderImage>>>>);

    impl Render for GroundView {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let look = tokens(cx).stage.clone();
            let seen = self.0.clone();
            canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    let id = ElementId::from("ground");
                    paint(id.clone(), &look, bounds, window);
                    *seen.borrow_mut() = window.with_global_id(id, |id, window| {
                        window.with_element_state(id, |ground: Option<Option<Ground>>, _| {
                            let ground = ground.flatten();
                            let image = ground.as_ref().map(|g| g.image.clone());
                            (image, ground)
                        })
                    });
                },
            )
            .size_full()
        }
    }

    #[test]
    fn ground_keeps_its_image_across_non_stage_edits() {
        let mut cx = testing::app();
        let seen = Rc::new(RefCell::new(None));
        let slot = seen.clone();
        let window = testing::window_of(&mut cx, move |_| GroundView(slot));
        testing::draw(&mut cx, window);
        let first = seen.borrow().clone().expect("Clean stage produces a ground image");

        cx.update(|cx| testing::set_knobs(cx, Knobs { motion: Motion::None, surface: Surface::Glass, radius: 4., ..Knobs::default() }));
        testing::draw(&mut cx, window);
        let second = seen.borrow().clone().unwrap();
        assert!(Arc::ptr_eq(&first, &second), "non-stage edits must keep the atlas image");

        cx.update(|cx| testing::set_knobs(cx, Knobs { stage: Stage::Noisy, ..Knobs::default() }));
        testing::draw(&mut cx, window);
        let third = seen.borrow().clone().unwrap();
        assert!(!Arc::ptr_eq(&second, &third), "stage edit must rebuild the ground image");
    }
}
