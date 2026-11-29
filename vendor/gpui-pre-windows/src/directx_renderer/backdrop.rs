//! `Backdrop` primitives, CSS `backdrop-filter`, as `gpui-pre-apple`'s `metal_renderer/backdrop.rs` draws them. The
//! target cannot be sampled, so what lies under one is copied into the paths' intermediate texture first, halved
//! until the blur is a few texels wide, blurred both ways, then laid back within its outline, saturated.

use super::*;

/// One pass's parameters; `shaders.hlsl` reads them as a structured buffer.
#[derive(Clone, Copy, Default)]
#[repr(C)]
struct BackdropPass {
    target_size: Size<f32>,
    target: Bounds<f32>,
    source_size: Size<f32>,
    /// What `target` shows, in texels.
    source: Bounds<f32>,
    /// Taps stay inside: past it lie other pixels.
    clamp: Bounds<f32>,
    /// A blur's direction and standard deviation, texels.
    step: Point<f32>,
    sigma: f32,
    /// The composite's outline, saturation (CSS `saturate()`), liquid edge, px, and opacity.
    bounds: Bounds<ScaledPixels>,
    corner_radii: Corners<ScaledPixels>,
    nose: NoseShape,
    saturation: f32,
    refraction: f32,
    rim: f32,
    rim_width: f32,
    opacity: f32,
}

/// The blur's deviation in texels where halving stops: few taps, and an upscale with no visible steps.
const MAX_SIGMA: f32 = 8.;
const MAX_LEVELS: i32 = 6;
/// Fork: the deviation left past the last level is capped: its float weights stay Gaussian and its taps few.
const MAX_PASS_SIGMA: f32 = 2. * MAX_SIGMA;

pub(super) struct Backdrops {
    downsample: Shaders,
    blur: Shaders,
    composite: Shaders,
    /// Replaces what a pass draws, so a texel's alpha is kept as read.
    copy: ID3D11BlendState,
    blend: ID3D11BlendState,
    /// The passes bind no depth buffer.
    no_depth: ID3D11DepthStencilState,
    /// What lies under a backdrop, copied out of the target, which cannot be sampled.
    grab: Option<Scratch>,
    pass: ID3D11Buffer,
    pass_view: Option<ID3D11ShaderResourceView>,
    /// Half the viewport each, taking turns; made by the first backdrop, remade on a resize.
    scratch: Option<[Scratch; 2]>,
}

struct Shaders {
    vertex: ID3D11VertexShader,
    fragment: ID3D11PixelShader,
}

struct Scratch {
    texture: ID3D11Texture2D,
    target: Option<ID3D11RenderTargetView>,
    view: Option<ID3D11ShaderResourceView>,
    size: Size<f32>,
}

impl Backdrops {
    pub(super) fn new(device: &ID3D11Device) -> Result<Self> {
        let pass = create_buffer(device, std::mem::size_of::<BackdropPass>(), 1)?;
        Ok(Self {
            downsample: Shaders::new(device, ShaderModule::BackdropDownsample)?,
            blur: Shaders::new(device, ShaderModule::BackdropBlur)?,
            composite: Shaders::new(device, ShaderModule::BackdropComposite)?,
            copy: copy_blend_state(device)?,
            blend: create_blend_state(device)?,
            no_depth: no_depth_state(device)?,
            grab: None,
            pass_view: create_buffer_view(device, &pass)?,
            pass,
            scratch: None,
        })
    }

    fn make_scratch(&mut self, device: &ID3D11Device, viewport: Size<f32>) -> Result<()> {
        if self.grab.as_ref().is_none_or(|grab| grab.size != viewport) {
            self.grab = Some(Scratch::new(device, viewport)?);
        }
        let half = size((viewport.width / 2.).ceil(), (viewport.height / 2.).ceil());
        if self.scratch.as_ref().is_none_or(|[scratch, _]| scratch.size != half) {
            self.scratch = Some([Scratch::new(device, half)?, Scratch::new(device, half)?]);
        }
        Ok(())
    }
}

