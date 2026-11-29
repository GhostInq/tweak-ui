//! Fork: `Backdrop` primitives, CSS `backdrop-filter`. What the target holds under one is halved until the blur
//! is a few texels wide, blurred both ways, then laid back within its corners, saturated.

use super::{build_pipeline_state, new_command_encoder_for_texture, pipeline_descriptor};
use anyhow::{Context as _, Result};
use gpui::{Backdrop, Bounds, Corners, DevicePixels, NoseShape, Point, ScaledPixels, Size, point, size};
use objc2::{rc::Retained, runtime::ProtocolObject};
use objc2_metal::{
    MTLBuffer, MTLClearColor, MTLCommandBuffer, MTLCommandEncoder, MTLDevice, MTLLibrary, MTLPixelFormat,
    MTLPrimitiveType, MTLRenderCommandEncoder, MTLRenderPipelineState, MTLStorageMode,
    MTLTexture, MTLTextureDescriptor, MTLTextureUsage,
};
use std::{mem, ptr};

/// One pass's parameters; `shaders.metal` reads them through cbindgen.
#[repr(C)]
pub struct BackdropPass {
    pub target_size: Size<f32>,
    pub target: Bounds<f32>,
    pub source_size: Size<f32>,
    /// What `target` shows, in texels.
    pub source: Bounds<f32>,
    /// Taps stay inside: past it lie other pixels.
    pub clamp: Bounds<f32>,
    /// A blur's direction and standard deviation, texels.
    pub step: Point<f32>,
    pub sigma: f32,
    /// The composite's shape, saturation (CSS `saturate()`), liquid edge, px, and opacity.
    pub bounds: Bounds<ScaledPixels>,
    pub corner_radii: Corners<ScaledPixels>,
    pub nose: NoseShape,
    pub saturation: f32,
    pub refraction: f32,
    pub rim: f32,
    pub rim_width: f32,
    pub opacity: f32,
}

/// The blur's deviation in texels where halving stops: few taps, and an upscale with no visible steps.
const MAX_SIGMA: f32 = 8.;
const MAX_LEVELS: i32 = 6;

type Texture = Retained<ProtocolObject<dyn MTLTexture>>;
type Pipeline = Retained<ProtocolObject<dyn MTLRenderPipelineState>>;
type Encoder = Retained<ProtocolObject<dyn MTLRenderCommandEncoder>>;

pub(super) struct Backdrops {
    downsample: Pipeline,
    blur: Pipeline,
    composite: Pipeline,
    /// Half the viewport each, taking turns; made by the first backdrop, remade on a resize.
    scratch: Option<[Texture; 2]>,
}

impl Backdrops {
    pub(super) fn new(device: &ProtocolObject<dyn MTLDevice>, library: &ProtocolObject<dyn MTLLibrary>) -> Result<Self> {
        Ok(Self {
            downsample: copy_pipeline(device, library, "backdrop_downsample_fragment")?,
            blur: copy_pipeline(device, library, "backdrop_blur_fragment")?,
            composite: build_pipeline_state(
                device,
                library,
                "backdrop_composite",
                "backdrop_pass_vertex",
                "backdrop_composite_fragment",
                MTLPixelFormat::BGRA8Unorm,
            )?,
            scratch: None,
        })
    }

