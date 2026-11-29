//! Frames on the window's own device: copied out of the decoder's pictures into textures the UI draws, so a frame never
//! leaves the GPU.

use std::sync::mpsc::{Receiver, Sender, channel};

use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_SHADER_RESOURCE, D3D11_BOX, D3D11_CPU_ACCESS_READ, D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE, D3D11_TEXTURE2D_DESC,
    D3D11_USAGE, D3D11_USAGE_DEFAULT, D3D11_USAGE_STAGING, ID3D11Device, ID3D11DeviceContext, ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_NV12, DXGI_SAMPLE_DESC};
use windows::Win32::Media::MediaFoundation::{IMFDXGIBuffer, IMFDXGIDeviceManager, MFCreateDXGIDeviceManager};
use windows::core::{Error, Interface, Result};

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
    back: Sender<ID3D11Texture2D>,
    /// The software decoder's picture, uploaded whole before its shown part is copied out.
    upload: Option<ID3D11Texture2D>,
}

impl Pool {
    pub fn new(device: &ID3D11Device) -> Result<Pool> {
        // SAFETY: a live device.
        let context = unsafe { device.GetImmediateContext() }?;
        let (back, free) = channel();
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

    /// A grid of `texture`'s pixels, `rgb` turning its luma and chroma into a color; empty if it cannot be read.
    pub fn grid(&self, texture: &ID3D11Texture2D, rgb: impl Fn(f32, f32, f32) -> [f32; 3]) -> Vec<[u8; 3]> {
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

    fn create(&self, (width, height): (u32, u32), usage: D3D11_USAGE, bind: u32, cpu: u32) -> Result<ID3D11Texture2D> {
        let desc = D3D11_TEXTURE2D_DESC {
            Width: width,
            Height: height,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_NV12,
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
    back: Sender<ID3D11Texture2D>,
}

impl Texture {
    pub fn get(&self) -> &ID3D11Texture2D {
        self.texture.as_ref().expect("only a drop takes it")
    }
}

impl Drop for Texture {
    fn drop(&mut self) {
        if let Some(texture) = self.texture.take() {
            let _ = self.back.send(texture);
        }
    }
}
