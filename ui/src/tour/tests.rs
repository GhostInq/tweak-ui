//! A tour over two buttons in a headless window.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::atomic::{AtomicUsize, Ordering},
    time::Duration,
};

use gpui_kit::{
    AnyWindowHandle, App, AppContext, Context, Entity, FocusHandle, IntoElement, KeyBinding, MouseButton, MouseDownEvent, MouseUpEvent,
    PlatformInput, Render, Role as Aria, SharedString, TestAppContext, Window, actions, div, point, prelude::*, px,
};

use super::{Anchor, Fact, Guide, Look, PAD, Route, Says, Signal, Step, Tour, TourEvent, Tours};
use crate::{
    testing::{app, draw, press},
    widgets::{ListBox, Press, anchor, control, navigable},
};

actions!(tour_test, [Shortcut]);

/// The app's shortcuts that ran.
static SHORTCUTS: AtomicUsize = AtomicUsize::new(0);

const A: Anchor = Anchor::new("a");
const B: Anchor = Anchor::new("b");
const LIST: Anchor = Anchor::new("list");
const SET: Fact = Fact("set");
const DONE: Signal = Signal("done");
const HOME: Route = Route("home");

static TOUR: Tour = Tour {
    id: "t",
    start: HOME,
    look: Look::NONE,
    steps: &[Step::press("a", A), Step::show("skipped", B).skip_if(SET), Step::wait("w", DONE), Step::show("c", B)],
};

static NEXT: Tour = Tour { id: "next", start: HOME, look: Look::NONE, steps: &[Step::press("a", A).next(), Step::wait("w", DONE)] };

static PICK: Tour = Tour { id: "pick", start: HOME, look: Look::NONE, steps: &[Step::press("row", LIST)] };

static LOST: Tour = Tour { id: "lost", start: HOME, look: Look::NONE, steps: &[Step::show("gone", Anchor::new("gone"))] };

struct Probe {
    set: Rc<Cell<bool>>,
    went: Rc<RefCell<Vec<Route>>>,
    /// Where a route moves the focus.
    lands: Rc<RefCell<Option<FocusHandle>>>,
}

impl Guide for Probe {
    fn holds(&self, fact: Fact, _: &App) -> bool {
        fact == SET && self.set.get()
    }

    fn go(&self, route: Route, window: &mut Window, cx: &mut App) {
        self.went.borrow_mut().push(route);
        if let Some(focus) = &*self.lands.borrow() {
            focus.focus(window, cx);
        }
    }

    fn says(&self, _: Says, _: &App) -> SharedString {
        "text".into()
    }
}

/// Two 40px buttons, each counting its presses, the first then moving the focus as a pick does, and a list of three
/// 40px rows, under the runner.
struct Scene {
    root: FocusHandle,
    buttons: [FocusHandle; 2],
    presses: Rc<Cell<[usize; 2]>>,
    tours: Entity<Tours>,
}

impl Render for Scene {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let button = |at: usize| {
            let (presses, root) = (self.presses.clone(), self.root.clone());
            control(div().id(at).h(px(40.)).w(px(100.)), Aria::Button, "button", cx).tab_index(0).on_activate(move |_, window, cx| {
                let mut counts = presses.get();
                counts[at] += 1;
                presses.set(counts);
                if at == 0 {
                    root.focus(window, cx);
                }
            })
        };
        navigable(div().size_full())
            .track_focus(&self.root)
            .on_action(|_: &Shortcut, _, _| {
                SHORTCUTS.fetch_add(1, Ordering::SeqCst);
            })
            .child(anchor(A, button(0).track_focus(&self.buttons[0])))
            .child(anchor(B, button(1).track_focus(&self.buttons[1])))
            .child(anchor(
                LIST,
                ListBox::new(div().id("list"), "Rows", Some(0)).rows(
                    (0..3usize)
                        .map(|at| control(div().id(("row", at)).h(px(40.)), Aria::ListBoxOption, "row", cx).on_activate(|_, _, _| {})),
                ),
            ))
            .child(Tours::layer(&self.tours))
    }
}

struct Run {
    cx: TestAppContext,
    window: AnyWindowHandle,
    tours: Entity<Tours>,
    presses: Rc<Cell<[usize; 2]>>,
    events: Rc<RefCell<Vec<TourEvent>>>,
    root: FocusHandle,
    buttons: [FocusHandle; 2],
    lands: Rc<RefCell<Option<FocusHandle>>>,
}

