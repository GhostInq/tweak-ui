//! A context menu in a headless window: it opens at the right press, its keys and presses pick, and it closes by Escape, a
//! press anywhere else, or a pick.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

use gpui_kit::{
    AnyWindowHandle, Bounds, Context, FocusHandle, IntoElement, Pixels, Render, TestAppContext, Window, base::ElementExt as _,
    component::input::InputState, div, prelude::*, px,
};
use tweak_theme::{Knobs, Motion};

use super::{Dropdown, Item, ListBox, MenuEvent, context_menu, drives, list_option, long_list};
use crate::testing::{app, click, draw, press, right_click, set_knobs, window_of};
use crate::{
    Text,
    widgets::{input, navigable},
};

/// An area of files from x = 100 to 600 over the window's height, a menu on it, and what it was asked and clicked.
struct Files {
    root: FocusHandle,
    picked: Rc<RefCell<Vec<usize>>>,
    clicks: Rc<Cell<usize>>,
}

impl Render for Files {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (picked, clicks) = (self.picked.clone(), self.clicks.clone());
        let area = div()
            .id("files")
            .absolute()
            .left(px(100.))
            .top(px(0.))
            .w(px(500.))
            .h_full()
            .on_click(move |_, _, _| clicks.set(clicks.get() + 1));
        let items = [Item::new("Rename"), Item::new("Duplicate"), Item::new("Share").disabled(true), Item::new("Delete").danger().rule()];
        navigable(div().size_full())
            .track_focus(&self.root)
            .child(context_menu("File", area, items, move |at, _, _| picked.borrow_mut().push(at)))
    }
}

struct Run {
    cx: TestAppContext,
    window: AnyWindowHandle,
    picked: Rc<RefCell<Vec<usize>>>,
    clicks: Rc<Cell<usize>>,
    height: f32,
}

impl Run {
    fn new() -> Self {
        let mut cx = app();
        cx.update(|cx| set_knobs(cx, Knobs { motion: Motion::None, ..Knobs::default() }));
        let (picked, clicks) = (Rc::new(RefCell::new(Vec::new())), Rc::new(Cell::new(0)));
        let window = window_of(&mut cx, {
            let (picked, clicks) = (picked.clone(), clicks.clone());
            move |root| Files { root, picked, clicks }
        });
        draw(&mut cx, window);
        draw(&mut cx, window);
        let height = cx.update_window(window, |_, window, _| f32::from(window.viewport_size().height)).unwrap();
        Self { cx, window, picked, clicks, height }
    }

    fn right_click(&mut self, x: f32, y: f32) {
        right_click(&mut self.cx, self.window, x, y);
    }

    fn click(&mut self, x: f32, y: f32) {
        click(&mut self.cx, self.window, x, y);
    }

    fn press(&mut self, keys: &'static str) {
        press(&mut self.cx, self.window, keys);
    }

    fn picked(&self) -> Vec<usize> {
        self.picked.borrow().clone()
    }

    /// Whether the menu is open: Enter on it picks, and on the page does nothing.
    fn is_open(&mut self) -> bool {
        let before = self.picked().len();
        self.press("enter");
        let open = self.picked().len() > before;
        self.picked.borrow_mut().truncate(before);
        open
    }
}

/// A row's middle under a menu whose corner is at (x, y): its padding, rows of 30 px, and a rule's 1 px and 4 + 4 of margin.
fn row(y: f32, at: usize, ruled: bool) -> f32 {
    y + 4. + 30. * at as f32 + 15. + if ruled { 9. } else { 0. }
}

#[test]
fn a_right_press_opens_it_at_the_point_and_a_press_on_a_command_picks_it_and_closes() {
    let mut run = Run::new();
    run.right_click(200., 150.);
    run.click(210., row(150., 1, false));
    assert_eq!(run.picked(), [1], "the second command, under the point");
    assert!(!run.is_open());
    run.right_click(300., 250.);
    run.click(310., row(250., 3, true));
    assert_eq!(run.picked(), [1, 3], "a menu opened at another point is under that one, and a rule sets the last apart");
}

