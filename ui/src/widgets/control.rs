//! What makes an element a control: a role and a name for assistive tech, the ring a keyboard user sees, and one
//! callback for a click, Enter, Space and assistive tech alike.

use std::rc::Rc;

use gpui_kit::{
    AccessibleAction, App, Bounds, ClickEvent, Div, ElementId, InteractiveElement, KeyBinding, KeyboardButton, KeyboardClickEvent,
    MouseButton, Outline, Role as Aria, SharedString, Stateful, StatefulInteractiveElement, Styled, Window, actions, base, px,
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

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("tab", FocusNext, None),
        KeyBinding::new("shift-tab", FocusPrev, None),
        KeyBinding::new("escape", Dismiss, None),
    ]);
}

/// Tab and Shift-Tab walk the window's tab stops, or the active focus trap's (a dialog's) alone: on the app's root.
pub fn navigable<E: InteractiveElement>(root: E) -> E {
    root.on_action(|_: &FocusNext, window, cx| step(window, cx, Window::focus_next))
        .on_action(|_: &FocusPrev, window, cx| step(window, cx, Window::focus_prev))
}

/// One Tab step that stays in the trap the focus is in. gpui-base's own interception needs its `Root`, which the kit
/// does not use; the walk is as theirs: GPUI cannot list the stops, so it steps until one is inside, and ends at the
/// first stop met twice.
fn step(window: &mut Window, cx: &mut App, advance: fn(&mut Window, &mut App)) {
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

/// The id of a stateful element.
pub(crate) fn id_of(element: &mut Stateful<Div>) -> ElementId {
    element.interactivity().element_id.clone().expect("a stateful element has an id")
}

/// The opacity of a control that is unavailable.
pub(crate) const DISABLED: f32 = 0.5;

pub(crate) type OnPress = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

/// `element` with its press, if it has one and is available. Without, it is a look-only sample or unavailable: no press,
/// no tab stop, and a click on it does not focus it either, as gpui-base's primitives would.
pub(crate) fn press_if<E: Press>(element: E, handler: Option<OnPress>, disabled: bool) -> E {
    match handler.filter(|_| !disabled) {
        Some(handler) => element.on_press(move |event, window, cx| handler(event, window, cx)),
        None => element.on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default()),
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
