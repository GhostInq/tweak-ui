//! Windows: Media Foundation decodes onto the window's D3D11 device, by the GPU's video engine when it can, into NV12
//! textures `paint_surface` draws.

mod pool;
mod reader;

use std::{path::Path, sync::mpsc::Sender, time::Duration};

use gpui_kit::{Bounds, Pixels, Window};
use windows::Win32::Graphics::Direct3D11::{ID3D11Device, ID3D11Texture2D};

use super::{Pacer, Sink};
use reader::{Reader, Step};

/// A texture of the decoder's pool, back in it once dropped.
pub use pool::Texture as Held;
pub type Surface = ID3D11Texture2D;
pub type Device = ID3D11Device;

pub fn device(window: &Window) -> Option<Device> {
    window.d3d11_device()
}

pub fn surface(held: &Held) -> Surface {
    held.get().clone()
}

pub fn paint(window: &mut Window, bounds: Bounds<Pixels>, surface: Surface) {
    window.paint_surface(bounds, surface);
}

/// Decodes `path` into `frames`, looping, until they are dropped; the first frame's thumbnail, or why there is none,
/// goes to `ready` first. A file that fails midway stops on its last frame.
pub fn decode(path: &Path, device: Device, frames: Sink, ready: Sender<Result<Vec<[u8; 3]>, String>>) {
    let mut reader = match Reader::open(path, &device) {
        Ok(reader) => reader,
        Err(error) => return drop(ready.send(Err(error))),
    };
    let (mut ready, mut looped, mut pacer) = (Some(ready), Duration::ZERO, Pacer::default());
    loop {
        reader.saw_sample = false;
        reader.end = Duration::ZERO;
        loop {
            if !frames.wait_due(&pacer) {
                return;
            }
            match reader.read(|at| {
                if !frames.is_alive() {
                    Step::Stop
                } else if pacer.accept(looped + at, frames.interval()) {
                    Step::Keep
                } else {
                    Step::Skip
                }
            }) {
                Ok(Some((at, texture))) => {
                    if let Some(ready) = ready.take()
                        && ready.send(Ok(reader.pool.grid(texture.get(), bt709))).is_err()
                    {
                        return;
                    }
                    let size = pool::size_of(texture.get());
                    if frames.send((looped + at, (texture, size))).is_err() {
                        return;
                    }
                }
                Ok(None) => break,
                Err(error) => return drop(ready.map(|ready| ready.send(Err(error)))),
            }
        }
        if !frames.is_alive() {
            return;
        }
        if !reader.saw_sample {
            return drop(ready.map(|ready| ready.send(Err("no video frame".into()))));
        }
        // A zero-span pass (still clip / zero duration) cannot advance loop timestamps; stop once shown.
        if reader.end.is_zero() {
            return;
        }
        looped += reader.end;
        if reader.rewind().is_err() {
            return;
        }
    }
}

/// BT.709 in limited range, as `shaders.hlsl`'s `surface_fragment` draws it.
fn bt709(y: f32, cb: f32, cr: f32) -> [f32; 3] {
    let luma = (y - 16.) * (255. / 219.);
    let (cb, cr) = ((cb - 128.) * (255. / 224.), (cr - 128.) * (255. / 224.));
    [luma + 1.5748 * cr, luma - 0.1873 * cb - 0.4681 * cr, luma + 1.8556 * cb]
}
