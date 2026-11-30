//! The knobs, live, docked at the gallery's right: every control here writes one knob through the kit's `look`.

use std::{path::Path, sync::Arc};

use gpui_kit::{
    App, ClipboardItem, Context, Div, IntoElement, ParentElement, PathPromptOptions, SharedString, Styled, div, prelude::*, px,
};

use tweak_theme::{
    ACCENTS, Accent, BLUR, CONTRAST, Choices, FPS, FROST, GROUND, Knobs, LENS, LIFT, Oklch, PRESETS, RADIUS, Stage, Surface, TEXT, VEIL,
};

use tweak_ui::{
    Role, Text, hsla,
    look::{self, tweak},
    tokens,
    widgets::{
        Dropdown, Edge, MenuEvent, Press, Size, Slider, Variant, bar, button, clipped, eyebrow, hint, icon, icon_button, segmented, swatch,
        switch, title,
    },
};

use crate::{app::Gallery, faces::select_face, icons};

/// The dock's width: its part's size comes from here, not from what it draws.
pub(crate) const WIDTH: f32 = 320.;

impl Gallery {
    pub(crate) fn tweaks_dock(&self, cx: &Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        let header = div().flex().items_center().justify_between().child(title("Tweaks", cx)).child(
            icon_button("close-tweaks", "Close tweaks", icon(icons::CLOSE, 12., t.color.text_3), 28., cx)
                .on_press(cx.listener(|gallery, _, _, cx| gallery.show_tweaks(false, cx))),
        );
        bar(Edge::Left, cx)
            .id("tweaks")
            .size_full()
            .p(t.u(4.))
            .flex()
            .flex_col()
            .gap(t.u(5.))
            .occlude()
            .overflow_y_scroll()
            .child(header)
            .children(self.knobs(cx))
    }

