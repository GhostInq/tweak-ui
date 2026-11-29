use std::rc::Rc;

use gpui_kit::{
    AccessibleAction, App, Bounds, CursorStyle, DispatchPhase, ElementId, Entity, HitboxBehavior, IntoElement, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, RenderOnce, Role as Aria, ScrollEvent, SharedString, Styled, Window, canvas, div, fill, point,
    prelude::*, px, size,
};
use gpui_kit::{Div, Stateful, base::StyledExt};

use crate::tokens;
use crate::widgets::{
    control::ring,
    forward::{bare, element},
};

const HEIGHT: f32 = 18.;
const TRACK: f32 = 4.;
const THUMB: f32 = 14.;
/// A tick and the gap after it, which belongs to it so a drag never falls between two.
const TICK: (f32, f32, f32) = (6., 15., 3.);

type OnChange = Rc<dyn Fn(f32, &mut Window, &mut App)>;

/// Kept by id between frames: a drag outlives the frame it started in, and notches and keys may come faster than
/// frames.
#[derive(Default)]
struct Held {
    dragging: bool,
    /// The value drawn when a step was sent, and the value sent.
    sent: Option<(f32, f32)>,
}

/// A value in `range`, named `name`, set by a press or a drag anywhere along it, the arrows, or assistive tech. It takes
/// a width (`.w(..)`); a stepped one in a ticked style is as wide as its ticks.
#[derive(IntoElement)]
pub struct Slider {
    id: ElementId,
    value: f32,
    range: (f32, f32),
    steps: Option<u8>,
    muted: bool,
    disabled: bool,
    on_change: OnChange,
    root: Stateful<Div>,
}

impl Slider {
    pub fn new(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        value: f32,
        range: (f32, f32),
        on_change: impl Fn(f32, &mut Window, &mut App) + 'static,
    ) -> Self {
        let (id, on_change) = (id.into(), Rc::new(on_change));
        let root = div().id(id.clone()).tab_index(0).role(Aria::Slider).aria_label(name);
        Self { id, value, range, steps: None, muted: false, disabled: false, on_change, root }
    }

    /// Snaps to `count` positions, ends included; a ticked style draws them and the wheel moves one.
    pub fn steps(mut self, count: u8) -> Self {
        self.steps = Some(count.max(2));
        self
    }

    /// Drawn without the accent: the value is set but not in effect.
    pub fn muted(mut self, muted: bool) -> Self {
        self.muted = muted;
        self
    }

