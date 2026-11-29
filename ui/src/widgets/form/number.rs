use gpui_kit::base::StyledExt;
use gpui_kit::{
    App, Div, Entity, IntoElement, RenderOnce, SharedString, Stateful, TextAlign, Window,
    base::{Button, NumberInput as Stepper},
    component::input::{Input, InputState},
    div,
    prelude::*,
    px,
};

use super::{input, input::Edits};
use crate::{
    Radius, Text, tokens,
    widgets::{
        Size,
        button::glyph,
        forward::{bare, dress, element},
        icon,
        surface::frame,
    },
    words::words,
};

const GLYPH: f32 = 12.;
const WIDTH: f32 = 120.;

/// A number field over `state`, `-` and `+` at its sides, named `name`, 120 px wide unless `.w(..)` says. The state is
/// the caller's, as a text field's is: `InputState::new(..).step(1.).min(0.).max(100.)`, `default_value` for the first.
/// Up and Down step it, the keys it takes are digits, and it clamps to its range on a step and on blur; its text is the
/// value, and a `Change` event says when it moved. The buttons take no focus: the field keeps it.
#[derive(IntoElement)]
pub struct NumberInput {
    state: Entity<InputState>,
    name: SharedString,
    glyphs: (&'static str, &'static str),
    edits: Edits<Input>,
    root: Stateful<Div>,
}

pub fn number_input(state: &Entity<InputState>, name: impl Into<SharedString>) -> NumberInput {
    let root = div().id(("number-input", state.entity_id()));
    NumberInput { state: state.clone(), name: name.into(), glyphs: (glyph::MINUS, glyph::PLUS), edits: Edits::default(), root }
}

impl NumberInput {
    /// The svgs of `-` and `+`, paths in the app's assets, over the stock minus and plus.
    pub fn glyphs(mut self, minus: &'static str, plus: &'static str) -> Self {
        self.glyphs = (minus, plus);
        self
    }

    /// `edit` on the text editor after the kit's options: any `Input` option, the caller's last word. The buttons are not
    /// the editor's. Called in order.
    pub fn editor(mut self, edit: impl FnOnce(Input) -> Input + 'static) -> Self {
        self.edits.push(edit);
        self
    }
}

element!(NumberInput, root, stateful);

impl RenderOnce for NumberInput {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { state, name, glyphs, edits, root } = self;
        let (root, style) = bare(root);
        let (t, words) = (tokens(cx), words(cx));
        let c = t.color;
        let sizing = t.character.controls[Size::Md as usize];
        // The buttons sit inside the frame's border, so their outer corners are a pixel tighter.
        let inside = (t.radius(Radius::Base) - px(1.)).max(px(0.));
        let side = move |button: Button, label: SharedString, path: &'static str| {
            button
                .accessibility_label(label)
                .flex()
                .items_center()
                .justify_center()
                .w(px(sizing.height))
                .h_full()
                .hover(move |style| style.bg(c.hover))
                .child(icon(path, GLYPH, c.text_2))
        };
        dress(root, frame(cx)).w(px(WIDTH)).h(px(sizing.height)).refine_style(&style).child(
            Stepper::new(&state)
                .size_full()
                .accessibility_label(name)
                .decrement_button(move |button| side(button, words.decrease, glyphs.0).rounded_l(inside))
                .input(edits.apply(input(&state, Text::Field, cx).h_full().text_align(TextAlign::Center)))
                .increment_button(move |button| side(button, words.increase, glyphs.1).rounded_r(inside)),
        )
    }
}
