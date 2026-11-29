//! A slider's looks: where a point is a value, and the bubble that shows while it is held or has the keyboard.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_kit::{
    AnyWindowHandle, Axis, Bounds, Context, FocusHandle, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    PlatformInput, Render, ScrollDelta, ScrollEvent, TestAppContext, Window, WindowHandle, div, point, prelude::*, px, size,
};

use super::{
    Slider,
    look::{Chosen, Frame, Slab, SliderLook, snap},
    real, share_of,
};
use crate::{
    testing::{app, draw, press, window_of},
    widgets::navigable,
};

fn frame(steps: Option<u8>) -> Frame {
    Frame { bounds: Bounds::new(point(px(0.), px(0.)), size(px(200.), px(42.))), steps, axis: Axis::Horizontal }
}

/// The same slider on end: 42 wide and 200 tall, running up.
fn upright(steps: Option<u8>) -> Frame {
    Frame { bounds: Bounds::new(point(px(0.), px(0.)), size(px(42.), px(200.))), steps, axis: Axis::Vertical }
}

/// The share a press at `x` takes, on its step.
fn at(look: SliderLook, x: f32, steps: Option<u8>) -> f32 {
    snap(look.share_at(point(px(x), px(20.)), frame(steps)), steps)
}

fn rise(look: SliderLook, y: f32) -> f32 {
    look.share_at(point(px(20.), px(y)), upright(None))
}

#[test]
fn a_look_the_caller_chose_is_drawn_where_it_can_be_and_the_style_gives_the_others() {
    use SliderLook::{Bar, Rail, Ticks};
    let resolve = SliderLook::resolve;
    assert_eq!(resolve(None, None, true), Rail, "a slider with no steps has no ticks, in any style");
    assert_eq!(resolve(None, Some(5), true), Ticks, "a ticked style draws a stepped slider in ticks");
    assert_eq!(resolve(None, Some(5), false), Rail);
    assert_eq!(resolve(Some(Ticks), None, true), Rail, "ticks need steps");
    assert_eq!(resolve(Some(Bar), None, true), Bar);
    assert_eq!(resolve(Some(Rail), Some(5), true), Rail, "the caller's look beats the style's");
}

#[test]
fn a_rail_and_a_bar_keep_their_ends_in_so_the_knob_stays_inside() {
    for (look, inset) in [(SliderLook::Rail, 7.), (SliderLook::Bar, 11.5)] {
        assert_eq!(at(look, 0., None), 0.);
        assert_eq!(at(look, inset - 1., None), 0., "{look:?}: a press at the edge is the lowest");
        assert_eq!(at(look, 100., None), 0.5);
        assert_eq!(at(look, 200., None), 1.);
        assert_eq!(at(look, 200. - inset + 1., None), 1., "{look:?}: and at the other edge the highest");
    }
}

#[test]
fn a_step_is_the_nearest_one_to_the_pointer() {
    // A bar's value runs from 11.5 to 188.5 here: 177 long.
    assert_eq!(at(SliderLook::Bar, 11.5 + 177. * 0.3, Some(5)), 0.25);
    assert_eq!(at(SliderLook::Bar, 11.5 + 177. * 0.4, Some(5)), 0.5);
}

#[test]
fn ticks_in_a_slider_too_short_for_them_are_closer_and_all_reachable() {
    let short = Frame { bounds: Bounds::new(point(px(0.), px(0.)), size(px(25.), px(15.))), ..frame(Some(5)) };
    let last = SliderLook::Ticks.knob(short, 1.);
    assert!(f32::from(last.right()) <= 25., "the last tick is in the slider: {last:?}");
    assert_eq!(SliderLook::Ticks.share_at(point(px(24.), px(7.)), short), 1., "and a press at its end takes it");
}

