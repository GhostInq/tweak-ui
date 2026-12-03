//! The stack in a headless window: the focus goes in and comes back, Tab stays in the top card, Escape and a press on the
//! scrim reach the top only, a closing card is drawn until its exit ends.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use gpui_kit::{
    AnyWindowHandle, AppContext, Bounds, Context, FocusHandle, IntoElement, MouseButton, MouseDownEvent, Pixels, PlatformInput, Render,
    TestAppContext, Window, base::ElementExt, div, point, prelude::*, px,
};
use tweak_theme::{Knobs, Motion};

use super::{Dialog, DialogHandle, Dialogs, dialog, dialog_card};
use crate::{
    Role,
    testing::{app, draw, press, set_knobs},
    widgets::{Press, Size, Variant, button, navigable, overlay},
};

/// What was pressed, in order.
type Log = Rc<RefCell<Vec<&'static str>>>;

struct Page {
    root: FocusHandle,
    log: Log,
    dialogs: Dialogs,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let log = self.log.clone();
        navigable(div().size_full())
            .track_focus(&self.root)
            .child(
                button("page", "Page", Variant::Outline, Role::Neutral, Size::Md, cx)
                    .on_press(move |_, _, _| log.borrow_mut().push("page")),
            )
            .child(self.dialogs.clone())
    }
}

struct Run {
    cx: TestAppContext,
    window: AnyWindowHandle,
    dialogs: Dialogs,
    log: Log,
}

impl Run {
    fn new(motion: Motion) -> Self {
        let mut cx = app();
        cx.update(|cx| set_knobs(cx, Knobs { motion, ..Knobs::default() }));
        let log = Log::default();
        let handle = cx.add_window(|window, cx| {
            let dialogs = Dialogs::new(window, cx);
            let root = cx.focus_handle();
            root.focus(window, cx);
            Page { root, log: log.clone(), dialogs }
        });
        let window: AnyWindowHandle = handle.into();
        let dialogs = cx.update_window(window, |_, window, cx| Dialogs::of(window, cx).unwrap()).unwrap();
        Self { cx, window, dialogs, log }
    }

    /// Opens a dialog named `name` with two buttons that log `buttons` when pressed.
    fn open(&mut self, name: &'static str, buttons: [&'static str; 2], alert: bool) {
        let log = self.log.clone();
        let make = dialog(name, move |_, _, cx| {
            let press = |at: usize, variant, role| {
                let log = log.clone();
                button(buttons[at], buttons[at], variant, role, Size::Md, cx).on_press(move |_, _, _| log.borrow_mut().push(buttons[at]))
            };
            dialog_card()
                .title(name)
                .actions([press(0, Variant::Outline, Role::Neutral), press(1, Variant::Solid, Role::Accent)])
                .into_any_element()
        });
        let make = if alert { make.alert() } else { make };
        self.open_made(make);
    }

    fn open_made(&mut self, make: Dialog) -> DialogHandle {
        let handle = self.cx.update_window(self.window, |_, window, cx| self.dialogs.open(make, window, cx)).unwrap();
        draw(&mut self.cx, self.window);
        handle
    }

    /// Opens a dialog that is one 300 px block, which logs `name` when clicked.
    fn open_block(&mut self, name: &'static str) {
        let log = self.log.clone();
        let make = dialog(name, move |_, _, _| {
            let log = log.clone();
            div().id("block").size(gpui_kit::px(300.)).on_click(move |_, _, _| log.borrow_mut().push(name))
        });
        self.open_made(make);
    }

    fn press(&mut self, keys: &'static str) {
        press(&mut self.cx, self.window, keys);
    }

    /// A press where nothing but a scrim is: the window's corner.
    fn press_scrim(&mut self) {
        self.press_at(4., 4.);
    }

    fn click_center(&mut self) {
        let size = self.cx.update_window(self.window, |_, window, _| window.viewport_size()).unwrap();
        self.click_at(f32::from(size.width) / 2., f32::from(size.height) / 2.);
    }

    fn click_at(&mut self, x: f32, y: f32) {
        let (position, modifiers) = (point(gpui_kit::px(x), gpui_kit::px(y)), Default::default());
        for event in [
            PlatformInput::MouseDown(MouseDownEvent { button: MouseButton::Left, position, modifiers, click_count: 1, first_mouse: false }),
            PlatformInput::MouseUp(gpui_kit::MouseUpEvent { button: MouseButton::Left, position, modifiers, click_count: 1 }),
        ] {
            self.cx.update_window(self.window, |_, window, cx| window.dispatch_event(event, cx)).unwrap();
        }
        draw(&mut self.cx, self.window);
    }

    fn press_at(&mut self, x: f32, y: f32) {
        let event = MouseDownEvent {
            button: MouseButton::Left,
            position: point(gpui_kit::px(x), gpui_kit::px(y)),
            modifiers: Default::default(),
            click_count: 1,
            first_mouse: false,
        };
        self.cx.update_window(self.window, |_, window, cx| window.dispatch_event(PlatformInput::MouseDown(event), cx)).unwrap();
        draw(&mut self.cx, self.window);
    }

    fn wait(&mut self, millis: u64) {
        self.cx.executor().advance_clock(Duration::from_millis(millis));
        draw(&mut self.cx, self.window);
    }

    fn counts(&mut self) -> (usize, usize) {
        self.cx.update(|cx| (self.dialogs.open_count(cx), self.dialogs.drawn_count(cx)))
    }

    fn take(&self) -> Vec<&'static str> {
        self.log.take()
    }
}

