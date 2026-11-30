//! A theme as data: knobs, a file that patches a preset, and their resolution to plain colors, shadows and sizes.
//! No GPUI: an adapter converts the result once per change.

mod accent;
mod color;
mod file;
mod knobs;
mod resolve;
mod style;
mod theme;

pub use accent::{ACCENTS, Accent, Auto, Picked, accent_of};
pub use color::{Oklch, Rgba};
pub use file::{PRESETS, Patch, VERSION, base, changes, defaults, edit, extending, parse, read, stored};
pub use knobs::*;
pub use resolve::resolve;
pub use style::*;
pub use theme::*;
