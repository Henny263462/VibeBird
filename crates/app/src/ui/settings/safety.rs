use vibebird_speech::say;
use super::Settings;
use super::parts::title;
use crate::theme::Colors;
use gpui::{AnyElement, Context, div, prelude::*};
use vibebird_link::{Change, Config};

impl Settings {
    pub(super) fn safety(&self, config: &Config, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let new = Change::default;
        div()
            .child(title(say("Zugriff"), c))
            .child(self.toggle(
                (say("Eingehende Verbindungen blockieren"), say("Niemand erreicht diesen PC über NetBird, auch deine eigenen Geräte nicht.")),
                config.block_inbound,
                move |on| Change { block_inbound: Some(on), ..new() },
                c,
                cx,
            ))
            .child(self.toggle(
                (say("Heimnetz sperren"), say("Andere Geräte kommen über diesen PC nicht in das Netzwerk, in dem er steht.")),
                config.block_lan,
                move |on| Change { block_lan: Some(on), ..new() },
                c,
                cx,
            ))
            .child(title(say("Verschlüsselung"), c))
            .child(self.toggle(
                (say("Schutz vor Quantencomputern"), say("Zusätzliches Schlüsselverfahren ML-KEM.")),
                config.quantum,
                move |on| Change { quantum: Some(on), ..new() },
                c,
                cx,
            ))
            .when(config.quantum, |page| {
                page.child(self.toggle(
                    (say("Quantenschutz erzwingen"), say("Geräte ohne ML-KEM können sich dann nicht verbinden.")),
                    config.quantum_strict,
                    move |on| Change { quantum_strict: Some(on), ..new() },
                    c,
                    cx,
                ))
            })
            .child(self.toggle(
                ("Rosenpass", say("Der ältere Quantenschutz von NetBird. Muss auf allen Geräten gleich sein.")),
                config.rosenpass,
                move |on| Change { rosenpass: Some(on), ..new() },
                c,
                cx,
            ))
            .when(config.rosenpass, |page| {
                page.child(self.toggle(
                    (say("Geräte ohne Rosenpass erlauben"), say("Sonst sind sie nicht erreichbar.")),
                    config.rosenpass_optional,
                    move |on| Change { rosenpass_optional: Some(on), ..new() },
                    c,
                    cx,
                ))
            })
            .child(self.entry(
                (say("Gemeinsamer Schlüssel"), say("Pre-shared Key. Muss auf allen Geräten gleich sein. Leer speichern entfernt ihn.")),
                &self.fields.shared,
                move |text| Some(Change { shared_key: Some(text.into()), ..new() }),
                c,
                cx,
            ))
            .into_any_element()
    }
}
