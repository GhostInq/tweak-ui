//! The kit's keys in a headless window.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_kit::{
    App, AppContext, Context, Entity, FocusHandle, Focusable as _, IntoElement, MouseButton, MouseDownEvent, PlatformInput, Render,
    Role as Aria, ScrollHandle, TestAppContext, Window, base::Align, component::input::InputState, div, point, prelude::*, px,
};

use super::{Dismiss, Dropdown, ListBox, MenuEvent, Press, Size, Variant, button, collapsible, control, navigable, toggle};
use crate::{
    Role,
    testing::{app, click, press, window_of},
};

/// Five 40px rows in a 100px list, in order or reversed, and a stop after it.
struct Rows {
    root: FocusHandle,
    picked: Rc<Cell<usize>>,
    reversed: Rc<Cell<bool>>,
    scroll: ScrollHandle,
    after: FocusHandle,
}

impl Render for Rows {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let order: Vec<usize> = if self.reversed.get() { (0..5).rev().collect() } else { (0..5).collect() };
        let current = order.iter().position(|&at| at == self.picked.get());
        let rows = order.into_iter().map(|at| {
            let picked = self.picked.clone();
            control(div().id(at).h(px(40.)).flex_none(), Aria::ListBoxOption, format!("Row {at}"), cx)
                .on_activate(move |_, _, _| picked.set(at))
        });
        let list = div().id("list").h(px(100.)).flex().flex_col().overflow_y_scroll().track_scroll(&self.scroll);
        navigable(div().size_full())
            .track_focus(&self.root)
            .child(ListBox::new(list, "Rows", current).rows(rows))
            .child(div().id("after").h(px(30.)).track_focus(&self.after))
    }
}

#[test]
fn a_list_is_one_stop_and_its_keys_move_the_focus_into_view() {
    let mut cx = app();
    let (picked, reversed, scroll) = (Rc::new(Cell::new(1)), Rc::new(Cell::new(false)), ScrollHandle::new());
    let after = cx.update(|cx| cx.focus_handle().tab_stop(true));
    let window = window_of(&mut cx, {
        let (picked, reversed, scroll, after) = (picked.clone(), reversed.clone(), scroll.clone(), after.clone());
        move |root| Rows { root, picked, reversed, scroll, after }
    });
    let focused =
        |cx: &mut TestAppContext, handle: &FocusHandle| cx.update_window(window, |_, window, _| handle.is_focused(window)).unwrap();
    press(&mut cx, window, "tab down space");
    assert_eq!(picked.get(), 2, "the stop is the current row");
    press(&mut cx, window, "end");
    assert_eq!(scroll.offset().y, px(-100.), "the last row scrolled to the list's end");
    press(&mut cx, window, "up enter");
    assert_eq!(picked.get(), 3);
    press(&mut cx, window, "home");
    assert_eq!(scroll.offset().y, px(0.));
    press(&mut cx, window, "tab");
    assert!(focused(&mut cx, &after), "Tab leaves from the row the keys moved to");
    press(&mut cx, window, "shift-tab");
    reversed.set(true);
    cx.update_window(window, |_, window, _| window.refresh()).unwrap();
    press(&mut cx, window, "space");
    assert_eq!(picked.get(), 3, "the current row took the focus back and kept it through a reorder");
}

/// A select between a stop after it and a root that counts the Escapes it gets.
struct Select {
    root: FocusHandle,
    open: Rc<Cell<bool>>,
    current: Rc<Cell<usize>>,
    dismissed: Rc<Cell<usize>>,
    after: FocusHandle,
}

impl Render for Select {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (open, current, this) = (self.open.clone(), self.current.clone(), cx.weak_entity());
        let select = Dropdown::new(
            |label| div().id("select").h(px(30.)).child(label),
            "Pick",
            ["A", "B", "C"],
            current.get(),
            move |event, _, cx| {
                if let MenuEvent::Pick(at) = event {
                    current.set(at);
                }
                open.set(matches!(event, MenuEvent::Open(true)));
                this.update(cx, |_, cx| cx.notify()).ok();
            },
        )
        .open(self.open.get());
        let dismissed = self.dismissed.clone();
        navigable(div().size_full())
            .track_focus(&self.root)
            .on_action(move |_: &Dismiss, _, _| dismissed.set(dismissed.get() + 1))
            .child(select)
            .child(div().id("after").h(px(30.)).track_focus(&self.after))
    }
}

