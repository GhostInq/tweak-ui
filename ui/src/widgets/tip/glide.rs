//! Where a tip stands, as the positioner placed it, kept for the tip that takes over: that one glides in from there.

use std::{cell::Cell, rc::Rc};

use gpui_kit::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement, LayoutId, Pixels, Point, Window, point,
};

/// The origin a tip last stood at, as drawn: a switch mid-glide starts from where the glide had got to.
pub(super) type Placed = Rc<Cell<Option<Point<Pixels>>>>;

pub(super) struct Glide {
    id: ElementId,
    child: AnyElement,
    placed: Placed,
    /// How far a switch's glide has come, 0 to 1; none for a tip that enters.
    progress: Option<f32>,
}

impl Glide {
    pub fn new(id: ElementId, child: impl IntoElement, placed: Placed, progress: Option<f32>) -> Self {
        Self { id, child: child.into_any_element(), placed, progress }
    }
}

impl IntoElement for Glide {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for Glide {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        // Where the last tip stood, taken on this one's first frame: later frames overwrite it with this one's own.
        let from = window.with_element_state(id.expect("a glide has an id"), |from: Option<Option<Point<Pixels>>>, _| {
            let from = from.unwrap_or_else(|| self.placed.get());
            (from, from)
        });
        let behind = self.progress.map_or(0., |progress| 1. - progress);
        let offset = from.map_or(Point::default(), |from| point((from.x - bounds.origin.x) * behind, (from.y - bounds.origin.y) * behind));
        self.placed.set(Some(bounds.origin + offset));
        window.with_element_offset(offset, |window| self.child.prepaint(window, cx));
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}
