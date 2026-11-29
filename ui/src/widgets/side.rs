use gpui_kit::base::Placement;

/// The side of its target a popup prefers. A preference, not a promise: the popup flips to the opposite side, and is
/// shifted into the window, when it does not fit.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Top,
    Right,
    Bottom,
    Left,
}

impl Side {
    /// The popups' positioner's name for it.
    pub(crate) fn placement(self) -> Placement {
        match self {
            Self::Top => Placement::Top,
            Self::Right => Placement::Right,
            Self::Bottom => Placement::Bottom,
            Self::Left => Placement::Left,
        }
    }

    /// Whether the popup sits above or below its target.
    pub(crate) fn vertical(self) -> bool {
        matches!(self, Self::Top | Self::Bottom)
    }
}
