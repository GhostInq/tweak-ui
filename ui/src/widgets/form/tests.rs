//! The form controls' keys in a headless window.

use std::{cell::Cell, rc::Rc};

use gpui_kit::{
    AppContext, Context, Entity, FocusHandle, IntoElement, MouseButton, MouseDownEvent, PlatformInput, Render, Window,
    component::input::InputState, div, point, prelude::*, px,
};

use super::{Check, checkbox, input::caret_safe, number_input, radio_group, switch};
use crate::{
    Text,
    testing::{app, click, draw, press, right_click, set_knobs, window_of},
    widgets::{Anchor, Slider, WithTip, anchor, navigable, tip},
};

/// A checkbox that counts its presses.
struct Box {
    root: FocusHandle,
    on: Rc<Cell<bool>>,
}

impl Render for Box {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (on, this) = (self.on.clone(), cx.weak_entity());
        let flip = self.on.clone();
        navigable(div().size_full()).track_focus(&self.root).child(checkbox("box", "Box", on.get(), cx).on_press(move |_, _, cx| {
            flip.set(!flip.get());
            this.update(cx, |_, cx| cx.notify()).ok();
        }))
    }
}

#[test]
fn a_checkbox_is_a_tab_stop_that_space_and_enter_press() {
    let mut cx = app();
    let on = Rc::new(Cell::new(false));
    let window = window_of(&mut cx, {
        let on = on.clone();
        move |root| Box { root, on }
    });
    press(&mut cx, window, "tab space");
    assert!(on.get());
    press(&mut cx, window, "enter");
    assert!(!on.get());
}

#[test]
fn a_bool_is_a_checkbox_state() {
    assert_eq!((Check::from(true), Check::from(false)), (Check::On, Check::Off));
}

/// A vertical radio group of three, in an app that keeps the pick.
struct Radios {
    root: FocusHandle,
    picked: Rc<Cell<usize>>,
}

impl Render for Radios {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (picked, this) = (self.picked.clone(), cx.weak_entity());
        let group = radio_group("radios", "Pick", ["A", "B", "C"], self.picked.get(), move |at, _, cx| {
            picked.set(at);
            this.update(cx, |_, cx| cx.notify()).ok();
        });
        navigable(div().size_full()).track_focus(&self.root).child(group)
    }
}

#[test]
fn a_radio_group_is_one_stop_and_its_arrows_pick_and_move_the_focus() {
    let mut cx = app();
    let picked = Rc::new(Cell::new(1));
    let window = window_of(&mut cx, {
        let picked = picked.clone();
        move |root| Radios { root, picked }
    });
    press(&mut cx, window, "tab down");
    assert_eq!(picked.get(), 2, "the stop was the current option, Down moved on");
    press(&mut cx, window, "up up");
    assert_eq!(picked.get(), 0);
    press(&mut cx, window, "end");
    assert_eq!(picked.get(), 2);
    press(&mut cx, window, "home down");
    assert_eq!(picked.get(), 1, "the focus went with the pick");
}

/// A number field from 0 to 5, at 3.
struct Number {
    root: FocusHandle,
    state: Entity<InputState>,
}

impl Render for Number {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        navigable(div().size_full()).track_focus(&self.root).child(number_input(&self.state, "Count"))
    }
}

#[test]
fn a_number_input_steps_with_the_arrows_and_stays_in_its_range() {
    let mut cx = app();
    let window = cx.add_window(|window, cx| {
        let root = cx.focus_handle();
        root.focus(window, cx);
        let state = cx.new(|cx| InputState::new(window, cx).step(1.).min(0.).max(5.).default_value("3"));
        Number { root, state }
    });
    let value = |cx: &mut gpui_kit::TestAppContext| window.read_with(cx, |view, cx| view.state.read(cx).value().to_string()).unwrap();
    press(&mut cx, window.into(), "tab up");
    assert_eq!(value(&mut cx), "4");
    press(&mut cx, window.into(), "up up up");
    assert_eq!(value(&mut cx), "5", "no step past the max");
    press(&mut cx, window.into(), "down down");
    assert_eq!(value(&mut cx), "3");
}

/// A number field between two stops.
struct Between {
    root: FocusHandle,
    state: Entity<InputState>,
    before: FocusHandle,
    after: FocusHandle,
}

