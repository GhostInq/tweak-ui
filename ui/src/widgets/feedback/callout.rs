use std::rc::Rc;

use gpui_kit::base::StyledExt;
use gpui_kit::{App, Div, ElementId, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, div, prelude::*, px};

use crate::{
    Radius, Role, Text, tokens,
    widgets::{
        collapsible,
        collapsible::OnToggle,
        forward::{bare, element},
        icon, text,
    },
};

const GLYPH: f32 = 16.;

/// A note that stays on the page, in a tone: a title and, under it, what it says. It can fold: the whole title is then
/// a button, and the caller keeps whether it is open.
#[derive(IntoElement)]
pub struct Callout {
    role: Role,
    title: SharedString,
    description: Option<SharedString>,
    glyph: Option<&'static str>,
    fold: Option<(ElementId, bool, OnToggle)>,
    root: Div,
}

pub fn callout(role: Role, title: impl Into<SharedString>) -> Callout {
    Callout { role, title: title.into(), description: None, glyph: None, fold: None, root: div() }
}

impl Callout {
    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// An svg before the title: a path in the app's assets, none by default.
    pub fn glyph(mut self, path: &'static str) -> Self {
        self.glyph = Some(path);
        self
    }

    /// Makes it fold: closed it shows only its title. `on_toggle` gets the state asked for.
    pub fn collapsible(mut self, id: impl Into<ElementId>, open: bool, on_toggle: impl Fn(bool, &mut Window, &mut App) + 'static) -> Self {
        self.fold = Some((id.into(), open, Rc::new(on_toggle)));
        self
    }
}

element!(Callout, root);

impl RenderOnce for Callout {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { role, title, description, glyph, fold, root } = self;
        let (root, style) = bare(root);
        let t = tokens(cx);
        let tone = t.color.tone(role);
        let header = div()
            .flex()
            .items_center()
            .gap(t.u(2.5))
            .when_some(glyph, |header, path| header.child(icon(path, GLYPH, tone.ink)))
            .child(text(Text::Name, title.clone(), cx).text_color(tone.ink));
        let mut body = collapsible(header);
        if let Some((id, open, on_toggle)) = fold {
            body = body.fold_with(id, title, open, on_toggle);
        }
        let note = description.map(|description| {
            let indent = if glyph.is_some() { px(GLYPH) + t.u(2.5) } else { px(0.) };
            text(Text::Body, description, cx).pl(indent).text_color(t.color.text_2)
        });
        root.p(t.u(3.))
            .rounded(t.radius(Radius::Lg))
            .bg(tone.soft)
            .border_1()
            .border_color(tone.edge)
            .child(body.children(note))
            .refine_style(&style)
    }
}