    /// Draws `backdrop` into `target`, whose encoder the caller ended; returns the encoder to go on with.
    pub(super) fn draw(
        &mut self,
        backdrop: &Backdrop,
        device: &ProtocolObject<dyn MTLDevice>,
        unit_vertices: &ProtocolObject<dyn MTLBuffer>,
        command_buffer: &ProtocolObject<dyn MTLCommandBuffer>,
        target: &ProtocolObject<dyn MTLTexture>,
        viewport_size: Size<DevicePixels>,
    ) -> Result<Encoder> {
        let viewport = size(viewport_size.width.0 as f32, viewport_size.height.0 as f32);
        let shown = to_f32(backdrop.bounds.intersect(&backdrop.content_mask.bounds));
        let sigma = backdrop.blur_radius.0.max(0.);
        // Whole pixels, so every level's texels stay aligned. As CSS, a plain backdrop reads only its own box, so
        // neighbours drawn before never bleed into its blur; a liquid edge bends in what lies beyond it.
        let read = if backdrop.refraction.0 > 0. { backdrop.reach } else { backdrop.bounds };
        let region = to_f32(read).intersect(&Bounds::new(point(0., 0.), viewport));
        if shown.size.width <= 0. || shown.size.height <= 0. || region.size.width <= 0. || region.size.height <= 0. {
            return new_command_encoder_for_texture(command_buffer, target, viewport_size, None);
        }
        let [even, odd] = self.scratch(device, viewport_size)?.clone();

        let mut levels = 1;
        while sigma / 2f32.powi(levels) > MAX_SIGMA && levels < MAX_LEVELS {
            levels += 1;
        }
        let (mut source, mut source_rect): (&ProtocolObject<dyn MTLTexture>, _) = (target, region);
        let mut rect = Bounds::new(point(0., 0.), region.size);
        for level in 1..=levels {
            let into = if level % 2 == 1 { &even } else { &odd };
            rect.size = size((rect.size.width / 2.).ceil(), (rect.size.height / 2.).ceil());
            let read = Bounds::new(source_rect.origin, rect.size * 2.);
            let pass = plain_pass(into, rect, source, read, source_rect);
            draw_pass(command_buffer, &self.downsample, into, source, &pass, unit_vertices)?;
            (source, source_rect) = (&**into, rect);
        }
        let (blurred, spare) = if levels % 2 == 1 { (&even, &odd) } else { (&odd, &even) };
        let scale = 2f32.powi(levels);
        for (from, into, step) in [(blurred, spare, point(1., 0.)), (spare, blurred, point(0., 1.))] {
            let pass = BackdropPass { step, sigma: sigma / scale, ..plain_pass(into, rect, from, rect, rect) };
            draw_pass(command_buffer, &self.blur, into, from, &pass, unit_vertices)?;
        }

        let encoder = new_command_encoder_for_texture(command_buffer, target, viewport_size, None)?;
        let source = Bounds::new((shown.origin - region.origin) / scale, shown.size * (1. / scale));
        let pass = BackdropPass {
            bounds: backdrop.bounds,
            corner_radii: backdrop.corner_radii,
            nose: backdrop.nose,
            saturation: backdrop.saturation,
            refraction: backdrop.refraction.0,
            rim: backdrop.rim,
            rim_width: backdrop.rim_width.0,
            opacity: backdrop.opacity,
            ..plain_pass(target, shown, blurred, source, rect)
        };
        encode(&encoder, &self.composite, blurred, &pass, unit_vertices);
        Ok(encoder)
    }

    fn scratch(&mut self, device: &ProtocolObject<dyn MTLDevice>, viewport: Size<DevicePixels>) -> Result<&[Texture; 2]> {
        let (width, height) = ((viewport.width.0 as usize).div_ceil(2), (viewport.height.0 as usize).div_ceil(2));
        if self.scratch.as_ref().is_none_or(|[texture, _]| texture.width() != width || texture.height() != height) {
            let descriptor = MTLTextureDescriptor::new();
            // SAFETY: The viewport is not empty, so both dimensions are positive; this creates a 2D texture.
            unsafe {
                descriptor.setWidth(width);
                descriptor.setHeight(height);
            }
            descriptor.setPixelFormat(MTLPixelFormat::BGRA8Unorm);
            descriptor.setStorageMode(MTLStorageMode::Private);
            descriptor.setUsage(MTLTextureUsage::RenderTarget | MTLTextureUsage::ShaderRead);
            let texture = || device.newTextureWithDescriptor(&descriptor).context("allocating a backdrop texture");
            self.scratch = Some([texture()?, texture()?]);
        }
        Ok(self.scratch.as_ref().expect("made above"))
    }
}

