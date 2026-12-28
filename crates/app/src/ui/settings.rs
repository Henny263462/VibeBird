use super::widgets::{quiet_button, switch};
use crate::hub::{Hub, hub};
use crate::reach::Reach;
use crate::saved::Look;
use crate::system;
use crate::theme::{self, Colors, colors};
use gpui::{AnyElement, Context, Div, Entity, FontWeight, SharedString, Subscription, Window, div, prelude::*, px};

pub struct Settings {
    hub: Entity<Hub>,
    autostart: bool,
    _watch: Subscription,
}

impl Settings {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let hub = hub(cx);
        let watch = cx.observe(&hub, |_, _, cx| cx.notify());
        Self { hub, autostart: system::starts_with_windows(), _watch: watch }
    }

    fn looks(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let now = self.hub.read(cx).saved.look;
        let looks = [(Look::System, "System"), (Look::Dark, "Dunkel"), (Look::Light, "Hell")];
        div().flex().flex_none().p(px(3.)).rounded(px(10.)).bg(c.hover).children(looks.map(|(look, label)| {
            let on = look == now;
            div()
                .id(label)
                .h(px(30.))
                .px(px(13.))
                .flex()
                .items_center()
                .rounded(px(7.))
                .text_size(px(13.))
                .font_weight(FontWeight::MEDIUM)
                .text_color(if on { c.text } else { c.mid })
                .when(on, |button| button.bg(c.panel).shadow_sm())
                .cursor_pointer()
                .child(label)
                .on_click(cx.listener(move |settings, _, window, cx| {
                    settings.hub.update(cx, |hub, _| {
                        hub.saved.look = look;
                        hub.saved.store();
                    });
                    theme::apply(look, window, cx);
                    cx.notify();
                }))
        }))
    }
}

fn line(title: &'static str, about: impl Into<SharedString>, control: impl IntoElement, c: &Colors) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(30.))
        .min_h(px(66.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(div().font_weight(FontWeight::MEDIUM).child(title))
                .child(div().text_size(px(12.5)).text_color(c.mid).child(about.into())),
        )
        .child(control)
}

fn title(text: &'static str, c: &Colors) -> AnyElement {
    div().mt(px(14.)).text_size(px(12.5)).font_weight(FontWeight::SEMIBOLD).text_color(c.low).child(text).into_any_element()
}

impl Render for Settings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        let hub = self.hub.read(cx);
        let (reachable, server, address) = (hub.saved.reachable, hub.saved.server.clone(), hub.own_address.clone());
        let autostart = self.autostart;
        div()
            .id("settings-page")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(28.))
            .py(px(10.))
            .child(title("Aussehen", &c))
            .child(line("Farben", "Wie Windows, immer dunkel oder immer hell.", self.looks(&c, cx), &c))
            .child(title("Dieses Gerät", &c))
            .child(line(
                "Für deine Geräte erreichbar",
                "Geräte in deinem NetBird dürfen hier Konsole und Dateien öffnen, ohne dass du zustimmst.",
                switch("reachable", reachable, &c)
                    .on_click(cx.listener(move |settings, _, _, cx| settings.hub.update(cx, |hub, cx| Reach::switch(hub, !reachable, cx)))),
                &c,
            ))
            .child(line(
                "Mit Windows starten",
                "VibeBird startet unsichtbar und wartet unten rechts neben der Uhr.",
                switch("autostart", autostart, &c).on_click(cx.listener(move |settings, _, _, cx| {
                    system::start_with_windows(!autostart);
                    settings.autostart = system::starts_with_windows();
                    cx.notify();
                })),
                &c,
            ))
            .child(title("NetBird", &c))
            .child(line(
                "Angemeldet",
                format!("{} · {address}", server.trim_start_matches("https://")),
                quiet_button("sign-out", "Abmelden", &c)
                    .h(px(36.))
                    .on_click(cx.listener(|settings, _, _, cx| settings.hub.update(cx, |hub, cx| hub.sign_out(cx)))),
                &c,
            ))
            .child(title("Über", &c))
            .child(line("VibeBird", concat!("Version ", env!("CARGO_PKG_VERSION")), div(), &c))
    }
}
