use std::{
    cell::RefCell,
    collections::HashMap,
    rc::{Rc, Weak},
};

use super::glide::{Glide, Placed};
use crate::motion::{fade_in, slide_in};

use gpui_kit::{
    AnyElement, AnyView, App, AppContext, Bounds, ElementId, Entity, Global, GlobalElementId, IntoElement, MouseExitEvent, ParentElement,
    Pixels, RenderOnce, WeakEntity, Window, WindowId,
    base::{TooltipOverlay, TooltipTransition},
    canvas, div,
    prelude::*,
    px,
};

/// The trigger the overlay is for, or about to be: who asked, whether it is still drawn, and where it was.
pub(super) struct Active {
    pub id: GlobalElementId,
    pub lifetime: Weak<()>,
    pub shown: Bounds<Pixels>,
    /// Where the trigger was drawn last.
    pub now: Bounds<Pixels>,
}

#[derive(Default)]
pub(super) struct State {
    pub active: Option<Active>,
}

#[derive(Clone)]
pub struct Handle {
    pub(super) state: Rc<RefCell<State>>,
    pub(super) overlay: WeakEntity<TooltipOverlay>,
}

#[derive(Default)]
struct Layers(HashMap<WindowId, Handle>);

impl Global for Layers {}

pub(super) fn of(window: &Window, cx: &App) -> Option<Handle> {
    cx.try_global::<Layers>()?.0.get(&window.window_handle().window_id()).cloned()
}

/// Hides what is shown or waiting, for `state`'s trigger: nobody is the active one any more.
pub(super) fn hide(handle: &Handle, window: &mut Window, cx: &mut App) {
    handle.state.borrow_mut().active = None;
    let overlay = handle.overlay.clone();
    // Not in a draw: a notify there would not repaint.
    window.defer(cx, move |_, cx| drop(overlay.update(cx, |overlay, cx| overlay.hide(cx))));
}

/// A window's tooltips, made once and mounted once at its root, over the page: `Tip`s on the window's elements show
/// through it, none without it. The delay before one shows, the grace period in which the next shows at once, and the
/// side it goes to are gpui-base's overlay's; `TooltipDefaults` sets the timing for the app.
#[derive(Clone, IntoElement)]
pub struct TipLayer {
    overlay: Entity<TooltipOverlay>,
    state: Rc<RefCell<State>>,
    #[cfg(test)]
    pub(super) placed: Placed,
}

impl TipLayer {
    pub fn new(window: &Window, cx: &mut App) -> Self {
        let placed = Placed::default();
        let overlay = cx.new(|_| {
            TooltipOverlay::new().render_with({
                let placed = placed.clone();
                move |view, how, window, cx| arrive(&placed, view, how, window, cx)
            })
        });
        let state = Rc::new(RefCell::new(State::default()));
        let id = window.window_handle().window_id();
        cx.default_global::<Layers>().0.insert(id, Handle { state: Rc::clone(&state), overlay: overlay.downgrade() });
        cx.observe_release(&overlay, move |_, cx| drop(cx.default_global::<Layers>().0.remove(&id))).detach();
        Self {
            overlay,
            state,
            #[cfg(test)]
            placed,
        }
    }
}

/// A tip fades in; one that takes over from another within the grace period glides in from where that one stood.
fn arrive(placed: &Placed, view: AnyView, how: TooltipTransition, window: &mut Window, cx: &mut App) -> AnyElement {
    let (epoch, shown, glide) = match how {
        TooltipTransition::Enter { epoch } => (epoch, fade_in((epoch, "enter"), window, cx), None),
        TooltipTransition::Switch { epoch, .. } => (epoch, 1., Some(slide_in((epoch, "glide"), window, cx))),
    };
    let id = ElementId::NamedInteger("tip-glide".into(), epoch as u64);
    Glide::new(id, div().opacity(shown).child(view), placed.clone(), glide).into_any_element()
}

impl RenderOnce for TipLayer {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let handle = Handle { state: self.state, overlay: self.overlay.downgrade() };
        // Painted after the page's triggers: a trigger that is gone, or has moved, takes its tip with it.
        let watch = canvas(
            |_, _, _| (),
            move |_, _, window, cx| {
                let gone = handle
                    .state
                    .borrow()
                    .active
                    .as_ref()
                    .is_some_and(|active| active.lifetime.upgrade().is_none() || active.now != active.shown);
                if gone {
                    hide(&handle, window, cx);
                    return;
                }
                let lifetime = handle.state.borrow().active.as_ref().map(|active| active.lifetime.clone());
                if let Some(lifetime) = lifetime {
                    // The pointer leaving the window sends no move.
                    let left = handle.clone();
                    window.on_mouse_event(move |_: &MouseExitEvent, _, window, cx| hide(&left, window, cx));
                    // A trigger removed in this frame loses its lifetime as the frame ends: look again then, with no
                    // frame of its own.
                    let after = handle.clone();
                    window.defer(cx, move |window, cx| {
                        let current = after.state.borrow().active.as_ref().is_some_and(|active| active.lifetime.ptr_eq(&lifetime));
                        if current && lifetime.upgrade().is_none() {
                            hide(&after, window, cx);
                        }
                    });
                }
            },
        );
        div().child(self.overlay).child(watch.size(px(0.)))
    }
}
