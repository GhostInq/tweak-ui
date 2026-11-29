//! Every builder takes what GPUI gives an element: a handler on it is called, and a style of the caller's wins over the kit's.

use std::{cell::Cell, rc::Rc};

use gpui_kit::{
    AnyElement, App, Bounds, Context, InteractiveElement, IntoElement, MouseButton, Pixels, Render, Styled, Window, base::ElementExt,
    component::input::InputState, div, prelude::*, px,
};

use super::{
    Slider, callout, clipped, collapsible, dialog_card, field, number_input, progress, radio_group, rows, segmented, tabs, text_field,
};
use crate::{
    Role, Text,
    testing::{app, click, draw, window_of},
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
        ("clipped", Box::new(|hits, _, _| used(clipped("f", Text::Body, "Clipped"), hits))),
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
        ("callout", Box::new(|hits, _, _| used(callout(Role::Neutral, "Callout"), hits))),
        ("rows", Box::new(|hits, _, _| used(rows().row(div().h(px(20.))), hits))),
        ("field", Box::new(|hits, _, _| used(field("Field").child(div().h(px(20.))), hits))),
        ("collapsible", Box::new(|hits, _, _| used(collapsible(div().child("Header")), hits))),
        ("dialog card", Box::new(|hits, _, _| used(dialog_card().title("Card"), hits))),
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