#[test]
fn the_first_command_has_the_focus_and_the_arrows_move_it() {
    let mut run = Run::new();
    run.right_click(200., 150.);
    run.press("enter");
    assert_eq!(run.picked(), [0]);
    run.right_click(200., 150.);
    run.press("down down enter");
    assert_eq!(run.picked(), [0], "the third is unavailable: the focus stops on it, and Enter does nothing");
    run.press("down enter");
    assert_eq!(run.picked(), [0, 3]);
}

#[test]
fn an_unavailable_command_takes_no_press_and_the_menu_stays_open() {
    let mut run = Run::new();
    run.right_click(200., 150.);
    run.click(210., row(150., 2, false));
    assert!(run.picked().is_empty());
    assert!(run.is_open());
}

#[test]
fn escape_a_press_elsewhere_and_tab_close_it() {
    for (how, close) in [
        ("Escape", (|run| run.press("escape")) as fn(&mut Run)),
        ("a press outside the area", |run| run.click(700., 300.)),
        ("Tab", |run| run.press("tab")),
    ] {
        let mut run = Run::new();
        run.right_click(200., 150.);
        close(&mut run);
        // A press on where its first command was picks it if it is still there.
        run.click(210., row(150., 0, false));
        assert!(run.picked().is_empty(), "{how} closes it");
    }
}

#[test]
fn a_press_on_the_area_beside_it_closes_it_and_goes_no_further() {
    let mut run = Run::new();
    run.right_click(200., 150.);
    run.click(500., 400.);
    assert!(!run.is_open());
    assert_eq!(run.clicks.get(), 0, "the press only closed it");
    run.click(500., 400.);
    assert_eq!(run.clicks.get(), 1, "and with it closed the area gets it");
}

/// The same menu with its openness in the caller's cell, and what it was told.
struct Kept {
    root: FocusHandle,
    open: Rc<Cell<bool>>,
    told: Rc<RefCell<Vec<bool>>>,
    picked: Rc<RefCell<Vec<usize>>>,
}

impl Render for Kept {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (open, told, picked) = (self.open.clone(), self.told.clone(), self.picked.clone());
        let area = div().id("files").absolute().left(px(100.)).top(px(0.)).w(px(500.)).h_full();
        let menu = context_menu("File", area, [Item::new("Rename"), Item::new("Delete")], move |at, _, _| picked.borrow_mut().push(at));
        let kept = self.open.get();
        navigable(div().size_full()).track_focus(&self.root).child(menu.open(kept, move |now, _, _| {
            open.set(now);
            told.borrow_mut().push(now);
        }))
    }
}

#[test]
fn a_menu_the_caller_keeps_says_each_open_and_close_and_the_caller_can_close_it() {
    let mut cx = app();
    cx.update(|cx| set_knobs(cx, Knobs { motion: Motion::None, ..Knobs::default() }));
    let (open, told, picked) = (Rc::new(Cell::new(false)), Rc::new(RefCell::new(Vec::new())), Rc::new(RefCell::new(Vec::new())));
    let window = window_of(&mut cx, {
        let (open, told, picked) = (open.clone(), told.clone(), picked.clone());
        move |root| Kept { root, open, told, picked }
    });
    draw(&mut cx, window);
    right_click(&mut cx, window, 200., 150.);
    draw(&mut cx, window);
    assert_eq!((open.get(), told.borrow().clone()), (true, vec![true]), "a right press opens it");
    press(&mut cx, window, "escape");
    draw(&mut cx, window);
    assert_eq!((open.get(), told.borrow().clone()), (false, vec![true, false]), "Escape closes it, and says so");

    right_click(&mut cx, window, 200., 150.);
    draw(&mut cx, window);
    open.set(false);
    cx.update_window(window, |_, window, _| window.refresh()).unwrap();
    draw(&mut cx, window);
    click(&mut cx, window, 210., row(150., 0, false));
    assert!(picked.borrow().is_empty(), "closed by the caller, it is gone");
}

#[test]
fn near_the_windows_bottom_it_opens_above_the_point() {
    let mut run = Run::new();
    let at = run.height - 20.;
    run.right_click(200., at);
    // The last command is 4 px of padding up from the point, 30 px tall; shifted into the window, as it would be below the
    // point, it would stand 8 px of margin from the bottom, and the press here would be on the unavailable one.
    run.click(210., at - 28.);
    assert_eq!(run.picked(), [3]);
}

