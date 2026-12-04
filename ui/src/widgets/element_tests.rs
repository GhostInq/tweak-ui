//! Every builder takes what GPUI gives an element: a handler on it is called, and a style of the caller's wins over the kit's.

use std::{cell::Cell, rc::Rc};

use gpui_kit::{
    AnyElement, App, Bounds, Context, Entity, FocusHandle, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, Pixels, Render,
    Styled, UniformListScrollHandle, Window,
    base::ElementExt,
    component::input::{InputState, TextareaState},
    div,
    prelude::*,
    px,
};

use super::{
    Dropdown, Item, ListBox, Slider, callout, clipped, collapsible, context_menu, dialog_card, field, keycap_button, list_option,
    long_list, navigable, number_input, pager, popover, popover_at, progress, radio_group, rows, segmented, tabs, text_field,
};
use crate::{
    Role, Text,
    testing::{app, click, draw, press, window_of},
};

const HEIGHT: f32 = 41.;

type Make = Box<dyn Fn(Rc<Cell<u32>>, &mut Window, &mut App) -> AnyElement>;

/// `element` as a caller would use it: given a height and a press handler.
fn used<E: Styled + InteractiveElement + IntoElement>(element: E, hits: Rc<Cell<u32>>) -> AnyElement {
    element.h(px(HEIGHT)).on_mouse_down(MouseButton::Left, move |_, _, _| hits.set(hits.get() + 1)).into_any_element()
}

fn builders() -> Vec<(&'static str, Make)> {
    let none = |_: usize, _: &mut Window, _: &mut App| {};
    vec![
        ("segmented", Box::new(move |hits, _, _| used(segmented("a", "A", ["x", "y"], 0, none), hits))),
        ("tabs", Box::new(move |hits, _, _| used(tabs("b", "B", ["x", "y"], 0, none), hits))),
        ("radio group", Box::new(move |hits, _, _| used(radio_group("c", "C", ["x", "y"], 0, none), hits))),
        ("slider", Box::new(|hits, _, _| used(Slider::new("d", "D", 0.5, (0., 1.), |_, _, _| {}), hits))),
        ("progress", Box::new(|hits, _, _| used(progress("e", "E", 0.5), hits))),
        ("pager", Box::new(|hits, _, _| used(pager("p", "P", 0, 3).on_page(|_, _, _| {}), hits))),
        ("clipped", Box::new(|hits, _, _| used(clipped("f", Text::Body, "Clipped"), hits))),
        ("keycap button", Box::new(|hits, _, cx| used(keycap_button("k", "Ctrl K", "Bind", cx), hits))),
        (
            "number input",
            Box::new(|hits, window, cx| {
                let state = window.use_keyed_state("n", cx, InputState::new);
                used(number_input(&state, "N"), hits)
            }),
        ),
        (
            "text field",
            Box::new(|hits, window, cx| {
                let state = window.use_keyed_state("t", cx, InputState::new);
                used(text_field(&state, "T").trailing(div().size(px(8.))), hits)
            }),
        ),
        (
            "textarea",
            Box::new(|hits, window, cx| {
                let state = window.use_keyed_state("a", cx, TextareaState::new);
                used(super::textarea(&state, "A", cx), hits)
            }),
        ),
        ("callout", Box::new(|hits, _, _| used(callout(Role::Neutral, "Callout"), hits))),
        ("rows", Box::new(|hits, _, _| used(rows().row(div().h(px(20.))), hits))),
        ("field", Box::new(|hits, _, _| used(field("Field").child(div().h(px(20.))), hits))),
        ("collapsible", Box::new(|hits, _, _| used(collapsible(div().child("Header")), hits))),
        ("dialog card", Box::new(|hits, _, _| used(dialog_card().title("Card"), hits))),
        (
            "dropdown",
            Box::new(move |hits, _, _| used(Dropdown::new(|label| div().id("g").child(label), "G", ["x", "y"], 0, |_, _, _| {}), hits)),
        ),
        ("popover", Box::new(|hits, _, _| used(popover("H", div().id("h"), |_, _, _| div()), hits))),
        ("popover at", Box::new(|hits, _, _| used(popover_at("I", "i", Bounds::default(), |_, _, _| div()), hits))),
        ("context menu", Box::new(|hits, _, _| used(context_menu("J", div().id("j"), [Item::new("x")], |_, _, _| {}), hits))),
        (
            "list box",
            Box::new(|hits, _, cx| used(ListBox::new(div().id("k"), "K", None).rows([list_option("r", "R", false, cx).h(px(20.))]), hits)),
        ),
        (
            "long list",
            Box::new(|hits, _, _| {
                let scroll = UniformListScrollHandle::new();
                let list = long_list(div().id("l"), "L", 3, None, &scroll, |range, _, cx| {
                    range.map(|at| list_option(("row", at), "R", false, cx).h(px(20.))).collect()
                });
                used(list, hits)
            }),
        ),
    ]
}

