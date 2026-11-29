//! Roving focus: a collection is one tab stop; keys move the focus within it.

use std::rc::Rc;

use gpui_kit::{App, Div, ElementId, FocusHandle, InteractiveElement, Stateful, Window};
use rustc_hash::FxHashMap;

use super::control::Press;

pub(super) type OnPick = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// A focus handle per item, kept under the collection's `id` and pruned of removed items each render, so a reordered
/// item keeps its focus while a deleted one drops it. The tab stop is the item focused, else `rest`: Tab leaves from
/// where the keys moved, and comes back to `rest`.
pub(super) fn stops(
    id: ElementId,
    items: impl IntoIterator<Item = ElementId>,
    rest: Option<usize>,
    window: &mut Window,
    cx: &mut App,
) -> Vec<FocusHandle> {
    let state = window.use_keyed_state((id, "roving"), cx, |_, _| FxHashMap::<ElementId, FocusHandle>::default());
    let handles: Vec<FocusHandle> = state.update(cx, |map, cx| {
        if map.is_empty() {
            return items.into_iter().map(|item| map.entry(item).or_insert_with(|| cx.focus_handle()).clone()).collect();
        }
        let mut next = FxHashMap::with_capacity_and_hasher(map.len(), Default::default());
        let handles = items
            .into_iter()
            .map(|item| {
                let handle = map.remove(&item).or_else(|| next.get(&item).cloned()).unwrap_or_else(|| cx.focus_handle());
                next.insert(item, handle.clone());
                handle
            })
            .collect();
        *map = next;
        handles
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

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use gpui_kit::{AppContext, Context, ElementId, FocusHandle, InteractiveElement, IntoElement, ParentElement, Render, Window, div};

    use super::stops;
    use crate::testing::{app, draw, window_of};

    struct View {
        items: Rc<RefCell<Vec<&'static str>>>,
        seen: Rc<RefCell<Vec<FocusHandle>>>,
    }

    impl Render for View {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let handles = stops("group".into(), self.items.borrow().iter().copied().map(ElementId::from), Some(0), window, cx);
            *self.seen.borrow_mut() = handles.clone();
            div().children(handles.iter().enumerate().map(|(at, handle)| div().id(("item", at)).track_focus(handle)))
        }
    }

    #[test]
    fn stops_keep_reordered_handles_and_prune_removed_ones() {
        let mut cx = app();
        let items = Rc::new(RefCell::new(vec!["a", "b", "c"]));
        let seen = Rc::new(RefCell::new(Vec::new()));
        let window = window_of(&mut cx, {
            let (items, seen) = (items.clone(), seen.clone());
            move |_| View { items, seen }
        });
        draw(&mut cx, window);
        let initial = seen.borrow().clone();
        assert_eq!(initial.len(), 3);

        // Reorder and drop "b": "c" and "a" keep their handles, "b" is pruned.
        *items.borrow_mut() = vec!["c", "a"];
        cx.update_window(window, |_, window, _| window.refresh()).unwrap();
        draw(&mut cx, window);
        assert_eq!(*seen.borrow(), vec![initial[2].clone(), initial[0].clone()]);

        // Re-adding "b" allocates a fresh handle rather than resurrecting the pruned one.
        *items.borrow_mut() = vec!["c", "a", "b"];
        cx.update_window(window, |_, window, _| window.refresh()).unwrap();
        draw(&mut cx, window);
        let after = seen.borrow().clone();
        assert_eq!(after[0], initial[2]);
        assert_eq!(after[1], initial[0]);
        assert_ne!(after[2], initial[1]);
    }
}
