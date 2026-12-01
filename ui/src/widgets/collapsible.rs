use std::{cell::Cell, rc::Rc};

use gpui_kit::base::StyledExt;
use gpui_kit::{
    AnyElement, App, Div, ElementId, IntoElement, ParentElement, Pixels, RenderOnce, Role as Aria, SharedString, Window, div, prelude::*,
    px,
};

use crate::{
    motion::slide,
    tokens,
    widgets::{
        Handler,
        button::glyph,
        control::{Press, control},
        forward::{bare, element},
        icon,
    },
};

const GLYPH: f32 = 14.;

struct Fold {
    id: ElementId,
    name: SharedString,
    open: bool,
    on_toggle: Handler<bool>,
}

/// A header over a body. With `fold` the whole header is a button with a chevron at its end that opens and closes the
/// body; without it the body is always there. The caller keeps whether it is open, as a select's owner does. The body
/// grows and shrinks while the theme's motion allows it, and is no part of the tree once it has shrunk.
#[derive(IntoElement)]
pub struct Collapsible {
    header: AnyElement,
    trailing: Option<AnyElement>,
    fold: Option<Fold>,
    glyphs: (&'static str, &'static str),
    body: Vec<AnyElement>,
    root: Div,
}

pub fn collapsible(header: impl IntoElement) -> Collapsible {
    Collapsible {
        header: header.into_any_element(),
        trailing: None,
        fold: None,
        glyphs: (glyph::CHEVRON_DOWN, glyph::CHEVRON_UP),
        body: Vec::new(),
        root: div(),
    }
}

impl Collapsible {
    /// Makes the header a button named `name`, which sends the state it asks for.
    pub fn fold(
        self,
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        open: bool,
        on_toggle: impl Fn(bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.fold_with(id, name, open, Rc::new(on_toggle))
    }

    /// `fold` for a callback already boxed.
    pub(crate) fn fold_with(
        mut self,
        id: impl Into<ElementId>,
        name: impl Into<SharedString>,
        open: bool,
        on_toggle: Handler<bool>,
    ) -> Self {
        self.fold = Some(Fold { id: id.into(), name: name.into(), open, on_toggle });
        self
    }

    /// Controls at the header's end, beside it and not in it: a press on them is theirs, and never folds the body.
    pub fn trailing(mut self, controls: impl IntoElement) -> Self {
        self.trailing = Some(controls.into_any_element());
        self
    }

    /// The svgs of the chevron closed and open, paths in the app's assets, over the stock down and up.
    pub fn glyphs(mut self, closed: &'static str, open: &'static str) -> Self {
        self.glyphs = (closed, open);
        self
    }
}

impl ParentElement for Collapsible {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.body.extend(elements);
    }
}

element!(Collapsible, root);

