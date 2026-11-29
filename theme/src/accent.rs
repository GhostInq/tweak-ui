//! The accent knob: a color, or `auto`, the one the stage's media suggests.

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::color::Oklch;

/// Periwinkle, cyan, amber, emerald, rose, lime.
pub const ACCENTS: [u32; 6] = [0x7C86F8, 0x22D3EE, 0xF59E0B, 0x34D399, 0xF43F5E, 0xC6FF3D];

/// As a file writes it: `"auto"`, or a color as `Oklch` reads one.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Accent {
    Auto(Auto),
    Set(Oklch),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Auto {
    Auto,
}

impl Accent {
    pub const AUTO: Self = Self::Auto(Auto::Auto);

    /// The color drawn: `auto` is `suggested`, the first preset until there is one.
    pub fn color(self, suggested: Option<Oklch>) -> Oklch {
        match self {
            Self::Set(color) => color,
            Self::Auto(_) => suggested.unwrap_or_else(first),
        }
    }
}

impl Default for Accent {
    fn default() -> Self {
        Self::Set(first())
    }
}

fn first() -> Oklch {
    Oklch::from_hex(ACCENTS[0])
}

/// What a stage's media suggested for `auto`, named by its file: it counts only while that file is on the stage.
#[derive(Clone, Debug, PartialEq)]
pub struct Picked {
    pub media: Arc<str>,
    pub accent: Option<Oklch>,
}

const BINS: usize = 24;
/// Below it a pixel is grey: its hue is noise.
const VIVID: f32 = 0.04;

/// The hue a picture's vivid pixels share most, chroma weighing in, as an accent; `None` for a grey picture.
pub fn accent_of(pixels: &[[u8; 3]]) -> Option<Oklch> {
    // Per hue bin: weight, then weighted L and OKLab a, b.
    let mut bins = [[0f32; 4]; BINS];
    for &[r, g, b] in pixels {
        let color = Oklch::from_hex(u32::from_be_bytes([0, r, g, b]));
        if color.c < VIVID || !(0.15..0.97).contains(&color.l) {
            continue;
        }
        let (sin, cos) = color.h.to_radians().sin_cos();
        let bin = &mut bins[(color.h / 360. * BINS as f32) as usize % BINS];
        let w = color.c;
        *bin = [bin[0] + w, bin[1] + w * color.l, bin[2] + w * color.c * cos, bin[3] + w * color.c * sin];
    }
    // A peak with its neighbors: a hue on a bin's edge is one cluster.
    let around = |at: usize| [BINS - 1, 0, 1].map(|step| bins[(at + step) % BINS]);
    let peak = (0..BINS).map(around).max_by(|x, y| weight(x).total_cmp(&weight(y)))?;
    // A few stray pixels are not a palette.
    if weight(&peak) <= pixels.len() as f32 * VIVID * 0.02 {
        return None;
    }
    let [w, l, a, b] = peak.iter().fold([0.; 4], |sum, bin| [0, 1, 2, 3].map(|i| sum[i] + bin[i]));
    Some(Oklch::new((l / w).clamp(0.62, 0.85), (a.hypot(b) / w).clamp(0.1, 0.25), b.atan2(a).to_degrees().rem_euclid(360.)))
}

fn weight(bins: &[[f32; 4]; 3]) -> f32 {
    bins.iter().map(|bin| bin[0]).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hue_gap(x: f32, y: f32) -> f32 {
        ((x - y + 540.).rem_euclid(360.) - 180.).abs()
    }

    #[test]
    fn the_file_writes_auto_or_a_color() {
        let read = |json| serde_json::from_str::<Accent>(json);
        assert_eq!(read(r#""auto""#).unwrap(), Accent::AUTO);
        assert_eq!(read(r##""#C6FF3D""##).unwrap(), Accent::Set(Oklch::from_hex(0xC6FF3D)));
        assert!(read(r#""lime""#).is_err());
        assert_eq!(serde_json::to_string(&Accent::AUTO).unwrap(), r#""auto""#);
    }

    #[test]
    fn the_most_vivid_shared_hue_wins_over_the_greys() {
        let red = Oklch::from_hex(0xE0302A);
        let mut pixels = vec![[90, 90, 92]; 3000];
        pixels.extend([[224, 48, 42]; 400]);
        pixels.extend([[40, 160, 60]; 100]);
        let accent = accent_of(&pixels).unwrap();
        assert!(hue_gap(accent.h, red.h) < 3., "{accent:?}");
    }

    #[test]
    fn a_hue_split_across_two_bins_is_one() {
        // 15 degrees a bin: 44 and 46 fall either side of 45.
        let [x, y] = [44., 46.].map(|h| Oklch::new(0.7, 0.15, h).srgb().map(|v| (v * 255.).round() as u8));
        let accent = accent_of(&[[x; 50], [y; 50]].concat()).unwrap();
        assert!(hue_gap(accent.h, 45.) < 2., "{accent:?}");
    }

    #[test]
    fn a_grey_picture_has_none() {
        assert_eq!(accent_of(&[[128, 128, 128]; 500]), None);
        assert_eq!(accent_of(&[]), None);
    }
}
