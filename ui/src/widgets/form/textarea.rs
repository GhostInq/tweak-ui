use gpui_kit::{
    App, Div, Entity, SharedString,
    component::input::{Textarea, TextareaState},
    prelude::*,
};

use super::input::caret_safe;
use crate::{Text, tokens, widgets::frame};

/// A multi-line field named `name` in a frame, over the caller's `state`, as a text field's is: `TextareaState::new(..)`
/// with `.auto_grow(min_rows, max_rows)` for one that grows with its text.
pub fn textarea(state: &Entity<TextareaState>, name: impl Into<SharedString>, cx: &App) -> Div {
    let editor = caret_safe(Textarea::new(state).appearance(false).aria_label(name), Text::Field, cx);
    let t = tokens(cx);
    frame(cx).w_full().px(t.u(3.)).py(t.u(2.)).child(editor)
}