impl DirectXRenderer {
    /// Each over what the frame holds so far.
    pub(super) fn draw_backdrops(&mut self, backdrops: &[Backdrop]) -> Result<()> {
        let devices = self.devices.as_ref().context("devices missing")?;
        let resources = self.resources.as_ref().context("resources missing")?;
        let render_target = resources.render_target.as_ref().context("render target missing")?;
        let context = &devices.device_context;
        let sampler = slice::from_ref(&self.globals.sampler);
        let viewport = size(resources.viewport.Width, resources.viewport.Height);
        self.pipelines.backdrops.make_scratch(&devices.device, viewport)?;
        let passes = &self.pipelines.backdrops;
        let [even, odd] = passes.scratch.as_ref().expect("made above");
        let grab = passes.grab.as_ref().expect("made above");
        let draw = |shaders: &Shaders,
                    blend: &ID3D11BlendState,
                    into: &Option<ID3D11RenderTargetView>,
                    from: &Option<ID3D11ShaderResourceView>,
                    pass: &BackdropPass| {
            update_buffer(context, &passes.pass, slice::from_ref(pass))?;
            let viewport =
                D3D11_VIEWPORT { Width: pass.target_size.width, Height: pass.target_size.height, MaxDepth: 1., ..Default::default() };
            // A texture bound as a source is no target: unbound first.
            unsafe {
                context.PSSetShaderResources(0, Some(&[None]));
                context.OMSetRenderTargets(Some(slice::from_ref(into)), None);
                context.RSSetViewports(Some(&[viewport]));
                context.PSSetShaderResources(0, Some(slice::from_ref(from)));
                context.PSSetSamplers(0, Some(sampler));
            }
            let topology = D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP;
            let views = slice::from_ref(&passes.pass_view);
            set_pipeline_state(context, views, topology, &shaders.vertex, &shaders.fragment, blend, &passes.no_depth);
            unsafe { context.DrawInstanced(4, 1, 0, 0) };
            anyhow::Ok(())
        };

        for backdrop in backdrops {
            let shown = to_f32(backdrop.bounds.intersect(&backdrop.content_mask.bounds));
            let sigma = backdrop.blur_radius.0.max(0.);
            // As CSS, a plain backdrop reads only its own box, so neighbours drawn before never bleed into its blur;
            // a liquid edge bends in what lies beyond it. Whole pixels, so every level's texels stay aligned.
            let read = if backdrop.refraction.0 > 0. { backdrop.reach } else { backdrop.bounds };
            let region = whole(to_f32(read)).intersect(&Bounds::new(point(0., 0.), viewport));
            if shown.size.width <= 0. || shown.size.height <= 0. || region.size.width <= 0. || region.size.height <= 0. {
                continue;
            }
            let (left, top) = (region.origin.x as u32, region.origin.y as u32);
            let (right, bottom) = (left + region.size.width as u32, top + region.size.height as u32);
            let copied = D3D11_BOX { left, top, front: 0, right, bottom, back: 1 };
            unsafe { context.CopySubresourceRegion(&grab.texture, 0, left, top, 0, render_target, 0, Some(std::ptr::from_ref(&copied))) };

            let mut levels = 1;
            while sigma / 2f32.powi(levels) > MAX_SIGMA && levels < MAX_LEVELS {
                levels += 1;
            }
            let (mut source, mut source_size, mut source_rect) = (&grab.view, viewport, region);
            let mut rect = Bounds::new(point(0., 0.), region.size);
            for level in 1..=levels {
                let into = if level % 2 == 1 { even } else { odd };
                rect.size = size((rect.size.width / 2.).ceil(), (rect.size.height / 2.).ceil());
                let read = Bounds::new(source_rect.origin, rect.size * 2.);
                let pass = plain_pass(into.size, rect, source_size, read, source_rect);
                draw(&passes.downsample, &passes.copy, &into.target, source, &pass)?;
                (source, source_size, source_rect) = (&into.view, into.size, rect);
            }
            let (blurred, spare) = if levels % 2 == 1 { (even, odd) } else { (odd, even) };
            let scale = 2f32.powi(levels);
            for (from, into, step) in [(blurred, spare, point(1., 0.)), (spare, blurred, point(0., 1.))] {
                let pass = BackdropPass { step, sigma: (sigma / scale).min(MAX_PASS_SIGMA), ..plain_pass(into.size, rect, from.size, rect, rect) };
                draw(&passes.blur, &passes.copy, &into.target, &from.view, &pass)?;
            }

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
                ..plain_pass(viewport, shown, blurred.size, source, rect)
            };
            draw(&passes.composite, &passes.blend, &resources.render_target_view, &blurred.view, &pass)?;
        }
        // The frame as the other draws left it.
        unsafe {
            context.PSSetShaderResources(0, Some(&[None]));
            context.OMSetRenderTargets(Some(slice::from_ref(&resources.render_target_view)), resources.depth_stencil_view.as_ref());
            context.RSSetViewports(Some(slice::from_ref(&resources.viewport)));
        }
        Ok(())
    }
}

