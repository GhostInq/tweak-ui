//! Tours as data: steps over the app's own controls, which one runner per window plays.

mod runner;
#[cfg(test)]
mod tests;

pub use runner::{Guide, Says, TourEvent, Tours};

pub use super::widgets::Anchor;

/// What the app knows: a step whose fact holds is skipped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fact(pub &'static str);

/// What the app reports: a step waiting for it is done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Signal(pub &'static str);

/// Where the app takes the user.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Route(pub &'static str);

/// How a step is drawn. A field left out follows the tour's `look`, then the theme's.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Look {
    /// An outline around the target.
    ring: Option<bool>,
    /// The margin of the hole around the target, in density units.
    pad: Option<f32>,
}

impl Look {
    pub const NONE: Self = Self { ring: None, pad: None };

    pub const fn ring(self, on: bool) -> Self {
        Self { ring: Some(on), ..self }
    }

    pub const fn pad(self, units: f32) -> Self {
        Self { pad: Some(units), ..self }
    }

    /// What is drawn: mine, else the tour's, else the theme's ring and the default pad.
    fn shown(self, tour: Self, theme_ring: bool) -> Shown {
        Shown { ring: self.ring.or(tour.ring).unwrap_or(theme_ring), pad: self.pad.or(tour.pad).unwrap_or(PAD) }
    }
}

/// The hole's margin around a target, in density units, unless a tour or a step says otherwise.
const PAD: f32 = 0.5;

struct Shown {
    ring: bool,
    pad: f32,
}

pub struct Tour {
    pub id: &'static str,
    pub start: Route,
    pub look: Look,
    pub steps: &'static [Step],
}

#[derive(Clone, Copy, Debug)]
pub struct Step {
    pub id: &'static str,
    does: Does,
    side: Side,
    skip_if: Option<Fact>,
    at: Option<Route>,
    look: Look,
    /// A press step with a Next: it presses the target for the user.
    next: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Does {
    /// Read, then Next.
    Show(Anchor),
    /// The user presses the target; the rest of the window is blocked.
    Press(Anchor),
    /// The user acts elsewhere: a banner, no block.
    Wait(Signal),
}

/// The tip's side of its target, flipped if it does not fit.
pub use crate::widgets::Side;

impl Step {
    pub const fn show(id: &'static str, anchor: Anchor) -> Self {
        Self::new(id, Does::Show(anchor))
    }

    pub const fn press(id: &'static str, anchor: Anchor) -> Self {
        Self::new(id, Does::Press(anchor))
    }

    pub const fn wait(id: &'static str, signal: Signal) -> Self {
        Self::new(id, Does::Wait(signal))
    }

    /// Skipped while `fact` holds: its state is already there.
    pub const fn skip_if(self, fact: Fact) -> Self {
        Self { skip_if: Some(fact), ..self }
    }

    /// Goes to `route` first; without it the user is expected there.
    pub const fn at(self, route: Route) -> Self {
        Self { at: Some(route), ..self }
    }

    pub const fn side(self, side: Side) -> Self {
        Self { side, ..self }
    }

    /// A press step has End tour only; with this it has Next too, which presses the target for the user.
    pub const fn next(self) -> Self {
        Self { next: true, ..self }
    }

    /// How it is drawn, over its tour's and the theme's.
    pub const fn look(self, look: Look) -> Self {
        Self { look, ..self }
    }

    const fn new(id: &'static str, does: Does) -> Self {
        Self { id, does, side: Side::Bottom, skip_if: None, at: None, look: Look::NONE, next: false }
    }
}
