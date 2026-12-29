use vibebird_speech::{heard, say};
use crate::hub::{Hub, Phase};
use gpui::Context;
use std::time::{Duration, Instant};
use vibebird_link::{Error, Network, Profile};

const RETURN: Duration = Duration::from_secs(60);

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
        let visited = !on && self.has_guests();
        self.begin(Phase::Starting, cx);
        #[cfg(feature = "demo")]
        crate::demo::OFF.store(!on, std::sync::atomic::Ordering::Relaxed);
        #[cfg(feature = "demo")]
        let switching = self.ask(|net| async move { net.overview().await.map(|_| ()) });
        #[cfg(not(feature = "demo"))]
        let switching = self.ask(move |net| async move { if on { net.up().await } else { net.down().await } });
        self.flow = Some(cx.spawn(async move |this, cx| {
            let done = switching.await;
            let next = if on { Phase::Starting } else { Phase::Off };
            let _ = this.update(cx, |hub, cx| {
                if visited && done.is_ok() {
                    hub.come_back(cx);
                }
                hub.finish(done, next, cx);
            });
        }));
    }

    pub fn wake(&mut self, cx: &mut Context<Self>) -> bool {
        let off = self.phase == Phase::Off;
        if off {
            self.power(true, cx);
        }
        off
    }

    pub fn has_guests(&self) -> bool {
        self.reach.is_busy() || crate::system::is_stage_busy()
    }

    fn come_back(&mut self, cx: &mut Context<Self>) {
        let until = Instant::now() + RETURN;
        self.comeback = Some(until);
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let waiting = this.update(cx, |hub, cx| {
                    let waiting = hub.comeback == Some(until);
                    if waiting && Instant::now() >= until {
                        hub.power(true, cx);
                    }
                    cx.notify();
                    waiting && hub.comeback.is_some()
                });
                if !waiting.unwrap_or(false) {
                    return;
                }
            }
        })
        .detach();
    }

    pub fn returns_in(&self) -> Option<u64> {
        self.comeback.map(|until| until.saturating_duration_since(Instant::now()).as_secs())
    }

    pub fn stay_off(&mut self, cx: &mut Context<Self>) {
        self.comeback = None;
        cx.notify();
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
        if cfg!(feature = "demo") {
            return;
        }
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

    pub fn profiles(&self) -> impl Future<Output = Result<Vec<Profile>, Error>> + use<> {
        #[cfg(feature = "demo")]
        return std::future::ready(Ok(crate::demo::profiles()));
        #[cfg(not(feature = "demo"))]
        self.ask(|net| async move { net.profiles().await })
    }

    pub fn choose_profile(&mut self, id: String, cx: &mut Context<Self>) {
        if cfg!(feature = "demo") {
            return;
        }
        let switching = self.ask(move |net| async move { net.switch_profile(&id).await });
        cx.spawn(async move |this, cx| {
            let switched = switching.await;
            let _ = this.update(cx, |hub, cx| {
                hub.problem = switched.err().map(|error| readable(&error));
                cx.notify();
            });
        })
        .detach();
    }

    fn begin(&mut self, phase: Phase, cx: &mut Context<Self>) {
        self.flow = None;
        self.problem = None;
        self.comeback = None;
        self.sessions.clear();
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
        say("Der Setup-Schlüssel ist ungültig oder abgelaufen.").into()
    } else if has(&["no such host", "deadline", "unavailable", "refused", "timeout"]) {
        say("Der NetBird-Server ist nicht erreichbar.").into()
    } else if has(&["privileg", "administrator"]) {
        say("Dafür braucht Windows Administratorrechte.").into()
    } else if has(&["expired", "permission"]) {
        say("Die Anmeldung gilt nicht mehr. Bitte melde dich neu an.").into()
    } else {
        heard(&text)
    }
}