#[test]
fn an_open_select_takes_the_keys_and_gives_the_focus_back() {
    let mut cx = app();
    let (open, current, dismissed) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
    let after = cx.update(|cx| cx.focus_handle().tab_stop(true));
    let window = window_of(&mut cx, {
        let (open, current, dismissed, after) = (open.clone(), current.clone(), dismissed.clone(), after.clone());
        move |root| Select { root, open, current, dismissed, after }
    });
    press(&mut cx, window, "tab down");
    assert!(open.get(), "Down opens it");
    press(&mut cx, window, "down enter");
    assert_eq!((current.get(), open.get()), (1, false), "the current option had the focus, Down moved it");
    press(&mut cx, window, "down escape");
    assert_eq!((open.get(), dismissed.get()), (false, 0), "Escape closes the list, not what is around it");
    press(&mut cx, window, "escape");
    assert_eq!(dismissed.get(), 1);
    let focused = |cx: &mut TestAppContext| cx.update_window(window, |_, window, _| after.is_focused(window)).unwrap();
    press(&mut cx, window, "down tab");
    assert!(!open.get());
    assert!(focused(&mut cx), "Tab moves on from the trigger");
    press(&mut cx, window, "shift-tab down shift-tab");
    assert!(focused(&mut cx), "Shift-Tab from the first stop wraps past the list's options");
    press(&mut cx, window, "shift-tab down");
    cx.update_window(window, |_, window, cx| {
        let right = MouseDownEvent {
            button: MouseButton::Right,
            position: point(px(5.), px(5.)),
            modifiers: Default::default(),
            click_count: 1,
            first_mouse: false,
        };
        window.dispatch_event(PlatformInput::MouseDown(right), cx);
    })
    .unwrap();
    press(&mut cx, window, "escape");
    assert_eq!((open.get(), dismissed.get()), (false, 1), "a right press on the trigger leaves Escape to the open list");
}

/// A toggle and a collapsible header, each flipping what it shows.
struct Pair {
    root: FocusHandle,
    on: Rc<Cell<bool>>,
    open: Rc<Cell<bool>>,
}

impl Render for Pair {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (on, open, this) = (self.on.clone(), self.open.clone(), cx.weak_entity());
        let (flip, fold) = (on.clone(), open.clone());
        let notify = this.clone();
        navigable(div().size_full())
            .track_focus(&self.root)
            .child(toggle("toggle", "Bold", on.get(), Size::Md, cx).on_press(move |_, _, cx| {
                flip.set(!flip.get());
                notify.update(cx, |_, cx| cx.notify()).ok();
            }))
            .child(collapsible(div().child("Header")).fold("fold", "Details", open.get(), move |asked, _, cx| {
                fold.set(asked);
                this.update(cx, |_, cx| cx.notify()).ok();
            }))
    }
}

#[test]
fn a_toggle_and_a_collapsibles_header_are_tab_stops_that_press() {
    let mut cx = app();
    let (on, open) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(false)));
    let window = window_of(&mut cx, {
        let (on, open) = (on.clone(), open.clone());
        move |root| Pair { root, on, open }
    });
    press(&mut cx, window, "tab space");
    assert!(on.get());
    press(&mut cx, window, "tab enter");
    assert!(open.get(), "the header asks to open what is closed");
    press(&mut cx, window, "enter");
    assert!(!open.get(), "and to close what is open");
}

/// A select 30 px tall at the window's bottom, 10 px up.
struct Low {
    root: FocusHandle,
    open: Rc<Cell<bool>>,
    current: Rc<Cell<usize>>,
}