#[test]
fn tab_stays_in_the_top_card_escape_closes_it_and_the_focus_goes_back_to_where_it_was() {
    let mut run = Run::new(Motion::Full);
    run.press("tab");
    run.open("one", ["one-a", "one-b"], false);
    run.press("tab enter");
    run.press("tab enter");
    run.press("tab enter");
    assert_eq!(run.take(), ["one-a", "one-b", "one-a"], "Tab cycles the card's two and never reaches the page");
    run.press("escape");
    assert_eq!(run.counts().0, 0, "Escape closes it");
    run.press("enter");
    assert_eq!(run.take(), ["page"], "and the focus is back on the button that was focused");
}

#[test]
fn a_closing_card_is_drawn_until_its_exit_ends_and_none_snaps_it() {
    let mut run = Run::new(Motion::Full);
    run.open("one", ["one-a", "one-b"], false);
    run.wait(1000);
    run.press("escape");
    assert_eq!(run.counts(), (0, 1), "closed, still drawn");
    run.wait(1000);
    run.wait(0);
    assert_eq!(run.counts(), (0, 0), "gone once its exit ended");
    let mut snap = Run::new(Motion::None);
    snap.open("one", ["one-a", "one-b"], false);
    snap.wait(1000);
    snap.press("escape");
    snap.wait(0);
    assert_eq!(snap.counts(), (0, 0), "and at once with motion none");
}

#[test]
fn escape_and_a_press_on_the_scrim_reach_the_top_dialog_only_and_an_alert_ignores_the_scrim() {
    let mut run = Run::new(Motion::Full);
    run.open("one", ["one-a", "one-b"], false);
    run.open("two", ["two-a", "two-b"], false);
    assert_eq!(run.counts().0, 2);
    run.press_scrim();
    assert_eq!(run.counts().0, 1, "a press on the scrim closes the top one");
    run.open("two", ["two-a", "two-b"], false);
    run.press("escape");
    assert_eq!(run.counts().0, 1, "so does Escape");
    run.press("tab enter");
    assert_eq!(run.take(), ["one-a"], "and the focus is back in the one under it");
    run.press("escape");
    assert_eq!(run.counts().0, 0);
    run.open("one", ["one-a", "one-b"], true);
    run.press_scrim();
    assert_eq!(run.counts().0, 1, "an alert stays");
    run.press("escape");
    assert_eq!(run.counts().0, 0, "until it is closed from inside");
}

#[test]
fn a_press_in_the_card_does_not_close_it() {
    let mut run = Run::new(Motion::Full);
    run.open("one", ["one-a", "one-b"], false);
    run.wait(1000);
    let size = run.cx.update_window(run.window, |_, window, _| window.viewport_size()).unwrap();
    run.press_at(f32::from(size.width) / 2., f32::from(size.height) / 2.);
    assert_eq!(run.counts().0, 1, "the card is on the backdrop, not the backdrop");
}

