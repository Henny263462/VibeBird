use crate::connect::{self, Trouble};
use crate::device::{Item, Seen, Target, items};
use crate::renew::News;
use crate::saved::{Known, Saved};
use crate::{reach::Reach, secrets, send::Post};
use gpui::{App, AppContext, AsyncApp, Context, Entity, Global, Task, WeakEntity};
use std::collections::HashMap;
use std::time::{Duration, Instant};
use tokio::runtime::Handle;
use tokio::task::JoinHandle;
use vibebird_link::{Error, Login, NetBird, Network, Overview, State};
use vibebird_remote::{Access, HOST_USER, Session};
use vibebird_speech::heard;

const PULSE: Duration = Duration::from_millis(1500);
const GRACE: Duration = Duration::from_secs(25);

#[derive(Clone, PartialEq)]
pub enum Phase {
    Missing,
    SignedOut,
    Asking,
    Browser(Login),
    Starting,
    Off,
    Ready,
}

pub struct Given {
    pub user: String,
    pub password: String,
    pub remember: bool,
}

pub struct Hub {
    pub net: NetBird,
    pub runtime: Handle,
    pub saved: Saved,
    pub phase: Phase,
    pub problem: Option<String>,
    pub server: String,
    pub version: String,
    pub own_name: String,
    pub own_address: String,
    pub items: Vec<Item>,
    pub exits: Vec<Network>,
    pub quiet: bool,
    pub reach: Reach,
    pub post: Post,
    pub news: News,
    pub(crate) flow: Option<Task<()>>,
    pub(crate) seen: HashMap<String, Seen>,
    pub(crate) comeback: Option<Instant>,
    pub(crate) cares: crate::care::Cares,
    pub resume: Option<String>,
    pub rounds: u64,
    networks: Option<u64>,
    lost: Option<Instant>,
    pub(crate) sessions: HashMap<String, Session>,
}

struct Shared(Entity<Hub>);

impl Global for Shared {}

pub fn hub(cx: &App) -> Entity<Hub> {
    cx.global::<Shared>().0.clone()
}

struct Job<T>(JoinHandle<T>);

impl<T> Drop for Job<T> {
    fn drop(&mut self) {
        self.0.abort();
    }
}

impl Hub {
    pub fn install(runtime: Handle, cx: &mut App) {
        let net = {
            let _inside = runtime.enter();
            NetBird::new()
        };
        let saved = Saved::load();
        crate::language::apply(&saved.language, cx);
        let hub = cx.new(|cx| {
            Self::watch(cx);
            Self::keep_fresh(cx);
            Self {
                net,
                runtime,
                saved,
                phase: Phase::Starting,
                problem: None,
                server: String::new(),
                version: String::new(),
                own_name: String::new(),
                own_address: String::new(),
                items: Vec::new(),
                exits: Vec::new(),
                quiet: true,
                reach: Reach::default(),
                post: Post::begin(cx),
                news: News::default(),
                flow: None,
                seen: HashMap::new(),
                comeback: None,
                cares: HashMap::new(),
                resume: None,
                rounds: 0,
                networks: None,
                lost: None,
                sessions: HashMap::new(),
            }
        });
        cx.set_global(Shared(hub));
    }

    pub fn ask<T, F, R>(&self, work: F) -> impl Future<Output = Result<T, Error>> + use<T, F, R>
    where
        T: Send + 'static,
        F: FnOnce(NetBird) -> R,
        R: Future<Output = Result<T, Error>> + Send + 'static,
    {
        let mut job = Job(self.runtime.spawn(work(self.net.clone())));
        async move { (&mut job.0).await.unwrap_or_else(|error| Err(Error::NetBird(error.to_string()))) }
    }

    fn watch(cx: &mut Context<Self>) {
        cx.spawn(async move |this: WeakEntity<Self>, cx: &mut AsyncApp| {
            loop {
                let Ok(asking) = this.update(cx, |hub, _| hub.ask(|net| async move { net.overview().await })) else { return };
                let found = asking.await;
                let changed = this.update(cx, |hub, cx| {
                    let visible = !cx.windows().is_empty();
                    let changed = hub.take(found, cx);
                    Reach::keep(hub);
                    if visible && hub.phase == Phase::Ready {
                        hub.scout(cx);
                        hub.care(cx);
                    }
                    changed.then(|| hub.ask(|net| async move { Ok((net.networks().await?, net.config().await?)) }))
                });
                let Ok(changed) = changed else { return };
                if let Some(asking) = changed {
                    let found = asking.await;
                    let _ = this.update(cx, |hub, cx| {
                        if let Ok((networks, config)) = found {
                            hub.exits = networks.into_iter().filter(Network::is_exit).collect();
                            #[cfg(feature = "demo")]
                            hub.exits.clone_from(&crate::demo::exits());
                            hub.quiet = config.silent;
                        }
                        cx.notify();
                    });
                }
                cx.background_executor().timer(PULSE).await;
            }
        })
        .detach();
    }

