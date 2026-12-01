//! A panel's edge the pointer sizes it by: gpui-base's resize handle (the band, its cursor, the drag) in the kit's look,
//! over the panel's sizes: a free range and stops under it, each taken only once the pointer reaches it.

use std::{cell::Cell, rc::Rc};

use gpui_kit::{
    App, Axis, Context, Div, DragMoveEvent, ElementId, Empty, IntoElement, Render, Role as Aria, SharedString, Window,
    base::{ResizeHandleRenderer, ResizeHandleState, resize_handle},
    div,
    prelude::*,
    px,
};

use crate::{motion::fade_to, tokens};

/// Where a hidden panel's edge waits: far enough in for its whole band to be in the window.
const INSET: f32 = 4.;

/// The sizes a panel takes: any from `min` to `max`, and `stops` under `min`, ascending (a rail, 0 to hide it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Span {
    pub min: f32,
    pub max: f32,
    pub stops: &'static [f32],
}

impl Span {
    /// The size a drag at `raw` lands on from `from`: a stop once `raw` reaches it, the free range once `raw` reaches
    /// `min`; between them the size stays, so a small move does not flip a panel between two shapes.
    pub fn resolve(&self, from: f32, raw: f32) -> f32 {
        let top = self.stops.len();
        let rung = |at: usize| if at < top { self.stops[at] } else { self.min };
        let mut at = if from >= self.min { top } else { self.stops.iter().position(|&stop| stop == from).unwrap_or(top) };
        while at > 0 && raw <= rung(at - 1) {
            at -= 1;
        }
        while at < top && raw >= rung(at + 1) {
            at += 1;
        }
        if at == top { raw.clamp(self.min, self.max) } else { rung(at) }
    }
}

/// What a grip's drag carries. It draws nothing under the pointer.
#[derive(Clone)]
struct Held;

impl Render for Held {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        Empty
    }
}

/// The trailing edge of a panel `size` wide at its parent's start, which the pointer drags along `span`: `on_resize` gets
/// each size it lands on. A hidden panel's (`size` 0) waits at the parent's start, lit when the pointer finds it: the
/// way back. `name` says what it sizes.
pub fn grip(
    id: impl Into<ElementId>,
    name: impl Into<SharedString>,
    size: f32,
    span: Span,
    on_resize: impl Fn(f32, &mut Window, &mut App) + 'static,
) -> Div {
    let at = size.max(INSET);
    // Every grip's drag carries a `Held`: this one follows only the drag its own band holds.
    let held = Rc::new(Cell::new(false));
    let band = resize_handle::<Held, Held>(id, Axis::Horizontal)
        .with_appearance(line(held.clone()))
        .on_drag(Held, |_, _, _, cx| cx.new(|_| Held))
        .role(Aria::Splitter)
        .aria_label(name)
        .on_drag_move(move |event: &DragMoveEvent<Held>, window, cx| {
            if !held.get() {
                return;
            }
            // From the panel's start (the band straddles `at`), in whole pixels: a fraction blurs the panel's text.
            let raw = (at + f32::from(event.event.position.x - event.bounds.center().x)).round();
            let next = span.resolve(size, raw);
            if next != size {
                on_resize(next, window, cx);
            }
        });
    div().absolute().top_0().left(px(at)).h_full().w(px(0.)).child(band)
}

/// A 2 px accent line over the band's hairline, lit by the pointer. Base tells the band's state to its look alone: the
/// look notes in `held` whether the pointer holds this band.
fn line(held: Rc<Cell<bool>>) -> ResizeHandleRenderer {
    Rc::new(move |handle, window, cx| {
        held.set(handle.is_active());
        let lit = match handle.state() {
            ResizeHandleState::Idle => 0.,
            ResizeHandleState::Hovered => 0.7,
            ResizeHandleState::Pressed | ResizeHandleState::Dragging => 1.,
        };
        let opacity = fade_to("grip-line", lit, window, cx);
        let accent = tokens(cx).color.accent.base;
        // The band's content box is the 1 px hairline: the line overhangs it evenly.
        let line = div().h_full().w(px(2.)).ml(px(-0.5)).rounded_full().bg(accent).opacity(opacity);
        Some(div().flex_none().h_full().w(px(1.)).child(line).into_any_element())
    })
}

#[cfg(test)]
mod tests {
    use std::{cell::RefCell, rc::Rc};

    use gpui_kit::{
        AnyWindowHandle, Context, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PlatformInput, Render,
        TestAppContext, Window, div, point, prelude::*, px,
    };

    use super::{Span, grip};
    use crate::testing::{app, draw, window_of};

    const RAIL: f32 = 64.;
    const SPAN: Span = Span { min: 200., max: 400., stops: &[0., RAIL] };