#[test]
fn a_tick_is_the_one_under_the_pointer_and_its_gap_is_its_own() {
    // A tick is 6 wide and a gap 3: tick 1 is at 9 to 15, and its gap to 18.
    let tick = |x| at(SliderLook::Ticks, x, Some(5));
    assert_eq!((tick(0.), tick(8.9)), (0., 0.));
    assert_eq!((tick(9.), tick(17.9)), (0.25, 0.25));
    assert_eq!(tick(18.), 0.5);
    assert_eq!(tick(500.), 1.);
}

#[test]
fn the_knob_is_where_the_value_is() {
    let (bar, rail, ticks) = (frame(None), frame(None), frame(Some(5)));
    let centre = |bounds: Bounds<gpui_kit::Pixels>| f32::from(bounds.center().x);
    assert_eq!(centre(SliderLook::Bar.knob(bar, 0.5)), 100.);
    assert_eq!(centre(SliderLook::Rail.knob(rail, 0.)), 7.);
    let tick = SliderLook::Ticks.knob(ticks, 0.5);
    assert_eq!((f32::from(tick.left()), f32::from(tick.size.width)), (18., 6.), "the third of five ticks");
    assert_eq!(f32::from(SliderLook::Bar.knob(bar, 0.5).size.height), 42., "a bar's stick is as tall as the slider");
}

#[test]
fn a_vertical_slider_runs_up_from_its_bottom_and_its_knob_is_where_the_value_is() {
    use SliderLook::{Bar, Rail};
    assert_eq!((rise(Bar, 200.), rise(Bar, 100.), rise(Bar, 0.)), (0., 0.5, 1.));
    assert_eq!(rise(Rail, 200. - 6.), 0., "a press at the bottom edge is the lowest");
    let (stick, knob) = (Bar.knob(upright(None), 0.5), Rail.knob(upright(None), 0.));
    assert_eq!((f32::from(stick.center().y), f32::from(stick.size.width)), (100., 42.), "a stick spans the width");
    assert_eq!(f32::from(knob.center().y), 193., "the lowest is at the bottom, in by the knob's radius");
}

#[test]
fn a_bar_is_as_thick_as_its_slider_is_wide_across_less_its_stick() {
    let tall = |height: f32| Frame { bounds: Bounds::new(point(px(0.), px(0.)), size(px(200.), px(height))), ..frame(None) };
    assert_eq!(tall(42.).bar(), 34.);
    assert_eq!(tall(60.).bar(), 52.);
    assert!(tall(2.).bar() > 0., "a height too small for a bar still leaves one");
    assert_eq!(upright(None).bar(), 34., "a vertical one is as thick as it is wide");
}

#[test]
fn a_bar_leaves_a_small_tail_beyond_the_stick_at_either_end_and_two_pieces_between() {
    let frame = frame(None);
    let width = |slab: Slab| slab.shown.1 - slab.shown.0;
    let [first, none, second] = SliderLook::Bar.slabs(frame, Chosen::upto(0.));
    let (first, second) = (first.expect("a tail"), second.expect("the rest"));
    assert!(none.is_none(), "a value has no piece between knobs");
    assert!(width(first) > 0. && width(first) < 8., "at the lowest only a small tail is left");
    assert!(!first.lit && !second.lit, "nothing is lit at the lowest, its tail included");
    let [first, _, second] = SliderLook::Bar.slabs(frame, Chosen::upto(1.));
    let (first, second) = (first.expect("the lit"), second.expect("a tail"));
    assert!(width(second) > 0. && width(second) < 8., "at the highest only a small tail is left");
    assert!(first.lit && second.lit, "everything is lit at the highest, its tail included");
    assert!(first.shown.0 == 0. && second.shown.1 == 200.);
    let [first, _, second] = SliderLook::Bar.slabs(frame, Chosen::upto(0.5));
    let (first, second) = (first.unwrap(), second.unwrap());
    assert!(first.lit && !second.lit && first.shown.1 < second.shown.0);
}

