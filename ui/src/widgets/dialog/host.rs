//! The stack of dialogs: commands in, gpui-base's dialog for the top one, inert cards for the rest. Nothing here lays out
//! by the stack's depth: a card is its own size, and the depth moves what is painted (a lift, an opacity).

use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, AppContext, ClickEvent, Context, Entity, FocusHandle, Hsla, InteractiveElement, IntoElement, ParentElement, Render,
    RenderOnce, SharedString, Size, Styled, WeakEntity, Window, WindowId, anchored,
    base::{AlertDialog, Dialog as Base},
    deferred, div, hsla, point, px,
};

use crate::{
    Motion,
    motion::{fade_to, present, slide_to},
    tokens,
    widgets::{Callback, Dismiss, hosts},
};

/// How far a card above lifts the one under it, and how far a card rises as it enters.
const LIFT: f32 = 12.;
const RISE: f32 = 8.;
/// What a card keeps of its opacity for each one above it; past `BEHIND` it is not painted.
const COVERED: f32 = 0.6;
const BEHIND: f32 = 2.;
/// Under the cards, in `deferred`'s order: over the page, under gpui-base's dialog (10).
const SCRIM: usize = 8;
const INERT: usize = 9;

type Build = Rc<dyn Fn(&DialogHandle, &mut Window, &mut App) -> AnyElement>;
type Confirm = Rc<dyn Fn(&DialogHandle, &mut Window, &mut App)>;

/// What to open: a name for assistive tech, and the card, built each frame it is shown.
#[derive(Clone)]
pub struct Dialog {
    name: SharedString,
    alert: bool,
    persistent: bool,
    scrim: bool,
    top: bool,
    build: Build,
    closed: Option<Callback>,
    confirm: Option<Confirm>,
}

pub fn dialog<E: IntoElement>(
    name: impl Into<SharedString>,
    build: impl Fn(&DialogHandle, &mut Window, &mut App) -> E + 'static,
) -> Dialog {
    Dialog {
        name: name.into(),
        alert: false,
        persistent: false,
        scrim: true,
        top: false,
        build: Rc::new(move |handle, window, cx| build(handle, window, cx).into_any_element()),
        closed: None,
        confirm: None,
    }
}

impl Dialog {
    /// An alert dialog: its role says so, and a press on the scrim does not close it.
    pub fn alert(mut self) -> Self {
        self.alert = true;
        self
    }

    /// Neither Escape nor a press on the scrim closes it: only its own handle does, from a button in it.
    pub fn persistent(mut self) -> Self {
        self.persistent = true;
        self
    }

    /// A press on the scrim does not close it, so what was typed in it stays; Escape and its × still do.
    pub fn ignore_scrim(mut self) -> Self {
        self.scrim = false;
        self
    }

    /// Hangs from a fixed line near the top instead of the middle: a card whose height changes (tabs, a list that
    /// filters) grows downward and does not jump.
    pub fn at_top(mut self) -> Self {
        self.top = true;
        self
    }

    /// Enter while the card itself has the focus, as it has when the dialog opens: `confirm` runs. A control in the card
    /// that has the focus keeps its Enter, and `confirm` is the one to close the dialog if it should.
    pub fn on_confirm(mut self, confirm: impl Fn(&DialogHandle, &mut Window, &mut App) + 'static) -> Self {
        self.confirm = Some(Rc::new(confirm));
        self
    }

    /// Called once it has been closed, by whatever means.
    pub fn on_close(mut self, closed: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        self.closed = Some(Rc::new(closed));
        self
    }
}

/// An open dialog's, to close it from its card.
#[derive(Clone)]
pub struct DialogHandle {
    host: WeakEntity<Host>,
    id: u64,
}

impl DialogHandle {
    /// Whether it is open: a closing one is not.
    pub fn is_open(&self, cx: &App) -> bool {
        self.host.upgrade().is_some_and(|host| host.read(cx).stack.iter().any(|entry| entry.id == self.id && entry.open))
    }

    /// Closing a closed dialog does nothing.
    pub fn close(&self, window: &mut Window, cx: &mut App) {
        if let Some(host) = self.host.upgrade() {
            host.update(cx, |host, cx| host.close(self.id, window, cx));
        }
    }
}

struct Entry {
    id: u64,
    dialog: Dialog,
    /// Until its exit ends it stays, closed.
    open: bool,
    /// The card's: the focus goes in on open, and back to it when what is over it closes.
    focus: FocusHandle,
}

/// The window's dialogs, made once where the window is composed and mounted once at its root, over the page.
#[derive(Clone, IntoElement)]
pub struct Dialogs {
    host: Entity<Host>,
}