struct Page {
    make: Make,
    hits: Rc<Cell<u32>>,
    bounds: Rc<Cell<Bounds<Pixels>>>,
}

impl Render for Page {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let seen = self.bounds.clone();
        let element = (self.make)(self.hits.clone(), window, cx);
        // A column that holds its child at its own height: the child's bounds.
        div().flex().flex_col().items_start().child(div().w(px(200.)).child(element).on_prepaint(move |bounds, _, _| seen.set(bounds)))
    }
}

#[test]
fn a_builder_takes_a_handler_and_a_style_as_a_div_does() {
    for (name, make) in builders() {
        let mut cx = app();
        let (hits, bounds) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(Bounds::default())));
        let window = window_of(&mut cx, {
            let (hits, bounds) = (hits.clone(), bounds.clone());
            move |_| Page { make, hits, bounds }
        });
        draw(&mut cx, window);
        draw(&mut cx, window);
        assert_eq!(bounds.get().size.height, px(HEIGHT), "{name}: its caller's height wins");
        click(&mut cx, window, 3., 3.);
        assert_eq!(hits.get(), 1, "{name}: its caller's handler is called");
    }
}

/// A text field, a number field and a textarea, each given an editor option that only `locked` sets.
struct Editors {
    root: FocusHandle,
    text: Entity<InputState>,
    number: Entity<InputState>,
    area: Entity<TextareaState>,
    locked: bool,
}

impl Render for Editors {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let locked = self.locked;
        navigable(div().size_full())
            .track_focus(&self.root)
            .child(text_field(&self.text, "Text").editor(move |editor| editor.readonly(locked)))
            .child(number_input(&self.number, "Number").editor(move |editor| editor.readonly(locked)))
            .child(super::textarea(&self.area, "Area", cx).editor(move |editor| editor.readonly(locked)))
    }
}

#[test]
fn a_callers_editor_option_reaches_the_editor_of_a_text_field_a_number_field_and_a_textarea() {
    for locked in [false, true] {
        let mut cx = app();
        let window = cx.add_window(move |window, cx| {
            let root = cx.focus_handle();
            root.focus(window, cx);
            let (text, number) = (cx.new(|cx| InputState::new(window, cx)), cx.new(|cx| InputState::new(window, cx)));
            Editors { root, text, number, area: cx.new(|cx| TextareaState::new(window, cx)), locked }
        });
        crate::testing::draw(&mut cx, window.into());
        let mut typed = Vec::new();
        for field in 0..3 {
            window
                .update(&mut cx, |view, window, cx| match field {
                    0 => view.text.update(cx, |state, cx| state.focus(window, cx)),
                    1 => view.number.update(cx, |state, cx| state.focus(window, cx)),
                    _ => view.area.update(cx, |state, cx| state.focus(window, cx)),
                })
                .unwrap();
            press(&mut cx, window.into(), "1->1");
            typed.push(
                window
                    .read_with(&cx, |view, cx| match field {
                        0 => view.text.read(cx).value().to_string(),
                        1 => view.number.read(cx).value().to_string(),
                        _ => view.area.read(cx).value().to_string(),
                    })
                    .unwrap(),
            );
        }
        let expected = if locked { "" } else { "1" };
        assert_eq!(typed, [expected; 3], "locked: {locked}");
    }
}

/// A panel of rows: a 30 px kit builder, a plain 20 px box, and an element with no style of its own around a 20 px box.
struct Panel {
    seen: [Rc<Cell<Bounds<Pixels>>>; 3],
}

