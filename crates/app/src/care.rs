use crate::connect::{self, Trouble};
use crate::device::Target;
use crate::hub::Hub;
use gpui::Context;
use std::collections::HashMap;
use std::time::{Duration, Instant};
use tokio::task::JoinHandle;
use vibebird_remote::{Access, Deed, HOST_USER, Lan, Running, Session};
use vibebird_speech::{fill, heard, say};

const AGAIN: Duration = Duration::from_secs(20);
const CALL: Duration = Duration::from_secs(4);
const PATIENCE: Duration = Duration::from_secs(120);

#[derive(Default)]
pub struct Care {
    asked: Option<Instant>,
    session: Option<Session>,
    lans: bool,
    pub shells: Vec<Running>,
    pub waking: Option<Instant>,
    pub problem: Option<String>,
}

pub type Cares = HashMap<String, Care>;

async fn quiet(known: Option<Session>, target: Target, identity: String) -> Result<Session, Trouble> {
    if let Some(session) = known.filter(|session| !session.is_closed()) {
        return Ok(session);
    }
    let access = Access { user: HOST_USER.into(), known: Some(identity).filter(|text| !text.is_empty()), ..Default::default() };
    connect::open(target, access).await
}

fn reason(trouble: Trouble) -> String {
    match trouble {
        Trouble::Failed(reason) => reason,
        Trouble::Changed(_) => say("Das Gerät hat eine andere Kennung als beim letzten Mal.").into(),
        Trouble::Access(_) => say("Benutzer oder Passwort stimmt nicht.").into(),
    }
}

impl Hub {
    fn quietly(&self, target: &Target) -> JoinHandle<Result<Session, Trouble>> {
        let known = self.cares.get(&target.address).and_then(|care| care.session.clone());
        let identity = self.saved.known.get(&target.key()).map(|known| known.identity.clone()).unwrap_or_default();
        self.runtime.spawn(quiet(known, target.clone(), identity))
    }

    pub(crate) fn care(&mut self, cx: &mut Context<Self>) {
        let online = self.items.iter().filter(|item| item.online && item.target.vibebird);
        let targets: Vec<Target> = online.map(|item| item.target.clone()).collect();
        for target in targets {
            let care = self.cares.entry(target.address.clone()).or_default();
            if care.asked.is_some_and(|asked| asked.elapsed() < AGAIN) {
                continue;
            }
            care.asked = Some(Instant::now());
            self.tend(target, cx);
        }
    }

    fn tend(&mut self, target: Target, cx: &mut Context<Self>) {
        let (opening, address) = (self.quietly(&target), target.address.clone());
        let wants_lans = target.desktop && !self.cares.get(&address).is_some_and(|care| care.lans);
        let asking = self.runtime.spawn(async move {
            let session = opening.await.ok()?.ok()?;
            let shells = session.shells().await.ok()?;
            let lans = if wants_lans { session.lans().await.ok() } else { None };
            Some((session, shells, lans))
        });
        cx.spawn(async move |this, cx| {
            let Ok(Some((session, shells, lans))) = asking.await else { return };
            let _ = this.update(cx, |hub, cx| {
                let care = hub.cares.entry(address.clone()).or_default();
                care.session = Some(session);
                if care.shells != shells {
                    care.shells = shells;
                    cx.notify();
                }
                let learned = hub.learn(&address, lans);
                hub.cares.entry(address).or_default().lans |= learned;
            });
        })
        .detach();
    }

    fn learn(&mut self, address: &str, lans: Option<Vec<Lan>>) -> bool {
        let (Some(lans), Some(met)) = (lans, self.saved.met.get_mut(address)) else { return false };
        if !lans.is_empty() && met.lans != lans {
            met.lans = lans;
            self.saved.store();
        }
        true
    }

    pub fn end_shell(&mut self, target: &Target, id: String, cx: &mut Context<Self>) {
        self.cares.entry(target.address.clone()).or_default().shells.retain(|running| running.id != id);
        cx.notify();
        let opening = self.quietly(target);
        self.runtime.spawn(async move {
            if let Ok(Ok(session)) = opening.await {
                let _ = session.end_shell(&id).await;
            }
        });
    }

    pub fn act(&mut self, target: &Target, deed: Deed, cx: &mut Context<Self>) {
        let (opening, address) = (self.quietly(target), target.address.clone());
        let acting = self.runtime.spawn(async move {
            let session = opening.await.map_err(|error| error.to_string())?.map_err(reason)?;
            session.power(deed).await.map_err(|error| heard(&error.to_string()))
        });
        cx.spawn(async move |this, cx| {
            let done = acting.await.unwrap_or_else(|error| Err(error.to_string()));
            let _ = this.update(cx, |hub, cx| {
                hub.cares.entry(address).or_default().problem = done.err();
                cx.notify();
            });
        })
        .detach();
    }

    pub fn switch_on(&mut self, target: &Target, cx: &mut Context<Self>) {
        let lans = self.saved.met.get(&target.address).map(|met| met.lans.clone()).unwrap_or_default();
        let since = Instant::now();
        let care = self.cares.entry(target.address.clone()).or_default();
        (care.waking, care.problem) = (Some(since), None);
        cx.notify();
        let (address, name) = (target.address.clone(), target.name.clone());
        cx.spawn(async move |this, cx| {
            let mut called = false;
            loop {
                let Ok(Some(calling)) = this.update(cx, |hub, _| hub.is_waking(&address, since).then(|| hub.call(&lans))) else { return };
                called |= calling.await.unwrap_or(false);
                if !called || since.elapsed() > PATIENCE {
                    break;
                }
                cx.background_executor().timer(CALL).await;
            }
            let _ = this.update(cx, |hub, cx| {
                let care = hub.cares.entry(address).or_default();
                care.waking = None;
                care.problem = Some(match called {
                    true => fill("{} ist nicht aufgewacht. Ist „Wake on LAN“ dort im BIOS eingeschaltet?", &[&name]),
                    false => fill("Zum Einschalten muss ein anderes Gerät mit VibeBird im selben Netz wie {} an sein.", &[&name]),
                });
                cx.notify();
            });
        })
        .detach();
    }

    fn is_waking(&mut self, address: &str, since: Instant) -> bool {
        let there = self.items.iter().any(|item| item.target.address == address && item.online);
        let Some(care) = self.cares.get_mut(address).filter(|care| care.waking == Some(since)) else { return false };
        if there {
            care.waking = None;
        }
        !there
    }

    fn call(&self, lans: &[Lan]) -> JoinHandle<bool> {
        let helpers: Vec<_> =
            self.items.iter().filter(|item| item.online && item.target.vibebird).map(|item| self.quietly(&item.target)).collect();
        let lans = lans.to_vec();
        self.runtime.spawn(async move {
            let own = lans.clone();
            let own = tokio::task::spawn_blocking(move || vibebird_remote::call(&own)).await.unwrap_or(false);
            let asking: Vec<_> = helpers
                .into_iter()
                .map(|opening| {
                    let lans = lans.clone();
                    tokio::spawn(async move { opening.await.ok()?.ok()?.wake(lans).await.ok() })
                })
                .collect();
            let mut sent = own;
            for asked in asking {
                sent |= asked.await.ok().flatten().unwrap_or(false);
            }
            sent
        })
    }
}
