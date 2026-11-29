//! What a window has one of, made where the window is composed and mounted at its root (`Dialogs`, `Toasts`): found from
//! anywhere in the window by `of`.

use std::collections::HashMap;

use gpui_kit::{App, Entity, Global, WeakEntity, Window, WindowId};

struct Hosts<T: 'static>(HashMap<WindowId, WeakEntity<T>>);

impl<T: 'static> Default for Hosts<T> {
    fn default() -> Self {
        Self(HashMap::new())
    }
}

impl<T: 'static> Global for Hosts<T> {}

/// `host` is `window`'s. Another live one of the same kind is a mistake: `what` names it in the message.
pub(crate) fn register<T: 'static>(window: WindowId, host: &Entity<T>, what: &str, cx: &mut App) {
    let hosts = &mut cx.default_global::<Hosts<T>>().0;
    assert!(hosts.get(&window).is_none_or(|live| live.upgrade().is_none()), "a window has one {what}");
    hosts.insert(window, host.downgrade());
    let id = host.entity_id();
    // Only the host that is the window's takes its entry away.
    cx.observe_release(host, move |_, cx| {
        let hosts = &mut cx.default_global::<Hosts<T>>().0;
        if hosts.get(&window).is_some_and(|live| live.entity_id() == id) {
            hosts.remove(&window);
        }
    })
    .detach();
}

pub(crate) fn of<T: 'static>(window: &Window, cx: &App) -> Option<Entity<T>> {
    cx.try_global::<Hosts<T>>()?.0.get(&window.window_handle().window_id())?.upgrade()
}
