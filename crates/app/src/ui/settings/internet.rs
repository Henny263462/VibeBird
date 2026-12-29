use vibebird_speech::say;
use super::Settings;
use super::parts::{line, title};
use crate::account::exit_label;
use crate::theme::Colors;
use crate::ui::widgets::{link, switch};
use gpui::{AnyElement, Context, SharedString, div, prelude::*, px};

impl Settings {
    pub(super) fn internet(&self, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let exits = self.hub.read(cx).exits.clone();
        let direct = exits.iter().all(|exit| !exit.selected);
        let rows = exits.into_iter().map(|exit| {
            let about = say("Dein ganzer Internetverkehr läuft über dieses Gerät.");
            (Some(exit.id.clone()), exit_label(&exit.id).to_string(), about, exit.selected)
        });
        let rows = std::iter::once((None, say("Direkt").to_string(), say("Ganz normal, ohne Umweg."), direct)).chain(rows);
        let ways = rows.map(|(id, label, about, on)| {
            let button = radio(SharedString::from(format!("way-{label}")), on, c);
            line(label, about, button, c).id(SharedString::from(id.clone().unwrap_or_default())).cursor_pointer().on_click(cx.listener(
                move |settings, _, _, cx| {
                    let id = id.clone();
                    settings.hub.update(cx, |hub, cx| hub.choose_exit(id, cx));
                },
            ))
        });
        let ways: Vec<_> = ways.collect();
        let networks: Vec<_> = self.networks.iter().filter(|network| !network.is_exit()).cloned().collect();
        let all: Vec<String> = networks.iter().map(|network| network.id.clone()).collect();
        let empty = networks.is_empty();
        let both = [(say("Alle an"), true), (say("Alle aus"), false)].map(|(label, on)| {
            let ids = all.clone();
            link(label, label, c).on_click(cx.listener(move |settings, _, window, cx| settings.choose(ids.clone(), on, window, cx)))
        });
        let rows: Vec<_> = networks
            .into_iter()
            .map(|network| {
                let (id, on) = (network.id.clone(), network.selected);
                let about = if network.domains.is_empty() { network.range } else { network.domains.join(", ") };
                let button = switch(SharedString::from(format!("net-{id}")), on, c)
                    .on_click(cx.listener(move |settings, _, window, cx| settings.choose(vec![id.clone()], !on, window, cx)));
                line(network.id, about, button, c)
            })
            .collect();
        div()
            .child(title(say("Internet über (Exit-Node)"), c))
            .children(ways)
            .child(title(say("Netzwerke hinter deinen Geräten"), c))
            .when(empty, |page| page.child(div().py(px(14.)).text_color(c.mid).child(say("Dein NetBird bietet keine weiteren Netzwerke an."))))
            .children(rows)
            .when(!empty, |page| page.child(div().pt(px(8.)).flex().gap(px(18.)).children(both)))
            .into_any_element()
    }

    fn choose(&mut self, ids: Vec<String>, on: bool, window: &mut gpui::Window, cx: &mut Context<Self>) {
        for network in self.networks.iter_mut().filter(|network| ids.contains(&network.id)) {
            network.selected = on;
        }
        self.run(move |net| async move { net.choose(ids, on).await }, false, false, window, cx);
    }
}

fn radio(id: SharedString, on: bool, c: &Colors) -> impl IntoElement + use<> {
    div()
        .id(id)
        .size(px(20.))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded_full()
        .border_2()
        .border_color(if on { c.main } else { c.track })
        .when(on, |ring| ring.child(div().size(px(10.)).rounded_full().bg(c.main)))
}
