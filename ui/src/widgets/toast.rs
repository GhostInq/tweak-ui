//! Toasts: notes that come to a corner and go by themselves. The lifecycle (timers that wait while the pointer or the
//! focus is on the stack, the exit) and the stack's layout and motion are gpui-base's `ToastManager` and `ToastStack`;
//! the card, the host and what motion is allowed are the kit's. The host is made once where the window is composed and
//! mounted once at its root, as `Dialogs` is.

use std::{
    collections::HashMap,
    rc::Rc,
    time::{Duration, Instant},
};

use gpui_kit::{
    Anchor, App, AppContext, Context, Div, Entity, FocusHandle, IntoElement, ParentElement, Render, RenderOnce, SharedString, Styled, Task,
    WeakEntity, WeakFocusHandle, Window, anchored,
    base::{Toast as Root, ToastManager, ToastMotion, ToastOptions, ToastStack, ToastStackState, ToastTransitionStatus},
    deferred, div, point,
    prelude::*,
    px,
};

use crate::{
    Role, Text,
    motion::{full, present},
    tokens,
    widgets::{
        Callback, Press, Size, Variant, button,
        button::{glyph, icon, icon_button},
        hosts, pop, text,
    },
};

/// Over the dialogs (10), under a popup (100).
const PRIORITY: usize = 12;
const WIDTH: f32 = 340.;
const MARGIN: f32 = 16.;
/// How many show at once; the older ones are hidden, and still run out their time.
const SHOWN: usize = 5;
/// A line's height over its text's size.
const LEADING: f32 = 1.4;
/// The glyph before the text and the one on the close button, and the button's side.
const GLYPH: f32 = 18.;
const CLOSE: f32 = 32.;
const TIMEOUT: Duration = Duration::from_secs(5);

/// What to say: a title, a description or both. One alone stands in the middle, in up to two lines; both stack, a line
/// each. A glyph before it, in its tone; one thing to do about it. Every toast is as tall as the others.
#[derive(Clone)]
pub struct Toast {
    title: Option<SharedString>,
    description: Option<SharedString>,
    glyph: Option<&'static str>,
    role: Role,
    timeout: Option<Duration>,
    action: Option<(SharedString, Callback)>,
}

/// A toast with a title; `.description(..)` adds a line under it.
pub fn toast(title: impl Into<SharedString>) -> Toast {
    Toast { title: Some(title.into()), description: None, ..note("") }
}

/// A toast of a description alone.
pub fn note(description: impl Into<SharedString>) -> Toast {
    Toast { title: None, description: Some(description.into()), glyph: None, role: Role::Neutral, timeout: Some(TIMEOUT), action: None }
}

impl Toast {
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// An svg of the app's assets before the text, in place of its tone's.
    pub fn icon(mut self, path: &'static str) -> Self {
        self.glyph = Some(path);
        self
    }

    /// Its tone: its glyph's color, and a stock glyph for success, warning, danger and info.
    pub fn role(mut self, role: Role) -> Self {
        self.role = role;
        self
    }

    /// How long it stays, while the pointer and the focus are away; five seconds by default.
    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = Some(timeout);
        self
    }

    /// It stays until it is dismissed.
    pub fn sticky(mut self) -> Self {
        self.timeout = None;
        self
    }

    /// A button on it: `act` runs, and the toast goes.
    pub fn action(mut self, label: impl Into<SharedString>, act: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.action = Some((label.into(), Rc::new(act)));
        self
    }

    /// An empty text is none; two texts take a line each, so their line breaks are spaces.
    fn settled(mut self) -> Self {
        self.title = self.title.filter(|text| !text.is_empty());
        self.description = self.description.filter(|text| !text.is_empty());
        if let (Some(title), Some(description)) = (&mut self.title, &mut self.description) {
            for text in [title, description] {
                if text.contains('\n') {
                    *text = text.lines().collect::<Vec<_>>().join(" ").into();
                }
            }
        }
        self
    }
}

/// A shown toast's, to take it away before its time.
#[derive(Clone)]
pub struct ToastHandle {
    host: WeakEntity<Host>,
    id: u64,
}

