//! The page's background, a view of its own: the theme's ground, or the image or video its stage names. A video
//! frame redraws only this view; the screen over it is a sibling.

mod ground;
mod picture;
mod video;

use std::{
    mem,
    path::Path,
    sync::Arc,
    time::{Duration, Instant},
};

use gpui_kit::{
    AppContext, Bounds, Context, Corners, EventEmitter, Hsla, IntoElement, Pixels, Render, RenderImage, Styled, Subscription, Task, Window,
    canvas, fill, px, size,
};
use tweak_theme::accent_of;

use super::{Current, Media, Picked, tokens};
pub(crate) use ground::paint_grid;
use picture::Picture;
use video::{Cap, Playing, Surface};

/// A blur dragged on its slider or a window being resized settles before the file is read again.
const SETTLE: Duration = Duration::from_millis(120);
/// The element state keeping the theme's own ground.
const GROUND: &str = "ground";

/// Emits `Picked` for every new file: its palette, or none if it cannot be shown.
pub struct Stage {
    /// The media the theme names, shown or being opened.
    media: Option<Media<Hsla>>,
    cap: Cap,
    drawn: Drawn,
    /// The file `drawn` shows, and whether as a video.
    source: Option<Source>,
    /// A new file is being opened: until its `Picked`, the stage shows the ground or the file before.
    opening: bool,
    _load: Option<Task<()>>,
    _pace: Option<Task<()>>,
    _watch: [Subscription; 3],
}

type Source = (Arc<str>, bool);

enum Drawn {
    Nothing,
    Picture(Picture),
    Video(Playing),
}

impl EventEmitter<Picked> for Stage {}

impl Stage {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let watch = [
            cx.observe_global_in::<Current>(window, |stage, window, cx| stage.sync(window, cx)),
            cx.observe_window_visibility(window, |stage, _, window, cx| stage.pace(window, cx)),
            cx.observe_window_bounds(window, |stage, window, cx| stage.refit(window, cx)),
        ];
        let mut stage = Self {
            media: None,
            cap: Cap::new(15),
            drawn: Drawn::Nothing,
            source: None,
            opening: false,
            _load: None,
            _pace: None,
            _watch: watch,
        };
        stage.sync(window, cx);
        stage
    }

    /// A new file is being opened; its `Picked` comes once it shows, or cannot.
    pub fn opening(&self) -> bool {
        self.opening
    }

    /// Follows the theme: a new file is opened, a new blur made again, a new dim only drawn.
    fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let wanted = tokens(cx).stage.media.clone();
        let prev_fps = self.media.as_ref().map(|media| media.fps);
        let next_fps = wanted.as_ref().map(|media| media.fps);
        if let Some(media) = &wanted {
            self.cap.set(media.fps);
        }
        let made_of = |media: &Option<Media<Hsla>>| media.as_ref().map(|media| (source(media), if media.video { 0. } else { media.blur }));
        let remake = made_of(&wanted) != made_of(&self.media);
        self.media = wanted;
        if !remake {
            if prev_fps != next_fps && matches!(self.drawn, Drawn::Video(_)) {
                self._pace = None;
                self.pace(window, cx);
            }
            return;
        }
        match self.media.clone() {
            Some(media) => self.load(media, window, cx),
            None => {
                self._load = None;
                self.opening = false;
                self.show(Drawn::Nothing, None, window, cx);
            }
        }
    }

    /// A new file is read at once and keeps the old one shown until it is; a remake of the one shown waits for the
    /// input to settle.
    fn load(&mut self, media: Media<Hsla>, window: &mut Window, cx: &mut Context<Self>) {
        let source = source(&media);
        let fresh = self.source.as_ref() != Some(&source);
        self.opening = fresh;
        let (scale, area) = (window.scale_factor(), area(window));
        // Read here: the window's GPU, which a decoder needs, is the UI thread's.
        let device = video::device(window);
        let cap = self.cap.clone();
        self._load = Some(cx.spawn_in(window, async move |stage, cx| {
            if !fresh {
                cx.background_executor().timer(SETTLE).await;
            }
            let path = media.path.clone();
            let (drawn, accent) = if media.video {
                match cx.background_spawn(async move { video::open(Path::new(&*path), device, cap) }).await {
                    Ok((playing, thumbnail)) => (Drawn::Video(playing), Some(accent_of(&thumbnail))),
                    Err(error) => (Drawn::Nothing, err(error)),
                }
            } else {
                let blur = media.blur * scale;
                match cx.background_spawn(async move { picture::make(Path::new(&*path), blur, area, fresh) }).await {
                    Ok((picture, accent)) => (Drawn::Picture(picture), accent),
                    Err(error) => (Drawn::Nothing, err(error)),
                }
            };
            stage
                .update_in(cx, |stage, window, cx| {
                    let shown = !matches!(drawn, Drawn::Nothing);
                    // A remake that failed keeps what it was to replace.
                    if fresh || shown {
                        stage.show(drawn, shown.then_some(source), window, cx);
                    }
                    if fresh {
                        stage.opening = false;
                        cx.emit(Picked { media: media.path, accent: accent.flatten() });
                    }
                })
                .ok();
        }));
    }

    fn show(&mut self, drawn: Drawn, source: Option<Source>, window: &mut Window, cx: &mut Context<Self>) {
        // An image left in the atlas stays there until the window closes.
        if let Drawn::Picture(old) = mem::replace(&mut self.drawn, drawn) {
            let _ = window.drop_image(old.image);
        }
        self.source = source;
        self._pace = None;
        self.pace(window, cx);
        // The window may have grown while it was made.
        self.refit(window, cx);
        cx.notify();
    }

    /// Plays while the window is shown: a hidden one draws no frame.
    fn pace(&mut self, window: &Window, cx: &mut Context<Self>) {
        if !matches!(self.drawn, Drawn::Video(_)) || !window.is_visible() {
            self._pace = None;
            return;
        }
        if self._pace.is_some() {
            return;
        }
        self._pace = Some(cx.spawn(async move |stage, cx| {
            let mut last = Instant::now();
            loop {
                let now = Instant::now();
                let elapsed = now - last;
                last = now;
                let Ok(Some(wait)) = stage.update(cx, |stage, cx| stage.advance(elapsed, cx)) else { return };
                cx.background_executor().timer(wait).await;
            }
        }));
    }

    fn advance(&mut self, elapsed: Duration, cx: &mut Context<Self>) -> Option<Duration> {
        let (Drawn::Video(playing), Some(media)) = (&mut self.drawn, &self.media) else { return None };
        let interval = Duration::from_secs(1) / media.fps.max(1);
        if playing.advance(elapsed, interval) {
            cx.notify();
        }
        playing.wait(interval)
    }

    /// Makes the picture again for a window grown past it; a video being opened instead is left to open.
    fn refit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let (Drawn::Picture(picture), Some(media)) = (&self.drawn, &self.media)
            && !media.video
            && !picture.serves(area(window))
        {
            self.load(media.clone(), window, cx);
        }
    }
}

