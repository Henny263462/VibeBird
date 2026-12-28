use crate::hub::Hub;
use crate::saved;
use gpui::Context;
use tokio::sync::watch;
use vibebird_link::Stream;
use vibebird_remote::{HOST_PORT, HostKey, pipe, serve};

#[derive(Default)]
pub struct Reach {
    listener: Option<Stream>,
    _guests: Option<watch::Sender<()>>,
    pub problem: Option<String>,
}

impl Drop for Reach {
    fn drop(&mut self) {
        if let Some(listener) = &self.listener {
            listener.close();
        }
    }
}

impl Reach {
    pub fn is_open(&self) -> bool {
        self.listener.is_some()
    }

    pub fn switch(hub: &mut Hub, on: bool, cx: &mut Context<Hub>) {
        hub.saved.reachable = on;
        hub.saved.store();
        if on {
            Self::open(hub, cx);
        } else {
            hub.reach = Self::default();
        }
        cx.notify();
    }

    pub fn open(hub: &mut Hub, cx: &mut Context<Hub>) {
        if hub.reach.is_open() {
            return;
        }
        let opening = hub.blocking(|net| net.listen("tcp", &format!(":{HOST_PORT}")));
        cx.spawn(async move |this, cx| {
            let opened = opening.await;
            let _ = this.update(cx, |hub, cx| {
                match opened {
                    Ok(listener) if hub.saved.reachable => {
                        let (guests, leave) = watch::channel(());
                        Self::answer(hub, listener.clone(), leave);
                        hub.reach = Self { listener: Some(listener), _guests: Some(guests), problem: None };
                    }
                    Ok(listener) => listener.close(),
                    Err(problem) => hub.reach.problem = Some(problem),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn answer(hub: &Hub, listener: Stream, leave: watch::Receiver<()>) {
        let Some(net) = hub.net.clone() else { return };
        let runtime = hub.runtime.clone();
        std::thread::spawn(move || {
            let Ok(key) = HostKey::load(&saved::folder().join("host.key")) else { return };
            while let Ok((stream, _)) = net.accept(&listener) {
                let (key, mut leave) = (key.clone(), leave.clone());
                runtime.spawn(async move {
                    tokio::select! {
                        _ = serve(pipe(stream), &key) => {}
                        _ = leave.changed() => {}
                    }
                });
            }
        });
    }
}
