use std::rc::Rc;

use gpui_kit::base::StyledExt;
use gpui_kit::{AnyElement, App, Div, ElementId, Orientation, Role as Aria, SharedString, Stateful, Window, div, prelude::*, px};

use crate::{
    Text, tokens,
    widgets::{
        Handler, Size,
        control::control,
        forward::{bare, element},
        roving,
        text::styled,
    },
};

/// The strip of a tab set, one tab shown at a time: one tab stop, at the current tab; the arrows, Home and End pick.
/// A tab's label is its identity. The panel is the caller's, drawn by the current index. A strip runs along the top, or
/// down the side as a rail (`vertical`); a tab may carry a badge. Along the top, `fill` shares the strip's width.
#[derive(IntoElement)]
pub struct Tabs {
    id: ElementId,
    labels: Vec<SharedString>,
    current: usize,
    on_pick: Handler<usize>,
    vertical: bool,
    fill: bool,
    badges: Vec<(usize, SharedString, AnyElement)>,
    root: Stateful<Div>,
}

pub fn tabs(
    id: impl Into<ElementId>,
    name: impl Into<SharedString>,
    labels: impl IntoIterator<Item = impl Into<SharedString>>,
    current: usize,
    on_pick: impl Fn(usize, &mut Window, &mut App) + 'static,
) -> Tabs {
    let labels = labels.into_iter().map(Into::into).collect();
    let id = id.into();
    Tabs {
        root: div().id(id.clone()).role(Aria::TabList).aria_label(name).aria_orientation(Orientation::Horizontal),
        id,
        labels,
        current,
        on_pick: Rc::new(on_pick),
        vertical: false,
        fill: false,
        badges: Vec::new(),
    }
}

impl Tabs {
    /// A rail down the side: the tabs one under another, each as wide as the rail, the picked one marked at its left.
    pub fn vertical(mut self) -> Self {
        self.vertical = true;
        self.root = self.root.aria_orientation(Orientation::Vertical);
        self
    }

    /// The tabs share the strip's width equally, each centered in its share: no room left after the last.
    pub fn fill(mut self) -> Self {
        self.fill = true;
        self
    }

    /// `badge`, a count or a mark, at the end of tab `at`; `description` is what it says to assistive tech.
    pub fn badge(mut self, at: usize, description: impl Into<SharedString>, badge: impl IntoElement) -> Self {
        self.badges.push((at, description.into(), badge.into_any_element()));
        self
    }
}

element!(Tabs, root, stateful);

impl RenderOnce for Tabs {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { id, labels, current, on_pick, vertical, fill, badges, root } = self;
        let (root, style) = bare(root);
        let handles = roving::stops(id.clone(), labels.iter().cloned().map(ElementId::from), Some(current), window, cx);
        let mut by_tab = if badges.is_empty() {
            Vec::new()
        } else {
            let mut slots: Vec<Option<(SharedString, AnyElement)>> = std::iter::repeat_with(|| None).take(labels.len()).collect();
            for (at, description, badge) in badges {
                // Keep the first badge per tab index, matching linear scan order.
                if let Some(slot) = slots.get_mut(at)
                    && slot.is_none()
                {
                    *slot = Some((description, badge));
                }
            }
            slots
        };
        let t = tokens(cx);
        let c = t.color;
        let sizing = t.character.controls[Size::Md as usize];
        let tabs = labels.into_iter().zip(&handles).enumerate().map(|(index, (label, handle))| {
            let picked = index == current;
            let badge = by_tab.get_mut(index).and_then(Option::take);
            let tab = styled(div(), Text::Label, t)
                .id(label.clone())
                .flex()
                .items_center()
                .gap(t.u(2.))
                .h(px(sizing.height))
                .px(t.u(3.))
                .text_size(t.text(sizing.text))
                .cursor_pointer()
                .border_color(if picked { c.accent.base } else { c.accent.base.opacity(0.) })
                .text_color(if picked { c.text_1 } else { c.text_2 })
                .when(!picked, |tab| tab.hover(move |style| style.text_color(c.text_1)))
                .map(|tab| match (vertical, fill) {
                    (true, _) => tab.justify_between().border_l_2(),
                    (false, true) => tab.flex_1().min_w_0().justify_center().border_b_2(),
                    (false, false) => tab.border_b_2(),
                })
                .child(label.clone());
            let description = badge.as_ref().map(|(description, _)| description.clone());
            let tab = match badge {
                Some((_, badge)) => tab.child(badge),
                None => tab,
            };
            let tab = control(tab, Aria::Tab, label, cx).aria_selected(picked);
            let tab = match description {
                Some(description) => tab.aria_description(description),
                None => tab,
            };
            roving::pick_item(tab, handle, index, &on_pick)
        });
        // The hairline is the first child, so the picked tab's mark paints over it: a border would paint after them.
        let hairline = div().absolute().bg(c.stroke_1);
        let (hairline, strip) = match vertical {
            true => (hairline.top_0().bottom_0().left_0().w(px(1.)), root.relative().flex().flex_col().gap(t.u(1.))),
            false => (hairline.left_0().right_0().bottom_0().h(px(1.)), root.relative().flex().gap(t.u(1.))),
        };
        let strip = strip.child(hairline).refine_style(&style);
        roving::pick_keys(strip.children(tabs), handles, on_pick)
    }
}
