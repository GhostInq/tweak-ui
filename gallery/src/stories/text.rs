use gpui_kit::{AnyView, App, Context, IntoElement, Render, Window, div, prelude::*, px};
use tweak_ui::{
    Text, tokens,
    widgets::{hint, markdown, text},
};

use super::{page, section, view};

const NOTES: &str = "# What is new\n\nA **soft** theme, and `Code` in its own role. See [the notes](https://example.com).\n\n## Fixed\n\n- Toasts wait while the pointer is on them\n- Dialogs scroll their body\n\n> A quote sits apart from the text.\n\n```\nlet tip = tip(\"A cut text\");\n```";

const ROLES: [Text; 15] = [
    Text::Eyebrow,
    Text::Meta,
    Text::Tag,
    Text::Field,
    Text::Hint,
    Text::Body,
    Text::Name,
    Text::Label,
    Text::Heading,
    Text::Lead,
    Text::Title,
    Text::Headline,
    Text::Display,
    Text::Figure,
    Text::Code,
];

/// A script and a line in it: what a font may lack.
const SCRIPTS: [(&str, &str); 3] =
    [("Latin", "Pack my box with five dozen liquor jugs"), ("Cyrillic", "Щоб жити, треба працювати"), ("Han", "你好，世界")];

struct Roles;

pub fn make(_: &mut Window, cx: &mut App) -> AnyView {
    view(cx, |_| Roles)
}

impl Render for Roles {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        page(cx)
            .child(section("ROLES", cx).children(ROLES.iter().map(|&role| {
                div()
                    .flex()
                    .items_baseline()
                    .gap(t.u(4.))
                    .child(div().w(px(90.)).flex_none().child(hint(format!("{role:?}"), cx)))
                    .child(text(role, "The quick brown fox 1,234", cx).text_color(t.color.text_1))
            })))
            .child(
                section("SCRIPTS", cx)
                    .children(SCRIPTS.iter().map(|&(script, sample)| {
                        div()
                            .flex()
                            .items_baseline()
                            .gap(t.u(4.))
                            .child(div().w(px(90.)).flex_none().child(hint(script, cx)))
                            .child(text(Text::Body, sample, cx).text_color(t.color.text_1))
                    }))
                    .child(hint("A glyph the font lacks takes the first family of the theme's `fallbacks` that has it, in each role and each field.", cx)),
            )
            .child(
                section("MARKDOWN", cx)
                    .child(div().w(px(420.)).child(markdown("notes", NOTES, cx)))
                    .child(hint("The body role, its headings from the roles above it, links in the accent, code over a well; the mouse selects it. A link is the caller's.", cx)),
            )
    }
}
