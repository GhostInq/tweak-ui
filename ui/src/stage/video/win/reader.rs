//! A Media Foundation source reader that yields NV12 frames at the clip's own size, as textures on one device.

use std::{path::Path, time::Duration};

use windows::Win32::Graphics::Direct3D11::ID3D11Device;
use windows::Win32::Media::MediaFoundation::{
    IMF2DBuffer, IMFDXGIBuffer, IMFDXGIDeviceManager, IMFMediaBuffer, IMFMediaType, IMFSample, IMFSourceReader, MF_LOW_LATENCY,
    MF_MT_DEFAULT_STRIDE, MF_MT_FRAME_SIZE, MF_MT_MAJOR_TYPE, MF_MT_MINIMUM_DISPLAY_APERTURE, MF_MT_SUBTYPE, MF_SOURCE_READER_ALL_STREAMS,
    MF_SOURCE_READER_D3D_MANAGER, MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, MF_SOURCE_READER_FIRST_VIDEO_STREAM,
    MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED, MF_SOURCE_READERF_ENDOFSTREAM, MF_SOURCE_READERF_ERROR, MF_VERSION, MFCreateAttributes,
    MFCreateMediaType, MFCreateSourceReaderFromURL, MFMediaType_Video, MFSTARTUP_LITE, MFShutdown, MFStartup, MFVideoArea,
    MFVideoFormat_NV12,
};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize, StructuredStorage::PROPVARIANT};
use windows::core::{GUID, HSTRING, Interface};

use super::pool::{self, Area, Pool, Texture};

const VIDEO: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
const ALL_STREAMS: u32 = MF_SOURCE_READER_ALL_STREAMS.0 as u32;

/// What a decoded NV12 picture is: its whole size and the part that shows.
#[derive(Clone, Copy)]
struct Layout {
    size: (u32, u32),
    area: Area,
    /// Bytes between rows in memory, when a buffer does not tell.
    stride: u32,
}

pub enum Step {
    Keep,
    Skip,
    Stop,
}

pub struct Reader {
    reader: IMFSourceReader,
    pub pool: Pool,
    layout: Layout,
    /// When the last frame read stops showing: a pass's length, which a longer audio track does not stretch.
    pub end: Duration,
    /// True once at least one sample has been observed in the current pass.
    pub saw_sample: bool,
    // Last, so it outlives the reader above.
    _runtime: Runtime,
}

impl Reader {
    pub fn open(file: &Path, device: &ID3D11Device) -> Result<Reader, String> {
        let runtime = Runtime::start().map_err(|e| format!("cannot start Media Foundation: {e}"))?;
        // The GPU's video engine first; the software decoder is the fallback.
        let reader = match pool::manager(device).map_err(|e| e.to_string()).and_then(|manager| configure(file, Some(&manager))) {
            Ok(reader) => reader,
            Err(_) => configure(file, None)?,
        };
        let pool = Pool::new(device).map_err(|e| format!("cannot use the window's device: {e}"))?;
        Ok(Reader { layout: layout_of(&reader)?, end: Duration::ZERO, saw_sample: false, reader, pool, _runtime: runtime })
    }