impl Render for Between {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        navigable(div().size_full())
            .track_focus(&self.root)
            .child(div().id("before").h(gpui_kit::px(30.)).track_focus(&self.before))
            .child(number_input(&self.state, "Count"))
            .child(div().id("after").h(gpui_kit::px(30.)).track_focus(&self.after))
    }
}

#[test]
fn shift_tab_leaves_a_number_input_backwards() {
    let mut cx = app();
    let (before, after) = cx.update(|cx| (cx.focus_handle().tab_stop(true), cx.focus_handle().tab_stop(true)));
    let window = cx.add_window({
        let (before, after) = (before.clone(), after.clone());
        move |window, cx| {
            let root = cx.focus_handle();
            root.focus(window, cx);
            let state = cx.new(|cx| InputState::new(window, cx).step(1.));
            Between { root, state, before, after }
        }
    });
    press(&mut cx, window.into(), "tab tab tab");
    assert!(cx.update_window(window.into(), |_, w, _| after.is_focused(w)).unwrap(), "forwards: before, the field, after");
    press(&mut cx, window.into(), "shift-tab");
    assert!(cx.update_window(window.into(), |_, w, _| !before.is_focused(w) && !after.is_focused(w)).unwrap(), "back into the field");
    press(&mut cx, window.into(), "shift-tab");
    assert!(cx.update_window(window.into(), |_, w, _| before.is_focused(w)).unwrap(), "and out of it");
}

/// A switch, a disabled checkbox, a disabled switch and a look-only checkbox, each in a 40 px row and counting its
/// presses, and a stop after them.
struct Toggles {
    root: FocusHandle,
    presses: Rc<Cell<[usize; 4]>>,
    after: FocusHandle,
}

impl Render for Toggles {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let counter = |at: usize| {
            let presses = self.presses.clone();
            move |_: &gpui_kit::ClickEvent, _: &mut Window, _: &mut gpui_kit::App| {
                let mut counts = presses.get();
                counts[at] += 1;
                presses.set(counts);
            }
        };
        let row = |control: gpui_kit::AnyElement| div().h(gpui_kit::px(40.)).flex().items_center().child(control);
        navigable(div().size_full())
            .track_focus(&self.root)
            .child(row(switch("on", "On", false, cx).on_press(counter(0)).into_any_element()))
            .child(row(checkbox("off-box", "Off", false, cx).disabled(true).on_press(counter(1)).tab_index(0).into_any_element()))
            .child(row(switch("off-switch", "Off", false, cx).disabled(true).on_press(counter(2)).tab_index(0).into_any_element()))
            .child(row(checkbox("sample", "Sample", false, cx).into_any_element()))
            .child(div().id("after").h(gpui_kit::px(30.)).track_focus(&self.after))
    }
}

#[test]
fn a_switch_presses_and_a_disabled_or_look_only_control_takes_no_stop_press_or_click_focus() {
    let mut cx = app();
    let presses = Rc::new(Cell::new([0; 4]));
    let (after, root) = (cx.update(|cx| cx.focus_handle().tab_stop(true)), Rc::new(std::cell::RefCell::new(None)));
    let window = window_of(&mut cx, {
        let (presses, after, root) = (presses.clone(), after.clone(), root.clone());
        move |handle| {
            *root.borrow_mut() = Some(handle.clone());
            Toggles { root: handle, presses, after }
        }
    });
    let focused =
        |cx: &mut gpui_kit::TestAppContext, handle: &FocusHandle| cx.update_window(window, |_, w, _| handle.is_focused(w)).unwrap();
    press(&mut cx, window, "tab space");
    assert_eq!(presses.get(), [1, 0, 0, 0], "the switch is the one stop and Space presses it");
    press(&mut cx, window, "enter tab");
    assert_eq!(presses.get(), [2, 0, 0, 0]);
    assert!(focused(&mut cx, &after), "Tab goes past the disabled ones and the sample to the next stop");
    // A click on each of the others, at the left end of its row.
    let root = root.borrow().clone().unwrap();
    let click = |cx: &mut gpui_kit::TestAppContext, y: f32| {
        cx.update_window(window, |_, w, cx| {
            for event in [
                PlatformInput::MouseDown(MouseDownEvent {
                    button: MouseButton::Left,
                    position: point(px(5.), px(y)),
                    modifiers: Default::default(),
                    click_count: 1,
                    first_mouse: false,
                }),
                PlatformInput::MouseUp(gpui_kit::MouseUpEvent {
                    button: MouseButton::Left,
                    position: point(px(5.), px(y)),
                    modifiers: Default::default(),
                    click_count: 1,
                }),
            ] {
                w.dispatch_event(event, cx);
            }
        })
        .unwrap();
        draw(cx, window);
    };
    cx.update_window(window, |_, w, cx| root.focus(w, cx)).unwrap();
    draw(&mut cx, window);
    for y in [60., 100.] {
        click(&mut cx, y);
    }
    assert_eq!(presses.get(), [2, 0, 0, 0], "a click on a disabled control presses nothing");
    click(&mut cx, 140.);
    assert!(focused(&mut cx, &root), "a click on a look-only sample does not take the focus");
    click(&mut cx, 20.);
    assert_eq!(presses.get(), [3, 0, 0, 0], "a click on the switch presses it");
}

