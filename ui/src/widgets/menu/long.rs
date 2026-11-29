use std::{ops::Range, rc::Rc};

use gpui_kit::{
    App, Div, ElementId, FocusHandle, InteractiveElement, Role as Aria, ScrollStrategy, SharedString, Stateful, Subscription,
    UniformListScrollHandle, Window, prelude::*, uniform_list,
};

use crate::{
    tokens,
    widgets::{
        Press,
        control::{Focus, id_of},
        forward::element,
    },
};

type Rows = Rc<dyn Fn(Range<usize>, &mut Window, &mut App) -> Vec<Stateful<Div>>>;
type OnPick = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// A list too long to make all its rows: `len` of them, of one height, of which `rows` makes only those in view. The
/// list is one tab stop and the focus stays on it: Up, Down, Home and End move an active row, which is washed while the
/// list has the focus and kept in view, and Enter and Space pick it, as a press on a row does. A row is a `list_option`
/// that says nothing of its press: `on_pick` is the one answer. The active row starts at `current`, and goes to a
/// `current` that changes, into view. `list` is its element: the caller's style, handlers and key context go to it, and
/// its `track_focus`, `tab_index` and `tab_stop` are kept (the kit's own handle, a tab stop, otherwise).
#[derive(IntoElement)]
pub struct LongList {
    root: Stateful<Div>,
    len: usize,
    current: Option<usize>,
    scroll: UniformListScrollHandle,
    rows: Rows,
    on_pick: Option<OnPick>,
}

/// `list`, the caller's box with a height, named `name`; `scroll` is its own, to read and move the offset.
pub fn long_list(
    list: Stateful<Div>,
    name: impl Into<SharedString>,
    len: usize,
    current: Option<usize>,
    scroll: &UniformListScrollHandle,
    rows: impl Fn(Range<usize>, &mut Window, &mut App) -> Vec<Stateful<Div>> + 'static,
) -> LongList {
    let root = list.role(Aria::ListBox).aria_label(name);
    LongList { root, len, current, scroll: scroll.clone(), rows: Rc::new(rows), on_pick: None }
}

element!(LongList, root, stateful);

impl LongList {
    /// Called with a row's place on a press on it, and with the active row's on Enter and Space.
    pub fn on_pick(mut self, pick: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_pick = Some(Rc::new(pick));
        self
    }
}

/// Kept under the list's id: its focus, the active row, and the `current` it was last made for. The active row shows
/// only while the list has the focus, so a change of the focus draws it again.
struct Held {
    focus: FocusHandle,
    active: usize,
    current: Option<usize>,
    watched: Option<(FocusHandle, [Subscription; 2])>,
}

impl RenderOnce for LongList {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { root: mut list, len, current, scroll, rows, on_pick } = self;
        let id: ElementId = id_of(&mut list);
        let caller = Focus::of(&mut list);
        let held = window.use_keyed_state(id.clone(), cx, |_, cx| Held {
            focus: cx.focus_handle().tab_stop(true),
            active: 0,
            current: None,
            watched: None,
        });
        let focus = held.update(cx, |held, _| {
            if held.current != current {
                (held.current, held.active) = (current, current.unwrap_or(held.active));
                if let Some(at) = current {
                    scroll.scroll_to_item(at.min(len.saturating_sub(1)), ScrollStrategy::Nearest);
                }
            }
            held.active = held.active.min(len.saturating_sub(1));
            caller.or(held.focus.clone(), true)
        });
        held.update(cx, |held, cx| {
            if held.watched.as_ref().is_none_or(|(watched, _)| *watched != focus) {
                let redraw = [
                    window.on_focus_in(&focus, cx, |window, _| window.refresh()),
                    window.on_focus_out(&focus, cx, |_, window, _| window.refresh()),
                ];
                held.watched = Some((focus.clone(), redraw));
            }
        });
        let active = focused_active(&held, &focus, window, cx);
        let wash = tokens(cx).color.hover;
        let pressed = on_pick.clone();
        let items = uniform_list((id, "rows"), len, move |range: Range<usize>, window, cx| {
            let first = range.start;
            let made = rows(range, window, cx);
            made.into_iter()
                .enumerate()
                .map(|(at, row)| {
                    let place = first + at;
                    // A virtual row is laid out as a root, which is as wide as its content unless told.
                    let row = row.w_full();
                    let row = match &pressed {
                        Some(pick) => {
                            let pick = pick.clone();
                            row.on_activate(move |_, window, cx| pick(place, window, cx))
                        }
                        None => row,
                    };
                    if Some(place) == active { row.bg(wash) } else { row }
                })
                .collect()
        })
        .track_scroll(&scroll)
        .size_full();
        let keys = held.clone();
        list.track_focus(&focus)
            .on_key_down(move |event, window, cx| {
                let (to, pick) = keys.update(cx, |held, _| {
                    let last = len.saturating_sub(1);
                    let at = held.active;
                    let to = match event.keystroke.key.as_str() {
                        "up" => at.saturating_sub(1),
                        "down" => (at + 1).min(last),
                        "home" => 0,
                        "end" => last,
                        "enter" | "space" => return (None, Some(at)),
                        _ => return (None, None),
                    };
                    held.active = to;
                    (Some(to), None)
                });
                if let Some(to) = to {
                    scroll.scroll_to_item(to, ScrollStrategy::Nearest);
                    window.refresh();
                    cx.stop_propagation();
                } else if let (Some(at), Some(pick), true) = (pick, &on_pick, len > 0) {
                    pick(at, window, cx);
                    cx.stop_propagation();
                }
            })
            .child(items)
    }
}

/// The active row, while the list has the focus.
fn focused_active(held: &gpui_kit::Entity<Held>, focus: &FocusHandle, window: &Window, cx: &App) -> Option<usize> {
    focus.is_focused(window).then(|| held.read(cx).active)
}
