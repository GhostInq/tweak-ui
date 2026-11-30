//! A tip's wiring in a headless window: the delay, the switch inside the grace period, a press, a trigger that goes.

use std::{cell::RefCell, time::Duration};

use gpui_kit::{
    AnyWindowHandle, Context, Entity, IntoElement, MouseButton, MouseDownEvent, MouseExitEvent, MouseMoveEvent, PlatformInput, Render,
    SharedString, TestAppContext, Window, div, point, prelude::*, px,
};

use super::{TipLayer, WithTip, tip};
use crate::{
    Text,
    testing::{app, draw},
    widgets::{Check, Slider, SliderLook, checkbox, clipped},
};

thread_local! {
    /// The text of every tip view drawn, in order.
    pub(super) static SHOWN: RefCell<Vec<SharedString>> = const { RefCell::new(Vec::new()) };
}

const LONG: &str = "A name too long for a narrow box";

/// Two 100 x 40 elements, A over B, each with a tip, and the layer.
struct Scene {
    layer: TipLayer,
    gone: bool,
    narrow_width: f32,
}

impl Render for Scene {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let b = (!self.gone).then(|| div().id("b").w(px(100.)).h(px(40.)).tip(tip("B")));
        div()
            .size_full()
            .child(div().id("a").w(px(100.)).h(px(40.)).tip(tip("A")))
            .children(b)
            .child(checkbox("c", "C", Check::Off, cx).tip(tip("C")))
            .child(div().w(px(self.narrow_width)).h(px(30.)).child(clipped("narrow", Text::Body, LONG)))
            .child(div().w(px(600.)).h(px(30.)).child(clipped("wide", Text::Body, LONG)))
            // A settings row: the text shrinks in a column beside a control that keeps its width.
            .child(
                div()
                    .flex()
                    .items_center()
                    .w(px(200.))
                    .h(px(30.))
                    .child(div().flex().flex_col().flex_1().min_w_0().child(clipped("row", Text::Hint, LONG)))
                    .child(div().flex_none().w(px(100.)).h(px(20.))),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .w(px(200.))
                    .h(px(30.))
                    .child(div().flex().flex_col().flex_1().min_w_0().child(clipped("row-2", Text::Hint, "Another text too long for it")))
                    .child(div().flex_none().w(px(100.)).h(px(20.))),
            )
            // A slider of each look, in a column of its own at the right.
            .child(div().absolute().top(px(0.)).left(px(300.)).flex().flex_col().children(
                [("rail", SliderLook::Rail, Some(5)), ("ticks", SliderLook::Ticks, Some(5)), ("bar", SliderLook::Bar, None)].map(
                    |(name, look, steps)| {
                        let slider = Slider::new(name, name, 0.5, (0., 1.), |_, _, _| {}).look(look).w(px(200.)).h(px(40.));
                        match steps {
                            Some(count) => slider.steps(count).tip(tip(name)),
                            None => slider.tip(tip(name)),
                        }
                    },
                ),
            ))
            .child(self.layer.clone())
    }
}

struct Run {
    cx: TestAppContext,
    window: AnyWindowHandle,
    scene: Entity<Scene>,
}

impl Run {
    fn new() -> Self {
        let mut cx = app();
        SHOWN.with(|shown| shown.borrow_mut().clear());
        let handle = cx.add_window(|window, cx| Scene { layer: TipLayer::new(window, cx), gone: false, narrow_width: 60. });
        let scene = handle.root(&mut cx).unwrap();
        let window: AnyWindowHandle = handle.into();
        draw(&mut cx, window);
        Self { cx, window, scene }
    }

    fn at(&mut self, x: f32, y: f32) {
        let (position, modifiers) = (point(px(x), px(y)), Default::default());
        self.cx
            .update_window(self.window, |_, window, cx| {
                window.dispatch_event(PlatformInput::MouseMove(MouseMoveEvent { position, pressed_button: None, modifiers }), cx);
            })
            .unwrap();
        draw(&mut self.cx, self.window);
    }

    fn press(&mut self, x: f32, y: f32) {
        let (position, modifiers) = (point(px(x), px(y)), Default::default());
        let event = MouseDownEvent { button: MouseButton::Left, position, modifiers, click_count: 1, first_mouse: false };
        self.cx.update_window(self.window, |_, window, cx| window.dispatch_event(PlatformInput::MouseDown(event), cx)).unwrap();
        draw(&mut self.cx, self.window);
    }

    /// The pointer leaves the window.
    fn leave(&mut self) {
        self.cx
            .update_window(self.window, |_, window, cx| {
                window.dispatch_event(PlatformInput::MouseExited(MouseExitEvent::default()), cx);
            })
            .unwrap();
        draw(&mut self.cx, self.window);
    }