impl Run {
    fn new(set: Rc<Cell<bool>>, went: Rc<RefCell<Vec<Route>>>) -> Self {
        let mut cx = app();
        let presses = Rc::new(Cell::new([0; 2]));
        let shared = presses.clone();
        let lands = Rc::new(RefCell::new(None));
        let probe = Probe { set, went, lands: lands.clone() };
        let handle = cx.add_window(move |window, cx| {
            let root = cx.focus_handle();
            root.focus(window, cx);
            let tours = cx.new(|cx| Tours::new(probe, window, cx));
            Scene { root, buttons: [cx.focus_handle(), cx.focus_handle()], presses: shared, tours }
        });
        let (tours, root, buttons) =
            handle.update(&mut cx, |scene, _, _| (scene.tours.clone(), scene.root.clone(), scene.buttons.clone())).unwrap();
        let events = Rc::new(RefCell::new(Vec::new()));
        let log = events.clone();
        cx.update(|cx| cx.subscribe(&tours, move |_, event: &TourEvent, _| log.borrow_mut().push(*event)).detach());
        Self { cx, window: handle.into(), tours, presses, events, root, buttons, lands }
    }

    fn update(&mut self, f: impl FnOnce(&mut Tours, &mut Context<Tours>)) {
        let tours = self.tours.clone();
        self.cx.update(|cx| tours.update(cx, f));
        self.frames(3);
    }

    fn frames(&mut self, count: usize) {
        for _ in 0..count {
            draw(&mut self.cx, self.window);
        }
    }

    fn click(&mut self, y: f32) {
        let position = point(px(10.), px(y));
        self.cx
            .update_window(self.window, |_, window, cx| {
                let (button, modifiers) = (MouseButton::Left, Default::default());
                window.dispatch_event(
                    PlatformInput::MouseDown(MouseDownEvent { button, position, modifiers, click_count: 1, first_mouse: false }),
                    cx,
                );
                window.dispatch_event(PlatformInput::MouseUp(MouseUpEvent { button, position, modifiers, click_count: 1 }), cx);
            })
            .unwrap();
        self.frames(2);
    }

    fn focused(&mut self, handle: &FocusHandle) -> bool {
        self.cx.update_window(self.window, |_, window, _| handle.is_focused(window)).unwrap()
    }
}

#[test]
fn a_tour_blocks_all_but_its_target_and_moves_on_as_the_user_does() {
    let (set, went) = (Rc::new(Cell::new(true)), Rc::new(RefCell::new(Vec::new())));
    let mut run = Run::new(set, went.clone());
    run.update(|tours, cx| tours.start(&TOUR, cx));
    assert_eq!(*went.borrow(), [HOME]);
    let [a, b] = run.buttons.clone();
    assert!(run.focused(&a), "a press step gives its target the focus");
    // B, between the hole and the tip under it.
    run.click(52.);
    assert_eq!(run.presses.get(), [0, 0], "the rest of the window is blocked");
    press(&mut run.cx, run.window, "tab");
    let root = run.root.clone();
    assert!(![&a, &b, &root].into_iter().any(|handle| run.focused(handle)), "Tab moved into the tip");
    press(&mut run.cx, run.window, "tab");
    assert!(run.focused(&a), "Tab cycles the target and the tip's End tour");
    run.click(20.);
    assert_eq!(run.presses.get(), [1, 0], "the target's own press works");
    run.frames(2);
    run.click(60.);
    assert_eq!(run.presses.get(), [1, 1], "a step whose fact holds is skipped; a wait blocks nothing");
    run.update(|tours, cx| tours.signal(DONE, cx));
    run.click(60.);
    assert_eq!(run.presses.get(), [1, 1], "the signal moved it on to a show");
    press(&mut run.cx, run.window, "enter");
    assert_eq!(*run.events.borrow(), [TourEvent::Finished("t")], "a show's Next has the focus");
    assert!(run.focused(&root), "the focus is back where the tour found it");
    run.update(|tours, cx| tours.start(&TOUR, cx));
    press(&mut run.cx, run.window, "escape");
    assert_eq!(run.events.borrow().last(), Some(&TourEvent::Exited("t")));
    run.click(20.);
    assert_eq!(run.presses.get(), [2, 1], "an exited tour is gone");
}

