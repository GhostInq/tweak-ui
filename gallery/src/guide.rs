//! The gallery as the tour sees it: nothing is a fact, a route is a story's slug, the texts.

use gpui_kit::{App, SharedString, WeakEntity, Window};

use tweak_ui::tour::{Fact, Guide, Route, Says};

use crate::{app::Gallery, stories::STORIES, tours};

pub(crate) struct GalleryGuide(pub WeakEntity<Gallery>);

impl Guide for GalleryGuide {
    fn holds(&self, _: Fact, _: &App) -> bool {
        false
    }

    fn go(&self, route: Route, window: &mut Window, cx: &mut App) {
        let story = STORIES.iter().position(|story| story.slug() == route.0).expect("a route names a registered story");
        self.0.update(cx, |gallery, cx| gallery.select(story, window, cx)).ok();
    }

    fn says(&self, text: Says, _: &App) -> SharedString {
        match text {
            Says::Title(tour) => tours::text(tour, "title"),
            Says::Step(tour, step) => tours::text(tour, step),
            Says::Next => "Next",
            Says::Done => "Done",
            Says::Back => "Back",
            Says::Skip => "Skip step",
            Says::Exit => "End tour",
            Says::Missing => "It is not on screen: skip this step or end the tour.",
        }
        .into()
    }
}
