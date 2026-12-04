//! The runner: the window dimmed but its target, a tip by it, the keys and the focus while a step blocks.

use std::{cell::RefCell, rc::Rc, time::Duration};

use gpui_kit::{
    Anchor as Corner, AnyWindowHandle, App, Bounds, Context, Corners, Deferred, Div, Entity, EventEmitter, FocusHandle, IntoElement,
    KeyUpEvent, Keystroke, Pixels, PlatformInput, Point, Render, SharedString, Stateful, StyleRefinement, Subscription, Task, Window,
    anchored, black, canvas, deferred, div, fill, point, prelude::*, px,
};

use super::{Does, Fact, Route, Side, Signal, Tour};
use crate::{
    Radius, Role, Text, tokens,
    widgets::{Callback, Press, Size, Target, Variant, button, eyebrow, hint, pop, pop_toward, sync_anchor, target, text},
};

/// What a runner asks its app.
pub trait Guide {
    fn holds(&self, fact: Fact, cx: &App) -> bool;
    /// Takes the user to `route`.
    fn go(&self, route: Route, window: &mut Window, cx: &mut App);
    fn says(&self, text: Says, cx: &App) -> SharedString;
}

/// A text the runner shows: a tour's `tour-{id}-title` and `tour-{id}-{step}`, then its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Says {
    Title(&'static str),
    Step(&'static str, &'static str),
    Next,
    Done,
    Back,
    /// Goes on past a step whose target is not on screen.
    Skip,
    Exit,
    Missing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TourEvent {
    Finished(&'static str),
    Exited(&'static str),
}

/// How long a missing target is waited for before the tip says so.
const PATIENCE: Duration = Duration::from_secs(2);
/// The width of the ring, as `border_2`.
const RING: Pixels = px(2.);
/// In `deferred`'s order: over gpui-base's popups (100), under its tooltips (200).
const TOUR: usize = 150;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Button {
    Back,
    Next,
    Skip,
    Exit,
}

pub struct Tours {
    guide: Rc<dyn Guide>,
    window: AnyWindowHandle,
    target: Rc<RefCell<Target>>,
    run: Option<Run>,
    /// Steps entered so far: a press or a timer of an earlier step finds another count.
    entered: u64,
    /// The tip's, by `Button`.
    buttons: [FocusHandle; 4],
}

struct Run {
    tour: &'static Tour,
    at: usize,
    /// The steps passed, for Back.
    trail: Vec<usize>,
    /// The target did not show in time: the tip centers.
    lost: bool,
    /// The step's focus is still to give: a press's to its target, a show's to Next.
    focus: bool,
    restore: Option<FocusHandle>,
    _keys: Subscription,
    /// A target's wait: a wait step has none.
    _patience: Option<Task<()>>,
}

impl EventEmitter<TourEvent> for Tours {}

impl Tours {
    pub fn new(guide: impl Guide + 'static, window: &mut Window, cx: &mut Context<Self>) -> Self {
        // Tab stops: a wait's banner is reached as any control.
        let buttons = [(); 4].map(|_| cx.focus_handle().tab_stop(true));
        Self { guide: Rc::new(guide), window: window.window_handle(), target: target(window, cx), run: None, entered: 0, buttons }
    }

    /// The runner over the window, over what the page and its dialogs (10 and over) have: a pop's list in a dialog is in
    /// the dialog's own stack, under this; under gpui-base's tooltips (200). Cached, so no tour costs nothing.
    pub fn layer(this: &Entity<Self>) -> Deferred {
        deferred(this.clone().cached(StyleRefinement::default().absolute().top_0().left_0().size_full())).with_priority(TOUR)
    }

    pub fn start(&mut self, tour: &'static Tour, cx: &mut Context<Self>) {
        self.later(cx, move |tours, window, cx| tours.begin(tour, window, cx));
    }

    /// A tour is under way: the app's own shortcuts would open what the tour covers.
    pub fn is_running(&self) -> bool {
        self.run.is_some()
    }

    /// Ends the tour under way as its End tour does: the app took the user where it cannot follow. A focus the app moved
    /// out of the tour stays where the app put it.
    pub fn exit(&mut self, cx: &mut Context<Self>) {
        self.later(cx, |tours, window, cx| {
            let ours = {
                let target = tours.target.borrow();
                target.focused(window, cx) || target.tip.iter().any(|focus| focus.contains_focused(window, cx))
            };
            if let Some(run) = tours.run.as_mut().filter(|_| !ours && window.focused(cx).is_some()) {
                run.restore = None;
            }
            tours.end(TourEvent::Exited, window, cx);
        });
    }

    /// The app reports `signal`: a step waiting for it is done.
    pub fn signal(&mut self, signal: Signal, cx: &mut Context<Self>) {
        self.later(cx, move |tours, window, cx| {
            if tours.run.as_ref().is_some_and(|run| run.tour.steps[run.at].does == Does::Wait(signal)) {
                tours.next(window, cx);
            }
        });
    }

    /// `f` once the update that asked is done: the guide may read who asked.
    fn later(&self, cx: &mut Context<Self>, f: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static) {
        let (window, this) = (self.window, cx.weak_entity());
        App::defer(cx, move |cx| {
            window.update(cx, |_, window, cx| this.update(cx, |tours, cx| f(tours, window, cx))).ok();
        });
    }

    fn begin(&mut self, tour: &'static Tour, window: &mut Window, cx: &mut Context<Self>) {
        self.end(TourEvent::Exited, window, cx);
        self.guide.go(tour.start, window, cx);
        // Where the route left it: the way there may remove what held it.
        let restore = window.focused(cx);
        let (this, handle) = (cx.weak_entity(), window.window_handle());
        // Before any dispatch: the target's own keys would take Escape and Tab.
        let keys = cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle() == handle {
                this.update(cx, |tours, cx| tours.key(&event.keystroke, window, cx)).ok();
            }
        });
        self.run = Some(Run { tour, at: 0, trail: Vec::new(), lost: false, focus: false, restore, _keys: keys, _patience: None });
        self.forward(0, window, cx);
    }

    /// The first step from `from` whose state is not there yet; past the last, the tour is done.
    fn forward(&mut self, from: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(run) = &self.run else { return };
        let steps = run.tour.steps;
        match (from..steps.len()).find(|&at| !steps[at].skip_if.is_some_and(|fact| self.guide.holds(fact, cx))) {
            Some(at) => self.enter(at, window, cx),
            None => self.end(TourEvent::Finished, window, cx),
        }
    }

    fn enter(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(run) = &mut self.run else { return };
        let step = run.tour.steps[at];
        (run.at, run.lost, run.focus) = (at, false, true);
        self.entered += 1;
        let entered = self.entered;
        let anchor = match step.does {
            Does::Show(anchor) | Does::Press(anchor) => Some(anchor),
            Does::Wait(_) => None,
        };
        run._patience = anchor.map(|_| {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(PATIENCE).await;
                this.update(cx, |tours, cx| {
                    if let Some(run) = tours.run.as_mut().filter(|_| tours.entered == entered) {
                        run.lost = true;
                        // Avoid redrawing every view when the target is already visible on screen.
                        if tours.target.borrow().drawn.is_none() {
                            cx.notify();
                        }
                    }
                })
                .ok();
            })
        });
        let this = cx.weak_entity();
        let pressed = matches!(step.does, Does::Press(_)).then(|| -> Callback {
            Rc::new(move |window, cx| {
                this.update(cx, |tours, cx| {
                    if tours.entered == entered {
                        tours.next(window, cx);
                    }
                })
                .ok();
            })
        });
        let tip = self.buttons.to_vec();
        self.target.replace(Target { anchor, reveal: true, pressed, blocks: anchor.is_some(), tip, ..Target::default() });
        sync_anchor(cx);
        window.cache_views(anchor.is_none());
        window.hold_outside(anchor.is_some());
        if let Some(route) = step.at {
            self.guide.go(route, window, cx);
        }
        cx.notify();
    }

    fn next(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(run) = &mut self.run else { return };
        run.trail.push(run.at);
        let from = run.at + 1;
        self.forward(from, window, cx);
    }

    fn pressing(&self) -> bool {
        self.run.as_ref().is_some_and(|run| matches!(run.tour.steps[run.at].does, Does::Press(_)))
    }

    /// A press step's Next: Enter on the target, as the user's own press, so its action happens and the step moves on by
    /// that press; if nothing counted it, on anyway.
    fn act(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (entry, entered, this) = (self.target.borrow().entry().cloned(), self.entered, cx.weak_entity());
        // The target's press asks this runner to go on: not while this update holds it.
        window.defer(cx, move |window, cx| {
            // A second click queued before this ran finds the step gone.
            if this.update(cx, |tours, _| tours.entered != entered).unwrap_or(true) {
                return;
            }
            if let (Some(entry), Ok(enter)) = (entry, Keystroke::parse("enter")) {
                entry.focus(window, cx);
                window.dispatch_keystroke(enter.clone(), cx);
                window.dispatch_event(PlatformInput::KeyUp(KeyUpEvent { keystroke: enter }), cx);
            }
            this.update(cx, |tours, cx| {
                if tours.entered == entered {
                    tours.next(window, cx);
                }
            })
            .ok();
        });
    }

    fn back(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(at) = self.run.as_mut().and_then(|run| run.trail.pop()) {
            self.enter(at, window, cx);
        }
    }

    fn end(&mut self, ended: fn(&'static str) -> TourEvent, window: &mut Window, cx: &mut Context<Self>) {
        let Some(run) = self.run.take() else { return };
        self.target.replace(Target::default());
        sync_anchor(cx);
        window.cache_views(true);
        window.hold_outside(false);
        if let Some(focus) = run.restore {
            focus.focus(window, cx);
        }
        cx.emit(ended(run.tour.id));
        cx.notify();
    }

    /// Escape exits; Tab cycles the target and the tip's buttons, as a dialog's; another key leaves the focus in them,
    /// and a shortcut is the app's, which the step blocks.
    fn key(&mut self, keystroke: &Keystroke, window: &mut Window, cx: &mut Context<Self>) {
        let Some(run) = &self.run else { return };
        let modifiers = keystroke.modifiers;
        if matches!(run.tour.steps[run.at].does, Does::Wait(_)) {
            return;
        }
        match keystroke.key.as_str() {
            _ if modifiers.control || modifiers.alt || modifiers.platform => {}
            "escape" => self.end(TourEvent::Exited, window, cx),
            "tab" => {
                let (stops, at) = self.stops(window, cx);
                let Some(last) = stops.len().checked_sub(1) else { return };
                let to = match (at, modifiers.shift) {
                    (Some(at), false) if at < last => at + 1,
                    (Some(at), true) if at > 0 => at - 1,
                    (_, false) => 0,
                    (_, true) => last,
                };
                stops[to].focus(window, cx);
            }
            _ => {
                // An arrow in a list moves the focus to a row the step does not want: back to the first stop.
                cx.defer_in(window, |tours, window, cx| {
                    if let (stops, None) = tours.stops(window, cx)
                        && let Some(first) = stops.first()
                    {
                        first.focus(window, cx);
                    }
                });
                return;
            }
        }
        cx.stop_propagation();
    }

    /// What a blocking step's keys reach, a press's target then the tip's buttons, and which has the focus.
    fn stops(&self, window: &Window, cx: &App) -> (Vec<FocusHandle>, Option<usize>) {
        let pressing = self.run.as_ref().is_some_and(|run| matches!(run.tour.steps[run.at].does, Does::Press(_)));
        let target = self.target.borrow();
        let entry = target.entry().filter(|_| pressing).cloned();
        let inside = entry.is_some() && target.focused(window, cx);
        let stops: Vec<_> = entry.into_iter().chain(self.shown().iter().map(|&which| self.buttons[which as usize].clone())).collect();
        let at = if inside { Some(0) } else { stops.iter().position(|stop| stop.contains_focused(window, cx)) };
        (stops, at)
    }

    /// The tip's buttons; none while it waits for its target.
    fn shown(&self) -> &'static [Button] {
        use Button::*;
        let Some(run) = &self.run else { return &[] };
        let found = self.target.borrow().drawn.is_some();
        let back = run.trail.last().is_some_and(|&at| matches!(run.tour.steps[at].does, Does::Show(_)));
        match run.tour.steps[run.at].does {
            Does::Wait(_) => &[Exit],
            Does::Show(_) if found && back => &[Back, Exit, Next],
            Does::Show(_) if found => &[Exit, Next],
            Does::Press(_) if found && run.tour.steps[run.at].next => &[Exit, Next],
            Does::Press(_) if found => &[Exit],
            _ if run.lost => &[Skip, Exit],
            _ => &[],
        }
    }

    fn button(&self, which: Button, last: bool, cx: &Context<Self>) -> Stateful<Div> {
        let (says, variant, role) = match which {
            Button::Next => (if last { Says::Done } else { Says::Next }, Variant::Solid, Role::Accent),
            Button::Back => (Says::Back, Variant::Ghost, Role::Neutral),
            Button::Skip => (Says::Skip, Variant::Outline, Role::Neutral),
            Button::Exit => (Says::Exit, Variant::Ghost, Role::Neutral),
        };
        let entered = self.entered;
        button(("tour", which as usize), self.guide.says(says, cx), variant, role, Size::Sm, cx)
            .track_focus(&self.buttons[which as usize])
            // A second click queued before the next frame would act on the step after.
            .on_activate(cx.listener(move |tours, _, window, cx| match which {
                _ if tours.entered != entered => {}
                Button::Back => tours.back(window, cx),
                Button::Next if tours.pressing() => tours.act(window, cx),
                Button::Next | Button::Skip => tours.next(window, cx),
                Button::Exit => tours.end(TourEvent::Exited, window, cx),
            }))
    }
}