/// A checkbox and a switch the way a caller composes them: its own hover, focus handle, stops and handler.
struct Callers {
    root: FocusHandle,
    mine: FocusHandle,
    third: FocusHandle,
    hits: Rc<Cell<u32>>,
}

impl Render for Callers {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let hits = self.hits.clone();
        let row = |control: gpui_kit::AnyElement| div().h(px(40.)).flex().items_center().child(control);
        navigable(div().size_full())
            .track_focus(&self.root)
            .child(row(checkbox("skipped", "Skipped", false, cx).on_press(|_, _, _| {}).tab_stop(false).into_any_element()))
            .child(row(switch("mine", "Mine", false, cx)
                .hover(|style| style.opacity(0.5))
                .tab_stop(true)
                .track_focus(&self.mine)
                .into_any_element()))
            .child(row(checkbox("third", "Third", false, cx)
                .hover(|style| style.opacity(0.5))
                .tab_index(0)
                .track_focus(&self.third)
                .into_any_element()))
            .child(row(checkbox("counted", "Counted", false, cx)
                .no_hover()
                .on_mouse_down(MouseButton::Left, move |_, _, _| hits.set(hits.get() + 1))
                .into_any_element()))
    }
}

#[test]
fn a_checkbox_and_a_switch_keep_their_callers_hover_stops_focus_and_handlers() {
    let mut cx = app();
    let hits = Rc::new(Cell::new(0));
    let (mine, third) = cx.update(|cx| (cx.focus_handle(), cx.focus_handle()));
    let window = window_of(&mut cx, {
        let (mine, third, hits) = (mine.clone(), third.clone(), hits.clone());
        move |root| Callers { root, mine, third, hits }
    });
    let focused =
        |cx: &mut gpui_kit::TestAppContext, handle: &FocusHandle| cx.update_window(window, |_, w, _| handle.is_focused(w)).unwrap();
    press(&mut cx, window, "tab");
    assert!(focused(&mut cx, &mine), "a look-only switch the caller made a stop, on the caller's handle; the one it took out is skipped");
    press(&mut cx, window, "tab");
    assert!(focused(&mut cx, &third), "a look-only checkbox the caller gave a tab index");
    click(&mut cx, window, 5., 140.);
    assert_eq!(hits.get(), 1, "the caller's handler is called");
}

/// A checkbox a caller wrapped and gave a hover, and a switch it tipped and gave a handle, then a stop after them.
struct Wrapped {
    root: FocusHandle,
    mine: FocusHandle,
    after: FocusHandle,
}

impl Render for Wrapped {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let row = |control: gpui_kit::AnyElement| div().h(px(40.)).flex().items_center().child(control);
        navigable(div().size_full())
            .track_focus(&self.root)
            .child(row(anchor(Anchor::new("a"), checkbox("wrapped-box", "Box", false, cx).on_press(|_, _, _| {}))
                .hover(|style| style.opacity(0.5))
                .into_any_element()))
            .child(row(switch("wrapped-switch", "Switch", false, cx)
                .on_press(|_, _, _| {})
                .tip(tip("Tip"))
                .track_focus(&self.mine)
                .into_any_element()))
            .child(div().id("after").h(px(30.)).track_focus(&self.after))
    }
}

