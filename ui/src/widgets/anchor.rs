//! What a tour points at: an element wrapped in an anchor tells its window's runner where it is, while it is the target.

use std::{cell::RefCell, collections::HashMap, mem, panic::Location, rc::Rc};

use gpui_kit::{
    AnyElement, App, BorrowAppContext, Bounds, Context, Element, ElementId, FocusHandle, Global, GlobalElementId, InspectorElementId,
    InteractiveElement, Interactivity, IntoElement, LayoutId, Pixels, StatefulInteractiveElement, StyleRefinement, Styled, Window,
    WindowId,
};

/// A name the app declares as a const; `item` tells a list's rows or a select's options apart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Anchor {
    name: &'static str,
    item: Option<usize>,
}

impl Anchor {
    pub const fn new(name: &'static str) -> Self {
        Self { name, item: None }
    }

    pub const fn item(self, item: usize) -> Self {
        Self { item: Some(item), ..self }
    }
}

pub type Pressed = Rc<dyn Fn(&mut Window, &mut App)>;

/// A window's target: its runner names it, its anchor fills in where it is.
#[derive(Default)]
pub struct Target {
    pub anchor: Option<Anchor>,
    /// Scrolled into view once, when found.
    pub reveal: bool,
    /// Where it was drawn since the runner took it, in sight; the focus handles in it.
    pub found: Option<Bounds<Pixels>>,
    pub focus: Vec<FocusHandle>,
    /// What the runner drew: bounds found elsewhere ask for a frame more.
    pub drawn: Option<Bounds<Pixels>>,
    /// Called after a press with the focus in it has done its work.
    pub pressed: Option<Pressed>,
    /// A blocking step's: no control but the target's and the tip's acts.
    pub blocks: bool,
    pub tip: Vec<FocusHandle>,
}

impl Target {
    pub fn focused(&self, window: &Window, cx: &App) -> bool {
        self.focus.iter().any(|focus| focus.contains_focused(window, cx))
    }

    /// Where the keys enter it: its tab stop, a list's current row, else its first handle.
    pub fn entry(&self) -> Option<&FocusHandle> {
        self.focus.iter().find(|focus| focus.tab_stop).or(self.focus.first())
    }
}

#[derive(Default)]
struct Targets {
    windows: HashMap<WindowId, Rc<RefCell<Target>>>,
    active: bool,
}

impl Global for Targets {}

impl Targets {
    fn sync(&mut self) {
        self.active = self.windows.values().any(|target| {
            let target = target.borrow();
            target.anchor.is_some() || target.blocks
        });
    }
}

/// The window's target, for its one runner `cx`, until it is released.
pub fn target<T: 'static>(window: &Window, cx: &mut Context<T>) -> Rc<RefCell<Target>> {
    let (id, target) = (window.window_handle().window_id(), Rc::default());
    let targets = cx.default_global::<Targets>();
    targets.windows.insert(id, Rc::clone(&target));
    targets.sync();
    cx.on_release(move |_, cx| {
        let targets = cx.default_global::<Targets>();
        targets.windows.remove(&id);
        targets.sync();
    })
    .detach();
    target
}

/// Recomputes whether any window has an active tour target or blocking step.
pub fn sync(cx: &mut App) {
    if cx.has_global::<Targets>() {
        cx.update_global::<Targets, _>(|targets, _| targets.sync());
    }
}

fn of(window: &Window, cx: &App) -> Option<Rc<RefCell<Target>>> {
    let targets = cx.try_global::<Targets>()?;
    if !targets.active {
        return None;
    }
    targets.windows.get(&window.window_handle().window_id()).cloned()
}

/// `press`, a control's work, then the runner told if the focus was in its target before: a pick moves it on.
pub(super) fn pressing(window: &mut Window, cx: &mut App, press: impl FnOnce(&mut Window, &mut App)) {
    let mut pressed = None;
    if let Some(target) = of(window, cx) {
        let target = target.borrow();
        let inside = target.focused(window, cx);
        // Assistive tech reaches what the walls hide; its Click focuses the control first.
        if target.blocks && !inside && !target.tip.iter().any(|focus| focus.contains_focused(window, cx)) {
            return;
        }
        pressed = target.pressed.clone().filter(|_| inside);
    }
    press(window, cx);
    if let Some(pressed) = pressed {
        pressed(window, cx);
    }
}

pub fn anchor<E: IntoElement>(anchor: Anchor, element: E) -> Anchored<E> {
    Anchored { anchor, element }
}

/// `element` anchored if `anchor` is set, else as it is.
pub(super) fn anchor_if(anchor: Option<Anchor>, element: impl IntoElement) -> AnyElement {
    match anchor {
        Some(at) => self::anchor(at, element).into_any_element(),
        None => element.into_any_element(),
    }
}

/// An element and the anchor it answers to: no node of its own, so what GPUI gives the element (style, handlers, `.tip(..)`)
/// goes on through it to the element, as long as the element has it.
pub struct Anchored<E = AnyElement> {
    anchor: Anchor,
    element: E,
}

impl<E: Styled> Styled for Anchored<E> {
    fn style(&mut self) -> &mut StyleRefinement {
        self.element.style()
    }
}

impl<E: InteractiveElement> InteractiveElement for Anchored<E> {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.element.interactivity()
    }
}

impl<E: StatefulInteractiveElement> StatefulInteractiveElement for Anchored<E> {}

impl<E: IntoElement> IntoElement for Anchored<E> {
    type Element = AnchorNode;

    fn into_element(self) -> AnchorNode {
        AnchorNode { anchor: self.anchor, element: self.element.into_any_element() }
    }
}

/// What an `Anchored` draws.
pub struct AnchorNode {
    anchor: Anchor,
    element: AnyElement,
}

impl Element for AnchorNode {
    type RequestLayoutState = ();
    type PrepaintState = ();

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
    ) {
        let target = cx.try_global::<Targets>().and_then(|targets| {
            if !targets.active {
                return None;
            }
            let target = targets.windows.get(&window.window_handle().window_id())?;
            (target.borrow().anchor == Some(self.anchor)).then(|| Rc::clone(target))
        });
        let Some(target) = target else {
            self.element.prepaint(window, cx);
            return;
        };
        let (_, focus) = window.capture_focus(|window| self.element.prepaint(window, cx));
        let mut target = target.borrow_mut();
        if mem::take(&mut target.reveal) {
            window.request_autoscroll(bounds);
        }
        let shown = Some(bounds.intersect(&window.content_mask().bounds)).filter(|shown| !shown.is_empty());
        if shown != target.drawn {
            window.request_animation_frame();
        }
        (target.found, target.focus) = (shown, focus);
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
        self.element.paint(window, cx);
    }
}
