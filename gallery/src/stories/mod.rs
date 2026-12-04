//! The stories: samples of a kit control on the canvas, each a small view with its own state, in the kit's folders.

mod button;
mod collapsible;
mod dialog;
mod feedback;
mod form;
mod grip;
mod menu;
mod nav;
mod popover;
mod surface;
mod text;
mod toast;
mod tooltip;
mod tour;

use gpui_kit::{AnyView, App, Context, Div, IntoElement, Render, Window, div, prelude::*};
use tweak_ui::{
    Text, tokens,
    widgets::{eyebrow, text},
};

/// A page of the sidebar's tree.
pub struct Story {
    pub group: &'static str,
    pub name: &'static str,
    pub make: fn(&mut Window, &mut App) -> AnyView,
}

impl Story {
    /// `group/name`, lowercase: what `STORY` names.
    pub fn slug(&self) -> String {
        format!("{}/{}", self.group, self.name).to_lowercase()
    }
}

const fn story(group: &'static str, name: &'static str, make: fn(&mut Window, &mut App) -> AnyView) -> Story {
    Story { group, name, make }
}

/// In the sidebar's order: a group's stories together.
pub static STORIES: &[Story] = &[
    story("Text", "Roles", text::make),
    story("Surface", "Surfaces", surface::make),
    story("Surface", "Grip", grip::make),
    story("Button", "Button", button::make),
    story("Form", "Checkbox", form::checkbox::make),
    story("Form", "Radio group", form::radio::make),
    story("Form", "Switch", form::switch::make),
    story("Form", "Segmented", form::segmented::make),
    story("Form", "Slider", form::slider::make),
    story("Form", "Number input", form::number::make),
    story("Form", "Field", form::field::make),
    story("Form", "Input", form::input::make),
    story("Form", "Textarea", form::textarea::make),
    story("Form", "Swatch", form::swatch::make),
    story("Menu", "Dropdown", menu::dropdown::make),
    story("Menu", "List box", menu::list::make),
    story("Menu", "Context menu", menu::context::make),
    story("Nav", "Tabs", nav::tabs::make),
    story("Nav", "Pager", nav::pager::make),
    story("Feedback", "Progress", feedback::progress::make),
    story("Feedback", "Callout", feedback::callout::make),
    story("Disclosure", "Collapsible", collapsible::make),
    story("Overlay", "Dialog", dialog::make),
    story("Overlay", "Toast", toast::make),
    story("Overlay", "Popover", popover::make),
    story("Overlay", "Tooltip", tooltip::make),
    story("Tour", "Tour", tour::make),
];

/// A story's view from its state's constructor.
fn view<V: Render>(cx: &mut App, build: impl FnOnce(&mut gpui_kit::Context<V>) -> V) -> AnyView {
    cx.new(build).into()
}

/// The story's sections, one under another.
fn page(cx: &App) -> Div {
    div().flex().flex_col().gap(tokens(cx).u(8.))
}

/// A named section: its samples go under the title.
fn section(title: &'static str, cx: &App) -> Div {
    div().flex().flex_col().gap(tokens(cx).u(3.)).child(eyebrow(title, cx))
}

/// Samples side by side.
fn row(cx: &App) -> Div {
    div().flex().flex_wrap().items_center().gap(tokens(cx).u(3.))
}

/// A control and its label beside it.
fn labelled(control: impl IntoElement, label: &'static str, cx: &App) -> Div {
    div().flex().items_center().gap(tokens(cx).u(2.5)).child(control).child(text(Text::Body, label, cx))
}

/// A control's callback that sets its story's state: `set` runs on the view, which repaints.
fn setter<V: 'static, T>(cx: &Context<V>, set: impl Fn(&mut V, T) + 'static) -> impl Fn(T, &mut Window, &mut App) + 'static {
    let this = cx.weak_entity();
    move |value, _, cx| {
        this.update(cx, |view, cx| {
            set(view, value);
            cx.notify();
        })
        .ok();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_registry_names_every_story_once_with_a_group_together() {
        let slugs: Vec<_> = STORIES.iter().map(Story::slug).collect();
        let mut seen = slugs.clone();
        seen.sort();
        seen.dedup();
        assert_eq!(seen.len(), slugs.len());
        let groups: Vec<_> = STORIES.iter().map(|story| story.group).collect();
        assert!(
            groups.chunk_by(|a, b| a == b).count() == groups.iter().collect::<std::collections::HashSet<_>>().len(),
            "a group is one run"
        );
    }
}
