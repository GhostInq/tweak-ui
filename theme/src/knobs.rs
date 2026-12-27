//! What a user turns: the whole theme is these few values, kept as JSON.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::{
    accent::{Accent, Picked},
    color::Oklch,
};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Knobs {
    pub accent: Accent,
    pub mode: Mode,
    /// How strongly text, strokes and washes stand off the page: 1 is the web's.
    pub contrast: f32,
    /// The page's lightness off the mode's default: below 0 toward black in dark, white in light.
    pub ground: f32,
    /// How far panels stand off the page: 1 is the web's, 0 a panel the page's own color.
    pub lift: f32,
    /// How much of the accent's hue the greys take, 0 to 1.
    pub tint: f32,
    pub surface: Surface,
    /// How much a translucent face's own color covers the stage behind it, 0 to 1: a dim in dark, a mist in light.
    pub veil: f32,
    /// px of blur behind a translucent face.
    pub frost: f32,
    /// px glass bends at its edge.
    pub lens: f32,
    /// `veil` and `frost` of what opens over the page (menus, the tweaks, dialogs): their text sits over anything.
    pub pop_veil: f32,
    pub pop_frost: f32,
    /// `lift` of what opens over the page: 1 the web's step, 0 a pop the page's own color.
    pub pop_lift: f32,
    pub density: Density,
    /// Radius of the largest step, px; every other step is a fraction of it.
    pub radius: f32,
    /// Body text, px; every other text step scales with it.
    pub text: f32,
    pub font: Arc<str>,
    pub mono: Arc<str>,
    /// Families tried in order for a glyph `font` and `mono` lack, one for each script they do not cover (Cyrillic, han):
    /// a renderer shapes a run with the one face it is given, so without them the platform picks.
    pub fallbacks: Vec<Arc<str>>,
    pub style: Style,
    /// What a HUD sets in capitals: all its text, or only its captions (buttons, tabs, tags, eyebrows) and not the names.
    pub caps: Caps,
    pub stage: Stage,
    pub decor: Decor,
    /// The file an `image` or `video` stage shows.
    pub media: Option<Arc<str>>,
    /// px of blur over an image stage.
    pub blur: f32,
    /// How much of the page's color covers the media, 0 to 1.
    pub dim: f32,
    /// Host artwork starts sharp without changing a custom image's treatment.
    pub art_blur: f32,
    pub art_dim: f32,
    /// The frames a video stage draws a second, at most; one over it is decoded, not drawn.
    pub fps: f32,
    /// A pop points at its target with a nose; off, none does.
    pub nose: bool,
    /// How a popup comes out of what it was opened from, at full motion.
    pub popup: Popup,
    pub motion: Motion,
}

impl Default for Knobs {
    fn default() -> Self {
        let (style, caps) = (Style::Soft, Caps::All);
        Self {
            accent: Accent::default(),
            mode: Mode::Dark,
            contrast: 1.,
            ground: 0.,
            lift: 1.,
            tint: 1.,
            surface: Surface::Flat,
            veil: 0.4,
            frost: 4.,
            lens: 12.,
            pop_veil: 0.82,
            pop_frost: 14.,
            pop_lift: 1.,
            density: Density::Comfortable,
            radius: 16.,
            text: crate::Character::of(style, caps).body,
            font: SYSTEM_FONT.into(),
            mono: "JetBrains Mono".into(),
            fallbacks: Vec::new(),
            style,
            caps,
            stage: Stage::Clean,
            decor: Decor::None,
            media: None,
            blur: 24.,
            dim: 0.5,
            art_blur: 0.,
            art_dim: 0.36,
            fps: 30.,
            nose: true,
            popup: Popup::Pour,
            motion: Motion::Full,
        }
    }
}

/// Source colors set by hand when a knob is not enough; the palette, the faces and the stage derive from them, so
/// one reaches everything that draws it. The page's replaces `ground`.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Overrides {
    pub page: Option<Oklch>,
    pub text: Option<Oklch>,
    pub success: Option<Oklch>,
    pub warning: Option<Oklch>,
    pub danger: Option<Oklch>,
    pub info: Option<Oklch>,
}

/// The platform's UI face, as CSS names it.
pub const SYSTEM_FONT: &str = "system-ui";

pub const RADIUS: (f32, f32) = (0., 28.);
pub const TEXT: (f32, f32) = (12., 19.);
pub const CONTRAST: (f32, f32) = (0.6, 1.4);
pub(crate) const DARK_PAGE: f32 = 0.155;
pub const GROUND: (f32, f32) = (-DARK_PAGE, 0.15);
pub const LIFT: (f32, f32) = (0., 1.5);
pub const VEIL: (f32, f32) = (0., 1.);
pub const FROST: (f32, f32) = (0., 32.);
pub const LENS: (f32, f32) = (0., 40.);
pub const BLUR: (f32, f32) = (0., 48.);
pub const FPS: (f32, f32) = (1., 60.);