    /// The next kept frame and when it is due in its pass, or `None` at end or cancellation.
    pub fn read(&mut self, mut step: impl FnMut(Duration) -> Step) -> Result<Option<(Duration, Texture)>, String> {
        loop {
            let (mut flags, mut ticks, mut sample) = (0u32, 0i64, None::<IMFSample>);
            // SAFETY: a live reader; the outputs outlive the call.
            unsafe { self.reader.ReadSample(VIDEO, 0, None, Some(&mut flags), Some(&mut ticks), Some(&mut sample)) }
                .map_err(|e| format!("cannot read a video sample: {e}"))?;
            if flags & MF_SOURCE_READERF_ERROR.0 as u32 != 0 {
                return Err("the source reader reported an error".into());
            }
            if flags & MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 as u32 != 0 {
                self.layout = layout_of(&self.reader)?;
            }
            if let Some(sample) = sample {
                // 100 ns ticks.
                let at = Duration::from_nanos(ticks.max(0) as u64 * 100);
                // SAFETY: a live sample.
                let lasts = unsafe { sample.GetSampleDuration() }.unwrap_or(0);
                self.end = at + Duration::from_nanos(lasts.max(0) as u64 * 100);
                self.saw_sample = true;
                match step(at) {
                    Step::Keep => {
                        return self
                            .picture(&sample)
                            .map(|texture| Some((at, texture)))
                            .map_err(|e| format!("cannot copy a video frame: {e}"));
                    }
                    Step::Skip => continue,
                    Step::Stop => return Ok(None),
                }
            }
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
                return Ok(None);
            }
        }
    }

    pub fn rewind(&mut self) -> Result<(), String> {
        let start = PROPVARIANT::from(0i64);
        // SAFETY: a live reader; the GUID and the variant outlive the call.
        unsafe { self.reader.SetCurrentPosition(&GUID::zeroed(), &start) }.map_err(|e| format!("cannot seek to the start: {e}"))
    }

    fn picture(&mut self, sample: &IMFSample) -> windows::core::Result<Texture> {
        // SAFETY: a live sample.
        let buffer = unsafe { sample.ConvertToContiguousBuffer() }?;
        match buffer.cast::<IMFDXGIBuffer>() {
            Ok(on_gpu) => self.pool.copy_decoded(&on_gpu, self.layout.area),
            Err(_) => self.uploaded(&buffer),
        }
    }

    /// The software decoder's picture, from memory onto the device.
    fn uploaded(&mut self, buffer: &IMFMediaBuffer) -> windows::core::Result<Texture> {
        let Layout { size, area, stride } = self.layout;
        if let Ok(buffer) = buffer.cast::<IMF2DBuffer>() {
            let (mut top, mut pitch) = (std::ptr::null_mut(), 0i32);
            // SAFETY: valid outputs; the buffer stays locked until Unlock2D.
            unsafe { buffer.Lock2D(&mut top, &mut pitch) }?;
            // SAFETY: the locked buffer holds the decoder's NV12 picture of `size`; NV12 is top-down, so `pitch` > 0.
            let texture = unsafe { self.pool.upload(top, pitch as u32, size, area) };
            // SAFETY: pairs with Lock2D; `top` is not used after it.
            let _ = unsafe { buffer.Unlock2D() };
            return texture;
        }
        let mut top = std::ptr::null_mut();
        // SAFETY: a valid output; the buffer stays locked until Unlock.
        unsafe { buffer.Lock(&mut top, None, None) }?;
        // SAFETY: the locked buffer holds the decoder's NV12 picture of `size` at the media type's stride.
        let texture = unsafe { self.pool.upload(top, stride, size, area) };
        // SAFETY: pairs with Lock; `top` is not used after it.
        let _ = unsafe { buffer.Unlock() };
        texture
    }
}

/// COM and Media Foundation alive on the decoder's thread; its MF objects are dropped before it.
struct Runtime;

impl Runtime {
    fn start() -> windows::core::Result<Runtime> {
        // S_FALSE (already started) still needs its CoUninitialize.
        // SAFETY: no pointers; a success is undone in drop.
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.ok()?;
        // Local files only: no sockets.
        // SAFETY: COM is started on this thread; a success is undone in drop.
        if let Err(e) = unsafe { MFStartup(MF_VERSION, MFSTARTUP_LITE) } {
            // SAFETY: undoes the CoInitializeEx above.
            unsafe { CoUninitialize() };
            return Err(e);
        }
        Ok(Runtime)
    }
}

impl Drop for Runtime {
    fn drop(&mut self) {
        // SAFETY: pairs with `start`, on the thread that called it.
        unsafe {
            let _ = MFShutdown();
            CoUninitialize();
        }
    }
}

/// A reader of `file`'s video alone in NV12, decoded through `gpu` when there is one.
fn configure(file: &Path, gpu: Option<&IMFDXGIDeviceManager>) -> Result<IMFSourceReader, String> {
    let reader = create(file, gpu).map_err(|e| format!("cannot open {}: {e}", file.display()))?;
    // A selected stream nobody reads (audio) queues its samples.
    // SAFETY: a live reader; plain values.
    unsafe { reader.SetStreamSelection(ALL_STREAMS, false).and_then(|()| reader.SetStreamSelection(VIDEO, true)) }
        .map_err(|e| format!("no video stream: {e}"))?;
    let out = nv12().map_err(|e| format!("cannot describe the output type: {e}"))?;
    // SAFETY: live COM objects.
    unsafe { reader.SetCurrentMediaType(VIDEO, None, &out) }.map_err(|e| format!("no decoder for this video: {e}"))?;
    Ok(reader)
}

