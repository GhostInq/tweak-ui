//! A headless app and window, and keys typed into it.

use gpui_kit::App;
use gpui_kit::{
    AnyWindowHandle, AppContext, FocusHandle, KeyUpEvent, Keystroke, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    PlatformInput, Render, TestAppContext, point, px,
};
use tweak_theme::{Knobs, Overrides, resolve};

use super::widgets::bind_keys;

pub fn app() -> TestAppContext {
    let cx = TestAppContext::single();
    cx.update(|cx| {
        gpui_kit::init(cx);
        bind_keys(cx);
        set_knobs(cx, Knobs::default());
    });
    cx
}

/// The theme `knobs` make, installed.
pub fn set_knobs(cx: &mut App, knobs: Knobs) {
    super::set(cx, &resolve(&knobs, &Overrides::default(), None));
}

/// A window with the view `make` makes, its root focused as an app's is: keys reach no action without a focus.
pub fn window_of<V: Render>(cx: &mut TestAppContext, make: impl FnOnce(FocusHandle) -> V + 'static) -> AnyWindowHandle {
    cx.add_window(|window, cx| {
        let root = cx.focus_handle();
        root.focus(window, cx);
        make(root)
    })
    .into()
}

/// The effects settled, then a frame.
pub fn draw(cx: &mut TestAppContext, window: AnyWindowHandle) {
    cx.run_until_parked();
    cx.update_window(window, |_, window, cx| window.draw(cx).clear(cx)).unwrap();
}

/// Each key down and up on the frame drawn, then a frame for it and one for the focus it moved after the frame.
pub fn press(cx: &mut TestAppContext, window: AnyWindowHandle, keys: &'static str) {
    draw(cx, window);
    for key in keys.split(' ') {
        let keystroke = Keystroke::parse(key).unwrap();
        cx.update_window(window, |_, window, cx| {
            window.dispatch_keystroke(keystroke.clone(), cx);
            window.dispatch_event(PlatformInput::KeyUp(KeyUpEvent { keystroke }), cx);
        })
        .unwrap();
        draw(cx, window);
        draw(cx, window);
    }
}

/// The pointer at `(x, y)`, then a frame.
pub fn hover(cx: &mut TestAppContext, window: AnyWindowHandle, x: f32, y: f32) {
    let event = MouseMoveEvent { position: point(px(x), px(y)), pressed_button: None, modifiers: Default::default() };
    cx.update_window(window, |_, window, cx| window.dispatch_event(PlatformInput::MouseMove(event), cx)).unwrap();
    draw(cx, window);
}

/// A press and a release of the left button at `(x, y)`, then a frame.
pub fn click(cx: &mut TestAppContext, window: AnyWindowHandle, x: f32, y: f32) {
    pointer(cx, window, MouseButton::Left, x, y);
}

/// The same with the right button.
pub fn right_click(cx: &mut TestAppContext, window: AnyWindowHandle, x: f32, y: f32) {
    pointer(cx, window, MouseButton::Right, x, y);
}

fn pointer(cx: &mut TestAppContext, window: AnyWindowHandle, button: MouseButton, x: f32, y: f32) {
    let (position, modifiers) = (point(px(x), px(y)), Default::default());
    let events = [
        PlatformInput::MouseDown(MouseDownEvent { button, position, modifiers, click_count: 1, first_mouse: false }),
        PlatformInput::MouseUp(MouseUpEvent { button, position, modifiers, click_count: 1 }),
    ];
    for event in events {
        cx.update_window(window, |_, window, cx| window.dispatch_event(event, cx)).unwrap();
    }
    draw(cx, window);
}
