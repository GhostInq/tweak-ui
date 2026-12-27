//! The theme file: a patch over a preset, kept as the user wrote it, never the resolved result, so a key left out keeps
//! following its preset.

use std::sync::OnceLock;

use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};

use crate::knobs::{Knobs, Overrides};

/// A theme file as written: `version`, `extends`, knobs and `overrides`, each key optional.
pub type Patch = Map<String, Value>;

pub const VERSION: u64 = 1;

/// A black page, an emerald accent, names in sentence case and the body at 14.8.
const OLED: (&str, &str) = ("oled", include_str!("../presets/oled.json"));

/// The same frames with names in capitals, the body at 14, a derived page and a lime accent.
const HUD: (&str, &str) = ("hud", include_str!("../presets/hud.json"));

/// Gold on a snowy night. Its panels show the snow with no blur behind them, which would be drawn anew each frame.
const WINTER: (&str, &str) = ("winter", include_str!("../presets/winter.json"));

/// Built-in looks by name, each a patch over the defaults, in the order a picker shows them.
pub const PRESETS: [(&str, &str); 4] = [OLED, HUD, ("web", "{}"), WINTER];

/// The default look: what a file that names no preset, or an unknown one, extends.
pub const BASE: &str = OLED.0;

/// A JSON object; anything else is no patch.
pub fn parse(json: &str) -> Option<Patch> {
    serde_json::from_str(json).inspect_err(|error| log::warn!("theme: not a patch: {error}")).ok()
}

/// A saved file, at the current version if it was written before `version`.
pub fn stored(json: &str) -> Option<Patch> {
    parse(json).map(upgrade)
}

/// What no file, or a broken one, is.
pub fn base() -> Patch {
    extending(BASE)
}

/// Before `version` a file was knobs over the web's defaults, `tint` on or off, a number `font` the body's size.
pub fn upgrade(mut patch: Patch) -> Patch {
    if patch.contains_key("version") {
        return patch;
    }
    if let Some(on) = patch.get("tint").and_then(Value::as_bool) {
        patch.insert("tint".into(), Value::from(if on { 1. } else { 0. }));
    }
    if let Some(size) = patch.get("font").filter(|font| font.is_number()).cloned() {
        patch.remove("font");
        patch.entry("text").or_insert(size);
    }
    patch.entry("extends").or_insert("web".into());
    patch.insert("version".into(), VERSION.into());
    patch
}

/// A new file over a preset.
pub fn extending(preset: &str) -> Patch {
    Patch::from_iter([("version".into(), VERSION.into()), ("extends".into(), preset.into())])
}

/// Normalizes a non-persistent defaults patch: strips file-level metadata so the file keeps naming the preset.
pub fn defaults(mut patch: Patch) -> Patch {
    patch.remove("version");
    patch.remove("extends");
    patch
}

struct Preset {
    name: &'static str,
    knobs: Knobs,
    overrides: Overrides,
}

fn preset(name: &str) -> &'static Preset {
    static CACHE: OnceLock<Vec<Preset>> = OnceLock::new();
    let presets = CACHE.get_or_init(|| {
        PRESETS
            .into_iter()
            .map(|(name, json)| {
                let patch = parse(json).expect("presets parse");
                let (mut knobs, mut overrides) = (Knobs::default(), Overrides::default());
                apply_patch(&patch, &mut knobs, &mut overrides);
                Preset { name, knobs, overrides }
            })
            .collect()
    });
    presets.iter().find(|preset| preset.name == name).unwrap_or_else(|| {
        log::warn!("theme: no preset {name}");
        presets.iter().find(|preset| preset.name == BASE).expect("base preset exists")
    })
}

/// The preset the last layer names, over the defaults, then each layer's keys in turn; a bad or unknown value is
/// skipped with a log, so the layer below keeps that key.
pub fn read(layers: &[&Patch]) -> (Knobs, Overrides) {
    let named = layers.iter().rev().find_map(|layer| layer.get("extends")?.as_str()).unwrap_or(BASE);
    let base = preset(named);
    let (mut knobs, mut overrides) = (base.knobs.clone(), base.overrides.clone());
    for layer in layers {
        apply_patch(layer, &mut knobs, &mut overrides);
    }
    (knobs, overrides)
}

