use super::Settings;
use super::parts::{line, title};
use crate::hub::Phase;
use crate::reach::Reach;
use crate::saved::Look;
use crate::system;
use crate::theme::{self, Colors, colors};
use crate::ui::widgets::{choice, choices, problem, quiet_button, switch};
use gpui::{AnyElement, Context, Div, div, prelude::*, px};
use vibebird_link::Change;

impl Settings {
    pub(super) fn general(&self, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let hub = self.hub.read(cx);
        let (reachable, stay, ready) = (hub.saved.reachable, !hub.saved.drop_on_quit, hub.phase == Phase::Ready);
        let (stage, trouble) = (system::has_stage(), hub.reach.problem.clone());
        let account = format!("{} · {} · {}", hub.own_name, hub.own_address, hub.server.trim_start_matches("https://"));
        let (autostart, updates, fresh) = (self.autostart, !hub.saved.manual_updates, hub.saved.fresh);
        div()
            .child(title("VibeBird", c))
            .child(line("Farben", "Wie Windows, immer dunkel oder immer hell.", self.looks(c, cx), c))
            .child(line(
                "Neues Design (Vorschau)",
                "Eine aufgeräumte Startseite, und NetBird lässt sich oben rechts trennen und verbinden.",
                switch("fresh", fresh, c).on_click(cx.listener(move |settings, _, _, cx| {
                    settings.hub.update(cx, |hub, cx| {
                        hub.saved.fresh = !fresh;
                        hub.saved.store();
                        cx.notify();
                    });
                })),
                c,
            ))
            .child(line(
                "Für deine Geräte erreichbar",
                "Geräte in deinem NetBird dürfen hier Bildschirm, Konsole und Dateien öffnen, ohne dass du zustimmst.",
                switch("reachable", reachable, c)
                    .on_click(cx.listener(move |settings, _, _, cx| settings.hub.update(cx, |hub, cx| Reach::switch(hub, !reachable, cx)))),
                c,
            ))
            .when(reachable, |page| {
                page.child(line(
                    "Admin-Abfragen und Sperrbildschirm",
                    "Auch das lässt sich aus der Ferne sehen und bedienen, sogar bevor sich hier jemand anmeldet. Windows fragt einmal nach.",
                    switch("stage", stage, c)
                        .on_click(cx.listener(move |settings, _, _, cx| settings.hub.update(cx, |hub, cx| Reach::stage(hub, !stage, cx)))),
                    c,
                ))
            })
            .children(trouble.map(|text| problem(text, c)))
            .child(line(
                "Mit Windows starten",
                "VibeBird startet unsichtbar und wartet unten rechts neben der Uhr.",
                switch("autostart", autostart, c).on_click(cx.listener(move |settings, _, _, cx| {
                    system::start_with_windows(!autostart);
                    settings.autostart = system::starts_with_windows();
                    cx.notify();
                })),
                c,
            ))
            .child(line(
                "Von allein aktualisieren",
                "Neue Versionen kommen von selbst, wenn kein Fenster offen ist und niemand zugreift.",
                switch("updates", updates, c).on_click(cx.listener(move |settings, _, _, cx| {
                    settings.hub.update(cx, |hub, cx| {
                        hub.saved.manual_updates = updates;
                        hub.saved.store();
                        cx.notify();
                    });
                })),
                c,
            ))
            .child(title("NetBird", c))
            .child(line(
                "Verbunden",
                "Alle Programme auf diesem PC erreichen deine Geräte, nicht nur VibeBird.",
                switch("power", ready, c).on_click(cx.listener(move |settings, _, _, cx| settings.hub.update(cx, |hub, cx| hub.power(!ready, cx)))),
                c,
            ))
            .children(self.config.as_ref().map(|config| {
                let auto = !config.manual_start;
                let about = ("Von allein verbinden", "Sobald der PC an ist, auch bevor sich jemand anmeldet.");
                self.toggle(about, auto, |on| Change { manual_start: Some(!on), ..Default::default() }, c, cx)
            }))
            .child(line(
                "Nach dem Beenden verbunden bleiben",
                "Aus: Beendest du VibeBird, trennt sich auch NetBird.",
                switch("stay", stay, c).on_click(cx.listener(move |settings, _, _, cx| {
                    settings.hub.update(cx, |hub, _| {
                        hub.saved.drop_on_quit = stay;
                        hub.saved.store();
                    });
                    cx.notify();
                })),
                c,
            ))
            .children(self.config.as_ref().map(|config| {
                let about = ("Benachrichtigungen", "Meldet sich, wenn die Verbindung abbricht oder die Anmeldung abläuft.");
                self.toggle(about, !config.silent, |on| Change { silent: Some(!on), ..Default::default() }, c, cx)
            }))
            .when(ready, |page| page.child(line("Angemeldet", account, self.leave(cx), c)))
            .into_any_element()
    }

    fn looks(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let now = self.hub.read(cx).saved.look;
        let looks = [(Look::System, "System"), (Look::Dark, "Dunkel"), (Look::Light, "Hell")];
        choices(c).children(looks.map(|(look, label)| {
            choice(label, look == now, c).on_click(cx.listener(move |settings, _, window, cx| {
                settings.hub.update(cx, |hub, cx| {
                    hub.saved.look = look;
                    hub.saved.store();
                    cx.notify();
                });
                theme::apply(look, window, cx);
                cx.refresh_windows();
            }))
        }))
    }

    fn leave(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let c = colors(cx);
        let label = if self.leaving { "Wirklich abmelden?" } else { "Abmelden" };
        quiet_button("sign-out", label, &c).h(px(36.)).when(self.leaving, |button| button.text_color(c.danger)).on_click(cx.listener(
            |settings, _, _, cx| {
                if settings.leaving {
                    settings.hub.update(cx, |hub, cx| hub.sign_out(cx));
                }
                settings.leaving = !settings.leaving;
                cx.notify();
            },
        ))
    }
}
