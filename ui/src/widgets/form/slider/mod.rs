mod look;
#[cfg(test)]
mod tests;

use std::rc::Rc;

use gpui_kit::{
    AccessibleAction, App, Axis, Bounds, CursorStyle, Deferred, DispatchPhase, ElementId, Entity, HitboxBehavior, IntoElement, MouseButton,
    MouseDownEvent, MouseMoveEvent, MouseUpEvent, Orientation, Pixels, RenderOnce, Role as Aria, ScrollEvent, SharedString, Styled, Window,
    base::Align, canvas, div, prelude::*, px,
};
use gpui_kit::{Div, FocusHandle, Stateful, base::StyledExt};

pub use look::SliderLook;
use look::{Chosen, Frame, Paint, snap};

use crate::widgets::{
    Side, Size,
    control::{Focus, ring},
    forward::{bare, element},
    place::{self, beside},
    surface::pop_bare,
    text,
};
use crate::{Text, tokens};

type OnChange = Rc<dyn Fn(Chosen, &mut Window, &mut App)>;
type Nudge = Rc<dyn Fn(usize, f32, &mut Window, &mut App)>;
type Label = Rc<dyn Fn(f32) -> SharedString>;

/// Kept by id between frames: a drag outlives the frame it started in, and notches and keys may come faster than
/// frames.
struct Held {
    /// The knob a press has, until it is let go.
    grab: Option<usize>,
    /// What was drawn when a step was sent, and what was sent.
    sent: Option<(Chosen, Chosen)>,
    /// The steps and the bounds it was drawn with: a step sent for others is off their grid.
    grid: (Option<u8>, (f32, f32)),
    /// Its own focus, a knob's each. A focus that moves draws the window again by itself, so a bubble that shows on the
    /// keyboard's needs no watch of it.
    focus: [FocusHandle; 2],
}

impl Held {
    /// What the last step sent, while the frame still draws what it was sent from, else `drawn`.
    fn latest(&self, drawn: Chosen) -> Chosen {
        self.sent.map_or(drawn, |(_, sent)| sent)
    }

    /// The knob a pointer at `share`, not yet on a step, takes, and the latest `drawn` with it there, kept as what was
    /// sent. The one held stays so, but two at one place are the pointer's to pick, or neither could leave.
    fn point(&mut self, drawn: Chosen, held: Option<usize>, share: f32, steps: Option<u8>) -> (usize, Chosen) {
        let chosen = self.latest(drawn);
        let knob = held.filter(|_| chosen.from != chosen.to).unwrap_or_else(|| chosen.nearest(share));
        let to = chosen.with(knob, snap(share, steps));
        (self.grab, self.sent) = (Some(knob), Some((drawn, to)));
        (knob, to)
    }
}

