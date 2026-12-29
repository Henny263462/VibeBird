use vibebird_speech::say;
use super::Settings;
use super::parts::{boxed, line, title};
use crate::theme::Colors;
use crate::ui::widgets::quiet_button;
use gpui::{AnyElement, Context, SharedString, div, prelude::*, px};

fn about() -> &'static str {
    say("Jedes Profil hat seine eigene Anmeldung und eigene Einstellungen, zum Beispiel für ein zweites NetBird. Aktiv ist immer nur eins.")
}

impl Settings {
    pub(super) fn profiles(&self, c: &Colors, cx: &mut Context<Self>) -> AnyElement {
        let rows: Vec<_> = self
            .profiles
            .iter()
            .map(|profile| {
                let (id, away) = (profile.id.clone(), profile.id.clone());
                let sure = self.removing.as_ref() == Some(&profile.id);
                let button = |name: &str, label: &'static str| {
                    quiet_button(SharedString::from(format!("{name}-{id}")), label, c).h(px(36.)).px(px(13.)).text_size(px(13.))
                };
                let use_it = button("use", say("Wechseln")).on_click(cx.listener({
                    let id = profile.id.clone();
                    move |settings, _, window, cx| {
                        let id = id.clone();
                        settings.run(move |net| async move { net.switch_profile(&id).await }, true, false, window, cx);
                    }
                }));
                let remove = button("remove", if sure { say("Wirklich löschen?") } else { say("Löschen") })
                    .when(sure, |button| button.text_color(c.danger))
                    .on_click(cx.listener(move |settings, _, window, cx| {
                        if settings.removing.take().as_ref() == Some(&away) {
                            let id = away.clone();
                            settings.run(move |net| async move { net.remove_profile(&id).await }, false, false, window, cx);
                        } else {
                            settings.removing = Some(away.clone());
                            cx.notify();
                        }
                    }));
                let fixed = profile.id == "default";
                let tools = div().flex().gap(px(8.)).when(!profile.active, |tools| tools.child(use_it).when(!fixed, |tools| tools.child(remove)));
                let name = if fixed { say("Standard").to_string() } else { profile.name.clone() };
                line(name, if profile.active { say("Aktiv") } else { "" }, tools, c)
            })
            .collect();
        let add = quiet_button("add", say("Hinzufügen"), c).h(px(36.)).on_click(cx.listener(|settings, _, window, cx| {
            let field = settings.fields.profile.clone();
            let name = field.read(cx).value().trim().to_string();
            if name.is_empty() {
                return;
            }
            field.update(cx, |field, cx| field.set_value("", window, cx));
            settings.run(move |net| async move { net.add_profile(&name).await }, false, false, window, cx);
        }));
        div()
            .child(div().mt(px(8.)).text_size(px(13.)).line_height(px(19.)).text_color(c.mid).child(about()))
            .child(title(say("Deine Profile"), c))
            .children(rows)
            .child(title(say("Neues Profil"), c))
            .child(div().pt(px(10.)).flex().gap(px(8.)).child(boxed(&self.fields.profile, 260., c)).child(add))
            .into_any_element()
    }
}
