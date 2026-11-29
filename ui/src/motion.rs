//! Motion as a policy over gpui-base's engine: how long a move takes is the kit's, the user's level and the system's
//! reduced motion bound it. The engine (`transition`, `Presence`, `MotionReveal`) is gpui-base's: it keeps a move's
//! state under the element, asks for frames while it runs and none once it has settled.

use std::time::Duration;

use gpui_kit::{
    App, Hsla, Rgba, Window,
    base::{
        Easing, IterationCount, MotionStatus, Presence, PresencePhase, PresenceSample, ReducedMotion, Timing, Transition, TransitionId,
        transition,
    },
};
use tweak_theme::Motion;

use crate::tokens;

const FADE: Duration = Duration::from_millis(120);
const SLIDE: Duration = Duration::from_millis(180);

/// How far a fade has come (0 to 1) toward `on`: a color, an opacity. The level `reduced` and the system's reduced
/// motion keep it, as they ask for less travel, not for no change.
pub fn fade(id: impl Into<TransitionId>, on: bool, window: &mut Window, cx: &mut App) -> f32 {
    fade_to(id, f32::from(on), window, cx)
}

/// `fade` toward any value, retargeted as it changes: a depth, a count.
pub fn fade_to(id: impl Into<TransitionId>, target: f32, window: &mut Window, cx: &mut App) -> f32 {
    toward(id, target, Kind::Fade, window, cx)
}

/// How far a move or a growth has come (0 to 1) toward `on`: a thumb, a reveal. It snaps under the level `reduced` and
/// the system's reduced motion.
pub fn slide(id: impl Into<TransitionId>, on: bool, window: &mut Window, cx: &mut App) -> f32 {
    slide_to(id, f32::from(on), window, cx)
}

/// `slide` toward any value, retargeted as it changes.
pub fn slide_to(id: impl Into<TransitionId>, target: f32, window: &mut Window, cx: &mut App) -> f32 {
    toward(id, target, Kind::Slide, window, cx)
}

/// An element that comes and goes: its progress (0 to 1) toward `on`, and whether it is still to be drawn, which it is
/// until its exit has ended. A fade's timing: a level `reduced` keeps it, `none` and the system's reduced motion
/// snap it.
pub fn present(id: impl Into<TransitionId>, on: bool, window: &mut Window, cx: &mut App) -> PresenceSample {
    presence(id, on, Kind::Fade, window, cx)
}

/// 0 to 1 from the first frame an element with `id` is drawn: something entering, as a fade. The engine finishes an
/// entrance at once under the system's reduced motion.
pub fn fade_in(id: impl Into<TransitionId>, window: &mut Window, cx: &mut App) -> f32 {
    entering(id, Kind::Fade, window, cx)
}

/// `fade_in` for something that travels: a level `reduced` snaps it too.
pub fn slide_in(id: impl Into<TransitionId>, window: &mut Window, cx: &mut App) -> f32 {
    entering(id, Kind::Slide, window, cx)
}

/// Whether motion is at its full level and the system asks for no less: what a loop or a timed stack needs to run.
pub fn full(cx: &App) -> bool {
    tokens(cx).motion == Motion::Full && !cx.reduce_motion()
}

/// Where a loop is (0 to 1, easing in and out) while something waits on an unknown end, as an indeterminate bar does,
/// and `None` unless motion is full: a level `reduced` or `none` and the system's reduced motion leave the loop still,
/// and the caller draws its still form. It asks for a frame for as long as it is drawn.
pub fn cycle(id: impl Into<TransitionId>, period: Duration, window: &mut Window, cx: &mut App) -> Option<f32> {
    if !full(cx) {
        return None;
    }
    let now = cx.background_executor().now();
    let started = window.use_keyed_state(id.into(), cx, |_, _| now);
    let elapsed = now.saturating_duration_since(*started.read(cx));
    window.request_animation_frame();
    Some(Timing::new(period).iterations(IterationCount::Infinite).ease(Easing::EaseInOut).sample(elapsed).directed_progress)
}

