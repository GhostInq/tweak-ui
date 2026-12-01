use gpui_kit::{App, Div, ElementId, InteractiveElement, ParentElement, SharedString, Stateful, Styled, div, px};

use crate::{
    Text, tokens,
    widgets::{Size, button::glyph, frame, icon, text::styled},
};

/// A `Dropdown`'s trigger as a select: the current label, cut to fit, and a chevron, in a `frame` at the medium height.
/// A text style the caller sets on it reaches the label.
pub fn select(id: impl Into<ElementId>, label: impl Into<SharedString>, cx: &App) -> Stateful<Div> {
    let t = tokens(cx);
    styled(frame(cx), Text::Field, t)
        .id(id)
        .h(px(t.character.controls[Size::Md as usize].height))
        .flex()
        .items_center()
        .justify_between()
        .gap(t.u(2.))
        .px(t.u(2.5))
        .cursor_pointer()
        .child(div().min_w_0().truncate().child(label.into()))
        .child(icon(glyph::CHEVRON_DOWN, 11., t.color.text_3))
}