impl Shaders {
    fn new(device: &ID3D11Device, module: ShaderModule) -> Result<Self> {
        Ok(Self {
            vertex: create_vertex_shader(device, RawShaderBytes::new(module, ShaderTarget::Vertex)?.as_bytes())?,
            fragment: create_fragment_shader(device, RawShaderBytes::new(module, ShaderTarget::Fragment)?.as_bytes())?,
        })
    }
}

impl Scratch {
    fn new(device: &ID3D11Device, size: Size<f32>) -> Result<Self> {
        let desc = D3D11_TEXTURE2D_DESC {
            Width: size.width as u32,
            Height: size.height as u32,
            MipLevels: 1,
            ArraySize: 1,
            Format: RENDER_TARGET_FORMAT,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
            CPUAccessFlags: 0,
            MiscFlags: 0,
        };
        let (mut texture, mut target, mut view) = (None, None, None);
        unsafe {
            device.CreateTexture2D(&desc, None, Some(&mut texture))?;
            let texture = texture.as_ref().context("allocating a backdrop texture")?;
            device.CreateRenderTargetView(texture, None, Some(&mut target))?;
            device.CreateShaderResourceView(texture, None, Some(&mut view))?;
        }
        Ok(Self { texture: texture.context("allocating a backdrop texture")?, target, view, size })
    }
}

fn plain_pass(
    target_size: Size<f32>,
    target: Bounds<f32>,
    source_size: Size<f32>,
    source: Bounds<f32>,
    clamp: Bounds<f32>,
) -> BackdropPass {
    BackdropPass { target_size, target, source_size, source, clamp, saturation: 1., opacity: 1., ..Default::default() }
}

fn copy_blend_state(device: &ID3D11Device) -> Result<ID3D11BlendState> {
    let mut desc = D3D11_BLEND_DESC::default();
    let target = &mut desc.RenderTarget[0];
    (target.SrcBlend, target.DestBlend, target.BlendOp) = (D3D11_BLEND_ONE, D3D11_BLEND_ZERO, D3D11_BLEND_OP_ADD);
    (target.SrcBlendAlpha, target.DestBlendAlpha, target.BlendOpAlpha) = (D3D11_BLEND_ONE, D3D11_BLEND_ZERO, D3D11_BLEND_OP_ADD);
    target.RenderTargetWriteMask = D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8;
    let mut state = None;
    unsafe { device.CreateBlendState(&desc, Some(&mut state))? };
    state.context("creating the backdrop copy blend state")
}

fn no_depth_state(device: &ID3D11Device) -> Result<ID3D11DepthStencilState> {
    let stencil = D3D11_DEPTH_STENCILOP_DESC {
        StencilFailOp: D3D11_STENCIL_OP_KEEP,
        StencilDepthFailOp: D3D11_STENCIL_OP_KEEP,
        StencilPassOp: D3D11_STENCIL_OP_KEEP,
        StencilFunc: D3D11_COMPARISON_ALWAYS,
    };
    let desc = D3D11_DEPTH_STENCIL_DESC {
        DepthEnable: false.into(),
        DepthWriteMask: D3D11_DEPTH_WRITE_MASK_ZERO,
        DepthFunc: D3D11_COMPARISON_ALWAYS,
        StencilEnable: false.into(),
        StencilReadMask: 0,
        StencilWriteMask: 0,
        FrontFace: stencil,
        BackFace: stencil,
    };
    let mut state = None;
    unsafe { device.CreateDepthStencilState(&desc, Some(&mut state))? };
    state.context("creating the backdrop depth state")
}

