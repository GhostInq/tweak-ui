use std::{panic::Location, rc::Rc};

use gpui_kit::{
    AnyElement, AnyView, App, AppContext, Bounds, DispatchPhase, Element, ElementId, Empty, GlobalElementId, Hitbox, HitboxBehavior,
    InspectorElementId, InteractiveElement, Interactivity, IntoElement, LayoutId, MouseDownEvent, MouseMoveEvent, Pixels, ScrollEvent,
    StatefulInteractiveElement, StyleRefinement, Styled, Window, base::TooltipRequest,
};

use super::{
    Tip, View,
    layer::{self, Active, Handle},
};

#[derive(Default)]
struct Lifetime(Rc<()>);

/// An element with a tip: drawn as it is, no node of its own, with a hitbox over it that says when the pointer is on it.
/// Not `on_hover`: an element has one, and a control's own is the control's.
///
/// It has no node of its own, so what GPUI gives the element (style, handlers) goes on through it to the element, as long
/// as the element has it.
pub struct Tipped<E = AnyElement> {
    key: ElementId,
    element: E,
    tip: Tip,
}

/// `element` with `tip`, under `key`: unique among the tips under the same stateful ancestor, as an element id is.
pub fn tipped<E: IntoElement>(key: impl Into<ElementId>, element: E, tip: Tip) -> Tipped<E> {
    Tipped { key: key.into(), element, tip }
}

impl<E: Styled> Styled for Tipped<E> {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}

impl<E: InteractiveElement> InteractiveElement for Tipped<E> {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.element.interactivity()
    }
}

impl<E: StatefulInteractiveElement> StatefulInteractiveElement for Tipped<E> {}

impl<E: IntoElement> IntoElement for Tipped<E> {
    type Element = TipTrigger;

    fn into_element(self) -> TipTrigger {
        TipTrigger { key: self.key, element: self.element.into_any_element(), tip: self.tip }
    }
}

/// What a `Tipped` draws.
pub struct TipTrigger {
    key: ElementId,
    element: AnyElement,
    tip: Tip,
}

impl Element for TipTrigger {
    type RequestLayoutState = ();
    type PrepaintState = Option<(Hitbox, Handle)>;

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.element.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> Option<(Hitbox, Handle)> {
        self.element.prepaint(window, cx);
        if !self.tip.worth() {
            return None;
        }
        // Over the element's own, under what covers it: a pop over it takes the pointer, and the tip with it.
        layer::of(window, cx).map(|handle| (window.insert_hitbox(bounds, HitboxBehavior::Normal), handle))
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        seen: &mut Option<(Hitbox, Handle)>,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.element.paint(window, cx);
        let Some((hitbox, handle)) = seen.take() else { return };
        let id = window.with_global_id(self.key.clone(), |id, _| id.clone());
        // Kept while the trigger is drawn, cached subtrees included, and dropped after a frame without it.
        let lifetime = window.with_element_state(&id, |state: Option<Lifetime>, _| {
            let state = state.unwrap_or_default();
            (Rc::downgrade(&state.0), state)
        });
        if let Some(active) = handle.state.borrow_mut().active.as_mut().filter(|active| active.id == id) {
            active.now = bounds;
        }
        let trigger = Rc::new(Trigger { id, lifetime, bounds, hitbox, tip: self.tip.clone(), handle });
        let (moved, pressed, scrolled) = (trigger.clone(), trigger.clone(), trigger);
        window.on_mouse_event(move |_: &MouseMoveEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble {
                moved.moved(window, cx);
            }
        });
        window.on_mouse_event(move |_: &MouseDownEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble && pressed.hitbox.is_hovered(window) {
                pressed.dismiss(window, cx);
            }
        });
        window.on_mouse_event(move |_: &ScrollEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble {
                scrolled.dismiss(window, cx);
            }
        });
    }
}

struct Trigger {
    id: GlobalElementId,
    lifetime: std::rc::Weak<()>,
    bounds: Bounds<Pixels>,
    hitbox: Hitbox,
    tip: Tip,
    handle: Handle,
}

impl Trigger {
    fn is_active(&self) -> bool {
        self.handle.state.borrow().active.as_ref().is_some_and(|active| active.id == self.id)
    }

    /// Only the one the tip is for lets it go: the pointer's leave from one trigger arrives after its enter into the
    /// next, and must not hide that one's.
    fn moved(&self, window: &mut Window, cx: &mut App) {
        match (self.hitbox.is_hovered(window), self.is_active()) {
            (true, false) => self.show(window, cx),
            (false, true) => {
                self.handle.state.borrow_mut().active = None;
                self.handle.overlay.update(cx, |overlay, cx| overlay.request_hide(window, cx)).ok();
            }
            _ => {}
        }
    }

    fn show(&self, window: &mut Window, cx: &mut App) {
        if !self.tip.worth() {
            return;
        }
        let (text, side, lifetime, target) = (self.tip.text.clone(), self.tip.side, self.lifetime.clone(), self.bounds);
        self.handle.state.borrow_mut().active =
            Some(Active { id: self.id.clone(), lifetime: self.lifetime.clone(), shown: self.bounds, now: self.bounds });
        let mut request = TooltipRequest::new(self.bounds, move |_, cx| -> AnyView {
            // A trigger gone while the delay ran shows nothing.
            match lifetime.upgrade() {
                Some(_) => cx.new(|_| View { text: text.clone(), target, side }).into(),
                None => cx.new(|_| Empty).into(),
            }
        })
        .with_placement(side.placement());
        if let Some(delay) = self.tip.delay {
            request = request.with_show_delay(delay);
        }
        self.handle.overlay.update(cx, |overlay, cx| overlay.request_show(request, window, cx)).ok();
    }

    fn dismiss(&self, window: &mut Window, cx: &mut App) {
        if self.is_active() {
            layer::hide(&self.handle, window, cx);
        }
    }
}
