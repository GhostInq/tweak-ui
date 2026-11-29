use gpui_kit::{AnyView, App, Context, Div, IntoElement, Render, Window, div, prelude::*, px};
use tweak_ui::{
    Text, tokens,
    widgets::{Edge, bar, brackets, frame, hint, panel, pop, rows, text, well},
};

use super::{page, row, section, view};

struct Surfaces;

pub fn make(_: &mut Window, cx: &mut App) -> AnyView {
    view(cx, |_| Surfaces)
}

/// A box of `width` x `height` with a caption.
fn sample(face: Div, caption: &'static str, width: f32, height: f32, cx: &App) -> Div {
    face.w(px(width)).h(px(height)).flex().items_center().justify_center().child(text(Text::Hint, caption, cx))
}

impl Render for Surfaces {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        let line = |label: &'static str| div().h(px(40.)).px(t.u(3.)).flex().items_center().child(text(Text::Body, label, cx));
        page(cx)
            .child(
                section("FACES", cx).child(
                    row(cx)
                        .items_start()
                        .gap(t.u(4.))
                        .child(sample(panel(cx), "panel", 180., 90., cx))
                        .child(sample(pop(cx), "pop", 180., 90., cx))
                        .child(sample(frame(cx), "frame", 180., 90., cx))
                        .child(sample(well(cx), "well", 180., 90., cx)),
                ),
            )
            .child(
                section("SERIES", cx)
                    .child(row(cx).children(
                        t.color.series.iter().map(|&color| div().size(px(36.)).rounded(t.radius(tweak_ui::Radius::Base)).bg(color)),
                    ))
                    .child(hint("Eight colors told apart, none standing for anything; as light as each other.", cx)),
            )
            .child(
                section("ROWS", cx).child(
                    div().w(px(320.)).child(
                        rows()
                            .row(line("A hairline between each two"))
                            .row(line("None after the last"))
                            .row(line("The outer rows round to the panel")),
                    ),
                ),
            )
            .child(
                section("BARS", cx).child(
                    row(cx).items_start().gap(t.u(4.)).children(
                        [(Edge::Top, "top"), (Edge::Right, "right"), (Edge::Bottom, "bottom"), (Edge::Left, "left")]
                            .map(|(edge, caption)| sample(bar(edge, cx), caption, 120., 70., cx)),
                    ),
                ),
            )
            .child(section("BRACKETS", cx).child(sample(
                panel(cx).relative().children(brackets(cx)),
                "featured panel; none unless the style asks",
                320.,
                90.,
                cx,
            )))
    }
}
