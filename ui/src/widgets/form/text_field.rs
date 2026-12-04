use gpui_kit::base::StyledExt;
use gpui_kit::{
    AbsoluteLength, AnyElement, App, DefiniteLength, Div, Entity, IntoElement, Length, MouseButton, Pixels, RenderOnce, SharedString,
    Stateful, StyleRefinement, Toggled, Window,
    component::input::{Input, InputState},
    div,
    prelude::*,
    px,
};

use super::{input, input::Edits};
use crate::{
    Text, tokens,
    widgets::{
        Press, Size,
        button::glyph,
        control::DISABLED,
        forward::{bare, dress, element},
        icon, icon_button,
        surface::frame,
        text::text,
    },
    words::words,
};

/// A one-line text field over `state`, named `name`, at the style's medium height unless `.h(..)` says. A side sits in a
/// cell as tall as the field less its border and an inset above and below, at least as wide, and that inset from the side
/// edge and the text: a glyph or an icon there is as far from the side edge as from the top and bottom, and a keycap or a
/// button fills its cell with `.h_full()`. The cells follow a height, minimum or maximum in px or rems; under another
/// (`h_full`), the medium height. A press anywhere on the field focuses the text.
#[derive(IntoElement)]
pub struct TextField {
    state: Entity<InputState>,
    name: SharedString,
    leading: Option<AnyElement>,
    prefix: Option<SharedString>,
    trailing: Option<AnyElement>,
    reveal: bool,
    dense: bool,
    disabled: bool,
    edits: Edits<Input>,
    root: Stateful<Div>,
}

pub fn text_field(state: &Entity<InputState>, name: impl Into<SharedString>) -> TextField {
    let root = div().id(("text-field", state.entity_id()));
    TextField {
        state: state.clone(),
        name: name.into(),
        leading: None,
        prefix: None,
        trailing: None,
        reveal: false,
        dense: false,
        disabled: false,
        edits: Edits::default(),
        root,
    }
}

impl TextField {
    pub fn leading(mut self, side: impl IntoElement) -> Self {
        self.leading = Some(side.into_any_element());
        self
    }

    /// A short dimmed text before the value, as wide as it is: an axis, a unit. A `leading` side is a cell, at least a
    /// square; this is for what is no more than a letter or two.
    pub fn prefix(mut self, text: impl Into<SharedString>) -> Self {
        self.prefix = Some(text.into());
        self
    }

    pub fn trailing(mut self, side: impl IntoElement) -> Self {
        self.trailing = Some(side.into_any_element());
        self
    }

    /// An eye as the trailing side that shows and masks the text again (the caller masks the state first): a password's.
    pub fn reveal(mut self) -> Self {
        self.reveal = true;
        self
    }

    /// Two units of room at the edge of the text, not three: for a short value in a narrow box (a coordinate).
    pub fn dense(mut self) -> Self {
        self.dense = true;
        self
    }

    /// Dimmed; takes no text and no press. A side that is a control takes its own `.disabled(..)`.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    /// `edit` on the editor after the kit's options: any `Input` option (read-only, a mask, a context menu, a paste
    /// handler), the caller's last word. Called in order.
    pub fn editor(mut self, edit: impl FnOnce(Input) -> Input + 'static) -> Self {
        self.edits.push(edit);
        self
    }
}

element!(TextField, root, stateful);