impl Render for Tours {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let layer = div().absolute().top_0().left_0().size_full();
        let Some(run) = &mut self.run else { return layer };
        let (tour, lost) = (run.tour, run.lost);
        let step = tour.steps[run.at];
        let last = run.at + 1 == tour.steps.len();
        let hole = {
            let mut target = self.target.borrow_mut();
            target.drawn = target.found.take();
            let focus = match step.does {
                Does::Press(_) => target.entry().cloned(),
                Does::Show(_) => Some(self.buttons[Button::Next as usize].clone()),
                Does::Wait(_) => None,
            };
            if let Some(focus) = focus.filter(|_| run.focus && target.drawn.is_some()) {
                run.focus = false;
                window.defer(cx, move |window, cx| focus.focus(window, cx));
            }
            target.drawn
        };
        let t = tokens(cx);
        let says = |text| self.guide.says(text, cx);
        let buttons = div().flex().justify_end().gap(t.u(2.)).children(self.shown().iter().map(|&which| self.button(which, last, cx)));
        if matches!(step.does, Does::Wait(_)) {
            let banner = pop(cx)
                .id("tour-banner")
                .occlude()
                .flex()
                .items_center()
                .gap(t.u(4.))
                .pl(t.u(4.))
                .pr(t.u(2.))
                .py(t.u(2.))
                .child(text(Text::Body, says(Says::Step(tour.id, step.id)), cx).text_color(t.color.text_1))
                .child(buttons);
            return layer.child(div().absolute().left_0().right_0().bottom(px(56.)).flex().justify_center().child(banner));
        }
        let screen = Bounds::new(Point::default(), window.viewport_size());
        let look = step.look.shown(tour.look, t.character.tour_ring);
        let pad = t.u(look.pad);
        let (target, hole) = (hole, hole.map(|hole| hole.dilate(pad).intersect(&screen)));
        let radius = t.radius(Radius::Lg) + pad;
        let dim = black().opacity(0.55);
        let veil = canvas(
            |_, _, _| {},
            move |bounds, (), window, _| match hole {
                Some(hole) => window.paint_spotlight(hole, Corners::all(radius), dim, px(8.)),
                None => window.paint_quad(fill(bounds, dim)),
            },
        )
        .absolute()
        .size_full();
        // A press reaches only its target, not a neighbor under the hole's margin; a show reaches none.
        let walls = match (step.does, target) {
            (Does::Press(_), Some(h)) => vec![
                Bounds::from_corners(screen.origin, point(screen.right(), h.top())),
                Bounds::from_corners(point(screen.left(), h.bottom()), screen.bottom_right()),
                Bounds::from_corners(point(screen.left(), h.top()), h.bottom_left()),
                Bounds::from_corners(h.top_right(), point(screen.right(), h.bottom())),
            ],
            _ => vec![screen],
        };
        let walls = walls
            .into_iter()
            .map(|wall| div().absolute().left(wall.left()).top(wall.top()).w(wall.size.width).h(wall.size.height).occlude());
        let ring = hole.filter(|_| look.ring).map(|h| {
            let ring = div().absolute().left(h.left()).top(h.top()).w(h.size.width).h(h.size.height);
            ring.rounded(radius).border_2().border_color(t.color.accent.base)
        });
        let (tip, gap) = match hole {
            // The ring lies inside the hole: the tip stops short of it.
            Some(hole) => pop_toward(hole, cx),
            None => (pop(cx), px(0.)),
        };
        let gap = if look.ring { gap + RING } else { gap };
        let tip = tip
            .id("tour-tip")
            .occlude()
            .w(px(300.))
            .p(t.u(4.))
            .flex()
            .flex_col()
            .gap(t.u(3.))
            .child(eyebrow(says(Says::Title(tour.id)), cx))
            .child(text(Text::Body, says(Says::Step(tour.id, step.id)), cx).text_color(t.color.text_1))
            .when(lost && hole.is_none(), |tip| tip.child(hint(says(Says::Missing), cx)))
            .child(buttons);
        let tip = match hole {
            Some(hole) => {
                let (corner, side, offset) = match step.side {
                    Side::Bottom => (Corner::BottomLeft, Corner::TopLeft, point(px(0.), gap)),
                    Side::Top => (Corner::TopLeft, Corner::BottomLeft, point(px(0.), -gap)),
                    Side::Right => (Corner::TopRight, Corner::TopLeft, point(gap, px(0.))),
                    Side::Left => (Corner::TopLeft, Corner::TopRight, point(-gap, px(0.))),
                };
                Some(
                    anchored()
                        .attach(hole, corner)
                        .anchor(side)
                        .offset(offset)
                        .snap_to_window_with_margin(px(8.))
                        .child(tip)
                        .into_any_element(),
                )
            }
            None if lost => Some(div().absolute().size_full().flex().items_center().justify_center().child(tip).into_any_element()),
            None => None,
        };
        layer.child(veil).children(walls).children(ring).children(tip)
    }
}
