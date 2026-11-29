use gpui_kit::{
    AnyView, App, AppContext, Context, Entity, IntoElement, Render, Styled, Window, component::input::TextareaState, prelude::*, px,
};
use tweak_ui::widgets::{field, textarea};

use crate::stories::{page, section, view};

struct Areas {
    empty: Entity<TextareaState>,
    filled: Entity<TextareaState>,
    boxed: Entity<TextareaState>,
}

pub fn make(window: &mut Window, cx: &mut App) -> AnyView {
    view(cx, |cx| Areas {
        empty: cx.new(|cx| TextareaState::new(window, cx).auto_grow(3, 8).placeholder("Say what happened")),
        filled: cx
            .new(|cx| TextareaState::new(window, cx).auto_grow(3, 8).default_value("It grows with its text,\nfrom three rows to eight.")),
        boxed: cx.new(|cx| TextareaState::new(window, cx).auto_grow(3, 8).placeholder("Notes")),
    })
}

/// A control 360 px wide: the kit's controls take layout styles themselves.
fn wide<E: Styled>(child: E) -> E {
    child.w(px(360.))
}

impl Render for Areas {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        page(cx)
            .child(section("EMPTY", cx).child(wide(textarea(&self.empty, "Report", cx))))
            .child(section("FILLED", cx).child(wide(textarea(&self.filled, "Notes", cx))))
            .child(section("IN A FIELD", cx).child(wide(field("Notes").hint("Markdown is not read").child(textarea(
                &self.boxed,
                "Notes",
                cx,
            )))))
    }
}