impl Render for Panel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let [field, plain, any] = self.seen.clone();
        let watch = move |seen: Rc<Cell<Bounds<Pixels>>>| move |bounds, _: &mut Window, _: &mut App| seen.set(bounds);
        div().w(px(200.)).child(
            rows()
                .row(super::field("Row").h(px(30.)).on_prepaint(watch(field)))
                .row(div().h(px(20.)).on_prepaint(watch(plain)))
                .row(super::Row::any(div().h(px(20.)).on_prepaint(watch(any)))),
        )
    }
}

#[test]
fn rows_take_a_kit_builder_and_an_element_with_no_style() {
    let mut cx = app();
    let seen: [Rc<Cell<Bounds<Pixels>>>; 3] = Default::default();
    let window = cx.add_window({
        let seen = seen.clone();
        move |_, _| Panel { seen }
    });
    crate::testing::draw(&mut cx, window.into());
    crate::testing::draw(&mut cx, window.into());
    let [field, plain, any] = seen.map(|seen| seen.get());
    assert_eq!(field.size.height, px(30.), "the builder keeps its caller's height in a row");
    // The boxes read here are inside their border: a row's hairline is the one pixel above its box.
    assert_eq!(plain.top() - field.bottom(), px(1.), "the second row has a hairline over it");
    assert_eq!(
        (any.size.height, any.top() - plain.bottom()),
        (px(20.), px(1.)),
        "an element with no style sits in a box that has the hairline"
    );
}

/// An anchored element and a tipped one, each given a height and a press handler after it was wrapped.
struct Wrapped {
    hits: Rc<Cell<u32>>,
    seen: [Rc<Cell<Bounds<Pixels>>>; 2],
}

impl Render for Wrapped {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let [anchored, tipped] = self.seen.clone();
        let hits = self.hits.clone();
        let count = move |_: &MouseDownEvent, _: &mut Window, _: &mut App| hits.set(hits.get() + 1);
        let hits = self.hits.clone();
        let count_again = move |_: &MouseDownEvent, _: &mut Window, _: &mut App| hits.set(hits.get() + 10);
        div()
            .flex()
            .flex_col()
            .items_start()
            .child(
                div()
                    .w(px(200.))
                    .child(super::anchor(super::Anchor::new("a"), div()).h(px(41.)).on_mouse_down(MouseButton::Left, count))
                    .on_prepaint(move |bounds, _, _| anchored.set(bounds)),
            )
            .child(
                div()
                    .w(px(200.))
                    .child(super::tipped("t", div().id("t"), super::tip("Tip")).h(px(41.)).on_mouse_down(MouseButton::Left, count_again))
                    .on_prepaint(move |bounds, _, _| tipped.set(bounds)),
            )
    }
}

#[test]
fn an_anchored_or_tipped_element_takes_style_and_handlers_as_the_element_does() {
    let mut cx = app();
    let (hits, seen): (_, [Rc<Cell<Bounds<Pixels>>>; 2]) = (Rc::new(Cell::new(0)), Default::default());
    let window = window_of(&mut cx, {
        let (hits, seen) = (hits.clone(), seen.clone());
        move |_| Wrapped { hits, seen }
    });
    crate::testing::draw(&mut cx, window);
    crate::testing::draw(&mut cx, window);
    assert_eq!(seen.clone().map(|seen| seen.get().size.height), [px(41.); 2]);
    click(&mut cx, window, 5., 5.);
    assert_eq!(hits.get(), 1, "the anchored element's handler");
    click(&mut cx, window, 5., 50.);
    assert_eq!(hits.get(), 11, "the tipped element's handler");
}

/// A textarea given a 20 px box after its editor.
struct Counted {
    area: Entity<TextareaState>,
    seen: Rc<Cell<Bounds<Pixels>>>,
}

impl Render for Counted {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let seen = self.seen.clone();
        div()
            .w(px(200.))
            .child(super::textarea(&self.area, "Area", cx).child(div().h(px(20.)).on_prepaint(move |bounds, _, _| seen.set(bounds))))
    }
}

#[test]
fn a_textarea_shows_what_is_added_to_it() {
    let mut cx = app();
    let seen = Rc::new(Cell::new(Bounds::default()));
    let window = cx.add_window({
        let seen = seen.clone();
        move |window, cx| Counted { area: cx.new(|cx| TextareaState::new(window, cx)), seen }
    });
    crate::testing::draw(&mut cx, window.into());
    crate::testing::draw(&mut cx, window.into());
    assert_eq!(seen.get().size.height, px(20.));
}