    fn knobs(&self, cx: &Context<Self>) -> Vec<Div> {
        let knobs = look::knobs(cx);
        // The sliders show the accent drawn; a drag from `auto` sets it.
        let (auto, accent) = (knobs.accent == Accent::AUTO, look::accent(cx));
        let picked = (!auto).then(|| accent.hex());
        let (variant, role) = if auto { (Variant::Soft, Role::Accent) } else { (Variant::Outline, Role::Neutral) };
        vec![
            group("PRESET", cx).child(div().flex().gap(px(6.)).children(PRESETS.iter().map(|&(name, _)| {
                let label = name[..1].to_uppercase() + &name[1..];
                button(name, label, Variant::Outline, Role::Neutral, Size::Sm, cx).on_press(move |_, _, cx| look::pick(cx, name))
            }))),
            group("ACCENT", cx)
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap(px(6.))
                        .children(ACCENTS.iter().enumerate().map(|(index, &hex)| {
                            let preset = Oklch::from_hex(hex);
                            swatch(("accent", index), format!("#{hex:06X}"), hsla(preset.into()), picked == Some(hex), cx)
                                .on_press(move |_, _, cx| tweak(cx, |knobs| knobs.accent = Accent::Set(preset)))
                        }))
                        .child(
                            button("accent-auto", "Auto", variant, role, Size::Sm, cx)
                                .on_press(|_, _, cx| tweak(cx, |knobs| knobs.accent = Accent::AUTO)),
                        ),
                )
                .child(range("Lightness", accent.l, (0.3, 0.95), 2, move |k, v| k.accent = Accent::Set(accent.with_l(v)), cx))
                .child(range("Chroma", accent.c, (0., 0.37), 3, move |k, v| k.accent = Accent::Set(accent.with_c(v)), cx))
                .child(range("Hue", accent.h, (0., 360.), 0, move |k, v| k.accent = Accent::Set(Oklch { h: v, ..accent }), cx)),
            group("MODE", cx).child(pick("mode", knobs.mode, |k, v| k.mode = v)),
            range("Contrast", knobs.contrast, CONTRAST, 2, |k, v| k.contrast = v, cx),
            range("Ground: the page's lightness", knobs.ground, GROUND, 3, |k, v| k.ground = v, cx),
            range("Lift: panels off the page", knobs.lift, LIFT, 2, |k, v| k.lift = v, cx),
            range("Pop lift: menus, dialogs off the page", knobs.pop_lift, LIFT, 2, |k, v| k.pop_lift = v, cx),
            range("Tint: the accent's hue in the greys", knobs.tint, (0., 1.), 2, |k, v| k.tint = v, cx),
            group("STYLE", cx).child(pick("style", knobs.style, |k, v| k.style = v)),
            // Translucent faces are tuned to what lies behind them.
            group("SURFACE", cx)
                .child(pick("surface", knobs.surface, |k, v| k.surface = v))
                .when(knobs.surface != Surface::Flat, |group| {
                    group
                        .child(range("Veil: its own color over the stage", knobs.veil, VEIL, 2, |k, v| k.veil = v, cx))
                        .child(range("Frost: the blur behind", knobs.frost, FROST, 0, |k, v| k.frost = v, cx))
                        .child(range("Pop veil: menus, dialogs", knobs.pop_veil, VEIL, 2, |k, v| k.pop_veil = v, cx))
                        .child(range("Pop frost", knobs.pop_frost, FROST, 0, |k, v| k.pop_frost = v, cx))
                })
                .when(knobs.surface == Surface::Glass, |group| {
                    group.child(range("Lens: the edge's bend", knobs.lens, LENS, 0, |k, v| k.lens = v, cx))
                }),
            group("STAGE", cx)
                .child(self.stage_menu(knobs.stage, cx))
                .when(matches!(knobs.stage, Stage::Image | Stage::Video), |group| self.media(knobs, group, cx)),
            group("DENSITY", cx).child(pick("density", knobs.density, |k, v| k.density = v)),
            group("MOTION", cx).child(pick("motion", knobs.motion, |k, v| k.motion = v)),
            group("SHAPE", cx)
                .child(range("Radius", knobs.radius, RADIUS, 0, |k, v| k.radius = v, cx))
                .child(range("Text", knobs.text, TEXT, 1, |k, v| k.text = v, cx))
                .child(
                    div().flex().items_center().justify_between().child(hint("Nose: a pop points at its target", cx)).child(
                        switch("nose", "Nose", knobs.nose, cx).on_press(move |_, _, cx| tweak(cx, |knobs| knobs.nose = !knobs.nose)),
                    ),
                ),
            group("THEME FILE", cx).child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(6.))
                    .child(button("copy", "Copy JSON", Variant::Soft, Role::Accent, Size::Sm, cx).on_press(|_, _, cx| {
                        if let Some(json) = look::json(cx) {
                            cx.write_to_clipboard(ClipboardItem::new_string(json));
                        }
                    }))
                    .child(button("paste", "Paste", Variant::Outline, Role::Neutral, Size::Sm, cx).on_press(|_, _, cx| {
                        if let Some(json) = cx.read_from_clipboard().and_then(|item| item.text()) {
                            look::paste(cx, &json);
                        }
                    })),
            ),
        ]
    }

    /// Six options: a segmented row would not fit the dock.
    fn stage_menu(&self, current: Stage, cx: &Context<Self>) -> Dropdown {
        let at = Stage::ALL.iter().position(|&stage| stage == current).unwrap_or(0);
        let this = cx.weak_entity();
        Dropdown::new(
            |label| select_face("stage-menu", label, cx),
            "Stage",
            Stage::ALL.iter().map(|stage| stage.label()),
            at,
            move |event, _, cx| {
                if let MenuEvent::Pick(at) = event {
                    tweak(cx, |knobs| knobs.set_stage(Stage::ALL[at]));
                }
                this.update(cx, |gallery, cx| {
                    gallery.stage_menu = matches!(event, MenuEvent::Open(true));
                    cx.notify();
                })
                .ok();
            },
        )
        .open(self.stage_menu)
    }

    /// An image or video stage's file, its blur or frame cap, and its dim.
    fn media(&self, knobs: &Knobs, group: Div, cx: &Context<Self>) -> Div {
        let name = knobs.media.as_deref().and_then(|path| Path::new(path).file_name()).map(|name| name.to_string_lossy().into_owned());
        let file = div()
            .flex()
            .items_center()
            .justify_between()
            .gap(px(6.))
            .child(
                clipped("media-file", Text::Hint, name.unwrap_or_else(|| "No file".into())).min_w_0().text_color(tokens(cx).color.text_3),
            )
            .child(button("media", "Choose file", Variant::Outline, Role::Neutral, Size::Sm, cx).on_press(|_, _, cx| choose(cx)));
        let pace = match knobs.stage {
            // Whole frames: the knob takes the rounded value, so the thumb snaps to it.
            Stage::Video => range("Max fps", knobs.fps, FPS, 0, |k, v| k.fps = v.round(), cx),
            _ => range("Blur", knobs.blur, BLUR, 0, |k, v| k.blur = v, cx),
        };
        let dim = range("Dim: the page's color over it", knobs.dim, (0., 1.), 2, |k, v| k.dim = v, cx);
        group.child(file).child(pace).child(dim)
    }
}

/// The stage's file, from the system's picker.
fn choose(cx: &mut App) {
    let chosen = cx.prompt_for_paths(PathPromptOptions { files: true, directories: false, multiple: false, prompt: None });
    cx.spawn(async move |cx| {
        let Ok(Ok(Some(paths))) = chosen.await else { return };
        if let Some(path) = paths.first().and_then(|path| path.to_str()) {
            let path: Arc<str> = path.into();
            cx.update(|cx| tweak(cx, |knobs| knobs.media = Some(path)));
        }
    })
    .detach();
}

fn group(name: &'static str, cx: &App) -> Div {
    div().flex().flex_col().gap(tokens(cx).u(2.)).child(eyebrow(name, cx))
}

fn pick<T: Choices>(id: &'static str, current: T, set: fn(&mut Knobs, T)) -> impl IntoElement + use<T> {
    let at = T::ALL.iter().position(|&option| option == current).unwrap_or(0);
    segmented(id, id, T::ALL.iter().map(|option| option.label()), at, move |at, _, cx| tweak(cx, |knobs| set(knobs, T::ALL[at])))
}

fn range(name: &'static str, value: f32, bounds: (f32, f32), decimals: usize, set: impl Fn(&mut Knobs, f32) + 'static, cx: &App) -> Div {
    let slider = Slider::new(name, name, value, bounds, move |value, _, cx| tweak(cx, |knobs| set(knobs, value)));
    let shown = hint(SharedString::from(format!("{value:.decimals$}")), cx).text_color(tokens(cx).color.text_2);
    div().flex().flex_col().gap(px(4.)).child(div().flex().justify_between().child(hint(name, cx)).child(shown)).child(slider)
}