/// A value in `range`, named `name`, set by a press or a drag anywhere along it, the arrows, or assistive tech; or two,
/// from one to the other, each knob a tab stop of its own. It takes a width (`.w(..)`); a stepped one in a ticked look is
/// as wide as its ticks.
#[derive(IntoElement)]
pub struct Slider {
    id: ElementId,
    name: SharedString,
    /// The first of a range's two values.
    low: Option<f32>,
    value: f32,
    range: (f32, f32),
    steps: Option<u8>,
    look: Option<SliderLook>,
    axis: Axis,
    label: Option<Label>,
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
        Self::build(id, name, None, value, range, Rc::new(move |chosen, window, cx| on_change(real(range, chosen.to), window, cx)))
    }

    /// Two values, the lower and the higher, `value` and a press moves the nearer one; they do not pass each other.
    pub fn range(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        value: (f32, f32),
        range: (f32, f32),
        on_change: impl Fn(f32, f32, &mut Window, &mut App) + 'static,
    ) -> Self {
        let on_change: OnChange =
            Rc::new(move |chosen, window, cx| on_change(real(range, chosen.from), real(range, chosen.to), window, cx));
        Self::build(id, name, Some(value.0), value.1, range, on_change)
    }

    fn build(
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        low: Option<f32>,
        value: f32,
        range: (f32, f32),
        on_change: OnChange,
    ) -> Self {
        let (id, name) = (id.into(), name.into());
        let root = div().id(id.clone()).tab_index(0).role(Aria::Slider).aria_label(name.clone());
        Self {
            id,
            name,
            low,
            value,
            range,
            steps: None,
            look: None,
            axis: Axis::Horizontal,
            label: None,
            muted: false,
            disabled: false,
            on_change,
            root,
        }
    }

    /// Snaps to `count` positions, ends included; a ticked look draws them and the wheel moves one.
    pub fn steps(mut self, count: u8) -> Self {
        self.steps = Some(count.max(2));
        self
    }

    /// How it looks, in place of the style's.
    pub fn look(mut self, look: SliderLook) -> Self {
        self.look = Some(look);
        self
    }

    /// Runs up from the bottom, not along from the left: it takes a height (`.h(..)`, 160 until it is given one), and its bubble
    /// is beside the knob.
    pub fn vertical(mut self) -> Self {
        self.axis = Axis::Vertical;
        self
    }

    /// A bubble over the knob that says the value as `label` words it, while it is held and while the keyboard has it.
    pub fn label<S: Into<SharedString>>(mut self, label: impl Fn(f32) -> S + 'static) -> Self {
        self.label = Some(Rc::new(move |value| label(value).into()));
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
        let Self { id, name, low, value, range, steps, look, axis, label, muted, disabled, on_change, mut root } = self;
        let held = window.use_keyed_state(id.clone(), cx, |_, cx| Held {
            grab: None,
            sent: None,
            grid: (steps, range),
            focus: std::array::from_fn(|_| cx.focus_handle().tab_stop(true)),
        });
        let t = tokens(cx);
        let look = SliderLook::resolve(look, steps, t.character.ticks);
        let control = t.character.controls[Size::Md as usize].height;
        let share = |value| share_of(range, steps, value);
        let chosen = low.map_or(Chosen::upto(share(value)), |low| Chosen::between(share(low), share(value)));
        let paint = Paint::of(chosen, muted, t);
        let box_of = |root, cx: &App| {
            told(ring(root, false, cx), 0, chosen, range, axis).map(|shown| match (look.length(steps, axis), axis) {
                (None, _) => shown.w_full().h(px(look.thickness(control))),
                (Some(length), Axis::Horizontal) => shown.flex_none().w(px(length)).h(px(look.thickness(control))),
                (Some(length), Axis::Vertical) => shown.flex_none().h(px(length)).w(px(look.thickness(control))),
            })
        };
        if disabled {
            let (root, style) = bare(root);
            // A press let go while it was off is not a drag when it is on again.
            held.update(cx, |held, _| {
                held.grab = None;
                held.sent = None;
            });
            let paint_only = canvas(|_, _, _| (), move |bounds, (), window, _| look.paint(Frame { bounds, steps, axis }, &paint, window));
            // A press of any button would focus it, as it is focusable.
            return box_of(root, cx)
                .child(paint_only.size_full())
                .refine_style(&style)
                .aria_disabled(true)
                .tab_stop(false)
                .on_any_mouse_down(|_, window, _| window.prevent_default());
        }
        let caller = Focus::of(&mut root);
        let (root, style) = bare(root);
        held.update(cx, |held, _| {
            // A step drawn, a value from elsewhere or another grid: the next step starts from what is drawn.
            let kept = held.grid == (steps, range);
            held.grid = (steps, range);
            held.sent = held.sent.filter(|&(drawn, _)| kept && drawn == chosen);
        });
        let handles = held.update(cx, |held, _| [caller.or(held.focus[0].clone(), true), held.focus[1].clone()]);
        // Where it was drawn last, for a bubble to point at its knob.
        let seen = label.as_ref().map(|_| place::seen(&id, window, cx));
        let watch = seen.as_ref().map(|seen| place::watch(seen, None));
        let nudge: Nudge = {
            let (held, change) = (held.clone(), on_change.clone());
            Rc::new(move |knob, by, window, cx| change(step(&held, chosen, knob, steps, by, cx), window, cx))
        };
        let (wheel, drag, focus) = (nudge.clone(), held.clone(), handles.clone());
        let element = canvas(
            move |bounds, window, cx| {
                if let Some(watch) = &watch {
                    watch(bounds, window, cx);
                }
                window.insert_hitbox(bounds, HitboxBehavior::Normal)
            },
            move |bounds: Bounds<Pixels>, hitbox, window, _| {
                let frame = Frame { bounds, steps, axis };
                look.paint(frame, &paint, window);
                window.set_cursor_style(CursorStyle::PointingHand, &hitbox);

                if steps.is_some() {
                    let wheel_hitbox = hitbox.clone();
                    window.on_mouse_event(move |event: &ScrollEvent, phase, window, cx| {
                        if phase == DispatchPhase::Bubble && wheel_hitbox.should_handle_scroll(window) {
                            let by = event.delta.pixel_delta(window.line_height()).y;
                            // A sideways scroll is the page's.
                            if by == px(0.) {
                                return;
                            }
                            wheel(chosen.nearest(look.share_at(event.position, frame)), if by > px(0.) { 1. } else { -1. }, window, cx);
                            // Keeps the page from scrolling under it.
                            cx.stop_propagation();
                        }
                    });
                }
                let (pressed, moved, dragging) = (drag.clone(), drag.clone(), drag);
                let (change, moves) = (on_change.clone(), on_change);
                // A step after a press or a drag, before its frame, starts from where the pointer put it.
                window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble && event.button == MouseButton::Left && hitbox.is_hovered(window) {
                        let (knob, to) = pressed.update(cx, |held, cx| {
                            // The bubble shows with no change of the value.
                            cx.notify();
                            held.point(chosen, None, look.share_at(event.position, frame), steps)
                        });
                        // The root would take the focus itself, whichever knob the press took.
                        window.focus(&focus[knob], cx);
                        window.prevent_default();
                        change(to, window, cx);
                    }
                });
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase == DispatchPhase::Bubble && event.pressed_button == Some(MouseButton::Left) {
                        let Some(knob) = moved.read(cx).grab else {
                            return;
                        };
                        let share = look.share_at(event.position, frame);
                        let (_, to) = moved.update(cx, |held, _| held.point(chosen, Some(knob), share, steps));
                        moves(to, window, cx);
                    }
                });
                // Capture: a release that something else stops still ends the drag.
                window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture && event.button == MouseButton::Left {
                        dragging.update(cx, |held, cx| {
                            if held.grab.take().is_some() {
                                cx.notify();
                            }
                        });
                    }
                });
            },
        );
        // The track fills the root, which has a size of its own until the caller gives it another.
        let shown = box_of(root, cx).child(element.size_full()).refine_style(&style);
        let knobs = if chosen.ranged { 2 } else { 1 };
        let grabbed = held.read(cx).grab.is_some();
        // One for each knob, whichever of them is held or has the keyboard.
        let bubbles: Vec<_> = label
            .zip(seen)
            .and_then(|(label, seen)| {
                let keyed = window.last_input_was_keyboard() && handles.iter().take(knobs).any(|handle| handle.is_focused(window));
                let frame = Frame { bounds: seen.read(cx).bounds().filter(|_| grabbed || keyed)?, steps, axis };
                let side = if axis == Axis::Vertical { Side::Right } else { Side::Top };
                Some(chosen.knobs().map(|share| bubble(look.knob(frame, share), label(real(range, share)), side, cx)).collect())
            })
            .unwrap_or_default();
        let second = chosen.ranged.then(|| {
            let high = div().id((id, "high")).absolute().size_full().role(Aria::Slider).aria_label(name).track_focus(&handles[1]);
            moved_by(told(ring(high, false, cx), 1, chosen, range, axis), 1, &nudge)
        });
        moved_by(shown.track_focus(&handles[0]), 0, &nudge).children(bubbles).children(second)
    }
}

