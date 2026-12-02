use gpui_kit::base::StyledExt;
use gpui_kit::{
    AnyElement, App, Bounds, Deferred, Div, Hsla, IntoElement, Nose, Pixels, Styled, Window, canvas, deferred, div, prelude::*, px,
};

use crate::{
    Face, Radius,
    stage::paint_grid,
    tokens,
    widgets::forward::{bare, dress, element},
};

/// The side of a bar that meets the content.
#[derive(Clone, Copy, Debug)]
pub enum Edge {
    Top,
    Right,
    Bottom,
    Left,
}

const PANEL: Radius = Radius::Xl;
/// A face's border.
const EDGE: Pixels = px(1.);

/// A card or panel on the stage.
pub fn panel(cx: &App) -> Div {
    let t = tokens(cx);
    face(&t.material.panel).rounded(t.radius(PANEL))
}

/// A `panel` of rows edge to edge: a hairline between each two (CSS `divide-y`), none after the last; the first and
/// last round their outer corners to the panel's inside, so a row's hover or wash keeps to its corners.
#[derive(IntoElement)]
pub struct Rows {
    rows: Vec<Row>,
    root: Div,
}

/// A row's place in its panel: what it takes of the panel's shape.
struct Place {
    at: usize,
    last: usize,
    inside: Pixels,
    hairline: Hsla,
}

/// A row of `Rows`: any styled element (a `Div`, a kit builder) takes its hairline and corners itself; anything else
/// (an `AnyElement`) goes through `Row::any`, in a box that takes them.
pub struct Row(Box<dyn FnOnce(Place) -> AnyElement>);

impl Row {
    /// `element`, which has no style to lay a hairline on, in a box that has.
    pub fn any(element: impl IntoElement) -> Self {
        Self::from(div().child(element))
    }
}

impl<E: Styled + IntoElement + 'static> From<E> for Row {
    fn from(row: E) -> Self {
        Self(Box::new(move |place| place_row(row, &place).into_any_element()))
    }
}

fn place_row<E: Styled + FluentBuilder>(row: E, Place { at, last, inside, hairline }: &Place) -> E {
    row.when(*at > 0, |row| row.border_t_1().border_color(*hairline))
        .when(*at == 0, |row| row.rounded_t(*inside))
        .when(at == last, |row| row.rounded_b(*inside))
}

pub fn rows() -> Rows {
    Rows { rows: Vec::new(), root: div() }
}

impl Rows {
    pub fn row(mut self, row: impl Into<Row>) -> Self {
        self.rows.push(row.into());
        self
    }

    pub fn rows(mut self, rows: impl IntoIterator<Item = impl Into<Row>>) -> Self {
        self.rows.extend(rows.into_iter().map(Into::into));
        self
    }
}

element!(Rows, root);

impl RenderOnce for Rows {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = tokens(cx);
        // GPUI clamps a corner to half a box's shorter side: past it a row's wash shows by a px or two at the corners.
        let (inside, hairline) = ((t.radius(PANEL) - EDGE).max(px(0.)), t.color.stroke_1);
        let last = self.rows.len().saturating_sub(1);
        let (root, style) = bare(self.root);
        dress(root, panel(cx))
            .overflow_hidden()
            .flex()
            .flex_col()
            .refine_style(&style)
            .children(self.rows.into_iter().enumerate().map(|(at, Row(place))| place(Place { at, last, inside, hairline })))
    }
}

/// A float over the page: menus, popovers, dialogs.
pub fn pop(cx: &App) -> Div {
    let t = tokens(cx);
    face(&t.material.pop).rounded(t.radius(Radius::Lg))
}

/// A line across a `pop`, between a menu's sections.
pub fn rule(cx: &App) -> Div {
    let t = tokens(cx);
    div().h(px(1.)).flex_none().my(t.u(1.)).bg(t.color.stroke_1)
}

/// A `pop` with no nose whatever the theme, and the gap to leave: for a popup too small for one.
pub(crate) fn pop_bare(cx: &App) -> (Div, Pixels) {
    (pop(cx), tokens(cx).u(1.5))
}