impl Dialogs {
    pub fn new(window: &Window, cx: &mut App) -> Self {
        let window_id = window.window_handle().window_id();
        let host = cx.new(|_| Host { stack: Vec::new(), next: 0, page: None, window: window_id });
        hosts::register(window_id, &host, "Dialogs", cx);
        Self { host }
    }

    /// The window's, for a place that was not handed it.
    pub fn of(window: &Window, cx: &App) -> Option<Self> {
        hosts::of(window, cx).map(|host| Self { host })
    }

    /// Opens `dialog` over the others: the focus goes into it, and comes back to where it was when it closes.
    pub fn open(&self, dialog: Dialog, window: &mut Window, cx: &mut App) -> DialogHandle {
        let id = self.host.update(cx, |host, cx| host.open(dialog, window, cx));
        DialogHandle { host: self.host.downgrade(), id }
    }

    /// Whether any is open: a closing one is not.
    pub fn any_open(&self, cx: &App) -> bool {
        self.host.read(cx).top().is_some()
    }

    /// Puts the focus back in the top card, if one is open: something that came up late took it.
    pub fn refocus(&self, window: &mut Window, cx: &mut App) {
        let host = self.host.read(cx);
        let focus = host.top().map(|at| host.stack[at].focus.clone());
        if let Some(focus) = focus {
            focus.focus(window, cx);
        }
    }

    /// How many are open, not counting those that are closing.
    #[cfg(test)]
    pub(super) fn open_count(&self, cx: &App) -> usize {
        self.host.read(cx).stack.iter().filter(|entry| entry.open).count()
    }

    /// How many are drawn, closing ones included.
    #[cfg(test)]
    pub(super) fn drawn_count(&self, cx: &App) -> usize {
        self.host.read(cx).stack.len()
    }
}

impl RenderOnce for Dialogs {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        self.host
    }
}

struct Host {
    /// In the order they opened.
    stack: Vec<Entry>,
    next: u64,
    /// What had the focus when the page last gave it up for a dialog: where it goes when none is open.
    page: Option<FocusHandle>,
    window: WindowId,
}

impl Host {
    /// The last open one: the one that has the input.
    fn top(&self) -> Option<usize> {
        self.stack.iter().rposition(|entry| entry.open)
    }

    fn open(&mut self, dialog: Dialog, window: &mut Window, cx: &mut Context<Self>) -> u64 {
        debug_assert_eq!(window.window_handle().window_id(), self.window, "a window's Dialogs is opened from that window");
        if self.top().is_none() {
            self.page = window.focused(cx);
        }
        let (id, focus) = (self.next, cx.focus_handle());
        self.next += 1;
        self.stack.push(Entry { id, dialog, open: true, focus: focus.clone() });
        focus.focus(window, cx);
        cx.notify();
        id
    }

    fn close(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        debug_assert_eq!(window.window_handle().window_id(), self.window, "a window's Dialogs is closed from that window");
        let was_top = self.top().is_some_and(|at| self.stack[at].id == id);
        let Some(entry) = self.stack.iter_mut().find(|entry| entry.id == id && entry.open) else { return };
        entry.open = false;
        let closed = entry.dialog.closed.clone();
        // The one under goes back to its card, not to a control in it: what a covered card drew is not kept.
        if was_top && let Some(back) = self.top().map(|at| self.stack[at].focus.clone()).or_else(|| self.page.take()) {
            back.focus(window, cx);
        }
        cx.notify();
        if let Some(closed) = closed {
            window.defer(cx, move |window, cx| closed(window, cx));
        }
    }
}

/// The line a card hung `at_top` starts at, in units, from the window's top edge.
const TOP: f32 = 24.;

/// A host laid out for its card: centered by default, from `top` down when the dialog hangs. gpui-base's host is
/// centered too, and takes this as its style.
fn placed<S: Styled>(host: S, top: Option<gpui_kit::Pixels>) -> S {
    match top {
        Some(top) => host.items_start().pt(top),
        None => host,
    }
}

/// `child` over the whole window, centered or from `top`, at `priority`: it paints after the page, and after the layers
/// under it.
fn layer(
    priority: usize,
    window: Size<gpui_kit::Pixels>,
    padding: gpui_kit::Pixels,
    top: Option<gpui_kit::Pixels>,
    child: impl IntoElement,
) -> AnyElement {
    let host = div().w(window.width).h(window.height).p(padding).flex().items_center().justify_center().child(child);
    deferred(anchored().position(point(px(0.), px(0.))).child(placed(host, top))).with_priority(priority).into_any_element()
}

/// What lies under a dialog: the page dimmed by black, as much as the mode asks. A caller's own modal takes it too.
pub fn dim(cx: &App) -> Hsla {
    hsla(0., 0., 0., if tokens(cx).dark { 0.55 } else { 0.35 })
}