impl RenderOnce for Collapsible {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { header, trailing, fold, glyphs, body, root } = self;
        let (root, style) = bare(root);
        let t = tokens(cx);
        let gap = t.u(2.);
        let column = root.flex().flex_col();
        let body = (!body.is_empty()).then(|| div().flex().flex_col().gap(gap).pt(gap).children(body));
        // The header and its controls in a row; the controls are no part of what folds.
        let beside = |head: AnyElement, trailing: Option<AnyElement>| match trailing {
            Some(trailing) => {
                div().flex().items_center().gap(gap).child(div().flex_1().min_w_0().child(head)).child(trailing).into_any_element()
            }
            None => head,
        };
        let Some(Fold { id, name, open, on_toggle }) = fold else {
            return column.child(beside(header, trailing)).children(body).refine_style(&style);
        };
        let chevron = icon(if open { glyphs.1 } else { glyphs.0 }, GLYPH, t.color.text_3);
        let row = div()
            .id(id.clone())
            .flex()
            .items_center()
            .justify_between()
            .gap(gap)
            .w_full()
            .cursor_pointer()
            .child(div().min_w_0().flex_1().child(header))
            .child(chevron);
        let head = control(row, Aria::Button, name, cx).aria_expanded(open).on_press(move |_, window, cx| on_toggle(!open, window, cx));
        let head = beside(head.into_any_element(), trailing);
        let body = body.and_then(|body| {
            let progress = slide((id.clone(), "reveal"), open, window, cx);
            if !open && progress == 0. {
                return None;
            }
            // gpui-base's `MotionReveal` sizes itself only after its own first prepaint: a body that starts to close
            // would be zero tall for a frame. The height of the last frame is kept here instead; a body at rest is
            // unclipped, whatever overhangs it shows.
            let seen = window.use_keyed_state((id, "height"), cx, |_, _| Cell::<Pixels>::new(px(0.)));
            let moving = !open || progress < 1.;
            let remember = seen.clone();
            Some(
                div()
                    .on_children_prepainted(move |bounds, _, cx| remember.read(cx).set(bounds[0].size.height))
                    .when(moving, |clip| clip.h(seen.read(cx).get() * progress).overflow_hidden())
                    .child(body.flex_none()),
            )
        });
        column.child(head).children(body).refine_style(&style)
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc, time::Duration};

    use gpui_kit::{Context, Render, TestAppContext};
    use tweak_theme::{Knobs, Motion};

    use super::*;
    use crate::testing::{app, draw, set_knobs, window_of};

    /// A folding header over a 40 px body, and the height the pair is drawn at.
    struct Fold {
        open: bool,
        height: Rc<Cell<f32>>,
    }

    impl Render for Fold {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let height = self.height.clone();
            div().on_children_prepainted(move |bounds, _, _| height.set(bounds[0].size.height.into())).child(
                collapsible(div().h(px(20.)).child("Header")).fold("fold", "Details", self.open, |_, _, _| {}).child(div().h(px(40.))),
            )
        }
    }

    /// The heights closed, a third of the way into opening, open, as it starts to close, and closed again, at the level
    /// `motion`.
    fn heights(motion: Motion) -> [f32; 5] {
        let mut cx: TestAppContext = app();
        cx.update(|cx| set_knobs(cx, Knobs { motion, ..Knobs::default() }));
        let height = Rc::new(Cell::new(0.));
        let window = window_of(&mut cx, {
            let height = height.clone();
            move |_| Fold { open: false, height }
        });
        let view = window.downcast::<Fold>().unwrap();
        let mut at = |open: Option<bool>, elapsed: Duration, frames: usize| {
            if let Some(open) = open {
                view.update(&mut cx, |view, _, cx| {
                    view.open = open;
                    cx.notify();
                })
                .unwrap();
            }
            cx.executor().advance_clock(elapsed);
            (0..frames).for_each(|_| draw(&mut cx, window));
            height.get()
        };
        let closed = at(None, Duration::ZERO, 3);
        let opening = at(Some(true), Duration::from_millis(60), 3);
        let open = at(None, Duration::from_secs(1), 3);
        let closing = at(Some(false), Duration::ZERO, 1);
        let closed_again = at(None, Duration::from_secs(1), 3);
        [closed, opening, open, closing, closed_again]
    }

    #[test]
    fn a_body_grows_and_shrinks_with_full_motion_and_snaps_with_none() {
        let [closed, opening, open, closing, closed_again] = heights(Motion::Full);
        assert!(closed_again == closed && open > closed, "{closed} {open} {closed_again}");
        assert!(opening > closed && opening < open, "{closed} {opening} {open}");
        assert_eq!(closing, open, "a body that starts to close is not smaller for it, not even for its first frame");
        let [closed, opening, open, ..] = heights(Motion::None);
        assert!(opening == open && open > closed, "{closed} {opening} {open}");
    }

    /// A folding header 300 px wide, its control 20 px at the end, and what each did.
    struct Trailing {
        folds: Rc<Cell<usize>>,
        marks: Rc<Cell<usize>>,
    }

    impl Render for Trailing {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let (folds, marks) = (self.folds.clone(), self.marks.clone());
            div().w(px(300.)).child(
                collapsible(div().h(px(30.)).child("Header"))
                    .fold("fold", "Details", false, move |_, _, _| folds.set(folds.get() + 1))
                    .trailing(div().id("mark").w(px(20.)).h(px(30.)).on_click(move |_, _, _| marks.set(marks.get() + 1)))
                    .child(div().h(px(40.))),
            )
        }
    }

    #[test]
    fn a_control_at_the_headers_end_is_pressed_alone_and_the_header_folds() {
        let mut cx: TestAppContext = app();
        let (folds, marks) = (Rc::new(Cell::new(0)), Rc::new(Cell::new(0)));
        let window = window_of(&mut cx, {
            let (folds, marks) = (folds.clone(), marks.clone());
            move |_| Trailing { folds, marks }
        });
        draw(&mut cx, window);
        crate::testing::click(&mut cx, window, 290., 15.);
        assert_eq!((folds.get(), marks.get()), (0, 1), "the control is the control's");
        crate::testing::click(&mut cx, window, 20., 15.);
        assert_eq!((folds.get(), marks.get()), (1, 1), "the rest of the header folds");
    }
}
