use crate::connect::{self, Trouble};
use crate::device::{Item, Target, items};
use crate::saved::{self, Known, Saved};
use crate::{reach::Reach, secrets};
use gpui::{App, AppContext, AsyncApp, Context, Entity, Global, Task, WeakEntity};
use std::collections::HashMap;
use std::time::Duration;
use tokio::runtime::Handle;
use vibebird_link::{Login, NetBird, Options};
use vibebird_remote::{Access, HOST_USER, Session};

#[derive(Clone)]
pub enum Phase {
    SignedOut,
    Asking,
    Browser(Login),
    Starting,
    Offline,
    Ready,
}

pub struct Given {
    pub user: String,
    pub password: String,
    pub remember: bool,
}

pub struct Hub {
    pub net: Option<NetBird>,
    pub runtime: Handle,
    pub saved: Saved,
    pub phase: Phase,
    pub problem: Option<String>,
    pub own_address: String,
    pub items: Vec<Item>,
    pub reach: Reach,
    sessions: HashMap<String, Session>,
    attempt: u64,
}

struct Shared(Entity<Hub>);

impl Global for Shared {}

pub fn hub(cx: &App) -> Entity<Hub> {
    cx.global::<Shared>().0.clone()
}

impl Hub {
    pub fn install(net: Result<NetBird, String>, runtime: Handle, cx: &mut App) {
        let saved = Saved::load();
        let (net, problem) = match net {
            Ok(net) => (Some(net), None),
            Err(error) => (None, Some(format!("Der NetBird-Teil fehlt: {error}"))),
        };
        let hub = cx.new(|_| Self {
            net,
            runtime,
            saved,
            phase: Phase::SignedOut,
            problem,
            own_address: String::new(),
            items: Vec::new(),
            reach: Reach::default(),
            sessions: HashMap::new(),
            attempt: 0,
        });
        cx.set_global(Shared(hub.clone()));
        hub.update(cx, |hub, cx| {
            hub.watch(cx);
            if hub.saved.signed_in {
                hub.resume(cx);
            }
        });
    }

    pub fn blocking<T, F>(&self, work: F) -> impl Future<Output = Result<T, String>> + Send + use<T, F>
    where
        T: Send + 'static,
        F: FnOnce(NetBird) -> vibebird_link::Result<T> + Send + 'static,
    {
        let job = self.net.clone().map(|net| self.runtime.spawn_blocking(move || work(net)));
        async move {
            match job {
                Some(job) => job.await.map_err(|error| error.to_string())?.map_err(|error| error.to_string()),
                None => Err("Der NetBird-Teil fehlt.".into()),
            }
        }
    }

    pub fn sign_in(&mut self, server: &str, cx: &mut Context<Self>) {
        let attempt = self.begin(server, Phase::Asking, cx);
        let server = self.saved.server.clone();
        let asking = self.blocking(move |net| net.begin_login(&server));
        cx.spawn(async move |this, cx| {
            let login = asking.await;
            let waiting = this.update(cx, |hub, cx| {
                if hub.attempt != attempt {
                    return None;
                }
                match login {
                    Ok(login) => {
                        cx.open_url(&login.link);
                        hub.phase = Phase::Browser(login);
                        cx.notify();
                        Some(hub.blocking(|net| net.wait_login()))
                    }
                    Err(error) => {
                        hub.fail(&error, cx);
                        None
                    }
                }
            });
            let Ok(Some(waiting)) = waiting else { return };
            let token = waiting.await;
            let _ = this.update(cx, |hub, cx| match token {
                _ if hub.attempt != attempt => {}
                Ok(token) => hub.start(token, String::new(), cx),
                Err(error) => hub.fail(&error, cx),
            });
        })
        .detach();
    }

    pub fn use_key(&mut self, server: &str, key: &str, cx: &mut Context<Self>) {
        self.begin(server, Phase::Starting, cx);
        self.start(String::new(), key.trim().to_string(), cx);
    }