#[test]
fn a_card_that_is_leaving_takes_no_press() {
    let mut run = Run::new(Motion::Full);
    run.open_block("block");
    run.wait(1000);
    run.click_center();
    assert_eq!(run.take(), ["block"], "a card takes a press while it is there");
    run.press("escape");
    assert_eq!(run.counts(), (0, 1), "closed, still drawn");
    run.click_center();
    assert!(run.take().is_empty(), "and none once it is leaving");
}

#[test]
fn closing_the_top_hands_the_focus_to_the_card_under_it() {
    let mut run = Run::new(Motion::None);
    let [a, b, c] = [["a-1", "a-2"], ["b-1", "b-2"], ["c-1", "c-2"]];
    run.open("a", a, false);
    run.open("b", b, false);
    run.open("c", c, false);
    run.press("tab enter");
    assert_eq!(run.take(), ["c-1"], "the top has the focus");
    run.press("escape");
    run.press("tab enter");
    assert_eq!(run.take(), ["b-1"], "closing it hands the focus to the card under");
}

#[test]
fn a_layer_declared_in_a_dialog_is_over_it() {
    let mut run = Run::new(Motion::Full);
    let log = run.log.clone();
    let make = dialog("pop", move |_, _, _| {
        let log = log.clone();
        // A 100 px layer of the kit's overlay priority (1) over the dialog's own 300 px block (10).
        div()
            .id("card")
            .size(gpui_kit::px(300.))
            .child(overlay(div().id("layer").size(gpui_kit::px(100.)).on_click(move |_, _, _| log.borrow_mut().push("layer"))))
    });
    run.cx.update_window(run.window, |_, window, cx| run.dialogs.open(make, window, cx)).unwrap();
    draw(&mut run.cx, run.window);
    run.wait(1000);
    let size = run.cx.update_window(run.window, |_, window, _| window.viewport_size()).unwrap();
    // The card is centered, 300 px: its corner is 150 px up and left of the center; the layer is over that corner.
    let (x, y) = (f32::from(size.width) / 2. - 100., f32::from(size.height) / 2. - 100.);
    run.click_at(x, y);
    assert_eq!(run.take(), ["layer"], "a layer declared in a dialog is over it, as a menu in a dialog is");
}

#[test]
fn a_persistent_dialog_ignores_escape_and_the_scrim_and_closes_by_its_own_handle() {
    let mut run = Run::new(Motion::None);
    let handle =
        run.open_made(
            dialog("agree", |this, _, cx| {
                let close = this.clone();
                dialog_card().title("Agree").actions([button("agree", "Agree", Variant::Solid, Role::Accent, Size::Md, cx)
                    .on_press(move |_, window, cx| close.close(window, cx))])
            })
            .persistent(),
        );
    let (any, mine) = run.cx.update(|cx| (run.dialogs.any_open(cx), handle.is_open(cx)));
    assert!(any && mine);
    run.press("escape");
    run.press_scrim();
    assert_eq!(run.counts().0, 1, "neither Escape nor the scrim closes it");
    run.press("tab enter");
    let (any, mine) = run.cx.update(|cx| (run.dialogs.any_open(cx), handle.is_open(cx)));
    assert!(!any && !mine, "its own button does");
}

#[test]
fn a_dialog_that_ignores_the_scrim_still_closes_on_escape() {
    let mut run = Run::new(Motion::None);
    run.open_made(dialog("form", |_, _, _| dialog_card().title("Form")).ignore_scrim());
    run.press_scrim();
    assert_eq!(run.counts().0, 1, "the scrim leaves it open");
    run.press("escape");
    assert_eq!(run.counts().0, 0, "Escape closes it");
}

