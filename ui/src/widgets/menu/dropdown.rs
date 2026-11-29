use std::{mem, rc::Rc};

use gpui_kit::{
    App, Div, FocusHandle, Pixels, Role as Aria, SharedString, Stateful, Window,
    base::{Align, ElementExt, StyledExt},
    component::input::{MoveDown, MoveUp},
    prelude::*,
    px,
};

use crate::widgets::{
    Side,
    anchor::{Anchor, anchor_if, pressing},
    clipped::clipped,
    control::{Dismiss, Focus, FocusNext, FocusPrev, Press, id_of, ring, step},
    forward::element,
    menu::list::{ListBox, list_option},
    place::{Close, Over, beside, seen, watch},
    surface::pop,
};
use crate::{Text, tokens};

/// What a dropdown asks its owner, who keeps whether it is open.
#[derive(Clone, Copy, Debug)]
pub enum MenuEvent {
    Open(bool),
    /// The owner sets the option and closes the menu.
    Pick(usize),
}

type OnEvent = Rc<dyn Fn(MenuEvent, &mut Window, &mut App)>;
type ListStyle = Box<dyn FnOnce(Stateful<Div>) -> Stateful<Div>>;

/// A select named `name` on the face `trigger` makes of the current option's label; it opens `options` under it, as wide
/// as the trigger, while `open`: a press on it or Down and Up open it, a press outside it and the list closes, and so does
/// scrolling it out of sight. The open list has the focus: Escape closes it, Tab closes it and moves on; a pick or
/// Escape gives the focus back to the trigger. The trigger is its element: its style, handlers and key context are the
/// caller's, and its `track_focus`, `tab_index` and `tab_stop` are kept (the kit's own handle, a tab stop, otherwise).
#[derive(IntoElement)]
pub struct Dropdown {
    root: Stateful<Div>,
    list: Option<ListStyle>,
    name: SharedString,
    options: Vec<SharedString>,
    current: usize,
    open: bool,
    disabled: bool,
    width: Option<Pixels>,
    align: Align,
    anchor: Option<Anchor>,
    editable: Option<FocusHandle>,
    on_event: OnEvent,
}

impl Dropdown {
    pub fn new(
        trigger: impl FnOnce(SharedString) -> Stateful<Div>,
        name: impl Into<SharedString>,
        options: impl IntoIterator<Item = impl Into<SharedString>>,
        current: usize,
        on_event: impl Fn(MenuEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        let options: Vec<SharedString> = options.into_iter().map(Into::into).collect();
        let name = name.into();
        let root = trigger(options.get(current).cloned().unwrap_or_default()).role(Aria::ComboBox).aria_label(name.clone());
        let on_event = Rc::new(on_event);
        Self {
            root,
            list: None,
            name,
            options,
            current,
            open: false,
            disabled: false,
            width: None,
            align: Align::Start,
            anchor: None,
            editable: None,
            on_event,
        }
    }

    /// Shows the list; its owner keeps whether it is shown.
    pub fn open(mut self, open: bool) -> Self {
        self.open = open;
        self
    }

    /// The list's least width, in place of the trigger's.
    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    /// Which edge of the trigger the list lines up with: its start (the default) or its end, for a list wider than it.
    pub fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }

    /// Shows its value but takes no input; no tab stop.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// A trigger that holds a text field, which has the focus `field`: the trigger is no button and no tab stop, a press
    /// on it does not open the list (the caller's own button in it sends `MenuEvent::Open`), Down and Up in the field open
    /// it, and the focus goes back to the field.
    pub fn editable(mut self, field: &FocusHandle) -> Self {
        self.editable = Some(field.clone());
        self
    }

    /// The open list's own style, laid over the kit's (a least width of the trigger's, at most 300 px tall, scrolling).
    pub fn list_style(mut self, style: impl FnOnce(Stateful<Div>) -> Stateful<Div> + 'static) -> Self {
        self.list = Some(Box::new(style));
        self
    }

    /// A tour's target: the trigger as `anchor`, an option as `anchor.item(at)`.
    pub fn anchor(mut self, anchor: Anchor) -> Self {
        self.anchor = Some(anchor);
        self
    }
}

element!(Dropdown, root, stateful);

/// Kept under the trigger's id: its focus, and whether the list was open last frame.
struct Held {
    trigger: FocusHandle,
    open: bool,
}

impl RenderOnce for Dropdown {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (anchor, style) = (self.anchor, mem::take(self.root.style()));
        anchor_if(anchor, self.face(window, cx).refine_style(&style))
    }
}