/// A text field over a list of three rows, the field driving them: where the active row was moved to, and the field.
struct Search {
    root: FocusHandle,
    state: gpui_kit::Entity<InputState>,
    active: Rc<Cell<usize>>,
    len: usize,
    rows: Rc<Cell<gpui_kit::Bounds<gpui_kit::Pixels>>>,
}

impl Render for Search {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (active, this) = (self.active.clone(), cx.weak_entity());
        let field = drives(div().child(input(&self.state, Text::Body, cx)), self.len, self.active.get(), None, move |to, _, cx| {
            active.set(to);
            this.update(cx, |_, cx| cx.notify()).ok();
        });
        let rows = (0..self.len).map(|at| list_option(("row", at), "Row", at == self.active.get(), cx).h(px(30.)));
        let seen = self.rows.clone();
        let list = div().id("rows").flex().flex_col().on_prepaint(move |bounds, _, _| seen.set(bounds));
        navigable(div().size_full())
            .track_focus(&self.root)
            .child(field)
            .child(ListBox::new(list, "Rows", Some(self.active.get())).driven().rows(rows))
    }
}

/// The row active after `keys` in a field with `text` over `len` rows, and the field's text.
fn searched(keys: &'static str, len: usize, text: &'static str) -> (usize, String) {
    let mut cx = app();
    let active = Rc::new(Cell::new(0));
    let window = cx.add_window({
        let active = active.clone();
        move |window, cx| {
            let root = cx.focus_handle();
            root.focus(window, cx);
            let state = cx.new(|cx| InputState::new(window, cx).default_value(text));
            Search { root, state, active, len, rows: Default::default() }
        }
    });
    press(&mut cx, window.into(), "tab");
    press(&mut cx, window.into(), keys);
    let typed = window.read_with(&cx, |view, cx| view.state.read(cx).value().to_string()).unwrap();
    (active.get(), typed)
}

#[test]
fn the_arrows_in_a_field_move_the_active_row_of_its_list_and_wrap_with_the_focus_staying_in_the_field() {
    assert_eq!(searched("down down", 3, "ab").0, 2);
    assert_eq!(searched("down down down", 3, "ab").0, 0, "past the last it comes round");
    assert_eq!(searched("up", 3, "ab").0, 2, "and before the first it goes to the last");
    assert_eq!(searched("down", 0, "ab").0, 0, "an empty list has none to move to");
    assert_eq!(searched("down up", 3, "ab").1, "ab", "the field keeps its text, and the focus");
}

#[test]
fn a_press_on_a_row_of_a_driven_list_leaves_the_focus_in_the_field() {
    use gpui_kit::{Focusable as _, component::input::InputState};
    let mut cx = app();
    let window = cx.add_window(|window, cx| {
        let root = cx.focus_handle();
        root.focus(window, cx);
        let state = cx.new(|cx| InputState::new(window, cx).default_value("ab"));
        Search { root, state, active: Rc::new(Cell::new(0)), len: 3, rows: Default::default() }
    });
    press(&mut cx, window.into(), "tab");
    let rows = window.read_with(&cx, |view, _| view.rows.get()).unwrap();
    assert!(rows.size.height > px(0.), "the rows are laid out");
    click(&mut cx, window.into(), f32::from(rows.origin.x) + 20., f32::from(rows.origin.y) + 45.);
    let in_field = window.update(&mut cx, |view, window, cx| view.state.focus_handle(cx).is_focused(window)).unwrap();
    assert!(in_field, "the focus stays in the field");
}

/// A 150 px list of 200 rows of 30 px: the most rows its builder made in a frame, and the highest it was asked for.
struct Long {
    root: FocusHandle,
    scroll: gpui_kit::UniformListScrollHandle,
    picked: Rc<RefCell<Vec<usize>>>,
    made: Rc<Cell<(usize, usize)>>,
    current: Option<usize>,
}

