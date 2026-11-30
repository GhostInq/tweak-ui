//! Dialogs: a stack the window hosts, each a card in the kit's look; gpui-base's dialog is the top one's input (its
//! focus trap, its press on the backdrop), the host is the kit's.

mod card;
mod host;
#[cfg(test)]
mod tests;

pub use card::{DialogCard, dialog_card};
pub use host::{Dialog, DialogHandle, Dialogs, dialog, dim};
