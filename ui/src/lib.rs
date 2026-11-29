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
    cx.refresh_windows();
}

/// gpui-component's theme, which its inputs and scrollbars read, from the tokens.
fn stock(t: &Tokens, cx: &mut App) {
    let c = &t.color;
    let mode = if t.dark { ThemeMode::Dark } else { ThemeMode::Light };
    if Theme::global(cx).mode != mode {
        Theme::change(mode, None, cx);
    }
    let theme = Theme::global_mut(cx);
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
}