impl Render for Long {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (picked, made) = (self.picked.clone(), self.made.clone());
        let rows = move |range: std::ops::Range<usize>, _: &mut Window, cx: &mut gpui_kit::App| {
            made.set((made.get().0.max(range.len()), made.get().1.max(range.end)));
            range.map(|at| list_option(("row", at), "Row", false, cx).h(px(30.))).collect()
        };
        let list = long_list(div().id("long").h(px(150.)), "Long", 200, self.current, &self.scroll, rows)
            .on_pick(move |at, _, _| picked.borrow_mut().push(at));
        navigable(div().size_full()).track_focus(&self.root).child(list)
    }
}

#[test]
fn a_long_list_makes_only_the_rows_in_view_and_its_keys_move_an_active_row_into_view() {
    let mut cx = app();
    let (picked, made) = (Rc::new(RefCell::new(Vec::new())), Rc::new(Cell::new((0, 0))));
    let window = cx.add_window({
        let (picked, made) = (picked.clone(), made.clone());
        move |window, cx| {
            let root = cx.focus_handle();
            root.focus(window, cx);
            Long { root, scroll: gpui_kit::UniformListScrollHandle::new(), picked, made, current: None }
        }
    });
    press(&mut cx, window.into(), "tab");
    assert!(made.get().0 <= 12, "of 200 rows it made {} in a frame", made.get().0);
    press(&mut cx, window.into(), "down down enter");
    assert_eq!(*picked.borrow(), [2], "Down moves the active row, Enter picks it");
    press(&mut cx, window.into(), "end");
    press(&mut cx, window.into(), "enter");
    assert_eq!(*picked.borrow(), [2, 199], "End goes to the last row, which the list scrolled to");
    assert!(made.get().1 >= 199, "and made it: {:?}", made.get());
    press(&mut cx, window.into(), "down enter");
    assert_eq!(*picked.borrow(), [2, 199, 199], "Down at the last stays on it");
    press(&mut cx, window.into(), "home up space");
    assert_eq!(*picked.borrow(), [2, 199, 199, 0], "Home goes to the first, Up stays on it, Space picks");
}

/// A select and a long list, each on a focus handle of the caller's.
struct Mine {
    root: FocusHandle,
    select: FocusHandle,
    list: FocusHandle,
    scroll: gpui_kit::UniformListScrollHandle,
    open: Rc<Cell<bool>>,
    shown: Rc<Cell<Bounds<Pixels>>>,
}

impl Render for Mine {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (open, this, shown) = (self.open.clone(), cx.weak_entity(), self.shown.clone());
        let select = Dropdown::new(
            |label| div().id("select").h(px(30.)).child(label),
            "Pick",
            (0..20).map(|at| at.to_string()),
            0,
            move |event, _, cx| {
                open.set(matches!(event, MenuEvent::Open(true)));
                this.update(cx, |_, cx| cx.notify()).ok();
            },
        )
        .open(self.open.get())
        .track_focus(&self.select)
        .list_style(move |list| list.max_h(px(500.)).on_prepaint(move |bounds, _, _| shown.set(bounds)));
        let rows = |range: std::ops::Range<usize>, _: &mut Window, cx: &mut gpui_kit::App| {
            range.map(|at| list_option(("row", at), "Row", false, cx).h(px(20.))).collect()
        };
        let list = long_list(div().id("long").h(px(60.)), "Long", 5, None, &self.scroll, rows).track_focus(&self.list);
        navigable(div().size_full()).track_focus(&self.root).child(select).child(list)
    }
}

#[test]
fn a_select_and_a_long_list_keep_the_focus_handle_their_caller_gave_and_a_select_list_takes_its_caller_style() {
    let mut cx = app();
    let (open, shown) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(Bounds::default())));
    let (select, list) = cx.update(|cx| (cx.focus_handle().tab_stop(true), cx.focus_handle().tab_stop(true)));
    let window: AnyWindowHandle = cx
        .add_window({
            let (open, shown, select, list) = (open.clone(), shown.clone(), select.clone(), list.clone());
            move |window, cx| {
                let root = cx.focus_handle();
                root.focus(window, cx);
                Mine { root, select, list, scroll: Default::default(), open, shown }
            }
        })
        .into();
    let focused =
        |cx: &mut TestAppContext, handle: &FocusHandle| cx.update_window(window, |_, window, _| handle.is_focused(window)).unwrap();
    press(&mut cx, window, "tab");
    assert!(focused(&mut cx, &select), "Tab reaches the caller's handle, not one of the kit's");
    press(&mut cx, window, "down");
    assert!(open.get());
    let height = shown.get().size.height;
    assert!(height > px(300.) && height <= px(500.), "the caller's maximum height wins over the default: {height:?}");
    press(&mut cx, window, "escape");
    assert!(!open.get() && focused(&mut cx, &select), "Escape gives the focus back to the caller's handle");
    press(&mut cx, window, "tab");
    assert!(focused(&mut cx, &list), "the long list's focus is the caller's handle");
}