impl Render for Low {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (open, current, this) = (self.open.clone(), self.current.clone(), cx.weak_entity());
        let select = Dropdown::new(
            |label| div().id("select").w(px(120.)).h(px(30.)).child(label),
            "Pick",
            ["A", "B", "C"],
            current.get(),
            move |event, _, cx| {
                if let MenuEvent::Pick(at) = event {
                    current.set(at);
                }
                open.set(matches!(event, MenuEvent::Open(true)));
                this.update(cx, |_, cx| cx.notify()).ok();
            },
        )
        .open(self.open.get());
        navigable(div().size_full()).track_focus(&self.root).child(div().absolute().left(px(200.)).bottom(px(10.)).child(select))
    }
}

#[test]
fn a_list_open_at_the_windows_bottom_goes_above_its_trigger() {
    let mut cx = app();
    let (open, current) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(0)));
    let window = window_of(&mut cx, {
        let (open, current) = (open.clone(), current.clone());
        move |root| Low { root, open, current }
    });
    press(&mut cx, window, "tab down");
    assert!(open.get());
    let height = cx.update_window(window, |_, window, _| f32::from(window.viewport_size().height)).unwrap();
    // The last option's middle: 4 px of gap, 4 of padding and half a row over the trigger. Shifted into the window, as it
    // was beside the trigger, the list would put the second option there.
    click(&mut cx, window, 210., height - 10. - 30. - 4. - 4. - 15.);
    assert_eq!(current.get(), 2);
}

/// A 60 px select at (400, 100) with a list 200 px wide, lined up as `align` says.
struct Narrow {
    root: FocusHandle,
    open: Rc<Cell<bool>>,
    current: Rc<Cell<usize>>,
    align: Align,
}

impl Render for Narrow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (open, current, this) = (self.open.clone(), self.current.clone(), cx.weak_entity());
        let select = Dropdown::new(
            |label| div().id("select").w(px(60.)).h(px(30.)).child(label),
            "Pick",
            ["A", "B", "C"],
            current.get(),
            move |event, _, cx| {
                if let MenuEvent::Pick(at) = event {
                    current.set(at);
                }
                open.set(matches!(event, MenuEvent::Open(true)));
                this.update(cx, |_, cx| cx.notify()).ok();
            },
        )
        .width(px(200.))
        .align(self.align)
        .open(self.open.get());
        navigable(div().size_full()).track_focus(&self.root).child(div().absolute().left(px(400.)).top(px(100.)).child(select))
    }
}

#[test]
fn a_wide_list_lines_up_with_the_trigger_by_its_end_or_its_start() {
    // The second option's middle: 30 px of trigger, 4 of gap, 4 of padding and a row and a half, at x on the list's left
    // part, which is clear of the trigger.
    let picked = |align, x| {
        let mut cx = app();
        let (open, current) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(0)));
        let window = window_of(&mut cx, {
            let (open, current) = (open.clone(), current.clone());
            move |root| Narrow { root, open, current, align }
        });
        press(&mut cx, window, "tab down");
        click(&mut cx, window, x, 100. + 30. + 4. + 4. + 45.);
        current.get()
    };
    assert_eq!(picked(Align::End, 320.), 1, "the list ends where the trigger does, so it is under x = 320");
    assert_eq!(picked(Align::Start, 320.), 0, "from the start it is not, and the press lands on nothing");
    assert_eq!(picked(Align::Start, 520.), 1, "it is under x = 520");
}

/// Two buttons, the first unavailable, each logging its press.
struct Buttons {
    root: FocusHandle,
    log: Rc<RefCell<Vec<&'static str>>>,
}

impl Render for Buttons {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (first, second) = (self.log.clone(), self.log.clone());
        navigable(div().size_full())
            .track_focus(&self.root)
            .child(
                button("first", "First", Variant::Outline, Role::Neutral, Size::Md, cx)
                    .on_press_unless(true, move |_, _, _| first.borrow_mut().push("first")),
            )
            .child(
                button("second", "Second", Variant::Outline, Role::Neutral, Size::Md, cx)
                    .on_press_unless(false, move |_, _, _| second.borrow_mut().push("second")),
            )
    }
}

#[test]
fn an_unavailable_button_takes_no_press_and_no_tab_stop() {
    let mut cx = app();
    let log = Rc::new(RefCell::new(Vec::new()));
    let window = window_of(&mut cx, {
        let log = log.clone();
        move |root| Buttons { root, log }
    });
    press(&mut cx, window, "tab enter");
    assert_eq!(*log.borrow(), ["second"], "Tab skips it");
    click(&mut cx, window, 5., 5.);
    assert_eq!(*log.borrow(), ["second"], "and a click on it does nothing");
}

