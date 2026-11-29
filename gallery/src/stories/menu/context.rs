use gpui_kit::{AnyView, App, Context, IntoElement, Render, Window, prelude::*, px};
use tweak_ui::{
    Text,
    widgets::{Item, context_menu, frame, hint, text},
};

use crate::stories::{page, section, setter, view};

const COMMANDS: [&str; 4] = ["Rename", "Duplicate", "Share", "Delete"];

struct Menus {
    last: Option<usize>,
}

pub fn make(_: &mut Window, cx: &mut App) -> AnyView {
    view(cx, |_| Menus { last: None })
}

impl Render for Menus {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let on_pick = setter(cx, |this: &mut Self, at: usize| this.last = Some(at));
        let area = frame(cx).id("files").w(px(420.)).h(px(180.)).flex().items_center().justify_center().child(text(
            Text::Body,
            "Right-click anywhere here",
            cx,
        ));
        let items =
            [Item::new(COMMANDS[0]), Item::new(COMMANDS[1]), Item::new(COMMANDS[2]).disabled(true), Item::new(COMMANDS[3]).danger().rule()];
        let said = match self.last {
            Some(at) => format!("Picked: {}", COMMANDS[at]),
            None => "Nothing picked yet".into(),
        };
        page(cx).child(
            section("AT THE POINT", cx)
                .child(context_menu("File", area, items, on_pick))
                .child(text(Text::Body, said, cx))
                .child(hint(
                    "The first command has the focus; the arrows, Enter and Escape work, so does a press outside. Near the window's edge it opens to the other side of the point.",
                    cx,
                )),
        )
    }
}
