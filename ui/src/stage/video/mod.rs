//! A video stage's frames: decoded on a thread of their own, a few ahead, looping; the stage paces and places them.
//! The decoders are the `video` feature's: AVFoundation on macOS, Media Foundation on Windows; without one, a video
//! stage shows its base.

#[cfg(all(feature = "video", target_os = "macos"))]
#[path = "mac.rs"]
mod platform;
#[cfg(all(feature = "video", windows))]
#[path = "win/mod.rs"]
mod platform;
#[cfg(not(all(feature = "video", any(target_os = "macos", windows))))]
mod platform {
    use std::{convert::Infallible, path::Path, sync::mpsc::Sender};

    use gpui_kit::{Bounds, Pixels, Window};

    // No decoder: no frame is ever made.
    pub type Held = Infallible;
    pub type Device = Infallible;
    pub struct Surface;

    pub fn device(_: &Window) -> Option<Device> {
        None
    }

    pub fn surface(held: &Held) -> Surface {
        match *held {}
    }

    pub fn paint(_: &mut Window, _: Bounds<Pixels>, _: Surface) {}

    pub fn decode(_: &Path, device: Device, _: super::Sink, _: Sender<Result<Vec<[u8; 3]>, String>>) {
        match device {}
    }
}

use std::{
    path::Path,
    sync::mpsc::{self, Receiver, SyncSender, TryRecvError},
    thread,
    time::Duration,
};

pub(super) use platform::{Device, Surface, device, paint, surface};

/// A decoded frame on the window's GPU and its size; dropped, it goes back to its decoder.
pub(super) type Frame = (platform::Held, (u32, u32));
/// Where a decoder sends its frames, each with when it is due.
type Sink = SyncSender<(Duration, Frame)>;

/// Decoded frames waiting to be drawn.
const AHEAD: usize = 3;

/// Opens a video file, waiting for its first frame: frames to pace, and that frame's thumbnail for `accent: auto`.
/// Called off the UI thread; the decoder ends when the frames are dropped.
pub(super) fn open(path: &Path, device: Option<Device>) -> Result<(Playing, Vec<[u8; 3]>), String> {
    let device = device.ok_or("no video decoder on this window")?;
    let path = path.to_owned();
    let (frames, receiver) = mpsc::sync_channel(AHEAD);
    let (ready, first) = mpsc::channel();
    thread::Builder::new()
        .name("stage video".into())
        .spawn(move || platform::decode(&path, device, frames, ready))
        .map_err(|e| e.to_string())?;
    let thumbnail = first.recv().map_err(|_| "no video frame".to_string())??;
    Ok((Playing::new(receiver), thumbnail))
}

/// A grid of an NV12 picture's pixels; `rgb` turns a luma and chroma triple (0 to 255) into a color as the
/// platform's surface shader does, so the accent matches what is drawn.
///
/// # Safety
/// The planes hold a picture of `size`: the luma's rows `luma_row` bytes apart, the chroma at half size, two bytes a
/// sample, its rows `chroma_row` apart.
#[cfg_attr(not(all(feature = "video", any(target_os = "macos", windows))), expect(dead_code))]
unsafe fn grid(
    luma: *const u8,
    luma_row: usize,
    chroma: *const u8,
    chroma_row: usize,
    (width, height): (u32, u32),
    rgb: impl Fn(f32, f32, f32) -> [f32; 3],
) -> Vec<[u8; 3]> {
    // Samples a side.
    const GRID: usize = 32;
    let (width, height) = (width as usize, height as usize);
    let mut pixels = Vec::with_capacity(GRID * GRID);
    for (x, y) in (0..GRID).flat_map(|row| (0..GRID).map(move |col| (col * width / GRID, row * height / GRID))) {
        let at = y / 2 * chroma_row + x / 2 * 2;
        // SAFETY: x < width and y < height, inside the planes the caller vouches for.
        let (l, cb, cr) = unsafe { (*luma.add(y * luma_row + x), *chroma.add(at), *chroma.add(at + 1)) };
        pixels.push(rgb(l as f32, cb as f32, cr as f32).map(|v| v.round().clamp(0., 255.) as u8));
    }
    pixels
}

/// The frames a decoder thread sends.
struct Playback<F> {
    frames: Receiver<(Duration, F)>,
    held: Option<(Duration, F)>,
    /// The decoder has stopped: a file it could not read on.
    ended: bool,
}

impl<F> Playback<F> {
    /// The newest frame due by `played`, if a new one is; never blocks.
    fn frame(&mut self, played: Duration) -> Option<F> {
        let mut newest = None;
        loop {
            let (at, frame) = match self.held.take().ok_or(TryRecvError::Empty).or_else(|_| self.frames.try_recv()) {
                Ok(next) => next,
                Err(gone) => {
                    self.ended = gone == TryRecvError::Disconnected;
                    break;
                }
            };
            if at > played {
                self.held = Some((at, frame));
                break;
            }
            newest = Some(frame);
        }
        newest
    }

    /// When the frame after the last one taken is due, zero while none is decoded yet; `None` once none will come.
    fn next_due(&self) -> Option<Duration> {
        match &self.held {
            Some((at, _)) => Some(*at),
            None => (!self.ended).then_some(Duration::ZERO),
        }
    }
}

/// The longest wait: a cap or a slow video still wakes this often.
const STEP: Duration = Duration::from_millis(100);
/// The most a wake counts: a longer one is a stall, not caught up.
const STALL: Duration = Duration::from_millis(250);
/// The shortest wait between frames, and the wait while the decoder has none ready.
const POLL: Duration = Duration::from_millis(8);

