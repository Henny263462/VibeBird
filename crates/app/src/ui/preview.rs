use vibebird_speech::say;
use super::devices::{Devices, Kind, Open};
use super::widgets::{dot, icon, quiet_button, switch};
use crate::account::exit_label;
use crate::device::Item;
use crate::reach::Reach;
use crate::send::strip;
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
            .children(self.ways(&c, cx))
            .child(self.own(&c, cx))
            .into_any_element()
    }

    fn about(&self, item: Item, cx: &mut Context<Self>) -> Div {
        let c = colors(cx);
        let usable = item.online && !item.target.is_phone();
        let desktop = item.target.desktop;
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
            .when(item.target.is_phone() && !item.target.picks_up(), |about| {
                about.child(div().text_size(px(13.5)).text_color(c.mid).child(say("Handys lassen sich von außen nicht öffnen.")))
            })
            .when(!item.target.is_phone(), |about| {
                about.child(
                    div()
                        .flex()
                        .gap(px(8.))
                        .when(desktop, |row| row.child(self.action(&item, Kind::Screen, "mon", say("Bildschirm"), true, usable, cx)))
                        .child(self.action(&item, Kind::Terminal, "term", say("Konsole"), !desktop, usable, cx))
                        .child(self.action(&item, Kind::Files, "folder", say("Dateien"), false, usable, cx)),
                )
            })
            .when(item.target.vibebird || item.target.picks_up(), |about| {
                let target = item.target.clone();
                let button = quiet_button("send-here", say("Senden"), &c).mt(px(8.)).when(!item.takes_post(), |button| button.opacity(0.45));
                about.child(button.when(item.takes_post(), |button| {
                    button.on_click(move |_, _, cx| crate::windows::send(Some(target.clone()), None, cx))
                }))
            })
            .children(self.hub.read(cx).post.sendings.iter().filter(|sending| sending.address == item.target.address).map(|one| strip(one, &c)))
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

    fn ways(&self, c: &Colors, cx: &mut Context<Self>) -> Option<Div> {
        let exits = self.hub.read(cx).exits.clone();
        if exits.is_empty() {
            return None;
        }
        let direct = exits.iter().all(|exit| !exit.selected);
        let ways = std::iter::once((None, say("Direkt").to_string(), direct))
            .chain(exits.into_iter().map(|exit| (Some(exit.id.clone()), exit_label(&exit.id).to_string(), exit.selected)));
        let chips = ways.map(|(id, label, on)| {
            let hover = c.hover;
            div()
                .id(gpui::SharedString::from(format!("way-{label}")))
                .h(px(32.))
                .px(px(12.))
                .flex()
                .flex_grow(1.)
                .items_center()
                .justify_center()
                .rounded(px(8.))
                .text_size(px(13.))
                .font_weight(FontWeight::MEDIUM)
                .cursor_pointer()
                .text_color(if on { gpui::white().into() } else { c.mid })
                .map(|chip| if on { chip.bg(c.main) } else { chip.bg(c.hover).hover(move |style| style.bg(hover)) })
                .child(label)
                .on_click(cx.listener(move |devices, _, _, cx| {
                    let id = id.clone();
                    devices.hub.update(cx, |hub, cx| hub.choose_exit(id, cx));
                }))
        });
        let chips: Vec<_> = chips.collect();
        Some(
            div()
                .mb(px(10.))
                .px(px(15.))
                .py(px(12.))
                .rounded(px(12.))
                .bg(c.panel)
                .border_1()
                .border_color(c.line)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(13.))
                        .child(icon("globe", 20., c.mid))
                        .child(div().font_weight(FontWeight::MEDIUM).child(say("Internet über"))),
                )
                .child(div().mt(px(10.)).flex().flex_wrap().gap(px(6.)).children(chips)),
        )
    }

    fn own(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let hub = self.hub.read(cx);
        let on = hub.saved.reachable;
        let text = match (&hub.reach.problem, on) {
            (Some(problem), true) => problem.clone(),
            (_, true) => say("Für deine Geräte erreichbar").into(),
            _ => say("Für andere nicht erreichbar").into(),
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
                    .child(div().font_weight(FontWeight::MEDIUM).child(say("Dieses Gerät")))
                    .child(div().text_size(px(12.5)).text_color(c.mid).child(text)),
            )
            .child(
                switch("reach", on, c).on_click(cx.listener(move |devices, _, _, cx| devices.hub.update(cx, |hub, cx| Reach::switch(hub, !on, cx)))),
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
