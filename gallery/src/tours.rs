//! The tour the Tour story runs: what the kit's runner does over a page of samples.

use tweak_ui::tour::{Anchor, Look, Route, Side, Step, Tour};

pub mod anchor {
    use super::Anchor;

    pub const SAMPLES: Anchor = Anchor::new("samples");
    pub const CHECK: Anchor = Anchor::new("check");
    pub const COUNT: Anchor = Anchor::new("count");
    pub const TABS: Anchor = Anchor::new("tabs");
}

pub mod route {
    use super::Route;

    /// The Tour story, by its slug.
    pub const STORY: Route = Route("tour/tour");
}

pub static DEMO: Tour = Tour {
    id: "demo",
    start: route::STORY,
    look: Look::NONE,
    steps: &[
        Step::show("samples", anchor::SAMPLES).side(Side::Bottom),
        Step::press("check", anchor::CHECK).side(Side::Right).next(),
        Step::press("count", anchor::COUNT).side(Side::Right).next(),
        Step::show("tabs", anchor::TABS).side(Side::Bottom),
    ],
};

/// A step's text, or the tour's `title`.
pub fn text(tour: &str, key: &str) -> &'static str {
    if tour != DEMO.id {
        return "";
    }
    TEXTS.iter().find(|&&(at, _)| at == key).map_or("", |&(_, text)| text)
}

const TEXTS: &[(&str, &str)] = &[
    ("title", "A tour of a page"),
    ("samples", "A tour dims the page and rings what it talks about."),
    ("check", "A press step waits for the user to press its target. Press the checkbox."),
    ("count", "Next presses the target for the user: here it counts one. Press the button."),
    ("tabs", "A show step only points. The tour is done."),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tour_and_every_step_has_an_english_text() {
        for key in std::iter::once("title").chain(DEMO.steps.iter().map(|step| step.id)) {
            assert!(!text(DEMO.id, key).is_empty(), "tour-{}-{key}", DEMO.id);
        }
    }
}
