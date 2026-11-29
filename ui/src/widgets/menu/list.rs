use gpui_kit::{
    AnyElement, App, Div, ElementId, InteractiveElement, MouseButton, Role as Aria, ScrollHandle, SharedString, Stateful, Window,
    component::input::{MoveDown, MoveUp},
    div,
    prelude::*,
};

use crate::{
    Radius, tokens,
    widgets::{
        anchor::{Anchor, anchor_if},
        control::{control, id_of},
        forward::element,
        roving,
    },
};

/// Rows to pick from in `list`, the caller's box: one tab stop, at the row focused, else the current, else the first;
/// the arrows, Home and End move the focus, Enter and Space activate. A row is `control(.., ListBoxOption, ..)` with
/// `on_activate` and an id of its own, not its position; a `child` between rows, a heading, takes no focus. `list` is its
/// element: the caller's style, handlers and key context go to it.
#[derive(IntoElement)]
pub struct ListBox {
    root: Stateful<Div>,
    current: Option<usize>,
    entries: Vec<Entry>,
    /// In a pop: whether the current row, else the first, takes the focus.
    pop: Option<bool>,
    /// A field drives it: no row takes the focus.
    driven: bool,
    anchor: Option<Anchor>,
    role: Aria,
}

enum Entry {
    Row(Stateful<Div>),
    Other(AnyElement),
}

impl ListBox {
    pub fn new(list: Stateful<Div>, name: impl Into<SharedString>, current: Option<usize>) -> Self {
        let root = list.role(Aria::ListBox).aria_label(name);
        Self { root, current, entries: Vec::new(), pop: None, driven: false, anchor: None, role: Aria::ListBox }
    }

    pub fn rows(mut self, rows: impl IntoIterator<Item = Stateful<Div>>) -> Self {
        self.entries.extend(rows.into_iter().map(Entry::Row));
        self
    }

    /// A menu of commands, not a list to choose from: its rows are `MenuItem`s, none of them selected.
    pub fn menu(mut self) -> Self {
        self.role = Aria::Menu;
        self.root = self.root.role(Aria::Menu);
        self
    }

    /// A pop's list, reached by opening it: no row is a tab stop. `focus` gives the current row, else the first, the
    /// focus once this frame is drawn.
    pub fn in_pop(mut self, focus: bool) -> Self {
        self.pop = Some(focus);
        self
    }

    /// A list a field above it drives (see `drives`): the focus stays in the field, so no row is a tab stop, and a press
    /// on one leaves it there.
    pub fn driven(mut self) -> Self {
        self.driven = true;
        self
    }

    /// Each row a tour's target as `anchor.item(at)`, `at` its place among the rows.
    pub fn anchor(mut self, anchor: Option<Anchor>) -> Self {
        self.anchor = anchor;
        self
    }
}

element!(ListBox, root, stateful);

impl ParentElement for ListBox {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.entries.extend(elements.into_iter().map(Entry::Other));
    }
}

impl RenderOnce for ListBox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { root: mut list, current, mut entries, pop, driven, anchor, role } = self;
        let list_id = id_of(&mut list);
        let rest = pop.is_none().then(|| current.unwrap_or(0));
        let handles = match driven {
            true => Vec::new(),
            false => {
                let rows = entries.iter_mut().filter_map(|entry| match entry {
                    Entry::Row(row) => Some(id_of(row)),
                    Entry::Other(_) => None,
                });
                roving::stops(list_id, rows, rest, window, cx)
            }
        };
        if let Some(handle) = handles.get(current.unwrap_or(0)).filter(|_| pop == Some(true)).cloned() {
            window.defer(cx, move |window, cx| handle.focus(window, cx));
        }
        let mut places = 0..;
        let children = entries.into_iter().map(|entry| match entry {
            Entry::Row(row) => {
                let at = places.next().unwrap_or_default();
                let row = match handles.get(at) {
                    Some(handle) => row.track_focus(handle),
                    // The page's focus would take the press otherwise.
                    None => row.on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default()),
                };
                let row = if role == Aria::ListBox { row.aria_selected(Some(at) == current) } else { row };
                anchor_if(anchor.map(|anchor| anchor.item(at)), row)
            }
            Entry::Other(other) => other,
        });
        list.children(children).on_key_down(move |event, window, cx| {
            if let Some(to) = roving::moved(&handles, &event.keystroke.key, window) {
                handles[to].focus(window, cx);
                cx.stop_propagation();
            }
        })
    }
}

/// `field`, whose text field drives the `len` rows of a list below it while the focus stays in the field: Up and Down move
/// `active` to the next row, wrapping, ahead of the caret, and `scroll`, the list's, follows. The caller marks the active
/// row (`list_option`'s `selected`) and picks it on Enter, which its field already says. `scroll` counts the list's
/// children, so a heading among the rows would shift it: the rows are all it has.
pub fn drives<E: InteractiveElement>(
    field: E,
    len: usize,
    active: usize,
    scroll: Option<ScrollHandle>,
    on_move: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> E {
    let on_move = std::rc::Rc::new(on_move);
    let step = move |by: isize| {
        let (scroll, on_move) = (scroll.clone(), on_move.clone());
        move |window: &mut Window, cx: &mut App| {
            if len == 0 {
                return;
            }
            let to = (active as isize + by).rem_euclid(len as isize) as usize;
            if let Some(scroll) = &scroll {
                scroll.scroll_to_item(to);
            }
            on_move(to, window, cx);
            cx.stop_propagation();
        }
    };
    let (up, down) = (step(-1), step(1));
    field.capture_action(move |_: &MoveUp, window, cx| up(window, cx)).capture_action(move |_: &MoveDown, window, cx| down(window, cx))
}

/// A row's look: washed while `selected`, else lit on hover. Its collection gives it a role (`control`) and decides
/// whether it is a tab stop.
pub fn list_row(id: impl Into<ElementId>, selected: bool, cx: &App) -> Stateful<Div> {
    let t = tokens(cx);
    let c = t.color;
    // A filled pick marks the row itself and takes a grey wash; a soft one takes the accent's.
    let wash = if t.character.solid_pick { c.selected } else { c.accent.soft };
    div().id(id).flex().items_center().rounded(t.radius(Radius::Base)).cursor_pointer().map(|row| match selected {
        true => row.bg(wash),
        false => row.hover(move |style| style.bg(c.hover)),
    })
}

/// A `list_row` that is a `ListBox`'s option named `name`: its role and its ring. The caller adds `on_activate`.
pub fn list_option(id: impl Into<ElementId>, name: impl Into<SharedString>, selected: bool, cx: &App) -> Stateful<Div> {
    control(list_row(id, selected, cx), Aria::ListBoxOption, name, cx)
}
