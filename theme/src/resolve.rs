//! Knobs and overrides in, every color, shadow and size out: `theme.css` as one pure function, run on a change, never
//! per frame.

use crate::{
    accent::Picked,
    color::{BLACK, Oklch, Rgba, WHITE},
    knobs::{BLUR, CONTRAST, DARK_PAGE, FPS, FROST, GROUND, Knobs, LENS, LIFT, Mode, Overrides, Stage, Surface, VEIL},
    style::Character,
    theme::{Backdrop, Blob, Face, HUES, Material, Media, Metrics, Palette, Pattern, SERIES, Shadow, StageLook, Theme, Tone},
};

/// `Palette::hues`, around the wheel from red.
const HUE: [f32; HUES] = [22., 52., 85., 130., 160., 195., 235., 268., 305., 345.];

/// `picked`: what the stage's media suggested for `accent: auto`.
pub fn resolve(knobs: &Knobs, overrides: &Overrides, picked: Option<&Picked>) -> Theme {
    let dark = knobs.stage.fixed_mode().unwrap_or(knobs.mode) == Mode::Dark;
    // Opaque: a fill and the ink on it are picked as a pair.
    let accent = Oklch { a: 1., ..knobs.accent_color(picked) };
    let opaque = |color: Oklch| Oklch { a: 1., ..color };
    // White on dark, black on light: the overlays that lift or sink a layer, as strong as the contrast asks.
    let over = if dark { WHITE } else { BLACK };
    let k = knobs.contrast.clamp(CONTRAST.0, CONTRAST.1);
    let ink = |alpha| wash(over, alpha, k);
    let text_1 = overrides.text.map(opaque).unwrap_or(if dark {
        Oklch::new((0.97 - (1. - k) * 0.35).min(1.), 0.004, 260.)
    } else {
        Oklch::new((0.22 + (1. - k) * 0.35).max(0.), 0.005, 260.)
    });
    // Lesser text follows an override of the text; else it is the overlay's, as the page's greys are.
    let voice = |alpha| wash(overrides.text.map(opaque).unwrap_or(over), alpha, k);
    // Every layer is a step off the page, so `ground` or an override of the page moves them all.
    let page = overrides.page.map(opaque).unwrap_or_else(|| {
        let tint = knobs.tint.clamp(0., 1.) * if dark { (accent.c * 0.25).min(0.035) } else { (accent.c * 0.06).min(0.008) };
        let ground = knobs.ground.clamp(GROUND.0, GROUND.1);
        let lightness = if dark { DARK_PAGE + ground } else { 0.978 - ground };
        if lightness == 0. { BLACK } else { Oklch::new(lightness.min(1.), tint, accent.h) }
    });
    // White stays white: no tint survives at full lightness.
    let step = |delta: f32| match (page.l + delta).clamp(0., 1.) {
        1. => WHITE,
        l => page.with_l(l),
    };
    // A panel's and a pop's rise off the page; only panels follow `lift`.
    let rise = if dark { 0.05 } else { 0.022 };
    let lift = knobs.lift.clamp(LIFT.0, LIFT.1);
    let bg_base = step(0.);
    let signal =
        |set: Option<Oklch>, dark_one, light_one, soft| status(set.map(opaque).unwrap_or(if dark { dark_one } else { light_one }), soft, k);

    let mut palette = Palette {
        accent: Tone {
            base: accent.into(),
            hover: accent.mix(over, 0.1).into(),
            fg: accent.ink().into(),
            // Readable on the page whatever the knob's lightness.
            ink: accent.with_l(if dark { accent.l.max(0.65) } else { accent.l.min(0.52) }).into(),
            soft: wash(accent, if dark { 0.2 } else { 0.14 }, k),
            soft_hover: wash(accent, 0.26, k),
            edge: wash(accent, 0.4, k),
        },
        neutral: Tone {
            base: text_1.into(),
            hover: text_1.alpha(0.88).into(),
            fg: bg_base.into(),
            ink: text_1.into(),
            soft: ink(if dark { 0.09 } else { 0.05 }),
            soft_hover: ink(if dark { 0.12 } else { 0.08 }),
            edge: ink(if dark { 0.15 } else { 0.14 }),
        },
        success: signal(overrides.success, Oklch::new(0.74, 0.16, 152.), Oklch::new(0.6, 0.17, 152.), 0.16),
        warning: signal(overrides.warning, Oklch::new(0.82, 0.16, 75.), Oklch::new(0.72, 0.16, 70.), 0.14),
        danger: signal(overrides.danger, Oklch::new(0.68, 0.2, 25.), Oklch::new(0.56, 0.22, 25.), 0.16),
        info: signal(overrides.info, Oklch::new(0.74, 0.14, 235.), Oklch::new(0.58, 0.19, 250.), 0.16),
        // The series' lightness and chroma, at a violet no signal takes.
        mark: status(Oklch::new(if dark { 0.72 } else { 0.6 }, 0.13, 300.), 0.16, k),
        scrim: bg_base.alpha(0.75).into(),
        text_1: text_1.into(),
        text_2: voice(if dark { 0.72 } else { 0.66 }),
        text_3: voice(if dark { 0.5 } else { 0.54 }),
        text_4: voice(if dark { 0.3 } else { 0.32 }),
        stroke_1: ink(0.08),
        stroke_2: ink(if dark { 0.15 } else { 0.14 }),
        stroke_3: ink(0.22),
        hover: ink(if dark { 0.07 } else { 0.045 }),
        selected: ink(if dark { 0.1 } else { 0.07 }),
        sunken: wash(BLACK, if dark { 0.35 } else { 0.045 }, k),
        // Evenly around the wheel from the accent's side, at one lightness and chroma: none outshouts another.
        series: std::array::from_fn(|at| {
            Oklch::new(if dark { 0.72 } else { 0.6 }, 0.13, (accent.h + 360. / SERIES as f32 * at as f32 + 40.) % 360.).into()
        }),
        hues: HUE.map(|hue| Oklch::new(if dark { 0.74 } else { 0.6 }, 0.15, hue).into()),
        thumb: WHITE.into(),
    };
    // Depth: light panels lift off the page instead of resting on a hairline; glass floats.
    let contact = shadow(0., 1., 2., 0., 0.04);
    let resting = if dark { vec![] } else { vec![contact, shadow(0., 6., 16., -6., 0.08)] };
    // A translucent face is its tone (`lift`) over the frosted stage, as much as `veil` asks; glass also bends its edge,
    // whose glint is the outline. A pop has its own veil and frost.
    let pop_lift = knobs.pop_lift.clamp(LIFT.0, LIFT.1);
    let (tone, pop_tone) = (step(lift * rise), step(pop_lift * rise));
    let (veil, pop_veil) = (knobs.veil.clamp(VEIL.0, VEIL.1), knobs.pop_veil.clamp(VEIL.0, VEIL.1));
    let behind = |frost: f32| {
        let blur = frost.clamp(FROST.0, FROST.1);
        match knobs.surface {
            Surface::Flat => None,
            Surface::Subtle => (blur > 0.).then_some(Backdrop { blur, saturation: 1., refraction: 0., rim: 0. }),
            Surface::Glass => {
                Some(Backdrop { blur, saturation: 1.5, refraction: knobs.lens.clamp(LENS.0, LENS.1), rim: if dark { 0.3 } else { 0.6 } })
            }
        }
    };
    let (backdrop, pop_backdrop) = (behind(knobs.frost), behind(knobs.pop_frost));
    let (surf, surf_pop): (Rgba, Rgba) = match knobs.surface {
        Surface::Flat => (tone.into(), pop_tone.into()),
        _ => (tone.alpha(veil).into(), pop_tone.alpha(pop_veil).into()),
    };
    let panel_shadows = match (knobs.surface, dark) {
        (Surface::Glass, true) => vec![shadow(0., 8., 24., -8., 0.4)],
        (Surface::Glass, false) => vec![contact, shadow(0., 12., 32., -12., 0.16)],
        _ => resting,
    };
    if knobs.surface == Surface::Glass {
        palette.stroke_1 = ink(0.06);
    }
    let chrome = backdrop.map(|filter| Backdrop { refraction: 0., rim: 0., ..filter });
    // The fill covers glass's glint as much as the veil does; the outline shows as much.
    let outline = |stroke: Rgba, veil| match knobs.surface {
        Surface::Glass => Rgba { a: stroke.a * veil, ..stroke },
        _ => stroke,
    };
    let material = Material {
        panel: Face { fill: surf, stroke: outline(palette.stroke_1, veil), shadows: panel_shadows, backdrop },
        pop: Face {
            fill: surf_pop,
            stroke: outline(palette.stroke_2, pop_veil),
            shadows: vec![shadow(0., 16., 40., -12., 0.45)],
            backdrop: pop_backdrop,
        },
        bar: Face { fill: surf, stroke: palette.stroke_1, shadows: vec![], backdrop: chrome },
    };
    let character = Character::of(knobs.style, knobs.caps);
    let metrics =
        Metrics { unit: knobs.density.unit(), text: knobs.text, body: character.body, radius: knobs.radius, pills: character.pills };
    Theme {
        dark,
        character,
        metrics,
        font: knobs.font.clone(),
        mono: knobs.mono.clone(),
        fallbacks: knobs.fallbacks.clone(),
        palette,
        material,
        thumb_shadow: shadow(0., 1., 2., 0., 0.2),
        stage: stage(knobs, accent, text_1, bg_base, dark, k),
        decor: knobs.decor,
        nose: knobs.nose,
        popup: knobs.popup,
        motion: knobs.motion,
    }
}

