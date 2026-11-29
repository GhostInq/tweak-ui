//! How a slider is drawn, and the value a point of it stands for. Its behavior is the same for every look.

use gpui_kit::{Axis, Bounds, BoxShadow, ContentMask, Corners, Hsla, Pixels, Point, Window, fill, point, px, size};

use crate::Tokens;

const RAIL: f32 = 18.;
const TRACK: f32 = 4.;
const THUMB: f32 = 14.;
/// A tick, its height, and the gap after it, which belongs to it so a drag never falls between two.
const TICK: (f32, f32, f32) = (6., 15., 3.);
/// A bar's stick is as wide as this, and stands this far out of the bar at each side; the gap and the small radius are
/// where the bar is cut for it; a dot is as wide as this. At an end the stick leaves a tail beyond it of this much,
/// a thin capsule: the bar's whole round end would show as a flat face and a dome.
const STICK: f32 = 3.;
const OVER: f32 = 4.;
const GAP: f32 = 4.;
/// How far from a stick's center the bar is cut away, and the dots too.
const REACH: f32 = STICK / 2. + GAP;
const EDGE: f32 = 4.;
const DOT: f32 = 4.;
const TAIL: f32 = 6.;
/// How long a vertical slider is until its caller says.
const LENGTH: f32 = 160.;

/// How a slider looks. Without one, a stepped slider is `Ticks` in a style that has ticks and a `Rail` in the others.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SliderLook {
    /// A thin track under a round knob.
    #[default]
    Rail,
    /// A tick for each step, lit up to the value. A slider that is not stepped has none, so it is a `Rail`.
    Ticks,
    /// A thick bar cut at the value, a stick for a knob that is as tall as the whole slider is, and a dot for each step.
    Bar,
}

/// Where a slider is drawn, with how many steps, and which way it runs: a horizontal one from the left, a vertical one from
/// the bottom up. A span is `along` it, from its start, or `across` it, from its top or its left edge, in px.
#[derive(Clone, Copy)]
pub(super) struct Frame {
    pub bounds: Bounds<Pixels>,
    pub steps: Option<u8>,
    pub axis: Axis,
}

impl Frame {
    fn vertical(self) -> bool {
        self.axis == Axis::Vertical
    }

    fn length(self) -> f32 {
        f32::from(if self.vertical() { self.bounds.size.height } else { self.bounds.size.width })
    }

    fn thickness(self) -> f32 {
        f32::from(if self.vertical() { self.bounds.size.width } else { self.bounds.size.height })
    }

    /// A bar's thickness: the slider's less what its stick stands out; a caller who sizes the slider sizes the bar.
    pub(super) fn bar(self) -> f32 {
        (self.thickness() - 2. * OVER).max(2. * EDGE)
    }

    /// How far along `at` is.
    pub(super) fn along(self, at: Point<Pixels>) -> f32 {
        let bounds = self.bounds;
        f32::from(if self.vertical() { bounds.bottom() - at.y } else { at.x - bounds.left() })
    }

    fn rect(self, along: (f32, f32), across: (f32, f32)) -> Bounds<Pixels> {
        let (long, wide) = (px(along.1 - along.0), px(across.1 - across.0));
        let bounds = self.bounds;
        if self.vertical() {
            Bounds::new(point(bounds.left() + px(across.0), bounds.bottom() - px(along.1)), size(wide, long))
        } else {
            Bounds::new(point(bounds.left() + px(along.0), bounds.top() + px(across.0)), size(long, wide))
        }
    }

    /// A tick's width and the pitch of the ticks: `TICK`'s, or less where the slider is too short for them.
    fn tick(self) -> (f32, f32) {
        let pitch = (self.length() / f32::from(self.steps.unwrap_or(1))).min(TICK.0 + TICK.2);
        (pitch * TICK.0 / (TICK.0 + TICK.2), pitch)
    }

    /// Tick number `index`.
    fn tick_box(self, index: f32) -> Bounds<Pixels> {
        let (width, pitch) = self.tick();
        let (from, thickness) = (index * pitch, self.thickness());
        self.rect((from, from + width), ((thickness - TICK.1) / 2., (thickness + TICK.1) / 2.))
    }

    /// A box `long` along and `wide` across, centered on `along` and across.
    fn centered(self, along: f32, long: f32, wide: f32) -> Bounds<Pixels> {
        let mid = self.thickness() / 2.;
        self.rect((along - long / 2., along + long / 2.), (mid - wide / 2., mid + wide / 2.))
    }

    /// Corners round by `start` at its start and `end` at its end.
    fn corners(self, start: f32, end: f32) -> Corners<Pixels> {
        let (start, end) = (px(start), px(end));
        if self.vertical() {
            Corners { top_left: end, top_right: end, bottom_left: start, bottom_right: start }
        } else {
            Corners { top_left: start, bottom_left: start, top_right: end, bottom_right: end }
        }
    }
}