fn plain_pass(
    target: &ProtocolObject<dyn MTLTexture>,
    rect: Bounds<f32>,
    source: &ProtocolObject<dyn MTLTexture>,
    source_rect: Bounds<f32>,
    clamp: Bounds<f32>,
) -> BackdropPass {
    BackdropPass {
        target_size: texture_size(target),
        target: rect,
        source_size: texture_size(source),
        source: source_rect,
        clamp,
        step: point(0., 0.),
        sigma: 0.,
        bounds: Bounds::default(),
        corner_radii: Corners::default(),
        nose: NoseShape::default(),
        saturation: 1.,
        refraction: 0.,
        rim: 0.,
        rim_width: 0.,
        opacity: 1.,
    }
}

fn draw_pass(
    command_buffer: &ProtocolObject<dyn MTLCommandBuffer>,
    pipeline: &ProtocolObject<dyn MTLRenderPipelineState>,
    into: &ProtocolObject<dyn MTLTexture>,
    source: &ProtocolObject<dyn MTLTexture>,
    pass: &BackdropPass,
    unit_vertices: &ProtocolObject<dyn MTLBuffer>,
) -> Result<()> {
    let target_size = size((into.width() as i32).into(), (into.height() as i32).into());
    // A clear, not a load: on a tiled GPU it reads nothing, and no pass reads past what it drew.
    let clear = MTLClearColor { red: 0., green: 0., blue: 0., alpha: 0. };
    let encoder = new_command_encoder_for_texture(command_buffer, into, target_size, Some(clear))?;
    encode(&encoder, pipeline, source, pass, unit_vertices);
    encoder.endEncoding();
    Ok(())
}

fn encode(
    encoder: &ProtocolObject<dyn MTLRenderCommandEncoder>,
    pipeline: &ProtocolObject<dyn MTLRenderPipelineState>,
    source: &ProtocolObject<dyn MTLTexture>,
    pass: &BackdropPass,
    unit_vertices: &ProtocolObject<dyn MTLBuffer>,
) {
    encoder.setRenderPipelineState(pipeline);
    // SAFETY: The six unit vertices and the pass match the shaders' slots; Metal copies the pass's bytes.
    unsafe {
        encoder.setVertexBuffer_offset_atIndex(Some(unit_vertices), 0, 0);
        encoder.setVertexBytes_length_atIndex(ptr::NonNull::from(pass).cast(), mem::size_of::<BackdropPass>(), 1);
        encoder.setFragmentBytes_length_atIndex(ptr::NonNull::from(pass).cast(), mem::size_of::<BackdropPass>(), 1);
        encoder.setFragmentTexture_atIndex(Some(source), 0);
        encoder.drawPrimitives_vertexStart_vertexCount(MTLPrimitiveType::Triangle, 0, 6);
    }
}

/// A pass that replaces what it draws: no blending, so a texel's alpha is kept as read.
fn copy_pipeline(
    device: &ProtocolObject<dyn MTLDevice>,
    library: &ProtocolObject<dyn MTLLibrary>,
    fragment: &str,
) -> Result<Pipeline> {
    let descriptor = pipeline_descriptor(library, fragment, "backdrop_pass_vertex", fragment, MTLPixelFormat::BGRA8Unorm)?;
    device.newRenderPipelineStateWithDescriptor_error(&descriptor).with_context(|| format!("creating the {fragment} pipeline"))
}

fn texture_size(texture: &ProtocolObject<dyn MTLTexture>) -> Size<f32> {
    size(texture.width() as f32, texture.height() as f32)
}

fn to_f32(bounds: Bounds<ScaledPixels>) -> Bounds<f32> {
    Bounds::new(point(bounds.origin.x.0, bounds.origin.y.0), size(bounds.size.width.0, bounds.size.height.0))
}
