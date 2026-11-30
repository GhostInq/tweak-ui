//! The design engine's GPUI side: a resolved theme as the tokens widgets read, and gpui-component's theme from them.

pub mod look;
pub mod motion;
mod part;
mod stage;
#[cfg(test)]
pub(crate) mod testing;
mod tokens;
pub mod tour;
pub mod widgets;
mod words;

use gpui_kit::{
    App, Global, Hsla, Pixels, SharedString,
    component::{Theme, ThemeMode},
};

pub use part::{Part, part};
pub use stage::Stage;
pub use tokens::{Face, Tokens, hsla};
pub use tweak_theme::{Blob, Media, Motion, Pattern, Picked, Radius, Role, StageLook, Text};
pub use words::{Words, set_words};

struct Current(Tokens);

impl Global for Current {}

pub fn tokens(cx: &App) -> &Tokens {
    &cx.global::<Current>().0
}

/// Converts a resolved theme once and repaints every window: `look`'s, the one writer.
pub(crate) fn set(cx: &mut App, theme: &tweak_theme::Theme) {
    let mut tokens = Tokens::new(theme);
    let next_stock = if let Some(prev) = cx.try_global::<Current>().map(|current| &current.0) {
        if *tokens.stage == *prev.stage {
            tokens.stage = prev.stage.clone();
        }
        if tokens == *prev {
            return;
        }
        let next = Stock::of(&tokens);
        (next != Stock::of(prev)).then_some(next)
    } else {
        Some(Stock::of(&tokens))
    };
    cx.set_global(Current(tokens));
    if let Some(s) = next_stock {
        stock(&s, cx);
    } else {
        cx.refresh_windows();
    }
}

#[derive(PartialEq)]
struct Stock {
    dark: bool,
    font: SharedString,
    mono: SharedString,
    radius: Pixels,
    text_1: Hsla,
    text_3: Hsla,
    accent_soft: Hsla,
    accent_ink: Hsla,
    stroke_2: Hsla,
    accent_edge: Hsla,
    base: Hsla,
    stroke_3: Hsla,
    text_4: Hsla,
}

impl Stock {
    fn of(t: &Tokens) -> Self {
        let c = &t.color;
        Self {
            dark: t.dark,
            font: t.font().clone(),
            mono: t.mono().clone(),
            radius: t.radius(Radius::Base),
            text_1: c.text_1,
            text_3: c.text_3,
            accent_soft: c.accent.soft,
            accent_ink: c.accent.ink,
            stroke_2: c.stroke_2,
            accent_edge: c.accent.edge,
            base: t.stage.base,
            stroke_3: c.stroke_3,
            text_4: c.text_4,
        }
    }
}

/// gpui-component's theme, which its inputs and scrollbars read, from the projected stock fields. The edit goes through
/// `Theme::update`, which also rebuilds gpui-base's projection and refreshes every window; a mode change comes first,
/// since it loads the mode's registered theme over what was set.
fn stock(s: &Stock, cx: &mut App) {
    let mode = if s.dark { ThemeMode::Dark } else { ThemeMode::Light };
    if Theme::global(cx).mode != mode {
        Theme::change(mode, None, cx);
    }
    Theme::update(cx, |theme| {
        theme.font_family = s.font.clone();
        theme.mono_font_family = s.mono.clone();
        theme.radius = s.radius;
        theme.foreground = s.text_1;
        theme.muted_foreground = s.text_3;
        theme.caret = s.text_1;
        theme.selection = s.accent_soft;
        (theme.link, theme.link_hover, theme.link_active) = (s.accent_ink, s.accent_ink, s.accent_ink);
        theme.border = s.stroke_2;
        theme.input = s.stroke_2;
        theme.ring = s.accent_edge;
        theme.popover = s.base;
        theme.popover_foreground = s.text_1;
        theme.scrollbar_thumb = s.stroke_3;
        theme.scrollbar_thumb_hover = s.text_4;
    });
}

#[cfg(test)]
mod tests {
    use std::{cell::Cell, rc::Rc, sync::Arc};

    use gpui_kit::{Context, IntoElement, Render, Window, base, component::Theme, div};
    use tweak_theme::{Knobs, Motion, Stage, Surface};

    use super::{testing, tokens};

    struct Counter(Rc<Cell<usize>>);

    impl Render for Counter {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            self.0.set(self.0.get() + 1);
            div()
        }
    }

    #[test]
    fn gpui_bases_theme_follows_a_look_change() {
        let cx = testing::app();
        cx.update(|cx| {
            let seen = |cx: &gpui_kit::App| {
                let base = base::Theme::global(cx);
                (base.tokens.colors.foreground, base.tokens.colors.surface, base.tokens.colors.border)
            };
            let wanted = |cx: &gpui_kit::App| {
                let c = &tokens(cx).color;
                (c.text_1, tokens(cx).stage.base, c.stroke_2)
            };
            assert_eq!(seen(cx), wanted(cx));
            let before = wanted(cx);
            testing::set_knobs(cx, Knobs { contrast: 1.6, ..Knobs::default() });
            assert_ne!(wanted(cx), before, "the look changed");
            assert_eq!(seen(cx), wanted(cx), "a change in the same mode");
            let dark = Theme::global(cx).mode.is_dark();
            testing::set_knobs(cx, Knobs { mode: tweak_theme::Mode::Light, ..Knobs::default() });
            assert_ne!(Theme::global(cx).mode.is_dark(), dark);
            assert_eq!(seen(cx), wanted(cx), "a change of mode");
        });
    }

    #[test]
    fn non_stock_edits_skip_theme_update_and_refresh_windows() {
        let mut cx = testing::app();
        let draws = Rc::new(Cell::new(0));
        let count = draws.clone();
        let window = testing::window_of(&mut cx, move |_| Counter(count));
        testing::draw(&mut cx, window);
        let baseline = draws.get();

        // Motion-only edit: stock projection unchanged, Tokens changed -> skip Theme::update, still refresh windows.
        cx.update(|cx| {
            cx.global_mut::<base::Theme>().resizable.handle = None;
            testing::set_knobs(cx, Knobs { motion: Motion::None, ..Knobs::default() });
            assert!(base::Theme::global(cx).resizable.handle.is_none(), "Theme::update was skipped");
        });
        assert_eq!(draws.get(), baseline + 1, "windows still refreshed");

        // Identical Tokens (`dim` unused on Clean stage): neither Theme::update nor refresh.
        cx.update(|cx| testing::set_knobs(cx, Knobs { motion: Motion::None, dim: 0.1, ..Knobs::default() }));
        assert_eq!(draws.get(), baseline + 1);

        // Stock edit (`radius` changes): Theme::update runs and rebuilds base::Theme.
        cx.update(|cx| {
            testing::set_knobs(cx, Knobs { motion: Motion::None, radius: 8., ..Knobs::default() });
            assert!(base::Theme::global(cx).resizable.handle.is_some(), "Theme::update ran");
        });
        assert_eq!(draws.get(), baseline + 2);
    }

    #[test]
    fn stage_arc_is_reused_across_non_stage_edits() {
        let cx = testing::app();
        cx.update(|cx| {
            let before = tokens(cx).stage.clone();
            testing::set_knobs(cx, Knobs { surface: Surface::Glass, motion: Motion::None, radius: 4., ..Knobs::default() });
            assert!(Arc::ptr_eq(&before, &tokens(cx).stage));

            testing::set_knobs(cx, Knobs { stage: Stage::Noisy, ..Knobs::default() });
            assert!(!Arc::ptr_eq(&before, &tokens(cx).stage));
        });
    }
}