fn to_f32(bounds: Bounds<ScaledPixels>) -> Bounds<f32> {
    Bounds::new(point(bounds.origin.x.0, bounds.origin.y.0), size(bounds.size.width.0, bounds.size.height.0))
}

fn whole(bounds: Bounds<f32>) -> Bounds<f32> {
    let origin = point(bounds.origin.x.floor(), bounds.origin.y.floor());
    Bounds::from_corners(origin, point(bounds.right().ceil(), bounds.bottom().ceil()))
}

#[cfg(test)]
mod tests {
    /// Bilinear sample at texel coordinate `at` (pixel centers at `i + 0.5`), clamped as `backdrop_tap`.
    fn tap_1d(signal: &[f32], at: f32) -> f32 {
        let clamped = at.clamp(0.5, signal.len() as f32 - 0.5);
        let center = clamped - 0.5;
        let lo = (center.floor() as usize).min(signal.len() - 1);
        let hi = (lo + 1).min(signal.len() - 1);
        let frac = center - lo as f32;
        signal[lo] * (1.0 - frac) + signal[hi] * frac
    }

    fn reference_blur_1d(signal: &[f32], pos: f32, raw_sigma: f32) -> f32 {
        let sigma = raw_sigma.max(0.5);
        let radius = (sigma * 3.0).ceil() as i32;
        let mut sum = 0.0f32;
        let mut total = 0.0f32;
        for i in -radius..=radius {
            let weight = (-((i * i) as f32) / (2.0 * sigma * sigma)).exp();
            sum += tap_1d(signal, pos + i as f32) * weight;
            total += weight;
        }
        sum / total
    }

    fn paired_blur_1d(signal: &[f32], pos: f32, raw_sigma: f32) -> f32 {
        let sigma = raw_sigma.max(0.5);
        let radius = (sigma * 3.0).ceil() as i32;
        let mut sum = tap_1d(signal, pos);
        let mut total = 1.0f32;
        let q0 = (-0.5f32 / (sigma * sigma)).exp();
        let q_step = q0 * q0;
        let mut w = q0;
        let mut mul = q0 * q_step;
        let mut i = 1;
        while i + 1 <= radius {
            let w1 = w;
            let w2 = w1 * mul;
            let w_pair = w1 + w2;
            let offset = i as f32 + w2 / w_pair;
            sum += (tap_1d(signal, pos + offset) + tap_1d(signal, pos - offset)) * w_pair;
            total += 2.0 * w_pair;
            let mul_next = mul * q_step;
            w = w2 * mul_next;
            mul = mul_next * q_step;
            i += 2;
        }
        if (radius & 1) != 0 {
            let offset = radius as f32;
            sum += (tap_1d(signal, pos + offset) + tap_1d(signal, pos - offset)) * w;
            total += 2.0 * w;
        }
        sum / total
    }

    #[test]
    fn paired_blur_matches_full_loop_across_sigmas() {
        let len = 96;
        let signal: Vec<f32> = (0..len)
            .map(|i| {
                let x = i as f32;
                let step = if i >= 30 && i < 60 { 0.8 } else { 0.15 };
                (step + 0.12 * (x * 0.37).sin() + 0.08 * (x * 1.13).cos()).clamp(0.0, 1.0)
            })
            .collect();

        // Includes even radii (0.5 -> 2, 2.0 -> 6, 8.0 -> 24 = 49 taps) and odd radii (1.0 -> 3, 3.5 -> 11).
        // The last is the most a pass gets, however wide the blur.
        for sigma in [0.25f32, 0.5, 1.0, 1.75, 2.0, 3.5, 5.2, 8.0, 12.0, super::MAX_PASS_SIGMA] {
            let mut max_err = 0.0f32;
            for x in 0..len {
                let pos = x as f32 + 0.5;
                let expected = reference_blur_1d(&signal, pos, sigma);
                let actual = paired_blur_1d(&signal, pos, sigma);
                max_err = max_err.max((expected - actual).abs());
            }
            assert!(max_err < 1e-3, "sigma={sigma} max_err={max_err} exceeded 1e-3");
        }
    }
}
