//! The pages of one thing, a picture among a pin's pictures: arrows to the previous and the next over its content, which
//! page it is, and Left, Right, Home and End while the focus is inside. It draws no page and keeps none: `at` is the one
//! shown and `on_page` is told the one asked for.

use gpui_kit::{
    AnyElement, App, Div, ElementId, InteractiveElement, IntoElement, KeyBinding, ParentElement, RenderOnce, Role as Aria, SharedString,
    Stateful, Styled, Window, actions, base::StyledExt, div, prelude::*,
};

use crate::{
    Radius, Text, tokens,
    widgets::{
        Handler, Press,
        button::{glyph, icon, icon_button},
        control::id_of,
        forward::{bare, element},
        text,
    },
    words::words,
};

actions!(
    kit_pager,
    [
        /// Left: the page before, the last from the first.
        PagePrevious,
        /// Right: the page after, the first from the last.
        PageNext,
        PageFirst,
        PageLast
    ]
);

/// The key context a pager sets on its element, and the keys are bound in: one set by the caller replaces it.
pub const PAGER_CONTEXT: &str = "Pager";

pub(super) fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("left", PagePrevious, Some(PAGER_CONTEXT)),
        KeyBinding::new("right", PageNext, Some(PAGER_CONTEXT)),
        KeyBinding::new("home", PageFirst, Some(PAGER_CONTEXT)),
        KeyBinding::new("end", PageLast, Some(PAGER_CONTEXT)),
    ]);
}

/// `content`, one page of `count`, with the way to the others. Nothing is drawn over it for one page or none.
#[derive(IntoElement)]
pub struct Pager {
    name: SharedString,
    at: usize,
    count: usize,
    glyphs: (&'static str, &'static str),
    label: Option<SharedString>,
    on_page: Option<Handler<usize>>,
    children: Vec<AnyElement>,
    root: Stateful<Div>,
}

/// A pager named `name` and keyed `id`, at page `at` (from 0) of `count`; its children are the page's content, which the
/// caller changes as `on_page` asks. Give it a size: the arrows sit at its sides, the counter at its foot.
pub fn pager(id: impl Into<ElementId>, name: impl Into<SharedString>, at: usize, count: usize) -> Pager {
    Pager {
        name: name.into(),
        at,
        count,
        glyphs: (glyph::CHEVRON_LEFT, glyph::CHEVRON_RIGHT),
        label: None,
        on_page: None,
        children: Vec::new(),
        root: div().id(id),
    }
}

impl Pager {
    /// Called with the page asked for, by an arrow or a key: the caller shows it.
    pub fn on_page(mut self, on_page: impl Fn(usize, &mut Window, &mut App) + 'static) -> Self {
        self.on_page = Some(std::rc::Rc::new(on_page));
        self
    }

    /// The svgs of the arrows, paths in the app's assets, over the stock chevrons.
    pub fn glyphs(mut self, previous: &'static str, next: &'static str) -> Self {
        self.glyphs = (previous, next);
        self
    }

    /// What the shown page is, before its place in the counter.
    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }
}