/// The options of a knob in the order a picker shows them.
pub trait Choices: Copy + PartialEq + 'static {
    const ALL: &'static [Self];
    fn label(self) -> &'static str;
}

macro_rules! choices {
    ($name:ident { $($variant:ident => $label:literal),+ $(,)? }) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "lowercase")]
        pub enum $name { $($variant),+ }

        impl Choices for $name {
            const ALL: &'static [Self] = &[$(Self::$variant),+];
            fn label(self) -> &'static str {
                match self { $(Self::$variant => $label),+ }
            }
        }
    };
}

choices!(Mode { Dark => "Dark", Light => "Light" });
choices!(Surface { Flat => "Flat", Subtle => "Subtle", Glass => "Glass" });
choices!(Density { Compact => "Compact", Comfortable => "Comfy", Spacious => "Spacious" });
choices!(Style { Soft => "Soft", Hud => "HUD" });
choices!(Caps { All => "All", Captions => "Captions" });
choices!(Motion { None => "None", Reduced => "Reduced", Full => "Full" });
choices!(Popup { Fade => "Fade", Rise => "Rise", Pour => "Pour" });
choices!(Stage { Plain => "Plain", Clean => "Clean", Noisy => "Noisy", Grid => "Grid", Image => "Image", Video => "Video", Artwork => "Artwork", Snow => "Snow" });

/// Page decorations, independent of the background and of how the look was selected.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Decor {
    None,
    NewYear,
}

impl Stage {
    /// A stage with its own lighting overrides the mode without changing the user's choice.
    pub fn fixed_mode(self) -> Option<Mode> {
        match self {
            Self::Snow => Some(Mode::Dark),
            _ => None,
        }
    }
}

impl Knobs {
    pub fn stage_media(&self) -> Option<crate::MediaSource> {
        match self.stage {
            Stage::Image => self.media.clone().map(crate::MediaSource::Image),
            Stage::Video => self.media.clone().map(crate::MediaSource::Video),
            Stage::Artwork => Some(crate::MediaSource::Artwork),
            _ => None,
        }
    }

    pub fn stage_blur(&self) -> f32 {
        if self.stage == Stage::Artwork { self.art_blur } else { self.blur }
    }

    pub fn stage_dim(&self) -> f32 {
        if self.stage == Stage::Artwork { self.art_dim } else { self.dim }
    }

    /// Moves to `stage`. A picture is no clip: from `image` to `video` or back drops the file, any other stage keeps it.
    pub fn set_stage(&mut self, stage: Stage) {
        if matches!((self.stage, stage), (Stage::Image, Stage::Video) | (Stage::Video, Stage::Image)) {
            self.media = None;
        }
        self.stage = stage;
    }

    /// The accent drawn: `auto` takes what the media on the stage suggested.
    pub fn accent_color(&self, picked: Option<&Picked>) -> Oklch {
        self.accent.color(picked.filter(|picked| self.stage_media().as_ref() == Some(&picked.media)).and_then(|picked| picked.accent))
    }
}

impl Density {
    /// px of one spacing unit: paddings and gaps follow it, control heights do not.
    pub fn unit(self) -> f32 {
        match self {
            Self::Compact => 3.,
            Self::Comfortable => 4.,
            Self::Spacious => 5.,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_partial_file_fills_the_rest_with_defaults() {
        let knobs: Knobs = serde_json::from_str(r#"{ "mode": "light", "radius": 4 }"#).unwrap();
        assert_eq!(knobs, Knobs { mode: Mode::Light, radius: 4., ..Knobs::default() });
    }

    #[test]
    fn a_file_stays_across_stages_but_not_between_image_and_video() {
        let mut knobs = Knobs { stage: Stage::Image, media: Some("/a.png".into()), ..Knobs::default() };
        knobs.set_stage(Stage::Clean);
        knobs.set_stage(Stage::Image);
        assert!(knobs.stage_media().is_some());
        knobs.set_stage(Stage::Video);
        assert_eq!((knobs.stage, knobs.media), (Stage::Video, None));
    }

    #[test]
    fn knobs_survive_json() {
        let knobs = Knobs { surface: Surface::Glass, stage: Stage::Grid, ..Knobs::default() };
        assert_eq!(serde_json::from_str::<Knobs>(&serde_json::to_string(&knobs).unwrap()).unwrap(), knobs);
    }
}
