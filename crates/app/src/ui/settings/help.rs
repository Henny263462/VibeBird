use super::Settings;
use super::parts::{line, title};
use crate::account::readable;
use crate::renew::{News, VERSION};
use crate::theme::Colors;
use crate::ui::widgets::{choice, choices, quiet_button};
use gpui::{AnyElement, Context, Div, div, prelude::*, px};
use std::path::PathBuf;
use vibebird_link::Report;

const LEVELS: [&str; 3] = ["Nichts", "Adressen", "Alles"];

impl Settings {
    pub(super) fn help(&self, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let version = format!("Version {}", self.hub.read(cx).version);
        let label = if self.busy { "Wird erstellt …" } else { "Erstellen" };
        let make = quiet_button("report", label, c).h(px(36.)).on_click(cx.listener(|settings, _, _, cx| settings.make_report(cx)));
        let made = self.report.as_ref().map(|report| {
            let path = PathBuf::from(&report.path);
            let shown = report.path.clone();
            let open = quiet_button("show-report", "Im Ordner zeigen", c).h(px(36.)).on_click(move |_, _, cx| cx.reveal_path(&path));
            line("Fehlerbericht ist fertig", shown, open, c)
        });
        div()
            .child(title("Fehlerbericht", c))
            .child(line("Unkenntlich machen", "Was im Bericht durch Platzhalter ersetzt wird.", self.levels(c, cx), c))
            .child(line("Fehlerbericht von NetBird", "Sammelt Protokolle in einer ZIP-Datei auf diesem PC. Es wird nichts verschickt.", make, c))
            .children(made)
            .child(title("Über", c))
            .child(self.news(c, cx))
            .child(line("NetBird", version, div(), c))
            .into_any_element()
    }

    fn news(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        let news = self.hub.read(cx).news.clone();
        let (state, label) = match &news {
            News::Unknown => (String::new(), Some("Nach Updates suchen")),
            News::Asking => ("Suche nach Updates …".into(), None),
            News::Current => ("Du hast die neueste Version.".into(), Some("Nochmal suchen")),
            News::Loading(version) => (format!("{version} wird geladen …"), None),
            News::Ready(version) => (format!("{version} ist bereit."), Some("Jetzt aktualisieren")),
            News::Failed(reason) => (format!("Update hat nicht geklappt: {reason}"), Some("Nochmal versuchen")),
        };
        let button = label.map(|label| {
            quiet_button("renew", label, c).h(px(36.)).on_click(cx.listener(|settings, _, _, cx| {
                settings.hub.update(cx, |hub, cx| match hub.news {
                    News::Ready(_) => hub.renew(true, cx),
                    _ => hub.look_for_news(cx),
                });
            }))
        });
        line("VibeBird", format!("Version {VERSION}. {state}"), div().children(button), c)
    }

    fn levels(&self, c: &Colors, cx: &mut Context<Self>) -> Div {
        choices(c).children(LEVELS.into_iter().enumerate().map(|(level, label)| {
            choice(label, self.level == level, c).on_click(cx.listener(move |settings, _, _, cx| {
                settings.level = level;
                cx.notify();
            }))
        }))
    }

    fn make_report(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        self.busy = true;
        self.report = None;
        let level = ["", "default", "strict"][self.level].to_string();
        let report = Report { anonymous: self.level > 0, system: true, upload: String::new(), level };
        let asking = self.hub.read(cx).ask(move |net| async move { net.report(report).await });
        cx.spawn(async move |this, cx| {
            let made = asking.await;
            let _ = this.update(cx, |settings, cx| {
                settings.busy = false;
                match made {
                    Ok(made) => settings.report = Some(made),
                    Err(error) => settings.trouble = Some(readable(&error)),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}