/// A button that leaves the focus where it was.
struct Beside {
    root: FocusHandle,
    log: Rc<RefCell<Vec<&'static str>>>,
}

impl Render for Beside {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let log = self.log.clone();
        navigable(div().size_full()).track_focus(&self.root).child(
            button("go", "Go", Variant::Outline, Role::Neutral, Size::Md, cx)
                .on_press(move |_, _, _| log.borrow_mut().push("go"))
                .keeps_focus(),
        )
    }
}

#[test]
fn a_button_that_keeps_the_focus_presses_and_leaves_it_where_it_was() {
    let mut cx = app();
    let log = Rc::new(RefCell::new(Vec::new()));
    let root = Rc::new(RefCell::new(None));
    let window = window_of(&mut cx, {
        let (log, root) = (log.clone(), root.clone());
        move |handle| {
            *root.borrow_mut() = Some(handle.clone());
            Beside { root: handle, log }
        }
    });
    click(&mut cx, window, 5., 5.);
    assert_eq!(*log.borrow(), ["go"]);
    let root = root.borrow().clone().unwrap();
    assert!(cx.update_window(window, |_, window, _| root.is_focused(window)).unwrap(), "the focus stays where it was");
    press(&mut cx, window, "tab enter");
    assert_eq!(*log.borrow(), ["go", "go"], "Tab still stops on it");
}

/// An editable select: a text field and a chevron in its trigger.
struct Folder {
    root: FocusHandle,
    state: Entity<InputState>,
    open: Rc<Cell<bool>>,
    current: Rc<Cell<usize>>,
}

impl Render for Folder {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (open, current, this) = (self.open.clone(), self.current.clone(), cx.weak_entity());
        let field = self.state.focus_handle(cx);
        let on_event = move |event, _: &mut Window, cx: &mut App| {
            if let MenuEvent::Pick(at) = event {
                current.set(at);
            }
            open.set(match event {
                MenuEvent::Open(open) => open,
                MenuEvent::Pick(_) | MenuEvent::PickIn(..) => false,
            });
            this.update(cx, |_, cx| cx.notify()).ok();
        };
        let _ = window;
        let select = Dropdown::new(
            |_| div().id("folder").w(px(300.)).h(px(30.)).child(crate::widgets::input(&self.state, crate::Text::Body, cx)),
            "Folder",
            ["A", "B", "C"],
            self.current.get(),
            on_event,
        )
        .editable(&field)
        .open(self.open.get());
        navigable(div().size_full()).track_focus(&self.root).child(select)
    }
}

#[test]
fn an_editable_selects_field_is_its_stop_and_a_press_in_it_does_not_open_the_list() {
    let mut cx = app();
    let (open, current) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(usize::MAX)));
    let window = cx.add_window({
        let (open, current) = (open.clone(), current.clone());
        move |window, cx| {
            let root = cx.focus_handle();
            root.focus(window, cx);
            let state = cx.new(|cx| InputState::new(window, cx).default_value("C:\\Projects"));
            Folder { root, state, open, current }
        }
    });
    let in_field = |cx: &mut TestAppContext| window.update(cx, |view, window, cx| view.state.focus_handle(cx).is_focused(window)).unwrap();
    click(&mut cx, window.into(), 20., 15.);
    assert!(!open.get() && in_field(&mut cx), "a press in the field puts the caret in it and leaves the list shut");
    press(&mut cx, window.into(), "down");
    assert!(open.get(), "Down in the field opens the list");
    press(&mut cx, window.into(), "down enter");
    assert_eq!((current.get(), open.get()), (1, false), "no option is current, so the list opens on its first");
    assert!(in_field(&mut cx), "and the focus is back in the field");
}

