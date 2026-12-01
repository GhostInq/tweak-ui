use gpui_kit::{AnyView, App, Context, IntoElement, Render, Window, div, prelude::*, px};
use tweak_ui::{
    Text, tokens,
    widgets::{Edge, Span, bar, grip, hint, panel, text},
};

use super::{page, section, setter, view};

const RAIL: f32 = 56.;
const SPAN: Span = Span { min: 160., max: 320., stops: &[0., RAIL] };

struct Grip {
    size: f32,
}

pub fn make(_: &mut Window, cx: &mut App) -> AnyView {
    view(cx, |_| Grip { size: 200. })
}

impl Render for Grip {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        let shape = if self.size == 0. {
            "hidden".to_string()
        } else if self.size == RAIL {
            "rail".to_string()
        } else {
            format!("{} px", self.size)
        };
        let side = (self.size > 0.)
            .then(|| bar(Edge::Right, cx).w(px(self.size)).h_full().flex_none().p(t.u(3.)).child(text(Text::Meta, shape.clone(), cx)));
        let room = div().flex_1().p(t.u(4.)).child(text(Text::Body, if self.size > 0. { "The page" } else { shape.as_str() }, cx));
        let edge = grip("edge", "Resize the side panel", self.size, SPAN, setter(cx, |this: &mut Self, size| this.size = size));
        page(cx).child(
            section("GRIP", cx)
                .child(panel(cx).relative().flex().h(px(240.)).overflow_hidden().children(side).child(room).child(edge))
                .child(hint("Free from 160 to 320 px; past that a rail once the pointer is at 56, hidden at 0, where the edge waits.", cx)),
        )
    }
}
