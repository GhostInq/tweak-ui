//! The look being edited, its one owner: the app's theme file, a run's keys over it, and what the stage's media
//! suggests for `accent: auto`. Only the file's patch is saved, so a key never touched keeps following its preset.

use std::rc::Rc;

use gpui_kit::{App, Context, Global};
use tweak_theme::{Accent, Knobs, Oklch, Overrides, Patch, Picked, base, defaults, edit, extending, parse, read, resolve, stored};

use crate::Stage;

type Save = Rc<dyn Fn(String, &mut App)>;

struct Look {
    file: Patch,
    session: Patch,
    knobs: Knobs,
    overrides: Overrides,
    picked: Option<Picked>,
    save: Save,
}

impl Global for Look {}

struct Defaults(Patch);

impl Global for Defaults {}

/// Publishes the look of `file`, the app's theme file as read (none or damaged: the base), with `session`'s keys over
/// it for this run, never saved; `save` gets the file's JSON after each change to write it where the app keeps it.
/// Call it before a window opens: every `Stage` made after it suggests its media's accent.
pub fn open(cx: &mut App, file: Option<&str>, session: Option<&str>, save: impl Fn(String, &mut App) + 'static) {
    let file = file.and_then(stored).unwrap_or_else(base);
    let session = session.and_then(parse).unwrap_or_default();
    cx.set_global(Look { file, session, knobs: Knobs::default(), overrides: Overrides::default(), picked: None, save: Rc::new(save) });
    cx.observe_new(|_: &mut Stage, _, cx: &mut Context<Stage>| {
        let stage = cx.entity();
        App::subscribe(cx, &stage, |_, picked: &Picked, cx| suggest(cx, picked.clone())).detach();
    })
    .detach();
    publish(cx);
}

/// Sets a non-persistent defaults layer above the preset and below the file and session; never saved, kept across file
/// replacements, and ignores `extends` and `version`. An equal patch publishes nothing.
pub fn set_defaults(cx: &mut App, patch: Patch) {
    let patch = defaults(patch);
    if cx.try_global::<Defaults>().map_or(patch.is_empty(), |current| current.0 == patch) {
        return;
    }
    cx.set_global(Defaults(patch));
    if cx.has_global::<Look>() {
        publish(cx);
    }
}

/// The knobs on screen, defaults, file and session together.
pub fn knobs(cx: &App) -> &Knobs {
    &cx.global::<Look>().knobs
}

/// A knob change: drawn at once, then saved. What the user sets wins over the session's keys.
pub fn tweak(cx: &mut App, edit_fn: impl FnOnce(&mut Knobs)) {
    let look = cx.global_mut::<Look>();
    let mut next = look.knobs.clone();
    edit_fn(&mut next);
    // A drag past a slider's end sends the same value on every move.
    if next == look.knobs {
        return;
    }
    let delta = edit(&mut look.knobs, &next);
    if delta.is_empty() {
        return;
    }
    look.session.retain(|key, _| !delta.contains_key(key));
    look.file.extend(delta);
    let theme = resolve(&look.knobs, &look.overrides, look.picked.as_ref());
    crate::set(cx, &theme);
    save(cx);
}

/// The accent drawn, `auto` resolved.
pub fn accent(cx: &App) -> Oklch {
    let look = cx.global::<Look>();
    look.knobs.accent_color(look.picked.as_ref())
}

/// The file as it is saved.
pub fn json(cx: &App) -> Option<String> {
    serde_json::to_string_pretty(&cx.global::<Look>().file).ok()
}

/// A new file over `preset`.
pub fn pick(cx: &mut App, preset: &str) {
    replace(cx, extending(preset));
}

/// A pasted theme file replaces this one, as opening it would; anything but a JSON object changes nothing.
pub fn paste(cx: &mut App, json: &str) {
    if let Some(file) = stored(json) {
        replace(cx, file);
    }
}

