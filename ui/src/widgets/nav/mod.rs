//! Where the user is and how they move: tabs, a toolbar.

mod tabs;
#[cfg(test)]
mod tests;
mod toolbar;

pub use tabs::{Tabs, tabs};
pub use toolbar::{separator, toolbar};
