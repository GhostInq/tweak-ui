use gpui_kit::{AnyView, App, Context, IntoElement, Render, Window, prelude::*};
use tweak_ui::{
    Role,
    widgets::{Press, Size, Spot, Toast, Toasts, Variant, button, hint, note, toast},
};

use super::{page, row, section, view};

const SPOTS: [(&str, &str, Spot); 6] = [
    ("top-left", "Top left", Spot::TopLeft),
    ("top-center", "Top center", Spot::TopCenter),
    ("top-right", "Top right", Spot::TopRight),
    ("bottom-left", "Bottom left", Spot::BottomLeft),
    ("bottom-center", "Bottom center", Spot::BottomCenter),
    ("bottom-right", "Bottom right", Spot::BottomRight),
];

struct Demo;

pub fn make(_: &mut Window, cx: &mut App) -> AnyView {
    view(cx, |_| Demo)
}

/// Shows `what` in the window's corner.
fn show(what: Toast, window: &mut Window, cx: &mut App) {
    if let Some(toasts) = Toasts::of(window, cx) {
        toasts.push(what, cx);
    }
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tone = |id: &'static str, label: &'static str, role: Role, what: Toast, cx: &App| {
            button(id, label, Variant::Outline, role, Size::Md, cx).on_press(move |_, w, cx| show(what.clone(), w, cx))
        };
        page(cx)
            .child(
                section("TONES", cx)
                    .child(
                        row(cx)
                            .child(tone("neutral", "Neutral", Role::Neutral, toast("Saved").description("The preset is on disk."), cx))
                            .child(tone("success", "Success", Role::Success, toast("Updated").role(Role::Success), cx))
                            .child(tone("warning", "Warning", Role::Warning, toast("Low on space").role(Role::Warning), cx))
                            .child(tone("danger", "Danger", Role::Danger, toast("Could not save").role(Role::Danger), cx))
                            .child(tone("info", "Info", Role::Info, toast("A new version is out").role(Role::Info), cx)),
                    )
                    .child(hint(
                        "A tone is its icon's color; success, warning, danger and info have a stock icon. A toast goes by itself after five seconds, and waits while the pointer or the focus is on the stack.",
                        cx,
                    )),
            )
            .child(
                section("CONTENT", cx)
                    .child(
                        row(cx)
                            .child(tone(
                                "icon",
                                "With a glyph",
                                Role::Success,
                                toast("Updated").description("Version 0.3 is installed.").icon("icons/check.svg").role(Role::Success),
                                cx,
                            ))
                            .child(tone("note", "Description only", Role::Neutral, note("A line of a description, with no title."), cx))
                            .child(tone(
                                "two",
                                "Two lines",
                                Role::Neutral,
                                note("A description that takes both lines, and goes on until it has to be cut off with an ellipsis at the end of the second."),
                                cx,
                            ))
                            .child(tone(
                                "title-two",
                                "Long title only",
                                Role::Danger,
                                toast("A title alone that is far too long for one line, so it takes a second and is cut at its end")
                                    .role(Role::Danger),
                                cx,
                            ))
                            .child(tone(
                                "long",
                                "Long title and line",
                                Role::Warning,
                                toast("A title that is far too long to fit in the card, and is cut")
                                    .description("So is its line, which never takes a second one.")
                                    .role(Role::Warning),
                                cx,
                            )),
                    )
                    .child(hint(
                        "Every toast is as tall as the others. A title or a description alone stands in the middle, in up to two lines; both stack, a line each.",
                        cx,
                    )),
            )
            .child(
                section("ACTION", cx)
                    .child(row(cx).child(tone(
                        "action",
                        "Delete",
                        Role::Neutral,
                        toast("Preset deleted").sticky().action("Undo", |_, _| {}),
                        cx,
                    )))
                    .child(hint(
                        "It stays until it is dismissed, from its button, its action or the cross. The focus goes back where it was.",
                        cx,
                    )),
            )
            .child(
                section("PLACE", cx)
                    .child(row(cx).children(SPOTS.iter().map(|&(id, label, spot)| {
                        button(id, label, Variant::Outline, Role::Neutral, Size::Md, cx).on_press(move |_, w, cx| {
                            if let Some(toasts) = Toasts::of(w, cx) {
                                toasts.place(spot, cx);
                            }
                            show(toast(label).description("The stack stands here from now on."), w, cx);
                        })
                    })))
                    .child(hint(
                        "A corner, or the middle of the top or the bottom edge. It is the window's, and it starts at the bottom right.",
                        cx,
                    )),
            )
            .child(
                section("STACK", cx)
                    .child(row(cx).child(button("many", "Show several", Variant::Outline, Role::Neutral, Size::Md, cx).on_press(
                        |_, w, cx| {
                            for at in 1..=4 {
                                show(
                                    toast(format!("Toast {at}"))
                                        .description("Older ones sit behind the newest, and open under the pointer."),
                                    w,
                                    cx,
                                );
                            }
                        },
                    )))
                    .child(hint("Five show at once; the older ones are hidden, and still run out their time.", cx)),
            )
    }
}