/// Redraws only an `auto` accent.
fn suggest(cx: &mut App, picked: Picked) {
    let Some(look) = cx.try_global::<Look>() else { return };
    if look.picked.as_ref() == Some(&picked) {
        return;
    }
    let look = cx.global_mut::<Look>();
    let auto = look.knobs.accent == Accent::AUTO;
    look.picked = Some(picked);
    if auto {
        let theme = resolve(&look.knobs, &look.overrides, look.picked.as_ref());
        crate::set(cx, &theme);
    }
}

/// The user's own file, the session's keys dropped.
fn replace(cx: &mut App, file: Patch) {
    let look = cx.global_mut::<Look>();
    look.session.clear();
    look.file = file;
    publish(cx);
    save(cx);
}

fn publish(cx: &mut App) {
    let defaults = cx.try_global::<Defaults>().map(|defaults| &defaults.0);
    let look = cx.global::<Look>();
    let (knobs, overrides) = match defaults {
        Some(defaults) if !defaults.is_empty() => read(&[defaults, &look.file, &look.session]),
        _ => read(&[&look.file, &look.session]),
    };
    let theme = resolve(&knobs, &overrides, look.picked.as_ref());
    let look = cx.global_mut::<Look>();
    look.knobs = knobs;
    look.overrides = overrides;
    crate::set(cx, &theme);
}

