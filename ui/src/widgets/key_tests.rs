//! The kit's keys in a headless window: Tab in a field, Escape in a dialog, an app's own binding.

use std::{cell::Cell, rc::Rc};

use gpui_kit::{
    AppContext, Context, Entity, FocusHandle, Focusable as _, IntoElement, KeyBinding, Render, TestAppContext, Window, actions,
    component::input::{InputState, TextareaState},
    div,
    prelude::*,
    px,
};
use tweak_theme::{Knobs, Motion};

use super::{Dialogs, dialog, dialog_card, input, navigable, root_context, textarea};
use crate::{
    Text,
    testing::{app, press, set_knobs, window_of},
};

/// A one-line field and a textarea between two stops.
struct Fields {
    root: FocusHandle,
    line: Entity<InputState>,
    area: Entity<TextareaState>,
    before: FocusHandle,
    after: FocusHandle,
}

impl Render for Fields {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        navigable(div().size_full())
            .track_focus(&self.root)
            .child(div().id("before").h(px(30.)).track_focus(&self.before))
            .child(input(&self.line, Text::Body, cx))
            .child(textarea(&self.area, "Notes", cx))
            .child(div().id("after").h(px(30.)).track_focus(&self.after))
    }
}

#[test]
fn tab_leaves_a_one_line_field_and_indents_in_a_textarea() {
    // Tab and Shift-Tab walk the stops as the kit binds them; a deeper context, gpui-base's textarea, takes them.
    let mut cx = app();
    let (before, after) = cx.update(|cx| (cx.focus_handle().tab_stop(true), cx.focus_handle().tab_stop(true)));
    let window = cx.add_window({
        let (before, after) = (before.clone(), after.clone());
        move |window, cx| {
            let root = cx.focus_handle();
            root.focus(window, cx);
            let line = cx.new(|cx| InputState::new(window, cx).default_value("one"));
            let area = cx.new(|cx| TextareaState::new(window, cx).default_value("a"));
            Fields { root, line, area, before, after }
        }
    });
    let at = |cx: &mut TestAppContext, handle: &FocusHandle| window.update(cx, |_, w, _| handle.is_focused(w)).unwrap();
    let field = window.read_with(&cx, |view, cx| (view.line.focus_handle(cx), view.area.focus_handle(cx))).unwrap();
    press(&mut cx, window.into(), "tab");
    assert!(at(&mut cx, &before));
    press(&mut cx, window.into(), "tab");
    assert!(at(&mut cx, &field.0), "the one-line field is a stop");
    press(&mut cx, window.into(), "tab");
    assert!(at(&mut cx, &field.1), "Tab left it for the next stop, the textarea");
    let value = |cx: &TestAppContext| window.read_with(cx, |view, cx| view.area.read(cx).value().to_string()).unwrap();
    press(&mut cx, window.into(), "tab");
    assert!(at(&mut cx, &field.1) && !at(&mut cx, &after), "gpui-base's own Tab in a textarea indents and keeps the focus");
    assert_eq!(value(&cx), "  a");
    press(&mut cx, window.into(), "shift-tab");
    assert!(at(&mut cx, &field.1), "Shift-Tab outdents there");
    assert_eq!(value(&cx), "a");
}

#[test]
fn escape_in_a_field_inside_a_dialog_closes_the_dialog() {
    let mut cx = app();
    cx.update(|cx| set_knobs(cx, Knobs { motion: Motion::None, ..Knobs::default() }));
    let window = cx.add_window(|window, cx| {
        let dialogs = Dialogs::new(window, cx);
        let root = cx.focus_handle();
        root.focus(window, cx);
        let state = cx.new(|cx| InputState::new(window, cx).default_value("text"));
        Page { root, dialogs, state }
    });
    let (dialogs, state) = window.read_with(&cx, |page, _| (page.dialogs.clone(), page.state.clone())).unwrap();
    let make = dialog("Rename", {
        let state = state.clone();
        move |_, _, cx| dialog_card().title("Rename").child(input(&state, Text::Field, cx))
    });
    let handle = window.update(&mut cx, |_, window, cx| dialogs.open(make, window, cx)).unwrap();
    crate::testing::draw(&mut cx, window.into());
    window.update(&mut cx, |_, window, cx| state.focus_handle(cx).focus(window, cx)).unwrap();
    press(&mut cx, window.into(), "escape");
    assert!(!cx.update(|cx| handle.is_open(cx)), "Escape in the field reaches the dialog's Dismiss");
}

struct Page {
    root: FocusHandle,
    dialogs: Dialogs,
    state: Entity<InputState>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        navigable(div().size_full()).track_focus(&self.root).child(self.dialogs.clone())
    }
}

actions!(app_keys, [AppTab]);

/// An app's own Tab, in a context of its own inside the root and on the root itself.
struct Own {
    root: FocusHandle,
    inner: FocusHandle,
    outside: FocusHandle,
    taken: Rc<Cell<usize>>,
    on_root: bool,
}

impl Render for Own {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (inner, root) = (self.taken.clone(), self.taken.clone());
        let page = match self.on_root {
            true => {
                navigable(div().size_full()).key_context(root_context("Page")).on_action(move |_: &AppTab, _, _| root.set(root.get() + 1))
            }
            false => navigable(div().size_full()),
        };
        page.track_focus(&self.root).child(div().id("outside").h(px(30.)).track_focus(&self.outside)).child(
            div()
                .id("inner")
                .key_context("Inner")
                .h(px(30.))
                .track_focus(&self.inner)
                .on_action(move |_: &AppTab, _, _| inner.set(inner.get() + 1)),
        )
    }
}

#[test]
fn an_apps_own_tab_binding_in_its_own_context_beats_the_kits() {
    for on_root in [false, true] {
        let mut cx = app();
        cx.update(|cx| {
            cx.bind_keys([KeyBinding::new("tab", AppTab, Some("Inner")), KeyBinding::new("tab", AppTab, Some("Page"))]);
        });
        let (inner, outside) = cx.update(|cx| (cx.focus_handle().tab_stop(true), cx.focus_handle().tab_stop(true)));
        let taken = Rc::new(Cell::new(0));
        let window = window_of(&mut cx, {
            let (inner, outside, taken) = (inner.clone(), outside.clone(), taken.clone());
            move |root| Own { root, inner, outside, taken, on_root }
        });
        press(&mut cx, window, "tab");
        let at = |cx: &mut TestAppContext, handle: &FocusHandle| cx.update_window(window, |_, w, _| handle.is_focused(w)).unwrap();
        if on_root {
            assert_eq!(taken.get(), 1, "the app's binding in the root's own context, bound after the kit's, wins there");
            assert!(!at(&mut cx, &outside));
            continue;
        }
        assert!(at(&mut cx, &outside), "the kit's Tab walks the stops");
        press(&mut cx, window, "tab");
        assert!(at(&mut cx, &inner) && taken.get() == 0);
        press(&mut cx, window, "tab");
        assert_eq!(taken.get(), 1, "inside the app's context its binding is the deeper one");
        assert!(at(&mut cx, &inner), "and the kit's walk did not run");
    }
}
