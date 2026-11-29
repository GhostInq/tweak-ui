//! OKLCH, the space every token is derived in: CSS's `oklch()`, `color-mix(in oklch)` and relative colors.

use serde::{Deserialize, Serialize};

/// sRGB in 0..=1 and alpha, as a renderer takes it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rgba {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "Written")]
pub struct Oklch {
    pub l: f32,
    pub c: f32,
    /// Degrees.
    pub h: f32,
    pub a: f32,
}

/// As a file writes it: `"#C6FF3D"` or `{ "l": 0.93, "c": 0.22, "h": 125 }`.
#[derive(Deserialize)]
#[serde(untagged)]
enum Written {
    Hex(String),
    Lch {
        l: f32,
        c: f32,
        h: f32,
        #[serde(default = "opaque")]
        a: f32,
    },
}

impl TryFrom<Written> for Oklch {
    type Error = String;

    fn try_from(written: Written) -> Result<Self, String> {
        match written {
            Written::Lch { l, c, h, a } if [l, a].iter().all(|v| (0. ..=1.).contains(v)) && (0. ..=0.4).contains(&c) && h.is_finite() => {
                Ok(Self { l, c, h, a })
            }
            Written::Lch { .. } => Err("l and a are 0 to 1, c 0 to 0.4".into()),
            Written::Hex(hex) => {
                match hex.strip_prefix('#').filter(|digits| digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_hexdigit())) {
                    Some(digits) => u32::from_str_radix(digits, 16).map(Self::from_hex).map_err(|error| error.to_string()),
                    None => Err(format!("{hex} is not #RRGGBB")),
                }
            }
        }
    }
}

fn opaque() -> f32 {
    1.
}

/// Below this chroma the hue is powerless: a mix takes the other color's (CSS "missing" hue).
const ACHROMATIC: f32 = 1e-4;

pub const WHITE: Oklch = Oklch::new(1., 0., 0.);
pub const BLACK: Oklch = Oklch::new(0., 0., 0.);

impl Oklch {
    pub const fn new(l: f32, c: f32, h: f32) -> Self {
        Self { l, c, h, a: 1. }
    }

    pub fn from_hex(hex: u32) -> Self {
        let channel = |shift: u32| ((hex >> shift) & 0xFF) as f32 / 255.;
        from_srgb([channel(16), channel(8), channel(0)])
    }

    pub fn hex(self) -> u32 {
        let [r, g, b] = self.srgb();
        let channel = |v: f32| (v * 255.).round() as u32;
        (channel(r) << 16) | (channel(g) << 8) | channel(b)
    }

    /// `color-mix(in oklch, self, transparent)` keeps the color: only the alpha scales.
    pub fn alpha(self, a: f32) -> Self {
        Self { a: self.a * a, ..self }
    }

    pub fn with_l(self, l: f32) -> Self {
        Self { l, ..self }
    }

    pub fn with_c(self, c: f32) -> Self {
        Self { c, ..self }
    }

    /// `color-mix(in oklch, self, other t)`: premultiplied, hue the shorter way round.
    pub fn mix(self, other: Self, t: f32) -> Self {
        let a = lerp(self.a, other.a, t);
        if a <= 0. {
            return Self { a: 0., ..self };
        }
        let (h0, h1) = match (self.c < ACHROMATIC, other.c < ACHROMATIC) {
            (true, false) => (other.h, other.h),
            (false, true) => (self.h, self.h),
            _ => (self.h, other.h),
        };
        let premultiplied = |x: f32, y: f32| lerp(x * self.a, y * other.a, t) / a;
        Self { l: premultiplied(self.l, other.l), c: premultiplied(self.c, other.c), h: lerp_hue(h0, h1, t), a }
    }

    /// Black or white, whichever has the higher WCAG contrast with this color as shown.
    pub fn ink(self) -> Self {
        let [r, g, b] = self.srgb().map(to_linear);
        let y = 0.2126 * r + 0.7152 * g + 0.0722 * b + 0.05;
        if 1.05 / y > y / 0.05 { WHITE } else { BLACK }
    }

    /// sRGB in 0..=1, the chroma reduced until the color fits (CSS gamut mapping, simplified).
    pub fn srgb(self) -> [f32; 3] {
        const STEP: f32 = 0.005;
        let fits = |rgb: [f32; 3]| rgb.iter().all(|v| (-1e-4..=1. + 1e-4).contains(v));
        let mut rgb = to_srgb(self);
        if !fits(rgb) {
            // The chroma that fits can come in more than one interval: step down to the highest, then refine its edge.
            let mut low = self.c;
            while low > 0. && !fits(to_srgb(self.with_c(low))) {
                low = (low - STEP).max(0.);
            }
            let mut high = (low + STEP).min(self.c);
            for _ in 0..12 {
                let mid = (low + high) / 2.;
                match fits(to_srgb(self.with_c(mid))) {
                    true => low = mid,
                    false => high = mid,
                }
            }
            rgb = to_srgb(self.with_c(low));
        }
        rgb.map(|v| v.clamp(0., 1.))
    }
}

