//! Text on one line that is cut with an ellipsis where its box is too narrow, and says all of it in a tip, only then.

use gpui_kit::{
    App, Div, ElementId, FontWeight, IntoElement, Role as Aria, SharedString, Stateful, Styled, StyledText, Window, base::StyledExt, div,
    prelude::*, px,
};

use crate::{
    Radius, Text, tokens,
    widgets::{
        control::ring,
        forward::{bare, element},
        text::styled,
        tip::{WithTip, tip},
    },
};

/// `content` in `role`, cut where its box is too narrow (`min_w_0`, a width or a flex item that shrinks): the whole of it
/// is the tip of the part that shows, while it is cut, and there is none while it fits. `id` is the tip's key: its own under
/// its nearest ancestor with an id (another with it there takes its tip), not only among its siblings.
#[derive(IntoElement)]
pub struct Clipped {
    role: Text,
    content: SharedString,
    root: Stateful<Div>,
}

pub fn clipped(id: impl Into<ElementId>, role: Text, content: impl Into<SharedString>) -> Clipped {
    Clipped { root: div().id(id), role, content: content.into() }
}

element!(Clipped, root, stateful);

impl RenderOnce for Clipped {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { role, content, root } = self;
        let (root, style) = bare(root);
        let text = StyledText::new(content.clone());
        let layout = text.layout().clone();
        styled(root, role, tokens(cx)).truncate().refine_style(&style).child(text).tip(tip(content).if_cut(layout))
    }
}

/// A key or a chord: shrinks with its row, its text cut; made taller (a text field's side), its text stays centered.
pub fn keycap(id: impl Into<ElementId>, text: impl Into<SharedString>, cx: &App) -> Clipped {
    let t = tokens(cx);
    clipped(id, Text::Tag, text)
        .flex()
        .flex_col()
        .justify_center()
        .min_w_0()
        .px(px(6.))
        .py(px(3.))
        .font_weight(FontWeight::MEDIUM)
        .rounded(t.radius(Radius::Sm))
        .border_1()
        .border_color(t.color.stroke_2)
        .bg(t.color.hover.opacity(0.4))
        .text_color(t.color.text_2)
}

/// A `keycap` that binds a key when pressed: a button named `name`, with a ring, a pointer and a stronger border
/// under it. Its press is `on_press`.
pub fn keycap_button(id: impl Into<ElementId>, text: impl Into<SharedString>, name: impl Into<SharedString>, cx: &App) -> Clipped {
    let stroke = tokens(cx).color.stroke_3;
    ring(keycap(id, text, cx).role(Aria::Button).aria_label(name), false, cx)
        .cursor_pointer()
        .hover(move |style| style.border_color(stroke))
}