#[test]
fn a_range_of_a_bar_lights_the_piece_between_its_knobs_and_an_end_only_where_it_reaches_it() {
    let lit = |from, to| SliderLook::Bar.slabs(frame(None), Chosen::between(from, to)).map(|slab| slab.map(|slab| slab.lit));
    assert_eq!(lit(0.2, 0.6), [Some(false), Some(true), Some(false)]);
    assert_eq!(lit(0., 0.6), [Some(true), Some(true), Some(false)]);
    assert_eq!(lit(0.4, 1.), [Some(false), Some(true), Some(true)]);
    assert_eq!(lit(0.5, 0.5)[1], None, "knobs at one place leave nothing between them");
}

#[test]
fn a_piece_of_a_bar_is_cut_from_a_box_wide_enough_for_its_round_end_wherever_the_stick_is() {
    // The renderer picks a corner's radius by the half of the box a point is in: a radius over half the box is cut at the
    // middle, with a step in the edge, which showed a few steps from the end.
    let width = |(from, to): (f32, f32)| to - from;
    let shares: Vec<f32> = (0..=100).map(|step| step as f32 / 100.).collect();
    let pairs = shares.iter().flat_map(|&from| shares.iter().step_by(7).map(move |&to| Chosen::between(from, to)));
    for chosen in shares.iter().map(|&share| Chosen::upto(share)).chain(pairs) {
        for slab in [frame(None), upright(None)].into_iter().flat_map(|frame| SliderLook::Bar.slabs(frame, chosen)).flatten() {
            let corners = slab.corners;
            let radius = [corners.top_left, corners.top_right, corners.bottom_left, corners.bottom_right]
                .map(f32::from)
                .into_iter()
                .fold(0., f32::max);
            assert!(width(slab.cast) >= 2. * radius, "{chosen:?}: a box of {} for a radius of {radius}", width(slab.cast));
            assert!(slab.cast.0 <= slab.shown.0 && slab.cast.1 >= slab.shown.1, "{chosen:?}: the shown part is of the box");
        }
    }
}

#[test]
fn the_round_end_of_a_vertical_bar_is_at_its_bottom_and_the_cut_at_the_top_of_its_first_piece() {
    let [first, _, last] = SliderLook::Bar.slabs(upright(None), Chosen::upto(0.5));
    let (first, last) = (first.unwrap().corners, last.unwrap().corners);
    assert!(first.bottom_left > first.top_left && first.bottom_right > first.top_right, "the first piece is round at the bottom");
    assert!(last.top_left > last.bottom_left && last.top_right > last.bottom_right, "the last is round at the top");
}

#[test]
fn the_knobs_of_a_range_do_not_pass_each_other_and_a_press_takes_the_nearer() {
    let range = Chosen::between(0.2, 0.6);
    assert_eq!(range.with(0, 0.9), Chosen::between(0.6, 0.6));
    assert_eq!(range.with(1, 0.1), Chosen::between(0.2, 0.2));
    assert_eq!([0.1, 0.3, 0.5, 0.9].map(|share| range.nearest(share)), [0, 0, 1, 1]);
    let stacked = Chosen::between(0.4, 0.4);
    assert_eq!((stacked.nearest(0.3), stacked.nearest(0.4), stacked.nearest(0.5)), (0, 1, 1), "the pointer picks where both are");
    assert_eq!(Chosen::upto(0.3).nearest(0.9), 0, "a value has one knob");
}

/// What a slider sent: a value twice, or the pair of a range.
type Sent = Rc<RefCell<Vec<(f32, f32)>>>;

/// What its bubble was asked to say.
type Asked = Rc<RefCell<Vec<f32>>>;

/// The page's slider: 0 to `top` in `steps`, a bar 200 long, at half of `top` or, a range, `span`. Its steps in five are at 11.5, 55.75,
/// 100, 144.25 and 188.5 from its start, the left or the bottom. Its value never changes, so each send is from it.
#[derive(Clone, Copy)]
struct Spec {
    range: bool,
    top: f32,
    span: (f32, f32),
    vertical: bool,
    disabled: bool,
    steps: u8,
}

