use gpui_kit::{AnyView, App, AppContext, Context, Entity, IntoElement, Render, Window, component::v_flex, prelude::*, px};
use tweak_ui::{
    Role,
    widgets::{Dialog, Dialogs, Dropdown, MenuEvent, Press, Size, Variant, button, dialog, dialog_card, hint},
};

use super::{page, row, section, view};
use crate::faces::select_face;

const OPTIONS: [&str; 4] = ["Flat", "Subtle", "Glass", "Outline"];

/// What the form's dropdown shows: kept here, as a dialog is rebuilt each frame.
struct Pick {
    current: usize,
    open: bool,
}

struct Demo {
    pick: Entity<Pick>,
}

pub fn make(_: &mut Window, cx: &mut App) -> AnyView {
    view(cx, |cx| Demo { pick: cx.new(|_| Pick { current: 0, open: false }) })
}

/// A dialog with a dropdown: its list opens over the dialog.
fn form(pick: Entity<Pick>) -> Dialog {
    dialog("Appearance", move |this, _, cx| {
        let (current, open) = (pick.read(cx).current, pick.read(cx).open);
        let weak = pick.downgrade();
        let on_event = move |event, _: &mut Window, cx: &mut App| {
            weak.update(cx, |pick, cx| {
                match event {
                    MenuEvent::Pick(at) => (pick.current, pick.open) = (at, false),
                    MenuEvent::Open(open) => pick.open = open,
                    MenuEvent::PickIn(..) => {}
                }
                cx.notify();
            })
            .ok();
        };
        let select = Dropdown::new(|label| select_face("surface", label, cx).w(px(240.)), "Surface", OPTIONS, current, on_event).open(open);
        let close = this.clone();
        dialog_card()
            .title("Appearance")
            .description("A list opened in a dialog is over the dialog, and under nothing but a tour or a tooltip.")
            .child(select)
            .actions([button("done", "Done", Variant::Solid, Role::Accent, Size::Md, cx).on_press(move |_, w, cx| close.close(w, cx))])
    })
}

/// A dialog that only its own buttons close.
fn terms() -> Dialog {
    dialog("Terms", |this, _, cx| {
        let agree = this.clone();
        dialog_card()
            .title("Terms")
            .description("Escape and a press outside do nothing: it closes only from its button.")
            .actions([button("agree", "I agree", Variant::Solid, Role::Accent, Size::Md, cx).on_press(move |_, w, cx| agree.close(w, cx))])
    })
    .persistent()
}

/// Opens `what` over the window's other dialogs.
fn open(what: Dialog, window: &mut Window, cx: &mut App) {
    if let Some(dialogs) = Dialogs::of(window, cx) {
        dialogs.open(what, window, cx);
    }
}

fn discard() -> Dialog {
    dialog("Discard draft?", |this, _, cx| {
        let (cancel, confirm) = (this.clone(), this.clone());
        dialog_card()
            .title("Discard draft?")
            .description("What you wrote is not saved anywhere else. Escape, or Keep editing, keeps it.")
            .actions([
                button("cancel", "Keep editing", Variant::Outline, Role::Neutral, Size::Md, cx)
                    .on_press(move |_, w, cx| cancel.close(w, cx)),
                button("discard", "Discard", Variant::Solid, Role::Danger, Size::Md, cx).on_press(move |_, w, cx| confirm.close(w, cx)),
            ])
    })
    .alert()
}

/// A long body: the title and the actions stay in view and the body scrolls. Enter confirms while the card has the focus.
fn long() -> Dialog {
    dialog("Release notes", |this, _, cx| {
        let close = this.clone();
        let lines = (1..=40).map(|at| hint(format!("Line {at} of a body taller than the window."), cx));
        dialog_card().title("Release notes").closable(this).children(lines).actions([button(
            "done",
            "Done",
            Variant::Solid,
            Role::Accent,
            Size::Md,
            cx,
        )
        .on_press(move |_, w, cx| close.close(w, cx))])
    })
    .on_confirm(|this, w, cx| this.close(w, cx))
}