/// The share of `range` that `value` is, on a step; none of a range with no length. Worked in f64, for a span that f32
/// overflows.
fn share_of(range: (f32, f32), steps: Option<u8>, value: f32) -> f32 {
    let span = f64::from(range.1) - f64::from(range.0);
    snap(if span > 0. { ((f64::from(value) - f64::from(range.0)) / span).clamp(0., 1.) as f32 } else { 0. }, steps)
}

/// The value of share `at` of `range`: exactly an end at a share of 0 or 1, and the start of a range with no length.
fn real(range: (f32, f32), at: f32) -> f32 {
    let (from, to) = (f64::from(range.0), f64::from(range.1));
    if to <= from || at <= 0. {
        range.0
    } else if at >= 1. {
        range.1
    } else {
        (from + (to - from) * f64::from(at)) as f32
    }
}

/// `element` as `knob` of the slider: the value, limits and way it runs that it tells assistive tech.
fn told(element: Stateful<Div>, knob: usize, chosen: Chosen, range: (f32, f32), axis: Axis) -> Stateful<Div> {
    let (low, high) = chosen.room(knob);
    let orientation = if axis == Axis::Vertical { Orientation::Vertical } else { Orientation::Horizontal };
    element
        .aria_orientation(orientation)
        .aria_numeric_value(f64::from(real(range, chosen.at(knob))))
        .aria_min_numeric_value(f64::from(real(range, low)))
        .aria_max_numeric_value(f64::from(real(range, high)))
}