const VALUE: Spec = Spec { range: false, top: 4., span: (1., 3.), vertical: false, disabled: false, steps: 5 };
const RANGE: Spec = Spec { range: true, ..VALUE };

/// A slider by a stop after it, with what it sends and is asked to say kept, and how often it was drawn.
struct Page {
    root: FocusHandle,
    after: FocusHandle,
    spec: Spec,
    sent: Sent,
    asked: Asked,
    renders: Rc<Cell<usize>>,
    scrolled: Rc<Cell<usize>>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (spec, sent, asked, scrolled) = (self.spec, self.sent.clone(), self.asked.clone(), self.scrolled.clone());
        self.renders.set(self.renders.get() + 1);
        let slider = if spec.range {
            Slider::range("page", "Page", spec.span, (0., spec.top), move |low, high, _, _| sent.borrow_mut().push((low, high)))
        } else {
            Slider::new("page", "Page", spec.top / 2., (0., spec.top), move |value, _, _| sent.borrow_mut().push((value, value)))
        };
        let slider = slider.steps(spec.steps).look(SliderLook::Bar).disabled(spec.disabled).label(move |value| {
            asked.borrow_mut().push(value);
            format!("{value}")
        });
        let slider = if spec.vertical { slider.vertical().h(px(200.)) } else { slider.w(px(200.)) };
        navigable(div().size_full())
            .track_focus(&self.root)
            .on_scroll(move |_, _, _| scrolled.set(scrolled.get() + 1))
            .child(slider)
            .child(div().id("after").h(px(30.)).track_focus(&self.after))
    }
}

struct Rig {
    cx: TestAppContext,
    window: AnyWindowHandle,
    sent: Sent,
    asked: Asked,
    renders: Rc<Cell<usize>>,
    scrolled: Rc<Cell<usize>>,
}

