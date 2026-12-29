use vibebird_speech::{fill, say};
use super::Console;
use crate::hub::hub;
use crate::theme::Colors;
use crate::ui::devices::{Kind, Open};
use crate::ui::widgets::{dot, icon};
use gpui::{Context, Div, Stateful, div, prelude::*, px};
use std::time::Duration;

impl Console {
    pub(super) fn foot(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let latency = hub(cx).read(cx).items.iter().find(|item| item.target.address == self.target.address).map(|item| item.state());
        let live = self.is_live();
        let text = match (live, self.target.vibebird) {
            (false, _) => say("Getrennt. Eingabetaste verbindet neu.").into(),
            (_, true) => say("Verbunden").into(),
            _ => fill("Verbunden als {}", &[&self.user]),
        };
        let button = |id: &'static str, symbol: &str, label: &'static str| -> Stateful<Div> {
            let hover = c.text;
            div()
                .id(id)
                .flex()
                .flex_none()
                .items_center()
                .gap(px(7.))
                .cursor_pointer()
                .hover(move |style| style.text_color(hover))
                .child(icon(symbol, 14., c.mid))
                .child(label)
        };
        div()
            .h(px(34.))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(18.))
            .px(px(20.))
            .bg(c.bg)
            .border_t_1()
            .border_color(c.line)
            .text_size(px(12.5))
            .text_color(c.mid)
            .child(div().flex().flex_none().items_center().gap(px(7.)).child(dot(live, c)).child(text))
            .children(latency.filter(|text| live && text.ends_with("ms")).map(|text| div().flex_none().child(text)))
            .child(div().flex_1().min_w_0().truncate().text_color(c.low).children(self.title.clone()))
            .child(button("find", "search", say("Suchen")).on_click(cx.listener(|console, _, window, cx| console.look_for(window, cx))))
            .child(button("style", "palette", say("Aussehen")).on_click(cx.listener(|console, _, _, cx| {
                let just_closed = console.styled.is_some_and(|closed| closed.elapsed() < Duration::from_millis(300));
                console.styling = !console.styling && !just_closed;
                cx.notify();
            })))
            .child(
                button("files-here", "folder", say("Dateien"))
                    .on_click(cx.listener(|console, _, _, cx| cx.emit(Open(console.target.clone(), Kind::Files)))),
            )
    }

    pub(super) fn latest(&self, c: &Colors, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        let hover = c.hover;
        (self.screen.term.grid().display_offset() > 0 && !self.styling).then(|| {
            div()
                .id("latest")
                .absolute()
                .bottom(px(14.))
                .right(px(26.))
                .h(px(32.))
                .px(px(12.))
                .flex()
                .items_center()
                .gap(px(7.))
                .occlude()
                .rounded_full()
                .bg(c.panel)
                .border_1()
                .border_color(c.track)
                .shadow_lg()
                .text_size(px(12.5))
                .cursor_pointer()
                .hover(move |style| style.bg(hover))
                .child(icon("down", 14., c.mid))
                .child(say("Nach unten"))
                .on_click(cx.listener(|console, _, _, cx| {
                    console.screen.go_bottom();
                    cx.notify();
                }))
        })
    }
}
