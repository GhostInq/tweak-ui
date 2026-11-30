use gpui_kit::{
    AnyElement, App, Div, IntoElement, ParentElement, RenderOnce, SharedString, Styled, Window, base::StyledExt, div, prelude::*, px,
};

use crate::{
    Text, tokens,
    widgets::{
        DialogHandle, Press,
        button::glyph,
        forward::{bare, dress, element},
        icon, icon_button, name, pop, text,
    },
};

/// The width a card is its own up to; a narrower window narrows it.
const WIDTH: f32 = 420.;
/// A headed card's title bar.
const BAR: f32 = 44.;

/// What a dialog is made of: a `pop` with a title, a description, a body (its children) and actions at the end.
#[derive(IntoElement)]
pub struct DialogCard {
    title: Option<SharedString>,
    description: Option<SharedString>,
    body: Vec<AnyElement>,
    actions: Vec<AnyElement>,
    close: Option<DialogHandle>,
    close_label: SharedString,
    headed: bool,
    root: Div,
}

pub fn dialog_card() -> DialogCard {
    DialogCard {
        title: None,
        description: None,
        body: Vec::new(),
        actions: Vec::new(),
        close: None,
        close_label: "Close".into(),
        headed: false,
        root: div(),
    }
}

impl DialogCard {
    pub fn title(mut self, title: impl Into<SharedString>) -> Self {
        self.title = Some(title.into());
        self
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    /// A cross at the title's end that closes the dialog `handle` is of.
    pub fn closable(mut self, handle: &DialogHandle) -> Self {
        self.close = Some(handle.clone());
        self
    }

    /// What the cross is called, in the app's language: its name for assistive tech and its tip.
    pub fn close_label(mut self, label: impl Into<SharedString>) -> Self {
        self.close_label = label.into();
        self
    }

    /// The title in a bar over a rule, and the body flush under it: it pads itself and scrolls what it holds. For a card
    /// of tabs or lists, which brings its own buttons: it has no description and no actions.
    pub fn headed(mut self) -> Self {
        self.headed = true;
        self
    }

    /// The buttons at the card's end, in order; the last is the one that goes on.
    pub fn actions(mut self, actions: impl IntoIterator<Item = impl IntoElement>) -> Self {
        self.actions.extend(actions.into_iter().map(IntoElement::into_any_element));
        self
    }
}

impl ParentElement for DialogCard {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.body.extend(elements);
    }
}

element!(DialogCard, root);

impl RenderOnce for DialogCard {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let t = tokens(cx);
        let Self { title, description, body, actions, close, close_label, headed, root } = self;
        debug_assert!(!headed || (description.is_none() && actions.is_empty()), "a headed card's body brings its own text and buttons");
        let (root, style) = bare(root);
        let cross = close.map(|handle| {
            icon_button("dialog-cross", close_label, icon(glyph::X, 14., t.color.text_3), 26., cx)
                .on_press(move |_, window, cx| handle.close(window, cx))
        });
        let title = title.map(|title| match headed {
            true => text(Text::Heading, title, cx).text_color(t.color.text_1).into_any_element(),
            false => name(title, cx).into_any_element(),
        });
        let head = (title.is_some() || cross.is_some()).then(|| {
            let head = div().flex().items_center().justify_between().gap(t.u(2.)).children(title).children(cross);
            match headed {
                true => head.h(px(BAR)).flex_none().pl(t.u(4.)).pr(t.u(1.5)).border_b_1().border_color(t.color.stroke_1),
                false => head,
            }
        });
        let card = dress(root, pop(cx)).w(px(WIDTH)).min_w_0().max_w_full().min_h_0().flex().flex_col().children(head);
        if headed {
            return card.overflow_hidden().children(body).refine_style(&style);
        }
        // A body taller than the window scrolls between the title and the actions, which stay in view.
        card.p(t.u(5.))
            .gap(t.u(3.))
            .children(description.map(|text_| text(Text::Body, text_, cx).text_color(t.color.text_2)))
            .when(!body.is_empty(), |card| {
                card.child(div().id("body").flex().flex_col().gap(t.u(3.)).min_h_0().overflow_y_scroll().children(body))
            })
            .when(!actions.is_empty(), |card| card.child(div().flex().justify_end().gap(t.u(2.)).pt(t.u(2.)).children(actions)))
            .refine_style(&style)
    }
}
