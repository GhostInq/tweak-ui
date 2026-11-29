use gpui_kit::{AnyView, App, Context, IntoElement, Render, Window, prelude::*, px};
use tweak_ui::widgets::{Slider, hint};

use crate::stories::{page, section, setter, view};

struct Sliders {
    value: f32,
    stepped: f32,
}

pub fn make(_: &mut Window, cx: &mut App) -> AnyView {
    view(cx, |_| Sliders { value: 0.4, stepped: 2. })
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
            .child(section("MUTED", cx).child(wide(Slider::new("muted", "Muted", 0.6, (0., 1.), |_, _, _| {}).muted(true))))
            .child(section("DISABLED", cx).child(wide(Slider::new("disabled", "Disabled", 0.6, (0., 1.), |_, _, _| {}).disabled(true))))
    }
}