impl RenderOnce for TextField {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { state, name, leading, prefix, trailing, reveal, dense, disabled, edits, root } = self;
        let (root, style) = bare(root);
        let t = tokens(cx);
        let inset = t.u(1.25);
        let medium = px(t.character.controls[Size::Md as usize].height);
        let mut field = dress(root, frame(cx))
            .flex()
            .items_center()
            .gap(inset)
            .h(medium)
            .px(inset)
            .when(disabled, |field| field.opacity(DISABLED))
            .when(!disabled, |field| {
                let state = state.clone();
                field.cursor_text().on_mouse_down(MouseButton::Left, move |_, window, cx| {
                    // A side's own press, which prevents the default, keeps the focus where it is.
                    if !window.default_prevented() {
                        state.update(cx, |state, cx| state.focus(window, cx));
                        window.prevent_default();
                    }
                })
            })
            .refine_style(&style);
        let side = (box_height(field.style(), medium, window.rem_size()) - inset * 2.).max(px(0.));
        let trailing = if reveal { Some(eye(&state, side, disabled, cx).into_any_element()) } else { trailing };
        // Shrinks to its square when the field is too narrow; a keycap in it is cut.
        let cell = |content: AnyElement| div().min_w(side).h(side).flex().items_center().justify_center().child(content);
        // Text with no side by it keeps a field's own padding.
        let pad = t.u(if dense { 2. } else { 3. }) - inset;
        let (bare_start, bare_end) = (leading.is_none() && prefix.is_none(), trailing.is_none());
        let prefix = prefix.map(|prefix| {
            let prefix = text(Text::Field, prefix, cx).flex_none().text_color(t.color.text_3);
            div().flex_none().when(leading.is_none(), |prefix| prefix.pl(pad)).child(prefix)
        });
        // One line tall, centered: the editor draws its line at the top of whatever box it is given.
        let text = edits.apply(input(&state, Text::Field, cx).h_auto().py_0().aria_label(name).disabled(disabled));
        field
            .children(leading.map(cell))
            .children(prefix)
            .child(div().flex_1().min_w_0().when(bare_start, |text| text.pl(pad)).when(bare_end, |text| text.pr(pad)).child(text))
            .children(trailing.map(cell))
    }
}

/// A masked field's eye, filling its `side` cell. Not a tab stop, and a press leaves the focus in the text: Tab goes on
/// past the field, as a form's next control expects.
fn eye(state: &Entity<InputState>, side: Pixels, disabled: bool, cx: &App) -> Stateful<Div> {
    let masked = state.read(cx).presentation().is_masked();
    let glyph = icon(if masked { glyph::EYE } else { glyph::EYE_OFF }, 16., tokens(cx).color.text_3);
    let shown = if masked { Toggled::False } else { Toggled::True };
    let button = icon_button(("reveal", state.entity_id()), words(cx).reveal, glyph, f32::from(side), cx).aria_toggled(shown);
    if disabled {
        return button.unavailable();
    }
    let state = state.clone();
    button.keeps_focus().on_activate(move |_, window, cx| state.update(cx, |state, cx| state.toggle_masked(window, cx)))
}

