use gpui_kit::{AnyView, App, Context, IntoElement, Render, Window, prelude::*};
use tweak_ui::widgets::segmented;

use crate::stories::{page, section, setter, view};

struct Segments {
    mode: usize,
    size: usize,
}

pub fn make(_: &mut Window, cx: &mut App) -> AnyView {
    view(cx, |_| Segments { mode: 0, size: 1 })
}

impl Render for Segments {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        page(cx)
            .child(section("TWO", cx).child(segmented(
                "mode",
                "Mode",
                ["Dark", "Light"],
                self.mode,
                setter(cx, |this: &mut Self, at| this.mode = at),
            )))
            .child(section("THREE", cx).child(segmented(
                "size",
                "Size",
                ["Small", "Medium", "Large"],
                self.size,
                setter(cx, |this: &mut Self, at| this.size = at),
            )))
    }
}
