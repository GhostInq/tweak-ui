//! Text on one line that is cut with an ellipsis where its box is too narrow, and says all of it in a tip, only then.

use gpui_kit::{
    App, Div, ElementId, FontWeight, IntoElement, Role as Aria, SharedString, Stateful, Styled, StyledText, Window, base::StyledExt, div,
    phi, prelude::*, px,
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

/// A key or a chord: shrinks with its row, its text cut, and keeps its own height in a row that stretches its items;
/// made taller (a text field's side with `.h_full()`), its text stays centered.
pub fn keycap(id: impl Into<ElementId>, text: impl Into<SharedString>, cx: &App) -> Clipped {
    let t = tokens(cx);
    clipped(id, Text::Tag, text)
        .flex()
        .flex_col()
        .justify_center()
        .self_center()
        .min_w_0()
        .px(px(6.))
        .py(px(3.))
        // A cap is as tall in every style, whatever its role's line.
        .line_height(phi())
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

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc};

    use gpui_kit::{Bounds, Context, IntoElement, Pixels, Render, Window, base::ElementExt, div, prelude::*, px, relative};

    use super::{clipped, keycap};
    use crate::{
        Role, Text,
        testing::{app, draw, window_of},
        widgets::{Size, Variant, pressable},
    };

    type Seen = Rc<Cell<Bounds<Pixels>>>;

    /// Two buttons in a 310 px row, as a card's foot has them: the first at most half of it with a key, the second the rest.
    struct Foot(Seen, Seen);

    const LONG: &str = "Pseudo-localized words that run far longer than any button";

    impl Render for Foot {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let (first, second) = (self.0.clone(), self.1.clone());
            let found = pressable("first", "First", Variant::Outline, Role::Neutral, Size::Sm, cx)
                .flex_none()
                .max_w(relative(0.5))
                .px(px(10.))
                .child(clipped("first-label", Text::Label, LONG).min_w_0())
                .child(keycap("first-key", "M", cx))
                .on_prepaint(move |bounds, _, _| first.set(bounds));
            let teleport = pressable("second", "Second", Variant::Solid, Role::Accent, Size::Sm, cx)
                .flex_1()
                .min_w_0()
                .child(clipped("second-label", Text::Label, LONG).min_w_0())
                .on_prepaint(move |bounds, _, _| second.set(bounds));
            div().flex().flex_col().items_start().child(div().w(px(310.)).flex().gap(px(8.)).child(found).child(teleport))
        }
    }

    #[test]
    fn buttons_with_words_too_long_stay_in_their_row_the_first_within_its_half() {
        let (first, second): (Seen, Seen) = Default::default();
        let mut cx = app();
        let window = window_of(&mut cx, {
            let (first, second) = (first.clone(), second.clone());
            move |_| Foot(first, second)
        });
        draw(&mut cx, window);
        draw(&mut cx, window);
        let (first, second) = (first.get(), second.get());
        assert!(f32::from(first.size.width) <= 155.5, "at most half: {first:?}");
        assert!(f32::from(second.right() - first.left()) <= 310.5, "inside the row: {first:?} {second:?}");
    }
}