#[test]
fn a_long_list_opens_on_its_current_row_and_a_press_on_a_row_picks_it() {
    let mut cx = app();
    let (picked, made) = (Rc::new(RefCell::new(Vec::new())), Rc::new(Cell::new((0, 0))));
    let window = cx.add_window({
        let (picked, made) = (picked.clone(), made.clone());
        move |window, cx| {
            let root = cx.focus_handle();
            root.focus(window, cx);
            Long { root, scroll: gpui_kit::UniformListScrollHandle::new(), picked, made, current: Some(150) }
        }
    });
    press(&mut cx, window.into(), "tab");
    assert!(made.get().1 > 150, "the current row is in view: {:?}", made.get());
    press(&mut cx, window.into(), "enter");
    assert_eq!(*picked.borrow(), [150], "and it is the active one");
    for y in [10., 40., 70., 100.] {
        click(&mut cx, window.into(), 20., y);
    }
    assert_eq!(*picked.borrow(), [150, 146, 147, 148, 149], "a press on a row picks it as Enter does, across its width");
}

/// A select whose trigger came with a handle, a select and a long list their caller took out of the tab order, and a stop
/// after them.
struct Taken {
    root: FocusHandle,
    mine: FocusHandle,
    after: FocusHandle,
    scroll: gpui_kit::UniformListScrollHandle,
}

impl Render for Taken {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (mine, none) = (self.mine.clone(), |_: MenuEvent, _: &mut Window, _: &mut gpui_kit::App| {});
        let own = Dropdown::new(move |label| div().id("own").h(px(30.)).track_focus(&mine).child(label), "Own", ["a", "b"], 0, none);
        let off = Dropdown::new(|label| div().id("off").h(px(30.)).tab_index(0).child(label), "Off", ["a"], 0, none).disabled(true);
        let skipped = Dropdown::new(|label| div().id("skipped").h(px(30.)).child(label), "Skipped", ["a", "b"], 0, none).tab_stop(false);
        let rows = |range: std::ops::Range<usize>, _: &mut Window, cx: &mut gpui_kit::App| {
            range.map(|at| list_option(("row", at), "Row", false, cx).h(px(20.))).collect()
        };
        let list = long_list(div().id("skipped-list").h(px(60.)), "Long", 5, None, &self.scroll, rows).tab_stop(false);
        navigable(div().size_full())
            .track_focus(&self.root)
            .child(own)
            .child(off)
            .child(skipped)
            .child(list)
            .child(div().id("after").h(px(30.)).track_focus(&self.after))
    }
}

#[test]
fn a_select_keeps_the_handle_its_trigger_came_with_and_a_select_or_list_the_caller_took_out_of_the_order_is_skipped() {
    let mut cx = app();
    let (mine, after) = cx.update(|cx| (cx.focus_handle().tab_stop(true), cx.focus_handle().tab_stop(true)));
    let window: AnyWindowHandle = cx
        .add_window({
            let (mine, after) = (mine.clone(), after.clone());
            move |window, cx| {
                let root = cx.focus_handle();
                root.focus(window, cx);
                Taken { root, mine, after, scroll: Default::default() }
            }
        })
        .into();
    let focused =
        |cx: &mut TestAppContext, handle: &FocusHandle| cx.update_window(window, |_, window, _| handle.is_focused(window)).unwrap();
    press(&mut cx, window, "tab");
    assert!(focused(&mut cx, &mine), "the trigger's own handle is the stop");
    press(&mut cx, window, "tab");
    assert!(focused(&mut cx, &after), "a disabled select, a select and a list taken out of the order are passed");
}
