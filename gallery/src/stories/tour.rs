use gpui_kit::{Action, AnyView, App, Context, IntoElement, Render, Window, prelude::*};
use tweak_ui::{
    Role, tokens,
    widgets::{Press, Size, Variant, anchor, button, checkbox, hint, panel, tabs},
};

use crate::{
    app::StartTour,
    stories::{labelled, page, section, setter, view},
    tours::anchor as target,
};

const PAGES: [&str; 3] = ["General", "Shortcuts", "About"];

struct TourPage {
    checked: bool,
    count: u32,
    tab: usize,
}

pub fn make(_: &mut Window, cx: &mut App) -> AnyView {
    view(cx, |_| TourPage { checked: false, count: 0, tab: 0 })
}

impl Render for TourPage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let t = tokens(cx);
        let samples = panel(cx)
            .p(t.u(4.))
            .flex()
            .flex_col()
            .items_start()
            .gap(t.u(4.))
            .child(anchor(
                target::CHECK,
                labelled(
                    checkbox("tour-check", "Check me", self.checked, cx).on_press(cx.listener(|this, _, _, cx| {
                        this.checked = !this.checked;
                        cx.notify();
                    })),
                    "Check me",
                    cx,
                ),
            ))
            .child(anchor(
                target::COUNT,
                button("tour-count", format!("Pressed {}", self.count), Variant::Soft, Role::Accent, Size::Md, cx).on_press(cx.listener(
                    |this, _, _, cx| {
                        this.count += 1;
                        cx.notify();
                    },
                )),
            ))
            .child(anchor(target::TABS, tabs("tour-tabs", "Pages", PAGES, self.tab, setter(cx, |this: &mut Self, at| this.tab = at))));
        page(cx)
            .child(
                section("RUNNER", cx)
                    .child(
                        button("tour-start", "Start the tour", Variant::Solid, Role::Accent, Size::Md, cx)
                            .on_press(|_, window, cx| window.dispatch_action(StartTour.boxed_clone(), cx)),
                    )
                    .child(hint("A tour is data: steps over anchors. The app's guide says what holds and what to say.", cx)),
            )
            .child(section("SAMPLES", cx).child(anchor(target::SAMPLES, samples)))
    }
}