impl ParentElement for Pager {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

element!(Pager, root, stateful);

/// The page before `at`, going round.
fn before(at: usize, count: usize) -> usize {
    (at + count - 1) % count
}

/// The page after `at`, going round.
fn after(at: usize, count: usize) -> usize {
    (at + 1) % count
}

impl RenderOnce for Pager {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { name, at, count, glyphs, label, on_page, children, mut root } = self;
        let id = id_of(&mut root);
        let (root, style) = bare(root);
        let root = root.relative().role(Aria::Group).aria_label(name).key_context(PAGER_CONTEXT).children(children);
        let Some(go) = on_page.filter(|_| count > 1) else { return root.refine_style(&style) };
        let t = tokens(cx);
        let words = words(cx);
        let arrow = |side: &'static str, name: SharedString, path: &'static str, to: usize| {
            let go = go.clone();
            let button = icon_button((id.clone(), side), name, icon(path, 14., t.color.text_2), 32., cx)
                .bg(t.color.scrim)
                .keeps_focus()
                .on_press(move |_, window, cx| {
                    cx.stop_propagation();
                    go(to, window, cx);
                });
            let edge = div().absolute().top_0().bottom_0().flex().items_center();
            if side == "previous" { edge.left(t.u(2.)).child(button) } else { edge.right(t.u(2.)).child(button) }
        };
        let place = label.map_or_else(|| format!("{} / {count}", at + 1), |label| format!("{label} · {} / {count}", at + 1));
        let counter =
            text(Text::Tag, place, cx).px(t.u(2.)).py(t.u(0.5)).rounded(t.radius(Radius::Sm)).bg(t.color.scrim).text_color(t.color.text_2);
        let (go_before, go_after, go_first, go_last) = (go.clone(), go.clone(), go.clone(), go.clone());
        root.child(arrow("previous", words.previous, glyphs.0, before(at, count)))
            .child(arrow("next", words.next, glyphs.1, after(at, count)))
            .child(div().absolute().bottom(t.u(2.)).left_0().right_0().flex().justify_center().child(counter))
            .on_action(move |_: &PagePrevious, window, cx| go_before(before(at, count), window, cx))
            .on_action(move |_: &PageNext, window, cx| go_after(after(at, count), window, cx))
            .on_action(move |_: &PageFirst, window, cx| go_first(0, window, cx))
            .on_action(move |_: &PageLast, window, cx| go_last(count - 1, window, cx))
            .refine_style(&style)
    }
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc};

    use gpui_kit::{
        Context, FocusHandle, InteractiveElement, IntoElement, ParentElement, Render, StatefulInteractiveElement, Styled, Window, div, px,
    };

    use super::{after, before, pager};
    use crate::testing::{app, click, draw, press, window_of};

    #[test]
    fn the_pages_go_round() {
        assert_eq!((before(0, 3), before(1, 3), before(2, 3)), (2, 0, 1));
        assert_eq!((after(0, 3), after(1, 3), after(2, 3)), (1, 2, 0));
        assert_eq!((before(0, 2), after(1, 2)), (1, 0));
    }

    /// A pager at the first of three pages, in a parent that counts clicks.
    struct Host {
        root: FocusHandle,
        went: Rc<Cell<Option<usize>>>,
        clicks: Rc<Cell<u32>>,
        count: usize,
    }

    impl Render for Host {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            let (went, clicks) = (self.went.clone(), self.clicks.clone());
            div().id("parent").size_full().on_click(move |_, _, _| clicks.set(clicks.get() + 1)).child(
                pager("p", "Pictures", 0, self.count).track_focus(&self.root).size(px(200.)).on_page(move |at, _, _| went.set(Some(at))),
            )
        }
    }

    /// The page last asked for and how many presses reached the parent.
    type Seen = (Rc<Cell<Option<usize>>>, Rc<Cell<u32>>);

    fn host(count: usize) -> (gpui_kit::TestAppContext, gpui_kit::AnyWindowHandle, Seen) {
        let mut cx = app();
        let (went, clicks) = (Rc::new(Cell::new(None)), Rc::new(Cell::new(0)));
        let window = window_of(&mut cx, {
            let (went, clicks) = (went.clone(), clicks.clone());
            move |root| Host { root, went, clicks, count }
        });
        draw(&mut cx, window);
        (cx, window, (went, clicks))
    }

    #[test]
    fn the_arrow_keys_ask_for_the_page_beside_and_the_ends() {
        let (mut cx, window, (went, _)) = host(3);
        for (keys, asked) in [("right", 1), ("left", 2), ("end", 2), ("home", 0)] {
            went.set(None);
            press(&mut cx, window, keys);
            assert_eq!(went.get(), Some(asked), "{keys}");
        }
    }

    #[test]
    fn an_arrow_asks_for_its_page_and_its_press_goes_no_further() {
        let (mut cx, window, (went, clicks)) = host(3);
        click(&mut cx, window, 176., 100.);
        assert_eq!((went.get(), clicks.get()), (Some(1), 0), "the next arrow, at the right edge");
        click(&mut cx, window, 24., 100.);
        assert_eq!((went.get(), clicks.get()), (Some(2), 0), "the previous arrow goes round to the last");
        click(&mut cx, window, 100., 20.);
        assert_eq!(clicks.get(), 1, "a press on the page itself reaches the parent");
    }

    #[test]
    fn one_page_has_no_arrows_and_no_keys() {
        let (mut cx, window, (went, clicks)) = host(1);
        press(&mut cx, window, "right");
        click(&mut cx, window, 176., 100.);
        assert_eq!((went.get(), clicks.get()), (None, 1));
    }
}
