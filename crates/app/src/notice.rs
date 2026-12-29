use vibebird_speech::{fill, say};
use crate::hub::{Hub, Phase};
use gpui::{Context, SystemNotification};

pub const IDENTITY: &str = "Henny.VibeBird";

pub fn tell(hub: &Hub, next: &Phase, cx: &Context<Hub>) {
    if hub.quiet || hub.own_address.is_empty() {
        return;
    }
    let body = match next {
        Phase::Ready => fill("Verbunden als {}.", &[&hub.own_address]),
        Phase::SignedOut => say("Die Anmeldung ist abgelaufen. Bitte melde dich neu an.").into(),
        Phase::Off => say("NetBird ist getrennt.").into(),
        Phase::Missing => say("Der NetBird-Dienst antwortet nicht mehr.").into(),
        _ => return,
    };
    cx.show_system_notification(SystemNotification { tag: "state".into(), title: "VibeBird".into(), body: body.into(), actions: Vec::new() });
}
