use vibebird_speech::say;
use super::Settings;
use super::parts::title;
use crate::theme::Colors;
use gpui::{AnyElement, Context, div, prelude::*};
use vibebird_link::{Change, Config};

impl Settings {
    pub(super) fn network(&self, config: &Config, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let new = Change::default;
        div()
            .child(title(say("Verhalten"), c))
            .child(self.toggle(
                (say("Bei Netzwerkwechsel neu verbinden"), say("Zum Beispiel, wenn du vom Kabel ins WLAN wechselst.")),
                config.watch_network,
                move |on| Change { watch_network: Some(on), ..new() },
                c,
                cx,
            ))
            .child(self.toggle(
                (say("Immer über Relay"), say("Nur, wenn direkte Verbindungen Ärger machen. Das ist langsamer.")),
                config.relay_only,
                move |on| Change { relay_only: Some(on), ..new() },
                c,
                cx,
            ))
            .child(title(say("Wege und Namen"), c))
            .child(self.toggle(
                (say("DNS von NetBird"), say("Gerätenamen und deine Nameserver funktionieren auf diesem PC.")),
                !config.no_dns,
                move |on| Change { no_dns: Some(!on), ..new() },
                c,
                cx,
            ))
            .child(self.toggle(
                (say("Netzwerke anderer Geräte nutzen"), say("Nötig für Exit-Nodes und dein Heimnetz.")),
                !config.no_client_routes,
                move |on| Change { no_client_routes: Some(!on), ..new() },
                c,
                cx,
            ))
            .child(self.toggle(
                (say("Eigene Netzwerke anbieten"), say("Dieser PC darf andere Geräte in sein Netzwerk weiterleiten.")),
                !config.no_server_routes,
                move |on| Change { no_server_routes: Some(!on), ..new() },
                c,
                cx,
            ))
            .child(self.toggle(
                ("IPv6", say("Zusätzliche IPv6-Adresse in deinem NetBird.")),
                !config.no_ipv6,
                move |on| Change { no_ipv6: Some(!on), ..new() },
                c,
                cx,
            ))
            .child(title(say("Erweitert"), c))
            .child(self.entry(
                (say("Server"), say("Die Adresse deines eigenen NetBird-Servers.")),
                &self.fields.server,
                move |text| (text.starts_with("https://") || text.starts_with("http://")).then(|| Change { server: text.into(), ..new() }),
                c,
                cx,
            ))
            .child(self.entry(
                ("Port", say("WireGuard-Port auf diesem PC.")),
                &self.fields.port,
                move |text| text.parse().ok().filter(|port| (1..=65535).contains(port)).map(|port| Change { port: Some(port), ..new() }),
                c,
                cx,
            ))
            .child(self.entry(
                ("MTU", say("Paketgröße, normal sind 1280.")),
                &self.fields.mtu,
                move |text| text.parse().ok().filter(|mtu| (576..=8192).contains(mtu)).map(|mtu| Change { mtu: Some(mtu), ..new() }),
                c,
                cx,
            ))
            .child(self.entry(
                (say("Name des Adapters"), say("So heißt NetBird in den Netzwerkverbindungen.")),
                &self.fields.interface,
                move |text| (!text.is_empty() && text.len() < 16).then(|| Change { interface: Some(text.into()), ..new() }),
                c,
                cx,
            ))
            .into_any_element()
    }
}
