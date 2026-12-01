//! Controls that take a value: switches, picks, sliders, text.

mod checkbox;
mod choice;
mod field;
mod input;
mod number;
mod radio;
mod slider;
mod switch;
#[cfg(test)]
mod tests;
mod text_field;
mod textarea;

pub use checkbox::{Check, Checkbox, checkbox};
pub use choice::swatch;
pub use field::{Field, field};
pub use input::input;
pub use number::{NumberInput, number_input};
pub use radio::{RadioGroup, RadioLook, radio_group, segmented};
pub use slider::{Slider, SliderLook};
pub use switch::{Switch, switch};
pub use text_field::{TextField, text_field};
pub use textarea::{Textarea, textarea};
