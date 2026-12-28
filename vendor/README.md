# GPUI fork

`gpui/` is official GPUI ([zed-industries/gpui](https://github.com/zed-industries/gpui), v0.3.0) as a git subtree. The fork's changes are marked `Fork:` in comments. The root `Cargo.toml` patches every crate of it in, and an app on the kit repeats those lines.

Update: `git subtree pull --prefix vendor/gpui https://github.com/zed-industries/gpui <tag> --squash`, then keep `gpui-kit`'s exact pin in step.

## Changes

Text and focus:
- `Styled::letter_spacing`, `Styled::text_transform`: CSS `letter-spacing` and uppercase, keyed in the line layout cache.
- `TextLayout::is_truncated`.
- `InteractiveElement::focus_outline` (`Outline`, `Window::defer_outline`): a ring for keyboard focus only.
- Keyboard focus scrolls into view through nested scroll containers and lists, its ring included.
- Web: clipboard reads and writes tolerate a missing browser API on HTTP. A denied write does not raise an unhandled rejection.
- Tab stops are a log sorted once on use.

Scroll:
- `App::set_smooth_wheel` eases wheel lines; precise pixels pass through. `App::set_wheel_speed`: how far a line goes.
- `App::set_middle_scroll`: after a middle press over a scroll container or a list the pointer's distance from it is the speed, as in browsers, under `CursorStyle::Scroll`. Windows' own cursors for it are dated, so the platform draws them.
- Precise pixels stop at the edges as they arrive, so a touchpad's glide past one draws nothing (upstream's #384).
- `ScrollHandle::adjust_for_reflow` keeps the wheel's travel when rows settle.
- `Window::on_axis_drag` reserves one touch axis for a mounted control. Taps and along-axis releases reach that mount only. Perpendicular swipes scroll, even when the first movement is on release.
- Web: two touches emit `PinchEvent` with the live centroid, hit-tested at the initial centroid so a release outside still reaches the canvas. `delta` is the scale ratio minus one, `rotation` the clockwise step in radians. One remaining finger pans without a tap or fling. Capture loss cancels the gesture. The browser uses `DispatchEventResult::touch_tap` for keyboard eligibility. Both new fields are wasm32-only.

Shapes and effects:
- `Styled::nose(Nose)`: a popover's nose. `Quad`, `Shadow` and `Backdrop` carry its `NoseShape`.
- Drop shadows outside their box, as CSS: `Shadow::outside`, `Window::paint_outer_shadows`, `paint_nosed_inset_shadows`, `paint_nosed_quad`.
- `Styled::backdrop_filter(BackdropFilter)`, `Window::paint_backdrop`: blur with a liquid glass edge. `Scene::opaque_prefix_quad_count`: the opaque prepass stops at the first backdrop.
- `Window::paint_image_transformed`: an image turned by a matrix.
- `Window::paint_ordered_sprites`: native-size images in paint order, batching long runs on the same atlas texture.
- `Window::paint_effect(EffectLayer)`, `Styled::snow`: a night sky, snow, lights, drawn by one D3D11 shader (`effects.hlsl`) from one clock per window. A frame moves the clock and presents the kept scene: no view renders. Up to 75 fps in an active window; `Window::hold_effects` and `App::reduce_motion` stop it.
- `Window::paint_sprite_buffer`: D3D11 retains ordered points and equal-size images per `SpriteBuffer`. `set_visible` and `is_visible` address a packed mask by instance index. Other renderers decline before scene insertion.
- `Window::paint_morph(Morph)`, `draws_morphs`: a popup growing out of its trigger, drawn on D3D11 between the frame without it and with it (`morph.hlsl`). Two textures as large as their reach while any run. Other renderers paint the popup only.
- `Window::with_outlines`, `Window::with_inert`: a subtree's focus rings at an opacity; a subtree drawn with no hitboxes, no tab stops, no listeners and no accessibility nodes, its deferred draws too.
- `Window::clicked_on`: the box of the control clicked, by a press or a key, while its listeners run.
- `Window::with_picture`, `Window::picture`, `Window::paint_picture`: what a part of the window painted in its last frame, painted again moved and faded once its elements are gone. No element runs, so it costs a replay; videos, native views, retained sprites and effects are left out. `Window::with_element_opacity` is public: an element of the kit's fades its content by it.
- A tour: `Window::paint_spotlight`, `cache_views`, `capture_focus`, `hold_outside`.

Drawing order and caching:
- Deferred draws are stacking contexts: a nested one stays between its layer and the next. They prepaint in paint's order.
- Cached views replay inside a redrawn parent. An entity a view read redraws it on notify (`Frame::readers`, `Window::frame_number`).
- Cached views inside a replayed one replay in the next frame too: their ranges move with it (`window/replay.rs`).
- `ViewElement::cached_tall`: a cached view as tall as its content, at its last height while what it drew holds. `capture_focus` lists a replayed view's handles too.
- After a prepaint that is retried, cached views are drawn again until the frame's end (upstream's #559).
- `Scene::trim`: a window's scenes give back the buffers a far larger frame grew.
- A window that turns `Hidden` drops its layout and its scenes: its next draw is whole.
- A replayed view's layers go into the new scene without a copy of each one (upstream's #310).
- The layout engine keeps where a node landed in one cache, not two (upstream's #333).
- `Anchored::attach_tracked`: reads its target at prepaint, so a dropdown follows its trigger in the same frame.

Windows of another program:
- `Window::mirror_frames`: each drawn frame copied into a shared texture.
- `Window::mirror_regions`: one shared texture per crop, one flush, no Present under an app cloak. An empty list mirrors the whole frame.
- `MirrorFrame::ready`: a shared D3D11 fence, signalled once the frame is in its texture, for readers on other devices.
- `Window::d3d11_output`: copy before Present or, while app-cloaked, render directly into an app texture. Present the latest scene on reveal. Replaces `mirror_frames`.
- `D3D11Frame::write_region`: clear and scissor damage in an existing offscreen texture. Fall back to full writes for scene reads, independent animation or missing driver support.
- `Window::mirror_cursor`. `Window::hold_active`: active whatever the system says, and the system's own pointer redraws nothing.
- `Window::paint_surface` draws NV12 on D3D11, `Window::d3d11_device` (multithread protection on only once handed out).
- `keystroke_in`: a key typed into another thread's window, in its layout. Shortcut tests compare US bindings with local key events.

Accessibility:
- `InteractiveElement::aria_disabled`, `no_hover`.
- `Interactivity::{tracked_focus, tab_order, accessible_label, has_hover}` read back what a caller set.
- An assistive tech Click focuses first.
- `Window::capture_a11y_debug` opts out of per-frame tree retention.

Smaller ones:
- `PathPromptOptions::filter` (`FileFilter`): a file prompt with types; it picks a path without opening it.
- `Asset::failure_level`: an image 404 logs at debug. A decoded still image moves into its frame.
- An image takes its own ratio only for an auto side: Taffy would grow a fitted image in a wide box past its bottom.
- A notify of a released entity leaves no entry behind (upstream's #799).
- A clickable listens to mouse moves only for its hover style or its drag (upstream's #803).
- A file drag counts as pointer input.
- Pictures decode from BMP, GIF, ICO, JPEG, PNG and WebP only: the other decoders only add size.

Windows:
- Vsync wakes a window only on frame demand, and its thread sleeps while no window needs a frame (upstream's worker, #711 and #757), looking at the device twice a second while a window is shown. A cloak ends without a message, so a cloaked window keeps it awake unless it is mirrored. An app-cloaked window stays `Hidden` but can draw offscreen. A shell or inherited cloak stops frames.
- A frame request reads the power state without an update, whose flush asked for one more, empty frame after each drawn one. One that comes in the middle of an update (a nested message loop) is asked again.
- `PlatformWindow::limit_frames`: a frame asked for within a rate limit (an inactive window's 30 fps) waits for its end in the vsync thread instead of asking on every vblank.
- `Window::set_cover`: under the window named, in front and over all of it, a window is `Hidden` and draws nothing. The vsync thread's look twice a second finds a cover that moved.
- A fullscreen window fills its monitor. `PopUp` is `WS_POPUP`.
- Runs under Wine: no `icuuc`, DirectWrite fallback (the system's own when no listed family is there), optional Direct Manipulation. Wine cloaks no window: one kept off every screen draws its mirrored frames without Present instead.
- A failed composition swap chain falls back to a window one.
- A window restored at another size (minimized, then maximized) resizes its renderer. A monitor whose refresh period is unknown falls back to its rate, then to 60 Hz: the division by zero ended the vsync thread. A render forced twice over draws once.
- A nested message loop (COM, Wine) defers GPUI tasks and callbacks until the draw ends. D3D11 recovery keeps an owned snapshot.

## For code written for upstream

New fields break struct literals without `..`:
- `TextStyle`
- `Style` (`backdrop_filter`, `nose`, `snow`)
- `Quad` (`nose`)
- `Shadow` (`outside`, `element_*`)
- `PolychromeSprite` (`transformation`)
- `PathPromptOptions` (`filter`)
- `Scene` (`backdrops`, `effects`, `effect_clock`)

New variants break an exhaustive `match` on `Primitive` or `PrimitiveBatch`.

## Debts

- Metal: no nose, no outside shadows, no backdrop pass, no effects. A turned image is drawn upright. Not built on a Mac.
- wgpu (Linux, web): no backdrop pass and no effects, so both draw nothing.