impl From<Oklch> for Rgba {
    fn from(color: Oklch) -> Self {
        let [r, g, b] = color.srgb();
        Rgba { r, g, b, a: color.a.clamp(0., 1.) }
    }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

fn lerp_hue(from: f32, to: f32, t: f32) -> f32 {
    let delta = (to - from + 540.).rem_euclid(360.) - 180.;
    (from + delta * t).rem_euclid(360.)
}

fn to_linear(v: f32) -> f32 {
    if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
}

fn to_gamma(v: f32) -> f32 {
    if v <= 0.0031308 { v * 12.92 } else { 1.055 * v.powf(1. / 2.4) - 0.055 }
}

// Björn Ottosson's OKLab matrices.
fn from_srgb(rgb: [f32; 3]) -> Oklch {
    let [r, g, b] = rgb.map(to_linear);
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    let lab_l = 0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s;
    let lab_a = 1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s;
    let lab_b = 0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s;
    Oklch::new(lab_l, lab_a.hypot(lab_b), lab_b.atan2(lab_a).to_degrees().rem_euclid(360.))
}

fn to_srgb(color: Oklch) -> [f32; 3] {
    let (sin, cos) = color.h.to_radians().sin_cos();
    let (a, b) = (color.c * cos, color.c * sin);
    let l = (color.l + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let m = (color.l - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let s = (color.l - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    [
        4.076_741_7 * l - 3.307_711_6 * m + 0.230_969_94 * s,
        -1.268_438 * l + 2.609_757_4 * m - 0.341_319_38 * s,
        -0.004_196_086_3 * l - 0.703_418_6 * m + 1.707_614_7 * s,
    ]
    .map(to_gamma)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_writes_a_color_as_hex_or_lch() {
        let read = |json| serde_json::from_str::<Oklch>(json);
        assert_eq!(read(r##""#C6FF3D""##).unwrap(), Oklch::from_hex(0xC6FF3D));
        assert_eq!(read(r#"{ "l": 0.5, "c": 0.1, "h": 30 }"#).unwrap(), Oklch::new(0.5, 0.1, 30.));
        assert!(read(r#""C6FF3D""#).is_err() && read(r##""#C6FF3""##).is_err() && read(r##""#+12ABC""##).is_err());
        assert!(read(r#"{ "l": 0.5, "c": 1e10, "h": 30 }"#).is_err() && read(r#"{ "l": 1e100, "c": 0.1, "h": 30 }"#).is_err());
    }

    #[test]
    fn hex_survives_the_round_trip() {
        for hex in [0x7C86F8, 0x22D3EE, 0xF59E0B, 0x000000, 0xFFFFFF, 0xC6FF3D] {
            assert_eq!(Oklch::from_hex(hex).hex(), hex);
        }
    }

    #[test]
    fn white_and_black_sit_at_the_ends() {
        let white = Oklch::from_hex(0xFFFFFF);
        assert!((white.l - 1.).abs() < 1e-3 && white.c < 1e-3);
        assert!(Oklch::from_hex(0x000000).l.abs() < 1e-3);
    }

    #[test]
    fn a_mix_with_transparent_keeps_the_color() {
        let mixed = WHITE.mix(WHITE.alpha(0.), 0.92);
        assert!((mixed.l - 1.).abs() < 1e-5 && (mixed.a - 0.08).abs() < 1e-5);
    }

    #[test]
    fn a_grey_takes_the_hue_of_the_color_it_mixes_with() {
        let accent = Oklch::from_hex(0x7C86F8);
        assert!((accent.mix(WHITE, 0.1).h - accent.h).abs() < 1e-3);
    }

    #[test]
    fn hue_goes_the_short_way() {
        let mixed = Oklch::new(0.5, 0.1, 350.).mix(Oklch::new(0.5, 0.1, 10.), 0.5);
        assert!(mixed.h.min(360. - mixed.h) < 1e-3);
    }

    #[test]
    fn out_of_gamut_chroma_is_reduced_keeping_lightness_and_hue() {
        let shown = from_srgb(Oklch::new(0.7, 0.4, 145.).srgb());
        assert!((shown.l - 0.7).abs() < 0.01 && (shown.h - 145.).abs() < 2., "{shown:?}");
    }

    #[test]
    fn gamut_mapping_keeps_the_highest_chroma_that_fits() {
        assert!(from_srgb(Oklch::new(0.44, 0.37, 264.15).srgb()).c > 0.29);
    }

    #[test]
    fn ink_takes_the_higher_contrast() {
        assert_eq!(Oklch::from_hex(0xC6FF3D).ink(), BLACK);
        assert_eq!(Oklch::from_hex(0x3B3FA0).ink(), WHITE);
        assert_eq!(Oklch::from_hex(0x808080).ink(), BLACK, "5.3:1 against white's 3.9:1");
    }
}
