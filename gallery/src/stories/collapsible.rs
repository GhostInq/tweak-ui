use gpui_kit::{AnyView, App, Context, IntoElement, Render, Window, div, prelude::*, px};
use tweak_ui::{
    Text, tokens,
    widgets::{Check, checkbox, collapsible, hint, panel, text},
};

use super::{page, section, setter, view};

struct Folds([bool; 4]);

pub fn make(_: &mut Window, cx: &mut App) -> AnyView {
    view(cx, |_| Folds([true, false, true, true]))
}

impl Render for Folds {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        let body = |cx: &App| text(Text::Body, "What is under the header: any elements, drawn only while it is open.", cx);
        let fold = |at: usize, title: &'static str, cx: &Context<Self>| {
            let header = text(Text::Name, title, cx).text_color(t.color.text_1);
            collapsible(header)
                .fold(("fold", at), title, self.0[at], setter(cx, move |this: &mut Self, open| this.0[at] = open))
                .child(body(cx))
        };
        page(cx)
            .child(section("OPEN", cx).child(div().w(px(360.)).child(panel(cx).p(t.u(4.)).child(fold(0, "Open at first", cx)))))
            .child(section("CLOSED", cx).child(div().w(px(360.)).child(panel(cx).p(t.u(4.)).child(fold(1, "Closed at first", cx)))))
            .child(
                section("GLYPHS", cx).child(
                    div()
                        .w(px(360.))
                        .child(panel(cx).p(t.u(4.)).child(fold(2, "A plus and a minus", cx).glyphs("icons/plus.svg", "icons/minus.svg"))),
                ),
            )
            .child(
                section("A CONTROL IN THE HEADER", cx)
                    .child(div().w(px(360.)).child(panel(cx).p(t.u(4.)).child(fold(3, "Beside the fold", cx).trailing(checkbox(
                        "shown",
                        "Shown",
                        Check::On,
                        cx,
                    )))))
                    .child(hint("Its control is beside the header, not in it: a press on it never folds the body.", cx)),
            )
            .child(section("NOT FOLDING", cx).child(div().w(px(360.)).child(
                panel(cx).p(t.u(4.)).child(collapsible(text(Text::Name, "A header", cx).text_color(t.color.text_1)).child(body(cx))),
            )))
    }
}
