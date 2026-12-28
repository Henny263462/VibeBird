use super::Settings;
use super::parts::title;
use crate::theme::Colors;
use gpui::{AnyElement, Context, div, prelude::*, px};
use vibebird_link::{Change, Config};

const ABOUT: &str = "Das sind die eingebauten Zugänge von NetBird. Für VibeBird brauchst du sie nicht, Bildschirm, Konsole und Dateien gehen auch so. Beim Einschalten fragt Windows nach Administratorrechten.";

impl Settings {
    pub(super) fn access(&self, config: &Config, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let new = Change::default;
        div()
            .child(div().mt(px(8.)).text_size(px(13.)).line_height(px(19.)).text_color(c.mid).child(ABOUT))
            .child(title("SSH", c))
            .child(self.toggle(
                ("SSH-Server", "Der SSH-Server von NetBird auf diesem PC."),
                config.ssh,
                move |on| Change { ssh: Some(on), ..new() },
                c,
                cx,
            ))
            .when(config.ssh, |page| {
                page.child(self.toggle(("Anmeldung als Administrator", ""), config.ssh_root, move |on| Change { ssh_root: Some(on), ..new() }, c, cx))
                    .child(self.toggle(("Dateien über SFTP", ""), config.ssh_files, move |on| Change { ssh_files: Some(on), ..new() }, c, cx))
                    .child(self.toggle(
                        ("Ports zu diesem PC weiterleiten", ""),
                        config.ssh_local,
                        move |on| Change { ssh_local: Some(on), ..new() },
                        c,
                        cx,
                    ))
                    .child(self.toggle(
                        ("Ports von diesem PC weiterleiten", ""),
                        config.ssh_remote,
                        move |on| Change { ssh_remote: Some(on), ..new() },
                        c,
                        cx,
                    ))
                    .child(self.toggle(
                        ("Anmeldung im Browser verlangen", "Aus: Jedes erlaubte Gerät kommt ohne Anmeldung hinein."),
                        !config.ssh_open,
                        move |on| Change { ssh_open: Some(!on), ..new() },
                        c,
                        cx,
                    ))
                    .child(self.entry(
                        ("Anmeldung merken", "In Sekunden, 0 fragt jedes Mal."),
                        &self.fields.seconds,
                        move |text| text.parse().ok().filter(|seconds| *seconds >= 0).map(|seconds| Change { ssh_seconds: Some(seconds), ..new() }),
                        c,
                        cx,
                    ))
            })
            .child(title("VNC", c))
            .child(self.toggle(
                ("VNC-Server", "Der Bildschirmzugriff von NetBird im Browser."),
                config.vnc,
                move |on| Change { vnc: Some(on), ..new() },
                c,
                cx,
            ))
            .when(config.vnc, |page| {
                page.child(self.toggle(
                    ("Vor dem Zugriff fragen", "Jemand am PC muss zustimmen."),
                    !config.vnc_open,
                    move |on| Change { vnc_open: Some(!on), ..new() },
                    c,
                    cx,
                ))
            })
            .child(title("Verwaltung", c))
            .child(self.toggle(
                ("Aufträge vom Server erlauben", "Dein NetBird-Server darf hier zum Beispiel Fehlerberichte anfordern."),
                config.jobs,
                move |on| Change { jobs: Some(on), ..new() },
                c,
                cx,
            ))
            .into_any_element()
    }
}