/// `element` with the arrows and assistive tech's steps that move `knob`.
fn moved_by(element: Stateful<Div>, knob: usize, nudge: &Nudge) -> Stateful<Div> {
    let (keys, up, down) = (nudge.clone(), nudge.clone(), nudge.clone());
    element
        .on_key_down(move |event, window, cx| {
            let by = match event.keystroke.key.as_str() {
                "left" | "down" => -1.,
                "right" | "up" => 1.,
                _ => return,
            };
            keys(knob, by, window, cx);
            cx.stop_propagation();
        })
        .on_a11y_action(AccessibleAction::Increment, move |_, window, cx| up(knob, 1., window, cx))
        .on_a11y_action(AccessibleAction::Decrement, move |_, window, cx| down(knob, -1., window, cx))
}

/// `words`, on `side` of `knob`, in a pop with no nose: it is too small for one, and the fork leaves a nose out of an edge that
/// is shorter than its wedge, so a short word would have none and a long one would.
fn bubble(knob: Bounds<Pixels>, words: SharedString, side: Side, cx: &App) -> Deferred {
    let t = tokens(cx);
    let (pop, gap) = pop_bare(cx);
    let body = pop.px(t.u(2.5)).py(t.u(1.5)).text_color(t.color.text_1).child(text(Text::Tag, words, cx));
    beside(knob, side, Align::Center, gap, body)
}

/// `knob` `by` steps on from where the last step sent it while the frame still draws what it was sent from, so steps
/// faster than frames add up: a stepped slider's step, else a hundredth of the range.
fn step(held: &Entity<Held>, drawn: Chosen, knob: usize, steps: Option<u8>, by: f32, cx: &mut App) -> Chosen {
    let unit = steps.map_or(0.01, |count| 1. / f32::from(count - 1));
    let from = held.read(cx).latest(drawn);
    let to = from.with(knob, snap((from.at(knob) + by * unit).clamp(0., 1.), steps));
    held.update(cx, |held, _| held.sent = Some((drawn, to)));
    to
}
