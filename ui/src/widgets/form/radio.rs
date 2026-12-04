use std::rc::Rc;

use gpui_kit::base::StyledExt;
use gpui_kit::{App, Div, ElementId, Role as Aria, SharedString, Stateful, Window, div, prelude::*, px};

use super::choice::cell;
use crate::{
    Radius, Text, Tokens, tokens,
    widgets::{
        Handler,
        control::control,
        forward::{bare, element},
        roving,
        text::styled,
    },
};

const SIDE: f32 = 16.;
const DOT: f32 = 8.;

/// How a radio group is drawn; its keys and focus are one for both.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RadioLook {
    /// Labeled circles, one under another or side by side (`.horizontal()`).
    #[default]
    Circles,
    /// Cells in a track. Soft: the current one in the accent's wash, in a well (the web's `ToggleGroup`). Solid: filled
    /// with the accent, in a hairline frame (the `hud` look).
    Segmented,
}

/// One of a few options, a radio group: one tab stop, at the current option; the arrows, Home and End pick. An option's
/// label is its identity.
#[derive(IntoElement)]
pub struct RadioGroup {
    id: ElementId,
    options: Vec<SharedString>,
    current: usize,
    look: RadioLook,
    horizontal: bool,
    on_pick: Handler<usize>,
    root: Stateful<Div>,
}

pub fn radio_group(
    id: impl Into<ElementId>,
    name: impl Into<SharedString>,
    options: impl IntoIterator<Item = impl Into<SharedString>>,
    current: usize,
    on_pick: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> RadioGroup {
    let options = options.into_iter().map(Into::into).collect();
    let id = id.into();
    let root = div().id(id.clone()).role(Aria::RadioGroup).aria_label(name);
    RadioGroup { root, id, options, current, look: RadioLook::default(), horizontal: false, on_pick: Rc::new(on_pick) }
}

/// A `radio_group` drawn as `RadioLook::Segmented`.
pub fn segmented(
    id: impl Into<ElementId>,
    name: impl Into<SharedString>,
    options: impl IntoIterator<Item = impl Into<SharedString>>,
    current: usize,
    on_pick: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> RadioGroup {
    radio_group(id, name, options, current, on_pick).look(RadioLook::Segmented)
}

impl RadioGroup {
    pub fn look(mut self, look: RadioLook) -> Self {
        self.look = look;
        self
    }

    /// Circles side by side, not one under another; cells always are.
    pub fn horizontal(mut self) -> Self {
        self.horizontal = true;
        self
    }
}

element!(RadioGroup, root, stateful);

impl RenderOnce for RadioGroup {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { id, options, current, look, horizontal, on_pick, root } = self;
        let (root, style) = bare(root);
        let handles = roving::stops(id, options.iter().cloned().map(ElementId::from), Some(current), window, cx);
        let t = tokens(cx);
        let items = options.into_iter().zip(&handles).enumerate().map(|(index, (option, handle))| {
            let picked = index == current;
            let item = match look {
                RadioLook::Circles => circle(&option, picked, t),
                RadioLook::Segmented => segment(&option, picked, t),
            };
            let item = control(item.id(option.clone()), Aria::RadioButton, option, cx).aria_toggled(picked.into());
            roving::pick_item(item, handle, index, &on_pick)
        });
        let group = match look {
            RadioLook::Circles if horizontal => root.flex().gap(t.u(5.)),
            RadioLook::Circles => root.flex().flex_col().gap(t.u(2.)),
            RadioLook::Segmented => track(root, t),
        };
        roving::pick_keys(group.refine_style(&style).children(items), handles, on_pick)
    }
}

/// An option as a labeled circle, filled while picked.
fn circle(option: &SharedString, picked: bool, t: &Tokens) -> Div {
    let c = t.color;
    let ring = div()
        .size(px(SIDE))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(px(SIDE / 2.))
        .border_1()
        .border_color(if picked { c.accent.base } else { c.stroke_2 })
        .when(picked, |ring| ring.child(div().size(px(DOT)).rounded(px(DOT / 2.)).bg(c.accent.base)));
    styled(div(), Text::Label, t)
        .flex()
        .items_center()
        .gap(t.u(2.5))
        .py(px(2.))
        .rounded(t.radius(Radius::Sm))
        .cursor_pointer()
        .text_color(if picked { c.text_1 } else { c.text_2 })
        .when(!picked, |row| row.hover(move |style| style.text_color(c.text_1)))
        .child(ring)
        .child(option.clone())
}

/// An option as a cell of the track, filled or washed with the accent while picked.
fn segment(option: &SharedString, picked: bool, t: &Tokens) -> Div {
    let c = t.color;
    let lit = picked.then_some(if t.character.solid_pick { (c.accent.base, c.accent.fg) } else { (c.accent.soft, c.accent.ink) });
    cell(option.clone(), lit, t)
        .flex_1()
        .h_full()
        .cursor_pointer()
        .when(!picked, |cell| cell.hover(move |style| style.text_color(c.text_1)))
}

/// The cells' row: a hairline frame for a solid pick, else a well.
fn track(root: Stateful<Div>, t: &Tokens) -> Stateful<Div> {
    let c = t.color;
    let track = root.flex().h(px(t.character.compact)).rounded(t.radius(Radius::Base));
    if t.character.solid_pick {
        track.border_1().border_color(c.stroke_2)
    } else {
        // The hover wash reads on every surface.
        track.p(px(3.)).gap(px(2.)).bg(c.hover)
    }
}
