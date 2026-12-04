use std::{mem, rc::Rc};

use gpui_kit::{
    App, Bounds, Div, Entity, Focusable, MouseButton, Pixels, Point, Role as Aria, SharedString, Size, Stateful, Window,
    base::{Align, PopoverState},
    div,
    prelude::*,
    px,
};

use crate::widgets::{
    Callback, Handler, Side,
    clipped::clipped,
    control::{Dismiss, FocusNext, FocusPrev, KEY_CONTEXT, Press, control, id_of},
    forward::element,
    menu::list::{ListBox, list_row},
    place::{Over, beside},
    surface::{self, overlay, pop},
};
use crate::{Text, motion::present, tokens};

/// A command of a context menu.
pub struct Item {
    label: SharedString,
    danger: bool,
    disabled: bool,
    rule: bool,
}

impl Item {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self { label: label.into(), danger: false, disabled: false, rule: false }
    }

    /// Destroys something: drawn in the danger tone.
    pub fn danger(mut self) -> Self {
        self.danger = true;
        self
    }

    /// Shown but not available: a press does nothing. The keys still stop on it, as a menu's do.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// A rule above it, to set a group apart.
    pub fn rule(mut self) -> Self {
        self.rule = true;
        self
    }
}

/// `area`, with a menu of `items` at the point of a right press on it. The first command has the focus; the arrows, Home
/// and End move it, Enter and Space pick, and so does a press. Escape, Tab, a press anywhere else and a pick close it, and
/// give the focus back to where it was. A pick is `on_pick(at)`, `at` the item's place among `items`. The menu goes to the
/// other side of the point, and is shifted, where the window has no room. `area` is its element: the caller's style,
/// handlers and key context go to it.
#[derive(IntoElement)]
pub struct ContextMenu {
    name: SharedString,
    root: Stateful<Div>,
    items: Vec<Item>,
    on_pick: Handler<usize>,
    kept: Option<(bool, Handler<bool>)>,
}

/// A menu named `name`, over `area`: an element with an id, which is the menu's key.
pub fn context_menu(
    name: impl Into<SharedString>,
    area: Stateful<Div>,
    items: impl IntoIterator<Item = Item>,
    on_pick: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> ContextMenu {
    ContextMenu { name: name.into(), root: area, items: items.into_iter().collect(), on_pick: Rc::new(on_pick), kept: None }
}

impl ContextMenu {
    /// The caller keeps whether it is open, as a `Dropdown`'s does: `open` says, `on_open(true)` comes at a right press and
    /// `on_open(false)` at each close the menu makes. The caller can close it too (Escape it answers itself, a list that
    /// changes under it), and gives the focus back then.
    pub fn open(mut self, open: bool, on_open: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.kept = Some((open, Rc::new(on_open)));
        self
    }
}

element!(ContextMenu, root, stateful);

impl RenderOnce for ContextMenu {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { name, root: mut area, items, on_pick, kept } = self;
        let id = id_of(&mut area);
        let state = window.use_keyed_state((id.clone(), "state"), cx, |_, cx| PopoverState::new(false, cx));
        let at: Entity<Point<Pixels>> = window.use_keyed_state((id.clone(), "at"), cx, |_, _| Point::default());
        let was: Entity<bool> = window.use_keyed_state((id.clone(), "was"), cx, |_, _| false);
        let open = kept.as_ref().map_or_else(|| state.read(cx).is_open(), |(open, _)| *open);
        let told = kept.map(|(_, on_open)| on_open);
        let shown = present((id.clone(), "present"), open, window, cx);
        let first = !was.update(cx, |was, _| mem::replace(was, open)) && open;

        let (opens, point, told_open) = (state.clone(), at.clone(), told.clone());
        let area = area.on_mouse_down(MouseButton::Right, move |event, window, cx| {
            point.update(cx, |point, _| *point = event.position);
            opens.update(cx, |state, cx| state.show(window, cx));
            if let Some(on_open) = &told_open {
                on_open(true, window, cx);
            }
        });
        if !shown.should_render() {
            return area;
        }

        let close: Callback = {
            let state = state.clone();
            Rc::new(move |window, cx| {
                state.update(cx, |state, cx| state.dismiss(window, cx));
                if let Some(on_open) = &told {
                    on_open(false, window, cx);
                }
            })
        };
        let t = tokens(cx);
        let mut menu = ListBox::new(
            pop(cx)
                .id("menu")
                // Its Escape comes before one an app binds in a context of its own around it.
                .key_context(KEY_CONTEXT)
                .track_focus(&state.read(cx).focus_handle(cx))
                .min_w(px(180.))
                .p(t.u(1.))
                .flex()
                .flex_col()
                .opacity(shown.progress),
            name,
            None,
        )
        .menu()
        .in_pop(first);
        for (index, Item { label, danger, disabled, rule }) in items.into_iter().enumerate() {
            if rule {
                menu = menu.child(surface::rule(cx));
            }
            let (pick, close) = (on_pick.clone(), close.clone());
            let tone = t.color.danger;
            let row = control(list_row(("item", index), false, cx), Aria::MenuItem, label.clone(), cx)
                .flex_none()
                .h(px(30.))
                .px(t.u(2.5))
                .text_color(if danger { tone.ink } else { t.color.text_1 })
                .when(danger, |row| row.no_hover().hover(move |style| style.bg(tone.soft)))
                .child(clipped(("cut", index), Text::Name, label));
            let row = if disabled {
                row.unavailable()
            } else {
                row.on_activate(move |_, window, cx| {
                    close(window, cx);
                    pick(index, window, cx);
                })
            };
            menu = menu.rows([row]);
        }

        let over = Over::default();
        let point = Bounds { origin: *at.read(cx), size: Size::default() };
        let (dismiss, next, prev) = (close.clone(), close.clone(), close.clone());
        // A press on the area, outside the menu, closes it and goes no further, as a native menu's does.
        let backdrop = div().absolute().inset_0().occlude().on_mouse_down(MouseButton::Left, {
            let close = close.clone();
            move |_, window, cx| close(window, cx)
        });
        let backdrop = backdrop.on_mouse_down(MouseButton::Right, {
            let close = close.clone();
            move |_, window, cx| close(window, cx)
        });
        over.outside(area, close)
            .on_action(move |_: &Dismiss, window, cx| dismiss(window, cx))
            .on_action(move |_: &FocusNext, window, cx| next(window, cx))
            .on_action(move |_: &FocusPrev, window, cx| prev(window, cx))
            .when(open, |area| area.child(overlay(backdrop)))
            .child(beside(point, Side::Bottom, Align::Start, px(0.), over.mark(menu)))
    }
}
