use gpui_kit::{
    App, Entity, TextTransform,
    component::input::{Input, InputState},
    prelude::*,
};

use crate::{Text, tokens, widgets::text::typeset};

/// A text field without a face, for a `well`: the role's family and size, never its case or tracking, which the
/// caret would not follow.
pub fn input(state: &Entity<InputState>, role: Text, cx: &App) -> Input {
    caret_safe(Input::new(state).appearance(false), role, cx)
}

/// What a caller does to an editor the kit builds (`.editor(..)`), run in order after the kit's own options.
pub(super) struct Edits<E>(Vec<Box<dyn FnOnce(E) -> E>>);

impl<E> Default for Edits<E> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<E> Edits<E> {
    pub(super) fn push(&mut self, edit: impl FnOnce(E) -> E + 'static) {
        self.0.push(Box::new(edit));
    }

    pub(super) fn apply(self, editor: E) -> E {
        self.0.into_iter().fold(editor, |editor, edit| edit(editor))
    }
}

/// `editor` in `role`'s family and size and no padding of its own: the one policy of every text field.
pub(super) fn caret_safe<E: Styled>(editor: E, role: Text, cx: &App) -> E {
    let t = tokens(cx);
    let face = t.character.of_text(role);
    typeset(editor.px_0(), face, t).text_size(t.text(face.size)).letter_spacing(0.).text_transform(TextTransform::None)
}
