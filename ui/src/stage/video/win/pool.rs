//! Frames on the window's own device: copied out of the decoder's pictures into textures the UI draws, so a frame never
//! leaves the GPU.

use std::sync::mpsc::{Receiver, SyncSender, sync_channel};

use windows::Win32::Foundation::RECT;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_RENDER_TARGET, D3D11_BIND_SHADER_RESOURCE, D3D11_BOX, D3D11_CPU_ACCESS_READ, D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE,
    D3D11_TEX2D_VPIV, D3D11_TEX2D_VPOV, D3D11_TEXTURE2D_DESC, D3D11_USAGE, D3D11_USAGE_DEFAULT, D3D11_USAGE_STAGING,
    D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE, D3D11_VIDEO_PROCESSOR_COLOR_SPACE, D3D11_VIDEO_PROCESSOR_CONTENT_DESC,
    D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC, D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC, D3D11_VIDEO_PROCESSOR_STREAM,
    D3D11_VIDEO_USAGE_PLAYBACK_NORMAL, D3D11_VPIV_DIMENSION_TEXTURE2D, D3D11_VPOV_DIMENSION_TEXTURE2D, ID3D11Device, ID3D11DeviceContext,
    ID3D11Texture2D, ID3D11VideoContext, ID3D11VideoDevice,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT, DXGI_FORMAT_NV12, DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_RATIONAL, DXGI_SAMPLE_DESC};
use windows::Win32::Media::MediaFoundation::{IMFDXGIBuffer, IMFDXGIDeviceManager, MFCreateDXGIDeviceManager};
use windows::core::{Error, Interface, Result};

/// Caps pooled free textures so size switches or bursts cannot accumulate unbounded GPU memory.
const FREE_CAP: usize = 6;
/// GPU downsample side before staging readback for first-frame accent extraction.
const THUMB_SIDE: u32 = 64;

/// Hands `device` to Media Foundation; it must be multithread protected, as the GPUI fork's is.
pub fn manager(device: &ID3D11Device) -> Result<IMFDXGIDeviceManager> {
    let (mut token, mut manager) = (0, None);
    // SAFETY: both are valid outputs for the call.
    unsafe { MFCreateDXGIDeviceManager(&mut token, &mut manager) }?;
    let manager = manager.ok_or_else(Error::empty)?;
    // SAFETY: a live manager and device; `token` came from creating this manager.
    unsafe { manager.ResetDevice(device, token) }?;
    Ok(manager)
}

/// The part of a decoded picture that shows; even sides, as NV12 needs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub left: u32,
    pub top: u32,
    pub width: u32,
    pub height: u32,
}

/// NV12 textures the frames are copied into. A frame's comes back once it is dropped, so a few go round.
pub struct Pool {
    device: ID3D11Device,
    context: ID3D11DeviceContext,
    free: Receiver<ID3D11Texture2D>,
    back: SyncSender<ID3D11Texture2D>,
    /// The software decoder's picture, uploaded whole before its shown part is copied out.
    upload: Option<ID3D11Texture2D>,
}

impl Pool {
    pub fn new(device: &ID3D11Device) -> Result<Pool> {
        // SAFETY: a live device.
        let context = unsafe { device.GetImmediateContext() }?;
        let (back, free) = sync_channel(FREE_CAP);
        Ok(Pool { device: device.clone(), context, free, back, upload: None })
    }

    /// The GPU decoder's picture in `buffer`.
    pub fn copy_decoded(&mut self, buffer: &IMFDXGIBuffer, area: Area) -> Result<Texture> {
        // SAFETY: `raw` is a valid output, taken over only once GetResource succeeded.
        let source = unsafe {
            let mut raw = std::ptr::null_mut();
            buffer.GetResource(&ID3D11Texture2D::IID, &mut raw)?;
            ID3D11Texture2D::from_raw(raw)
        };
        // SAFETY: a live buffer.
        let index = unsafe { buffer.GetSubresourceIndex() }?;
        self.copy(&source, index, area)
    }

    /// The software decoder's picture of `size`: rows `pitch` bytes apart from `top`, the chroma after the luma.
    ///
    /// # Safety
    /// `top` points to an NV12 picture of `size` at `pitch`, readable for the whole call.
    pub unsafe fn upload(&mut self, top: *const u8, pitch: u32, size: (u32, u32), area: Area) -> Result<Texture> {
        let upload = match &self.upload {
            Some(upload) if size_of(upload) == size => upload.clone(),
            _ => self.upload.insert(self.create(size, D3D11_USAGE_DEFAULT, 0, 0)?).clone(),
        };
        // SAFETY: a live texture of this device; `top` is as the caller promised.
        unsafe { self.context.UpdateSubresource(&upload, 0, None, top.cast(), pitch, 0) };
        self.copy(&upload, 0, area)
    }

    /// A grid of `texture`'s pixels, downsampled on GPU when supported or via staging fallback; empty if unread.
    pub fn grid(&self, texture: &ID3D11Texture2D, rgb: impl Fn(f32, f32, f32) -> [f32; 3]) -> Vec<[u8; 3]> {
        if let Ok(pixels) = self.grid_gpu(texture)
            && !pixels.is_empty()
        {
            return pixels;
        }
        self.grid_staging(texture, rgb)
    }

