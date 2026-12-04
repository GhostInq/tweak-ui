//! What makes an element a control: a role and a name for assistive tech, the ring a keyboard user sees, and one
//! callback for a click, Enter, Space and assistive tech alike.

use std::rc::Rc;

use gpui_kit::{
    AccessibleAction, App, Bounds, ClickEvent, Div, ElementId, FocusHandle, InteractiveElement, IntoElement, KeyBinding, KeyContext,
    KeyboardButton, KeyboardClickEvent, MouseButton, Outline, Role as Aria, SharedString, Stateful, StatefulInteractiveElement, Styled,
    Subscription, Window, actions, base, prelude::FluentBuilder, px,
};

use super::anchor;
use crate::tokens;

actions!(
    kit,
    [
        FocusNext,
        FocusPrev,
        /// Escape: the innermost open pop around the focus closes, an open list before the app's own.
        Dismiss
    ]
);

/// The key context `navigable` sets on the root and the kit's keys are bound in. A context-less binding would take
/// the deepest depth and beat gpui-base's own Tab and Escape in their contexts; in this one a deeper context wins.
pub const KEY_CONTEXT: &str = "Kit";

/// `KEY_CONTEXT` and `own`, for a root that has a context of its own: a second `key_context` call would replace it.
pub fn root_context(own: &str) -> KeyContext {
    KeyContext::parse(&format!("{KEY_CONTEXT} {own}")).expect("a context is words")
}

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", FocusNext, Some(KEY_CONTEXT)),
        KeyBinding::new("shift-tab", FocusPrev, Some(KEY_CONTEXT)),
        KeyBinding::new("escape", Dismiss, Some(KEY_CONTEXT)),
    ]);
    super::pager::bind_keys(cx);
}

/// Tab and Shift-Tab walk the window's tab stops, or the active focus trap's (a dialog's) alone: on the app's root,
/// which takes the kit's key context (see `root_context` for one that has its own).
pub fn navigable<E: InteractiveElement>(root: E) -> E {
    root.key_context(KEY_CONTEXT)
        .on_action(|_: &FocusNext, window, cx| step(window, cx, Window::focus_next))
        .on_action(|_: &FocusPrev, window, cx| step(window, cx, Window::focus_prev))
}

/// One Tab step that stays in the trap the focus is in. gpui-base's own interception needs its `Root`, which the kit
/// does not use; the walk is as theirs: GPUI cannot list the stops, so it steps until one is inside, and ends at the
/// first stop met twice.
pub(crate) fn step(window: &mut Window, cx: &mut App, advance: fn(&mut Window, &mut App)) {
    let trap = base::active_focus_trap(window, cx);
    advance(window, cx);
    let Some(trap) = trap else { return };
    let mut met = Vec::new();
    while !trap.contains_focused(window, cx) {
        let at = window.focused(cx);
        if met.contains(&at) {
            trap.focus(window, cx);
            break;
        }
        met.push(at);
        advance(window, cx);
    }
}

/// `element` as a control named `name`. Its ring shows only while it has keyboard focus, over everything at its draw
/// priority, so a look-only sample or an unavailable control, never a tab stop, carries it unseen. A collection's item
/// fills its row, edge to edge with its neighbors: its ring is inside.
pub fn control(element: Stateful<Div>, role: Aria, name: impl Into<SharedString>, cx: &App) -> Stateful<Div> {
    let item = matches!(role, Aria::ListBoxOption | Aria::ListItem | Aria::MenuItem | Aria::Row | Aria::TreeItem);
    ring(element.role(role).aria_label(name), item, cx)
}

/// The ring on `element` alone, for one whose role and name are its primitive's, as gpui-base's are: outside its box,
/// or inside for `item`.
pub(crate) fn ring<E: InteractiveElement>(element: E, item: bool, cx: &App) -> E {
    let (color, width) = (tokens(cx).color.accent.ink, px(2.));
    element.focus_outline(Outline { color, width, offset: if item { -width } else { px(0.) } })
}

/// What a caller set on an element for its focus, read back at render by a control whose handle is made elsewhere (its
/// own, or its primitive's), so the caller's survive.
pub(crate) struct Focus {
    pub handle: Option<FocusHandle>,
    pub stop: Option<bool>,
    pub index: Option<isize>,
}

impl Focus {
    pub fn of(element: &mut impl InteractiveElement) -> Self {
        let interactivity = element.interactivity();
        let (stop, index) = interactivity.tab_order();
        Self { handle: interactivity.tracked_focus().cloned(), stop, index }
    }

    /// `element`, focusable in the caller's order, a stop by `stop` where the caller said nothing: its tab index and stop
    /// go to a handle made for it, so none if the caller tracked one.
    pub fn on<E: InteractiveElement>(self, element: E, stop: bool) -> E {
        match self.handle {
            Some(_) => element,
            None => element.tab_index(self.index.unwrap_or(0)).tab_stop(self.stop.unwrap_or(stop)),
        }
    }

