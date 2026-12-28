use crate::hub::{Hub, Phase};
use gpui::Context;
use vibebird_link::{Error, Network};

impl Hub {
    pub fn sign_in(&mut self, server: &str, key: &str, cx: &mut Context<Self>) {
        let server = server.trim().trim_end_matches('/');
        let server = if server.contains("://") { server.to_string() } else { format!("https://{server}") };
        self.server = server.clone();
        self.begin(if key.trim().is_empty() { Phase::Asking } else { Phase::Starting }, cx);
        let key = key.trim().to_string();
        let asking = self.ask(move |net| async move { net.login(&server, &key).await });
        self.flow = Some(cx.spawn(async move |this, cx| {
            let waiting = match asking.await {
                Ok(None) => None,
                Ok(Some(login)) => {
                    let waiting = this.update(cx, |hub, cx| {
                        cx.open_url(&login.link);
                        let code = login.code.clone();
                        hub.phase = Phase::Browser(login);
                        cx.notify();
                        hub.ask(move |net| async move { net.wait_login(&code).await })
                    });
                    waiting.ok()
                }
                Err(error) => {
                    let _ = this.update(cx, |hub, cx| hub.finish(Err(error), Phase::SignedOut, cx));
                    return;
                }
            };
            if let Some(waiting) = waiting
                && let Err(error) = waiting.await
            {
                let _ = this.update(cx, |hub, cx| hub.finish(Err(error), Phase::SignedOut, cx));
                return;
            }
            let _ = this.update(cx, |hub, cx| hub.power(true, cx));
        }));
    }

    pub fn power(&mut self, on: bool, cx: &mut Context<Self>) {
        self.begin(Phase::Starting, cx);
        let switching = self.ask(move |net| async move { if on { net.up().await } else { net.down().await } });
        self.flow = Some(cx.spawn(async move |this, cx| {
            let done = switching.await;
            let next = if on { Phase::Starting } else { Phase::Off };
            let _ = this.update(cx, |hub, cx| hub.finish(done, next, cx));
        }));
    }

    pub fn sign_out(&mut self, cx: &mut Context<Self>) {
        self.begin(Phase::Starting, cx);
        let leaving = self.ask(|net| async move { net.sign_out().await });
        self.flow = Some(cx.spawn(async move |this, cx| {
            let done = leaving.await;
            let _ = this.update(cx, |hub, cx| hub.finish(done, Phase::SignedOut, cx));
        }));
    }

    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        self.flow = None;
        self.phase = Phase::SignedOut;
        cx.notify();
    }

    pub fn choose_exit(&mut self, chosen: Option<String>, cx: &mut Context<Self>) {
        for exit in &mut self.exits {
            exit.selected = Some(&exit.id) == chosen.as_ref();
        }
        cx.notify();
        let choosing = self.ask(move |net| async move {
            net.choose_exit(chosen.as_deref()).await?;
            Ok(net.networks().await?.into_iter().filter(Network::is_exit).collect())
        });
        cx.spawn(async move |this, cx| {
            let exits = choosing.await;
            let _ = this.update(cx, |hub, cx| {
                match exits {
                    Ok(exits) => hub.exits = exits,
                    Err(error) => hub.problem = Some(readable(&error)),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn begin(&mut self, phase: Phase, cx: &mut Context<Self>) {
        self.flow = None;
        self.problem = None;
        self.phase = phase;
        cx.notify();
    }

    fn finish(&mut self, done: Result<(), Error>, next: Phase, cx: &mut Context<Self>) {
        self.flow = None;
        self.problem = done.err().map(|error| readable(&error));
        self.phase = next;
        cx.notify();
    }
}

pub fn exit_label(id: &str) -> &str {
    ["Exit-", "exit-", "Exit ", "exit "].iter().find_map(|start| id.strip_prefix(start)).unwrap_or(id)
}

pub fn readable(error: &Error) -> String {
    let text = error.to_string();
    let lower = text.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| lower.contains(word));
    if has(&["setup key", "setupkey"]) {
        "Der Setup-Schlüssel ist ungültig oder abgelaufen.".into()
    } else if has(&["no such host", "deadline", "unavailable", "refused", "timeout"]) {
        "Der NetBird-Server ist nicht erreichbar.".into()
    } else if has(&["privileg", "administrator"]) {
        "Dafür braucht Windows Administratorrechte.".into()
    } else if has(&["expired", "permission"]) {
        "Die Anmeldung gilt nicht mehr. Bitte melde dich neu an.".into()
    } else {
        text
    }
}
