use gpui_kit::{AnyView, App, Context, IntoElement, Render, Window, prelude::*};
use tweak_theme::{ACCENTS, Oklch};
use tweak_ui::{
    hsla,
    widgets::{Press, swatch},
};

use crate::stories::{page, row, section, view};

struct Swatches(usize);

pub fn make(_: &mut Window, cx: &mut App) -> AnyView {
    view(cx, |_| Swatches(0))
}

impl Render for Swatches {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        page(cx).child(section("ACCENTS", cx).child(row(cx).gap(tweak_ui::tokens(cx).u(1.5)).children(ACCENTS.iter().enumerate().map(
            |(at, &hex)| {
                swatch(("swatch", at), format!("#{hex:06X}"), hsla(Oklch::from_hex(hex).into()), at == self.0, cx).on_press(cx.listener(
                    move |this, _, _, cx| {
                        this.0 = at;
                        cx.notify();
                    },
                ))
            },
        ))))
    }
}
