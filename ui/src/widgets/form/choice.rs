use std::rc::Rc;

use gpui_kit::base::StyledExt;
use gpui_kit::{App, Div, ElementId, Hsla, Role as Aria, SharedString, Stateful, Toggled, Window, div, prelude::*, px};

use crate::widgets::{
    control::control,
    forward::{bare, element},
    roving::{self, OnPick},
    text::styled,
};
use crate::{Radius, Text, Tokens, tokens};

/// One of a few options, a radio group: one tab stop, at the current option; the arrows, Home and End pick.
/// Soft: the current one in the accent's wash, in a well (the web's `ToggleGroup`). Solid: filled with the accent, in
/// a hairline frame (the `hud` look).
#[derive(IntoElement)]
pub struct Segmented {
    id: ElementId,
    name: SharedString,
    options: Vec<SharedString>,
    current: usize,
    on_pick: OnPick,
    root: Stateful<Div>,
}

pub fn segmented(
    id: impl Into<ElementId>,
    name: impl Into<SharedString>,
    options: impl IntoIterator<Item = impl Into<SharedString>>,
    current: usize,
    on_pick: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> Segmented {
    let options = options.into_iter().map(Into::into).collect();
    let id = id.into();
    Segmented { root: div().id(id.clone()), id, name: name.into(), options, current, on_pick: Rc::new(on_pick) }
}

element!(Segmented, root, stateful);

impl RenderOnce for Segmented {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { id, name, options, current, on_pick, root } = self;
        let (root, style) = bare(root);
        let handles = roving::stops(id.clone(), options.iter().cloned().map(ElementId::from), Some(current), window, cx);
        let t = tokens(cx);
        let c = t.color;
        let solid = t.character.solid_pick;
        let track = root.flex().h(px(t.character.compact)).rounded(t.radius(Radius::Base)).map(|track| match solid {
            true => track.border_1().border_color(c.stroke_2),
            // The hover wash reads on every surface.
            false => track.p(px(3.)).gap(px(2.)).bg(c.hover),
        });
        let cells = options.into_iter().zip(&handles).enumerate().map(|(index, (option, handle))| {
            let lit = (index == current).then_some(if solid { (c.accent.base, c.accent.fg) } else { (c.accent.soft, c.accent.ink) });
            let cell = control(cell(option.clone(), lit, t).id(option.clone()), Aria::RadioButton, option, cx)
                .aria_toggled(if index == current { Toggled::True } else { Toggled::False })
                .flex_1()
                .h_full()
                .cursor_pointer()
                .when(lit.is_none(), |cell| cell.hover(move |style| style.text_color(c.text_1)));
            roving::pick_item(cell, handle, index, &on_pick)
        });
        roving::pick_keys(track.refine_style(&style).role(Aria::RadioGroup).aria_label(name).children(cells), handles, on_pick)
    }
}

/// A color to pick, named `name`, ringed while picked; the caller adds `on_press`.
pub fn swatch(id: impl Into<ElementId>, name: impl Into<SharedString>, color: impl Into<Hsla>, picked: bool, cx: &App) -> Stateful<Div> {
    let ring = tokens(cx).color.text_1;
    let face = div()
        .id(id)
        .size(px(26.))
        .flex_none()
        .p(px(3.))
        .rounded(px(13.))
        .border_2()
        .border_color(if picked { ring } else { ring.opacity(0.) })
        .cursor_pointer()
        .aria_toggled(if picked { Toggled::True } else { Toggled::False })
        .child(div().size_full().rounded(px(9.)).bg(color.into()));
    control(face, Aria::RadioButton, name, cx)
}

/// An option's box: `lit` is its fill and ink, else it is muted.
pub(super) fn cell(text: impl Into<SharedString>, lit: Option<(Hsla, Hsla)>, t: &Tokens) -> Div {
    styled(div(), Text::Tag, t)
        .flex()
        .justify_center()
        .items_center()
        .px(t.u(3.))
        .rounded(t.radius(Radius::Sm))
        .map(|cell| match lit {
            Some((fill, ink)) => cell.bg(fill).text_color(ink),
            None => cell.text_color(t.color.text_2),
        })
        .child(text.into())
}