impl ToastHandle {
    /// Dismissing one that has gone does nothing.
    pub fn dismiss(&self, cx: &mut App) {
        if let Some(host) = self.host.upgrade() {
            host.update(cx, |host, cx| host.dismiss(self.id, cx));
        }
    }
}

/// Where the stack stands in the window: a corner, or the middle of the top or the bottom edge.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Spot {
    TopLeft,
    TopCenter,
    TopRight,
    BottomLeft,
    BottomCenter,
    #[default]
    BottomRight,
}

impl Spot {
    fn anchor(self) -> Anchor {
        match self {
            Self::TopLeft => Anchor::TopLeft,
            Self::TopCenter => Anchor::TopCenter,
            Self::TopRight => Anchor::TopRight,
            Self::BottomLeft => Anchor::BottomLeft,
            Self::BottomCenter => Anchor::BottomCenter,
            Self::BottomRight => Anchor::BottomRight,
        }
    }

    fn at_bottom(self) -> bool {
        matches!(self, Self::BottomLeft | Self::BottomCenter | Self::BottomRight)
    }
}

/// The window's toasts.
#[derive(Clone, IntoElement)]
pub struct Toasts {
    host: Entity<Host>,
}

impl Toasts {
    pub fn new(window: &Window, cx: &mut App) -> Self {
        let host = cx.new(|cx| Host {
            manager: ToastManager::new(motion(cx)),
            snaps: !full(cx),
            clock: cx.background_executor().now(),
            left: HashMap::new(),
            wake: None,
            held: false,
            focused: false,
            back: None,
            state: ToastStackState::default(),
            fresh: true,
            focus: cx.focus_handle(),
            next: 0,
            spot: Spot::default(),
        });
        hosts::register(window.window_handle().window_id(), &host, "Toasts", cx);
        Self { host }
    }

    /// The window's, for a place that was not handed it.
    pub fn of(window: &Window, cx: &App) -> Option<Self> {
        hosts::of(window, cx).map(|host| Self { host })
    }

    /// Moves the stack, those on it too; the bottom right is where it starts.
    pub fn place(&self, spot: Spot, cx: &mut App) {
        self.host.update(cx, |host, cx| {
            host.spot = spot;
            cx.notify();
        });
    }

    /// Shows `toast` over the others, at its spot.
    pub fn push(&self, toast: Toast, cx: &mut App) -> ToastHandle {
        let id = self.host.update(cx, |host, cx| host.push(toast, cx));
        ToastHandle { host: self.host.downgrade(), id }
    }

    /// How many are mounted, those that are leaving included.
    #[cfg(test)]
    pub(super) fn mounted(&self, cx: &App) -> usize {
        self.host.read(cx).manager.len()
    }
}

impl RenderOnce for Toasts {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.host
    }
}

/// What the theme's motion allows: gpui-base's timing at full, a stack that snaps when it is not.
fn motion(cx: &App) -> ToastMotion {
    match full(cx) {
        true => ToastMotion::sonner(),
        false => ToastMotion { duration: Duration::ZERO, exit_duration: Duration::ZERO, ..ToastMotion::sonner() },
    }
}

struct Host {
    manager: ToastManager<u64, Toast>,
    /// The timing the manager was made with: it takes a new one while it holds nothing.
    snaps: bool,
    /// What the manager's clock was told last, and the time each present toast has left on it: the manager keeps its
    /// timers to itself, so they are kept in step here to know when the next one runs out.
    clock: Instant,
    left: HashMap<u64, Duration>,
    /// The frame that comes when the next timer runs out, and when.
    wake: Option<(Instant, Task<()>)>,
    /// Whether the pointer or the focus held the stack at the last frame, and whether the focus was in it: the stack
    /// writes its own flags as it draws, after the host has read them.
    held: bool,
    focused: bool,
    /// Where the focus was before it came into the stack: it goes back there when a press in the stack takes a toast away.
    back: Option<WeakFocusHandle>,
    state: ToastStackState,
    /// `state` has no hover/expansion from an earlier stack, avoiding default reallocations when empty.
    fresh: bool,
    focus: FocusHandle,
    next: u64,
    spot: Spot,
}

