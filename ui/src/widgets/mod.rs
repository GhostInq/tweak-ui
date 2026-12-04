//! Primitives: every color and size they use comes from `tokens(cx)`.

mod anchor;
mod button;
mod clipped;
mod collapsible;
mod control;
mod dialog;
#[cfg(test)]
mod element_tests;
mod feedback;
mod form;
mod forward;
mod grip;
mod hosts;
#[cfg(test)]
mod key_tests;
mod menu;
mod nav;
mod pager;
mod place;
mod popover;
mod roving;
mod side;
mod surface;
#[cfg(test)]
mod tests;
mod text;
mod tip;
mod toast;

use std::rc::Rc;

use gpui_kit::{App, Window};

/// A kept callback: `Callback` takes nothing, `Handler<A>` the value it reports.
pub(crate) type Callback = Rc<dyn Fn(&mut Window, &mut App)>;
pub(crate) type Handler<A> = Rc<dyn Fn(A, &mut Window, &mut App)>;

pub(crate) use anchor::sync as sync_anchor;
pub use anchor::{Anchor, Anchored, Target, anchor, anchor_if, target};
pub use button::{Size, Variant, button, caption, icon, icon_button, pressable, toggle};
pub use clipped::{Clipped, clipped, keycap, keycap_button};
pub use collapsible::{Collapsible, collapsible};
pub use control::{Dismiss, KEY_CONTEXT, Press, bind_keys, control, navigable, root_context};
pub use dialog::{Dialog, DialogCard, DialogHandle, Dialogs, dialog, dialog_card, dim};
pub use feedback::{Callout, Progress, callout, progress};
pub use form::{
    Check, Checkbox, Field, NumberInput, RadioGroup, RadioLook, Slider, SliderLook, Switch, TextField, Textarea, checkbox, field, input,
    number_input, radio_group, segmented, swatch, switch, text_field, textarea,
};
pub use grip::{Span, grip};
pub use menu::{ContextMenu, Dropdown, Item, ListBox, LongList, MenuEvent, context_menu, drives, list_option, list_row, long_list, select};
pub use nav::{Tabs, separator, tabs, toolbar};
pub use pager::{PAGER_CONTEXT, Pager, pager};
pub use popover::{Popover, PopoverHandle, popover, popover_at};
pub use side::Side;
pub use surface::{Edge, Row, Rows, bar, brackets, chrome, frame, grid, overlay, panel, pop, pop_toward, rows, rule, well};
pub use text::{badge, eyebrow, figure, hint, markdown, name, styled, text, title};
pub use tip::{Tip, TipLayer, Tipped, WithTip, tip, tipped};
pub use toast::{Spot, Toast, ToastHandle, Toasts, note, toast};
