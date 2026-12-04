//! The few words the kit says itself, apart from what its caller gives each control: the cells of an HUD switch, the
//! names of a number field's steppers and of a text field's reveal. English until the app sets its own, from its catalog,
//! once and on a language change.

use gpui_kit::{App, Global, SharedString};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Words {
    /// The cells of a switch in the HUD style.
    pub off: SharedString,
    pub on: SharedString,
    /// What assistive tech calls a number field's `-` and `+`.
    pub decrease: SharedString,
    pub increase: SharedString,
    /// What assistive tech calls a masked text field's eye, pressed while the text shows.
    pub reveal: SharedString,
    /// What assistive tech calls a pager's arrows.
    pub previous: SharedString,
    pub next: SharedString,
}

impl Default for Words {
    fn default() -> Self {
        Self {
            off: SharedString::new_static("Off"),
            on: SharedString::new_static("On"),
            decrease: SharedString::new_static("Decrease"),
            increase: SharedString::new_static("Increase"),
            reveal: SharedString::new_static("Show password"),
            previous: SharedString::new_static("Previous"),
            next: SharedString::new_static("Next"),
        }
    }
}

struct Current(Words);

impl Global for Current {}

/// The app's words, in place of the English ones; every window repaints with them.
pub fn set_words(cx: &mut App, words: Words) {
    cx.set_global(Current(words));
    cx.refresh_windows();
}

pub(crate) fn words(cx: &App) -> Words {
    cx.try_global::<Current>().map_or_else(Words::default, |current| current.0.clone())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::app;

    #[test]
    fn the_words_are_english_until_the_app_sets_its_own() {
        let cx = app();
        cx.update(|cx| assert_eq!(words(cx), Words::default()));
        let own = Words {
            off: "Aus".into(),
            on: "An".into(),
            decrease: "Weniger".into(),
            increase: "Mehr".into(),
            reveal: "Passwort zeigen".into(),
            previous: "Zurück".into(),
            next: "Weiter".into(),
        };
        cx.update(|cx| set_words(cx, own.clone()));
        cx.update(|cx| assert_eq!(words(cx), own));
    }
}
