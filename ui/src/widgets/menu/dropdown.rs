use std::{mem, rc::Rc};

use gpui_kit::{
    App, Div, ElementId, Entity, FocusHandle, Pixels, Point, Role as Aria, ScrollHandle, SharedString, Stateful, Window,
    base::{Align, ElementExt, StyledExt},
    component::{
        input::{MoveDown, MoveUp},
        scroll::ScrollableElement,
    },
    div,
    prelude::*,
    px,
};

use crate::widgets::{
    Side,
    anchor::{Anchor, anchor_if, pressing},
    button::{glyph, icon},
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
    /// An item of a branch (`Dropdown::branch`): the branch's option, then the item. The owner closes the menu.
    PickIn(usize, usize),
}

/// An option that opens a list of its own beside it.
struct Branch {
    at: usize,
    items: Vec<SharedString>,
    current: Option<usize>,
}

/// Item ids of a branch are `at << SHIFT | item`.
const SHIFT: usize = 16;

type OnEvent = Rc<dyn Fn(MenuEvent, &mut Window, &mut App)>;
type ListStyle = Box<dyn FnOnce(Stateful<Div>) -> Stateful<Div>>;

/// A select named `name` on the face `trigger` makes of the current option's label; it opens `options` under it, as wide
/// as the trigger, while `open`: a press on it or Down and Up open it, a press outside it and the list closes, and so does
/// scrolling it out of sight. The list opens scrolled to the current option and has a scrollbar. The open list has the
/// focus: Escape closes it, Tab closes it and moves on; a pick or Escape gives the focus back to the trigger. The trigger is its element: its style, handlers and key context are the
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
    branches: Vec<Branch>,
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
            branches: Vec::new(),
            on_event,
        }
    }

    /// Makes option `at` a branch: hovering it, or Right on it, opens `items` beside it with `current` marked, and Left or
    /// Escape closes them. A pick sends `MenuEvent::PickIn(at, item)`; pressing the option itself picks nothing. Rows are
    /// expected to stay under 65 536.
    pub fn branch(mut self, at: usize, items: impl IntoIterator<Item = impl Into<SharedString>>, current: Option<usize>) -> Self {
        let items = items.into_iter().map(Into::into).collect();
        self.branches.push(Branch { at, items, current });
        self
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

    /// Shows its value but takes no input; no tab stop. Dimmed, as any unavailable control is.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// A trigger that holds a text field, which has the focus `field`: the trigger is no button and no tab stop, a press
    /// on it does not open the list (the caller's own button in it sends `MenuEvent::Open`), Down and Up in the field open
    /// it, and the focus goes back to the field. When the list opens while `field` already has the focus (for instance, as
    /// the user types), the focus stays in `field` until Down or Up moves into the list.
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

/// Kept under the trigger's id: its focus, whether the list was open last frame, whether Down/Up asked to enter the
/// list, its scroll handle and how many rows it had, the branch open beside its row, whether the keys opened it (its first
/// row then takes the focus) and its scroll.
struct Held {
    trigger: FocusHandle,
    open: bool,
    enter: bool,
    scroll: ScrollHandle,
    rows: usize,
    branch: Option<usize>,
    branch_enter: bool,
    branch_scroll: ScrollHandle,
}

/// Opens `at`'s list beside its row; `keys` when the keyboard did, for its first row to take the focus.
fn open_branch(held: &Entity<Held>, at: usize, keys: bool, window: &mut Window, cx: &mut App) {
    let changed = held.update(cx, |held, _| {
        held.branch_enter |= keys;
        if held.branch == Some(at) {
            return keys;
        }
        held.branch = Some(at);
        held.branch_scroll.set_offset(Point::default());
        true
    });
    if changed {
        window.refresh();
    }
}

fn close_branch(held: &Entity<Held>, window: &mut Window, cx: &mut App) {
    if held.update(cx, |held, _| held.branch.take().is_some()) {
        window.refresh();
    }
}

impl RenderOnce for Dropdown {
    fn render(mut self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let (anchor, style) = (self.anchor, mem::take(self.root.style()));
        anchor_if(anchor, self.face(window, cx).refine_style(&style))
    }
}

impl Dropdown {
    fn face(self, window: &mut Window, cx: &mut App) -> Stateful<Div> {
        let Self { root, list: list_style, name, options, current, open, disabled, width, align, anchor, editable, branches, on_event } =
            self;
        let value = options.get(current).cloned().unwrap_or_default();
        let mut trigger = ring(root, false, cx).aria_value(value);
        if disabled {
            // A tab stop or a press's focus the caller gave the trigger would still reach it.
            return trigger.tab_stop(false).unavailable().on_any_mouse_down(|_, window, _| window.prevent_default());
        }
        let id = id_of(&mut trigger);
        let held = window.use_keyed_state(id.clone(), cx, |_, cx| Held {
            trigger: cx.focus_handle().tab_stop(true),
            open: false,
            enter: false,
            scroll: ScrollHandle::new(),
            rows: 0,
            branch: None,
            branch_enter: false,
            branch_scroll: ScrollHandle::new(),
        });
        let caller = Focus::of(&mut trigger);
        let seen = seen(&id, window, cx);
        let target = seen.read(cx).bounds().filter(|_| open);
        let (own, was_open, enter, scroll) = held.update(cx, |held, _| {
            let was = held.open;
            let enter = if target.is_some() { mem::take(&mut held.enter) } else { false };
            if !open {
                (held.enter, held.branch, held.branch_enter) = (false, None, false);
            }
            held.open = target.is_some();
            (held.trigger.clone(), was, enter, held.scroll.clone())
        });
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
        let Some(target) = target else {
            let (opens, enter_held) = (on_event.clone(), held.clone());
            let open_now = move |window: &mut Window, cx: &mut App| {
                enter_held.update(cx, |held, _| held.enter = true);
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
        // An option out of range is none: the list opens on its first.
        let chosen = (current < options.len()).then_some(current);
        // Opens on its current option; other rows (typing narrows them) start it over, a stale offset would hide the matches.
        let len = options.len();
        let narrowed = held.update(cx, |held, _| mem::replace(&mut held.rows, len) != len);
        if !was_open || narrowed {
            scroll.set_offset(Point::default());
        }
        if let Some(at) = chosen.filter(|_| !was_open) {
            scroll.scroll_to_top_of_item(at);
        }
        let (open_at, enter_branch, branch_scroll) =
            held.update(cx, |held, _| (held.branch, mem::take(&mut held.branch_enter), held.branch_scroll.clone()));
        // Where each branch's row was drawn, for its list to go beside it; made ahead, as the rows only read.
        let spots: Vec<_> =
            branches.iter().map(|branch| crate::widgets::place::seen(&ElementId::from(("option", branch.at)), window, cx)).collect();
        let t = tokens(cx);
        if open_at.is_none() {
            over.clear_beside();
        }
        // Back to the trigger, and from there into the list, on the current row: the branch closed by Left or Escape.
        let back: Close = {
            let (held, focus) = (held.clone(), focus.clone());
            Rc::new(move |window, cx| {
                held.update(cx, |held, _| held.enter = true);
                focus.focus(window, cx);
                close_branch(&held, window, cx);
            })
        };
        let rows: Vec<_> = options
            .into_iter()
            .enumerate()
            .map(|(at, option)| {
                let (pick, focus) = (on_event.clone(), focus.clone());
                let row = list_option(("option", at), option.clone(), at == current, cx)
                    .flex_none()
                    .h(px(30.))
                    .px(t.u(2.5))
                    .text_color(if at == current { t.color.accent.ink } else { t.color.text_2 });
                let label = clipped(("cut", at), Text::Tag, option);
                let Some((branch, target)) = branches.iter().zip(&spots).find(|(branch, _)| branch.at == at) else {
                    let row = row
                        .on_activate(move |_, window, cx| {
                            focus.focus(window, cx);
                            pick(MenuEvent::Pick(at), window, cx);
                        })
                        .child(label);
                    // Another row under the pointer takes the open branch away.
                    let held = held.clone();
                    return match branches.is_empty() {
                        true => row,
                        false => row.on_hover(move |hovered, window, cx| {
                            if *hovered {
                                close_branch(&held, window, cx);
                            }
                        }),
                    };
                };
                let beside_row = target.read(cx).bounds().filter(|_| open_at == Some(at));
                let (hover, activate, keys) = (held.clone(), held.clone(), held.clone());
                let row = row
                    .justify_between()
                    .gap(t.u(2.))
                    .aria_expanded(open_at == Some(at))
                    .on_prepaint(watch(target, None))
                    .on_hover(move |hovered, window, cx| {
                        if *hovered {
                            open_branch(&hover, at, false, window, cx);
                        }
                    })
                    .on_activate(move |_, window, cx| open_branch(&activate, at, true, window, cx))
                    .on_key_down(move |event, window, cx| {
                        if event.keystroke.key == "right" {
                            open_branch(&keys, at, true, window, cx);
                            cx.stop_propagation();
                        }
                    })
                    .child(div().flex_1().min_w_0().child(label))
                    .child(icon(glyph::CHEVRON_RIGHT, 14., t.color.text_3));
                let Some(bounds) = beside_row else { return row };
                let items = branch.items.iter().enumerate().map(|(item, label)| {
                    let (pick, focus) = (on_event.clone(), focus.clone());
                    let (here, id) = (branch.current == Some(item), at << SHIFT | item);
                    list_option(("branch", id), label.clone(), here, cx)
                        .flex_none()
                        .h(px(30.))
                        .px(t.u(2.5))
                        .text_color(if here { t.color.accent.ink } else { t.color.text_2 })
                        .on_activate(move |_, window, cx| {
                            focus.focus(window, cx);
                            pick(MenuEvent::PickIn(at, item), window, cx);
                        })
                        .child(clipped(("cut-branch", id), Text::Tag, label.clone()))
                });
                let (escape, left) = (back.clone(), back.clone());
                let list = pop(cx)
                    .id(("branch-list", at))
                    .min_w(px(180.))
                    .max_h(px(300.))
                    .overflow_y_scroll()
                    .track_scroll(&branch_scroll)
                    .p(t.u(1.))
                    .flex()
                    .flex_col()
                    .on_action(move |_: &Dismiss, window, cx| escape(window, cx))
                    .on_key_down(move |event, window, cx| match event.keystroke.key.as_str() {
                        "left" => {
                            left(window, cx);
                            cx.stop_propagation();
                        }
                        // Not the branch row's: the list is open already.
                        "right" => cx.stop_propagation(),
                        _ => {}
                    });
                let list = ListBox::new(list, name.clone(), branch.current).rows(items).in_pop(enter_branch);
                let list = div().relative().child(list).vertical_scrollbar(&branch_scroll);
                row.child(beside(bounds, Side::Right, Align::Start, px(2.), over.mark_beside(list)))
            })
            .collect();
        let list = pop(cx)
            .id("menu")
            .min_w(width.unwrap_or(target.size.width))
            .max_h(px(300.))
            .overflow_y_scroll()
            .track_scroll(&scroll)
            .p(t.u(1.))
            .flex()
            .flex_col();
        let list = match list_style {
            Some(style) => style(list),
            None => list,
        };
        // The arrows move the focus off a branch's row: its list is no longer the one beside the focus.
        let list = match branches.is_empty() {
            true => list,
            false => {
                let held = held.clone();
                list.on_key_down(move |event, window, cx| {
                    if matches!(event.keystroke.key.as_str(), "up" | "down" | "home" | "end") {
                        close_branch(&held, window, cx);
                    }
                })
            }
        };
        let field_focused = editable.as_ref().is_some_and(|field| field.is_focused(window));
        let enter_pop = enter || (!was_open && !field_focused);
        let list = ListBox::new(list, name, chosen).rows(rows).in_pop(enter_pop).anchor(anchor);
        let list = div().relative().child(list).vertical_scrollbar(&scroll);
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
        let trigger = if field_focused {
            let enter_held = held.clone();
            let enter_now = move |window: &mut Window, cx: &mut App| {
                enter_held.update(cx, |held, _| held.enter = true);
                window.refresh();
                cx.stop_propagation();
            };
            let up = enter_now.clone();
            trigger
                .capture_action(move |_: &MoveUp, window, cx| up(window, cx))
                .capture_action(move |_: &MoveDown, window, cx| enter_now(window, cx))
        } else {
            trigger
        };
        // On the trigger, not the list: a right press focuses the trigger and leaves the list open.
        trigger
            .on_action(move |_: &Dismiss, window, cx| dismiss(window, cx))
            .on_action(move |_: &FocusNext, window, cx| next(window, cx))
            .on_action(move |_: &FocusPrev, window, cx| prev(window, cx))
            .on_prepaint(watch(&seen, Some(hide)))
            .child(beside(target, Side::Bottom, align, px(4.), over.mark(list)))
    }
}