fn entering(id: impl Into<TransitionId>, kind: Kind, window: &mut Window, cx: &mut App) -> f32 {
    presence(id, true, kind, window, cx).progress
}

/// Motion at `none`: everything is where it is going at once, so the engine, which keeps a state under each element and
/// allocates to find it on every frame, is not asked.
fn off(cx: &App) -> bool {
    tokens(cx).motion == Motion::None
}

fn presence(id: impl Into<TransitionId>, on: bool, kind: Kind, window: &mut Window, cx: &mut App) -> PresenceSample {
    if off(cx) {
        let (phase, progress) = if on { (PresencePhase::Present, 1.) } else { (PresencePhase::Absent, 0.) };
        return PresenceSample { phase, progress, status: MotionStatus::Finished };
    }
    Presence::new(id, on).transition(transition_of(tokens(cx).motion, kind)).sample(window, cx)
}

fn toward(id: impl Into<TransitionId>, target: f32, kind: Kind, window: &mut Window, cx: &mut App) -> f32 {
    if off(cx) {
        return target;
    }
    transition(id, target, transition_of(tokens(cx).motion, kind), window, cx)
}

/// What kind of move: a fade of a color or an opacity, or a slide of something that travels.
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Fade,
    Slide,
}

fn transition_of(level: Motion, kind: Kind) -> Transition {
    let (time, slide) = match kind {
        Kind::Fade => (FADE, false),
        Kind::Slide => (SLIDE, true),
    };
    let time = if level == Motion::None || (slide && level == Motion::Reduced) { Duration::ZERO } else { time };
    // A fade leaves fast and settles; a move eases both ways: out only, a closing body loses a quarter of itself in a frame.
    match slide {
        true => Transition::new(time).easing(Easing::EaseInOut).reduced_motion(ReducedMotion::Finish),
        false => Transition::new(time).reduced_motion(ReducedMotion::Continue),
    }
}

