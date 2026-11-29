//! A part of a view drawn apart from the rest, as a `cached` view: a hover in it redraws only it, and so does a change
//! of what it read; its view's own change reaches it through that read.

use gpui_kit::{AnyElement, App, AppContext, Context, Empty, Entity, IntoElement, Render, Window};

type Draw = Box<dyn Fn(&mut Window, &mut App) -> AnyElement>;

pub struct Part(Draw);

impl Render for Part {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        (self.0)(window, cx)
    }
}

/// `render` with the state and listeners of `cx`'s view, which draws the part as `part.clone().cached(style)`.
pub fn part<V: 'static>(cx: &mut Context<V>, render: impl Fn(&V, &mut Window, &mut Context<V>) -> AnyElement + 'static) -> Entity<Part> {
    let owner = cx.weak_entity();
    cx.new(|_| {
        Part(Box::new(move |window, cx| {
            let drawn = owner.update(cx, |owner, cx| render(owner, window, cx));
            drawn.unwrap_or_else(|_| Empty.into_any_element())
        }))
    })
}
