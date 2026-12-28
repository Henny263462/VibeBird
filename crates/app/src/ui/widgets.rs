use crate::theme::{Colors, colors};
use gpui::{App, Div, ElementId, Entity, FontWeight, Hsla, SharedString, Stateful, Svg, div, prelude::*, px, svg};
use gpui_component::input::{Input, InputState};

pub fn icon(name: &str, size: f32, color: impl Into<Hsla>) -> Svg {
    svg().path(SharedString::from(format!("icons/{name}.svg"))).size(px(size)).flex_none().text_color(color)
}

pub fn logo(size: f32, cx: &App) -> Svg {
    icon("logo", size, colors(cx).main)
}

pub fn dot(on: bool, c: &Colors) -> Div {
    div().size(px(8.)).rounded_full().flex_none().bg(if on { c.ok } else { c.track })
}

pub fn main_button(id: impl Into<ElementId>, label: impl Into<SharedString>, c: &Colors) -> Stateful<Div> {
    let hover = c.main_hover;
    plate(id, label).bg(c.main).text_color(gpui::white()).hover(move |style| style.bg(hover))
}

pub fn quiet_button(id: impl Into<ElementId>, label: impl Into<SharedString>, c: &Colors) -> Stateful<Div> {
    let hover = c.hover;
    plate(id, label).bg(c.panel).border_1().border_color(c.line).text_color(c.text).hover(move |style| style.bg(hover))
}

fn plate(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Stateful<Div> {
    div()
        .id(id)
        .h(px(42.))
        .px(px(18.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(10.))
        .text_size(px(14.))
        .font_weight(FontWeight::SEMIBOLD)
        .cursor_pointer()
        .child(label.into())
}

pub fn small_icon(id: impl Into<ElementId>, name: &str, c: &Colors) -> Stateful<Div> {
    let hover = c.hover;
    div()
        .id(id)
        .size(px(30.))
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(px(8.))
        .cursor_pointer()
        .hover(move |style| style.bg(hover))
        .child(icon(name, 16., c.mid))
}

pub fn link(id: impl Into<ElementId>, label: impl Into<SharedString>, c: &Colors) -> Stateful<Div> {
    let hover = c.text;
    div().id(id).text_size(px(13.)).text_color(c.mid).cursor_pointer().hover(move |style| style.text_color(hover)).child(label.into())
}

pub fn switch(id: impl Into<ElementId>, on: bool, c: &Colors) -> Stateful<Div> {
    div()
        .id(id)
        .w(px(38.))
        .h(px(22.))
        .flex_none()
        .rounded_full()
        .bg(if on { c.main } else { c.track })
        .p(px(3.))
        .cursor_pointer()
        .child(div().size(px(16.)).rounded_full().bg(gpui::white()).when(on, |knob| knob.ml(px(16.))))
}

pub fn check(id: impl Into<ElementId>, on: bool, label: impl Into<SharedString>, c: &Colors) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(9.))
        .cursor_pointer()
        .text_size(px(13.))
        .text_color(c.mid)
        .child(
            div()
                .size(px(18.))
                .rounded(px(5.))
                .border_1()
                .border_color(if on { c.main } else { c.track })
                .flex()
                .items_center()
                .justify_center()
                .when(on, |mark| mark.bg(c.main).child(icon("check", 13., gpui::white()))),
        )
        .child(label.into())
}

pub fn field(label: impl Into<SharedString>, state: &Entity<InputState>, c: &Colors) -> Div {
    div().flex().flex_col().gap(px(7.)).child(div().text_size(px(13.)).font_weight(FontWeight::MEDIUM).text_color(c.text).child(label.into())).child(
        div()
            .h(px(44.))
            .px(px(6.))
            .flex()
            .items_center()
            .rounded(px(10.))
            .border_1()
            .border_color(c.track)
            .bg(c.panel)
            .child(Input::new(state).appearance(false).bordered(false).focus_bordered(false)),
    )
}

pub fn problem(text: impl Into<SharedString>, c: &Colors) -> Div {
    div().text_size(px(13.)).text_color(c.danger).child(text.into())
}

pub fn choices(c: &Colors) -> Div {
    div().flex().flex_none().p(px(3.)).rounded(px(10.)).bg(c.hover)
}

pub fn choice(label: impl Into<SharedString>, on: bool, c: &Colors) -> Stateful<Div> {
    let label = label.into();
    div()
        .id(label.clone())
        .h(px(30.))
        .px(px(13.))
        .flex()
        .flex_none()
        .items_center()
        .rounded(px(7.))
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(if on { c.text } else { c.mid })
        .when(on, |button| button.bg(c.panel).shadow_sm())
        .cursor_pointer()
        .child(label)
}