    /// The caller's handle, else `own` in the caller's tab order, a stop by `stop` where the caller said nothing.
    pub fn or(self, own: FocusHandle, stop: bool) -> FocusHandle {
        self.handle.unwrap_or_else(|| {
            let own = own.tab_stop(self.stop.unwrap_or(stop));
            match self.index {
                Some(index) => own.tab_index(index),
                None => own,
            }
        })
    }
}

/// A focus handle watched: the window is drawn again as it gains or loses the focus, for what shows by it. Kept in the
/// state of the control it is for.
#[derive(Default)]
pub(crate) struct Watched(Option<(FocusHandle, [Subscription; 2])>);

impl Watched {
    /// Watches `focus`, once; a handle that changed (the caller's) is watched anew.
    pub fn on(&mut self, focus: &FocusHandle, window: &mut Window, cx: &mut App) {
        if self.0.as_ref().is_none_or(|(watched, _)| watched != focus) {
            let redraw = [
                window.on_focus_in(focus, cx, |window, _| window.refresh()),
                window.on_focus_out(focus, cx, |_, window, _| window.refresh()),
            ];
            self.0 = Some((focus.clone(), redraw));
        }
    }
}

/// The id of a stateful element.
pub(crate) fn id_of(element: &mut Stateful<Div>) -> ElementId {
    element.interactivity().element_id.clone().expect("a stateful element has an id")
}

/// The opacity of a control that is unavailable.
pub(crate) const DISABLED: f32 = 0.5;

pub(crate) type OnPress = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// A gpui-base primitive: it makes its focus handle as it renders, so its disabled state, tab index, stop and handle are
/// its own fields, not the element's.
pub(crate) trait Primitive: StatefulInteractiveElement + IntoElement {
    fn own(self, disabled: bool, index: Option<isize>, stop: bool, handle: Option<&FocusHandle>) -> Self;
}

/// `face` with the caller's focus and its press, if it has one and is available. Without, it is a look-only sample or
/// unavailable: no tab stop unless the caller says so, and a click does not focus it.
pub(crate) fn gate<P: Primitive>(face: P, focus: Focus, disabled: bool, on_press: Option<OnPress>) -> P {
    let stop = !disabled && focus.stop.unwrap_or(on_press.is_some());
    let face = face
        .own(disabled, focus.index, stop, focus.handle.as_ref())
        // Disabled, the primitive tracks no handle: a stop the caller gave the element would make one.
        .when(disabled, |face| InteractiveElement::tab_stop(face, false));
    match on_press.filter(|_| !disabled) {
        Some(handler) => face.on_press(move |event, window, cx| handler(event, window, cx)),
        None => face.keeps_focus(),
    }
}

pub trait Press: StatefulInteractiveElement + Sized {
    /// A tab stop that `handler` answers: focus and activation come together, so nothing takes focus it cannot use.
    fn on_press(self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.tab_index(0).on_activate(handler)
    }

    /// `on_press` unless `disabled`: then it is `unavailable`. The handler is not set, so it is the one call, in either
    /// order with the rest.
    fn on_press_unless(self, disabled: bool, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self
    where
        Self: Styled + InteractiveElement,
    {
        if disabled { self.unavailable() } else { self.on_press(handler) }
    }

    /// A pointer's press leaves the focus where it is; Tab still stops here. An action beside a field the user goes on
    /// typing in, or over a view that keeps the keys, or one that removes itself.
    fn keeps_focus(self) -> Self {
        self.on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
    }

    /// Takes no press and no click's focus, does not light on hover, is dimmed and read as disabled. A collection's
    /// item, which `on_activate` otherwise answers, is made so by this.
    fn unavailable(self) -> Self
    where
        Self: Styled + InteractiveElement,
    {
        self.opacity(DISABLED)
            .cursor_default()
            .no_hover()
            .aria_disabled(true)
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
    }

    /// `handler` for a click, Enter, Space and assistive tech, without a tab stop: a collection's item, whose
    /// collection keeps its stops. A tour's target then tells its runner.
    fn on_activate(self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        let handler = Rc::new(move |event: &ClickEvent, window: &mut Window, cx: &mut App| {
            anchor::pressing(window, cx, |window, cx| handler(event, window, cx));
        });
        let assisted = handler.clone();
        // Assistive tech's click, else a pointer press at the center, which misses a control scrolled out of sight.
        let click = ClickEvent::Keyboard(KeyboardClickEvent { button: KeyboardButton::Enter, bounds: Bounds::default() });
        self.on_click(move |event, window, cx| handler(event, window, cx))
            .on_a11y_action(AccessibleAction::Click, move |_, window, cx| assisted(&click, window, cx))
    }
}

impl<E: StatefulInteractiveElement> Press for E {}