impl Host {
    fn push(&mut self, toast: Toast, cx: &mut Context<Self>) -> u64 {
        let id = self.next;
        self.next += 1;
        let snaps = !full(cx);
        if self.manager.is_empty() && self.snaps != snaps {
            (self.manager, self.snaps) = (ToastManager::new(motion(cx)), snaps);
        }
        let options = ToastOptions { timeout: toast.timeout };
        self.manager.push(id, toast.settled(), options, cx.background_executor().now());
        cx.notify();
        id
    }

    fn dismiss(&mut self, id: u64, cx: &mut Context<Self>) {
        if self.manager.dismiss(&id, cx.background_executor().now()) {
            cx.notify();
        }
    }

    /// The manager's clock to `now`, and `left` with it: its timers run only while a toast is present and nothing holds it.
    /// The time since the last frame ran under the hold of that frame, as no frame comes while the stack is held.
    fn advance(&mut self, now: Instant) {
        let (elapsed, paused) = (now.saturating_duration_since(std::mem::replace(&mut self.clock, now)), self.held);
        if !paused {
            for left in self.left.values_mut() {
                *left = left.saturating_sub(elapsed);
            }
        }
        let advanced = self.manager.advance(now, paused);
        let gone = advanced.ending.iter().chain(advanced.removed.iter().map(|(id, _)| id));
        for id in gone {
            self.left.remove(id);
        }
        for id in advanced.presented {
            if let Some(timeout) = self.manager.get(&id).and_then(|toast| toast.timeout) {
                self.left.insert(id, timeout);
            }
        }
    }

    /// Wakes the host when the first running timer ends, none while the stack is held: letting go of it repaints.
    fn wake_at(&mut self, now: Instant, cx: &mut Context<Self>) {
        let next = (!self.held)
            .then(|| {
                let present = self.manager.iter().filter(|(_, _, status)| *status == ToastTransitionStatus::Present);
                present.filter_map(|(id, _, _)| self.left.get(id)).min().copied()
            })
            .flatten();
        let Some(left) = next else {
            self.wake = None;
            return;
        };
        let due = now + left;
        if self.wake.as_ref().is_none_or(|(at, _)| *at != due) {
            let task = cx.spawn(async move |host, cx| {
                cx.background_executor().timer(left).await;
                host.update(cx, |_, cx| cx.notify()).ok();
            });
            self.wake = Some((due, task));
        }
    }

    /// `dismiss` for a press on the toast: the focus it had leaves with it. Whether this press took it away: a second one
    /// on a toast that is leaving does not.
    fn dismiss_pressed(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let first = self.manager.dismiss(&id, cx.background_executor().now());
        if first {
            cx.notify();
        }
        if let Some(back) = self.back.as_ref().and_then(WeakFocusHandle::upgrade) {
            back.focus(window, cx);
        }
        first
    }
}

impl Render for Host {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let focused = self.focus.contains_focused(window, cx);
        if !focused {
            self.back = window.focused(cx).map(|focus| focus.downgrade());
        }
        let now = cx.background_executor().now();
        self.advance(now);
        if self.manager.is_empty() {
            if !std::mem::replace(&mut self.fresh, true) {
                // The pointer that was on the last stack is not on the next.
                (self.state, self.held, self.focused) = (ToastStackState::default(), false, false);
                self.wake = None;
            }
            return div().into_any_element();
        }
        self.fresh = false;
        // The stack takes the focus in its draw: a frame more reads it, or a toast left held would never time out.
        if focused != std::mem::replace(&mut self.focused, focused) {
            window.request_animation_frame();
        }
        self.held = focused || self.state.is_expanded();
        // Enters and exits run on the clock, a frame at a time; the stack's springs ask for their own frames, and a timer
        // that runs out for a toast at rest wakes the host once.
        if self.manager.iter().any(|(_, _, status)| status != ToastTransitionStatus::Present) {
            window.request_animation_frame();
        }
        self.wake_at(now, cx);
        let mut stack =
            ToastStack::new("toasts", self.state.clone()).placement(self.spot.anchor()).motion(motion(cx)).focus_handle(self.focus.clone());
        for (&id, toast, status) in self.manager.visible(SHOWN) {
            let ending = status == ToastTransitionStatus::Ending;
            let shown = present((("toast", id), "shown"), !ending, window, cx).progress;
            let card = card(id, toast, status, shown, cx);
            stack = stack.item(("toast", id), card);
        }
        // A box of the window's size, the stack at its spot: nothing in it takes a press the page could have.
        let viewport = window.viewport_size();
        let corner = div().w(viewport.width).h(viewport.height).p(px(MARGIN)).flex().map(|corner| match self.spot {
            Spot::TopLeft | Spot::BottomLeft => corner.justify_start(),
            Spot::TopCenter | Spot::BottomCenter => corner.justify_center(),
            Spot::TopRight | Spot::BottomRight => corner.justify_end(),
        });
        let corner = match self.spot.at_bottom() {
            true => corner.items_end(),
            false => corner.items_start(),
        }
        .child(div().w(px(WIDTH)).child(stack));
        deferred(anchored().position(point(px(0.), px(0.))).child(corner)).with_priority(PRIORITY).into_any_element()
    }
}

