use gpui_kit::{AnyView, App, Context, IntoElement, Render, Window, prelude::*, px};
use tweak_ui::{
    Role,
    widgets::{Press, Size, Variant, badge, button, hint, separator, tabs, toolbar},
};

use crate::stories::{page, section, setter, view};

const PAGES: [&str; 3] = ["General", "Shortcuts", "About"];
const SECTIONS: [&str; 4] = ["Appearance", "Language", "Updates", "About"];

struct Pages {
    top: usize,
    rail: usize,
}

pub fn make(_: &mut Window, cx: &mut App) -> AnyView {
    view(cx, |_| Pages { top: 0, rail: 0 })
}

fn tool(id: &'static str, name: &'static str, cx: &App) -> impl IntoElement {
    button(id, name, Variant::Ghost, Role::Neutral, Size::Sm, cx).on_press(|_, _, _| {})
}

impl Render for Pages {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rail = tabs("rail", "Settings", SECTIONS, self.rail, setter(cx, |this: &mut Self, at| this.rail = at))
            .vertical()
            .w(px(200.))
            .badge(2, "1 update", badge("1", Role::Accent, cx));
        page(cx)
            .child(
                section("TABS", cx).child(tabs("pages", "Pages", PAGES, self.top, setter(cx, |this: &mut Self, at| this.top = at))).child(
                    hint(format!("The {} page: the panel is the caller's, by the current index.", PAGES[self.top].to_lowercase()), cx),
                ),
            )
            .child(
                section("TOOLBAR", cx)
                    .child(
                        toolbar("tools", "Text tools", cx)
                            .child(tool("bold", "Bold", cx))
                            .child(tool("italic", "Italic", cx))
                            .child(separator(cx))
                            .child(tool("link", "Link", cx))
                            .child(tool("code", "Code", cx)),
                    )
                    .child(hint("Tab walks every control; Left and Right do too, wrapping at the ends, and never leave the row.", cx)),
            )
            .child(
                section("RAIL", cx)
                    .child(rail)
                    .child(hint("Down the side: Up and Down pick, and a tab may end with a badge, which assistive tech reads too.", cx)),
            )
    }
}