fn save(cx: &mut App) {
    if let Some(json) = json(cx) {
        let save = Rc::clone(&cx.global::<Look>().save);
        save(json, cx);
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use gpui_kit::TestAppContext;
    use tweak_theme::{Motion, Style};

    use super::*;
    use crate::{Current, tokens};

    fn app_with_look(file: Option<&str>, session: Option<&str>) -> (TestAppContext, Rc<RefCell<Vec<String>>>) {
        let cx = TestAppContext::single();
        let saved = Rc::new(RefCell::new(Vec::new()));
        let sink = saved.clone();
        cx.update(|cx| {
            gpui_kit::init(cx);
            open(cx, file, session, move |json, _| sink.borrow_mut().push(json));
        });
        (cx, saved)
    }

    #[test]
    fn defaults_layer_order_overrides_and_ignores_preset_selection() {
        let (cx, saved) =
            app_with_look(Some(r##"{ "version": 1, "font": "Inter", "overrides": { "text": "#EEEEEE" } }"##), Some(r#"{ "text": 18 }"#));
        cx.update(|cx| {
            // Preset is hud (no extends in file -> hud default), file sets font, session sets text.
            set_defaults(
                cx,
                parse(
                    r##"{
                        "version": 9,
                        "extends": "web",
                        "font": "Noto Sans",
                        "mono": "Cascadia Mono",
                        "text": 12,
                        "fallbacks": ["Meiryo"],
                        "overrides": { "page": "#141414", "text": "#111111" }
                    }"##,
                )
                .unwrap(),
            );
            let k = knobs(cx);
            assert_eq!(k.style, Style::Hud, "defaults extends ignored; file keeps base hud preset");
            assert_eq!(&*k.font, "Inter", "file wins over defaults");
            assert_eq!(&*k.mono, "Cascadia Mono", "defaults wins over preset");
            assert_eq!(k.text, 18., "session wins over defaults");
            assert_eq!(k.fallbacks.iter().map(|f| &**f).collect::<Vec<_>>(), ["Meiryo"]);

            // Overrides merged key by key: page from defaults, text from file.
            let t = tokens(cx);
            assert_eq!(t.stage.base, crate::hsla(Oklch::from_hex(0x141414).into()));
            assert_eq!(t.color.text_1, crate::hsla(Oklch::from_hex(0xEEEEEE).into()));

            // Never saved into json or save callback.
            assert!(saved.borrow().is_empty(), "set_defaults never triggers save");
            let file_patch = parse(&json(cx).unwrap()).unwrap();
            assert!(!file_patch.contains_key("mono") && !file_patch.contains_key("fallbacks"));
            assert!(!file_patch["overrides"].as_object().unwrap().contains_key("page"));
        });
    }

    #[test]
    fn defaults_survive_pick_paste_and_no_republish_on_equal_patch() {
        let (cx, saved) = app_with_look(Some(r#"{ "version": 1, "extends": "hud" }"#), None);
        let publishes = Rc::new(RefCell::new(0usize));
        let hits = publishes.clone();
        cx.update(|cx| {
            cx.observe_global::<Current>(move |_| *hits.borrow_mut() += 1).detach();
        });
        let patch = parse(r#"{ "font": "Noto Sans", "fallbacks": ["Meiryo"] }"#).unwrap();
        cx.update(|cx| set_defaults(cx, patch.clone()));
        assert_eq!(*publishes.borrow(), 1);

        // Equal patch (even with ignored version/extends differences) publishes nothing.
        cx.update(|cx| set_defaults(cx, patch));
        cx.update(|cx| {
            set_defaults(cx, parse(r#"{ "version": 2, "extends": "web", "font": "Noto Sans", "fallbacks": ["Meiryo"] }"#).unwrap())
        });
        assert_eq!(*publishes.borrow(), 1);

        // Different patch republishes once.
        cx.update(|cx| set_defaults(cx, parse(r#"{ "font": "Roboto", "fallbacks": ["Meiryo"] }"#).unwrap()));
        assert_eq!(*publishes.borrow(), 2);
        assert!(saved.borrow().is_empty());

        // Survives pick and paste.
        cx.update(|cx| {
            pick(cx, "web");
            assert_eq!((knobs(cx).style, &*knobs(cx).font), (Style::Soft, "Roboto"));
            paste(cx, r#"{ "version": 1, "extends": "hud", "text": 17 }"#);
            assert_eq!((knobs(cx).style, knobs(cx).text, &*knobs(cx).font), (Style::Hud, 17., "Roboto"));
        });
    }

    #[test]
    fn defaults_can_be_set_before_open() {
        let cx = TestAppContext::single();
        cx.update(|cx| {
            gpui_kit::init(cx);
            set_defaults(cx, parse(r#"{ "font": "Noto Sans" }"#).unwrap());
            open(cx, None, None, |_, _| {});
            assert_eq!(&*knobs(cx).font, "Noto Sans");
        });
    }

    #[test]
    fn tweak_writes_only_changed_against_screen_and_matches_reload() {
        let (cx, saved) = app_with_look(
            Some(r##"{ "version": 1, "extends": "hud", "overrides": { "page": "#181818" } }"##),
            Some(r#"{ "radius": 6, "accent": { "h": 30 } }"#),
        );
        cx.update(|cx| {
            let def = parse(r#"{ "font": "Noto Sans", "fallbacks": ["Meiryo"] }"#).unwrap();
            set_defaults(cx, def.clone());

            // Tweak unrelated knob: defaults' font/fallbacks stay out of saved json.
            tweak(cx, |k| k.motion = Motion::None);
            assert_eq!(saved.borrow().len(), 1);
            let patch = parse(&json(cx).unwrap()).unwrap();
            assert_eq!(patch["motion"], "none");
            assert!(!patch.contains_key("font") && !patch.contains_key("fallbacks"));

            // Invalid edit skipped, valid sibling accepted, session key dropped only for accepted edit.
            let prev_accent = knobs(cx).accent;
            tweak(cx, |k| {
                k.contrast = f32::NAN;
                k.accent = Accent::Set(Oklch::new(2., 0.2, 10.));
                k.radius = 12.;
            });
            assert_eq!(saved.borrow().len(), 2);
            assert_eq!(knobs(cx).accent, prev_accent);
            assert_eq!(knobs(cx).radius, 12.);

            // Reloading the saved file + defaults + remaining session matches live knobs and overrides.
            let file_patch = stored(&json(cx).unwrap()).unwrap();
            let session = &cx.global::<Look>().session;
            assert!(!session.contains_key("radius") && session.contains_key("accent"));
            let (reloaded, reloaded_overrides) = read(&[&defaults(def), &file_patch, session]);
            assert_eq!(knobs(cx), &reloaded);
            assert_eq!(cx.global::<Look>().overrides, reloaded_overrides);

            // Tweaking font away from defaults and back to defaults writes to file against screen knobs.
            tweak(cx, |k| k.font = "Inter".into());
            tweak(cx, |k| k.font = "Noto Sans".into());
            assert_eq!(parse(&json(cx).unwrap()).unwrap()["font"], "Noto Sans");
        });
    }
}