fn page(spec: Spec) -> Rig {
    let mut cx = app();
    let (sent, asked, renders, scrolled) = (Sent::default(), Asked::default(), Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let after = cx.update(|cx| cx.focus_handle().tab_stop(true));
    let window = window_of(&mut cx, {
        let (sent, asked, renders, scrolled) = (sent.clone(), asked.clone(), renders.clone(), scrolled.clone());
        move |root| Page { root, after, spec, sent, asked, renders, scrolled }
    });
    // The first frame notes where the slider is, and the next has the bubble know it.
    draw(&mut cx, window);
    draw(&mut cx, window);
    Rig { cx, window, sent, asked, renders, scrolled }
}

/// The page's slider changed, as its caller's state would, then a frame.
fn edit(rig: &mut Rig, change: impl FnOnce(&mut Spec)) {
    let view: WindowHandle<Page> = rig.window.downcast().unwrap();
    view.update(&mut rig.cx, |page, _, cx| {
        change(&mut page.spec);
        cx.notify();
    })
    .unwrap();
    draw(&mut rig.cx, rig.window);
}

/// A key typed, with no frame drawn for it but the window's own.
fn key(rig: &mut Rig, key: &'static str) {
    let key = gpui_kit::Keystroke::parse(key).unwrap();
    rig.cx.update_window(rig.window, |_, window, cx| window.dispatch_keystroke(key, cx)).unwrap();
}

fn dispatch(rig: &mut Rig, event: PlatformInput) {
    rig.cx.update_window(rig.window, |_, window, cx| window.dispatch_event(event, cx)).unwrap();
}

fn mouse(cx: &mut TestAppContext, window: AnyWindowHandle, event: PlatformInput) {
    cx.update_window(window, |_, window, cx| window.dispatch_event(event, cx)).unwrap();
    draw(cx, window);
    draw(cx, window);
}

fn down(position: gpui_kit::Point<gpui_kit::Pixels>) -> PlatformInput {
    PlatformInput::MouseDown(MouseDownEvent {
        button: MouseButton::Left,
        position,
        modifiers: Default::default(),
        click_count: 1,
        first_mouse: false,
    })
}

fn up(position: gpui_kit::Point<gpui_kit::Pixels>) -> PlatformInput {
    PlatformInput::MouseUp(MouseUpEvent { button: MouseButton::Left, position, modifiers: Default::default(), click_count: 1 })
}

fn drag(position: gpui_kit::Point<gpui_kit::Pixels>) -> PlatformInput {
    PlatformInput::MouseMove(MouseMoveEvent { position, pressed_button: Some(MouseButton::Left), modifiers: Default::default() })
}

/// The wheel over the middle of the slider, `x` and `y` of it, positive `y` up.
fn scroll(x: f32, y: f32) -> PlatformInput {
    PlatformInput::Scroll(ScrollEvent {
        position: point(px(100.), px(20.)),
        delta: ScrollDelta::Pixels(point(px(x), px(y))),
        ..Default::default()
    })
}

#[test]
fn a_press_on_a_range_moves_the_knob_it_is_nearer_to() {
    let Rig { mut cx, window, sent, .. } = page(RANGE);
    mouse(&mut cx, window, down(point(px(180.), px(20.))));
    mouse(&mut cx, window, up(point(px(180.), px(20.))));
    mouse(&mut cx, window, down(point(px(20.), px(20.))));
    assert_eq!(*sent.borrow(), [(1., 4.), (0., 4.)], "the second goes on from the first, which the value has not caught up with");
}

#[test]
fn a_press_on_a_stepped_range_takes_the_knob_nearer_to_the_pointer_not_to_the_step_it_snaps_to() {
    let Rig { mut cx, window, sent, .. } = page(RANGE);
    // At 110 the pointer is 0.56 along: nearer the high knob at 0.75 than the low at 0.25, though its step is the middle one.
    mouse(&mut cx, window, down(point(px(110.), px(20.))));
    assert_eq!(*sent.borrow(), [(1., 2.)]);
}

#[test]
fn a_press_on_a_vertical_range_takes_the_knob_nearer_up_or_down_and_says_both_values() {
    let Rig { mut cx, window, sent, asked, .. } = page(Spec { vertical: true, ..RANGE });
    mouse(&mut cx, window, down(point(px(20.), px(20.))));
    assert!(asked.borrow().contains(&1.) && asked.borrow().contains(&3.), "a bubble for each knob: {:?}", asked.borrow());
    mouse(&mut cx, window, up(point(px(20.), px(20.))));
    mouse(&mut cx, window, down(point(px(20.), px(190.))));
    assert_eq!(*sent.borrow(), [(1., 4.), (0., 4.)], "the top is the high one, the bottom the low");
}

#[test]
fn a_knob_of_a_range_dragged_past_the_other_stops_there_and_the_pointer_then_takes_the_other() {
    let Rig { mut cx, window, sent, .. } = page(RANGE);
    mouse(&mut cx, window, down(point(px(144.), px(20.))));
    sent.borrow_mut().clear();
    mouse(&mut cx, window, drag(point(px(20.), px(20.))));
    mouse(&mut cx, window, drag(point(px(20.), px(20.))));
    assert_eq!(*sent.borrow(), [(1., 1.), (0., 1.)], "the high stops at the low, and the pointer goes on with the low");
}

#[test]
fn the_keys_move_the_knob_that_has_the_focus_and_each_knob_is_a_tab_stop() {
    let Rig { mut cx, window, sent, .. } = page(RANGE);
    press(&mut cx, window, "tab");
    press(&mut cx, window, "right");
    press(&mut cx, window, "tab");
    press(&mut cx, window, "left");
    assert_eq!(*sent.borrow(), [(2., 3.), (2., 2.)], "the first knob up, then the second down");
}

#[test]
fn a_press_gives_the_focus_to_the_knob_it_took() {
    let Rig { mut cx, window, sent, .. } = page(RANGE);
    mouse(&mut cx, window, down(point(px(144.), px(20.))));
    mouse(&mut cx, window, up(point(px(144.), px(20.))));
    sent.borrow_mut().clear();
    press(&mut cx, window, "right");
    assert_eq!(*sent.borrow(), [(1., 4.)], "the second knob, which the press took");
}

#[test]
fn a_stepped_slider_takes_the_wheel_up_and_down_and_leaves_a_sideways_scroll_to_the_page() {
    let Rig { mut cx, window, sent, scrolled, .. } = page(VALUE);
    mouse(&mut cx, window, scroll(10., 0.));
    assert!(sent.borrow().is_empty(), "a sideways scroll is not a step: {:?}", sent.borrow());
    assert_eq!(scrolled.get(), 1, "the page gets it");
    mouse(&mut cx, window, scroll(0., 10.));
    assert_eq!(*sent.borrow(), [(3., 3.)]);
    assert_eq!(scrolled.get(), 1, "and a step is the slider's alone");
}

#[test]
fn a_slider_turned_off_while_held_is_not_held_when_it_is_turned_on_again() {
    let mut rig = page(RANGE);
    mouse(&mut rig.cx, rig.window, down(point(px(144.), px(20.))));
    edit(&mut rig, |spec| spec.disabled = true);
    mouse(&mut rig.cx, rig.window, up(point(px(144.), px(20.))));
    edit(&mut rig, |spec| spec.disabled = false);
    rig.sent.borrow_mut().clear();
    rig.asked.borrow_mut().clear();
    mouse(&mut rig.cx, rig.window, drag(point(px(20.), px(20.))));
    assert!(rig.sent.borrow().is_empty(), "a drag with no press: {:?}", rig.sent.borrow());
    assert!(rig.asked.borrow().is_empty(), "and no bubble");
}

#[test]
fn a_step_sent_for_other_steps_is_not_the_next_one_to_start_from() {
    let mut rig = page(Spec { span: (0., 4.), ..RANGE });
    // The middle is the third of five steps: the low knob goes there.
    mouse(&mut rig.cx, rig.window, down(point(px(100.), px(20.))));
    assert_eq!(*rig.sent.borrow(), [(2., 4.)]);
    // Four steps: 0, 4/3, 8/3 and 4. The range is drawn as it was, and the 2 sent is on neither grid.
    edit(&mut rig, |spec| spec.steps = 4);
    press(&mut rig.cx, rig.window, "right");
    let (low, high) = rig.sent.borrow()[1];
    assert!((low - 4. / 3.).abs() < 1e-4 && high == 4., "a step on from what is drawn, not from the 2: {low} {high}");
}

#[test]
fn a_step_sent_for_other_bounds_is_not_the_next_one_to_start_from() {
    let mut rig = page(VALUE);
    mouse(&mut rig.cx, rig.window, down(point(px(144.), px(20.))));
    assert_eq!(*rig.sent.borrow(), [(3., 3.)]);
    // 0 to 8 and 4: the same share, drawn as it was, and the 3 sent is on neither.
    edit(&mut rig, |spec| spec.top = 8.);
    press(&mut rig.cx, rig.window, "right");
    assert_eq!(rig.sent.borrow()[1], (6., 6.), "a step on from what is drawn, not from the 3");
}

#[test]
fn letting_go_of_the_slider_and_the_keyboard_coming_to_it_each_draw_it_again() {
    let mut rig = page(RANGE);
    mouse(&mut rig.cx, rig.window, down(point(px(144.), px(20.))));
    // The test window draws what asked for a frame, as the app's does; nothing here draws it otherwise.
    let drawn = rig.renders.get();
    dispatch(&mut rig, up(point(px(144.), px(20.))));
    assert!(rig.renders.get() > drawn, "the bubble has to go");
    // The keyboard's modality is settled first: a first key after the mouse draws the window again for itself.
    key(&mut rig, "f12");
    draw(&mut rig.cx, rig.window);
    rig.asked.borrow_mut().clear();
    let drawn = rig.renders.get();
    // The press left the focus on the second knob, so back to the first is still in the slider.
    key(&mut rig, "shift-tab");
    assert!(rig.renders.get() > drawn, "the bubble has to come");
    assert!(rig.asked.borrow().contains(&1.) && rig.asked.borrow().contains(&3.), "and say both values");
}

#[test]
fn a_range_says_both_its_values_while_it_is_held_or_has_the_keyboard_and_not_after() {
    let Rig { mut cx, window, asked, .. } = page(RANGE);
    assert!(asked.borrow().is_empty());
    mouse(&mut cx, window, down(point(px(144.), px(20.))));
    assert!(asked.borrow().contains(&1.) && asked.borrow().contains(&3.), "held: {:?}", asked.borrow());
    mouse(&mut cx, window, up(point(px(144.), px(20.))));
    asked.borrow_mut().clear();
    draw(&mut cx, window);
    assert!(asked.borrow().is_empty(), "let go, they are gone");
    press(&mut cx, window, "tab");
    assert!(asked.borrow().contains(&1.) && asked.borrow().contains(&3.), "the keyboard on one knob: {:?}", asked.borrow());
}

#[test]
fn a_bubble_shows_while_the_slider_is_held_and_not_after() {
    let Rig { mut cx, window, asked, .. } = page(VALUE);
    assert!(asked.borrow().is_empty(), "a slider nobody holds says nothing");
    // The value stays where it was: the bubble shows for the press alone.
    mouse(&mut cx, window, down(point(px(100.), px(20.))));
    assert!(asked.borrow().contains(&2.), "held, it says the value: {:?}", asked.borrow());
    mouse(&mut cx, window, up(point(px(100.), px(20.))));
    asked.borrow_mut().clear();
    draw(&mut cx, window);
    assert!(asked.borrow().is_empty(), "let go, it is gone");
}

#[test]
fn a_bubble_shows_while_the_keyboard_has_the_slider_and_not_after() {
    let Rig { mut cx, window, asked, .. } = page(VALUE);
    press(&mut cx, window, "tab");
    assert!(asked.borrow().contains(&2.), "the keyboard's focus shows it: {:?}", asked.borrow());
    press(&mut cx, window, "tab");
    asked.borrow_mut().clear();
    draw(&mut cx, window);
    assert!(asked.borrow().is_empty(), "the focus gone, it is gone");
}

#[test]
fn a_disabled_slider_has_no_bubble() {
    let Rig { mut cx, window, asked, .. } = page(Spec { disabled: true, ..VALUE });
    mouse(&mut cx, window, down(point(px(100.), px(20.))));
    press(&mut cx, window, "tab");
    assert!(asked.borrow().is_empty());
}

#[test]
fn a_range_of_no_length_is_a_share_of_nothing_and_a_share_of_one_is_exactly_the_end() {
    assert_eq!(share_of((5., 5.), None, 5.), 0., "no NaN where the span is 0");
    assert_eq!(share_of((5., 1.), Some(5), 3.), 0., "nor where it runs backwards");
    assert_eq!((real((-1e8, 1.), 1.), real((-1e8, 1.), 0.)), (1., -1e8), "a span too wide for f32 still ends on its ends");
    let wide = (-f32::MAX, f32::MAX);
    assert_eq!((share_of(wide, None, 0.), share_of(wide, None, f32::MAX)), (0.5, 1.), "a span f32 overflows is worked in f64");
    assert_eq!(real((f32::MAX, f32::MAX), 1. / 3.), f32::MAX, "a range with no length is its one value");
    assert_eq!(real((5., 1.), 1.), 5., "and one that runs backwards is its start");
    assert_eq!(real((0., f32::INFINITY), 0.), 0., "an end that is finite stays so beside an infinite one");
}
