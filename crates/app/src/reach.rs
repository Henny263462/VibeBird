use crate::hub::Hub;
use crate::saved;
use gpui::Context;
use std::sync::{Arc, Mutex};
use tokio::sync::watch;
use vibebird_link::Stream;
use vibebird_remote::{HOST_PORT, HostKey, pipe, serve};

type Door = Arc<Mutex<Option<watch::Sender<()>>>>;

#[derive(Default)]
pub struct Reach {
    listener: Option<Stream>,
    door: Door,
    pub problem: Option<String>,
}

impl Drop for Reach {
    fn drop(&mut self) {
        self.door.lock().unwrap().take();
        if let Some(listener) = &self.listener {
            listener.close();
        }
    }
}

impl Reach {
    pub fn switch(hub: &mut Hub, on: bool, cx: &mut Context<Hub>) {
        hub.saved.reachable = on;
        hub.saved.store();
        hub.reach.problem = None;
        if on {
            Self::open(hub, cx);
        } else {
            hub.reach.door.lock().unwrap().take();
        }
        cx.notify();
    }

    pub fn open(hub: &mut Hub, cx: &mut Context<Hub>) {
        hub.reach.door.lock().unwrap().get_or_insert_with(|| watch::channel(()).0);
        if hub.reach.listener.is_some() {
            return;
        }
        let opening = hub.blocking(|net| net.listen("tcp", &format!(":{HOST_PORT}")));
        cx.spawn(async move |this, cx| {
            let opened = opening.await;
            let _ = this.update(cx, |hub, cx| {
                match opened {
                    Ok(listener) if hub.reach.listener.is_none() && hub.saved.signed_in => {
                        Self::answer(hub, listener.clone());
                        hub.reach.listener = Some(listener);
                    }
                    Ok(listener) => listener.close(),
                    Err(problem) => hub.reach.problem = Some(problem),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn answer(hub: &Hub, listener: Stream) {
        let Some(net) = hub.net.clone() else { return };
        let (runtime, door) = (hub.runtime.clone(), hub.reach.door.clone());
        std::thread::spawn(move || {
            let Ok(key) = HostKey::load(&saved::folder().join("host.key")) else { return };
            while let Ok((stream, _)) = net.accept(&listener) {
                let Some(mut leave) = door.lock().unwrap().as_ref().map(watch::Sender::subscribe) else {
                    stream.close();
                    continue;
                };
                let (key, line) = (key.clone(), stream.clone());
                runtime.spawn(async move {
                    tokio::select! {
                        _ = serve(pipe(stream), &key) => {}
                        _ = leave.changed() => line.close(),
                    }
                });
            }
        });
    }
}
