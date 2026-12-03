use gpui_kit::{AnyView, App, Context, IntoElement, Render, Window, div, prelude::*};
use tweak_ui::{
    Role,
    widgets::{Press, Size, Variant, badge, button, keycap, toggle},
};

use super::{page, row, section, view};

struct Buttons([bool; 3]);

pub fn make(_: &mut Window, cx: &mut App) -> AnyView {
    view(cx, |_| Buttons([true, false, false]))
}

impl Render for Buttons {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let roles = [Role::Accent, Role::Neutral, Role::Danger];
        let variants = [
            (Variant::Solid, "Solid"),
            (Variant::Soft, "Soft"),
            (Variant::Outline, "Outline"),
            (Variant::Ghost, "Ghost"),
            (Variant::Link, "Link"),
        ];
        let sizes = [(Size::Sm, "Small"), (Size::Md, "Medium"), (Size::Lg, "Large")];
        page(cx)
            .child(section("VARIANTS", cx).children(roles.iter().enumerate().map(|(r, &role)| {
                row(cx).children(
                    variants
                        .iter()
                        .enumerate()
                        .map(|(v, &(variant, name))| button(("variant", r * 4 + v), name, variant, role, Size::Md, cx)),
                )
            })))
            .child(section("SIZES", cx).child(row(cx).children(
                sizes.iter().enumerate().map(|(at, &(size, name))| button(("size", at), name, Variant::Solid, Role::Accent, size, cx)),
            )))
            .child(section("UNAVAILABLE", cx).child(row(cx).children(variants.iter().enumerate().map(|(at, &(variant, name))| {
                button(("off", at), name, variant, Role::Neutral, Size::Md, cx).on_press_unless(true, |_, _, _| {})
            }))))
            .child(section("TOGGLES", cx).child(row(cx).children(["Bold", "Italic", "Underline"].iter().enumerate().map(
                |(at, &label)| {
                    toggle(("toggle", at), label, self.0[at], Size::Md, cx).on_press(cx.listener(move |this, _, _, cx| {
                        this.0[at] = !this.0[at];
                        cx.notify();
                    }))
                },
            ))))
            .child(
                section("BADGES", cx).child(
                    row(cx).children(
                        [Role::Accent, Role::Neutral, Role::Success, Role::Warning, Role::Danger, Role::Info]
                            .map(|role| badge(format!("{role:?}"), role, cx)),
                    ),
                ),
            )
            .child(
                section("KEYCAPS", cx).child(
                    div()
                        .flex()
                        .gap(tweak_ui::tokens(cx).u(2.))
                        .children(["Cmd", "K", "Ctrl K"].iter().enumerate().map(|(at, &keys)| keycap(("key", at), keys, cx))),
                ),
            )
    }
}
