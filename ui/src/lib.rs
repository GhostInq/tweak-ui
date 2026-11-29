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
    App, Global,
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
    let tokens = Tokens::new(theme);
    stock(&tokens, cx);
    cx.set_global(Current(tokens));
}

/// gpui-component's theme, which its inputs and scrollbars read, from the tokens. The edit goes through `Theme::update`,
/// which also rebuilds gpui-base's projection of it and refreshes every window; a mode change comes first, since it
/// loads the mode's registered theme over what was set.
fn stock(t: &Tokens, cx: &mut App) {
    let c = &t.color;
    let mode = if t.dark { ThemeMode::Dark } else { ThemeMode::Light };
    if Theme::global(cx).mode != mode {
        Theme::change(mode, None, cx);
    }
    Theme::update(cx, |theme| {
        theme.font_family = t.font().clone();
        theme.mono_font_family = t.mono().clone();
        theme.radius = t.radius(Radius::Base);
        theme.foreground = c.text_1;
        theme.muted_foreground = c.text_3;
        theme.caret = c.text_1;
        theme.selection = c.accent.soft;
        (theme.link, theme.link_hover, theme.link_active) = (c.accent.ink, c.accent.ink, c.accent.ink);
        theme.border = c.stroke_2;
        theme.input = c.stroke_2;
        theme.ring = c.accent.edge;
        theme.popover = t.stage.base;
        theme.popover_foreground = c.text_1;
        theme.scrollbar_thumb = c.stroke_3;
        theme.scrollbar_thumb_hover = c.text_4;
    });
}

#[cfg(test)]
mod tests {
    use gpui_kit::{base, component::Theme};
    use tweak_theme::Knobs;

    use super::{testing, tokens};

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
}
