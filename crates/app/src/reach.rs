use vibebird_speech::{heard, say};
use crate::hub::{Hub, Phase};
use crate::{saved, system};
use gpui::Context;
use std::collections::HashSet;
use std::net::{IpAddr, SocketAddr};
use std::sync::{Arc, RwLock};
use tokio::task::AbortHandle;
use vibebird_remote::{Extra, HOST_PORT, HostKey, Meeting, Peer, Shells, answer};

#[derive(Default)]
pub struct Reach {
    open: Option<(String, AbortHandle)>,
    welcome: Arc<RwLock<HashSet<IpAddr>>>,
    guests: Extra,
    shells: Shells,
    roster: Arc<RwLock<Vec<Peer>>>,
    pub problem: Option<String>,
}

impl Drop for Reach {
    fn drop(&mut self) {
        self.close();
    }
}

impl Reach {
    pub fn is_busy(&self) -> bool {
        self.guests.is_busy()
    }

    pub fn has_shells(&self) -> bool {
        !self.shells.is_empty()
    }

    pub fn switch(hub: &mut Hub, on: bool, cx: &mut Context<Hub>) {
        if !on && system::has_stage() {
            Self::ask(hub, false, true, cx);
            return;
        }
        Self::set(hub, on, cx);
    }

    pub fn stage(hub: &mut Hub, on: bool, cx: &mut Context<Hub>) {
        Self::ask(hub, on, false, cx);
    }

    fn ask(hub: &mut Hub, on: bool, close: bool, cx: &mut Context<Hub>) {
        hub.reach.problem = None;
        let asking = hub.runtime.spawn_blocking(move || system::allow_stage(on));
        cx.spawn(async move |this, cx| {
            let done = asking.await.unwrap_or(false);
            this.update(cx, |hub, cx| match (close, done) {
                (true, true) => Self::set(hub, false, cx),
                (_, true) => cx.notify(),
                _ => {
                    hub.reach.problem = Some(say("Ohne Administratorrechte lässt sich das nicht ändern.").into());
                    cx.notify();
                }
            })
        })
        .detach();
    }

    fn set(hub: &mut Hub, on: bool, cx: &mut Context<Hub>) {
        hub.saved.reachable = on;
        if !on {
            hub.reach.shells.end_all();
        }
        hub.saved.store();
        hub.reach.problem = None;
        Self::keep(hub);
        cx.notify();
    }

    pub fn keep(hub: &mut Hub) {
        let wanted = hub.saved.reachable && hub.phase == Phase::Ready && !hub.own_address.is_empty();
        if !wanted {
            hub.reach.close();
            return;
        }
        *hub.reach.welcome.write().unwrap() = hub.items.iter().filter_map(|item| item.target.place().parse().ok()).collect();
        let others = hub.items.iter().map(|item| Peer {
            name: item.target.name.clone(),
            address: item.target.address.clone(),
            linked: item.linked,
            own: false,
        });
        let own = Peer { name: hub.own_name.clone(), address: hub.own_address.clone(), linked: true, own: true };
        *hub.reach.roster.write().unwrap() = std::iter::once(own).chain(others).collect();
        if hub.reach.open.as_ref().is_some_and(|(address, _)| *address == hub.own_address) {
            return;
        }
        hub.reach.close();
        let Ok(own) = hub.own_address.parse::<IpAddr>() else { return };
        #[cfg(feature = "demo")]
        let own = crate::demo::own(own);
        match HostKey::load(&saved::folder().join("host.key")) {
            Ok(key) => {
                let welcome = hub.reach.welcome.clone();
                let extra = Extra::new(|Meeting { stream, own, peer, visit }| {
                    tokio::spawn(async move { (vibebird_screen::host::serve(stream, own, peer).await, visit) });
                });
                let roster = hub.reach.roster.clone();
                let extra = extra.roster(move || roster.read().unwrap().clone()).mail(hub.post.letters.clone());
                let extra = extra.power(Arc::new(crate::power::Own)).shells(hub.reach.shells.clone());
                let answering = answer(SocketAddr::new(own, HOST_PORT), key, move |from| welcome.read().unwrap().contains(&from), extra.clone());
                hub.reach.guests = extra;
                hub.reach.open = Some((hub.own_address.clone(), hub.runtime.spawn(answering).abort_handle()));
            }
            Err(error) => hub.reach.problem = Some(heard(&error.to_string())),
        }
    }

    fn close(&mut self) {
        if let Some((_, answering)) = self.open.take() {
            answering.abort();
        }
    }
}