/// `from` toward `to` by `progress`, through RGB: a hue's linear mix would pass through other hues between a grey and
/// an accent.
pub fn mix(from: Hsla, to: Hsla, progress: f32) -> Hsla {
    let (from, to) = (Rgba::from(from), Rgba::from(to));
    let at = |from: f32, to: f32| from + (to - from) * progress;
    Rgba { r: at(from.r, to.r), g: at(from.g, to.g), b: at(from.b, to.b), a: at(from.a, to.a) }.into()
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Context, IntoElement, Render, TestAppContext, div, prelude::*};
    use tweak_theme::Knobs;

    use super::*;
    use crate::testing::{app, draw, set_knobs, window_of};

    /// What `fade` and `slide` say while a view is drawn toward `on`.
    struct Moves {
        on: bool,
        seen: (f32, f32),
    }

    impl Render for Moves {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.seen = (fade("fade", self.on, window, cx), slide("slide", self.on, window, cx));
            div().id("moves")
        }
    }

    /// Both moves a quarter of the way into a turn on, at the level `motion`.
    fn quarter_in(motion: Motion, system_reduced: bool) -> (f32, f32) {
        let mut cx: TestAppContext = app();
        cx.update(|cx| {
            set_knobs(cx, Knobs { motion, ..Knobs::default() });
            cx.set_reduce_motion(system_reduced);
        });
        let window = window_of(&mut cx, |_| Moves { on: false, seen: (0., 0.) });
        draw(&mut cx, window);
        let view = window.downcast::<Moves>().unwrap();
        view.update(&mut cx, |view, _, cx| {
            view.on = true;
            cx.notify();
        })
        .unwrap();
        cx.executor().advance_clock(SLIDE / 4);
        draw(&mut cx, window);
        view.read_with(&cx, |view, _| view.seen).unwrap()
    }

    /// What `cycle` says as the clock runs, a second a loop, at `motion`.
    fn looped(motion: Motion, steps: &[u64]) -> Vec<Option<f32>> {
        struct Loop(Option<f32>);
        impl Render for Loop {
            fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                self.0 = cycle("loop", Duration::from_secs(1), window, cx);
                div().id("loop")
            }
        }
        let mut cx: TestAppContext = app();
        cx.update(|cx| set_knobs(cx, Knobs { motion, ..Knobs::default() }));
        let window = window_of(&mut cx, |_| Loop(None));
        let view = window.downcast::<Loop>().unwrap();
        draw(&mut cx, window);
        steps
            .iter()
            .map(|&millis| {
                cx.executor().advance_clock(Duration::from_millis(millis));
                draw(&mut cx, window);
                view.read_with(&cx, |view, _| view.0).unwrap()
            })
            .collect()
    }

    #[test]
    fn a_cycle_runs_around_and_around_in_full_motion_and_is_still_otherwise() {
        let full = looped(Motion::Full, &[250, 250, 500, 250]);
        let [a, b, c, d] = [0, 1, 2, 3].map(|at| full[at].expect("running"));
        assert!(a > 0. && a < b && b < 1., "on its way after a quarter and a half second: {full:?}");
        assert!(c < 0.01, "a second in it has come round: {c}");
        assert!(d > 0. && d < 0.5, "the next loop has begun: {d}");
        for motion in [Motion::Reduced, Motion::None] {
            assert!(looped(motion, &[250, 250]).iter().all(Option::is_none), "{motion:?}");
        }
    }

    fn running(progress: f32) -> bool {
        progress > 0. && progress < 1.
    }

    #[test]
    fn full_motion_runs_both_and_none_snaps_both() {
        let (fade, slide) = quarter_in(Motion::Full, false);
        assert!(running(fade) && running(slide), "{fade} {slide}");
        assert_eq!(quarter_in(Motion::None, false), (1., 1.));
    }

    /// What `present` says as a view is drawn toward `on`.
    struct Comes {
        on: bool,
        seen: Option<PresenceSample>,
    }

    impl Render for Comes {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            self.seen = Some(present("comes", self.on, window, cx));
            div().id("comes")
        }
    }

    /// What `present` says in the frame after the view is turned `on`, at the level `motion`.
    fn after_turning(motion: Motion, on: bool) -> PresenceSample {
        let mut cx: TestAppContext = app();
        cx.update(|cx| set_knobs(cx, Knobs { motion, ..Knobs::default() }));
        let window = window_of(&mut cx, move |_| Comes { on: !on, seen: None });
        draw(&mut cx, window);
        // What was there has finished entering.
        cx.executor().advance_clock(Duration::from_secs(1));
        draw(&mut cx, window);
        let view = window.downcast::<Comes>().unwrap();
        view.update(&mut cx, |view, _, cx| {
            view.on = on;
            cx.notify();
        })
        .unwrap();
        draw(&mut cx, window);
        view.read_with(&cx, |view, _| view.seen.unwrap()).unwrap()
    }

    #[test]
    fn at_none_an_element_is_there_or_gone_at_once_and_otherwise_it_takes_its_time_to_leave() {
        let (entered, left) = (after_turning(Motion::None, true), after_turning(Motion::None, false));
        assert!(entered.should_render() && entered.progress == 1.);
        assert!(!left.should_render() && left.progress == 0., "no exit to wait for: {left:?}");
        assert!(after_turning(Motion::Full, false).should_render(), "but a full motion keeps it for its exit");
    }

    #[test]
    fn reduced_motion_keeps_a_fade_and_snaps_a_slide_whoever_asks_for_it() {
        for (motion, system) in [(Motion::Reduced, false), (Motion::Full, true)] {
            let (fade, slide) = quarter_in(motion, system);
            assert!(running(fade) && slide == 1., "{motion:?} {system}: {fade} {slide}");
        }
    }

    #[test]
    fn a_mix_ends_on_its_ends() {
        let (grey, red) = (gpui_kit::hsla(0., 0., 0.5, 1.), gpui_kit::hsla(0., 1., 0.5, 1.));
        assert_eq!(mix(grey, red, 0.), grey);
        assert_eq!(mix(grey, red, 1.), red);
    }
}