    fn take(&mut self, found: Result<Overview, Error>, cx: &mut Context<Self>) -> bool {
        let now = match found {
            #[cfg(feature = "demo")]
            Ok(now) => crate::demo::dress(now),
            #[cfg(not(feature = "demo"))]
            Ok(now) => now,
            Err(Error::Missing) => {
                self.lose(Phase::Missing, cx);
                return false;
            }
            Err(_) => return false,
        };
        let works = now.state == State::Connected || (now.state == State::Connecting && now.devices.iter().any(|device| device.linked));
        match now.state {
            _ if works => {
                self.lost = None;
                self.enter(Phase::Ready, cx);
            }
            State::SignedOut => self.enter(Phase::SignedOut, cx),
            State::Off => self.enter(Phase::Off, cx),
            _ => self.lose(Phase::Starting, cx),
        }
        self.version = now.version;
        if !now.server.is_empty() {
            self.server = now.server;
        }
        if self.phase != Phase::Ready {
            return false;
        }
        let devices = crate::device::all(now.devices);
        self.seen.retain(|address, _| devices.iter().any(|device| device.address == *address));
        let found = items(&devices, &self.seen, &self.saved.met);
        if self.items != found || self.own_address != now.address || self.own_name != now.name {
            self.items = found;
            self.own_address = now.address;
            self.own_name = now.name;
            cx.notify();
        }
        self.networks.replace(now.networks) != Some(now.networks)
    }

    pub fn is_home(&self) -> bool {
        match self.phase {
            Phase::Ready => true,
            Phase::Off => !self.saved.legacy,
            Phase::Starting => !self.saved.legacy && !self.own_address.is_empty(),
            _ => false,
        }
    }

    fn lose(&mut self, phase: Phase, cx: &mut Context<Self>) {
        let since = *self.lost.get_or_insert_with(Instant::now);
        if self.phase != Phase::Ready || since.elapsed() > GRACE {
            self.enter(phase, cx);
        }
    }

    fn enter(&mut self, phase: Phase, cx: &mut Context<Self>) {
        if self.flow.is_some() || self.phase == phase {
            return;
        }
        if phase == Phase::Ready {
            self.problem = None;
            self.comeback = None;
            self.rounds += 1;
        } else {
            self.sessions.clear();
            self.cares.clear();
            self.networks = None;
        }
        crate::notice::tell(self, &phase, cx);
        self.phase = phase;
        cx.notify();
    }

    pub fn connect(
        &mut self,
        target: Target,
        given: Option<Given>,
        trusted: Option<String>,
        cx: &mut Context<Self>,
    ) -> Task<Result<Session, Trouble>> {
        let (address, key) = (target.address.clone(), target.key());
        if let Some(session) = self.sessions.get(&key).filter(|session| !session.is_closed()) {
            return Task::ready(Ok(session.clone()));
        }
        let known = self.saved.known.get(&key).cloned().unwrap_or_default();
        let (user, password) = match (&given, target.vibebird) {
            (_, true) => (HOST_USER.to_string(), None),
            (Some(given), _) => (given.user.trim().to_string(), Some(given.password.clone()).filter(|password| !password.is_empty())),
            (None, _) if known.user.is_empty() || known.user == HOST_USER => return Task::ready(Err(Trouble::Access(None))),
            (None, _) => (known.user.clone(), secrets::read(&address)),
        };
        let same_side = (known.user == HOST_USER) == target.vibebird;
        let identity = trusted.or(Some(known.identity).filter(|identity| same_side && !identity.is_empty()));
        let access = Access { user: user.clone(), password, known: identity, ..Default::default() };
        let opening = self.runtime.spawn(connect::open(target, access));
        cx.spawn(async move |this, cx| {
            let session = opening.await.map_err(|error| Trouble::Failed(heard(&error.to_string())))??;
            let _ = this.update(cx, |hub, cx| {
                match given {
                    Some(given) if given.remember && !given.password.is_empty() => {
                        secrets::store(&address, &user, &given.password);
                    }
                    Some(_) => secrets::forget(&address),
                    None => {}
                }
                hub.saved.known.insert(key.clone(), Known { user, identity: session.identity.clone() });
                hub.saved.used(&address);
                hub.saved.store();
                hub.sessions.insert(key, session.clone());
                cx.notify();
            });
            Ok(session)
        })
    }
}
