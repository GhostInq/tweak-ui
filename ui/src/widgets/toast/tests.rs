use std::{cell::Cell, rc::Rc, time::Duration};

use gpui_kit::{AnyWindowHandle, Context, FocusHandle, IntoElement, Render, TestAppContext, Window, div, prelude::*};
use tweak_theme::{Knobs, Motion};

use super::{Spot, Toasts, note, toast};
use crate::{
    testing::{app, draw, hover, press, set_knobs},
    widgets::navigable,
};

struct Page(Toasts, FocusHandle);

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        navigable(div().size_full()).track_focus(&self.1).child(self.0.clone())
    }
}

struct Run {
    cx: TestAppContext,
    window: AnyWindowHandle,
    toasts: Toasts,
}

impl Run {
    fn new(motion: Motion) -> Self {
        let mut cx = app();
        cx.update(|cx| set_knobs(cx, Knobs { motion, ..Knobs::default() }));
        let window: AnyWindowHandle = cx
            .add_window(|window, cx| {
                let root = cx.focus_handle();
                root.focus(window, cx);
                Page(Toasts::new(window, cx), root)
            })
            .into();
        let toasts = cx.update_window(window, |_, window, cx| Toasts::of(window, cx).unwrap()).unwrap();
        draw(&mut cx, window);
        Self { cx, window, toasts }
    }

    /// The clock `millis` on, then a frame.
    fn wait(&mut self, millis: u64) {
        self.cx.executor().advance_clock(Duration::from_millis(millis));
        draw(&mut self.cx, self.window);
    }

    fn mounted(&mut self) -> usize {
        self.cx.update(|cx| self.toasts.mounted(cx))
    }
}

#[test]
fn a_toast_goes_by_itself_once_its_time_is_up_and_a_sticky_one_stays() {
    let mut run = Run::new(Motion::Full);
    run.cx.update(|cx| {
        run.toasts.push(toast("Saved").timeout(Duration::from_secs(1)), cx);
        run.toasts.push(toast("Stays").sticky(), cx);
    });
    run.wait(0);
    assert_eq!(run.mounted(), 2);
    run.wait(400);
    run.wait(900);
    assert_eq!(run.mounted(), 2, "its second has not run out");
    run.wait(200);
    assert_eq!(run.mounted(), 2, "it is leaving, and drawn until its exit ends");
    run.wait(300);
    assert_eq!(run.mounted(), 1, "the sticky one is left");
    run.wait(60_000);
    assert_eq!(run.mounted(), 1);
}

#[test]
fn with_no_motion_a_toast_goes_the_moment_its_time_is_up() {
    let mut run = Run::new(Motion::None);
    run.cx.update(|cx| run.toasts.push(toast("Saved").timeout(Duration::from_secs(1)), cx));
    run.wait(0);
    run.wait(900);
    assert_eq!(run.mounted(), 1);
    run.wait(200);
    assert_eq!(run.mounted(), 0);
}

#[test]
fn a_toast_follows_the_motion_level_set_after_its_window_was_made() {
    let mut run = Run::new(Motion::Full);
    run.cx.update(|cx| set_knobs(cx, Knobs { motion: Motion::None, ..Knobs::default() }));
    run.cx.update(|cx| run.toasts.push(toast("Saved").timeout(Duration::from_secs(1)), cx));
    run.wait(0);
    run.wait(1_100);
    assert_eq!(run.mounted(), 0);
}

#[test]
fn a_toast_waits_while_the_pointer_is_on_the_stack() {
    let mut run = Run::new(Motion::Full);
    run.cx.update(|cx| run.toasts.push(toast("Saved").timeout(Duration::from_secs(1)), cx));
    run.wait(0);
    run.wait(400);
    let (width, height) = run
        .cx
        .update_window(run.window, |_, window, _| {
            let size = window.viewport_size();
            (f32::from(size.width), f32::from(size.height))
        })
        .unwrap();
    let on_it = (width - super::MARGIN - 20., height - super::MARGIN - 10.);
    hover(&mut run.cx, run.window, on_it.0, on_it.1);
    run.wait(5_000);
    run.wait(300);
    assert_eq!(run.mounted(), 1, "its time does not run while the pointer is on it");
    hover(&mut run.cx, run.window, 10., 10.);
    run.wait(1_100);
    run.wait(300);
    assert_eq!(run.mounted(), 0, "it goes once the pointer has left");
}

#[test]
fn a_toasts_action_runs_and_takes_it_away_and_so_does_its_close_button() {
    let mut run = Run::new(Motion::None);
    let acted = Rc::new(Cell::new(0));
    let counted = acted.clone();
    run.cx.update(|cx| run.toasts.push(toast("Deleted").sticky().action("Undo", move |_, _| counted.set(counted.get() + 1)), cx));
    run.wait(0);
    press(&mut run.cx, run.window, "tab enter");
    assert_eq!((acted.get(), run.mounted()), (1, 0), "the first stop is the action");
    run.cx.update(|cx| run.toasts.push(toast("Closed").sticky(), cx));
    run.wait(0);
    assert_eq!(run.mounted(), 1);
    press(&mut run.cx, run.window, "tab enter");
    assert_eq!((acted.get(), run.mounted()), (1, 0), "with no action the first stop is the close button");
}

#[test]
fn a_handle_dismisses_its_toast_and_nothing_else() {
    let mut run = Run::new(Motion::None);
    let handle = run.cx.update(|cx| {
        let first = run.toasts.push(toast("One").sticky(), cx);
        run.toasts.push(toast("Two").sticky(), cx);
        first
    });
    run.wait(0);
    run.cx.update(|cx| {
        handle.dismiss(cx);
        handle.dismiss(cx);
    });
    run.wait(0);
    assert_eq!(run.mounted(), 1);
}

