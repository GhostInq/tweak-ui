use gpui_kit::{
    App, ClickEvent, ElementId, Hsla, InteractiveElement, Interactivity, SharedString, StatefulInteractiveElement, StyleRefinement, Styled,
    Window,
    base::{Checkbox as Base, CheckboxState, StateStyle},
    prelude::*,
    px,
};
use std::rc::Rc;

use crate::{
    Radius, tokens,
    widgets::{
        button::glyph,
        control::{DISABLED, Focus, OnPress, press_if, ring},
        icon,
    },
};

const SIDE: f32 = 16.;
const GLYPH: f32 = 12.;

/// A checkbox's state; `Mixed` is a select-all over some of its items.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Check {
    Off,
    On,
    Mixed,
}

impl From<bool> for Check {
    fn from(on: bool) -> Self {
        if on { Self::On } else { Self::Off }
    }
}

/// A checkbox named `name`, in the kit's look over gpui-base's: its role, focus and state are the primitive's. It is an
/// element as any other: styled (`.w(..)`, `.ml_auto()`), given a `.tip(..)`, a `.hover(..)` in place of the kit's wash, a
/// `.tab_index(..)`, a `.tab_stop(..)` or a `.track_focus(..)`. `disabled` gates `on_press`, not a raw `on_click`. Without
/// `on_press` it is a look-only sample: no tab stop, unless the caller says so.
#[derive(IntoElement)]
pub struct Checkbox {
    face: Base,
    check: Check,
    glyphs: (&'static str, &'static str),
    ink: Hsla,
    wash: Hsla,
    disabled: bool,
    on_press: Option<OnPress>,
}

pub fn checkbox(id: impl Into<ElementId>, name: impl Into<SharedString>, check: impl Into<Check>, cx: &App) -> Checkbox {
    let (t, check) = (tokens(cx), check.into());
    let c = t.color;
    let state = match check {
        Check::Off => CheckboxState::Unchecked,
        Check::On => CheckboxState::Checked,
        Check::Mixed => CheckboxState::Indeterminate,
    };
    let filled = move |style: StateStyle| style.bg(c.accent.base).border_color(c.accent.base);
    let face = Base::new(id)
        .state(state)
        .accessibility_label(name)
        .tab_stop(false)
        .size(px(SIDE))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(t.radius(Radius::Sm))
        .border_1()
        .border_color(c.stroke_2)
        .cursor_pointer()
        .styles(|styles| styles.checked(filled).indeterminate(filled).disabled(|style| style.opacity(DISABLED)));
    Checkbox {
        face: ring(face, false, cx),
        check,
        glyphs: (glyph::CHECK, glyph::MINUS),
        ink: c.accent.fg,
        wash: c.hover,
        disabled: false,
        on_press: None,
    }
}

impl Checkbox {
    /// The svgs of `On` and `Mixed`, paths in the app's assets, over the stock check and minus.
    pub fn glyphs(mut self, on: &'static str, mixed: &'static str) -> Self {
        self.glyphs = (on, mixed);
        self
    }

    /// Takes no press and no focus, and is read as disabled.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_press(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_press = Some(Rc::new(handler));
        self
    }
}

impl Styled for Checkbox {
    fn style(&mut self) -> &mut StyleRefinement {
        self.face.style()
    }
}

impl InteractiveElement for Checkbox {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.face.interactivity()
    }
}

impl StatefulInteractiveElement for Checkbox {}

impl RenderOnce for Checkbox {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let Self { mut face, check, glyphs, ink, wash, disabled, on_press } = self;
        let focus = Focus::of(&mut face);
        let wash = (!face.interactivity().has_hover() && check == Check::Off && !disabled).then_some(wash);
        let mark = match check {
            Check::Off => None,
            Check::On => Some(glyphs.0),
            Check::Mixed => Some(glyphs.1),
        };
        // The primitive makes its handle and sets its stop as it renders: the caller's go to its own fields.
        let face = face
            .disabled(disabled)
            .when_some(focus.index, |face, index| face.tab_index(index))
            .tab_stop(!disabled && focus.stop.unwrap_or(on_press.is_some()))
            // Disabled, the primitive tracks no handle: the stop the caller gave the element would make its own.
            .when(disabled, |face| InteractiveElement::tab_stop(face, false))
            .when_some(focus.handle, |face, handle| face.track_focus(&handle))
            .when_some(wash, |face, wash| face.hover(move |style| style.bg(wash)))
            .when_some(mark, |face, path| face.child(icon(path, GLYPH, ink)));
        press_if(face, on_press, disabled)
    }
}
