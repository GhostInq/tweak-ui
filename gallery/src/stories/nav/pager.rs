use gpui_kit::{AnyView, App, Context, IntoElement, Render, Window, div, prelude::*, px, rgb};
use tweak_ui::{
    Text, tokens,
    widgets::{hint, pager, text},
};

use crate::stories::{page, section, setter, view};

const PICTURES: [(u32, &str); 4] = [(0x33506b, "Lake"), (0x4a6b3a, "Forest"), (0x7a5a3a, "Cliff"), (0x5a3a6b, "Cave")];

struct Pages(usize);

pub fn make(_: &mut Window, cx: &mut App) -> AnyView {
    view(cx, |_| Pages(0))
}

impl Render for Pages {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        let picture = |at: usize, cx: &App| {
            let (color, name) = PICTURES[at];
            div().size_full().flex().items_center().justify_center().bg(rgb(color)).child(text(Text::Title, name, cx))
        };
        let many = pager("pages", "Pictures", self.0, PICTURES.len())
            .w(px(360.))
            .h(px(220.))
            .overflow_hidden()
            .rounded(t.radius(tweak_ui::Radius::Base))
            .on_page(setter(cx, |this: &mut Self, at| this.0 = at))
            .child(picture(self.0, cx));
        let one = pager("one", "Pictures", 0, 1).w(px(360.)).h(px(120.)).overflow_hidden().child(picture(0, cx));
        page(cx)
            .child(
                section("PAGES", cx)
                    .child(many)
                    .child(hint("Click the arrows, or focus it and press Left, Right, Home or End: the page goes round.", cx)),
            )
            .child(section("ONE PAGE", cx).child(one).child(hint("Nothing is drawn over a single page.", cx)))
    }
}
