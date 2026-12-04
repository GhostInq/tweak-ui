//! A popover: a pop beside its trigger that holds controls, over the page and not modal. Its open state, its focus (in
//! on open, back on close) and its dismissal are gpui-base's `PopoverState`; the placement is the positioner's, shared
//! with the dropdown (`place`); the look, the nose and the motion are the kit's.

#[cfg(test)]
mod tests;

use std::rc::Rc;

use gpui_kit::{
    AnyElement, App, Bounds, Div, ElementId, Entity, Focusable, InteractiveElement, IntoElement, ParentElement, Pixels, RenderOnce,
    Role as Aria, SharedString, Stateful, Styled, Window,
    base::{Align, ElementExt, PopoverState},
    div,
    prelude::*,
    px,
};

use crate::{
    motion::{present, slide},
    tokens,
    widgets::{
        Callback, Dismiss, KEY_CONTEXT, Press, Side,
        control::{Focus, id_of},
        forward::element,
        place::{Over, beside, pop_beside, seen, watch},
    },
};

/// How far a popover rises into its place as it opens.
const RISE: Pixels = px(6.);
const WIDTH: Pixels = px(288.);

/// An open popover's, to close it from its content.
#[derive(Clone)]
pub struct PopoverHandle(Entity<PopoverState>);

impl PopoverHandle {
    /// Closing a closed popover does nothing.
    pub fn close(&self, window: &mut Window, cx: &mut App) {
        self.0.update(cx, |state, cx| state.dismiss(window, cx));
    }
}

type Build = Box<dyn FnOnce(&PopoverHandle, &mut Window, &mut App) -> AnyElement>;
/// gpui-base's `PopoverState` takes it so.
type OnOpenChange = Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// `content` over `trigger` while it is open, a press on the trigger opens it and closes it: a press outside it and the
/// popover closes, and so does Escape, and scrolling the trigger out of sight. The focus goes into it when it opens and
/// back to where it was when it closes. `name` says what it is for assistive tech. The trigger is its element: the caller's
/// style, handlers, focus handle, tab settings and key context go to it, the kit's tab stop being only a default.
#[derive(IntoElement)]
pub struct Popover {
    name: SharedString,
    root: Stateful<Div>,
    content: Build,
    side: Side,
    align: Align,
    width: Pixels,
    tight: bool,
    open: Option<bool>,
    on_open_change: Option<OnOpenChange>,
    /// Where it is for, when it has no trigger.
    at: Option<Bounds<Pixels>>,
}

/// A popover named `name`, over `trigger`: a control with an id, which is the popover's key. `content` is built each
/// frame it is shown.
pub fn popover<E: IntoElement>(
    name: impl Into<SharedString>,
    trigger: Stateful<Div>,
    content: impl FnOnce(&PopoverHandle, &mut Window, &mut App) -> E + 'static,
) -> Popover {
    Popover::on(name.into(), trigger, content, None)
}

/// A popover named `name` for `target`, a rect its caller measured, in place of a trigger: an item on a canvas, a point.
/// `id` is its key. It is open only as its owner says (`open`), and a press outside it and Escape ask the owner to close
/// it (`on_open_change`), as they do a popover with a trigger and an owner. It follows `target` as it is given each frame.
pub fn popover_at<E: IntoElement>(
    name: impl Into<SharedString>,
    id: impl Into<ElementId>,
    target: Bounds<Pixels>,
    content: impl FnOnce(&PopoverHandle, &mut Window, &mut App) -> E + 'static,
) -> Popover {
    Popover::on(name.into(), div().id(id), content, Some(target))
}

impl Popover {
    fn on<E: IntoElement>(
        name: SharedString,
        root: Stateful<Div>,
        content: impl FnOnce(&PopoverHandle, &mut Window, &mut App) -> E + 'static,
        at: Option<Bounds<Pixels>>,
    ) -> Self {
        Self {
            name,
            root,
            content: Box::new(move |handle, window, cx| content(handle, window, cx).into_any_element()),
            side: Side::Bottom,
            align: Align::Center,
            width: WIDTH,
            tight: false,
            open: None,
            on_open_change: None,
            at,
        }
    }

