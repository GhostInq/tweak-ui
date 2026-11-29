//! A builder is an element as any other: what GPUI gives a `Div` (style, handlers, focus) goes to the builder's `root`, an
//! element made when the builder is, and the kit dresses that element when it renders (`bare`).

use std::mem;

use gpui_kit::{Div, StyleRefinement, Styled, base::StyledExt};

/// `root` with the style its caller gave it taken off: the kit styles the element, then lays that style over its own, so
/// the caller's wins. Handlers and focus stay on the element.
pub(crate) fn bare<E: Styled>(mut root: E) -> (E, StyleRefinement) {
    let style = mem::take(root.style());
    (root, style)
}

/// `root` in the style of `base`, a kit surface (`panel(cx)`, `frame(cx)`): the one the caller gave it is taken off first.
pub(crate) fn dress<E: Styled>(root: E, mut base: Div) -> E {
    root.refine_style(base.style())
}

/// `Styled` and `InteractiveElement` for `$type`, whose `$root` field is a `Div`; with `stateful`, a `Stateful<Div>`, it is
/// `StatefulInteractiveElement` too (`on_click`, `.tip(..)`).
macro_rules! element {
    ($type:ty, $root:ident) => {
        impl gpui_kit::Styled for $type {
            fn style(&mut self) -> &mut gpui_kit::StyleRefinement {
                self.$root.style()
            }
        }

        impl gpui_kit::InteractiveElement for $type {
            fn interactivity(&mut self) -> &mut gpui_kit::Interactivity {
                self.$root.interactivity()
            }
        }
    };
    ($type:ty, $root:ident, stateful) => {
        element!($type, $root);
        impl gpui_kit::StatefulInteractiveElement for $type {}
    };
}

pub(crate) use element;