/// A `pop` for `target`, and the gap to leave between them. It points at the target with a nose on the side that
/// faces it, unless the theme has noses off. A theme with no rounding gets a sharp wedge, as square as the rest.
pub fn pop_toward(target: Bounds<Pixels>, cx: &App) -> (Div, Pixels) {
    let t = tokens(cx);
    if !t.nose {
        return pop_bare(cx);
    }
    let height = t.u(2.5);
    let (tip, blend) = if t.radius(Radius::Lg) > px(0.) { (t.u(1.5), t.u(1.25)) } else { (px(0.), px(0.)) };
    (pop(cx).nose(Nose::toward(target, t.u(7.), height, tip, blend)), height)
}

/// What opens over the page: drawn after it, its focus rings included, with its own rings over it.
pub fn overlay(element: impl IntoElement) -> Deferred {
    deferred(element).with_priority(1)
}

/// The window's chrome: a title bar, a sidebar, a status bar; a panel's material, a hairline on its `edge`.
pub fn bar(edge: Edge, cx: &App) -> Div {
    let bar = chrome(cx).border_color(tokens(cx).material.bar.stroke);
    match edge {
        Edge::Top => bar.border_t_1(),
        Edge::Right => bar.border_r_1(),
        Edge::Bottom => bar.border_b_1(),
        Edge::Left => bar.border_l_1(),
    }
}

/// A `bar`'s material with no hairline: a view that covers the page between the bars.
pub fn chrome(cx: &App) -> Div {
    filled(&tokens(cx).material.bar)
}

/// A field's or a select's outline, over the face it sits on.
pub fn frame(cx: &App) -> Div {
    let t = tokens(cx);
    div().rounded(t.radius(Radius::Base)).border_1().border_color(t.color.stroke_2)
}

/// What is sunk into a panel, as a field or a sidebar is: a darker wash over whatever face it sits on, in a `frame`.
pub fn well(cx: &App) -> Div {
    frame(cx).bg(tokens(cx).color.sunken)
}

/// Accent corners over a featured panel, which must be `relative`; none unless the style asks.
pub fn brackets(cx: &App) -> Vec<Div> {
    let t = tokens(cx);
    if !t.character.brackets {
        return Vec::new();
    }
    let bracket = || div().absolute().size(px(10.)).border_color(t.color.accent.base);
    vec![
        bracket().left(px(-1.)).top(px(-1.)).border_l_2().border_t_2(),
        bracket().right(px(-1.)).top(px(-1.)).border_r_2().border_t_2(),
        bracket().left(px(-1.)).bottom(px(-1.)).border_l_2().border_b_2(),
        bracket().right(px(-1.)).bottom(px(-1.)).border_r_2().border_b_2(),
    ]
}

/// Faint lines every `step` px over its box, which must be `relative`: the stage's grid for a panel's empty ground.
pub fn grid(step: f32, color: Hsla) -> impl IntoElement {
    canvas(|_, _, _| (), move |bounds, _, window, _| paint_grid(window, bounds, step, color)).absolute().size_full()
}

fn face(face: &Face) -> Div {
    filled(face).border(EDGE).border_color(face.stroke).shadow(face.shadows.clone())
}

fn filled(face: &Face) -> Div {
    div().bg(face.fill).when_some(face.backdrop, |div, filter| div.backdrop_filter(filter))
}

#[cfg(test)]
mod tests {
    use gpui_kit::{Corners, NoseShape, point, size};
    use tweak_theme::{Knobs, Surface};

    use super::*;
    use crate::testing::app;

    fn nose_on(target: Bounds<Pixels>) -> NoseShape {
        nose_in(px(200.), Nose::toward(target, px(28.), px(10.), px(6.), px(5.)))
    }

    fn nose_in(width: Pixels, nose: Nose) -> NoseShape {
        let body = Bounds::new(point(px(100.), px(100.)), size(width, px(80.)));
        nose.shape(body, Corners::all(px(12.)))
    }