fn create(file: &Path, gpu: Option<&IMFDXGIDeviceManager>) -> windows::core::Result<IMFSourceReader> {
    let mut attributes = None;
    // SAFETY: a valid output; MF is started by the caller's Runtime.
    unsafe { MFCreateAttributes(&mut attributes, 3) }?;
    let attributes = attributes.ok_or_else(windows::core::Error::empty)?;
    // SAFETY: a live attribute store; the keys and the manager outlive the calls, the store takes its own reference.
    unsafe {
        // H.264 decodes to NV12; this converts any other kind of clip.
        attributes.SetUINT32(&MF_SOURCE_READER_ENABLE_ADVANCED_VIDEO_PROCESSING, 1)?;
        // The decoder holds fewer frames: a 1080p clip takes about half the memory.
        attributes.SetUINT32(&MF_LOW_LATENCY, 1)?;
        if let Some(gpu) = gpu {
            attributes.SetUnknown(&MF_SOURCE_READER_D3D_MANAGER, gpu)?;
        }
    }
    // SAFETY: the HSTRING and `attributes` live to the end of the call.
    unsafe { MFCreateSourceReaderFromURL(&HSTRING::from(file.as_os_str()), &attributes) }
}

fn nv12() -> windows::core::Result<IMFMediaType> {
    // SAFETY: MF is started by the caller's Runtime.
    let media_type = unsafe { MFCreateMediaType() }?;
    // SAFETY: a live media type; both GUIDs are statics.
    unsafe {
        media_type.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
        media_type.SetGUID(&MF_MT_SUBTYPE, &MFVideoFormat_NV12)?;
    }
    Ok(media_type)
}

/// What the reader delivers: a decoder pads its pictures (1080 rows to 1088), the aperture says what shows.
fn layout_of(reader: &IMFSourceReader) -> Result<Layout, String> {
    let error = |e: windows::core::Error| format!("no frame size: {e}");
    // SAFETY: a live reader.
    let media_type = unsafe { reader.GetCurrentMediaType(VIDEO) }.map_err(error)?;
    // SAFETY: a live media type.
    let packed = unsafe { media_type.GetUINT64(&MF_MT_FRAME_SIZE) }.map_err(error)?;
    let size = ((packed >> 32) as u32, packed as u32);
    let mut aperture = MFVideoArea::default();
    // SAFETY: the slice covers exactly `aperture`, plain integers, which outlives the call.
    let shown = unsafe {
        media_type.GetBlob(
            &MF_MT_MINIMUM_DISPLAY_APERTURE,
            std::slice::from_raw_parts_mut((&raw mut aperture).cast(), size_of::<MFVideoArea>()),
            None,
        )
    };
    let area = match shown {
        Ok(()) => Area {
            left: aperture.OffsetX.value.max(0) as u32,
            top: aperture.OffsetY.value.max(0) as u32,
            width: aperture.Area.cx.max(0) as u32,
            height: aperture.Area.cy.max(0) as u32,
        },
        Err(_) => Area { left: 0, top: 0, width: size.0, height: size.1 },
    };
    let area = even(area, size).ok_or("no picture in the frame")?;
    // SAFETY: a live media type.
    let stride = unsafe { media_type.GetUINT32(&MF_MT_DEFAULT_STRIDE) }.unwrap_or(size.0);
    Ok(Layout { size, area, stride })
}

/// `area` inside a picture of `size`, its corner and sides even.
fn even(area: Area, size: (u32, u32)) -> Option<Area> {
    let (left, top) = (area.left & !1, area.top & !1);
    let width = area.width.min(size.0.saturating_sub(left)) & !1;
    let height = area.height.min(size.1.saturating_sub(top)) & !1;
    (width > 0 && height > 0).then_some(Area { left, top, width, height })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(left: u32, top: u32, width: u32, height: u32) -> Area {
        Area { left, top, width, height }
    }

    #[test]
    fn the_shown_area_is_even_and_inside_the_picture() {
        assert_eq!(even(area(0, 0, 1920, 1080), (1920, 1088)), Some(area(0, 0, 1920, 1080)));
        assert_eq!(even(area(1, 3, 641, 361), (642, 364)), Some(area(0, 2, 640, 360)));
        assert_eq!(even(area(0, 0, 2000, 2000), (1280, 720)), Some(area(0, 0, 1280, 720)));
        assert_eq!(even(area(0, 0, 1, 1), (1280, 720)), None);
    }
}