impl Dropdown {
    fn face(self, window: &mut Window, cx: &mut App) -> Stateful<Div> {
        let Self { root, list: list_style, name, options, current, open, disabled, width, align, anchor, editable, on_event } = self;
        let value = options.get(current).cloned().unwrap_or_default();
        let mut trigger = ring(root, false, cx).aria_value(value);
        if disabled {
            // A tab stop or a press's focus the caller gave the trigger would still reach it.
            return trigger.tab_stop(false).on_any_mouse_down(|_, window, _| window.prevent_default());
        }
        let id = id_of(&mut trigger);
        let held = window.use_keyed_state(id.clone(), cx, |_, cx| Held { trigger: cx.focus_handle().tab_stop(true), open: false });
        let caller = Focus::of(&mut trigger);
        let seen = seen(&id, window, cx);
        let (own, was_open) = held.update(cx, |held, _| (held.trigger.clone(), held.open));
        let toggle = on_event.clone();
        let trigger = trigger.relative().aria_expanded(open);
        // Its tab stop is its handle's, or the field's.
        let (trigger, focus) = match editable.clone() {
            Some(field) => (trigger, field),
            None => {
                let own = caller.or(own, true);
                (trigger.track_focus(&own).on_activate(move |_, window, cx| toggle(MenuEvent::Open(!open), window, cx)), own)
            }
        };
        let target = seen.read(cx).bounds().filter(|_| open);
        held.update(cx, |held, _| held.open = target.is_some());
        let Some(target) = target else {
            let opens = on_event.clone();
            let open_now = move |window: &mut Window, cx: &mut App| {
                pressing(window, cx, |window, cx| opens(MenuEvent::Open(true), window, cx));
                cx.stop_propagation();
            };
            let trigger = trigger.on_prepaint(watch(&seen, None));
            // A field's own Up and Down are its caret's: they are taken ahead of it.
            return match editable {
                Some(_) => {
                    let up = open_now.clone();
                    trigger
                        .capture_action(move |_: &MoveUp, window, cx| up(window, cx))
                        .capture_action(move |_: &MoveDown, window, cx| open_now(window, cx))
                }
                None => trigger.on_key_down(move |event, window, cx| {
                    if matches!(event.keystroke.key.as_str(), "down" | "up") {
                        open_now(window, cx);
                    }
                }),
            };
        };
        let hide: Close = {
            let on_event = on_event.clone();
            Rc::new(move |window, cx| on_event(MenuEvent::Open(false), window, cx))
        };
        // The list's bounds of the last frame: a press on an option is not outside, so its click can land.
        let over = Over::default();
        let trigger = over.outside(trigger, hide.clone());
        let t = tokens(cx);
        // An option out of range is none: the list opens on its first.
        let chosen = (current < options.len()).then_some(current);
        let rows = options.into_iter().enumerate().map(|(at, option)| {
            let (pick, focus) = (on_event.clone(), focus.clone());
            list_option(("option", at), option.clone(), at == current, cx)
                .flex_none()
                .h(px(30.))
                .px(t.u(2.5))
                .text_color(if at == current { t.color.accent.ink } else { t.color.text_2 })
                .on_activate(move |_, window, cx| {
                    focus.focus(window, cx);
                    pick(MenuEvent::Pick(at), window, cx);
                })
                .child(clipped(("cut", at), Text::Tag, option))
        });
        let list =
            pop(cx).id("menu").min_w(width.unwrap_or(target.size.width)).max_h(px(300.)).overflow_y_scroll().p(t.u(1.)).flex().flex_col();
        let list = match list_style {
            Some(style) => style(list),
            None => list,
        };
        let list = ListBox::new(list, name, chosen).rows(rows).in_pop(!was_open).anchor(anchor);
        // The focus back on the trigger, then `then` from there.
        let close = |then: fn(&mut Window, &mut App)| {
            let (focus, hide) = (focus.clone(), hide.clone());
            move |window: &mut Window, cx: &mut App| {
                focus.focus(window, cx);
                hide(window, cx);
                then(window, cx);
            }
        };
        let (dismiss, next, prev) = (
            close(|_, _| {}),
            close(|window, cx| step(window, cx, Window::focus_next)),
            close(|window, cx| step(window, cx, Window::focus_prev)),
        );
        // On the trigger, not the list: a right press focuses the trigger and leaves the list open.
        trigger
            .on_action(move |_: &Dismiss, window, cx| dismiss(window, cx))
            .on_action(move |_: &FocusNext, window, cx| next(window, cx))
            .on_action(move |_: &FocusPrev, window, cx| prev(window, cx))
            .on_prepaint(watch(&seen, Some(hide)))
            .child(beside(target, Side::Bottom, align, px(4.), over.mark(list)))
    }
}