    fn target(x: f32, y: f32, width: f32, height: f32) -> Bounds<Pixels> {
        Bounds::new(point(px(x), px(y)), size(px(width), px(height)))
    }

    #[test]
    fn a_nose_stands_on_the_side_facing_its_target_centered_on_it() {
        let above = nose_on(target(130., 40., 40., 30.));
        assert_eq!((above.side, above.at), (NoseShape::TOP, 50.));
        assert_eq!(nose_on(target(120., 200., 20., 20.)).side, NoseShape::BOTTOM);
        assert_eq!(nose_on(target(310., 130., 10., 20.)).side, NoseShape::RIGHT);
        let left = nose_on(target(40., 110., 50., 40.));
        assert_eq!((left.side, left.at), (NoseShape::LEFT, 30.));
    }

    #[test]
    fn a_nose_keeps_clear_of_the_corners_and_takes_the_middle_of_what_a_tall_target_shares() {
        // A corner of 12, half the width 14, half the bend 2.5.
        assert_eq!(nose_on(target(90., 40., 10., 30.)).at, 28.5);
        assert_eq!(nose_on(target(300., 40., 10., 30.)).at, 171.5);
        let tall = nose_on(target(320., 0., 40., 400.));
        assert_eq!((tall.side, tall.at), (NoseShape::RIGHT, 40.));
    }

    #[test]
    fn no_nose_where_the_target_is_not_beside_the_body_or_the_edge_is_too_short() {
        assert_eq!(nose_on(target(150., 120., 40., 20.)), NoseShape::default());
        assert_eq!(nose_on(target(150., 170., 40., 20.)), NoseShape::default());
        let above = target(130., 40., 40., 30.);
        assert_eq!(nose_in(px(50.), Nose::toward(above, px(28.), px(10.), px(6.), px(5.))), NoseShape::default());
    }

    #[test]
    fn a_rounded_tip_keeps_the_base_width_and_the_bend_stays_under_the_height() {
        let above = target(130., 40., 40., 30.);
        for (width, height, tip, blend) in [(28., 10., 6., 5.), (16., 12., 8., 5.), (30., 8., 3., 40.)] {
            let shape = nose_in(px(200.), Nose::toward(above, px(width), px(height), px(tip), px(blend)));
            let base = (shape.height - shape.tip) * shape.slope + shape.tip * shape.slope.hypot(1.);
            assert!((base - width / 2.).abs() < 1e-3, "{width} {height} {tip}: {base}");
            assert!(shape.blend <= shape.height);
        }
    }

    #[test]
    fn a_pop_points_with_a_nose_unless_the_theme_has_noses_off() {
        let cx = app();
        let above = target(130., 40., 40., 30.);
        let (mut pop, gap) = cx.update(|cx| pop_toward(above, cx));
        assert!(pop.style().nose.is_some());
        let (mut plain, short) = cx.update(|cx| {
            crate::testing::set_knobs(cx, Knobs { nose: false, ..Knobs::default() });
            pop_toward(above, cx)
        });
        assert!(plain.style().nose.is_none());
        assert!(px(0.) < short && short < gap, "{short:?} {gap:?}");
    }

    #[test]
    fn a_nose_is_sharp_where_the_theme_has_no_rounding_glass_included_and_soft_otherwise() {
        let cx = app();
        let above = target(130., 40., 40., 30.);
        let nose = |knobs: Knobs| {
            cx.update(|cx| {
                crate::testing::set_knobs(cx, knobs);
                pop_toward(above, cx).0.style().nose.unwrap()
            })
        };
        let soft = nose(Knobs { radius: 8., ..Knobs::default() });
        assert!(soft.tip > px(0.) && soft.blend > px(0.));
        for surface in [Surface::Flat, Surface::Glass] {
            let sharp = nose(Knobs { radius: 0., surface, ..Knobs::default() });
            assert_eq!((sharp.tip, sharp.blend), (px(0.), px(0.)), "{surface:?}");
        }
    }
}