fn status(base: Oklch, soft: f32, contrast: f32) -> Tone {
    Tone {
        base: base.into(),
        hover: base.with_l(base.l + 0.04).into(),
        fg: base.ink().into(),
        ink: base.into(),
        soft: wash(base, soft, contrast),
        soft_hover: wash(base, 0.26, contrast),
        edge: wash(base, 0.4, contrast),
    }
}

/// A translucent `color` as strong as the contrast asks.
fn wash(color: Oklch, alpha: f32, contrast: f32) -> Rgba {
    color.alpha((alpha * contrast).min(1.)).into()
}

fn shadow(x: f32, y: f32, blur: f32, spread: f32, alpha: f32) -> Shadow {
    Shadow { x, y, blur, spread, color: BLACK.alpha(alpha).into() }
}

fn stage(knobs: &Knobs, accent: Oklch, text_1: Oklch, base: Oklch, dark: bool, contrast: f32) -> StageLook {
    let blob = |at, radii, strength: f32| Blob { at, radii, color: accent.alpha(strength).into() };
    let dots = Pattern::Dots { step: 22., color: wash(text_1, 0.08, contrast) };
    let (pattern, blobs, effect) = match knobs.stage {
        Stage::Plain | Stage::Image | Stage::Video | Stage::Artwork => (None, vec![], None),
        Stage::Clean => (Some(dots), vec![blob((0.5, 0.), (0.8, 0.6), 0.1)], None),
        Stage::Noisy => (
            Some(dots),
            vec![blob((0.2, 0.1), (0.6, 0.5), 0.28), blob((0.85, 0.8), (0.55, 0.45), 0.22), blob((0.6, 0.5), (0.4, 0.4), 0.12)],
            None,
        ),
        Stage::Snow => (None, vec![], Some(crate::Effect::Snow)),
        Stage::Grid => (Some(Pattern::Grid { step: 32., color: wash(text_1, if dark { 0.05 } else { 0.06 }, contrast) }), vec![], None),
    };
    let media = knobs.stage_media().map(|source| Media {
        source,
        blur: knobs.stage_blur().clamp(BLUR.0, BLUR.1),
        fps: knobs.fps.clamp(FPS.0, FPS.1).round() as u32,
        dim: base.alpha(knobs.stage_dim().clamp(0., 1.)).into(),
    });
    StageLook { base: base.into(), pattern, effect, blobs, media }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        accent::Accent,
        knobs::{Caps, Density, Style},
        theme::Radius,
    };

    fn luma(Rgba { r, g, b, .. }: Rgba) -> f32 {
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    fn of(knobs: Knobs) -> Theme {
        resolve(&knobs, &Overrides::default(), None)
    }

    #[test]
    fn text_contrasts_with_the_page_in_both_modes() {
        for mode in [Mode::Dark, Mode::Light] {
            let theme = of(Knobs { mode, ..Knobs::default() });
            assert!((luma(theme.palette.text_1) - luma(theme.stage.base)).abs() > 0.6, "{mode:?}");
        }
    }

    #[test]
    fn the_default_look_keeps_its_black_page_until_the_user_changes_mode_or_ground() {
        let (mut knobs, overrides) = crate::read(&[&crate::base()]);
        let theme = |knobs: &Knobs| resolve(knobs, &overrides, None);
        assert_eq!(theme(&knobs).stage.base, BLACK.into());
        knobs.mode = Mode::Light;
        let light = theme(&knobs);
        assert!(luma(light.stage.base) - luma(light.palette.text_1) > 0.6);
        knobs.mode = Mode::Dark;
        knobs.ground = 0.;
        assert!(luma(theme(&knobs).stage.base) > 0.);
    }

    #[test]
    fn the_snow_stage_is_dark_in_both_modes() {
        assert!(of(Knobs { mode: Mode::Light, stage: Stage::Snow, ..Knobs::default() }).dark);
    }

    #[test]
    fn without_tint_the_backgrounds_are_grey() {
        let Rgba { r, g, b, .. } = of(Knobs { tint: 0., ..Knobs::default() }).stage.base;
        assert!((r - g).abs() < 1e-3 && (g - b).abs() < 1e-3);
    }

    #[test]
    fn text_on_the_accent_takes_the_higher_contrast() {
        let fg = |hex| luma(of(Knobs { accent: Accent::Set(Oklch::from_hex(hex)), ..Knobs::default() }).palette.accent.fg);
        assert!(fg(0xC6FF3D) < 0.01, "black on lime");
        assert!(fg(0x3B3FA0) > 0.99, "white on indigo");
    }

    #[test]
    fn only_glass_has_a_liquid_edge() {
        for surface in [Surface::Flat, Surface::Subtle, Surface::Glass] {
            let panel = of(Knobs { surface, ..Knobs::default() }).material.panel;
            assert_eq!(panel.backdrop.is_some_and(|filter| filter.rim > 0.), surface == Surface::Glass);
            assert!(panel.backdrop.is_none_or(|filter| filter.saturation >= 1.), "{surface:?} keeps the colors behind");
        }
    }

    #[test]
    fn a_well_is_a_black_wash_and_the_series_are_eight_opaque_colors_told_apart() {
        for mode in [Mode::Dark, Mode::Light] {
            let c = of(Knobs { mode, ..Knobs::default() }).palette;
            assert!(c.sunken.r == 0. && c.sunken.g == 0. && c.sunken.b == 0., "{mode:?}: darkens, whatever the page");
            assert!(c.series.iter().all(|color| color.a == 1.));
            for (at, color) in c.series.iter().enumerate() {
                assert!(c.series[at + 1..].iter().all(|other| other != color), "{mode:?}: {at} repeats");
            }
        }
    }

    #[test]
    fn the_hues_are_told_apart_and_stay_with_another_accent() {
        for mode in [Mode::Dark, Mode::Light] {
            let of = |accent| resolve(&Knobs { mode, accent, ..Knobs::default() }, &Overrides::default(), None).palette.hues;
            let hues = of(Knobs::default().accent);
            for (at, color) in hues.iter().enumerate() {
                assert!(hues[at + 1..].iter().all(|other| other != color), "{mode:?}: {at} repeats");
            }
            assert_eq!(hues, of(Accent::Set(Oklch::new(0.7, 0.2, 300.))));
        }
    }

    #[test]
    fn washes_show_the_face_beneath() {
        for surface in [Surface::Flat, Surface::Subtle, Surface::Glass] {
            for mode in [Mode::Dark, Mode::Light] {
                let c = of(Knobs { surface, mode, ..Knobs::default() }).palette;
                for wash in [c.hover, c.selected, c.neutral.soft, c.accent.soft, c.stroke_1, c.sunken] {
                    assert!(wash.a < 1., "{surface:?} {mode:?}");
                }
            }
        }
    }

    #[test]
    fn bars_and_panels_are_one_material() {
        for surface in [Surface::Flat, Surface::Subtle, Surface::Glass] {
            let Material { panel, bar, .. } = of(Knobs { surface, ..Knobs::default() }).material;
            assert_eq!(bar.fill, panel.fill, "{surface:?}");
            assert_eq!(bar.backdrop.map(|filter| filter.blur), panel.backdrop.map(|filter| filter.blur), "{surface:?}");
        }
    }

    #[test]
    fn veil_and_frost_shape_a_translucent_face() {
        let panel = |veil, frost| of(Knobs { surface: Surface::Glass, veil, frost, ..Knobs::default() }).material.panel;
        let (thin, thick) = (panel(0.2, 2.), panel(0.8, 20.));
        assert!(thin.fill.a < thick.fill.a);
        assert!(thin.backdrop.unwrap().blur < thick.backdrop.unwrap().blur);
        assert_eq!(of(Knobs { veil: 0.2, ..Knobs::default() }).material.panel.fill.a, 1.);
        let pop = |veil, pop_veil| of(Knobs { surface: Surface::Glass, veil, pop_veil, ..Knobs::default() }).material.pop.fill.a;
        assert_eq!(pop(0.1, 0.9), pop(0.9, 0.9), "a pop's veil is its own");
    }

    #[test]
    fn sizes_follow_their_knobs() {
        let theme = of(Knobs { density: Density::Spacious, radius: 20., text: 18., ..Knobs::default() });
        let metrics = theme.metrics;
        assert_eq!((metrics.u(4.), metrics.radius(Radius::Base), metrics.text(theme.character.body)), (20., 10., 18.));
    }

    #[test]
    fn contrast_moves_text_off_the_page() {
        for mode in [Mode::Dark, Mode::Light] {
            let gap = |contrast| {
                let theme = of(Knobs { mode, contrast, ..Knobs::default() });
                (luma(theme.palette.text_1) - luma(theme.stage.base)).abs()
            };
            assert!(gap(0.7) < gap(1.) && gap(1.) < gap(1.3), "{mode:?}");
        }
    }

    #[test]
    fn ground_moves_the_page_and_lift_the_panels() {
        let theme = |ground, lift| of(Knobs { ground, lift, surface: Surface::Flat, ..Knobs::default() });
        let (base, darker, flat) = (theme(0., 1.), theme(-0.05, 1.), theme(0., 0.));
        assert!(luma(darker.stage.base) < luma(base.stage.base));
        let panel = |theme: &Theme| luma(theme.material.panel.fill);
        assert!(panel(&darker) < panel(&base));
        assert!((panel(&flat) - luma(flat.stage.base)).abs() < 1e-4);
    }

    #[test]
    fn a_style_names_its_text_steps_at_its_own_body() {
        assert_eq!(of(Knobs { style: Style::Hud, text: 14., ..Knobs::default() }).metrics.text(10.5), 10.5);
        let web = of(Knobs::default());
        let roles = web.character.types;
        assert_eq!(web.metrics.text(roles.body.size), 14.);
        assert_eq!(roles.name, roles.body);
        assert_eq!(roles.group.size, roles.name.size);
        assert!(roles.group.weight > roles.name.weight);
        assert!(roles.meta.size < roles.hint.size && roles.hint.size < roles.body.size);
    }

    #[test]
    fn compact_notes_keep_the_prose_font_and_dialog_bars_stay_below_titles() {
        for (style, caps) in [(Style::Soft, Caps::All), (Style::Hud, Caps::All), (Style::Hud, Caps::Captions)] {
            let c = Character::of(style, caps);
            let note = c.of_text(c.note);
            assert!(!note.mono && note.size <= c.body);
            assert!(c.of_text(c.dialog_bar).size < c.of_text(c.dialog_title).size);
        }
    }

    #[test]
    fn a_hud_has_no_pills() {
        let radius = |style| of(Knobs { style, radius: 4., ..Knobs::default() }).metrics.radius(Radius::Full);
        assert_eq!(radius(Style::Hud), 4.);
        assert!(radius(Style::Soft) > 999.);
    }

    #[test]
    fn an_override_of_the_page_reaches_every_layer() {
        let page = Oklch::from_hex(0x1A1D19);
        let theme = resolve(&Knobs { ground: 0.1, ..Knobs::default() }, &Overrides { page: Some(page), ..Overrides::default() }, None);
        assert_eq!(theme.stage.base, page.into());
        assert_eq!(theme.palette.neutral.fg, page.into());
        assert!(luma(theme.material.panel.fill) > luma(page.into()), "a panel still rises off it");
    }

    #[test]
    fn an_override_of_the_text_reaches_lesser_text() {
        let text = Oklch::from_hex(0xF2C94C);
        let theme = resolve(&Knobs::default(), &Overrides { text: Some(text), ..Overrides::default() }, None);
        let (shown, lesser) = (Rgba::from(text), theme.palette.text_3);
        assert_eq!((theme.palette.text_1, theme.palette.neutral.base), (shown, shown));
        assert_eq!((lesser.r, lesser.g, lesser.b), (shown.r, shown.g, shown.b));
        assert!(lesser.a < 1.);
    }

    #[test]
    fn an_override_of_a_status_sets_its_tone() {
        let danger = Oklch::from_hex(0xFF2D55);
        let theme = resolve(&Knobs::default(), &Overrides { danger: Some(danger), ..Overrides::default() }, None);
        assert_eq!(theme.palette.danger.base, danger.into());
        assert_eq!(theme.palette.success.base, of(Knobs::default()).palette.success.base);
    }

    #[test]
    fn a_media_stage_is_its_file_under_a_dim() {
        let media = Some("/art/wall.jpg".into());
        let stage = of(Knobs { stage: Stage::Image, media: media.clone(), dim: 0.4, ..Knobs::default() }).stage;
        let shown = stage.media.unwrap();
        assert_eq!((shown.source, shown.dim.a), (crate::MediaSource::Image("/art/wall.jpg".into()), 0.4));
        assert!(stage.pattern.is_none() && stage.blobs.is_empty());
        assert!(of(Knobs { stage: Stage::Clean, media, ..Knobs::default() }).stage.media.is_none());
        assert!(of(Knobs { stage: Stage::Image, ..Knobs::default() }).stage.media.is_none());
    }

    #[test]
    fn host_artwork_ignores_the_saved_file_and_its_palette() {
        use crate::MediaSource;

        let mut k = Knobs { accent: Accent::AUTO, stage: Stage::Image, media: Some("/wall.jpg".into()), ..Knobs::default() };
        let file = of(k.clone()).stage.media.unwrap();
        k.set_stage(Stage::Artwork);
        let art = of(k.clone()).stage.media.unwrap();
        assert_eq!((art.source, art.blur, art.dim.a), (MediaSource::Artwork, 0., 0.36));
        let red = Oklch::from_hex(0xdd3344);
        let picked = Picked { media: MediaSource::Artwork, accent: Some(red) };
        assert_eq!(k.accent_color(Some(&picked)), red);
        assert_eq!(k.accent_color(Some(&Picked { media: file.source.clone(), accent: Some(red) })), k.accent_color(None));
        k.set_stage(Stage::Image);
        assert_eq!(of(k.clone()).stage.media.unwrap(), file);
        assert_eq!(k.accent_color(Some(&picked)), k.accent_color(None));
    }

    #[test]
    fn auto_takes_the_accent_of_the_media_on_the_stage() {
        let red = Oklch::new(0.7, 0.2, 25.);
        let knobs = Knobs { accent: Accent::AUTO, stage: Stage::Image, media: Some("/a.jpg".into()), ..Knobs::default() };
        let accent = |media: &str| {
            let picked = Picked { media: crate::MediaSource::Image(media.into()), accent: Some(red) };
            resolve(&knobs, &Overrides::default(), Some(&picked)).palette.accent.base
        };
        assert_eq!(accent("/a.jpg"), red.into());
        assert_eq!(accent("/b.jpg"), of(Knobs::default()).palette.accent.base);
    }
}