    /// The side of the trigger it prefers, below it by default.
    pub fn side(mut self, side: Side) -> Self {
        self.side = side;
        self
    }

    /// Along that side: at the trigger's start, its middle (the default) or its end.
    pub fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = width;
        self
    }

    /// The pad of a menu (one unit) for content that is a list: its rows set their own inset, so none is added twice.
    pub fn tight(mut self) -> Self {
        self.tight = true;
        self
    }

    /// Whether it is open, said by its owner, who may open it from anywhere: its trigger's press, Escape, a press outside
    /// and `handle.close` only ask, through `on_open_change`. An owner that does not follow what is asked keeps it as it
    /// was. The focus goes into it as it opens.
    pub fn open(mut self, open: bool) -> Self {
        self.open = Some(open);
        self
    }

    /// Called with what a press, a key or the content's handle asks for: `true` to open, `false` to close.
    pub fn on_open_change(mut self, changed: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_open_change = Some(Rc::new(move |open: &bool, window: &mut Window, cx: &mut App| changed(*open, window, cx)));
        self
    }
}

element!(Popover, root, stateful);

impl RenderOnce for Popover {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { name, root: mut trigger, content, side, align, width, tight, open: owned, on_open_change, at } = self;
        let id = id_of(&mut trigger);
        let state = window.use_keyed_state((id.clone(), "state"), cx, |_, cx| PopoverState::new(false, cx));
        if let Some(open) = owned {
            state.update(cx, |state, cx| state.sync_open(open, window, cx));
        }
        let open = state.read(cx).is_open();
        let shown = present((id.clone(), "present"), open, window, cx);
        if !open && !shown.should_render() {
            if at.is_some() {
                return trigger;
            }
            let seen = seen(&id, window, cx);
            let toggle = state.clone();
            return Focus::of(&mut trigger)
                .on(trigger, true)
                .aria_expanded(false)
                .on_activate(move |_, window, cx| {
                    toggle.update(cx, |state, cx| {
                        state.set_on_open_change(on_open_change.clone());
                        state.toggle_open(window, cx);
                    });
                })
                .on_prepaint(watch(&seen, None));
        }
        state.update(cx, |state, _| state.set_on_open_change(on_open_change));
        let rise = slide((id.clone(), "rise"), open, window, cx);

        let handle = PopoverHandle(state.clone());
        let toggle = state.clone();
        let close: Callback = {
            let handle = handle.clone();
            Rc::new(move |window, cx| handle.close(window, cx))
        };
        let (trigger, target) = match at {
            Some(target) => (trigger, Some(target)),
            None => {
                let seen = seen(&id, window, cx);
                let trigger = Focus::of(&mut trigger)
                    .on(trigger, true)
                    .aria_expanded(open)
                    .on_activate(move |_, window, cx| toggle.update(cx, |state, cx| state.toggle_open(window, cx)))
                    .on_prepaint(watch(&seen, open.then(|| close.clone())));
                (trigger, seen.read(cx).bounds())
            }
        };
        let Some(target) = target.filter(|_| shown.should_render()) else { return trigger };

        let t = tokens(cx);
        let (pop, gap) = pop_beside(target, cx);
        let focus = state.read(cx).focus_handle(cx);
        let body = pop
            .id((id, "content"))
            // Its Escape comes before one an app binds in a context of its own around it.
            .key_context(KEY_CONTEXT)
            .role(Aria::Dialog)
            .aria_label(name)
            .track_focus(&focus)
            .w(width)
            .p(t.u(if tight { 1. } else { 3. }))
            .opacity(shown.progress)
            .child(content(&handle, window, cx));
        // The popover comes out of its trigger: it starts a little nearer it.
        let over = Over::default();
        let popup = beside(target, side, align, gap - RISE * (1. - rise), over.mark(body));
        let dismiss = close.clone();
        over.outside(trigger, close).on_action(move |_: &Dismiss, window, cx| dismiss(window, cx)).child(popup)
    }
}