#[test]
fn a_checkbox_and_a_switch_take_their_callers_hover_and_handle_through_a_wrapper() {
    let mut cx = app();
    let (mine, after) = cx.update(|cx| (cx.focus_handle().tab_stop(true), cx.focus_handle().tab_stop(true)));
    let window = window_of(&mut cx, {
        let (mine, after) = (mine.clone(), after.clone());
        move |root| Wrapped { root, mine, after }
    });
    // A hover set twice is an assert in the fork: the kit's wash gives way to the caller's.
    draw(&mut cx, window);
    draw(&mut cx, window);
    let focused =
        |cx: &mut gpui_kit::TestAppContext, handle: &FocusHandle| cx.update_window(window, |_, w, _| handle.is_focused(w)).unwrap();
    press(&mut cx, window, "tab tab");
    assert!(focused(&mut cx, &mine), "the switch is on the handle given to it through its tip");
    press(&mut cx, window, "tab");
    assert!(focused(&mut cx, &after));
}

/// A slider that was disabled and enabled again, one that is disabled, and a stop after them.
struct Sliders {
    root: FocusHandle,
    after: FocusHandle,
}

impl Render for Sliders {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let row = |slider: Slider| div().h(px(40.)).flex().items_center().child(slider.w(px(200.)));
        navigable(div().size_full())
            .track_focus(&self.root)
            .child(row(Slider::new("again", "Again", 0.5, (0., 1.), |_, _, _| {}).disabled(true).disabled(false)))
            .child(row(Slider::new("off", "Off", 0.5, (0., 1.), |_, _, _| {}).disabled(true)))
            .child(div().id("after").h(px(30.)).track_focus(&self.after))
    }
}

#[test]
fn a_slider_enabled_again_is_a_stop_and_a_disabled_one_takes_no_stop_and_no_press_focus() {
    let mut cx = app();
    let after = cx.update(|cx| cx.focus_handle().tab_stop(true));
    let root = Rc::new(std::cell::RefCell::new(None));
    let window = window_of(&mut cx, {
        let (after, root) = (after.clone(), root.clone());
        move |handle| {
            *root.borrow_mut() = Some(handle.clone());
            Sliders { root: handle, after }
        }
    });
    let root = root.borrow().clone().unwrap();
    let focused =
        |cx: &mut gpui_kit::TestAppContext, handle: &FocusHandle| cx.update_window(window, |_, w, _| handle.is_focused(w)).unwrap();
    right_click(&mut cx, window, 100., 60.);
    assert!(focused(&mut cx, &root), "a press of any button on a disabled slider does not take the focus");
    press(&mut cx, window, "tab");
    assert!(!focused(&mut cx, &root) && !focused(&mut cx, &after), "the slider that was enabled again is a stop");
    press(&mut cx, window, "tab");
    assert!(focused(&mut cx, &after), "the disabled one is passed");
}

/// A slider the caller sized, and the value it sets.
struct Sized {
    value: Rc<Cell<f32>>,
}

impl Render for Sized {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let value = self.value.clone();
        div().child(Slider::new("sized", "Sized", 0.5, (0., 1.), move |to, _, _| value.set(to)).w(px(200.)).h(px(60.)))
    }
}

#[test]
fn a_slider_the_caller_sized_has_a_track_as_big() {
    let mut cx = app();
    let value = Rc::new(Cell::new(0.5));
    let window = window_of(&mut cx, {
        let value = value.clone();
        move |_| Sized { value }
    });
    draw(&mut cx, window);
    click(&mut cx, window, 190., 55.);
    assert!(value.get() > 0.9, "a press at the far end of a taller, wider slider sets it: {}", value.get());
}

#[test]
fn a_text_field_has_the_fallbacks_of_the_theme() {
    let cx = app();
    cx.update(|cx| {
        set_knobs(cx, tweak_theme::Knobs { fallbacks: vec!["Exo 2".into()], ..Default::default() });
        let field = caret_safe(div(), Text::Field, cx).style().text.font_fallbacks.clone();
        assert_eq!(field.map(|list| list.fallback_list().to_vec()), Some(vec!["Exo 2".to_string()]));
    });
}
