//! The widgets' character: `style` resolved to the text roles, control sizes and shapes each widget reads.

use crate::knobs::Style;

/// A text role; every text a widget or a screen draws is one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Text {
    /// The micro-label over a value or a group.
    Eyebrow,
    /// Counts, versions, notes, the status bar.
    Meta,
    /// Badges, chips, keys.
    Tag,
    /// What a field holds: typed text, a placeholder, a search.
    Field,
    Hint,
    Body,
    /// What a row leads with: an item's name, a menu's or a list's option, a select's value.
    Name,
    /// A button's caption; its size follows the button's.
    Label,
    /// A section's title.
    Heading,
    /// A card's or a total's lead line, between a heading and a title.
    Lead,
    Title,
    /// A window's or a clock's headline, between a title and a figure.
    Headline,
    /// A page's hero title.
    Display,
    /// A big number: a stat, a clock.
    Figure,
    /// Data, never in capitals, in mono whatever the style: a path, an id, a version, a command.
    Code,
}

/// A text role as drawn; `size` is named at the style's body. No GPUI types: the theme crate will own it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Type {
    pub size: f32,
    pub weight: f32,
    pub mono: bool,
    pub caps: bool,
    /// ems between letters.
    pub tracking: f32,
    /// The line's height in its size.
    pub leading: f32,
}

/// A control size's height and caption, px at the style's body.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Control {
    pub height: f32,
    pub text: f32,
}

/// A face per text role.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Types {
    pub eyebrow: Type,
    pub meta: Type,
    pub tag: Type,
    pub field: Type,
    pub hint: Type,
    pub body: Type,
    pub name: Type,
    pub label: Type,
    pub heading: Type,
    pub lead: Type,
    pub title: Type,
    pub headline: Type,
    pub display: Type,
    pub figure: Type,
    pub code: Type,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Character {
    /// px of the body every text step is named at.
    pub body: f32,
    pub types: Types,
    /// By `Size`: small, medium, large.
    pub controls: [Control; 3],
    /// px of a segmented control and of an off-on pair.
    pub compact: f32,
    /// The current option filled with the accent, not washed in it; a switch is an off-on pair.
    pub solid_pick: bool,
    /// Badges are pills, else they take the radius.
    pub pills: bool,
    /// A stepped slider is a row of ticks.
    pub ticks: bool,
    /// A featured panel has accent corners.
    pub brackets: bool,
    /// A tour outlines its target, unless a tour or a step says otherwise.
    pub tour_ring: bool,
}

const fn face(size: f32, weight: f32, mono: bool, caps: bool, tracking: f32, leading: f32) -> Type {
    Type { size, weight, mono, caps, tracking, leading }
}
const fn control(height: f32, text: f32) -> Control {
    Control { height, text }
}

/// The web's, at a 15 px body: prose at the web's line, a row's and a title's tighter.
const SOFT: Character = Character {
    body: 15.,
    types: Types {
        eyebrow: face(11., 600., false, true, 0.14, 1.3),
        meta: face(12.5, 400., false, false, 0., 1.4),
        tag: face(12., 500., false, false, 0., 1.3),
        field: face(14., 400., false, false, 0., 1.4),
        hint: face(12.5, 400., false, false, 0., 1.45),
        body: face(15., 400., false, false, 0., 1.5),
        name: face(13.5, 500., false, false, 0., 1.3),
        label: face(13., 500., false, false, 0., 1.3),
        heading: face(15., 600., false, false, -0.01, 1.3),
        lead: face(17., 600., false, false, -0.01, 1.25),
        title: face(20., 650., false, false, -0.01, 1.2),
        headline: face(26., 650., false, false, -0.01, 1.15),
        display: face(40., 700., false, false, -0.02, 1.1),
        figure: face(28., 650., false, false, -0.01, 1.1),
        code: face(12.5, 400., true, false, 0., 1.45),
    },
    controls: [control(32., 13.), control(34., 13.), control(36., 13.5)],
    compact: 34.,
    solid_pick: false,
    pills: true,
    ticks: false,
    brackets: false,
    tour_ring: true,
};

/// The `hud` preset's, at a 14 px body: names in capitals, metadata in mono.
const HUD: Character = Character {
    body: 14.,
    types: Types {
        eyebrow: face(10.5, 500., true, true, 0., 1.3),
        meta: face(11., 500., true, true, 0., 1.4),
        tag: face(10.5, 700., true, true, 0., 1.3),
        field: face(12.5, 400., true, false, 0., 1.4),
        hint: face(11., 400., true, false, 0., 1.45),
        body: face(14., 400., false, false, 0., 1.5),
        name: face(14., 600., false, true, 0., 1.3),
        label: face(12.5, 700., false, true, 0.14, 1.3),
        heading: face(13., 700., false, true, 0.16, 1.3),
        lead: face(16., 700., false, true, 0.1, 1.25),
        title: face(20., 700., false, true, 0.1, 1.2),
        headline: face(24., 700., false, true, 0.08, 1.15),
        display: face(56., 700., false, true, 0.04, 1.1),
        figure: face(42., 700., true, false, 0., 1.1),
        code: face(12., 500., true, false, 0., 1.45),
    },
    controls: [control(26., 11.), control(30., 12.), control(38., 12.5)],
    compact: 24.,
    solid_pick: true,
    pills: false,
    ticks: true,
    brackets: true,
    tour_ring: true,
};

impl Character {
    pub fn of(style: Style) -> Self {
        match style {
            Style::Soft => SOFT,
            Style::Hud => HUD,
        }
    }

    pub fn of_text(&self, role: Text) -> Type {
        let t = &self.types;
        match role {
            Text::Eyebrow => t.eyebrow,
            Text::Meta => t.meta,
            Text::Tag => t.tag,
            Text::Field => t.field,
            Text::Hint => t.hint,
            Text::Body => t.body,
            Text::Name => t.name,
            Text::Label => t.label,
            Text::Heading => t.heading,
            Text::Lead => t.lead,
            Text::Title => t.title,
            Text::Headline => t.headline,
            Text::Display => t.display,
            Text::Figure => t.figure,
            Text::Code => t.code,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_is_mono_and_lowercase_in_every_style_and_the_steps_grow_in_order() {
        for style in [Style::Soft, Style::Hud] {
            let character = Character::of(style);
            let code = character.of_text(Text::Code);
            assert!(code.mono && !code.caps, "{style:?}");
            let sizes = [Text::Heading, Text::Lead, Text::Title, Text::Headline, Text::Display].map(|role| character.of_text(role).size);
            assert!(sizes.is_sorted_by(|a, b| a < b), "{style:?}: {sizes:?}");
        }
    }
}
