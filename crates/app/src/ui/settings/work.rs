use vibebird_speech::say;
use super::Settings;
use crate::account::readable;
use crate::system;
use gpui::{AsyncWindowContext, Context, Entity, WeakEntity, Window};
use gpui_component::input::InputState;
use vibebird_link::{Change, Config, Error, NetBird, Network, Profile};

type Found = (Result<Config, Error>, Vec<Network>, Vec<Profile>);

async fn look(net: NetBird) -> Found {
    (net.config().await, net.networks().await.unwrap_or_default(), net.profiles().await.unwrap_or_default())
}

impl Settings {
    pub(super) fn load(&mut self, fill: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.run(|_| async { Ok(()) }, fill, false, window, cx);
    }

    pub(super) fn complain(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.trouble = Some(text.into());
        cx.notify();
    }

    pub(super) fn reconnect(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.pending = false;
        self.run(|net| async move { net.reconnect().await }, true, false, window, cx);
    }

    pub(super) fn apply(&mut self, mut change: Change, window: &mut Window, cx: &mut Context<Self>) {
        change.profile = self.profiles.iter().find(|profile| profile.active).map(|profile| profile.id.clone()).unwrap_or_default();
        let work = |net: NetBird| async move {
            match net.change(change.clone()).await {
                Err(Error::NetBird(text)) if text.to_lowercase().contains("privileg") => {
                    let asked =
                        tokio::task::spawn_blocking(move || system::change_as_admin(&format!("{} {}", system::CHANGE, change.to_text()))).await;
                    match asked {
                        Ok(true) => Ok(()),
                        _ => Err(Error::NetBird(say("Ohne Administratorrechte lässt sich das nicht ändern.").into())),
                    }
                }
                other => other,
            }
        };
        self.run(work, true, true, window, cx);
    }

    pub(super) fn run<F, R>(&mut self, work: F, fill: bool, compare: bool, window: &mut Window, cx: &mut Context<Self>)
    where
        F: FnOnce(NetBird) -> R + Send + 'static,
        R: Future<Output = Result<(), Error>> + Send + 'static,
    {
        self.busy = true;
        self.trouble = None;
        let asking = self.hub.read(cx).ask(move |net| async move {
            let done = work(net.clone()).await;
            Ok((done, look(net).await))
        });
        cx.spawn_in(window, async move |this: WeakEntity<Self>, cx: &mut AsyncWindowContext| {
            let found = asking.await;
            let _ = this.update_in(cx, |settings, window, cx| {
                settings.busy = false;
                if let Ok((done, found)) = found {
                    settings.trouble = done.err().map(|error| readable(&error));
                    settings.take(found, fill, compare, window, cx);
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn take(&mut self, (config, networks, profiles): Found, fill: bool, compare: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.networks = networks;
        self.profiles = profiles;
        let Ok(config) = config else { return };
        let plain = |config: &Config| Config { silent: false, manual_start: false, ..config.clone() };
        if compare && self.config.as_ref().is_some_and(|old| plain(old) != plain(&config)) {
            self.pending = true;
        }
        if fill {
            let mut write = |field: &Entity<InputState>, text: String| field.update(cx, |field, cx| field.set_value(text, window, cx));
            write(&self.fields.port, config.port.to_string());
            write(&self.fields.mtu, config.mtu.to_string());
            write(&self.fields.interface, config.interface.clone());
            write(&self.fields.server, config.server.trim_end_matches(":443").to_string());
            write(&self.fields.seconds, config.ssh_seconds.to_string());
        }
        self.hub.update(cx, |hub, _| hub.quiet = config.silent);
        self.config = Some(config);
    }
}
