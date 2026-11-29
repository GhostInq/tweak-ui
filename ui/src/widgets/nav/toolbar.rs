use gpui_kit::{App, ElementId, SharedString, Styled, base::Toolbar, div, prelude::*, px};

use crate::tokens;

/// A row of controls that the arrow keys walk, left and right, wrapping at the ends; Tab walks them too. `name` says what
/// the row is for. Its items are any controls, as each keeps its own press and name.
pub fn toolbar(id: impl Into<ElementId>, name: impl Into<SharedString>, cx: &App) -> Toolbar {
    Toolbar::new(id).aria_label(name).flex().items_center().gap(tokens(cx).u(1.))
}

/// A hairline between groups of a horizontal toolbar.
pub fn separator(cx: &App) -> gpui_kit::Div {
    div().w(px(1.)).h(tokens(cx).u(5.)).mx(tokens(cx).u(1.)).flex_none().bg(tokens(cx).color.stroke_2)
}