/// Frames held only until a newer one is drawn: a scene, drawn or replayed, holds the newest alone, so a decoder may
/// reuse an older one's texture.
pub(super) struct Playing<F = Frame> {
    frames: Playback<F>,
    played: Duration,
    /// The frame drawn, the one taken to draw next, and the newest due, held by the cap.
    shown: Option<F>,
    next: Option<F>,
    due: Option<F>,
    /// When the last frame was taken, on the cap's grid.
    taken: Option<Duration>,
}

impl<F> Playing<F> {
    fn new(frames: Receiver<(Duration, F)>) -> Self {
        let frames = Playback { frames, held: None, ended: false };
        Self { frames, played: Duration::ZERO, shown: None, next: None, due: None, taken: None }
    }

    /// Plays on by `elapsed`, and takes the frame due unless the last one taken is still to be drawn or the cap,
    /// a frame each `interval`, holds it; true for a new one. The decoder is drained either way: it decodes ahead
    /// only a few frames.
    pub(super) fn advance(&mut self, elapsed: Duration, interval: Duration) -> bool {
        self.played += elapsed.min(STALL);
        if let Some(frame) = self.frames.frame(self.played) {
            self.due = Some(frame);
        }
        if self.next.is_some() || self.opens(interval).is_some_and(|at| self.played < at) {
            return false;
        }
        self.next = self.due.take();
        if self.next.is_some() {
            // A wake a little late keeps the grid, so a cap at the video's own rate drops none; a stall, or a video
            // slower than the cap, moves it to now.
            self.taken = Some(self.opens(interval).filter(|&at| self.played < at + interval / 2).unwrap_or(self.played));
        }
        self.next.is_some()
    }

    /// `None` once the video has ended and its last frame is taken.
    pub(super) fn wait(&self, interval: Duration) -> Option<Duration> {
        // A frame held by the cap is taken when it opens; one held behind a frame not yet drawn, at the next poll,
        // even once the decoder has ended.
        let held = self.due.is_some().then(|| self.opens(interval).filter(|_| self.next.is_none()).unwrap_or(self.played));
        let at = [self.frames.next_due(), held].into_iter().flatten().min()?;
        Some(at.saturating_sub(self.played).clamp(POLL, STEP))
    }

    /// When the cap lets the next frame be taken.
    fn opens(&self, interval: Duration) -> Option<Duration> {
        self.taken.map(|taken| taken + interval)
    }

    /// The frame to draw: the last one taken.
    pub(super) fn current(&mut self) -> Option<&F> {
        if let Some(next) = self.next.take() {
            self.shown = Some(next);
        }
        self.shown.as_ref()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: Duration = Duration::from_nanos(33_333_333);

    /// Plays a second of a 30 fps video, decoded `AHEAD` frames past the last one taken, every wake a millisecond
    /// late: the frames drawn, and how far the decoder trails the clock.
    fn play(fps: u32) -> (usize, Duration) {
        let (decoder, frames) = mpsc::sync_channel(AHEAD);
        let (mut playing, interval) = (Playing::new(frames), Duration::from_secs(1) / fps);
        let (mut decoded, mut drawn, mut at, mut elapsed) = (0, 0, Duration::ZERO, Duration::ZERO);
        while at < Duration::from_secs(1) {
            while decoder.try_send((FRAME * decoded, ())).is_ok() {
                decoded += 1;
            }
            if playing.advance(elapsed, interval) {
                drawn += 1;
                playing.current();
            }
            elapsed = playing.wait(interval).unwrap() + Duration::from_millis(1);
            at += elapsed;
        }
        (drawn, at.saturating_sub(FRAME * decoded))
    }

    #[test]
    fn a_cap_draws_its_rate_and_one_at_the_video_rate_drops_none() {
        assert_eq!([1, 15, 30, 60].map(|fps| play(fps).0), [1, 15, 30, 30]);
    }

    #[test]
    fn a_low_cap_keeps_the_decoder_in_time() {
        assert!(play(1).1 < FRAME);
    }

    #[test]
    fn a_playback_keeps_a_frame_not_due_and_ends_with_its_decoder() {
        let (sender, frames) = mpsc::sync_channel(4);
        let mut playback = Playback { frames, held: None, ended: false };
        let ms = Duration::from_millis;
        for at in [0, 40, 80] {
            sender.send((ms(at), at)).unwrap();
        }
        assert_eq!(playback.frame(ms(50)), Some(40));
        assert_eq!(playback.next_due(), Some(ms(80)));
        drop(sender);
        assert_eq!(playback.frame(ms(100)), Some(80));
        assert_eq!((playback.frame(ms(200)), playback.next_due()), (None, None));
    }

    #[test]
    fn a_decoder_ending_before_a_draw_still_shows_its_last_frame() {
        let (decoder, frames) = mpsc::sync_channel(AHEAD);
        let mut playing = Playing::new(frames);
        decoder.send((Duration::ZERO, 0)).unwrap();
        assert!(playing.advance(Duration::ZERO, FRAME));
        decoder.send((FRAME, 1)).unwrap();
        drop(decoder);
        // Frame 0 is still to be drawn: frame 1 waits behind it.
        assert!(!playing.advance(FRAME, FRAME));
        assert!(playing.wait(FRAME).is_some());
        assert_eq!(playing.current(), Some(&0));
        assert!(playing.advance(Duration::ZERO, FRAME));
        assert_eq!(playing.current(), Some(&1));
        assert_eq!(playing.wait(FRAME), None);
    }
}