fn card(id: u64, toast: &Toast, status: ToastTransitionStatus, shown: f32, cx: &mut Context<Host>) -> impl IntoElement + use<> {
    let t = tokens(cx);
    let c = t.color;
    let (name, hint) = (t.character.of_text(Text::Name).size, t.character.of_text(Text::Hint).size);
    let line = t.text(name.max(hint)) * LEADING;
    let gap = t.u(0.5);
    let both = toast.title.is_some() && toast.description.is_some();
    let fit = |words: Div| match both {
        true => words.h(line).truncate(),
        false => words.max_h(line * 2.).line_clamp(2).text_ellipsis(),
    };
    let words = div()
        .flex_1()
        .min_w_0()
        .h(line * 2. + gap)
        .flex()
        .flex_col()
        .justify_center()
        .gap(gap)
        .children(toast.title.clone().map(|title| fit(text(Text::Name, title, cx).line_height(line).text_color(c.text_1))))
        .children(toast.description.clone().map(|description| {
            fit(text(Text::Hint, description, cx).line_height(line).text_color(if both { c.text_2 } else { c.text_1 }))
        }));
    let ink = if toast.role == Role::Neutral { c.text_2 } else { c.tone(toast.role).ink };
    let before = toast.glyph.or_else(|| stock(toast.role)).map(|path| icon(path, GLYPH, ink));
    let act = toast.action.clone().map(|(label, act)| {
        button(("toast-act", id), label, Variant::Ghost, Role::Neutral, Size::Sm, cx).on_press(cx.listener(move |host, _, window, cx| {
            // After the toast has gone and the focus is back: an action may push a toast or open a dialog.
            if host.dismiss_pressed(id, window, cx) {
                let act = act.clone();
                window.defer(cx, move |window, cx| act(window, cx));
            }
        }))
    });
    let close = icon_button(("toast-close", id), "Dismiss", icon(glyph::X, GLYPH, c.text_3), CLOSE, cx).on_press(cx.listener(
        move |host, _, window, cx| {
            host.dismiss_pressed(id, window, cx);
        },
    ));
    // The card takes the pointer: no hover or press reaches what lies under it.
    let body = pop(cx)
        .occlude()
        .py(t.u(3.))
        .pl(t.u(3.))
        .pr(t.u(2.))
        .flex()
        .items_center()
        .gap(t.u(2.5))
        .opacity(shown)
        .children(before)
        .child(words)
        .children(act)
        .child(close);
    Root::new(("toast-root", id)).transition_status(status).child(body)
}

fn stock(role: Role) -> Option<&'static str> {
    match role {
        Role::Success => Some(glyph::CIRCLE_CHECK),
        Role::Warning => Some(glyph::TRIANGLE_ALERT),
        Role::Danger => Some(glyph::CIRCLE_X),
        Role::Info => Some(glyph::INFO),
        Role::Neutral | Role::Accent => None,
    }
}

#[cfg(test)]
mod tests;