    /// Takes no input, the wheel and the keys included, so the page scrolls over it; no tab stop.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

element!(Slider, root, stateful);

impl RenderOnce for Slider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { id, value, range, steps, muted, disabled, on_change, root } = self;
        let (root, style) = bare(root);
        let held = window.use_keyed_state(id.clone(), cx, |_, _| Held::default());
        // A step drawn, or a value from elsewhere: the next step starts from what is drawn.
        held.update(cx, |held, _| held.sent = held.sent.filter(|&(drawn, _)| drawn == value));
        let t = tokens(cx);
        let (c, thumb) = (t.color, t.thumb_shadow.clone());
        let lit = if muted { c.text_4 } else { c.accent.base };
        let ticks = steps.filter(|_| t.character.ticks);
        let span = range.1 - range.0;
        let fraction = snap(((value - range.0) / span).clamp(0., 1.), steps);
        let (stepped, change) = (held.clone(), on_change.clone());
        let nudge = move |by: f32, window: &mut Window, cx: &mut App| change(step(&stepped, value, range, steps, by, cx), window, cx);
        let (wheel, keys, up, down) = (nudge.clone(), nudge.clone(), nudge.clone(), nudge);
        let element = canvas(
            move |bounds, window, _| window.insert_hitbox(bounds, HitboxBehavior::Normal),
            move |bounds: Bounds<Pixels>, hitbox, window, _| {
                // A track's ends sit half a thumb in, so the thumb stays inside the hitbox at either end.
                let (start, width) = match ticks {
                    Some(_) => (bounds.left(), bounds.size.width),
                    None => (bounds.left() + px(THUMB / 2.), (bounds.size.width - px(THUMB)).max(px(1.))),
                };
                match ticks {
                    Some(count) => {
                        let level = (fraction * f32::from(count - 1)).round() as u8;
                        for tick in 0..count {
                            let x = bounds.left() + px(f32::from(tick) * (TICK.0 + TICK.2));
                            let cell = Bounds::new(point(x, bounds.center().y - px(TICK.1 / 2.)), size(px(TICK.0), px(TICK.1)));
                            window.paint_quad(fill(cell, if tick <= level { lit } else { c.stroke_1 }));
                        }
                    }
                    None => {
                        let mid = bounds.center().y;
                        let track = Bounds::new(point(start, mid - px(TRACK / 2.)), size(width, px(TRACK)));
                        window.paint_quad(fill(track, c.stroke_2).corner_radii(px(TRACK / 2.)));
                        let x = start + width * fraction;
                        window.paint_quad(fill(Bounds::new(track.origin, size(x - start, px(TRACK))), lit).corner_radii(px(TRACK / 2.)));
                        let knob = Bounds::new(point(x - px(THUMB / 2.), mid - px(THUMB / 2.)), size(px(THUMB), px(THUMB)));
                        window.paint_drop_shadows(knob, px(THUMB / 2.).into(), &[thumb]);
                        window.paint_quad(fill(knob, c.thumb).corner_radii(px(THUMB / 2.)));
                    }
                }
                if disabled {
                    return;
                }
                window.set_cursor_style(CursorStyle::PointingHand, &hitbox);

                let value_at = move |x: Pixels| match ticks {
                    // The tick under the pointer, its gap included.
                    Some(count) => {
                        let tick = ((x - start) / px(TICK.0 + TICK.2)).floor().clamp(0., f32::from(count - 1));
                        range.0 + tick / f32::from(count - 1) * span
                    }
                    None => range.0 + snap(((x - start) / width).clamp(0., 1.), steps) * span,
                };
                if steps.is_some() {
                    let wheel_hitbox = hitbox.clone();
                    window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
                        if phase == DispatchPhase::Bubble && wheel_hitbox.should_handle_scroll(window) {
                            let up = event.delta.pixel_delta(window.line_height()).y > px(0.);
                            wheel(if up { 1. } else { -1. }, window, cx);
                            // Keeps the page from scrolling under it.
                            cx.stop_propagation();
                        }
                    });
                }
                let (pressed, moved, dragging) = (held.clone(), held.clone(), held);
                let change = on_change.clone();
                // A step after a press or a drag, before its frame, starts from where the pointer put it.
                window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble && event.button == MouseButton::Left && hitbox.is_hovered(window) {
                        let to = value_at(event.position.x);
                        pressed.update(cx, |held, _| *held = Held { dragging: true, sent: Some((value, to)) });
                        change(to, window, cx);
                    }
                });
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble && event.pressed_button == Some(MouseButton::Left) && moved.read(cx).dragging {
                        let to = value_at(event.position.x);
                        moved.update(cx, |held, _| held.sent = Some((value, to)));
                        on_change(to, window, cx);
                    }
                });
                // Capture: a release that something else stops still ends the drag.
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                        dragging.update(cx, |held, _| held.dragging = false);
                    }
                });
            },
        );
        // The track fills the root, which has a size of its own until the caller gives it another.
        let shown = ring(root, false, cx)
            .aria_numeric_value(f64::from(value))
            .aria_min_numeric_value(f64::from(range.0))
            .aria_max_numeric_value(f64::from(range.1))
            .map(|shown| match ticks {
                Some(count) => shown.flex_none().w(px(f32::from(count) * (TICK.0 + TICK.2))).h(px(TICK.1)),
                None => shown.w_full().h(px(HEIGHT)),
            })
            .child(element.size_full())
            .refine_style(&style);
        if disabled {
            // A press of any button would focus it, as it is focusable.
            return shown.tab_stop(false).on_any_mouse_down(|_, window, _| window.prevent_default());
        }
        shown
            .on_key_down(move |event, window, cx| {
                let by = match event.keystroke.key.as_str() {
                    "left" | "down" => -1.,
                    "right" | "up" => 1.,
                    _ => return,
                };
                keys(by, window, cx);
                cx.stop_propagation();
            })
            .on_a11y_action(AccessibleAction::Increment, move |_, window, cx| up(1., window, cx))
            .on_a11y_action(AccessibleAction::Decrement, move |_, window, cx| down(-1., window, cx))
    }
}

/// The value `by` steps from the one last sent while the frame still draws the one it was sent from, so steps faster
/// than frames add up: a stepped slider's step, else a hundredth of the range.
fn step(held: &Entity<Held>, value: f32, range: (f32, f32), steps: Option<u8>, by: f32, cx: &mut App) -> f32 {
    let span = range.1 - range.0;
    let unit = steps.map_or(0.01, |count| 1. / f32::from(count - 1));
    let from = held.read(cx).sent.map_or(value, |(_, sent)| sent);
    let to = range.0 + snap(((from - range.0) / span + by * unit).clamp(0., 1.), steps) * span;
    held.update(cx, |held, _| held.sent = Some((value, to)));
    to
}

/// `fraction` at the nearest of `steps` positions, if any.
fn snap(fraction: f32, steps: Option<u8>) -> f32 {
    steps.map_or(fraction, |count| (fraction * f32::from(count - 1)).round() / f32::from(count - 1))
}