fn apply_patch(patch: &Patch, knobs: &mut Knobs, overrides: &mut Overrides) {
    for (key, value) in patch {
        match (key.as_str(), value) {
            ("version", _) | ("extends", Value::String(_)) => {}
            ("extends", _) => log::warn!("theme: extends skipped: not a name"),
            ("overrides", Value::Object(set)) => set.iter().for_each(|(key, value)| trial(overrides, key, value)),
            ("overrides", _) => log::warn!("theme: overrides skipped: not an object"),
            _ => trial(knobs, key, value),
        }
    }
}

/// Each knob `after` changes from `before`, whole: what a change writes, so the rest keeps following the preset.
pub fn changes(before: &Knobs, after: &Knobs) -> Patch {
    let (Value::Object(before), Value::Object(after)) = (object(before), object(after)) else { return Patch::new() };
    after.into_iter().filter(|(key, value)| before.get(key) != Some(value)).collect()
}

/// Validates only the knobs `next` changes from `current` with `read`'s acceptance, updates `current` with accepted
/// values, and returns their patch; any value whose JSON round trip fails is skipped and logged.
pub fn edit(current: &mut Knobs, next: &Knobs) -> Patch {
    let mut delta = Patch::new();
    if current == next {
        return delta;
    }
    macro_rules! check {
        ($($field:ident),+ $(,)?) => {
            let Knobs { $($field),+ } = current;
            $(
                if *$field != next.$field {
                    let encoded = object(&next.$field);
                    if let Some(read) = round_trip(stringify!($field), encoded.clone()) {
                        *$field = read;
                        delta.insert(stringify!($field).into(), encoded);
                    }
                }
            )+
        };
    }
    check!(
        accent, mode, contrast, ground, lift, tint, surface, veil, frost, lens, pop_veil, pop_frost, pop_lift, density, radius, text, font,
        mono, fallbacks, style, caps, stage, decor, media, blur, dim, art_blur, art_dim, fps, nose, popup, motion,
    );
    delta
}

/// `over` laid on `into`; objects merge key by key.
fn merge(into: &mut Value, over: Value) {
    match (into, over) {
        (Value::Object(into), Value::Object(over)) => {
            for (key, value) in over {
                merge(into.entry(key).or_insert(Value::Null), value);
            }
        }
        (into, over) => *into = over,
    }
}

/// `key` laid on `into`, kept only if the whole still reads.
fn trial<T: Serialize + DeserializeOwned + Default>(into: &mut T, key: &str, value: &Value) {
    let mut whole = object(into);
    if let Value::Object(fields) = &mut whole {
        let slot = fields.entry(key).or_insert(Value::Null);
        // A partial object over a whole value (`"accent": "auto"`) lands on the default's.
        if value.is_object() && !slot.is_object() {
            *slot = object(&T::default()).get(key).cloned().unwrap_or(Value::Null);
        }
        merge(slot, value.clone());
    }
    if let Some(read) = round_trip(key, whole) {
        *into = read;
    }
}

fn round_trip<T: Serialize + DeserializeOwned>(key: &str, value: Value) -> Option<T> {
    match serde_json::from_value::<T>(value) {
        // A number past f32 reads as infinity, which writes as null: only a round trip shows it.
        Ok(read) if serde_json::from_value::<T>(object(&read)).is_ok() => Some(read),
        Ok(_) => {
            log::warn!("theme: {key} skipped: out of range");
            None
        }
        Err(error) => {
            log::warn!("theme: {key} skipped: {error}");
            None
        }
    }
}