/// The field's height inside its border, as layout clamps it, `fallback` under a height that is no length. Layout cannot
/// make a cell as wide as it is tall and still grow with what it holds, so the cell's side is read from here.
fn box_height(style: &StyleRefinement, fallback: Pixels, rem: Pixels) -> Pixels {
    let length = |length: Option<Length>| match length? {
        Length::Definite(DefiniteLength::Absolute(length)) => Some(length.to_pixels(rem)),
        _ => None,
    };
    let border = |width: Option<AbsoluteLength>| width.map_or(px(0.), |width| width.to_pixels(rem));
    let mut height = length(style.size.height).unwrap_or(fallback);
    if let Some(max) = length(style.max_size.height) {
        height = height.min(max);
    }
    if let Some(min) = length(style.min_size.height) {
        height = height.max(min);
    }
    height - border(style.border_widths.top) - border(style.border_widths.bottom)
}
#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc};

    use gpui_kit::{
        Bounds, Context, IntoElement, Pixels, Render, Window, base::ElementExt, component::input::InputState, div, prelude::*, px,
    };

    use super::{TextField, text_field};
    use crate::{
        Text,
        testing::{app, draw, window_of},
        widgets::{keycap, text},
    };

    type Seen = Rc<Cell<Bounds<Pixels>>>;

    fn seen(seen: &Seen) -> impl Fn(Bounds<Pixels>, &mut Window, &mut gpui_kit::App) + 'static {
        let seen = seen.clone();
        move |bounds, _, _| seen.set(bounds)
    }

    type Sized = fn(TextField) -> TextField;

    /// Three fields sized by `sized`: a 12 px square at the first's start and a keycap at its end, a text glyph at the
    /// second's start, at the third's a side that fills its cell.
    struct Page {
        sized: Sized,
        seen: [Seen; 7],
    }

    impl Render for Page {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let [field, square, key, glyphed, glyph, celled, cell] = &self.seen;
            let state = |key: &'static str, window: &mut Window, cx: &mut Context<Self>| window.use_keyed_state(key, cx, InputState::new);
            let (a, b, c) = (state("a", window, cx), state("b", window, cx), state("c", window, cx));
            let sized = self.sized;
            let first = sized(text_field(&a, "A").w(px(300.)))
                .leading(div().size(px(12.)).on_prepaint(seen(square)))
                .trailing(div().h_full().child(keycap("key", "Ctrl K", cx).h_full()).on_prepaint(seen(key)));
            let second = sized(text_field(&b, "B").w(px(300.))).leading(div().child(text(Text::Field, "/", cx)).on_prepaint(seen(glyph)));
            let third = sized(text_field(&c, "C").w(px(300.))).leading(div().size_full().on_prepaint(seen(cell)));
            div()
                .flex()
                .flex_col()
                .items_start()
                .child(div().child(first).on_prepaint(seen(field)))
                .child(div().child(second).on_prepaint(seen(glyphed)))
                .child(div().child(third).on_prepaint(seen(celled)))
        }
    }

    fn bounds(sized: Sized) -> [Bounds<Pixels>; 7] {
        let mut cx = app();
        let seen: [Seen; 7] = Default::default();
        let window = window_of(&mut cx, {
            let seen = seen.clone();
            move |_| Page { sized, seen }
        });
        draw(&mut cx, window);
        draw(&mut cx, window);
        seen.map(|seen| seen.get())
    }

    #[test]
    fn a_side_is_as_far_from_its_edge_as_from_the_top_and_bottom_at_any_height() {
        let gap = |a: Pixels, b: Pixels| f32::from(a - b);
        let even = |gaps: [f32; 3]| (gaps[0] - gaps[1]).abs() < 0.5 && (gaps[1] - gaps[2]).abs() < 0.5;
        let cases: [(&str, Sized); 4] = [
            ("medium", |field| field),
            ("44", |field| field.h(px(44.))),
            ("44 under a 38 maximum", |field| field.h(px(44.)).max_h(px(38.))),
            ("30 over a 2.5 rem minimum", |field| field.h(px(30.)).min_h(gpui_kit::rems(2.5))),
        ];
        for (height, sized) in cases {
            let [field, square, key, glyphed, glyph, celled, cell] = bounds(sized);
            let square = [gap(square.left(), field.left()), gap(square.top(), field.top()), gap(field.bottom(), square.bottom())];
            let key = [gap(field.right(), key.right()), gap(key.top(), field.top()), gap(field.bottom(), key.bottom())];
            assert!(even(square) && even(key), "{height:?}: square {square:?}, keycap {key:?}");
            // A glyph narrower than the field is tall sits in a square cell: its middle half the height from the edge.
            let middle = gap(glyph.center().x, glyphed.left());
            assert!((middle - f32::from(glyphed.size.height) / 2.).abs() < 0.5, "{height:?}: a glyph's middle {middle}");
            // The cell is laid out square, so the text after it never runs under it.
            let inset = [gap(cell.left(), celled.left()), gap(cell.top(), celled.top()), gap(celled.bottom(), cell.bottom())];
            assert!(cell.size.width == cell.size.height && even(inset), "{height:?}: cell {cell:?}");
        }
    }
}