    pub fn resume(&mut self, cx: &mut Context<Self>) {
        self.start(String::new(), String::new(), cx);
    }

    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        self.attempt += 1;
        self.phase = Phase::SignedOut;
        cx.notify();
    }

    fn begin(&mut self, server: &str, phase: Phase, cx: &mut Context<Self>) -> u64 {
        let server = server.trim().trim_end_matches('/');
        self.saved.server = if server.contains("://") { server.into() } else { format!("https://{server}") };
        self.problem = None;
        self.phase = phase;
        self.attempt += 1;
        cx.notify();
        self.attempt
    }

    fn fail(&mut self, error: &str, cx: &mut Context<Self>) {
        self.problem = Some(readable(error));
        self.phase = if self.saved.signed_in { Phase::Offline } else { Phase::SignedOut };
        cx.notify();
    }

    fn start(&mut self, token: String, setup_key: String, cx: &mut Context<Self>) {
        self.attempt += 1;
        let attempt = self.attempt;
        self.phase = Phase::Starting;
        self.problem = None;
        cx.notify();
        let folder = saved::folder();
        let options = Options {
            server: self.saved.server.clone(),
            name: format!("{}{}", computer().to_lowercase(), crate::device::SUFFIX),
            token,
            setup_key,
            config: folder.join("netbird.json").to_string_lossy().into_owned(),
            state: folder.join("netbird-state.json").to_string_lossy().into_owned(),
        };
        let starting = self.blocking(move |net| {
            let _ = std::fs::create_dir_all(folder);
            net.start(&options)
        });
        cx.spawn(async move |this, cx| {
            let started = starting.await;
            let _ = this.update(cx, |hub, cx| {
                if hub.attempt != attempt {
                    return;
                }
                match started {
                    Ok(()) => {
                        hub.phase = Phase::Ready;
                        hub.saved.signed_in = true;
                        hub.saved.store();
                        if hub.saved.reachable {
                            Reach::open(hub, cx);
                        }
                        cx.notify();
                    }
                    Err(error) => hub.fail(&error, cx),
                }
            });
        })
        .detach();
    }

    pub fn sign_out(&mut self, cx: &mut Context<Self>) {
        self.attempt += 1;
        self.reach = Reach::default();
        self.sessions.clear();
        self.items.clear();
        self.phase = Phase::SignedOut;
        self.saved.signed_in = false;
        self.saved.store();
        let folder = saved::folder();
        let stopping = self.blocking(move |net| {
            let stopped = net.stop();
            let _ = std::fs::remove_file(folder.join("netbird.json"));
            let _ = std::fs::remove_file(folder.join("netbird-state.json"));
            stopped
        });
        cx.background_spawn(stopping).detach();
        cx.notify();
    }

    fn watch(&mut self, cx: &mut Context<Self>) {
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            loop {
                let asking = this.update(cx, |hub, _| match hub.phase {
                    Phase::Ready => Some(hub.blocking(|net| net.overview())),
                    _ => None,
                });
                let Ok(asking) = asking else { return };
                if let Some(asking) = asking
                    && let Ok(overview) = asking.await
                {
                    let _ = this.update(cx, |hub, cx| {
                        let found = items(&overview.devices);
                        if matches!(hub.phase, Phase::Ready) && (hub.items != found || hub.own_address != overview.address) {
                            hub.items = found;
                            hub.own_address = overview.address;
                            cx.notify();
                        }
                    });
                }
                cx.background_executor().timer(Duration::from_millis(1500)).await;
            }
        })
        .detach();
    }

    pub fn connect(&mut self, target: Target, given: Option<Given>, trusted: Option<String>, cx: &mut Context<Self>) -> Task<Result<Session, Trouble>> {
        let address = target.address.clone();
        if let Some(session) = self.sessions.get(&address).filter(|session| !session.is_closed()) {
            return Task::ready(Ok(session.clone()));
        }
        let known = self.saved.known.get(&address).cloned().unwrap_or_default();
        let (user, password) = match (&given, target.vibebird) {
            (_, true) => (HOST_USER.to_string(), None),
            (Some(given), _) => (given.user.trim().to_string(), Some(given.password.clone()).filter(|password| !password.is_empty())),
            (None, _) if known.user.is_empty() => return Task::ready(Err(Trouble::Access(None))),
            (None, _) => (known.user, secrets::read(&address)),
        };
        let identity = trusted.or(Some(known.identity).filter(|identity| !identity.is_empty()));
        let access = Access { user: user.clone(), password, known: identity };
        let Some(net) = self.net.clone() else { return Task::ready(Err(Trouble::Failed("Der NetBird-Teil fehlt.".into()))) };
        let opening = self.runtime.spawn(connect::open(net, target, access));
        cx.spawn(async move |this, cx| {
            let session = opening.await.map_err(|error| Trouble::Failed(error.to_string()))??;
            let _ = this.update(cx, |hub, cx| {
                match given {
                    Some(given) if given.remember && !given.password.is_empty() => {
                        secrets::store(&address, &user, &given.password);
                    }
                    Some(_) => secrets::forget(&address),
                    None => {}
                }
                hub.saved.known.insert(address.clone(), Known { user, identity: session.identity.clone() });
                hub.saved.used(&address);
                hub.saved.store();
                hub.sessions.insert(address, session.clone());
                cx.notify();
            });
            Ok(session)
        })
    }
}

fn computer() -> String {
    std::env::var("VIBEBIRD_NAME").or_else(|_| std::env::var("COMPUTERNAME")).unwrap_or_else(|_| "pc".into())
}

fn readable(error: &str) -> String {
    let lower = error.to_lowercase();
    if lower.contains("setup key") || lower.contains("setupkey") {
        "Der Setup-Schlüssel ist ungültig oder abgelaufen.".into()
    } else if lower.contains("no such host") || lower.contains("deadline") || lower.contains("unavailable") || lower.contains("refused") {
        "Der NetBird-Server ist nicht erreichbar.".into()
    } else if lower.contains("expired") || lower.contains("login") || lower.contains("permission") {
        "Die Anmeldung gilt nicht mehr. Bitte melde dich neu an.".into()
    } else {
        error.to_string()
    }
}