/// Through text, so a knob's f32 is read as it prints: `0.816`, not its f64 widening `0.8159999847412109`.
fn object(data: &impl Serialize) -> Value {
    serde_json::to_string(data).ok().and_then(|json| serde_json::from_str(&json).ok()).expect("plain data serializes")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        accent::Accent,
        color::Oklch,
        knobs::{Caps, Choices, Density, Mode, Motion, Popup, Stage, Style, Surface},
    };

    fn knobs(json: &str) -> Knobs {
        read(&[&parse(json).unwrap()]).0
    }

    #[test]
    fn every_preset_is_whole_knobs() {
        for (name, json) in PRESETS {
            let mut patch = parse(json).unwrap_or_else(|| panic!("{name}: not a patch"));
            let overrides = patch.remove("overrides");
            serde_json::from_value::<Knobs>(Value::Object(patch)).unwrap_or_else(|error| panic!("{name}: {error}"));
            if let Some(overrides) = overrides {
                serde_json::from_value::<Overrides>(overrides).unwrap_or_else(|error| panic!("{name}'s overrides: {error}"));
            }
        }
        let hud = read(&[&extending("hud")]).0;
        assert_eq!((hud.style, hud.radius, &*hud.font), (Style::Hud, 10., "Chakra Petch"));
    }

    #[test]
    fn the_default_is_the_hud_with_plain_names_a_larger_body_an_emerald_accent_and_a_black_page() {
        let (oled, overrides) = read(&[&base()]);
        let (hud, none) = read(&[&extending("hud")]);
        assert_eq!((oled.style, oled.caps, oled.text), (Style::Hud, Caps::Captions, 14.8));
        assert_eq!(oled.accent, crate::accent::Accent::Set(Oklch::from_hex(0x34D399)));
        assert_eq!(oled.ground, crate::GROUND.0);
        assert_eq!(Knobs { caps: hud.caps, text: hud.text, accent: hud.accent, ground: hud.ground, ..oled }, hud, "the rest is the same");
        assert_eq!((hud.caps, none.page), (Caps::All, None));
        assert_eq!(overrides.page, None, "a fixed page would defeat light mode and the ground knob");
    }

    #[test]
    fn the_winter_preset_keeps_the_huds_type_and_blurs_nothing_over_its_moving_stage() {
        let (winter, hud) = (read(&[&extending("winter")]).0, read(&[&extending("hud")]).0);
        assert_eq!(winter.stage, Stage::Snow);
        assert_eq!(winter.decor, crate::Decor::NewYear);
        assert_eq!((winter.frost, winter.pop_frost, winter.pop_veil), (0., 0., 1.));
        let layout =
            |knobs: &Knobs| (knobs.style, knobs.caps, knobs.density, knobs.radius, knobs.text, knobs.font.clone(), knobs.mono.clone());
        assert_eq!(layout(&winter), layout(&hud));
        assert_eq!(winter.fallbacks, hud.fallbacks);
    }

    #[test]
    fn a_stage_and_page_decor_can_be_selected_and_cleared_independently() {
        use crate::{Decor, Effect, resolve};

        let drawn = |knobs: &Knobs| resolve(knobs, &Overrides::default(), None);
        let mut own = knobs(r#"{"stage":"snow"}"#);
        assert_eq!((drawn(&own).stage.effect, drawn(&own).decor), (Some(Effect::Snow), Decor::None));
        let festive = knobs(r#"{"extends":"winter","stage":"plain","mode":"light"}"#);
        let theme = drawn(&festive);
        assert_eq!((theme.stage.effect, theme.decor, theme.dark), (None, Decor::NewYear, false));
        let change = edit(&mut own, &festive);
        assert_eq!(change["decor"], "new-year");
        assert_eq!(knobs(r#"{"extends":"winter","decor":"none"}"#).decor, Decor::None);
    }

    #[test]
    fn the_fallbacks_are_a_list_that_a_file_replaces_whole_and_a_change_writes_whole() {
        let preset = read(&[&base()]).0;
        assert_eq!(preset.fallbacks.iter().map(|family| &**family).collect::<Vec<_>>(), ["Exo 2", "Microsoft YaHei UI"]);
        assert_eq!(knobs(r#"{ "extends": "web" }"#).fallbacks, Vec::<std::sync::Arc<str>>::new());
        let own = knobs(r#"{ "fallbacks": ["Noto Sans"] }"#);
        assert_eq!(own.fallbacks.len(), 1, "the preset's list is not added to");
        assert_eq!(knobs(r#"{ "fallbacks": "Noto Sans" }"#).fallbacks, preset.fallbacks, "not a list: skipped");
        let change = changes(&preset, &own);
        assert_eq!(change.keys().collect::<Vec<_>>(), ["fallbacks"]);
    }

    #[test]
    fn no_file_or_an_unknown_preset_is_the_base() {
        let base = read(&[&base()]).0;
        assert!(stored("[1]").is_none());
        assert_eq!(knobs(r#"{ "extends": "impusle", "text": 17 }"#), Knobs { text: 17., ..base });
    }

    #[test]
    fn a_patch_changes_only_its_keys() {
        assert_eq!(knobs(r#"{ "extends": "web", "surface": "glass" }"#), Knobs { surface: Surface::Glass, ..Knobs::default() });
    }

    #[test]
    fn a_bad_value_is_skipped_and_the_rest_kept() {
        let knobs = knobs(r#"{ "extends": "web", "radius": "big", "mode": "light", "nope": 1, "accent": "lime" }"#);
        assert_eq!(knobs, Knobs { mode: Mode::Light, ..Knobs::default() });
    }

    #[test]
    fn a_bad_value_in_a_layer_keeps_the_one_below() {
        let (file, session) = (parse(r#"{ "extends": "web", "radius": 4 }"#).unwrap(), parse(r#"{ "radius": "big" }"#).unwrap());
        assert_eq!(read(&[&file, &session]).0.radius, 4.);
        let session = parse(r#"{ "radius": 1e100, "mode": "light" }"#).unwrap();
        assert_eq!((read(&[&file, &session]).0.radius, read(&[&file, &session]).0.mode), (4., Mode::Light));
    }

    #[test]
    fn a_newer_file_is_read_as_far_as_it_is_understood_and_keeps_its_version() {
        let json = r#"{ "version": 9, "extends": "web", "mode": "light", "hologram": "full" }"#;
        assert_eq!(knobs(json).mode, Mode::Light);
        assert_eq!(stored(json).unwrap()["version"], 9);
    }

    #[test]
    fn motion_is_full_unless_the_file_says_less() {
        assert_eq!(knobs("{}").motion, Motion::Full);
        assert_eq!(knobs(r#"{ "motion": "reduced" }"#).motion, Motion::Reduced);
        assert_eq!(knobs(r#"{ "motion": "none" }"#).motion, Motion::None);
        assert_eq!(knobs(r#"{ "motion": "wild" }"#).motion, Motion::Full);
    }

    #[test]
    fn a_popup_pours_unless_the_file_names_another_way() {
        assert_eq!(knobs("{}").popup, Popup::Pour);
        assert_eq!(knobs(r#"{ "popup": "fade" }"#).popup, Popup::Fade);
        assert_eq!(knobs(r#"{ "popup": "explode" }"#).popup, Popup::Pour);
    }

    #[test]
    fn a_nested_key_keeps_its_siblings() {
        let before = Knobs::default().accent_color(None);
        let hue = |layers: &[&Patch]| {
            let accent = read(layers).0.accent_color(None);
            (accent.h, accent.l, accent.c)
        };
        assert_eq!(hue(&[&parse(r#"{ "extends": "web", "accent": { "h": 30 } }"#).unwrap()]), (30., before.l, before.c));
        let (auto, partial) = (parse(r#"{ "extends": "web", "accent": "auto" }"#).unwrap(), parse(r#"{ "accent": { "h": 30 } }"#).unwrap());
        assert_eq!(read(&[&auto]).0.accent, Accent::AUTO);
        assert_eq!(hue(&[&auto, &partial]), (30., before.l, before.c));
    }

    #[test]
    fn a_first_version_file_keeps_its_look() {
        let knobs = read(&[&stored(r#"{ "mode": "light", "tint": false, "font": 18 }"#).unwrap()]).0;
        assert_eq!((knobs.mode, knobs.tint, knobs.text, &knobs.font), (Mode::Light, 0., 18., &Knobs::default().font));
        assert_eq!(&*read(&[&stored(r#"{ "font": "Inter" }"#).unwrap()]).0.font, "Inter");
    }

    #[test]
    fn noses_are_on_unless_the_file_turns_them_off() {
        assert!(knobs("{}").nose);
        assert!(!knobs(r#"{ "nose": false }"#).nose);
        let mut patch = extending("hud");
        let before = read(&[&patch]).0;
        let delta = changes(&before, &Knobs { nose: false, ..before.clone() });
        assert_eq!(delta.keys().collect::<Vec<_>>(), ["nose"]);
        patch.extend(delta);
        assert!(!read(&[&patch]).0.nose);
    }

    #[test]
    fn overrides_are_read_key_by_key() {
        let (_, overrides) = read(&[&parse(r##"{ "overrides": { "page": "#1A1D19", "text": "white", "bg": "#000000" } }"##).unwrap()]);
        assert_eq!(overrides, Overrides { page: Some(Oklch::from_hex(0x1A1D19)), ..Overrides::default() });
    }

    #[test]
    fn a_change_is_only_its_keys() {
        let mut patch = extending("hud");
        let before = read(&[&patch]).0;
        let after = Knobs { radius: 4., ..before.clone() };
        let delta = changes(&before, &after);
        assert_eq!(delta.keys().collect::<Vec<_>>(), ["radius"]);
        assert_eq!(changes(&before, &Knobs { contrast: 0.816, ..before.clone() })["contrast"].to_string(), "0.816");
        patch.extend(delta);
        assert_eq!(read(&[&patch]).0, after);
    }

    #[test]
    fn defaults_strips_version_and_extends_and_keeps_other_keys() {
        let raw = parse(r##"{ "version": 9, "extends": "web", "font": "Noto Sans", "overrides": { "page": "#111111" } }"##).unwrap();
        let cleaned = defaults(raw);
        assert!(!cleaned.contains_key("version") && !cleaned.contains_key("extends"));
        assert_eq!(cleaned["font"], "Noto Sans");
        assert_eq!(cleaned["overrides"]["page"], "#111111");
    }

    #[test]
    fn edit_skips_invalid_values_and_accepts_valid_siblings() {
        let mut current = read(&[&extending("hud")]).0;
        let orig_contrast = current.contrast;
        let orig_accent = current.accent;
        let next = Knobs {
            contrast: f32::NAN,
            ground: f32::INFINITY,
            lift: f32::NEG_INFINITY,
            accent: Accent::Set(Oklch::new(1.5, 0.2, 30.)),
            radius: 12.,
            nose: false,
            ..current.clone()
        };
        let delta = edit(&mut current, &next);
        assert_eq!(
            (delta.len(), delta.get("radius").and_then(Value::as_f64), delta.get("nose").and_then(Value::as_bool)),
            (2, Some(12.), Some(false))
        );
        assert_eq!(current.contrast, orig_contrast);
        assert_eq!(current.accent, orig_accent);
        assert!((current.radius, current.nose) == (12., false));
    }

    #[test]
    fn edit_matches_read_across_edits() {
        let def = defaults(parse(r##"{ "font": "Noto Sans", "fallbacks": ["Meiryo"], "overrides": { "page": "#141414" } }"##).unwrap());
        let mut file = parse(r##"{ "version": 1, "extends": "hud", "contrast": 1.1, "overrides": { "text": "#EEEEEE" } }"##).unwrap();
        let mut session = parse(r#"{ "radius": 6, "accent": { "h": 30 } }"#).unwrap();
        let (mut knobs, overrides) = read(&[&def, &file, &session]);
        let mut rng = 0x9E37_79B9_7F4A_7C15u64;
        fn next_u64(rng: &mut u64) -> u64 {
            *rng ^= *rng << 13;
            *rng ^= *rng >> 7;
            *rng ^= *rng << 17;
            *rng
        }
        fn pick_f32(rng: &mut u64, lo: f32, hi: f32) -> f32 {
            match next_u64(rng) % 12 {
                0 => f32::NAN,
                1 => f32::INFINITY,
                2 => f32::MAX,
                _ => lo + (next_u64(rng) % 10_000) as f32 / 10_000. * (hi - lo),
            }
        }
        for step in 0..80 {
            let mut candidate = knobs.clone();
            match (step + 3) % 13 {
                0 => {
                    candidate.accent = if step % 2 == 1 {
                        Accent::AUTO
                    } else {
                        Accent::Set(Oklch::new(pick_f32(&mut rng, 0., 1.2), pick_f32(&mut rng, 0., 0.5), pick_f32(&mut rng, -30., 400.)))
                    }
                }
                1 => candidate.mode = Mode::ALL[next_u64(&mut rng) as usize % Mode::ALL.len()],
                2 => candidate.contrast = pick_f32(&mut rng, 0.5, 1.5),
                3 => {
                    candidate.ground = pick_f32(&mut rng, -0.1, 0.15);
                    candidate.lift = pick_f32(&mut rng, 0., 1.5);
                    candidate.tint = pick_f32(&mut rng, 0., 1.);
                }
                4 => candidate.surface = Surface::ALL[next_u64(&mut rng) as usize % Surface::ALL.len()],
                5 => {
                    candidate.veil = pick_f32(&mut rng, 0., 1.);
                    candidate.frost = pick_f32(&mut rng, 0., 32.);
                    candidate.lens = pick_f32(&mut rng, 0., 40.);
                    candidate.pop_veil = pick_f32(&mut rng, 0., 1.);
                    candidate.pop_frost = pick_f32(&mut rng, 0., 32.);
                    candidate.pop_lift = pick_f32(&mut rng, 0., 1.5);
                }
                6 => candidate.density = Density::ALL[next_u64(&mut rng) as usize % Density::ALL.len()],
                7 => {
                    candidate.radius = pick_f32(&mut rng, 0., 28.);
                    candidate.text = pick_f32(&mut rng, 12., 19.);
                }
                8 => {
                    candidate.font = ["Inter", "Chakra Petch", "system-ui"][next_u64(&mut rng) as usize % 3].into();
                    candidate.mono = ["JetBrains Mono", "Consolas"][next_u64(&mut rng) as usize % 2].into();
                    candidate.fallbacks = if step % 3 == 0 { vec![] } else { vec!["Exo 2".into(), "Noto Sans".into()] };
                }
                9 => candidate.style = Style::ALL[next_u64(&mut rng) as usize % Style::ALL.len()],
                10 => {
                    candidate.stage = Stage::ALL[next_u64(&mut rng) as usize % Stage::ALL.len()];
                    candidate.media = (step % 2 == 0).then(|| "/art/bg.png".into());
                }
                11 => {
                    candidate.blur = pick_f32(&mut rng, 0., 48.);
                    candidate.dim = pick_f32(&mut rng, 0., 1.);
                    candidate.fps = pick_f32(&mut rng, 1., 60.);
                }
                _ => {
                    candidate.nose = next_u64(&mut rng).is_multiple_of(2);
                    candidate.popup = Popup::ALL[next_u64(&mut rng) as usize % Popup::ALL.len()];
                    candidate.motion = Motion::ALL[next_u64(&mut rng) as usize % Motion::ALL.len()];
                }
            }
            let delta = edit(&mut knobs, &candidate);
            session.retain(|key, _| !delta.contains_key(key));
            file.extend(delta);
            let reloaded = read(&[&def, &file, &session]);
            assert_eq!((&knobs, &overrides), (&reloaded.0, &reloaded.1), "step {step}");
        }
    }
}
