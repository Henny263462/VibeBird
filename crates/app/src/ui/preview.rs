use super::devices::{Devices, Kind, Open};
use super::widgets::{dot, icon, switch};
use crate::device::Item;
use crate::reach::Reach;
use crate::theme::{Colors, colors};
use gpui::{AnyElement, Context, Div, FontWeight, div, linear_color_stop, linear_gradient, prelude::*, px, rgb};

impl Devices {
    pub(super) fn preview(&self, cx: &mut Context<Self>) -> AnyElement {
        let c = colors(cx);
        div()
            .w(px(372.))
            .flex_none()
            .h_full()
            .px(px(26.))
            .pt(px(10.))
            .pb(px(22.))
            .flex()
            .flex_col()
            .children(self.current(cx).map(|item| self.about(item, cx)))
            .child(div().flex_1())
            .child(self.own(&c, cx))
            .into_any_element()
    }

    fn about(&self, item: Item, cx: &mut Context<Self>) -> Div {
        let c = colors(cx);
        let usable = item.online && !item.target.is_phone();
        div()
            .flex()
            .flex_col()
            .child(picture(&item, &c))
            .child(
                div()
                    .mt(px(20.))
                    .text_size(px(23.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .line_height(px(28.))
                    .truncate()
                    .child(item.target.name.clone()),
            )
            .child(
                div()
                    .mt(px(5.))
                    .mb(px(18.))
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .text_size(px(13.5))
                    .text_color(c.mid)
                    .child(dot(item.online, &c))
                    .child(item.way())
                    .child(div().flex_1())
                    .when(item.linked, |line| line.child(div().text_color(c.ok).child(item.state()))),
            )
            .when(item.target.is_phone(), |about| {
                about.child(div().text_size(px(13.5)).text_color(c.mid).child("Handys lassen sich von außen nicht öffnen."))
            })
            .when(!item.target.is_phone(), |about| {
                about.child(
                    div()
                        .flex()
                        .gap(px(8.))
                        .child(self.action(&item, Kind::Terminal, "term", "Konsole", true, usable, cx))
                        .child(self.action(&item, Kind::Files, "folder", "Dateien", false, usable, cx))
                        .child(soon(&c)),
                )
            })
    }

    #[allow(clippy::too_many_arguments)]
    fn action(&self, item: &Item, kind: Kind, name: &str, label: &'static str, main: bool, usable: bool, cx: &mut Context<Self>) -> AnyElement {
        let c = colors(cx);
        let target = item.target.clone();
        let hover = if main { c.main_hover } else { c.hover };
        tile(name, label, if main { gpui::white().into() } else { c.mid })
            .id(label)
            .bg(if main { c.main } else { c.panel })
            .border_color(if main { c.main } else { c.line })
            .text_color(if main { gpui::white().into() } else { c.text })
            .when(!usable, |tile| tile.opacity(0.45))
            .when(usable, |tile| {
                tile.cursor_pointer()
                    .hover(move |style| style.bg(hover))
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(Open(target.clone(), kind))))
            })
            .into_any_element()
    }

    fn own(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let hub = self.hub.read(cx);
        let on = hub.saved.reachable;
        let text = match (&hub.reach.problem, on) {
            (Some(problem), true) => problem.clone(),
            (_, true) => "Für deine Geräte erreichbar".into(),
            _ => "Für andere nicht erreichbar".into(),
        };
        div()
            .flex()
            .items_center()
            .gap(px(13.))
            .px(px(15.))
            .py(px(12.))
            .rounded(px(12.))
            .bg(c.panel)
            .border_1()
            .border_color(c.line)
            .child(icon("mon", 20., c.mid))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(div().font_weight(FontWeight::MEDIUM).child("Dieses Gerät"))
                    .child(div().text_size(px(12.5)).text_color(c.mid).child(text)),
            )
            .child(
                switch("reach", on, c)
                    .on_click(cx.listener(move |devices, _, _, cx| devices.hub.update(cx, |hub, cx| Reach::switch(hub, !on, cx)))),
            )
    }
}

fn tile(name: &str, label: &'static str, color: gpui::Rgba) -> Div {
    div()
        .flex_1()
        .h(px(74.))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(7.))
        .rounded(px(11.))
        .border_1()
        .text_size(px(13.))
        .font_weight(FontWeight::MEDIUM)
        .child(icon(name, 20., color))
        .child(label)
}

fn soon(c: &Colors) -> Div {
    div()
        .flex_1()
        .h(px(74.))
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap(px(4.))
        .rounded(px(11.))
        .border_1()
        .border_dashed()
        .border_color(c.line)
        .text_size(px(13.))
        .text_color(c.low)
        .child(icon("mon", 20., c.low))
        .child(div().text_center().line_height(px(15.)).child("Bildschirm").child(div().text_size(px(11.)).child("kommt noch")))
}

fn picture(item: &Item, c: &Colors) -> Div {
    let (from, to) = match (item.online, item.target.vibebird) {
        (false, _) => (c.hover, c.panel),
        (_, true) => (rgb(0x3d6fb8), rgb(0x27365c)),
        _ => (rgb(0x2f6f62), rgb(0x183a45)),
    };
    let color = if item.online { gpui::white().opacity(0.9) } else { c.low.into() };
    div()
        .w_full()
        .h(px(180.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(12.))
        .border_1()
        .border_color(c.line)
        .bg(linear_gradient(155., linear_color_stop(from, 0.), linear_color_stop(to, 1.)))
        .child(icon(item.target.icon(), 64., color))
}