    fn grid_gpu(&self, texture: &ID3D11Texture2D) -> Result<Vec<[u8; 3]>> {
        let (w, h) = size_of(texture);
        if w == 0 || h == 0 {
            return Err(Error::empty());
        }
        let dst = (w.clamp(1, THUMB_SIDE), h.clamp(1, THUMB_SIDE));
        let video_dev: ID3D11VideoDevice = self.device.cast()?;
        let video_ctx: ID3D11VideoContext = self.context.cast()?;
        let content = D3D11_VIDEO_PROCESSOR_CONTENT_DESC {
            InputFrameFormat: D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE,
            InputFrameRate: DXGI_RATIONAL { Numerator: 30, Denominator: 1 },
            InputWidth: w,
            InputHeight: h,
            OutputFrameRate: DXGI_RATIONAL { Numerator: 30, Denominator: 1 },
            OutputWidth: dst.0,
            OutputHeight: dst.1,
            Usage: D3D11_VIDEO_USAGE_PLAYBACK_NORMAL,
        };
        // SAFETY: valid device and content descriptor.
        let enumerator = unsafe { video_dev.CreateVideoProcessorEnumerator(&content) }?;
        // SAFETY: valid enumerator.
        let processor = unsafe { video_dev.CreateVideoProcessor(&enumerator, 0) }?;

        let mut in_desc =
            D3D11_VIDEO_PROCESSOR_INPUT_VIEW_DESC { FourCC: 0, ViewDimension: D3D11_VPIV_DIMENSION_TEXTURE2D, ..Default::default() };
        in_desc.Anonymous.Texture2D = D3D11_TEX2D_VPIV { MipSlice: 0, ArraySlice: 0 };
        let mut input_view = None;
        // SAFETY: live texture, enumerator, and output pointer.
        unsafe { video_dev.CreateVideoProcessorInputView(texture, &enumerator, &in_desc, Some(&mut input_view)) }?;
        let input_view = input_view.ok_or_else(Error::empty)?;

        let out_tex = self.create_format(dst, DXGI_FORMAT_R8G8B8A8_UNORM, D3D11_USAGE_DEFAULT, D3D11_BIND_RENDER_TARGET.0 as u32, 0)?;
        let mut out_desc = D3D11_VIDEO_PROCESSOR_OUTPUT_VIEW_DESC { ViewDimension: D3D11_VPOV_DIMENSION_TEXTURE2D, ..Default::default() };
        out_desc.Anonymous.Texture2D = D3D11_TEX2D_VPOV { MipSlice: 0 };
        let mut output_view = None;
        // SAFETY: live render target texture, enumerator, and output pointer.
        unsafe { video_dev.CreateVideoProcessorOutputView(&out_tex, &enumerator, &out_desc, Some(&mut output_view)) }?;
        let output_view = output_view.ok_or_else(Error::empty)?;

        let src_rect = RECT { left: 0, top: 0, right: w as i32, bottom: h as i32 };
        let dst_rect = RECT { left: 0, top: 0, right: dst.0 as i32, bottom: dst.1 as i32 };
        // BT.709 YCbCr limited range (16..235) -> full-range RGB (0..255).
        let in_cs = D3D11_VIDEO_PROCESSOR_COLOR_SPACE { _bitfield: (1 << 2) | (1 << 4) };
        let out_cs = D3D11_VIDEO_PROCESSOR_COLOR_SPACE { _bitfield: 2 << 4 };
        // SAFETY: live processor and valid rects/color-space structs.
        unsafe {
            video_ctx.VideoProcessorSetStreamFrameFormat(&processor, 0, D3D11_VIDEO_FRAME_FORMAT_PROGRESSIVE);
            video_ctx.VideoProcessorSetStreamColorSpace(&processor, 0, &in_cs);
            video_ctx.VideoProcessorSetOutputColorSpace(&processor, &out_cs);
            video_ctx.VideoProcessorSetStreamSourceRect(&processor, 0, true, Some(&src_rect));
            video_ctx.VideoProcessorSetStreamDestRect(&processor, 0, true, Some(&dst_rect));
            video_ctx.VideoProcessorSetOutputTargetRect(&processor, true, Some(&dst_rect));
        }

        let mut stream = D3D11_VIDEO_PROCESSOR_STREAM {
            Enable: true.into(),
            pInputSurface: std::mem::ManuallyDrop::new(Some(input_view)),
            ..Default::default()
        };
        // SAFETY: live views and valid single-stream slice; ManuallyDrop slot is dropped right below.
        let blt = unsafe { video_ctx.VideoProcessorBlt(&processor, &output_view, 0, std::slice::from_ref(&stream)) };
        // SAFETY: `VideoProcessorBlt` completed; release the input view COM reference.
        unsafe { std::mem::ManuallyDrop::drop(&mut stream.pInputSurface) };
        blt?;

        let staging = self.create_format(dst, DXGI_FORMAT_R8G8B8A8_UNORM, D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_READ.0 as u32)?;
        // SAFETY: both `dst` RGBA textures belong to this device.
        unsafe { self.context.CopyResource(&staging, &out_tex) };
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        // SAFETY: staging texture mapped for CPU read.
        unsafe { self.context.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped)) }?;
        let mut pixels = Vec::with_capacity((dst.0 * dst.1) as usize);
        let pitch = mapped.RowPitch as usize;
        let top = mapped.pData as *const u8;
        if !top.is_null() && pitch >= dst.0 as usize * 4 {
            for y in 0..dst.1 as usize {
                // SAFETY: `y < dst.1` and `pitch >= dst.0 * 4` inside the mapped RGBA surface.
                let row = unsafe { std::slice::from_raw_parts(top.add(y * pitch), dst.0 as usize * 4) };
                for px in row.as_chunks::<4>().0 {
                    pixels.push([px[0], px[1], px[2]]);
                }
            }
        }
        // SAFETY: pairs with Map above.
        unsafe { self.context.Unmap(&staging, 0) };
        Ok(pixels)
    }

    fn grid_staging(&self, texture: &ID3D11Texture2D, rgb: impl Fn(f32, f32, f32) -> [f32; 3]) -> Vec<[u8; 3]> {
        let size = size_of(texture);
        let Ok(staging) = self.create(size, D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_READ.0 as u32) else { return Vec::new() };
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        // SAFETY: both live textures of this device, of one size and format.
        unsafe { self.context.CopyResource(&staging, texture) };
        // SAFETY: a staging texture the CPU reads; `mapped` is a valid output.
        if unsafe { self.context.Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped)) }.is_err() {
            return Vec::new();
        }
        let (top, row) = (mapped.pData as *const u8, mapped.RowPitch as usize);
        // SAFETY: mapped NV12 holds the luma's rows `row` apart, then the chroma's at the same pitch.
        let pixels = unsafe { super::super::grid(top, row, top.add(row * size.1 as usize), row, size, rgb) };
        // SAFETY: pairs with the Map above; `top` is not used after it.
        unsafe { self.context.Unmap(&staging, 0) };
        pixels
    }

    fn copy(&mut self, source: &ID3D11Texture2D, index: u32, area: Area) -> Result<Texture> {
        let texture = self.take((area.width, area.height))?;
        let part =
            D3D11_BOX { left: area.left, top: area.top, front: 0, right: area.left + area.width, bottom: area.top + area.height, back: 1 };
        // On the immediate context, so a draw issued after it sees the copy done.
        // SAFETY: both live on this device, `index` is the source's own subresource and `part` lies inside the picture.
        unsafe { self.context.CopySubresourceRegion(&texture, 0, 0, 0, 0, source, index, Some(&part)) };
        Ok(Texture { texture: Some(texture), back: self.back.clone() })
    }

    fn take(&self, size: (u32, u32)) -> Result<ID3D11Texture2D> {
        // One of another size is from before the picture changed size: it goes.
        while let Ok(texture) = self.free.try_recv() {
            if size_of(&texture) == size {
                return Ok(texture);
            }
        }
        self.create(size, D3D11_USAGE_DEFAULT, D3D11_BIND_SHADER_RESOURCE.0 as u32, 0)
    }

    fn create(&self, size: (u32, u32), usage: D3D11_USAGE, bind: u32, cpu: u32) -> Result<ID3D11Texture2D> {
        self.create_format(size, DXGI_FORMAT_NV12, usage, bind, cpu)
    }

    fn create_format(
        &self,
        (width, height): (u32, u32),
        format: DXGI_FORMAT,
        usage: D3D11_USAGE,
        bind: u32,
        cpu: u32,
    ) -> Result<ID3D11Texture2D> {
        let desc = D3D11_TEXTURE2D_DESC {
            Width: width,
            Height: height,
            MipLevels: 1,
            ArraySize: 1,
            Format: format,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: usage,
            BindFlags: bind,
            CPUAccessFlags: cpu,
            MiscFlags: 0,
        };
        let mut texture = None;
        // SAFETY: `desc` and `texture` are valid for the call; no initial data.
        unsafe { self.device.CreateTexture2D(&desc, None, Some(&mut texture)) }?;
        texture.ok_or_else(Error::empty)
    }
}

pub fn size_of(texture: &ID3D11Texture2D) -> (u32, u32) {
    let mut desc = D3D11_TEXTURE2D_DESC::default();
    // SAFETY: a live texture and a valid output.
    unsafe { texture.GetDesc(&mut desc) };
    (desc.Width, desc.Height)
}

/// An NV12 texture of the decoder's pool; back in it once dropped.
pub struct Texture {
    texture: Option<ID3D11Texture2D>,
    back: SyncSender<ID3D11Texture2D>,
}

impl Texture {
    pub fn get(&self) -> &ID3D11Texture2D {
        self.texture.as_ref().expect("only a drop takes it")
    }
}

impl Drop for Texture {
    fn drop(&mut self) {
        if let Some(texture) = self.texture.take() {
            let _ = self.back.try_send(texture);
        }
    }
}