#[test]
fn enter_confirms_while_the_card_has_the_focus_and_a_control_in_it_keeps_its_own() {
    let mut run = Run::new(Motion::None);
    let log = run.log.clone();
    let confirmed = log.clone();
    let make = dialog("ask", move |_, _, cx| {
        let log = log.clone();
        dialog_card().title("Ask").actions([
            button("yes", "Yes", Variant::Solid, Role::Accent, Size::Md, cx).on_press(move |_, _, _| log.borrow_mut().push("yes"))
        ])
    })
    .on_confirm(move |_, _, _| confirmed.borrow_mut().push("confirm"));
    run.open_made(make);
    run.press("enter");
    assert_eq!(run.take(), ["confirm"], "the card has the focus as it opens");
    run.press("tab enter");
    assert_eq!(run.take(), ["yes"], "a button that has it keeps its Enter");
}

#[test]
fn refocus_puts_the_focus_back_in_the_top_card() {
    let mut run = Run::new(Motion::None);
    let confirmed = run.log.clone();
    let make = dialog("ask", |_, _, _| dialog_card().title("Ask")).on_confirm(move |_, _, _| confirmed.borrow_mut().push("confirm"));
    run.open_made(make);
    run.cx.update_window(run.window, |_, window, cx| window.blur(cx)).unwrap();
    run.press("enter");
    assert!(run.take().is_empty(), "nothing has the focus");
    run.cx.update_window(run.window, |_, window, cx| Dialogs::of(window, cx).unwrap().refocus(window, cx)).unwrap();
    run.press("enter");
    assert_eq!(run.take(), ["confirm"], "the card has it again");
}

#[test]
fn a_closable_card_has_a_cross_and_a_long_body_scrolls_between_its_title_and_its_actions() {
    let mut run = Run::new(Motion::None);
    let seen = Rc::new(Cell::new(Bounds::<Pixels>::default()));
    let cell = seen.clone();
    let make = dialog("long", move |this, _, cx| {
        let cell = cell.clone();
        dialog_card().title("Long").closable(this).child(div().h(px(5000.))).actions([button(
            "ok",
            "OK",
            Variant::Solid,
            Role::Accent,
            Size::Md,
            cx,
        )
        .on_prepaint(move |bounds, _, _| cell.set(bounds))])
    });
    let handle = run.open_made(make);
    let height = run.cx.update_window(run.window, |_, window, _| window.viewport_size().height).unwrap();
    assert!(seen.get().bottom() <= height, "the actions stay in the window: {:?} of {height:?}", seen.get());
    run.press("tab enter");
    assert!(!run.cx.update(|cx| handle.is_open(cx)), "the cross is the first stop and closes it");
}

/// Where the top of a card's body lands for a body `height` high, in a window of its own.
fn body_top(height: f32, at_top: bool) -> Pixels {
    let mut run = Run::new(Motion::None);
    let seen = Rc::new(Cell::new(Bounds::<Pixels>::default()));
    let cell = seen.clone();
    let make = dialog("tall", move |_, _, _| {
        let cell = cell.clone();
        dialog_card().child(div().h(px(height)).on_prepaint(move |bounds, _, _| cell.set(bounds)))
    });
    run.open_made(if at_top { make.at_top() } else { make });
    seen.get().top()
}

#[test]
fn a_card_at_the_top_starts_on_one_line_whatever_its_height_and_a_centered_one_moves() {
    assert_eq!(body_top(100., true), body_top(300., true), "it hangs from a line");
    assert!(body_top(100., false) > body_top(300., false), "centered, a shorter card starts lower");
}

#[test]
fn a_headed_card_stays_in_the_window_whatever_its_body_and_its_cross_closes_it() {
    let mut run = Run::new(Motion::None);
    let seen = Rc::new(Cell::new(Bounds::<Pixels>::default()));
    let cell = seen.clone();
    let make = dialog("tabs", move |this, _, _| {
        let cell = cell.clone();
        dialog_card()
            .headed()
            .title("Tabs")
            .close_label("Schließen")
            .closable(this)
            .child(div().h(px(5000.)).on_prepaint(move |bounds, _, _| cell.set(bounds)))
    });
    let handle = run.open_made(make);
    let height = run.cx.update_window(run.window, |_, window, _| window.viewport_size().height).unwrap();
    assert!(seen.get().top() < height, "the body starts in the window: {:?} of {height:?}", seen.get());
    run.press("tab enter");
    assert!(!run.cx.update(|cx| handle.is_open(cx)), "the cross is the first stop and closes it");
}