/// A headed card that hangs from the top: its body is flush, and pads itself.
fn hung() -> Dialog {
    dialog("Settings", |this, _, cx| {
        let lines = (1..=12).map(|at| hint(format!("Row {at} of a body that may change height."), cx));
        dialog_card().headed().title("Settings").close_label("Close").closable(this).child(v_flex().p(px(16.)).children(lines))
    })
    .at_top()
}

/// A dialog that opens another over itself: `depth` is how many there are already.
fn stacked(depth: usize) -> Dialog {
    dialog(format!("Dialog {depth}"), move |this, _, cx| {
        let close = this.clone();
        dialog_card()
            .title(format!("Dialog {depth}"))
            .description("Open another over it: the ones under it lift and fade, a third deep goes. Escape closes the top one.")
            .actions([
                button("close", "Close", Variant::Outline, Role::Neutral, Size::Md, cx).on_press(move |_, w, cx| close.close(w, cx)),
                button("deeper", "Open another", Variant::Solid, Role::Accent, Size::Md, cx)
                    .on_press(move |_, w, cx| open(stacked(depth + 1), w, cx)),
            ])
    })
}

impl Render for Demo {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let pick = self.pick.clone();
        page(cx)
            .child(
                section("DIALOG", cx)
                    .child(
                        row(cx).child(
                            button("open", "Open a dialog", Variant::Outline, Role::Neutral, Size::Md, cx)
                                .on_press(|_, w, cx| open(stacked(1), w, cx)),
                        ),
                    )
                    .child(hint(
                        "Focus goes into it, Tab stays in it, Escape or a press outside closes it and the focus goes back here.",
                        cx,
                    )),
            )
            .child(
                section("ALERT", cx)
                    .child(
                        row(cx).child(
                            button("alert", "Discard the draft", Variant::Outline, Role::Danger, Size::Md, cx)
                                .on_press(|_, w, cx| open(discard(), w, cx)),
                        ),
                    )
                    .child(hint("An alert has its own role and is not closed by a press on the scrim.", cx)),
            )
            .child(
                section("PERSISTENT", cx)
                    .child(
                        row(cx).child(
                            button("terms", "Open the terms", Variant::Outline, Role::Neutral, Size::Md, cx)
                                .on_press(|_, w, cx| open(terms(), w, cx)),
                        ),
                    )
                    .child(hint("For what must be answered: neither Escape nor the scrim closes it.", cx)),
            )
            .child(
                section("LONG BODY", cx)
                    .child(
                        row(cx).child(
                            button("long", "Open release notes", Variant::Outline, Role::Neutral, Size::Md, cx)
                                .on_press(|_, w, cx| open(long(), w, cx)),
                        ),
                    )
                    .child(hint("The body scrolls between the title and the actions; the cross closes; Enter confirms while the card has the focus.", cx)),
            )
            .child(
                section("HEADED, AT THE TOP", cx)
                    .child(
                        row(cx).child(
                            button("hung", "Open settings", Variant::Outline, Role::Neutral, Size::Md, cx)
                                .on_press(|_, w, cx| open(hung(), w, cx)),
                        ),
                    )
                    .child(hint("The title sits in a bar over a rule; it hangs from a line near the top, so a body that changes height does not jump.", cx)),
            )
            .child(
                section("MENU IN A DIALOG", cx)
                    .child(
                        row(cx).child(
                            button("form", "Open a form", Variant::Outline, Role::Neutral, Size::Md, cx)
                                .on_press(move |_, w, cx| open(form(pick.clone()), w, cx)),
                        ),
                    )
                    .child(hint("A dropdown in a dialog opens over it; it does not reach the tour.", cx)),
            )
            .child(section("MOTION", cx).child(hint(
                "Tweaks, Motion: full lifts and fades the dialogs under the top one, reduced only fades them, none snaps.",
                cx,
            )))
    }
}
