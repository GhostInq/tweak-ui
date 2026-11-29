use std::time::Duration;

use gpui_kit::base::StyledExt;
use gpui_kit::{App, Div, ElementId, Hsla, Role as Aria, SharedString, Stateful, Window, div, prelude::*, px, relative};

use crate::{
    Role,
    motion::cycle,
    tokens,
    widgets::forward::{bare, element},
};

const HEIGHT: f32 = 6.;
/// The waiting segment's width, as a share of the track, and how long it takes to cross.
const WAITING: f32 = 0.4;
const CROSSING: Duration = Duration::from_millis(1400);

/// What the bar shows.
enum Bar {
    Value(f32),
    /// Shares of the whole, each in its own color.
    Parts(Vec<(f32, Hsla)>),
    Waiting,
}

/// A task's progress named `name`: a track and its fill. A value from 0 to 1, or the parts of a whole (`parts`), or a wait
/// whose end is not known (`indeterminate`).
#[derive(IntoElement)]
pub struct Progress {
    id: ElementId,
    name: SharedString,
    bar: Bar,
    role: Role,
    root: Stateful<Div>,
}

pub fn progress(id: impl Into<ElementId>, name: impl Into<SharedString>, value: f32) -> Progress {
    let id = id.into();
    Progress { root: div().id(id.clone()), id, name: name.into(), bar: Bar::Value(value.clamp(0., 1.)), role: Role::Accent }
}

impl Progress {
    /// The fill's tone, the accent's by default.
    pub fn role(mut self, role: Role) -> Self {
        self.role = role;
        self
    }

    /// The bar is a whole in parts, each a share of it in its own color, in order (a storage bar's kinds); what the
    /// shares leave over is the track. Shares past the whole are cut.
    pub fn parts(mut self, parts: impl IntoIterator<Item = (f32, Hsla)>) -> Self {
        let mut left = 1.;
        let parts = parts
            .into_iter()
            .map(|(share, color)| {
                let share = share.clamp(0., left);
                left -= share;
                (share, color)
            })
            .collect();
        self.bar = Bar::Parts(parts);
        self
    }

    /// Its end is not known: a segment crosses the track to and fro while motion is full; else it rests in the middle.
    pub fn indeterminate(mut self) -> Self {
        self.bar = Bar::Waiting;
        self
    }
}

element!(Progress, root, stateful);

/// Where the waiting segment's left edge is, as a share of the track, for a loop at `at` (0 to 1): from just off the
/// left to just off the right.
fn sweep(at: f32) -> f32 {
    -WAITING + (1. + WAITING) * at
}

impl RenderOnce for Progress {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self { id, name, bar, role, root } = self;
        let (root, style) = bare(root);
        let at = matches!(bar, Bar::Waiting).then(|| cycle((id.clone(), "wait"), CROSSING, window, cx)).flatten();
        let c = tokens(cx).color;
        let pill = px(HEIGHT / 2.);
        let track = root
            .role(Aria::ProgressIndicator)
            .aria_label(name)
            .aria_min_numeric_value(0.)
            .aria_max_numeric_value(1.)
            .h(px(HEIGHT))
            .w_full()
            .rounded(pill)
            .bg(c.stroke_2);
        let track = match bar {
            Bar::Value(value) => {
                track.aria_numeric_value(f64::from(value)).child(div().h_full().w(relative(value)).rounded(pill).bg(c.tone(role).base))
            }
            Bar::Parts(parts) => {
                let whole = parts.iter().map(|(share, _)| share).sum::<f32>();
                let fills = parts.into_iter().map(|(share, color)| div().h_full().w(relative(share)).bg(color));
                track.aria_numeric_value(f64::from(whole)).overflow_hidden().flex().children(fills)
            }
            Bar::Waiting => {
                let left = sweep(at.unwrap_or(0.5));
                let segment =
                    div().absolute().top_0().h_full().left(relative(left)).w(relative(WAITING)).rounded(pill).bg(c.tone(role).base);
                track.relative().overflow_hidden().child(segment)
            }
        };
        track.refine_style(&style)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parts_past_the_whole_are_cut_and_the_rest_is_the_track() {
        let any = Hsla::default();
        let Bar::Parts(parts) = progress("p", "Storage", 0.).parts([(0.7, any), (0.6, any), (0.3, any)]).bar else { panic!("parts") };
        let shares: Vec<f32> = parts.iter().map(|(share, _)| *share).collect();
        assert!((shares[0] - 0.7).abs() < 1e-6 && (shares[1] - 0.3).abs() < 1e-6 && shares[2].abs() < 1e-6, "{shares:?}");
    }

    #[test]
    fn the_waiting_segment_enters_from_off_the_left_and_leaves_off_the_right() {
        assert!(sweep(0.) + WAITING <= 0., "starts outside");
        assert!(sweep(1.) >= 1., "ends outside");
        assert!((sweep(0.5) - (1. - WAITING) / 2.).abs() < 1e-6, "and is in the middle halfway, where it rests when still");
    }
}
