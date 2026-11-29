//! The theme file: a patch over a preset, kept as the user wrote it, never the resolved result, so a key left out keeps
//! following its preset.

use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Map, Value};

use crate::knobs::{Knobs, Overrides};

/// A theme file as written: `version`, `extends`, knobs and `overrides`, each key optional.
pub type Patch = Map<String, Value>;

pub const VERSION: u64 = 1;

/// What a file that names no preset, or an unknown one, extends.
const BASE: (&str, &str) = ("hud", include_str!("../presets/hud.json"));

/// Built-in looks by name, each a patch over the defaults.
pub const PRESETS: [(&str, &str); 2] = [("web", "{}"), BASE];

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
    extending(BASE.0)
}

/// Before `version` a file was knobs over the web's defaults, `tint` on or off, a number `font` the body's size.
fn upgrade(mut patch: Patch) -> Patch {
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

/// The preset the last layer names, over the defaults, then each layer's keys in turn; a bad or unknown value is
/// skipped with a log, so the layer below keeps that key.
pub fn read(layers: &[&Patch]) -> (Knobs, Overrides) {
    let named = layers.iter().rev().find_map(|layer| layer.get("extends")?.as_str()).unwrap_or(BASE.0);
    let (_, json) = PRESETS.into_iter().find(|(preset, _)| *preset == named).unwrap_or_else(|| {
        log::warn!("theme: no preset {named}");
        BASE
    });
    let preset = parse(json).expect("presets parse");
    let (mut knobs, mut overrides) = (Knobs::default(), Overrides::default());
    for (key, value) in [&preset].into_iter().chain(layers.iter().copied()).flatten() {
        match (key.as_str(), value) {
            ("version", _) | ("extends", Value::String(_)) => {}
            ("extends", _) => log::warn!("theme: extends skipped: not a name"),
            ("overrides", Value::Object(set)) => set.iter().for_each(|(key, value)| trial(&mut overrides, key, value)),
            ("overrides", _) => log::warn!("theme: overrides skipped: not an object"),
            _ => trial(&mut knobs, key, value),
        }
    }
    (knobs, overrides)
}

/// Each knob `after` changes from `before`, whole: what a change writes, so the rest keeps following the preset.
pub fn changes(before: &Knobs, after: &Knobs) -> Patch {
    let (Value::Object(before), Value::Object(after)) = (object(before), object(after)) else { return Patch::new() };
    after.into_iter().filter(|(key, value)| before.get(key) != Some(value)).collect()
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
    match serde_json::from_value::<T>(whole) {
        // A number past f32 reads as infinity, which writes as null: only a round trip shows it.
        Ok(read) if serde_json::from_value::<T>(object(&read)).is_ok() => *into = read,
        Ok(_) => log::warn!("theme: {key} skipped: out of range"),
        Err(error) => log::warn!("theme: {key} skipped: {error}"),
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
        knobs::{Mode, Motion, Style, Surface},
    };

    fn knobs(json: &str) -> Knobs {
        read(&[&parse(json).unwrap()]).0
    }

    #[test]
    fn every_preset_is_whole_knobs() {
        for (name, json) in PRESETS {
            serde_json::from_str::<Knobs>(json).unwrap_or_else(|error| panic!("{name}: {error}"));
        }
        let hud = read(&[&extending("hud")]).0;
        assert_eq!((hud.style, hud.radius, &*hud.font), (Style::Hud, 0., "Chakra Petch"));
    }

    #[test]
    fn the_fallbacks_are_a_list_that_a_file_replaces_whole_and_a_change_writes_whole() {
        let preset = read(&[&extending("hud")]).0;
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
}
