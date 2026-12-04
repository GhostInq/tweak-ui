use gpui_kit::{
    App, BoxShadow, Div, ElementId, Hsla, InteractiveElement, ParentElement, Role as Aria, SharedString, Stateful, Styled, Svg, Toggled,
    div, prelude::*, px, svg,
};

use super::{
    clipped::{Clipped, clipped},
    control::control,
    text::styled,
};
use crate::{Radius, Role, Text, tokens};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Variant {
    Solid,
    Soft,
    Outline,
    Ghost,
    /// Text in a line, in the body's style whatever the size: no face, an underline on hover.
    Link,
}

/// Heights follow the style, never density.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    Sm,
    Md,
    Lg,
}

/// A button named by its caption; the caller adds `on_press`.
pub fn button(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    variant: Variant,
    role: Role,
    size: Size,
    cx: &App,
) -> Stateful<Div> {
    let text = text.into();
    pressable(id, text.clone(), variant, role, size, cx).child(text)
}

/// A `pressable`'s caption cut where it does not fit, as `button` draws its text at `size`.
pub fn caption(id: impl Into<ElementId>, text: impl Into<SharedString>, size: Size, cx: &App) -> Clipped {
    let t = tokens(cx);
    clipped(id, Text::Label, text).text_size(t.text(t.character.controls[size as usize].text))
}

/// A button that is on or off, named `name`: a soft accent when on, an outline when off. The caller adds `on_press`;
/// a group of them to pick from is `segmented`.
pub fn toggle(id: impl Into<ElementId>, name: impl Into<SharedString>, on: bool, size: Size, cx: &App) -> Stateful<Div> {
    let (variant, role) = if on { (Variant::Soft, Role::Accent) } else { (Variant::Outline, Role::Neutral) };
    button(id, name, variant, role, size, cx).aria_toggled(if on { Toggled::True } else { Toggled::False })
}

/// A button's face and caption style with no content: the caller adds icons, text and `on_press`.
pub fn pressable(
    id: impl Into<ElementId>,
    name: impl Into<SharedString>,
    variant: Variant,
    role: Role,
    size: Size,
    cx: &App,
) -> Stateful<Div> {
    let t = tokens(cx);
    let c = &t.color;
    let tone = c.tone(role);
    let neutral = role == Role::Neutral;
    let sizing = t.character.controls[size as usize];
    let ring = |color| BoxShadow::new(px(0.), px(0.), color).spread_radius(px(1.)).inset();
    let base = |text| styled(div(), text, t).id(id).flex().flex_none().items_center().justify_center().cursor_pointer();
    // A link reads as the text around it; a button has a face of its size.
    if variant == Variant::Link {
        let (text, lit) = if neutral { (c.text_2, c.text_1) } else { (tone.ink, tone.ink) };
        let link = base(Text::Body).text_color(text).hover(move |style| style.text_color(lit).underline());
        return control(link, Aria::Button, name, cx);
    }
    let base = base(Text::Label)
        .gap(t.u(2.5))
        .h(px(sizing.height))
        .px(px(if size == Size::Lg { 16. } else { 12. }))
        .rounded(t.radius(Radius::Base))
        .text_size(t.text(sizing.text));
    let face = match variant {
        Variant::Solid => base.bg(tone.base).text_color(tone.fg).hover(move |style| style.bg(tone.hover)),
        Variant::Soft => base.bg(tone.soft).text_color(tone.ink).hover(move |style| style.bg(tone.soft_hover)),
        Variant::Outline => {
            let text = if neutral { c.text_2 } else { tone.ink };
            let (hover, text_hover) = (c.hover, if neutral { c.text_1 } else { tone.ink });
            base.text_color(text).shadow(vec![ring(tone.edge)]).hover(move |style| style.bg(hover).text_color(text_hover))
        }
        Variant::Ghost => {
            let (hover, text_1) = if role == Role::Danger { (tone.soft, tone.ink) } else { (c.hover, c.text_1) };
            base.text_color(if neutral { c.text_2 } else { tone.ink }).hover(move |style| style.bg(hover).text_color(text_1))
        }
        Variant::Link => unreachable!("a link has no face"),
    };
    control(face, Aria::Button, name, cx)
}

/// The glyphs a kit control draws itself, from the app's assets: gpui-kit's default `Assets` have them, an app's own file at
/// the path wins.
pub(super) mod glyph {
    pub const CHECK: &str = "icons/check.svg";
    pub const MINUS: &str = "icons/minus.svg";
    pub const PLUS: &str = "icons/plus.svg";
    pub const X: &str = "icons/close.svg";
    pub const CHEVRON_DOWN: &str = "icons/chevron-down.svg";
    pub const CHEVRON_UP: &str = "icons/chevron-up.svg";
    pub const CHEVRON_LEFT: &str = "icons/chevron-left.svg";
    pub const CHEVRON_RIGHT: &str = "icons/chevron-right.svg";
    pub const CIRCLE_CHECK: &str = "icons/circle-check.svg";
    pub const TRIANGLE_ALERT: &str = "icons/triangle-alert.svg";
    pub const CIRCLE_X: &str = "icons/circle-x.svg";
    pub const INFO: &str = "icons/info.svg";
    pub const EYE: &str = "icons/eye.svg";
    pub const EYE_OFF: &str = "icons/eye-off.svg";
}

/// An svg at `path` in the app's assets, in `color`: an icon takes no color from its parent.
pub fn icon(path: &'static str, size: f32, color: impl Into<Hsla>) -> Svg {
    svg().path(path).size(px(size)).flex_none().text_color(color)
}

/// A `side` px square around `glyph`, which lights on hover; `name` says what it does. The caller adds `on_press`.
pub fn icon_button(id: impl Into<ElementId>, name: impl Into<SharedString>, glyph: Svg, side: f32, cx: &App) -> Stateful<Div> {
    const GROUP: &str = "icon-button";
    let t = tokens(cx);
    let (hover, lit) = (t.color.hover, t.color.text_1);
    let square = div()
        .id(id)
        .group(GROUP)
        .size(px(side))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(t.radius(Radius::Sm))
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .child(glyph.group_hover(GROUP, move |style| style.text_color(lit)));
    control(square, Aria::Button, name, cx)
}

#[cfg(test)]
mod tests {
    use gpui_kit::{AssetSource, assets::Assets};

    use super::glyph;

    #[test]
    fn every_glyph_a_control_draws_is_in_the_stock_assets() {
        let paths = [glyph::CHECK, glyph::MINUS, glyph::PLUS, glyph::X, glyph::CHEVRON_DOWN, glyph::CHEVRON_UP];
        for path in paths.into_iter().chain([glyph::CHEVRON_LEFT, glyph::CHEVRON_RIGHT, glyph::EYE, glyph::EYE_OFF]) {
            assert!(matches!(Assets.load(path), Ok(Some(_))), "{path} is not in the default assets");
        }
    }
}
