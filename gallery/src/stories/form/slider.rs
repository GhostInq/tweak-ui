use gpui_kit::{AnyView, App, Context, IntoElement, Render, Window, prelude::*, px};
use tweak_ui::widgets::{Slider, SliderLook, WithTip, hint, tip};

use crate::stories::{page, row, section, setter, view};

struct Sliders {
    value: f32,
    stepped: f32,
    ticks: f32,
    bar: f32,
    bar_stepped: f32,
    tall: f32,
    span: (f32, f32),
    bar_span: (f32, f32),
    stepped_span: (f32, f32),
    up: f32,
    up_stepped: f32,
    up_bar: f32,
    up_span: (f32, f32),
    up_bar_span: (f32, f32),
}

/// A range's callback that sets its story's pair.
fn pair<V: 'static>(cx: &Context<V>, set: impl Fn(&mut V, (f32, f32)) + 'static) -> impl Fn(f32, f32, &mut Window, &mut App) + 'static {
    let set = setter(cx, set);
    move |low, high, window, cx| set((low, high), window, cx)
}

pub fn make(_: &mut Window, cx: &mut App) -> AnyView {
    view(cx, |_| Sliders {
        value: 0.4,
        stepped: 2.,
        ticks: 2.,
        bar: 0.4,
        bar_stepped: 2.,
        tall: 0.3,
        span: (0.2, 0.7),
        bar_span: (0.25, 0.6),
        stepped_span: (1., 3.),
        up: 0.4,
        up_stepped: 2.,
        up_bar: 0.6,
        up_span: (0.2, 0.7),
        up_bar_span: (0.25, 0.6),
    })
}

