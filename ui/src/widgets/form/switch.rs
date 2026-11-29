use std::rc::Rc;

use gpui_kit::{
    App, ClickEvent, Div, ElementId, Hsla, InteractiveElement, Interactivity, SharedString, StatefulInteractiveElement, StyleRefinement,
    Styled, Window,
    base::{StyledExt, Switch as Base},
    div,
    prelude::*,
    px,
};

use super::choice::cell;
use crate::{
    Radius,
    motion::{fade, mix, slide},
    tokens,
    widgets::{
        control::{DISABLED, Focus, OnPress, press_if, ring},
        forward::bare,
    },
    words::words,
};

/// The soft switch's parts that move: its track's color and its thumb's place.
struct Track {
    id: ElementId,
    on: bool,
    off_color: Hsla,
    on_color: Hsla,
    thumb: Div,
}

/// A switch named `name`, in the kit's look over gpui-base's: its role, focus and state are the primitive's. It is an
/// element as any other: styled (`.w(..)`, `.ml_auto()`), given a `.tip(..)`, an `on_hover`, a `.tab_index(..)`, a
/// `.tab_stop(..)` or a `.track_focus(..)`. `disabled` gates `on_press`, not a raw `on_click`. Without `on_press` it is a
/// look-only sample: no tab stop, unless the caller says so.
#[derive(IntoElement)]
pub struct Switch {
    face: Base,
    track: Option<Track>,
    disabled: bool,
    on_press: Option<OnPress>,
}

pub fn switch(id: impl Into<ElementId>, name: impl Into<SharedString>, on: bool, cx: &App) -> Switch {
    let t = tokens(cx);
    let c = t.color;
    let id = id.into();
    let base = Base::new(id.clone())
        .checked(on)
        .accessibility_label(name)
        .tab_stop(false)
        .flex()
        .flex_none()
        .cursor_pointer()
        .styles(|styles| styles.disabled(|style| style.opacity(DISABLED)));
    let (face, track) = match t.character.solid_pick {
        // An off-on pair.
        true => {
            let words = words(cx);
            let pair = |text: SharedString, lit| cell(text, lit, t).w(px(34.)).h_full().px_0();
            let face = base
                .h(px(t.character.compact))
                .border_1()
                .border_color(c.stroke_2)
                .rounded(t.radius(Radius::Sm))
                .child(pair(words.off, (!on).then_some((c.neutral.soft, c.text_1))))
                .child(pair(words.on, on.then_some((c.accent.base, c.accent.fg))));
            (face, None)
        }
        false => {
            let (knob, pad) = (16., 2.);
            let face = base.items_center().w(px(34.)).h(px(20.)).p(px(pad)).rounded(px(10.));
            let thumb = div().size(px(knob)).flex_none().rounded(px(8.)).bg(c.thumb).shadow(vec![t.thumb_shadow.clone()]);
            let track = Track { id, on, off_color: c.stroke_3, on_color: c.accent.base, thumb };
            (face, Some(track))
        }
    };
    Switch { face: ring(face, false, cx), track, disabled: false, on_press: None }
}

impl Switch {
    /// Takes no press and no focus, and is read as disabled. As gpui-base's, a left press on it stops there: a pressable
    /// row under it does not get it.
    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_press(mut self, handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static) -> Self {
        self.on_press = Some(Rc::new(handler));
        self
    }
}

impl Styled for Switch {
    fn style(&mut self) -> &mut StyleRefinement {
        self.face.style()
    }
}

impl InteractiveElement for Switch {
    fn interactivity(&mut self) -> &mut Interactivity {
        self.face.interactivity()
    }
}

impl StatefulInteractiveElement for Switch {}

impl RenderOnce for Switch {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { mut face, track, disabled, on_press } = self;
        let focus = Focus::of(&mut face);
        let (face, style) = bare(face);
        let face = match track {
            None => face,
            Some(Track { id, on, off_color, on_color, thumb }) => {
                let color = fade((id.clone(), "color"), on, window, cx);
                let place = slide((id, "thumb"), on, window, cx);
                // The free room of the track, shared by `place`: the thumb stands right at any width the caller gives it.
                let room = |share: f32| div().flex_basis(px(0.)).flex_grow(share);
                face.bg(mix(off_color, on_color, color)).child(room(place)).child(thumb).child(room(1. - place))
            }
        };
        // The primitive makes its handle and sets its stop as it renders: the caller's go to its own fields.
        let face = face
            .refine_style(&style)
            .disabled(disabled)
            .when_some(focus.index, |face, index| face.tab_index(index))
            .tab_stop(!disabled && focus.stop.unwrap_or(on_press.is_some()))
            // Disabled, the primitive tracks no handle: the stop the caller gave the element would make its own.
            .when(disabled, |face| InteractiveElement::tab_stop(face, false))
            .when_some(focus.handle, |face, handle| face.track_focus(&handle));
        press_if(face, on_press, disabled)
    }
}
