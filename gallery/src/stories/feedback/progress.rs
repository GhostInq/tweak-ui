use gpui_kit::{AnyView, App, Context, IntoElement, Render, Window, prelude::*, px};
use tweak_ui::{
    Role, tokens,
    widgets::{Press, Progress, Size, Variant, button, hint, progress},
};

use crate::stories::{page, row, section, view};

struct Progresses(f32);

pub fn make(_: &mut Window, cx: &mut App) -> AnyView {
    view(cx, |_| Progresses(0.4))
}

impl Render for Progresses {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        let wide = |bar: Progress| bar.w(px(320.));
        let step = |label: &'static str, by: f32, cx: &Context<Self>| {
            button(label, label, Variant::Outline, Role::Neutral, Size::Sm, cx).on_press(cx.listener(move |this, _, _, cx| {
                this.0 = (this.0 + by).clamp(0., 1.);
                cx.notify();
            }))
        };
        page(cx)
            .child(section("PLAYGROUND", cx).child(wide(progress("playground", "Download", self.0))).child(
                row(cx).child(step("Less", -0.1, cx)).child(step("More", 0.1, cx)).child(hint(format!("{:.0}%", self.0 * 100.), cx)),
            ))
            .child(
                section("STATES", cx)
                    .gap(t.u(3.))
                    .children([0., 0.25, 0.6, 1.].map(|value| wide(progress(("state", (value * 100.) as usize), "State", value)))),
            )
            .child(
                section("PARTS", cx)
                    .child(wide(progress("parts", "Storage", 0.).parts([
                        (0.34, t.color.series[0]),
                        (0.18, t.color.series[1]),
                        (0.12, t.color.series[2]),
                        (0.08, t.color.series[3]),
                    ])))
                    .child(hint("A whole in parts, each in its own color of the theme's series; what is left is the track.", cx)),
            )
            .child(
                section("WAITING", cx)
                    .child(wide(progress("waiting", "Working", 0.).indeterminate()))
                    .child(hint("An end not known: a segment crosses to and fro; still in the middle when motion is not full.", cx)),
            )
            .child(
                section("TONES", cx).children(
                    [Role::Accent, Role::Success, Role::Warning, Role::Danger, Role::Info]
                        .map(|role| wide(progress(format!("{role:?}"), "Tone", 0.6).role(role))),
                ),
            )
    }
}