#[test]
fn an_action_may_push_a_toast_of_its_own_and_a_stack_that_emptied_forgets_the_pointer() {
    let mut run = Run::new(Motion::Full);
    run.cx.update(|cx| {
        run.toasts.push(
            toast("Deleted").sticky().action("Undo", |window, cx| {
                let toasts = Toasts::of(window, cx).expect("the window's toasts");
                toasts.push(toast("Restored").sticky(), cx);
            }),
            cx,
        );
    });
    run.wait(0);
    press(&mut run.cx, run.window, "tab enter");
    run.wait(400);
    assert_eq!(run.mounted(), 1, "the toast it pushed is shown and the first has gone");
    let (width, height) = run
        .cx
        .update_window(run.window, |_, window, _| {
            let size = window.viewport_size();
            (f32::from(size.width), f32::from(size.height))
        })
        .unwrap();
    hover(&mut run.cx, run.window, width - super::MARGIN - 20., height - super::MARGIN - 10.);
    run.cx.update(|cx| run.toasts.push(toast("Timed").timeout(Duration::from_secs(1)), cx));
    run.wait(0);
    run.wait(400);
    run.wait(5_000);
    assert_eq!(run.mounted(), 2, "held while the pointer is on the stack");
    let hovered = run.toasts.clone();
    run.cx.update(|cx| hovered.host.update(cx, |host, cx| drop(host.manager.dismiss_all(cx.background_executor().now()))));
    run.wait(0);
    run.wait(400);
    assert_eq!(run.mounted(), 0);
    run.cx.update(|cx| run.toasts.push(toast("Again").timeout(Duration::from_secs(1)), cx));
    run.wait(0);
    run.wait(400);
    run.wait(1_100);
    run.wait(300);
    assert_eq!(run.mounted(), 0, "a new stack does not wait for a pointer that left with the old one");
}

/// Whether a timed toast stood at `spot` is still there well past its time, held because the pointer was put where
/// a toast at `probe` would be.
fn held_at(spot: Spot, probe: Spot) -> bool {
    let mut run = Run::new(Motion::None);
    let (toasts, window) = (run.toasts.clone(), run.window);
    run.cx.update(|cx| {
        toasts.place(spot, cx);
        toasts.push(toast("Held").timeout(Duration::from_secs(1)), cx);
    });
    run.wait(0);
    let size = run.cx.update_window(window, |_, window, _| window.viewport_size()).unwrap();
    let (w, h, edge) = (f32::from(size.width), f32::from(size.height), super::MARGIN + 20.);
    let x = match probe {
        Spot::TopLeft | Spot::BottomLeft => edge,
        Spot::TopCenter | Spot::BottomCenter => w / 2.,
        Spot::TopRight | Spot::BottomRight => w - edge,
    };
    let y = if probe.at_bottom() { h - edge } else { edge };
    hover(&mut run.cx, window, x, y);
    run.wait(3_000);
    run.mounted() == 1
}

#[test]
fn the_stack_stands_where_it_is_placed() {
    use Spot::*;
    for spot in [TopLeft, TopCenter, TopRight, BottomLeft, BottomCenter, BottomRight] {
        assert!(held_at(spot, spot), "{spot:?} holds a pointer put there");
    }
    assert!(!held_at(BottomRight, TopLeft), "and the bottom right, where it starts, does not hold one at the top left");
    assert!(!held_at(TopCenter, BottomRight));
    assert!(!held_at(BottomLeft, BottomRight));
}

/// How tall `shown` stands at the bottom right of an 800 px window: the nearest the pointer can be to the top of the
/// stack and still hold it, found by walking up from the margin.
fn height_of(shown: super::Toast) -> u32 {
    let mut height = 0;
    for up in (0..160).step_by(2) {
        let mut run = Run::new(Motion::None);
        let (toasts, window) = (run.toasts.clone(), run.window);
        run.cx.update(|cx| toasts.push(shown.clone().timeout(Duration::from_secs(1)), cx));
        run.wait(0);
        let size = run.cx.update_window(window, |_, window, _| window.viewport_size()).unwrap();
        let x = f32::from(size.width) - super::MARGIN - 10.;
        hover(&mut run.cx, window, x, f32::from(size.height) - super::MARGIN - up as f32);
        run.wait(3_000);
        if run.mounted() == 1 {
            height = up;
        }
    }
    height
}

#[test]
fn every_toast_is_as_tall_as_the_others_whatever_it_says() {
    let long = "A description that goes on and on until it has to be cut off, and it will not take a third line of the card.";
    let heights = [
        height_of(toast("Saved")),
        height_of(toast("Saved").description("The preset is on disk.")),
        height_of(note("One line")),
        height_of(note(long)),
        height_of(toast(long).role(crate::Role::Warning)),
        height_of(toast(long).description(long).icon("icons/check.svg").action("Undo", |_, _| {})),
    ];
    assert!(heights[0] > 40, "a card has its height: {heights:?}");
    assert!(heights.iter().all(|&height| height == heights[0]), "{heights:?}");
}

#[test]
fn a_title_alone_or_a_description_alone_is_one_text() {
    assert!(toast("Saved").description.is_none() && note("Saved").title.is_none());
    let empty = toast("").description("Saved").settled();
    assert!(empty.title.is_none() && empty.description.is_some(), "an empty text is none");
    let both = toast("Saved\nLocally").description("Preset\r\nupdated").settled();
    assert_eq!((both.title.unwrap().as_ref(), both.description.unwrap().as_ref()), ("Saved Locally", "Preset updated"));
    assert_eq!(note("Two\nlines").settled().description.unwrap().as_ref(), "Two\nlines", "one text keeps its break");
}
