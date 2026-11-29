use std::time::Duration;

use gpui_kit::{AnyView, App, Context, IntoElement, Render, Window, div, prelude::*, px};
use tweak_ui::{
    Role, Text, tokens,
    widgets::{Side, Size, Variant, WithTip, button, clipped, hint, keycap, tip},
};

use super::{page, row, section, view};

struct Tooltips;

pub fn make(_: &mut Window, cx: &mut App) -> AnyView {
    view(cx, |_| Tooltips)
}

impl Render for Tooltips {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        let sample = |id: &'static str, label: &'static str, tip| button(id, label, Variant::Outline, Role::Neutral, Size::Md, cx).tip(tip);
        page(cx)
            .child(
                section("SIDES", cx).child(
                    row(cx)
                        .child(sample("top", "Top", tip("Above, the default").side(Side::Top)))
                        .child(sample("right", "Right", tip("To the right").side(Side::Right)))
                        .child(sample("bottom", "Bottom", tip("Below").side(Side::Bottom)))
                        .child(sample("left", "Left", tip("To the left").side(Side::Left))),
                ),
            )
            .child(
                section("SWITCHING", cx)
                    .child(
                        row(cx).gap(t.u(1.)).children(
                            ["Open", "Save", "Share", "Delete"]
                                .map(|label| sample(label, label, tip(format!("{label}: the next one shows at once, after the first")))),
                        ),
                    )
                    .child(hint("Rest on one, then move to the next within a moment: no second wait.", cx)),
            )
            .child(section("DELAY", cx).child(
                row(cx).child(sample("instant", "Instant", tip("No delay").delay(Duration::ZERO))).child(sample(
                    "slow",
                    "Slow",
                    tip("Two seconds").delay(Duration::from_secs(2)),
                )),
            ))
            .child(
                section("CUT TEXT", cx)
                    .child(row(cx).children([80., 170., 340.].map(|width| {
                        div().w(px(width)).child(
                            clipped(("name", width as usize), Text::Body, "Annual report: the long version, with appendices")
                                .text_color(t.color.text_1),
                        )
                    })))
                    .child(
                        row(cx).child(div().w(px(56.)).child(keycap("long", "Ctrl Shift Alt K", cx))).child(keycap("short", "Ctrl K", cx)),
                    )
                    .child(hint("The same name in three widths, and a long chord: the tip is the whole text, only where it is cut.", cx)),
            )
            .child(
                section("AT AN EDGE", cx)
                    .child(div().flex().justify_end().child(sample(
                        "edge",
                        "Right edge",
                        tip("Prefers the right, flips to the left").side(Side::Right),
                    )))
                    .child(hint(
                        "A side is a preference: it flips to the opposite side, and shifts into the window, when it does not fit.",
                        cx,
                    )),
            )
    }
}
