use gpui_kit::base::StyledExt;
use gpui_kit::{AnyElement, App, Div, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div, prelude::*, px};

use crate::{
    Text, tokens,
    widgets::{
        forward::{bare, element},
        hint, name, text,
    },
};

/// A caption over its control, and under it a hint or, instead, an error. It only draws: the control keeps its own name
/// and focus (a press on the caption does not reach it), and the caller decides what is an error.
#[derive(IntoElement)]
pub struct Field {
    label: SharedString,
    note: Option<SharedString>,
    error: Option<SharedString>,
    required: bool,
    children: Vec<AnyElement>,
    root: Div,
}

pub fn field(label: impl Into<SharedString>) -> Field {
    Field { label: label.into(), note: None, error: None, required: false, children: Vec::new(), root: div() }
}

impl Field {
    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.note = Some(hint.into());
        self
    }

    /// Shown in the danger tone in place of the hint.
    pub fn error(mut self, error: impl Into<SharedString>) -> Self {
        self.error = Some(error.into());
        self
    }

    /// Marks the caption with a star.
    pub fn required(mut self) -> Self {
        self.required = true;
        self
    }
}

impl ParentElement for Field {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

element!(Field, root);

impl RenderOnce for Field {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { label, note, error, required, children, root } = self;
        let (root, style) = bare(root);
        let t = tokens(cx);
        let danger = t.color.danger.ink;
        let message = match (error, note) {
            (Some(error), _) => Some(text(Text::Hint, error, cx).text_color(danger)),
            (None, Some(note)) => Some(hint(note, cx)),
            (None, None) => None,
        };
        root.flex()
            .flex_col()
            .gap(t.u(1.5))
            .child(
                div()
                    .flex()
                    .gap(px(3.))
                    .child(name(label, cx))
                    .when(required, |caption| caption.child(text(Text::Name, "*", cx).text_color(danger))),
            )
            .children(children)
            .children(message)
            .refine_style(&style)
    }
}
