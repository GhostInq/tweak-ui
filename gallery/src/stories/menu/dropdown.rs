use gpui_kit::{
    AnyView, App, AppContext, Context, Entity, Focusable as _, IntoElement, Render, Window, base::Align, component::input::InputState, div,
    prelude::*, px,
};
use tweak_ui::{
    Text, tokens,
    widgets::{Dropdown, MenuEvent, Press, frame, hint, icon, icon_button, input},
};

use crate::{
    faces::select_face,
    icons,
    stories::{page, row, section, setter, view},
};

const OPTIONS: [&str; 4] = ["Flat", "Subtle", "Glass", "Outline"];
const FOLDERS: [&str; 3] = ["C:\\Projects", "D:\\Archive", "E:\\Shared drive"];

/// Which select: as wide as its trigger, a wide list from its start, a wide list to its end.
const SELECTS: usize = 3;

const ACTIONS: [&str; 3] = ["Copy", "Move", "Open with"];
const OPENERS: [&str; 3] = ["Editor", "Viewer", "Browser"];

struct Selects {
    /// Each select's current option, and whether its list is open.
    state: [(usize, bool); SELECTS],
    folder: Entity<InputState>,
    folder_open: bool,
    branch_open: bool,
    /// The last pick of the select with a branch: the option, then the item of its branch.
    branch_picked: Option<(usize, Option<usize>)>,
}

pub fn make(window: &mut Window, cx: &mut App) -> AnyView {
    view(cx, |cx| Selects {
        state: [(0, false); SELECTS],
        folder: cx.new(|cx| InputState::new(window, cx).default_value(FOLDERS[0])),
        folder_open: false,
        branch_open: false,
        branch_picked: None,
    })
}

impl Selects {
    fn select(&self, which: usize, width: f32, cx: &mut Context<Self>) -> Dropdown {
        let on_event = setter(cx, move |this: &mut Self, event| match event {
            MenuEvent::Pick(at) => this.state[which] = (at, false),
            MenuEvent::Open(open) => this.state[which].1 = open,
            MenuEvent::PickIn(..) => {}
        });
        let (current, open) = self.state[which];
        let id = ("dropdown", which);
        Dropdown::new(move |label| select_face(id, label, cx).w(px(width)), "Surface", OPTIONS, current, on_event).open(open)
    }

    /// An option that opens a list of its own beside it.
    fn branched(&self, cx: &mut Context<Self>) -> Dropdown {
        let open = self.branch_open;
        let on_event = setter(cx, move |this: &mut Self, event| match event {
            MenuEvent::Pick(at) => (this.branch_picked, this.branch_open) = (Some((at, None)), false),
            MenuEvent::PickIn(at, item) => (this.branch_picked, this.branch_open) = (Some((at, Some(item))), false),
            MenuEvent::Open(open) => this.branch_open = open,
        });
        let current = self.branch_picked.map_or(usize::MAX, |(at, _)| at);
        let picked = self.branch_picked.and_then(|(_, item)| item);
        Dropdown::new(move |label| select_face("branch", label, cx).w(px(160.)), "Action", ACTIONS, current, on_event)
            .branch(2, OPENERS, picked)
            .open(open)
    }

    /// A field with a chevron: typing is the field's, the chevron and Down open the list of folders.
    fn editable(&self, cx: &mut Context<Self>) -> Dropdown {
        let (t, this) = (tokens(cx), cx.weak_entity());
        let (open, field) = (self.folder_open, self.folder.focus_handle(cx));
        let on_event = move |event, window: &mut Window, cx: &mut App| {
            this.update(cx, |this, cx| {
                match event {
                    MenuEvent::Pick(at) => {
                        this.folder.update(cx, |state, cx| state.set_value(FOLDERS[at], window, cx));
                        this.folder_open = false;
                    }
                    MenuEvent::Open(open) => this.folder_open = open,
                    MenuEvent::PickIn(..) => {}
                }
                cx.notify();
            })
            .ok();
        };
        let toggle = setter(cx, move |this: &mut Self, ()| this.folder_open = !open);
        let face = frame(cx)
            .id("folder")
            .w(px(320.))
            .h(px(30.))
            .flex()
            .items_center()
            .pl(t.u(2.5))
            .child(div().flex_1().min_w_0().child(input(&self.folder, Text::Field, cx)))
            .child(
                icon_button("folder-choices", "Choose a folder", icon(icons::CHEVRON_DOWN, 11., t.color.text_3), 28., cx)
                    .on_press(move |_, window, cx| toggle((), window, cx)),
            );
        Dropdown::new(move |_| face, "Folder", FOLDERS, usize::MAX, on_event).editable(&field).open(open)
    }
}

impl Render for Selects {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        page(cx)
            .child(section("SELECT", cx).child(self.select(0, 240., cx)))
            .child(
                section("A LIST WIDER THAN ITS TRIGGER", cx)
                    .child(
                        row(cx)
                            .child(self.select(1, 110., cx).width(px(240.)))
                            .child(self.select(2, 110., cx).width(px(240.)).align(Align::End)),
                    )
                    .child(hint("The first list lines up with its trigger's start, the second with its end.", cx)),
            )
            .child(
                section("A BRANCH", cx)
                    .child(self.branched(cx))
                    .child(hint("Hovering Open with, or Right on it, opens its list beside it; Left or Escape closes that list.", cx)),
            )
            .child(
                section("EDITABLE", cx)
                    .child(self.editable(cx))
                    .child(hint("A field in the trigger: a press in it types, and Down or the chevron opens the list of folders.", cx)),
            )
    }
}
