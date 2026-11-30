//! The theme's plain data as GPUI's, converted once per change; widgets read only this.

use std::sync::Arc;

use gpui_kit::{BackdropFilter, BoxShadow, Font, FontFallbacks, Hsla, Pixels, SharedString, px};
use tweak_theme::{self as theme, Character, Metrics, Motion, Palette, Radius, Rgba, SYSTEM_FONT, Shadow, StageLook, Theme, Type};

/// A surface as drawn: `panel`, `pop` and `bar` only apply it.
#[derive(Clone, Debug, PartialEq)]
pub struct Face {
    pub fill: Hsla,
    pub stroke: Hsla,
    pub shadows: Vec<BoxShadow>,
    pub backdrop: Option<BackdropFilter>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Material {
    pub panel: Face,
    pub pop: Face,
    pub bar: Face,
}

#[derive(PartialEq)]
pub struct Tokens {
    pub dark: bool,
    pub character: Character,
    /// A pop points at its target with a nose.
    pub nose: bool,
    /// How much of what moves moves; `motion`'s bound.
    pub motion: Motion,
    pub color: Palette<Hsla>,
    pub material: Material,
    pub thumb_shadow: BoxShadow,
    /// Shared: the stage's paint closure holds it without a copy per frame.
    pub stage: Arc<StageLook<Hsla>>,
    metrics: Metrics,
    font: SharedString,
    mono: SharedString,
    fallbacks: Option<FontFallbacks>,
}

impl Tokens {
    pub fn new(theme: &Theme) -> Self {
        let m = &theme.material;
        Self {
            dark: theme.dark,
            character: theme.character,
            nose: theme.nose,
            motion: theme.motion,
            color: theme.palette.map(hsla),
            material: Material { panel: face(&m.panel), pop: face(&m.pop), bar: face(&m.bar) },
            thumb_shadow: shadow(&theme.thumb_shadow),
            stage: Arc::new(theme.stage.map(hsla)),
            metrics: theme.metrics,
            font: family(&theme.font),
            mono: family(&theme.mono),
            fallbacks: (!theme.fallbacks.is_empty())
                .then(|| FontFallbacks::from_fonts(theme.fallbacks.iter().map(|name| family(name).to_string()).collect())),
        }
    }

    pub fn font(&self) -> &SharedString {
        &self.font
    }

    pub fn mono(&self) -> &SharedString {
        &self.mono
    }

    pub fn family(&self, face: Type) -> &SharedString {
        if face.mono { &self.mono } else { &self.font }
    }

    /// The families tried for a glyph the face lacks, one for each script it does not cover.
    pub fn fallbacks(&self) -> Option<&FontFallbacks> {
        self.fallbacks.as_ref()
    }

    /// The UI face with its fallbacks, for a window's root: the text no role styles takes it from there.
    pub fn ui_font(&self) -> Font {
        self.stack(&self.font)
    }

    /// The same for the mono face.
    pub fn mono_font(&self) -> Font {
        self.stack(&self.mono)
    }

    fn stack(&self, family: &SharedString) -> Font {
        Font { fallbacks: self.fallbacks.clone(), ..gpui_kit::font(family.clone()) }
    }

    /// `n` density units: paddings and gaps.
    pub fn u(&self, n: f32) -> Pixels {
        px(self.metrics.u(n))
    }

    /// A text step named by its size at the style's body.
    pub fn text(&self, step: f32) -> Pixels {
        px(self.metrics.text(step))
    }

    pub fn radius(&self, step: Radius) -> Pixels {
        px(self.metrics.radius(step))
    }
}

/// GPUI names the platform's face its own way.
fn family(name: &str) -> SharedString {
    if name == SYSTEM_FONT { ".SystemUIFont".into() } else { name.to_owned().into() }
}

pub fn hsla(Rgba { r, g, b, a }: Rgba) -> Hsla {
    gpui_kit::Rgba { r, g, b, a }.into()
}

fn shadow(shadow: &Shadow) -> BoxShadow {
    BoxShadow::new(px(shadow.x), px(shadow.y), hsla(shadow.color)).blur_radius(px(shadow.blur)).spread_radius(px(shadow.spread))
}

fn face(face: &theme::Face) -> Face {
    Face {
        fill: hsla(face.fill),
        stroke: hsla(face.stroke),
        shadows: face.shadows.iter().map(shadow).collect(),
        backdrop: face.backdrop.map(|filter| BackdropFilter {
            blur: px(filter.blur),
            saturation: filter.saturation,
            refraction: px(filter.refraction),
            rim: filter.rim,
        }),
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Styled, div};
    use tweak_theme::{Knobs, Overrides, resolve};

    use super::*;
    use crate::{Text, widgets::styled};

    fn tokens_of(fallbacks: &[&str]) -> Tokens {
        let knobs = Knobs { fallbacks: fallbacks.iter().map(|&name| name.into()).collect(), ..Knobs::default() };
        Tokens::new(&resolve(&knobs, &Overrides::default(), None))
    }

    fn chain(fallbacks: Option<&FontFallbacks>) -> Option<Vec<&str>> {
        fallbacks.map(|list| list.fallback_list().iter().map(String::as_str).collect())
    }

    #[test]
    fn the_fallbacks_go_with_both_faces_to_the_root_and_to_each_role() {
        let t = tokens_of(&["Exo 2", SYSTEM_FONT]);
        let expected = Some(vec!["Exo 2", ".SystemUIFont"]);
        assert_eq!(chain(t.ui_font().fallbacks.as_ref()), expected, "a name the platform's is spelled as GPUI does");
        assert_eq!(chain(t.mono_font().fallbacks.as_ref()), expected);
        assert_eq!(t.mono_font().family, t.mono().clone());
        let role = styled(div(), Text::Body, &t).style().text.font_fallbacks.clone();
        assert_eq!(chain(role.as_ref()), expected, "a role's text, whatever its parent has");
        let none = tokens_of(&[]);
        assert!(none.ui_font().fallbacks.is_none() && none.fallbacks().is_none());
        assert!(styled(div(), Text::Body, &none).style().text.font_fallbacks.is_none());
    }
}
