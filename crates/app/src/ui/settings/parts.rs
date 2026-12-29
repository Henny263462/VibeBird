use vibebird_speech::say;
use super::Settings;
use crate::theme::Colors;
use crate::ui::widgets::{quiet_button, switch};
use gpui::{AnyElement, Context, Div, Entity, FontWeight, SharedString, div, prelude::*, px};
use gpui_component::input::{Input, InputState};
use vibebird_link::Change;

pub fn line(title: impl Into<SharedString>, about: impl Into<SharedString>, control: impl IntoElement, c: &Colors) -> Div {
    let about = about.into();
    div()
        .flex()
        .items_center()
        .gap(px(30.))
        .min_h(px(62.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(div().font_weight(FontWeight::MEDIUM).child(title.into()))
                .when(!about.is_empty(), |text| text.child(div().text_size(px(12.5)).line_height(px(17.)).text_color(c.mid).child(about))),
        )
        .child(control)
}

pub fn title(text: &'static str, c: &Colors) -> AnyElement {
    div().mt(px(18.)).text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD).text_color(c.low).child(text).into_any_element()
}

impl Settings {
    pub(super) fn toggle(
        &self,
        (label, about): (&'static str, &'static str),
        on: bool,
        change: impl Fn(bool) -> Change + 'static,
        c: &Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        let button = switch(label, on, c).on_click(cx.listener(move |settings, _, window, cx| settings.apply(change(!on), window, cx)));
        line(label, about, button, c)
    }

    pub(super) fn entry(
        &self,
        (label, about): (&'static str, &'static str),
        state: &Entity<InputState>,
        change: impl Fn(&str) -> Option<Change> + 'static,
        c: &Colors,
        cx: &mut Context<Self>,
    ) -> Div {
        let read = state.clone();
        let save = cx.listener(move |settings: &mut Self, _: &gpui::ClickEvent, window, cx| {
            let text = read.read(cx).value().trim().to_string();
            match change(&text) {
                Some(change) => settings.apply(change, window, cx),
                None => settings.complain(say("Dieser Wert passt hier nicht."), cx),
            }
        });
        let control = div().flex().flex_none().gap(px(8.)).child(boxed(state, 190., c)).child(
            quiet_button(SharedString::from(format!("save-{label}")), say("Speichern"), c).h(px(36.)).px(px(13.)).text_size(px(13.)).on_click(save),
        );
        line(label, about, control, c)
    }
}

pub fn boxed(state: &Entity<InputState>, width: f32, c: &Colors) -> Div {
    div()
        .w(px(width))
        .h(px(36.))
        .px(px(4.))
        .flex()
        .items_center()
        .rounded(px(9.))
        .border_1()
        .border_color(c.track)
        .child(Input::new(state).appearance(false).bordered(false).focus_bordered(false))
}
