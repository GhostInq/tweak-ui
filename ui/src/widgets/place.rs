//! Where a popup over an element goes: beside it, on the side it prefers, flipped to the opposite one and shifted into
//! the window when it does not fit (gpui-base's `Positioner`). A popup is placed before its trigger is drawn again, so it
//! goes by where the trigger was a frame ago: a trigger that moves is followed a frame late.

use std::{cell::Cell, rc::Rc};

use gpui_kit::{
    App, Bounds, Deferred, Div, ElementId, Entity, InteractiveElement, IntoElement, ParentElement, Pixels, Stateful, Window,
    base::{Align, ElementExt, Positioner},
    div, px,
};

use super::{
    side::Side,
    surface::{overlay, pop_toward},
};
use crate::tokens;

/// Between the window's edge and a popup.
const MARGIN: Pixels = px(8.);
/// Between a nose's tip and what it points at.
const AIR: Pixels = px(2.);

pub(crate) type Close = Rc<dyn Fn(&mut Window, &mut App)>;

/// `content` over the page, `gap` off `target`.
pub(crate) fn beside(target: Bounds<Pixels>, side: Side, align: Align, gap: Pixels, content: impl IntoElement) -> Deferred {
    overlay(Positioner::side(target).placement(side.placement()).align(align).offset(gap).margin(MARGIN).occlude().child(content))
}

/// A `pop_toward` for a popup beside `target`, and the gap to leave.
pub(crate) fn pop_beside(target: Bounds<Pixels>, cx: &App) -> (Div, Pixels) {
    let (pop, gap) = pop_toward(target, cx);
    (pop, if tokens(cx).nose { gap + AIR } else { gap })
}

/// Where a trigger was drawn last: none until it has been.
#[derive(Default)]
pub(crate) struct Seen(Option<Bounds<Pixels>>);

impl Seen {
    pub(crate) fn bounds(&self) -> Option<Bounds<Pixels>> {
        self.0
    }
}

pub(crate) fn seen(id: &ElementId, window: &mut Window, cx: &mut App) -> Entity<Seen> {
    window.use_keyed_state((id.clone(), "seen"), cx, |_, _| Seen::default())
}

/// The trigger's prepaint: notes where it is, and repaints the first time, for a popup that is already open to find it.
/// `away` is given while the popup is open, and closes it once the trigger is scrolled out of sight, as a popup left over
/// it would still take clicks.
pub(crate) fn watch(seen: &Entity<Seen>, away: Option<Close>) -> impl Fn(Bounds<Pixels>, &mut Window, &mut App) + 'static {
    let seen = seen.clone();
    move |bounds, window, cx| {
        if seen.update(cx, |seen, _| seen.0.replace(bounds).is_none()) {
            // Not in a draw: a notify there would not repaint.
            let seen = seen.clone();
            window.defer(cx, move |_, cx| seen.update(cx, |_, cx| cx.notify()));
        }
        if let Some(away) = away.clone().filter(|_| !window.content_mask().bounds.intersects(&bounds)) {
            window.defer(cx, move |window, cx| away(window, cx));
        }
    }
}

/// Where a popup, and the one it opens beside itself, were drawn last, for a press on either not to be one outside its
/// trigger, which holds them.
#[derive(Clone, Default)]
pub(crate) struct Over(Rc<[Cell<Bounds<Pixels>>; 2]>);

impl Over {
    /// `popup` in a box that notes where it is drawn.
    pub(crate) fn mark(&self, popup: impl IntoElement) -> Div {
        self.note(0, popup)
    }

    /// `popup` the marked one opens beside itself, noted the same way.
    pub(crate) fn mark_beside(&self, popup: impl IntoElement) -> Div {
        self.note(1, popup)
    }

    /// The beside popup is gone: a press where it was is outside again.
    pub(crate) fn clear_beside(&self) {
        self.0[1].set(Bounds::default());
    }

    fn note(&self, slot: usize, popup: impl IntoElement) -> Div {
        let this = self.0.clone();
        div().child(popup).on_prepaint(move |bounds, _, _| this[slot].set(bounds))
    }

    /// `trigger`, closing on a press that is on neither it nor a marked popup.
    pub(crate) fn outside(&self, trigger: Stateful<Div>, close: Close) -> Stateful<Div> {
        let this = self.0.clone();
        trigger.on_mouse_down_out(move |event, window, cx| {
            if !this.iter().any(|cell| cell.get().contains(&event.position)) {
                close(window, cx);
            }
        })
    }
}
