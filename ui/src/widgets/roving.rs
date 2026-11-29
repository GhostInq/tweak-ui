//! Roving focus: a collection is one tab stop; keys move the focus within it.

use std::rc::Rc;

use gpui_kit::{App, Div, ElementId, FocusHandle, InteractiveElement, Stateful, Window};

use super::control::Press;

pub(super) type OnPick = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// A focus handle per item, kept under the collection's `id` and the item's own, so a reordered item keeps its focus.
/// The tab stop is the item focused, else `rest`: Tab leaves from where the keys moved, and comes back to `rest`.
pub(super) fn stops(
    id: ElementId,
    items: impl IntoIterator<Item = ElementId>,
    rest: Option<usize>,
    window: &mut Window,
    cx: &mut App,
) -> Vec<FocusHandle> {
    let handles: Vec<FocusHandle> = window.with_id(id, |window| {
        items.into_iter().map(|item| window.use_keyed_state(item, cx, |_, cx| cx.focus_handle()).read(cx).clone()).collect()
    });
    let last = handles.len().saturating_sub(1);
    let stop = rest.map(|rest| handles.iter().position(|handle| handle.is_focused(window)).unwrap_or(rest.min(last)));
    handles.into_iter().enumerate().map(|(at, handle)| handle.tab_stop(Some(at) == stop)).collect()
}

/// The item `key` moves the focus to from the focused one: an arrow to a neighbor, Home and End to the ends.
pub(super) fn moved(handles: &[FocusHandle], key: &str, window: &Window) -> Option<usize> {
    let at = handles.iter().position(|handle| handle.is_focused(window))?;
    let last = handles.len() - 1;
    let to = match key {
        "left" | "up" => at.checked_sub(1)?,
        "right" | "down" => at + 1,
        "home" => 0,
        "end" => last,
        _ => return None,
    };
    (to != at && to <= last).then_some(to)
}

/// A radio-like group's keys: the arrows, Home and End move the focus and pick. Items are keyed by their labels, so a
/// reorder keeps each one's focus.
pub(super) fn pick_keys<E: InteractiveElement>(group: E, handles: Vec<FocusHandle>, on_pick: OnPick) -> E {
    group.on_key_down(move |event, window, cx| {
        let Some(next) = moved(&handles, &event.keystroke.key, window) else { return };
        handles[next].focus(window, cx);
        on_pick(next, window, cx);
        cx.stop_propagation();
    })
}

/// An item of a radio-like group on its focus `handle`: a pick by a click or assistive tech takes the focus too, as a
/// key's does.
pub(super) fn pick_item(item: Stateful<Div>, handle: &FocusHandle, index: usize, on_pick: &OnPick) -> Stateful<Div> {
    let (focus, on_pick) = (handle.clone(), on_pick.clone());
    item.track_focus(handle).on_activate(move |_, window, cx| {
        focus.focus(window, cx);
        on_pick(index, window, cx);
    })
}
