//! The look being edited, its one owner: the app's theme file, a run's keys over it, and what the stage's media
//! suggests for `accent: auto`. Only the file's patch is saved, so a key never touched keeps following its preset.

use std::rc::Rc;

use gpui_kit::{App, Context, Global};
use tweak_theme::{Accent, Knobs, Oklch, Patch, Picked, base, changes, extending, parse, read, resolve, stored};

use crate::Stage;

type Save = Rc<dyn Fn(String, &mut App)>;

struct Look {
    file: Patch,
    session: Patch,
    knobs: Knobs,
    picked: Option<Picked>,
    save: Save,
}

impl Global for Look {}

/// Publishes the look of `file`, the app's theme file as read (none or damaged: the base), with `session`'s keys over
/// it for this run, never saved; `save` gets the file's JSON after each change to write it where the app keeps it.
/// Call it before a window opens: every `Stage` made after it suggests its media's accent.
pub fn open(cx: &mut App, file: Option<&str>, session: Option<&str>, save: impl Fn(String, &mut App) + 'static) {
    let file = file.and_then(stored).unwrap_or_else(base);
    let session = session.and_then(parse).unwrap_or_default();
    cx.set_global(Look { file, session, knobs: Knobs::default(), picked: None, save: Rc::new(save) });
    cx.observe_new(|_: &mut Stage, _, cx: &mut Context<Stage>| {
        let stage = cx.entity();
        App::subscribe(cx, &stage, |_, picked: &Picked, cx| suggest(cx, picked.clone())).detach();
    })
    .detach();
    publish(cx);
}

/// The knobs on screen, file and session together.
pub fn knobs(cx: &App) -> &Knobs {
    &cx.global::<Look>().knobs
}

/// A knob change: drawn at once, then saved. What the user sets wins over the session's keys.
pub fn tweak(cx: &mut App, edit: impl FnOnce(&mut Knobs)) {
    let look = cx.global_mut::<Look>();
    let mut knobs = look.knobs.clone();
    edit(&mut knobs);
    // A drag past a slider's end sends the same value on every move.
    if knobs == look.knobs {
        return;
    }
    let delta = changes(&look.knobs, &knobs);
    look.session.retain(|key, _| !delta.contains_key(key));
    look.file.extend(delta);
    publish(cx);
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
    look.picked = Some(picked);
    if look.knobs.accent == Accent::AUTO {
        publish(cx);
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
    let look = cx.global::<Look>();
    let (knobs, overrides) = read(&[&look.file, &look.session]);
    crate::set(cx, &resolve(&knobs, &overrides, look.picked.as_ref()));
    cx.global_mut::<Look>().knobs = knobs;
}

fn save(cx: &mut App) {
    if let Some(json) = json(cx) {
        let save = Rc::clone(&cx.global::<Look>().save);
        save(json, cx);
    }
}
