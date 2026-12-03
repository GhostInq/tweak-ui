use std::{cell::Cell, rc::Rc, time::Duration};

use gpui_kit::{AnyWindowHandle, Context, FocusHandle, IntoElement, MouseButton, Render, TestAppContext, Window, div, prelude::*};
use tweak_theme::{Knobs, Motion};

use super::{Spot, Toasts, note, toast};
use crate::{
    testing::{app, click, draw, hover, press, set_knobs},
    widgets::navigable,
};

/// The toasts over a page that counts the presses it gets and says whether the pointer is on it.
struct Page(Toasts, FocusHandle, Rc<Cell<(u32, u32)>>);

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (pressed, hovered) = (self.2.clone(), self.2.clone());
        navigable(div().size_full())
            .id("page")
            .track_focus(&self.1)
            .on_mouse_down(MouseButton::Left, move |_, _, _| pressed.set((pressed.get().0 + 1, pressed.get().1)))
            .on_hover(move |&on, _, _| hovered.set((hovered.get().0, u32::from(on))))
            .child(self.0.clone())
    }
}

struct Run {
    cx: TestAppContext,
    window: AnyWindowHandle,
    toasts: Toasts,
    under: Rc<Cell<(u32, u32)>>,
}

impl Run {
    fn new(motion: Motion) -> Self {
        let mut cx = app();
        let under = Rc::new(Cell::new((0, 0)));
        let page = under.clone();
        cx.update(|cx| set_knobs(cx, Knobs { motion, ..Knobs::default() }));
        let window: AnyWindowHandle = cx
            .add_window(|window, cx| {
                let root = cx.focus_handle();
                root.focus(window, cx);
                Page(Toasts::new(window, cx), root, page)
            })
            .into();
        let toasts = cx.update_window(window, |_, window, cx| Toasts::of(window, cx).unwrap()).unwrap();
        draw(&mut cx, window);
        Self { cx, window, toasts, under }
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

impl Run {
    /// How many frames the last draw asked for.
    fn frames_asked(&mut self) -> usize {
        draw(&mut self.cx, self.window);
        self.cx.update_window(self.window, |_, window, cx| window.simulate_next_frame(cx)).unwrap()
    }

    /// Whether the host will wake itself for a timer.
    fn wake(&mut self) -> bool {
        let host = self.toasts.host.clone();
        self.cx.update(|cx| host.read(cx).wake.is_some())
    }
}

#[test]
fn a_toast_at_rest_asks_for_no_frames_and_wakes_the_host_when_its_time_is_up() {
    let mut run = Run::new(Motion::Full);
    run.cx.update(|cx| run.toasts.push(toast("Saved").timeout(Duration::from_secs(1)), cx));
    run.wait(0);
    assert!(run.frames_asked() > 0, "it enters a frame at a time");
    run.wait(500);
    run.wait(500);
    run.frames_asked();
    assert_eq!(run.frames_asked(), 0, "at rest it asks for none");
    assert!(run.wake(), "a timer is set for when it ends");
    run.cx.executor().advance_clock(Duration::from_millis(600));
    run.cx.run_until_parked();
    run.wait(0);
    assert!(run.frames_asked() > 0, "its exit runs a frame at a time");
    run.wait(500);
    run.wait(500);
    assert_eq!((run.mounted(), run.wake()), (0, false));
}

#[test]
fn a_held_or_sticky_stack_sets_no_timer() {
    let mut run = Run::new(Motion::Full);
    run.cx.update(|cx| run.toasts.push(toast("Stays").sticky(), cx));
    run.wait(0);
    run.wait(1_000);
    assert!(!run.wake(), "nothing runs out");
    run.cx.update(|cx| run.toasts.push(toast("Saved").timeout(Duration::from_secs(1)), cx));
    run.wait(0);
    run.wait(1_000);
    assert!(run.wake());
    let size = run.cx.update_window(run.window, |_, window, _| window.viewport_size()).unwrap();
    hover(&mut run.cx, run.window, f32::from(size.width) - super::MARGIN - 20., f32::from(size.height) - super::MARGIN - 10.);
    run.wait(2_000);
    assert!(!run.wake(), "the pointer holds it: no timer runs");
    run.frames_asked();
    run.frames_asked();
    assert_eq!(run.frames_asked(), 0);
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
fn the_time_the_pointer_was_on_the_stack_is_not_charged_when_it_leaves_with_no_frame_between() {
    let mut run = Run::new(Motion::Full);
    run.cx.update(|cx| run.toasts.push(toast("Saved").timeout(Duration::from_secs(1)), cx));
    run.wait(0);
    run.wait(400);
    let size = run.cx.update_window(run.window, |_, window, _| window.viewport_size()).unwrap();
    hover(&mut run.cx, run.window, f32::from(size.width) - super::MARGIN - 20., f32::from(size.height) - super::MARGIN - 10.);
    // Nothing draws while the pointer rests on the stack.
    run.cx.executor().advance_clock(Duration::from_secs(5));
    hover(&mut run.cx, run.window, 10., 10.);
    run.wait(300);
    assert_eq!(run.mounted(), 1, "the five seconds it was held do not count");
    run.wait(1_100);
    run.wait(300);
    assert_eq!(run.mounted(), 0);
}

#[test]
fn a_stack_the_focus_left_asks_for_a_frame_and_sets_its_timer_again() {
    let mut run = Run::new(Motion::Full);
    run.cx.update(|cx| run.toasts.push(toast("Saved").timeout(Duration::from_secs(1)), cx));
    run.wait(0);
    run.wait(500);
    run.wait(500);
    let (host, window) = (run.toasts.host.clone(), run.window);
    let focus = run.cx.update(|cx| host.read(cx).focus.clone());
    run.cx.update_window(window, |_, window, cx| focus.focus(window, cx)).unwrap();
    for _ in 0..3 {
        run.frames_asked();
    }
    assert!(!run.wake(), "the focus holds it");
    run.cx.update_window(window, |_, window, cx| window.blur(cx)).unwrap();
    assert!(run.frames_asked() > 0, "the stack writes that the focus left as it draws: one frame more reads it");
    run.frames_asked();
    assert!(run.wake(), "its timer runs again");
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

#[test]
fn the_page_under_a_toast_gets_neither_its_hover_nor_its_press() {
    let mut run = Run::new(Motion::Full);
    run.cx.update(|cx| run.toasts.push(toast("Stays").sticky(), cx));
    run.wait(0);
    run.wait(1_000);
    let size = run.cx.update_window(run.window, |_, window, _| window.viewport_size()).unwrap();
    let on_it = (f32::from(size.width) - super::MARGIN - 20., f32::from(size.height) - super::MARGIN - 10.);
    hover(&mut run.cx, run.window, 10., 10.);
    assert_eq!(run.under.get(), (0, 1), "beside the card the page is hovered");
    hover(&mut run.cx, run.window, on_it.0, on_it.1);
    click(&mut run.cx, run.window, on_it.0, on_it.1);
    assert_eq!(run.under.get(), (0, 0), "the card takes the pointer: (presses, hovered) of the page");
    click(&mut run.cx, run.window, 10., 10.);
    assert_eq!(run.under.get(), (1, 1), "beside the card the page has it");
}
