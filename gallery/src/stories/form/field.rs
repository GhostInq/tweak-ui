use gpui_kit::{AnyView, App, AppContext, Context, Entity, IntoElement, Render, Window, component::input::InputState, prelude::*, px};
use tweak_ui::widgets::{field, text_field};

use crate::stories::{page, section, view};

/// One state for each sample: two fields on one state would share a caret and a tab stop.
struct Fields {
    plain: Entity<InputState>,
    hinted: Entity<InputState>,
    required: Entity<InputState>,
    wrong: Entity<InputState>,
}

pub fn make(window: &mut Window, cx: &mut App) -> AnyView {
    view(cx, |cx| Fields {
        plain: cx.new(|cx| InputState::new(window, cx).placeholder("Player")),
        hinted: cx.new(|cx| InputState::new(window, cx).placeholder("123456")),
        required: cx.new(|cx| InputState::new(window, cx).placeholder("Player")),
        wrong: cx.new(|cx| InputState::new(window, cx).default_value("not an address")),
    })
}

impl Render for Fields {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        page(cx)
            .child(section("CAPTION", cx).child(field("Name").child(text_field(&self.plain, "Name").w(px(280.)))))
            .child(
                section("HINT", cx)
                    .child(field("Code").hint("Six digits, from the app").child(text_field(&self.hinted, "Code").w(px(280.)))),
            )
            .child(section("REQUIRED", cx).child(field("Name").required().child(text_field(&self.required, "Name").w(px(280.)))))
            .child(
                section("ERROR", cx).child(
                    field("Email")
                        .required()
                        .hint("Never shown: the error takes its place")
                        .error("Not an email address")
                        .child(text_field(&self.wrong, "Email").w(px(280.))),
                ),
            )
    }
}
