use gpui_kit::{
    App, Div, ElementId, FontWeight, HighlightStyle, ParentElement, Pixels, SharedString, Styled, TextTransform,
    component::text::{TextView, TextViewStyle},
    div, px, relative, rems,
};

use tweak_theme::Type;

use crate::{Radius, Role, Text, Tokens, tokens};

/// `element` in `face`'s family and the fallbacks for the scripts it does not cover.
pub(crate) fn typeset<E: Styled>(mut element: E, face: Type, t: &Tokens) -> E {
    element.text_style().font_fallbacks = t.fallbacks().cloned();
    element.font_family(t.family(face).clone())
}

/// A text role on any element: family, size, weight, case, tracking and line, all set, so nothing leaks from a parent.
pub fn styled<E: Styled>(element: E, role: Text, t: &Tokens) -> E {
    let face = t.character.of_text(role);
    typeset(element, face, t)
        .text_size(t.text(face.size))
        .line_height(relative(face.leading))
        .font_weight(FontWeight(face.weight))
        .letter_spacing(face.tracking)
        .text_transform(if face.caps { TextTransform::Uppercase } else { TextTransform::None })
}

/// Text in a role, in the color it inherits.
pub fn text(role: Text, content: impl Into<SharedString>, cx: &App) -> Div {
    styled(div(), role, tokens(cx)).child(content.into())
}

pub fn eyebrow(content: impl Into<SharedString>, cx: &App) -> Div {
    text(Text::Eyebrow, content, cx).text_color(tokens(cx).color.text_3)
}

pub fn title(content: impl Into<SharedString>, cx: &App) -> Div {
    text(Text::Title, content, cx).text_color(tokens(cx).color.text_1)
}

pub fn name(content: impl Into<SharedString>, cx: &App) -> Div {
    text(Text::Name, content, cx).text_color(tokens(cx).color.text_1)
}

pub fn hint(content: impl Into<SharedString>, cx: &App) -> Div {
    text(Text::Hint, content, cx).text_color(tokens(cx).color.text_3)
}

pub fn figure(content: impl Into<SharedString>, cx: &App) -> Div {
    text(Text::Figure, content, cx).text_color(tokens(cx).color.text_1)
}

/// A small tag in a role's wash.
pub fn badge(content: impl Into<SharedString>, role: Role, cx: &App) -> Div {
    let t = tokens(cx);
    let tone = t.color.tone(role);
    text(Text::Tag, content, cx).flex_none().px(t.u(2.)).py(px(1.)).rounded(t.radius(Radius::Full)).bg(tone.soft).text_color(tone.ink)
}

/// Markdown as a text of the theme: the Body role for its paragraphs, its headings from the roles above it, links in the
/// accent, code in the `Code` role over a `well`; the mouse selects it. Links are the caller's: `.on_link_click(..)`.
pub fn markdown(id: impl Into<ElementId>, source: impl Into<SharedString>, cx: &App) -> TextView {
    let t = tokens(cx);
    let size = |role: Text| t.text(t.character.of_text(role).size);
    let (headline, title, lead, body) = (size(Text::Headline), size(Text::Title), size(Text::Lead), size(Text::Body));
    let heading = move |level: u8, _: Pixels| match level {
        1 => headline,
        2 => title,
        3 => lead,
        _ => body,
    };
    let code = HighlightStyle { background_color: Some(t.color.sunken), ..Default::default() };
    let style = TextViewStyle::default().paragraph_gap(rems(t.u(3.) / px(16.))).heading_font_size(heading).inline_code(code);
    let view = TextView::markdown(id, source).style(style).selectable(true).on_link_click(|_, _, _, _| {});
    styled(view, Text::Body, t).text_color(t.color.text_2)
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc};

    use gpui_kit::{Bounds, Context, IntoElement, Pixels, Render, Window, base::ElementExt, component::Theme, div, prelude::*};

    use super::markdown;
    use crate::{
        testing::{app, draw, window_of},
        tokens,
    };

    /// `source` as markdown in a 300 px column: its height.
    fn height_of(source: &'static str) -> Pixels {
        struct Doc(&'static str, Rc<Cell<Bounds<Pixels>>>);
        impl Render for Doc {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                let seen = self.1.clone();
                let doc = div().w(gpui_kit::px(300.)).child(markdown("doc", self.0, cx)).on_prepaint(move |bounds, _, _| seen.set(bounds));
                div().flex().flex_col().items_start().h(gpui_kit::px(500.)).child(doc)
            }
        }
        let mut cx = app();
        let seen = Rc::new(Cell::new(Bounds::default()));
        let window = window_of(&mut cx, {
            let seen = seen.clone();
            move |_| Doc(source, seen)
        });
        draw(&mut cx, window);
        draw(&mut cx, window);
        seen.get().size.height
    }

    #[test]
    fn markdown_takes_its_headings_from_the_roles_and_its_links_from_the_accent() {
        let (heading, paragraph) = (height_of("# Notes"), height_of("Notes"));
        assert!(heading > paragraph, "a heading is above the body role: {heading:?} against {paragraph:?}");
        let cx = app();
        cx.update(|cx| assert_eq!(Theme::global(cx).link, tokens(cx).color.accent.ink));
    }
}
