use gpui_kit::{
    AnyView, App, AppContext, Context, Entity, FontWeight, IntoElement, Render, Window, component::input::InputState, prelude::*, px,
};
use tweak_ui::{
    Text, tokens,
    widgets::{Press, icon, icon_button, keycap, text, text_field},
};

use crate::{
    icons,
    stories::{page, section, view},
};

/// One state for each sample: two fields on one state would share a caret and a tab stop.
struct Fields {
    empty: Entity<InputState>,
    filled: Entity<InputState>,
    leading: Entity<InputState>,
    trailing: Entity<InputState>,
    search: Entity<InputState>,
    clear: Entity<InputState>,
    password: Entity<InputState>,
    tall: Entity<InputState>,
    axis: Entity<InputState>,
    off: Entity<InputState>,
}

pub fn make(window: &mut Window, cx: &mut App) -> AnyView {
    let password = cx.new(|cx| InputState::new(window, cx).placeholder("password").default_value("hunter2").masked(true));
    let mut state = |placeholder: &'static str, value: &'static str| {
        cx.new(|cx| InputState::new(window, cx).placeholder(placeholder).default_value(value))
    };
    let fields = Fields {
        empty: state("filter", ""),
        filled: state("", "Annual report"),
        leading: state("filter", ""),
        trailing: state("search", ""),
        search: state("search 3,654 files", ""),
        clear: state("", "Annual report"),
        password,
        tall: state("search", ""),
        axis: state("", "3341.43"),
        off: state("", "Annual report"),
    };
    view(cx, |_| fields)
}

impl Render for Fields {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let accent = tokens(cx).color.accent.ink;
        let glyph = |mark: &'static str| text(Text::Field, mark, cx).font_weight(FontWeight::BOLD).text_color(accent);
        let keys = |id: &'static str| keycap(id, "Ctrl K", cx).h_full();
        let field = |state: &Entity<InputState>, name: &'static str| text_field(state, name).w(px(280.));
        let clear = self.clear.clone();
        let close = icon_button("clear", "Clear", icon(icons::CLOSE, 12., tokens(cx).color.text_3), 20., cx)
            .size_full()
            .on_press(move |_, window, cx| clear.update(cx, |state, cx| state.set_value("", window, cx)));
        page(cx)
            .child(section("EMPTY", cx).child(field(&self.empty, "Filter")))
            .child(section("FILLED", cx).child(field(&self.filled, "Document")))
            .child(section("LEADING GLYPH", cx).child(field(&self.leading, "Filter").leading(glyph("/"))))
            .child(section("TRAILING KEYCAP", cx).child(field(&self.trailing, "Search").trailing(keys("trailing-key"))))
            .child(
                section("BOTH SIDES", cx).child(field(&self.search, "Search").w(px(380.)).leading(glyph(">")).trailing(keys("search-key"))),
            )
            .child(section("CLEAR BUTTON", cx).child(field(&self.clear, "Document").trailing(close)))
            .child(section("PASSWORD, REVEAL", cx).child(field(&self.password, "Password").reveal()))
            .child(
                section("TALLER, SIDES FOLLOW", cx)
                    .child(field(&self.tall, "Search").w(px(380.)).h(px(44.)).leading(glyph(">")).trailing(keys("tall-key"))),
            )
            .child(section("PREFIX, DENSE", cx).child(field(&self.axis, "X").w(px(110.)).dense().prefix("X")))
            .child(section("DISABLED", cx).child(field(&self.off, "Document").leading(glyph("/")).trailing(keys("off-key")).disabled(true)))
    }
}
