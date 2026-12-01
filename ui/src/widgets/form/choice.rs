use gpui_kit::{App, Div, ElementId, Hsla, Role as Aria, SharedString, Stateful, div, prelude::*, px};

use crate::widgets::{control::control, text::styled};
use crate::{Radius, Text, Tokens, tokens};

/// A color to pick, named `name`, ringed while picked; the caller adds `on_press`.
pub fn swatch(id: impl Into<ElementId>, name: impl Into<SharedString>, color: impl Into<Hsla>, picked: bool, cx: &App) -> Stateful<Div> {
    let ring = tokens(cx).color.text_1;
    let face = div()
        .id(id)
        .size(px(26.))
        .flex_none()
        .p(px(3.))
        .rounded(px(13.))
        .border_2()
        .border_color(if picked { ring } else { ring.opacity(0.) })
        .cursor_pointer()
        .aria_toggled(picked.into())
        .child(div().size_full().rounded(px(9.)).bg(color.into()));
    control(face, Aria::RadioButton, name, cx)
}

/// An option's box: `lit` is its fill and ink, else it is muted.
pub(super) fn cell(text: impl Into<SharedString>, lit: Option<(Hsla, Hsla)>, t: &Tokens) -> Div {
    styled(div(), Text::Tag, t)
        .flex()
        .justify_center()
        .items_center()
        .px(t.u(3.))
        .rounded(t.radius(Radius::Sm))
        .map(|cell| match lit {
            Some((fill, ink)) => cell.bg(fill).text_color(ink),
            None => cell.text_color(t.color.text_2),
        })
        .child(text.into())
}