    #[test]
    fn the_free_range_clamps_and_a_stop_waits_for_the_pointer() {
        assert_eq!(SPAN.resolve(248., 300.), 300.);
        assert_eq!(SPAN.resolve(248., 900.), 400.);
        assert_eq!(SPAN.resolve(248., 120.), 200., "between the rail and the range the size stays at its rung");
        assert_eq!(SPAN.resolve(248., 64.), RAIL);
        assert_eq!(SPAN.resolve(248., -10.), 0., "a jump past both stops lands on the last");
    }

    #[test]
    fn a_stop_is_left_only_once_the_pointer_reaches_the_next() {
        assert_eq!(SPAN.resolve(RAIL, 150.), RAIL);
        assert_eq!(SPAN.resolve(RAIL, 200.), 200.);
        assert_eq!(SPAN.resolve(RAIL, 0.), 0.);
        assert_eq!(SPAN.resolve(0., 40.), 0.);
        assert_eq!(SPAN.resolve(0., 64.), RAIL);
        assert_eq!(SPAN.resolve(0., 260.), 260.);
    }

    #[test]
    fn without_a_rail_the_panel_hides_from_the_range() {
        let bare = Span { stops: &[0.], ..SPAN };
        assert_eq!(bare.resolve(248., 64.), 200.);
        assert_eq!(bare.resolve(248., 0.), 0.);
        assert_eq!(bare.resolve(0., 120.), 0.);
        assert_eq!(bare.resolve(0., 210.), 210.);
        assert_eq!(bare.resolve(RAIL, 120.), 200., "a size off every stop is in the range");
    }

    struct Panel {
        size: Rc<RefCell<f32>>,
        sent: Rc<RefCell<Vec<f32>>>,
    }

    impl Render for Panel {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let size = *self.size.borrow();
            let (kept, sent, view) = (self.size.clone(), self.sent.clone(), cx.weak_entity());
            let edge = grip("edge", "Resize the panel", size, SPAN, move |next, _, cx| {
                sent.borrow_mut().push(next);
                *kept.borrow_mut() = next;
                view.update(cx, |_, cx| cx.notify()).ok();
            });
            // Another panel's edge of the same name, under the first: it follows no drag of the first's.
            let other = grip("edge", "Resize the other panel", 300., SPAN, |_, _, _| panic!("the other edge moved"));
            let first = div().id("first").relative().flex().h(px(100.)).child(div().w(px(size)).h_full()).child(edge);
            div().size_full().flex().flex_col().child(first).child(div().id("second").relative().h(px(100.)).child(other))
        }
    }

    fn panel(size: f32) -> (TestAppContext, AnyWindowHandle, Rc<RefCell<Vec<f32>>>) {
        let mut cx = app();
        let sent = Rc::new(RefCell::new(Vec::new()));
        let window = window_of(&mut cx, {
            let sent = sent.clone();
            move |_| Panel { size: Rc::new(RefCell::new(size)), sent }
        });
        draw(&mut cx, window);
        (cx, window, sent)
    }

    fn send(cx: &mut TestAppContext, window: AnyWindowHandle, event: PlatformInput) {
        cx.update_window(window, |_, window, cx| window.dispatch_event(event, cx)).unwrap();
        draw(cx, window);
    }

    /// A press at `from`, through each of `to`, and a release at the last.
    fn drag(cx: &mut TestAppContext, window: AnyWindowHandle, from: f32, to: &[f32]) {
        let at = |x: f32| point(px(x), px(50.));
        let modifiers = Default::default();
        send(
            cx,
            window,
            PlatformInput::MouseDown(MouseDownEvent {
                button: MouseButton::Left,
                position: at(from),
                modifiers,
                click_count: 1,
                first_mouse: false,
            }),
        );
        for &x in to {
            send(
                cx,
                window,
                PlatformInput::MouseMove(MouseMoveEvent { position: at(x), pressed_button: Some(MouseButton::Left), modifiers }),
            );
        }
        let last = to.last().copied().unwrap_or(from);
        send(cx, window, PlatformInput::MouseUp(MouseUpEvent { button: MouseButton::Left, position: at(last), modifiers, click_count: 1 }));
    }

    #[test]
    fn a_drag_of_the_edge_sizes_the_panel_through_its_stops() {
        let (mut cx, window, sent) = panel(248.);
        drag(&mut cx, window, 248., &[244., 300., 150., 60., -5.]);
        assert_eq!(*sent.borrow(), [300., 200., RAIL, 0.]);
    }

    #[test]
    fn a_hidden_panels_edge_waits_at_the_start_and_brings_it_back() {
        let (mut cx, window, sent) = panel(0.);
        drag(&mut cx, window, 4., &[8., 70., 260.]);
        assert_eq!(*sent.borrow(), [RAIL, 260.]);
    }
}