fn source(media: &Media<Hsla>) -> Source {
    (media.path.clone(), media.video)
}

/// The window's size in device px.
fn area(window: &Window) -> (f32, f32) {
    let (size, scale) = (window.viewport_size(), window.scale_factor());
    (size.width.as_f32() * scale, size.height.as_f32() * scale)
}

fn err<T>(error: String) -> Option<T> {
    eprintln!("stage media not shown: {error}");
    None
}

impl Render for Stage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = tokens(cx).stage.clone();
        let dim = look.media.as_ref().map(|media| media.dim);
        let drawn = match (&dim, &mut self.drawn) {
            (None, _) => Draw::Ground,
            (Some(_), Drawn::Picture(picture)) => Draw::Picture(picture.image.clone(), picture.size),
            (Some(_), Drawn::Video(playing)) => {
                playing.current().map_or(Draw::Base, |(held, size)| Draw::Surface(video::surface(held), *size))
            }
            (Some(_), Drawn::Nothing) => Draw::Base,
        };
        canvas(
            |_, _, _| (),
            move |bounds: Bounds<Pixels>, _, window, _| {
                if let Draw::Ground = drawn {
                    return ground::paint(GROUND.into(), &look, bounds, window);
                }
                ground::release(GROUND.into(), window);
                match drawn {
                    Draw::Ground => {}
                    Draw::Base => return window.paint_quad(fill(bounds, look.base)),
                    Draw::Picture(image, size) => {
                        if window.paint_image(bounds, cover(bounds, size), Corners::default(), image, 0, false).is_err() {
                            window.paint_quad(fill(bounds, look.base));
                        }
                    }
                    Draw::Surface(surface, size) => video::paint(window, cover(bounds, size), surface),
                }
                if let Some(dim) = dim.filter(|dim| dim.a > 0.) {
                    window.paint_quad(fill(bounds, dim));
                }
            },
        )
        .size_full()
    }
}

enum Draw {
    Ground,
    Base,
    Picture(Arc<RenderImage>, (u32, u32)),
    Surface(Surface, (u32, u32)),
}

/// `size` scaled to cover `bounds`, centered.
fn cover(bounds: Bounds<Pixels>, (width, height): (u32, u32)) -> Bounds<Pixels> {
    let (width, height) = (width as f32, height as f32);
    let scale = (bounds.size.width.as_f32() / width).max(bounds.size.height.as_f32() / height);
    Bounds::centered_at(bounds.center(), size(px(width * scale), px(height * scale)))
}

#[cfg(test)]
mod tests {
    use gpui_kit::point;

    use super::*;

    #[test]
    fn a_picture_covers_its_box_centred() {
        let bounds = Bounds::new(point(px(10.), px(20.)), size(px(340.), px(190.)));
        let wide = cover(bounds, (1920, 1080));
        assert_eq!((wide.center(), wide.size.width), (bounds.center(), px(340.)));
        assert!(wide.size.height >= px(190.));
        assert_eq!(cover(bounds, (100, 400)).size, size(px(340.), px(1360.)));
    }
}
