//! The tree of stories, by group, in the kit's own list.

use gpui_kit::{Context, IntoElement, div, prelude::*, px};
use tweak_ui::{
    Text, tokens,
    widgets::{Edge, ListBox, Press, bar, eyebrow, list_option, text, title},
};

use crate::{app::Gallery, stories::STORIES};

const WIDTH: f32 = 240.;

impl Gallery {
    pub(crate) fn sidebar(&self, cx: &Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        let c = t.color;
        let mut tree = ListBox::new(
            div().id("stories").flex_1().min_h_0().flex().flex_col().gap(px(2.)).overflow_y_scroll(),
            "Stories",
            Some(self.story),
        );
        let mut group = "";
        for (at, story) in STORIES.iter().enumerate() {
            if story.group != group {
                group = story.group;
                tree = tree.child(eyebrow(group, cx).px(t.u(2.5)).pt(if at == 0 { px(0.) } else { t.u(4.) }).pb(t.u(1.)));
            }
            let selected = at == self.story;
            let row = list_option(("story", at), story.name, selected, cx)
                .h(px(30.))
                .px(t.u(2.5))
                .text_color(if selected { c.text_1 } else { c.text_2 })
                .child(text(Text::Body, story.name, cx))
                .on_activate(cx.listener(move |gallery, _, window, cx| gallery.select(at, window, cx)));
            tree = tree.rows([row]);
        }
        bar(Edge::Right, cx)
            .w(px(WIDTH))
            .h_full()
            .flex_none()
            .flex()
            .flex_col()
            .gap(t.u(4.))
            .p(t.u(3.))
            .child(title("tweak-ui", cx).px(t.u(2.5)).pt(t.u(1.)))
            .child(tree)
    }
}