/// A piece of a bar: `shown` is the span of it that is seen and `cast` the one it is cut from, a round end sliced by
/// the cut. The renderer picks a corner's radius by the half of the box a point is in, so a radius larger than half the
/// box is cut at the middle, with a step in the edge there and the rounding unfinished: `cast` is as wide as the bar is
/// thick, whatever is shown of it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Slab {
    pub shown: (f32, f32),
    pub cast: (f32, f32),
    pub lit: bool,
    pub corners: Corners<Pixels>,
}

/// What a slider has chosen, as shares of its length: all up to `to`, or, `ranged`, what lies from `from` to `to`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Chosen {
    pub from: f32,
    pub to: f32,
    pub ranged: bool,
}

impl Chosen {
    pub fn upto(to: f32) -> Self {
        Self { from: 0., to, ranged: false }
    }

    pub fn between(from: f32, to: f32) -> Self {
        Self { from: from.min(to), to: to.max(from), ranged: true }
    }

    /// The knobs, in order.
    pub fn knobs(self) -> impl Iterator<Item = f32> + Clone {
        self.ranged.then_some(self.from).into_iter().chain([self.to])
    }

    /// The share `knob` is at: the first of a range, else the only one.
    pub fn at(self, knob: usize) -> f32 {
        if self.ranged && knob == 0 { self.from } else { self.to }
    }

    /// The shares `knob` can move within: a range's knobs do not pass each other.
    pub fn room(self, knob: usize) -> (f32, f32) {
        match (self.ranged, knob) {
            (true, 0) => (0., self.to),
            (true, _) => (self.from, 1.),
            (false, _) => (0., 1.),
        }
    }

    /// `self` with `knob` as near `share` as it can be.
    pub fn with(self, knob: usize, share: f32) -> Self {
        let (low, high) = self.room(knob);
        let share = share.clamp(low, high);
        if self.ranged && knob == 0 { Self { from: share, ..self } } else { Self { to: share, ..self } }
    }

    /// The knob a press at `share` takes: the nearer one, the later where both are at it.
    pub fn nearest(self, share: f32) -> usize {
        usize::from(self.ranged && (share >= self.to || share - self.from > self.to - share))
    }
}

/// The colors of one draw.
pub(super) struct Paint {
    chosen: Chosen,
    lit: Hsla,
    track: Hsla,
    unlit: Hsla,
    dot_lit: Hsla,
    dot_unlit: Hsla,
    thumb: Hsla,
    shadow: BoxShadow,
}

impl Paint {
    pub fn of(chosen: Chosen, muted: bool, t: &Tokens) -> Self {
        let c = t.color;
        Self {
            chosen,
            lit: if muted { c.text_4 } else { c.accent.base },
            track: c.stroke_2,
            unlit: c.stroke_1,
            dot_lit: c.accent.fg,
            dot_unlit: c.text_3,
            thumb: c.thumb,
            shadow: t.thumb_shadow.clone(),
        }
    }
}

impl SliderLook {
    /// The look drawn: `look` if the caller chose one, and where it can be.
    pub(super) fn resolve(look: Option<Self>, steps: Option<u8>, ticks: bool) -> Self {
        match (look, steps) {
            (Some(Self::Ticks), None) => Self::Rail,
            (Some(look), _) => look,
            (None, Some(_)) if ticks => Self::Ticks,
            (None, _) => Self::Rail,
        }
    }

    /// Its thickness when the caller gives none; a bar's is that of `control`, a control's, and its stick's reach.
    pub(super) fn thickness(self, control: f32) -> f32 {
        match self {
            Self::Rail => RAIL,
            Self::Ticks => TICK.1,
            Self::Bar => control + 2. * OVER,
        }
    }

    /// Its length when the caller gives none: a ticked slider is as long as its ticks, a vertical one `LENGTH`, the others
    /// fill their place.
    pub(super) fn length(self, steps: Option<u8>, axis: Axis) -> Option<f32> {
        match (self, steps, axis) {
            (Self::Ticks, Some(count), _) => Some(f32::from(count) * (TICK.0 + TICK.2)),
            (_, _, Axis::Vertical) => Some(LENGTH),
            _ => None,
        }
    }

    /// Where the value runs along it: its start and its length. The ends sit in from the edge, so the knob stays inside
    /// the slider, which is all of it to press.
    fn span(self, frame: Frame) -> (f32, f32) {
        let inset = match self {
            Self::Ticks => 0.,
            Self::Rail => THUMB / 2.,
            Self::Bar => REACH + TAIL,
        };
        (inset, (frame.length() - 2. * inset).max(1.))
    }

    /// The share of the slider at `at`, not yet on a step (`snap`), but under it for ticks, their gaps included.
    pub(super) fn share_at(self, at: Point<Pixels>, frame: Frame) -> f32 {
        let (start, width) = self.span(frame);
        let along = frame.along(at) - start;
        match (self, frame.steps) {
            (Self::Ticks, Some(count)) => {
                let tick = (along / frame.tick().1).floor().clamp(0., f32::from(count - 1));
                tick / f32::from(count - 1)
            }
            _ => (along / width).clamp(0., 1.),
        }
    }

