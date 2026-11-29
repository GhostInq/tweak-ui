use gpui_kit::{AnyView, App, Context, IntoElement, Render, Window, prelude::*};
use tweak_ui::{
    Text, tokens,
    widgets::{Check, WithTip, checkbox, hint, text, tip},
};

use crate::stories::{labelled, page, row, section, view};

const ITEMS: [&str; 3] = ["Overlay", "Sound cues", "Auto update"];

struct Checkboxes {
    on: bool,
    items: [bool; ITEMS.len()],
}

pub fn make(_: &mut Window, cx: &mut App) -> AnyView {
    view(cx, |_| Checkboxes { on: true, items: [true, false, true] })
}

impl Render for Checkboxes {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        let count = self.items.iter().filter(|&&on| on).count();
        let all = match count {
            0 => Check::Off,
            n if n == ITEMS.len() => Check::On,
            _ => Check::Mixed,
        };
        let state = |check, label| labelled(checkbox(label, label, check, cx), label, cx);
        page(cx)
            .child(section("PLAYGROUND", cx).child(labelled(
                checkbox("playground", "Playground", self.on, cx).on_press(cx.listener(|this, _, _, cx| {
                    this.on = !this.on;
                    cx.notify();
                })),
                "Press it, or Tab to it and press Space",
                cx,
            )))
            .child(section("STATES", cx).child(
                row(cx).gap(t.u(6.)).child(state(Check::Off, "Off")).child(state(Check::On, "On")).child(state(Check::Mixed, "Mixed")),
            ))
            .child(
                section("SELECT ALL", cx)
                    .child(labelled(
                        checkbox("all", "All", all, cx).on_press(cx.listener(move |this, _, _, cx| {
                            this.items.fill(count < ITEMS.len());
                            cx.notify();
                        })),
                        "All",
                        cx,
                    ))
                    .children(ITEMS.iter().enumerate().map(|(at, &label)| {
                        labelled(
                            checkbox(label, label, self.items[at], cx).on_press(cx.listener(move |this, _, _, cx| {
                                this.items[at] = !this.items[at];
                                cx.notify();
                            })),
                            label,
                            cx,
                        )
                    })),
            )
            .child(section("TOOLTIP", cx).child(labelled(
                checkbox("tip", "With a tooltip", Check::On, cx).tip(tip("A checkbox is an element: it takes a tooltip")),
                "Hover it",
                cx,
            )))
            .child(
                section("DISABLED", cx)
                    .child(labelled(checkbox("disabled-on", "Disabled on", Check::On, cx).disabled(true), "On, no press, no focus", cx))
                    .child(labelled(checkbox("disabled-off", "Disabled off", Check::Off, cx).disabled(true), "Off", cx)),
            )
            .child(
                section("GLYPHS", cx).child(
                    row(cx)
                        .child(checkbox("glyph", "Star", Check::On, cx).glyphs("icons/star-fill.svg", "icons/minus.svg"))
                        .child(hint("`.glyphs(on, mixed)` takes the app's own svgs", cx)),
                ),
            )
            .child(text(Text::Hint, "Without `on_press` a checkbox is a look-only sample: no tab stop.", cx))
    }
}
