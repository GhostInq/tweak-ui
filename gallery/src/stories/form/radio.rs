use gpui_kit::{AnyView, App, Context, IntoElement, Render, Window, prelude::*};
use tweak_ui::widgets::radio_group;

use crate::stories::{page, section, setter, view};

const QUALITY: [&str; 3] = ["Low", "Medium", "High"];

struct Radios {
    quality: usize,
    side: usize,
}

pub fn make(_: &mut Window, cx: &mut App) -> AnyView {
    view(cx, |_| Radios { quality: 1, side: 0 })
}

impl Render for Radios {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        page(cx)
            .child(section("VERTICAL", cx).child(radio_group(
                "quality",
                "Quality",
                QUALITY,
                self.quality,
                setter(cx, |this: &mut Self, at| this.quality = at),
            )))
            .child(
                section("HORIZONTAL", cx)
                    .child(radio_group("side", "Side", QUALITY, self.side, setter(cx, |this: &mut Self, at| this.side = at)).horizontal()),
            )
    }
}