#[test]
fn a_dropdown_that_mounts_open_puts_the_focus_on_its_first_option() {
    let mut cx = app();
    let (open, current) = (Rc::new(Cell::new(true)), Rc::new(Cell::new(usize::MAX)));
    let window = cx.add_window({
        let (open, current) = (open.clone(), current.clone());
        move |window, cx| {
            let root = cx.focus_handle();
            root.focus(window, cx);
            let state = cx.new(|cx| InputState::new(window, cx).default_value("C:\\Projects"));
            Folder { root, state, open, current }
        }
    });
    crate::testing::draw(&mut cx, window.into());
    crate::testing::draw(&mut cx, window.into());
    press(&mut cx, window.into(), "enter");
    assert_eq!(current.get(), 0, "Enter picks the option that has the focus");
}

#[test]
fn typing_in_an_editable_dropdown_keeps_the_focus_in_the_field_until_down_enters_the_list() {
    use gpui_kit::{Keystroke, component::input::InputEvent};
    let mut cx = app();
    let (open, current) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(usize::MAX)));
    let window = cx.add_window({
        let (open, current) = (open.clone(), current.clone());
        move |window, cx| {
            let root = cx.focus_handle();
            root.focus(window, cx);
            let state = cx.new(|cx| InputState::new(window, cx));
            let opened = open.clone();
            cx.subscribe(&state, move |_, _, event: &InputEvent, _| {
                if matches!(event, InputEvent::Change) {
                    opened.set(true);
                }
            })
            .detach();
            Folder { root, state, open, current }
        }
    });
    let in_field = |cx: &mut TestAppContext| window.update(cx, |view, window, cx| view.state.focus_handle(cx).is_focused(window)).unwrap();
    let value = |cx: &mut TestAppContext| window.read_with(cx, |view, cx| view.state.read(cx).value().to_string()).unwrap();
    click(&mut cx, window.into(), 20., 15.);
    assert!(in_field(&mut cx));
    for key in ["a", "b"] {
        cx.update_window(window.into(), |_, window, cx| {
            window.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
        })
        .unwrap();
        crate::testing::draw(&mut cx, window.into());
        crate::testing::draw(&mut cx, window.into());
        assert!(open.get(), "typing '{key}' opens the list");
        assert!(in_field(&mut cx), "focus stays in the field after typing '{key}'");
    }
    assert_eq!(value(&mut cx), "ab", "both characters reached the field");
    press(&mut cx, window.into(), "down enter");
    assert_eq!((current.get(), open.get()), (0, false), "Down enters the list so Enter picks its first option");
    assert!(in_field(&mut cx), "and the focus returns to the field");
}

/// Thirty options; picks go to `picked`.
struct Long {
    root: FocusHandle,
    open: Rc<Cell<bool>>,
    picked: Rc<Cell<usize>>,
}

impl Render for Long {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (open, picked, this) = (self.open.clone(), self.picked.clone(), cx.weak_entity());
        let select = Dropdown::new(
            |label| div().id("long").w(px(200.)).h(px(30.)).child(label),
            "Long",
            (0..30).map(|at| format!("Option {at}")),
            10,
            move |event, _, cx| {
                if let MenuEvent::Pick(at) = event {
                    picked.set(at);
                }
                open.set(matches!(event, MenuEvent::Open(true)));
                this.update(cx, |_, cx| cx.notify()).ok();
            },
        )
        .open(self.open.get());
        navigable(div().size_full()).track_focus(&self.root).child(select)
    }
}

#[test]
fn a_long_dropdown_opens_on_its_current_option_every_time_and_has_a_scrollbar() {
    let mut cx = app();
    let (open, picked) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(usize::MAX)));
    let window = window_of(&mut cx, {
        let (open, picked) = (open.clone(), picked.clone());
        move |root| Long { root, open, picked }
    });
    // The list's top is 34 px down (30 px trigger, 4 px gap): a press 14 px into it lands on its first visible option.
    for _ in 0..2 {
        open.set(true);
        cx.update_window(window, |_, window, _| window.refresh()).unwrap();
        crate::testing::draw(&mut cx, window);
        crate::testing::draw(&mut cx, window);
        assert!(gpui_kit::VisualTestContext::from_window(window, &cx).debug_bounds("scrollbar-overlay").is_some());
        click(&mut cx, window, 20., 48.);
        assert_eq!(picked.get(), 10, "the current option is the first in view");
        picked.set(usize::MAX);
    }
}