#[test]
fn the_app_ends_a_tour_as_its_end_tour_does_and_keeps_the_focus_it_gave() {
    let mut run = Run::new(Rc::default(), Rc::default());
    let (root, b) = (run.root.clone(), run.buttons[1].clone());
    run.update(|tours, cx| tours.start(&TOUR, cx));
    run.update(|tours, cx| tours.exit(cx));
    assert!(run.focused(&root), "a focus still on the target goes back where the tour found it");
    run.update(|tours, cx| tours.start(&TOUR, cx));
    press(&mut run.cx, run.window, "tab");
    run.update(|tours, cx| tours.exit(cx));
    assert!(run.focused(&root), "so does one in the tip");
    run.update(|tours, cx| tours.start(&TOUR, cx));
    assert!(run.cx.read(|cx| run.tours.read(cx).is_running()));
    run.cx.update_window(run.window, |_, window, cx| b.focus(window, cx)).unwrap();
    run.update(|tours, cx| tours.exit(cx));
    assert_eq!(*run.events.borrow(), [TourEvent::Exited("t"); 3]);
    assert!(run.focused(&b), "the focus the app gave is not taken back");
    assert!(!run.cx.read(|cx| run.tours.read(cx).is_running()));
    run.click(20.);
    assert_eq!(run.presses.get(), [1, 0], "the window is no longer blocked");
}

#[test]
fn the_focus_returns_where_the_route_left_it() {
    let mut run = Run::new(Rc::default(), Rc::default());
    let b = run.buttons[1].clone();
    run.lands.replace(Some(b.clone()));
    run.update(|tours, cx| tours.start(&TOUR, cx));
    press(&mut run.cx, run.window, "escape");
    assert_eq!(*run.events.borrow(), [TourEvent::Exited("t")]);
    assert!(run.focused(&b), "the way to the start moved the focus: it goes back there, not where it was before");
}

#[test]
fn a_target_that_never_shows_offers_a_way_on() {
    let mut run = Run::new(Rc::default(), Rc::default());
    run.update(|tours, cx| tours.start(&LOST, cx));
    run.cx.executor().advance_clock(Duration::from_secs(3));
    run.frames(2);
    press(&mut run.cx, run.window, "tab enter");
    assert_eq!(*run.events.borrow(), [TourEvent::Finished("lost")], "Tab reached the centered tip's Skip");
}

#[test]
fn a_list_target_takes_a_press_on_any_row() {
    let mut run = Run::new(Rc::default(), Rc::default());
    run.update(|tours, cx| tours.start(&PICK, cx));
    run.click(180.);
    assert_eq!(*run.events.borrow(), [TourEvent::Finished("pick")], "the third row");
    run.update(|tours, cx| tours.start(&PICK, cx));
    press(&mut run.cx, run.window, "down enter");
    assert_eq!(run.events.borrow().len(), 2, "an arrow within the target keeps the focus there");
}

#[test]
fn a_step_looks_as_it_says_else_as_its_tour_says_else_as_the_theme_says() {
    let tour = Look::NONE.ring(false).pad(3.);
    let step = Look::NONE.ring(true);
    let shown = step.shown(tour, false);
    assert_eq!((shown.ring, shown.pad), (true, 3.));
    let shown = Look::NONE.shown(tour, true);
    assert_eq!((shown.ring, shown.pad), (false, 3.));
    let shown = Look::NONE.shown(Look::NONE, true);
    assert_eq!((shown.ring, shown.pad), (true, PAD));
    assert!(!Look::NONE.shown(Look::NONE, false).ring);
}

#[test]
fn a_press_steps_next_presses_the_target_as_the_user_would_and_moves_on() {
    let mut run = Run::new(Rc::new(Cell::new(true)), Rc::default());
    run.update(|tours, cx| tours.start(&NEXT, cx));
    // From the target, Tab reaches the tip's button: End tour, then Next.
    press(&mut run.cx, run.window, "tab tab enter");
    assert_eq!(run.presses.get(), [1, 0], "the target took the press");
    run.frames(2);
    run.click(60.);
    assert_eq!(run.presses.get(), [1, 1], "and the tour moved on: a wait blocks nothing");
}

#[test]
fn a_press_step_blocks_the_apps_shortcuts_until_the_tour_ends() {
    let mut run = Run::new(Rc::default(), Rc::default());
    run.cx.update(|cx| cx.bind_keys([KeyBinding::new("cmd-k", Shortcut, None)]));
    let before = SHORTCUTS.load(Ordering::SeqCst);
    run.update(|tours, cx| tours.start(&TOUR, cx));
    press(&mut run.cx, run.window, "cmd-k");
    assert_eq!(SHORTCUTS.load(Ordering::SeqCst), before, "a press step blocks a shortcut");
    press(&mut run.cx, run.window, "escape cmd-k");
    assert_eq!(SHORTCUTS.load(Ordering::SeqCst), before + 1, "an ended tour blocks nothing");
}
