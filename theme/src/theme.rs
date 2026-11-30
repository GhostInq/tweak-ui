//! What a theme resolves to, as plain data. Colors that are drawn every frame are generic, so an adapter converts
//! them once into its renderer's type (`map`).

use std::sync::Arc;

use crate::{color::Rgba, knobs::Motion, style::Character};

/// A color role of a control: its fill, the fill on hover, the text on the fill, the text on the page, a wash, an outline.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tone<C = Rgba> {
    pub base: C,
    pub hover: C,
    pub fg: C,
    pub ink: C,
    pub soft: C,
    pub soft_hover: C,
    pub edge: C,
}

impl<C: Copy> Tone<C> {
    pub fn map<D>(&self, f: impl Fn(C) -> D) -> Tone<D> {
        Tone {
            base: f(self.base),
            hover: f(self.hover),
            fg: f(self.fg),
            ink: f(self.ink),
            soft: f(self.soft),
            soft_hover: f(self.soft_hover),
            edge: f(self.edge),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Accent,
    Neutral,
    Success,
    Warning,
    Danger,
    Info,
}

/// Every fill is a face (`Material`, by `surface`) or one of these washes over whatever is beneath, so it reads the same
/// on any face; only a control's own mark (a solid fill, a thumb, a tick) is opaque.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette<C = Rgba> {
    pub accent: Tone<C>,
    pub neutral: Tone<C>,
    pub success: Tone<C>,
    pub warning: Tone<C>,
    pub danger: Tone<C>,
    pub info: Tone<C>,
    /// The page under a control over art: media's one exception, opaque enough for its caption.
    pub scrim: C,
    pub text_1: C,
    pub text_2: C,
    pub text_3: C,
    /// Disabled text, separators.
    pub text_4: C,
    pub stroke_1: C,
    pub stroke_2: C,
    pub stroke_3: C,
    pub hover: C,
    /// A selected row.
    pub selected: C,
    /// A well: what is sunk into a panel (a field, a sidebar, a code block), a wash of black over any face.
    pub sunken: C,
    /// Told apart, none standing for anything: a chart's series, a storage bar's kinds. As light as each other.
    pub series: [C; SERIES],
    /// A switch's or slider's knob.
    pub thumb: C,
}

/// How many colors `Palette::series` has.
pub const SERIES: usize = 8;

impl<C: Copy> Palette<C> {
    pub fn tone(&self, role: Role) -> Tone<C> {
        match role {
            Role::Accent => self.accent,
            Role::Neutral => self.neutral,
            Role::Success => self.success,
            Role::Warning => self.warning,
            Role::Danger => self.danger,
            Role::Info => self.info,
        }
    }

    pub fn map<D: Copy>(&self, f: impl Fn(C) -> D) -> Palette<D> {
        Palette {
            accent: self.accent.map(&f),
            neutral: self.neutral.map(&f),
            success: self.success.map(&f),
            warning: self.warning.map(&f),
            danger: self.danger.map(&f),
            info: self.info.map(&f),
            scrim: f(self.scrim),
            text_1: f(self.text_1),
            text_2: f(self.text_2),
            text_3: f(self.text_3),
            text_4: f(self.text_4),
            stroke_1: f(self.stroke_1),
            stroke_2: f(self.stroke_2),
            stroke_3: f(self.stroke_3),
            hover: f(self.hover),
            selected: f(self.selected),
            sunken: f(self.sunken),
            series: self.series.map(&f),
            thumb: f(self.thumb),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shadow {
    pub x: f32,
    pub y: f32,
    pub blur: f32,
    pub spread: f32,
    pub color: Rgba,
}

/// CSS `backdrop-filter`, with glass's liquid edge; px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Backdrop {
    pub blur: f32,
    pub saturation: f32,
    pub refraction: f32,
    pub rim: f32,
}

/// A surface as drawn, resolved once.
#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    pub fill: Rgba,
    pub stroke: Rgba,
    pub shadows: Vec<Shadow>,
    pub backdrop: Option<Backdrop>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Material {
    pub panel: Face,
    pub pop: Face,
    /// The window's chrome: a panel's fill and backdrop, without its liquid edge or shadow, so bars and panels are one
    /// material.
    pub bar: Face,
}

/// A soft ellipse of color on the stage; positions and radii are fractions of the window.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blob<C = Rgba> {
    pub at: (f32, f32),
    pub radii: (f32, f32),
    pub color: C,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Pattern<C = Rgba> {
    Dots { step: f32, color: C },
    Grid { step: f32, color: C },
}

/// An image or video on the stage, under `dim`, the page's color.
#[derive(Clone, Debug, PartialEq)]
pub struct Media<C = Rgba> {
    pub path: Arc<str>,
    pub video: bool,
    /// px, an image's only.
    pub blur: f32,
    /// A video's frames a second, at most.
    pub fps: u32,
    pub dim: C,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StageLook<C = Rgba> {
    pub base: C,
    pub pattern: Option<Pattern<C>>,
    pub blobs: Vec<Blob<C>>,
    pub media: Option<Media<C>>,
}

impl<C: Copy> StageLook<C> {
    pub fn map<D>(&self, f: impl Fn(C) -> D) -> StageLook<D> {
        StageLook {
            base: f(self.base),
            pattern: self.pattern.map(|pattern| match pattern {
                Pattern::Dots { step, color } => Pattern::Dots { step, color: f(color) },
                Pattern::Grid { step, color } => Pattern::Grid { step, color: f(color) },
            }),
            blobs: self.blobs.iter().map(|blob| Blob { at: blob.at, radii: blob.radii, color: f(blob.color) }).collect(),
            media: self.media.as_ref().map(|media| Media {
                path: media.path.clone(),
                video: media.video,
                blur: media.blur,
                fps: media.fps,
                dim: f(media.dim),
            }),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Radius {
    Sm,
    Base,
    Lg,
    Xl,
    Full,
}

/// Sizes as the knobs and the style set them, px.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    pub(crate) unit: f32,
    pub(crate) text: f32,
    pub(crate) body: f32,
    pub(crate) radius: f32,
    pub(crate) pills: bool,
}

impl Metrics {
    /// `n` density units: paddings and gaps.
    pub fn u(&self, n: f32) -> f32 {
        n * self.unit
    }

    /// A text step named by its size at the style's body.
    pub fn text(&self, step: f32) -> f32 {
        step / self.body * self.text
    }

    pub fn radius(&self, step: Radius) -> f32 {
        let k = match step {
            Radius::Sm => 0.4,
            Radius::Base => 0.5,
            Radius::Lg => 0.75,
            Radius::Xl => 1.,
            Radius::Full if self.pills => return 9999.,
            Radius::Full => 1.,
        };
        self.radius * k
    }
}

/// Everything a renderer needs; made once per change.
#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    pub dark: bool,
    pub character: Character,
    pub metrics: Metrics,
    pub font: Arc<str>,
    pub mono: Arc<str>,
    pub fallbacks: Vec<Arc<str>>,
    pub palette: Palette,
    pub material: Material,
    /// Under a switch's or slider's knob; a face's shadows are in its `Face`.
    pub thumb_shadow: Shadow,
    pub stage: StageLook,
    /// A pop points at its target with a nose.
    pub nose: bool,
    /// How much of what moves moves: none snaps, reduced fades only, full also slides.
    pub motion: Motion,
}