impl Render for Host {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        let (level, padding, line) = (t.motion, t.u(6.), t.u(TOP));
        let viewport = window.viewport_size();
        let host = cx.entity();
        let top = self.top();
        let mut layers = Vec::new();

        let scrim = present("dialogs-scrim", top.is_some(), window, cx);
        if scrim.should_render() {
            layers.push(layer(SCRIM, viewport, px(0.), None, div().size_full().bg(dim(cx)).opacity(scrim.progress)));
        }

        let mut above = self.stack.iter().filter(|entry| entry.open).count();
        let mut gone = Vec::new();
        let mut cards = false;
        for (at, entry) in self.stack.iter().enumerate() {
            // What is over a card moves it back: a depth that is retargeted as dialogs open and close over it.
            above -= usize::from(entry.open);
            let key = entry.id as usize;
            let shown = present((key, "present"), entry.open, window, cx);
            if !shown.should_render() {
                gone.push(entry.id);
                continue;
            }
            let covered = above as f32;
            let (depth, veil) = (slide_to((key, "depth"), covered, window, cx), fade_to((key, "veil"), covered, window, cx));
            let (lift, rise, alpha) = match level {
                Motion::Full => {
                    (depth.min(BEHIND + 1.) * LIFT, (1. - shown.progress) * RISE, COVERED.powf(veil) * (BEHIND + 1. - veil).clamp(0., 1.))
                }
                _ => (0., 0., (1. - veil).clamp(0., 1.)),
            };
            let alpha = alpha * shown.progress;
            if alpha <= 0. && top != Some(at) {
                continue;
            }

            let handle = DialogHandle { host: host.downgrade(), id: entry.id };
            // Under the card's own namespace: what its builder keeps by key is its own, not another card's.
            let card = window.with_id(("dialog", key), |window| (entry.dialog.build)(&handle, window, cx));
            // Moved without being resized: a box that is lifted does not wrap its text again.
            let card = div()
                .id(("dialog", key))
                .track_focus(&entry.focus)
                // A press in the card is not one on the backdrop under it, as gpui-base's own popup keeps it.
                .occlude()
                .relative()
                .top(px(rise - lift))
                .opacity(alpha)
                .flex()
                .flex_col()
                .max_w_full()
                .max_h_full()
                .child(card);
            cards = true;

            let hung = entry.dialog.top.then_some(line);
            if top != Some(at) {
                layers.push(layer(INERT, viewport, padding, hung, card));
                continue;
            }
            let card = match entry.dialog.confirm.clone() {
                Some(confirm) => {
                    let (handle, focus) = (handle.clone(), entry.focus.clone());
                    card.on_key_down(move |event, window, cx| {
                        if event.keystroke.key == "enter" && !event.keystroke.modifiers.modified() && focus.is_focused(window) {
                            confirm(&handle, window, cx);
                            cx.stop_propagation();
                        }
                    })
                }
                None => card,
            };
            let (closed, escape, persistent) = (handle.clone(), handle, entry.dialog.persistent);
            let closed = move |_: &ClickEvent, window: &mut Window, cx: &mut App| closed.close(window, cx);
            // The scrim is the host's; this backdrop only takes the press, for the top dialog to close on.
            let catcher = div().size_full();
            let modal = if entry.dialog.alert {
                let alert = AlertDialog::new(cx).close_on_escape(false).backdrop(catcher).popup(card).on_close(closed).p(padding);
                placed(alert, hung).into_any_element()
            } else {
                let base = Base::new(cx)
                    .accessibility_label(entry.dialog.name.clone())
                    .close_on_escape(false)
                    .close_on_backdrop_press(!persistent && entry.dialog.scrim)
                    .backdrop(catcher)
                    .popup(card)
                    .on_close(closed)
                    .p(padding);
                placed(base, hung).into_any_element()
            };
            // Escape is the kit's, on an ancestor of the trap too: a focus the trap puts on its own container reaches it,
            // and a menu open in the card has had it first.
            // A persistent one still takes the action: it is its, not the page's under it.
            let dismiss = move |_: &Dismiss, window: &mut Window, cx: &mut App| {
                if !persistent {
                    escape.close(window, cx);
                }
            };
            layers.push(div().on_action(dismiss).child(modal).into_any_element());
        }
        if cards {
            // Over the cards that are covered or leaving, under the top dialog: they take no hover and no press.
            layers.push(layer(INERT, viewport, px(0.), None, div().size_full().occlude()));
        }
        if !gone.is_empty() {
            // Not in a draw: a notify there would not repaint.
            window.defer(cx, move |_, cx| {
                host.update(cx, |host, cx| {
                    host.stack.retain(|entry| !gone.contains(&entry.id));
                    cx.notify();
                })
            });
        }
        div().children(layers)
    }
}
