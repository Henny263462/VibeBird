use vibebird_speech::{fill, say};
use super::widgets::{field, link, logo, main_button, problem, quiet_button};
use crate::hub::{Hub, Phase, hub};
use crate::theme::colors;
use gpui::{AnyElement, ClipboardItem, Context, Entity, FontWeight, Subscription, Window, div, prelude::*, px};
use gpui_component::input::{InputEvent, InputState};

pub struct Login {
    hub: Entity<Hub>,
    server: Entity<InputState>,
    key: Entity<InputState>,
    with_key: bool,
    _watch: Vec<Subscription>,
}

impl Login {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let hub = hub(cx);
        let saved = hub.read(cx).server.trim_start_matches("https://").to_string();
        let server = cx.new(|cx| InputState::new(window, cx).placeholder("netbird.example.com").default_value(saved));
        let key = cx.new(|cx| InputState::new(window, cx).placeholder("XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX"));
        let watch = vec![cx.observe_in(&hub, window, Self::follow), cx.subscribe(&server, Self::typed), cx.subscribe(&key, Self::typed)];
        Self { hub, server, key, with_key: false, _watch: watch }
    }

    fn follow(&mut self, hub: Entity<Hub>, window: &mut Window, cx: &mut Context<Self>) {
        let known = hub.read(cx).server.trim_start_matches("https://").to_string();
        if self.server.read(cx).value().is_empty() && !known.is_empty() && !known.contains("netbird.io") {
            self.server.update(cx, |input, cx| input.set_value(known, window, cx));
        }
        cx.notify();
    }

    fn typed(&mut self, _: Entity<InputState>, event: &InputEvent, cx: &mut Context<Self>) {
        if matches!(event, InputEvent::PressEnter { .. }) {
            self.go(cx);
        }
    }

    fn go(&mut self, cx: &mut Context<Self>) {
        let (server, key) = (self.server.read(cx).value(), self.key.read(cx).value());
        if server.trim().is_empty() || (self.with_key && key.trim().is_empty()) {
            return;
        }
        let key = if self.with_key { key } else { Default::default() };
        self.hub.update(cx, |hub, cx| hub.sign_in(&server, &key, cx));
    }

    fn form(&self, cx: &mut Context<Self>) -> AnyElement {
        let c = colors(cx);
        let with_key = self.with_key;
        div()
            .w(px(340.))
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(field(say("NetBird-Server"), &self.server, &c))
            .when(with_key, |form| form.child(field(say("Setup-Schlüssel"), &self.key, &c)))
            .children(self.hub.read(cx).problem.clone().map(|text| problem(text, &c)))
            .child(
                main_button("go", if with_key { say("Anmelden") } else { say("Im Browser anmelden") }, &c)
                    .on_click(cx.listener(|login, _, _, cx| login.go(cx))),
            )
            .child(div().flex().justify_center().pt(px(4.)).child(
                link("other", if with_key { say("Lieber im Browser anmelden") } else { say("Stattdessen einen Setup-Schlüssel eingeben") }, &c).on_click(
                    cx.listener(|login, _, _, cx| {
                        login.with_key = !login.with_key;
                        cx.notify();
                    }),
                ),
            ))
            .into_any_element()
    }

    fn browser(&self, code: String, address: String, cx: &mut Context<Self>) -> AnyElement {
        let c = colors(cx);
        let copied = address.clone();
        div()
            .w(px(340.))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(16.))
            .child(div().text_color(c.mid).child(say("Bestätige diesen Code im Browser:")))
            .child(
                div()
                    .w_full()
                    .py(px(14.))
                    .rounded(px(12.))
                    .bg(c.panel)
                    .border_1()
                    .border_color(c.line)
                    .text_center()
                    .text_size(px(26.))
                    .font_family(crate::theme::MONO)
                    .child(code),
            )
            .child(div().flex().gap(px(8.)).child(quiet_button("again", say("Browser öffnen"), &c).on_click(move |_, _, cx| cx.open_url(&address))).child(
                quiet_button("copy", say("Link kopieren"), &c).on_click(move |_, _, cx| cx.write_to_clipboard(ClipboardItem::new_string(copied.clone()))),
            ))
            .child(self.cancel(cx))
            .into_any_element()
    }

    fn cancel(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let c = colors(cx);
        link("cancel", say("Abbrechen"), &c).on_click(cx.listener(|login, _, _, cx| login.hub.update(cx, |hub, cx| hub.cancel(cx))))
    }

    fn off(&self, cx: &mut Context<Self>) -> AnyElement {
        let c = colors(cx);
        let returns = self.hub.read(cx).returns_in();
        div()
            .w(px(340.))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(18.))
            .child(div().text_color(c.mid).child(say("Dieses Gerät ist gerade von NetBird getrennt.")))
            .children(self.hub.read(cx).problem.clone().map(|text| problem(text, &c).text_center()))
            .children(returns.map(|left| {
                let text = fill("Gerade hat jemand auf diesen PC zugegriffen, deshalb verbindet er sich in {} s wieder.", &[&left]);
                div().text_center().text_size(px(13.)).text_color(c.accent).child(text)
            }))
            .child(
                main_button("up", say("Verbinden"), &c)
                    .w_full()
                    .on_click(cx.listener(|login, _, _, cx| login.hub.update(cx, |hub, cx| hub.power(true, cx)))),
            )
            .when(returns.is_some(), |page| {
                let stay = cx.listener(|login, _, _, cx| login.hub.update(cx, |hub, cx| hub.stay_off(cx)));
                page.child(link("stay-off", say("Getrennt bleiben"), &c).on_click(stay))
            })
            .into_any_element()
    }

    fn missing(&self, cx: &mut Context<Self>) -> AnyElement {
        let c = colors(cx);
        div()
            .w(px(380.))
            .text_center()
            .text_color(c.mid)
            .child(say("Der NetBird-Dienst läuft noch nicht. Falls das Setup gerade arbeitet, warte einen Moment. Sonst starte es noch einmal, es richtet ihn ein."))
            .into_any_element()
    }

    fn waiting(&self, text: &'static str, cx: &mut Context<Self>) -> AnyElement {
        let c = colors(cx);
        div().flex().flex_col().items_center().gap(px(16.)).child(div().text_color(c.mid).child(text)).into_any_element()
    }
}

impl Render for Login {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let c = colors(cx);
        let phase = self.hub.read(cx).phase.clone();
        let first = matches!(phase, Phase::SignedOut);
        let content = match phase {
            Phase::Browser(login) => self.browser(login.code, login.link, cx),
            Phase::Asking => self.waiting(say("Der Server wird gefragt …"), cx),
            Phase::Starting => self.waiting(say("Verbinde mit deinem NetBird …"), cx),
            Phase::Off => self.off(cx),
            Phase::Missing => self.missing(cx),
            _ => self.form(cx),
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .pb(px(40.))
            .child(logo(58., cx))
            .child(div().mt(px(22.)).text_size(px(25.)).font_weight(FontWeight::SEMIBOLD).child(say("Willkommen bei VibeBird")))
            .child(
                div()
                    .mt(px(6.))
                    .mb(px(26.))
                    .text_color(c.mid)
                    .when(first, |line| line.child(say("Melde dich mit deinem NetBird an, dann siehst du alle deine Geräte."))),
            )
            .child(content)
    }
}