    /// The pieces a bar is cut into for its sticks: the one before the first, the one between two (a range's), and the one
    /// after the last, none where it would be empty. A piece is lit as far as what is chosen goes: the ends only where it
    /// reaches them (never for nothing chosen), the one between always.
    pub(super) fn slabs(self, frame: Frame, chosen: Chosen) -> [Option<Slab>; 3] {
        let (start, width) = self.span(frame);
        let (reach, bar, length) = (REACH, frame.bar(), frame.length());
        let (first, last) = (start + width * chosen.at(0), start + width * chosen.to);
        let (before, after) = (first - reach, last + reach);
        let between = (chosen.ranged && last - reach > first + reach).then(|| {
            let span = (first + reach, last - reach);
            Slab { shown: span, cast: span, lit: true, corners: Corners::all(px(EDGE.min((span.1 - span.0) / 2.))) }
        });
        [
            (before > 0.).then(|| Slab {
                shown: (0., before),
                cast: (0., before.max(bar)),
                lit: chosen.from <= 0. && chosen.to > 0.,
                corners: frame.corners(bar / 2., EDGE),
            }),
            between,
            (after < length).then(|| Slab {
                shown: (after, length),
                cast: (after.min(length - bar), length),
                lit: chosen.to >= 1. && chosen.from < 1.,
                corners: frame.corners(EDGE, bar / 2.),
            }),
        ]
    }

    /// The knob at `fraction`: what a bubble over it points at.
    pub(super) fn knob(self, frame: Frame, fraction: f32) -> Bounds<Pixels> {
        let (start, width) = self.span(frame);
        let at = start + width * fraction;
        match self {
            Self::Ticks => frame.tick_box((fraction * f32::from(frame.steps.map_or(1, |count| count - 1))).round()),
            Self::Rail => frame.centered(at, THUMB, THUMB),
            Self::Bar => frame.rect((at - STICK / 2., at + STICK / 2.), (0., frame.thickness())),
        }
    }

    pub(super) fn paint(self, frame: Frame, paint: &Paint, window: &mut Window) {
        let (start, width) = self.span(frame);
        let (mid, Chosen { from, to, .. }) = (frame.thickness() / 2., paint.chosen);
        let (x_from, x_to) = (start + width * from, start + width * to);
        let knobs = paint.chosen.knobs();
        match self {
            Self::Ticks => {
                let count = frame.steps.unwrap_or(1);
                let level = |share: f32| (share * f32::from(count.saturating_sub(1))).round() as u8;
                for tick in 0..count {
                    let cell = frame.tick_box(f32::from(tick));
                    window.paint_quad(fill(cell, if (level(from)..=level(to)).contains(&tick) { paint.lit } else { paint.unlit }));
                }
            }
            Self::Rail => {
                let across = (mid - TRACK / 2., mid + TRACK / 2.);
                window.paint_quad(fill(frame.rect((start, start + width), across), paint.track).corner_radii(px(TRACK / 2.)));
                window.paint_quad(fill(frame.rect((x_from, x_to), across), paint.lit).corner_radii(px(TRACK / 2.)));
                for share in knobs {
                    let knob = self.knob(frame, share);
                    window.paint_drop_shadows(knob, px(THUMB / 2.).into(), std::slice::from_ref(&paint.shadow));
                    window.paint_quad(fill(knob, paint.thumb).corner_radii(px(THUMB / 2.)));
                }
            }
            Self::Bar => {
                let bar = frame.bar();
                let across = (mid - bar / 2., mid + bar / 2.);
                for Slab { shown, cast, lit, corners } in self.slabs(frame, paint.chosen).into_iter().flatten() {
                    let color = if lit { paint.lit } else { paint.track };
                    let mask = ContentMask { bounds: frame.rect(shown, across) };
                    window.with_content_mask(Some(mask), |window| {
                        window.paint_quad(fill(frame.rect(cast, across), color).corner_radii(corners))
                    });
                }
                let count = frame.steps.unwrap_or(0);
                for dot in 0..count {
                    let share = f32::from(dot) / f32::from(count - 1);
                    let at = start + width * share;
                    // The one a stick stands at is under it, and its gap is empty.
                    if knobs.clone().all(|knob| (at - (start + width * knob)).abs() >= REACH) {
                        let color = if (from..=to).contains(&share) { paint.dot_lit } else { paint.dot_unlit };
                        window.paint_quad(fill(frame.centered(at, DOT, DOT), color).corner_radii(px(DOT / 2.)));
                    }
                }
                for share in knobs {
                    window.paint_quad(fill(self.knob(frame, share), paint.lit).corner_radii(px(STICK / 2.)));
                }
            }
        }
    }
}

/// `fraction` at the nearest of `steps` positions, if any.
pub(super) fn snap(fraction: f32, steps: Option<u8>) -> f32 {
    steps.map_or(fraction, |count| (fraction * f32::from(count - 1)).round() / f32::from(count - 1))
}
