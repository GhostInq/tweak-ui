use gpui_kit::{AnyView, App, AppContext, Context, Entity, IntoElement, Render, Window, component::input::InputState, prelude::*, px};
use tweak_ui::widgets::{hint, number_input};

use crate::{
    icons,
    stories::{page, section, view},
};

struct Numbers {
    whole: Entity<InputState>,
    halves: Entity<InputState>,
    wide: Entity<InputState>,
}

pub fn make(window: &mut Window, cx: &mut App) -> AnyView {
    view(cx, |cx| Numbers {
        whole: cx.new(|cx| InputState::new(window, cx).step(1.).min(0.).max(100.).default_value("30")),
        halves: cx.new(|cx| InputState::new(window, cx).step(0.5).min(0.).max(10.).default_value("2.5")),
        wide: cx.new(|cx| InputState::new(window, cx).step(1.).min(0.).max(100.).default_value("30")),
    })
}

impl Render for Numbers {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        page(cx)
            .child(
                section("WHOLE", cx)
                    .child(number_input(&self.whole, "Count"))
                    .child(hint("0 to 100; Up and Down step it, a bad key is not taken", cx)),
            )
            .child(section("HALVES", cx).child(number_input(&self.halves, "Halves")))
            .child(
                section("WIDTH AND GLYPHS", cx)
                    .child(number_input(&self.wide, "Wide").w(px(200.)).glyphs(icons::CHEVRON_DOWN, icons::CHEVRON_UP)),
            )
    }
}
