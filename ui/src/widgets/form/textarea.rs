use gpui_kit::{
    AnyElement, App, Div, Entity, IntoElement, RenderOnce, SharedString, Stateful, Window,
    base::StyledExt,
    component::{
        Sizable,
        input::{Textarea as Editor, TextareaState},
    },
    div,
    prelude::*,
};

use super::input::{Edits, caret_safe};
use crate::{
    Text, tokens,
    widgets::{
        forward::{bare, dress, element},
        frame,
    },
};

/// A multi-line field named `name` in a frame, over the caller's `state`, as a text field's is: `TextareaState::new(..)`
/// with `.auto_grow(min_rows, max_rows)` for one that grows with its text. Any option of gpui-component's `Textarea`
/// (read-only, disabled, a context menu, a paste handler) is `.editor(..)`'s.
#[derive(IntoElement)]
pub struct Textarea {
    state: Entity<TextareaState>,
    name: SharedString,
    edits: Edits<Editor>,
    children: Vec<AnyElement>,
    root: Stateful<Div>,
}

pub fn textarea(state: &Entity<TextareaState>, name: impl Into<SharedString>, _: &App) -> Textarea {
    let root = div().id(("textarea", state.entity_id()));
    Textarea { state: state.clone(), name: name.into(), edits: Edits::default(), children: Vec::new(), root }
}

impl Textarea {
    /// `edit` on the editor after the kit's options: any `Textarea` option, the caller's last word. Called in order.
    pub fn editor(mut self, edit: impl FnOnce(Editor) -> Editor + 'static) -> Self {
        self.edits.push(edit);
        self
    }
}

element!(Textarea, root, stateful);

/// What is added goes after the editor, inside the frame.
impl ParentElement for Textarea {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl RenderOnce for Textarea {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { state, name, edits, children, root } = self;
        let (root, style) = bare(root);
        let t = tokens(cx);
        // The editor pads itself by its size, 10 px by 8 at the default: the smallest leaves 4 by 0, and the frame adds the
        // rest, so the text sits where a text field's does.
        let editor = edits.apply(caret_safe(Editor::new(&state).xsmall().appearance(false).aria_label(name), Text::Field, cx));
        dress(root, frame(cx)).w_full().px(t.u(2.)).py(t.u(1.75)).refine_style(&style).child(editor).children(children)
    }
}