    fn wait(&mut self, millis: u64) {
        self.cx.executor().advance_clock(Duration::from_millis(millis));
        draw(&mut self.cx, self.window);
    }

    /// Where the tip last drawn stood.
    fn placed(&mut self) -> gpui_kit::Point<gpui_kit::Pixels> {
        self.scene.read_with(&self.cx, |scene, _| scene.layer.placed.get()).expect("a tip was drawn")
    }

    /// What was drawn since the last call.
    fn shown(&mut self) -> Vec<String> {
        draw(&mut self.cx, self.window);
        SHOWN.with(|shown| shown.take()).into_iter().map(|text| text.to_string()).collect()
    }
}

#[test]
fn a_tip_shows_after_the_delay_and_the_next_one_inside_the_grace_period_at_once() {
    let mut run = Run::new();
    run.at(10., 10.);
    run.wait(499);
    assert!(run.shown().is_empty(), "not before the delay");
    run.wait(1);
    assert!(run.shown().contains(&"A".into()), "after it");
    run.at(10., 60.);
    assert!(run.shown().contains(&"B".into()), "B, entered while A was up, shows at once");
    run.wait(400);
    assert!(run.shown().contains(&"B".into()), "and stays past A's grace period: A's leave is not B's");
}

#[test]
fn a_slider_of_any_look_takes_a_tip() {
    let mut run = Run::new();
    for (at, name) in [(20., "rail"), (60., "ticks"), (100., "bar")] {
        run.at(305., at);
        run.wait(500);
        assert!(run.shown().contains(&name.into()), "{name}");
    }
}

#[test]
fn a_tip_that_takes_over_glides_in_from_where_the_last_one_stood() {
    let mut run = Run::new();
    run.at(10., 10.);
    run.wait(500);
    let a = run.placed();
    run.at(10., 60.);
    run.shown();
    assert_eq!(run.placed(), a, "B starts at A's place");
    run.wait(400);
    assert_ne!(run.placed(), a, "and ends at its own");
}

#[test]
fn a_press_and_a_trigger_that_goes_take_their_tips_with_them() {
    let mut run = Run::new();
    run.at(10., 10.);
    run.wait(500);
    assert!(!run.shown().is_empty());
    run.press(10., 10.);
    assert!(run.shown().is_empty(), "a press hides it");
    run.at(300., 300.);
    run.wait(400);
    run.at(10., 60.);
    run.wait(500);
    assert!(run.shown().contains(&"B".into()));
    let scene = run.scene.clone();
    run.cx.update(|cx| {
        scene.update(cx, |scene, cx| {
            scene.gone = true;
            cx.notify();
        })
    });
    draw(&mut run.cx, run.window);
    run.shown();
    assert!(run.shown().is_empty(), "B went while hovered: its tip went too");
}

#[test]
fn the_pointer_leaving_the_window_takes_the_tip_with_it() {
    let mut run = Run::new();
    run.at(10., 10.);
    run.wait(500);
    assert!(!run.shown().is_empty());
    run.leave();
    assert!(run.shown().is_empty(), "no move comes with the pointer out of the window");
}

#[test]
fn a_kit_control_takes_a_tip_as_any_element_does() {
    let mut run = Run::new();
    // The checkbox, 16 px square, under the two 40 px elements.
    run.at(5., 90.);
    run.wait(500);
    assert!(run.shown().contains(&"C".into()));
}

#[test]
fn a_text_cut_by_a_shrinking_row_has_a_tip() {
    let mut run = Run::new();
    run.at(10., 170.);
    run.wait(500);
    assert!(run.shown().contains(&LONG.into()));
    run.at(10., 200.);
    run.wait(500);
    assert!(run.shown().contains(&"Another text too long for it".into()));
}

#[test]
fn a_text_has_a_tip_only_while_it_is_cut() {
    let mut run = Run::new();
    // The 16 px checkbox ends at 96; the narrow box is 96 to 126, the wide one 126 to 156.
    run.at(10., 110.);
    run.wait(500);
    assert!(run.shown().contains(&LONG.into()), "cut by its 60 px: it says all of it");
    let scene = run.scene.clone();
    run.cx.update(|cx| {
        scene.update(cx, |scene, cx| {
            scene.narrow_width = 600.;
            cx.notify();
        })
    });
    draw(&mut run.cx, run.window);
    run.shown();
    assert!(run.shown().is_empty(), "widening an active cut label drops its active tip");
    run.at(300., 300.);
    run.wait(400);
    run.shown();
    run.at(10., 140.);
    run.wait(500);
    assert!(run.shown().is_empty(), "whole in 600 px: nothing to say");
}
