//! A dropdown option that opens a list beside it: the pointer and the keys open it, a pick in it says which, and a press in
//! it is not one outside the menu.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_kit::{AnyWindowHandle, App, Context, FocusHandle, IntoElement, Render, TestAppContext, Window, div, prelude::*, px};
use tweak_theme::{Knobs, Motion};

use super::{Dropdown, MenuEvent};
use crate::testing::{app, click, draw, hover, press, set_knobs, window_of};
use crate::{tokens, widgets::navigable};

/// A menu that starts open: A, a branch B with x, y, z, and C; and what it was asked.
struct Branched {
    root: FocusHandle,
    open: Rc<Cell<bool>>,
    events: Rc<RefCell<Vec<String>>>,
}

impl Render for Branched {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (open, events, this) = (self.open.clone(), self.events.clone(), cx.weak_entity());
        let on_event = move |event, _: &mut Window, cx: &mut App| {
            events.borrow_mut().push(format!("{event:?}"));
            open.set(matches!(event, MenuEvent::Open(true)));
            this.update(cx, |_, cx| cx.notify()).ok();
        };
        let select = Dropdown::new(|_| div().id("trigger").w(px(200.)).h(px(30.)), "Action", ["A", "B", "C"], 0, on_event)
            .branch(1, ["x", "y", "z"], None)
            .open(self.open.get());
        navigable(div().size_full()).track_focus(&self.root).child(select)
    }
}

struct Run {
    cx: TestAppContext,
    window: AnyWindowHandle,
    open: Rc<Cell<bool>>,
    events: Rc<RefCell<Vec<String>>>,
    /// The inset of a list's rows.
    inset: f32,
}

impl Run {
    fn new() -> Self {
        let mut cx = app();
        cx.update(|cx| set_knobs(cx, Knobs { motion: Motion::None, ..Knobs::default() }));
        let (open, events) = (Rc::new(Cell::new(true)), Rc::new(RefCell::new(Vec::new())));
        let window = window_of(&mut cx, {
            let (open, events) = (open.clone(), events.clone());
            move |root| Branched { root, open, events }
        });
        draw(&mut cx, window);
        draw(&mut cx, window);
        let inset = cx.update(|cx| f32::from(tokens(cx).u(1.)));
        Self { cx, window, open, events, inset }
    }

    /// The middle of row `at` of the list: under the 30 px trigger and a 4 px gap, inside the list's inset.
    fn row(&self, at: usize) -> (f32, f32) {
        (100., 34. + self.inset + 30. * at as f32 + 15.)
    }

    /// The middle of item `at` of the list beside row 1: from its right edge and 2 px, inside the list's inset, as high as
    /// the row.
    fn item(&self, at: usize) -> (f32, f32) {
        (200. - self.inset + 2. + self.inset + 60., 34. + self.inset + 30. + self.inset + 30. * at as f32 + 15.)
    }

    fn hover(&mut self, (x, y): (f32, f32)) {
        hover(&mut self.cx, self.window, x, y);
    }

    fn click(&mut self, (x, y): (f32, f32)) {
        click(&mut self.cx, self.window, x, y);
    }

    fn press(&mut self, keys: &'static str) {
        press(&mut self.cx, self.window, keys);
    }

    fn events(&self) -> Vec<String> {
        self.events.borrow().clone()
    }
}

#[test]
fn hovering_the_branch_opens_its_list_and_a_press_in_it_picks_the_item() {
    let mut run = Run::new();
    run.hover(run.row(1));
    run.click(run.item(2));
    assert_eq!(run.events(), ["PickIn(1, 2)"], "the press in the list beside is not one outside the menu");
    assert!(!run.open.get());
}

#[test]
fn another_row_under_the_pointer_takes_the_branch_away() {
    let mut run = Run::new();
    run.hover(run.row(1));
    run.hover(run.row(2));
    run.click(run.item(0));
    assert_eq!(run.events(), ["Open(false)"], "with its list gone, a press there is a press outside the menu");
}

#[test]
fn right_opens_the_branch_with_its_first_item_focused_and_enter_picks_it() {
    let mut run = Run::new();
    run.press("down right enter");
    assert_eq!(run.events(), ["PickIn(1, 0)"]);
}

#[test]
fn left_closes_the_branch_and_the_menu_stays_open_on_its_current_row() {
    let mut run = Run::new();
    run.press("down right left");
    assert!(run.events().is_empty() && run.open.get());
    run.press("enter");
    assert_eq!(run.events(), ["Pick(0)"]);
}

#[test]
fn escape_closes_the_branch_first_and_the_menu_next() {
    let mut run = Run::new();
    run.press("down right escape");
    assert!(run.events().is_empty() && run.open.get(), "the first Escape closes the branch only");
    run.press("escape");
    assert_eq!(run.events(), ["Open(false)"]);
}

#[test]
fn pressing_the_branch_row_itself_picks_nothing() {
    let mut run = Run::new();
    run.click(run.row(1));
    assert!(run.events().is_empty() && run.open.get());
}