impl Render for Sliders {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let wide = |slider: Slider| slider.w(px(280.));
        page(cx)
            .child(
                section("CONTINUOUS", cx)
                    .child(wide(Slider::new("value", "Value", self.value, (0., 1.), setter(cx, |this: &mut Self, v| this.value = v))))
                    .child(hint(format!("{:.2}", self.value), cx)),
            )
            .child(section("STEPPED", cx).child(wide(
                Slider::new("stepped", "Stepped", self.stepped, (0., 4.), setter(cx, |this: &mut Self, v| this.stepped = v)).steps(5),
            )))
            .child(
                section("TICKS, WHATEVER THE STYLE", cx).child(wide(
                    Slider::new("ticks", "Ticks", self.ticks, (0., 4.), setter(cx, |this: &mut Self, v| this.ticks = v))
                        .steps(5)
                        .look(SliderLook::Ticks),
                )),
            )
            .child(
                section("BAR", cx)
                    .child(wide(
                        Slider::new("bar", "Bar", self.bar, (0., 1.), setter(cx, |this: &mut Self, v| this.bar = v))
                            .look(SliderLook::Bar)
                            .label(|value| format!("{:.0}%", value * 100.)),
                    ))
                    .child(hint("The bubble shows while it is held and while the keyboard has it.", cx)),
            )
            .child(
                section("BAR, STEPPED", cx).child(wide(
                    Slider::new(
                        "bar-stepped",
                        "Bar, stepped",
                        self.bar_stepped,
                        (1., 5.),
                        setter(cx, |this: &mut Self, v| this.bar_stepped = v),
                    )
                    .look(SliderLook::Bar)
                    .steps(5)
                    .label(|value| format!("{value:.0}")),
                )),
            )
            .child(
                section("BAR, TALLER: THE CALLER'S HEIGHT", cx).child(wide(
                    Slider::new("tall", "Tall", self.tall, (0., 1.), setter(cx, |this: &mut Self, v| this.tall = v))
                        .look(SliderLook::Bar)
                        .h(px(64.))
                        .label(|value| format!("{:.0}%", value * 100.)),
                )),
            )
            .child(
                section("RANGE: TWO KNOBS, EACH A TAB STOP", cx)
                    .child(wide(Slider::range("span", "Span", self.span, (0., 1.), pair(cx, |this: &mut Self, v| this.span = v))))
                    .child(hint(format!("{:.2} to {:.2}", self.span.0, self.span.1), cx)),
            )
            .child(
                section("RANGE, BAR", cx).child(wide(
                    Slider::range("bar-span", "Bar span", self.bar_span, (0., 1.), pair(cx, |this: &mut Self, v| this.bar_span = v))
                        .look(SliderLook::Bar)
                        .label(|value| format!("{:.0}%", value * 100.)),
                )),
            )
            .child(
                section("RANGE, STEPPED", cx)
                    .child(wide(
                        Slider::range(
                            "stepped-span",
                            "Stepped span",
                            self.stepped_span,
                            (0., 4.),
                            pair(cx, |this: &mut Self, v| this.stepped_span = v),
                        )
                        .steps(5)
                        .look(SliderLook::Ticks),
                    ))
                    .child(wide(
                        Slider::range(
                            "bar-stepped-span",
                            "Bar stepped span",
                            self.stepped_span,
                            (0., 4.),
                            pair(cx, |this: &mut Self, v| this.stepped_span = v),
                        )
                        .steps(5)
                        .look(SliderLook::Bar)
                        .label(|value| format!("{value:.0}")),
                    )),
            )
            .child(
                section("VERTICAL: UP FROM THE BOTTOM", cx).child(
                    row(cx).gap(tweak_ui::tokens(cx).u(6.)).children([
                        Slider::new("up", "Up", self.up, (0., 1.), setter(cx, |this: &mut Self, v| this.up = v))
                            .vertical()
                            .into_any_element(),
                        Slider::new(
                            "up-stepped",
                            "Up, stepped",
                            self.up_stepped,
                            (0., 4.),
                            setter(cx, |this: &mut Self, v| this.up_stepped = v),
                        )
                        .vertical()
                        .steps(5)
                        .look(SliderLook::Ticks)
                        .into_any_element(),
                        Slider::new("up-bar", "Up, bar", self.up_bar, (0., 1.), setter(cx, |this: &mut Self, v| this.up_bar = v))
                            .vertical()
                            .look(SliderLook::Bar)
                            .label(|value| format!("{:.0}%", value * 100.))
                            .h(px(200.))
                            .into_any_element(),
                        Slider::range("up-span", "Up, span", self.up_span, (0., 1.), pair(cx, |this: &mut Self, v| this.up_span = v))
                            .vertical()
                            .into_any_element(),
                        Slider::range(
                            "up-bar-span",
                            "Up, bar span",
                            self.up_bar_span,
                            (0., 1.),
                            pair(cx, |this: &mut Self, v| this.up_bar_span = v),
                        )
                        .vertical()
                        .look(SliderLook::Bar)
                        .label(|value| format!("{:.0}%", value * 100.))
                        .h(px(200.))
                        .into_any_element(),
                    ]),
                ),
            )
            .child(
                section("TIP: ANY LOOK TAKES ONE", cx)
                    .child(wide(Slider::new("tip-rail", "Rail", 0.5, (0., 1.), |_, _, _| {})).tip(tip("A rail")))
                    .child(wide(Slider::new("tip-bar", "Bar", 0.5, (0., 1.), |_, _, _| {}).look(SliderLook::Bar)).tip(tip("A bar"))),
            )
            .child(section("MUTED", cx).child(wide(Slider::new("muted", "Muted", 0.6, (0., 1.), |_, _, _| {}).muted(true))))
            .child(
                section("BAR, MUTED AND DISABLED", cx)
                    .child(wide(Slider::new("bar-muted", "Bar, muted", 0.6, (0., 1.), |_, _, _| {}).look(SliderLook::Bar).muted(true)))
                    .child(wide(Slider::new("bar-off", "Bar, disabled", 0.6, (0., 1.), |_, _, _| {}).look(SliderLook::Bar).disabled(true))),
            )
            .child(section("DISABLED", cx).child(wide(Slider::new("disabled", "Disabled", 0.6, (0., 1.), |_, _, _| {}).disabled(true))))
    }
}
