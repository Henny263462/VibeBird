mod landed;
mod mail;
mod picture;
pub mod slip;
mod strip;
mod window;

pub use landed::install;
pub use strip::strip;
pub use window::SendWindow;

use crate::connect::Trouble;
use crate::device::Target;
use crate::hub::Hub;
use gpui::Context;
use mail::{Letter, Letters, News};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::Duration;
use tokio::sync::mpsc::unbounded_channel;
use vibebird_remote::{Error, Packed, Progress};
use vibebird_speech::{fill, heard, say};

const FRAME: Duration = Duration::from_millis(150);
const LINGER: Duration = Duration::from_secs(8);

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Things {
    Files(Vec<PathBuf>),
    Text(String),
}

impl Things {
    pub fn pack(&self) -> vibebird_remote::Result<Packed> {
        match self {
            Self::Files(paths) => Packed::files(paths),
            Self::Text(text) => Ok(Packed::text(text.clone())),
        }
    }

    pub fn label(&self) -> String {
        match self {
            Self::Files(paths) => match paths.as_slice() {
                [one] => one.file_name().unwrap_or(one.as_os_str()).to_string_lossy().into_owned(),
                many => fill("{} Dateien", &[&many.len()]),
            },
            Self::Text(text) => text.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(80).collect(),
        }
    }
}

#[derive(Clone, PartialEq)]
pub enum State {
    Running,
    Waiting,
    Done,
    Failed(String),
}

#[derive(Clone)]
pub struct Sending {
    pub id: String,
    pub address: String,
    pub label: String,
    pub state: State,
    pub progress: Arc<Progress>,
}

impl Sending {
    fn new(id: String, address: String, things: &Things, state: State) -> Self {
        Self { id, address, label: things.label(), state, progress: Arc::default() }
    }
}

pub struct Post {
    pub sendings: Vec<Sending>,
    pub letters: Arc<Letters>,
    count: u64,
}

impl Post {
    pub fn begin(cx: &mut Context<Hub>) -> Self {
        picture::sweep();
        let (tell, mut told) = unbounded_channel();
        let letters = Arc::new(Letters::load(tell));
        cx.spawn(async move |this, cx| {
            while let Some(news) = told.recv().await {
                let _ = this.update(cx, |hub, cx| match news {
                    News::Came(from, what) => landed::show(hub, from, what, cx),
                    News::Taken(id) => hub.settle(&id, State::Done, cx),
                    News::Lost(id, reason) => hub.settle(&id, State::Failed(heard(&reason)), cx),
                });
            }
        })
        .detach();
        let sendings = letters.all().into_iter().map(|letter| Sending::new(letter.id, letter.to, &letter.things, State::Waiting)).collect();
        Self { sendings, letters, count: 0 }
    }

    pub fn is_busy(&self) -> bool {
        self.sendings.iter().any(|sending| sending.state == State::Running)
    }
}

impl Hub {
    pub fn send(&mut self, target: &Target, things: Things, cx: &mut Context<Self>) {
        self.post.count += 1;
        let id = format!("{}-{}", crate::device::now(), self.post.count);
        let waits = target.picks_up();
        let state = match waits {
            true if self.saved.reachable => State::Waiting,
            true => State::Failed(say("Damit das iPhone es abholen kann, schalte hier „Für deine Geräte erreichbar“ ein.").into()),
            false => State::Running,
        };
        if state == State::Waiting {
            self.post.letters.add(Letter { id: id.clone(), to: target.address.clone(), things: things.clone() });
        }
        let sending = Sending::new(id.clone(), target.address.clone(), &things, state);
        let progress = sending.progress.clone();
        self.post.sendings.retain(|old| old.address != target.address || matches!(old.state, State::Running | State::Waiting));
        self.post.sendings.push(sending);
        cx.notify();
        if waits {
            return;
        }
        let (connecting, runtime) = (self.connect(target.clone(), None, None, cx), self.runtime.clone());
        cx.spawn(async move |this, cx| {
            let work = async {
                let session = connecting.await.map_err(|trouble| match trouble {
                    Trouble::Failed(reason) => reason,
                    Trouble::Changed(_) => say("Das Gerät hat eine andere Kennung als beim letzten Mal.").into(),
                    Trouble::Access(_) => say("Benutzer oder Passwort stimmt nicht.").into(),
                })?;
                let giving = runtime.spawn(async move {
                    let packed = tokio::task::spawn_blocking(move || things.pack()).await.map_err(std::io::Error::other)??;
                    session.give(&packed, &progress).await
                });
                match giving.await {
                    Ok(Ok(())) => Ok(State::Done),
                    Ok(Err(Error::Cancelled)) => Err(heard(&Error::Cancelled.to_string())),
                    Ok(Err(error)) => Err(heard(&error.to_string())),
                    Err(error) => Err(heard(&error.to_string())),
                }
            };
            let state = work.await.unwrap_or_else(State::Failed);
            let _ = this.update(cx, |hub, cx| hub.settle(&id, state, cx));
        })
        .detach();
        self.tick(cx);
    }

    fn tick(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(FRAME).await;
                let busy = this.update(cx, |hub, cx| {
                    cx.notify();
                    hub.post.is_busy()
                });
                if !busy.unwrap_or(false) {
                    return;
                }
            }
        })
        .detach();
    }

    fn settle(&mut self, id: &str, state: State, cx: &mut Context<Self>) {
        let done = state == State::Done;
        self.post.sendings.retain(|sending| sending.id != id || !sending.progress.cancelled.load(Relaxed));
        if let Some(sending) = self.post.sendings.iter_mut().find(|sending| sending.id == id) {
            sending.state = state;
        }
        cx.notify();
        if done {
            let id = id.to_string();
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(LINGER).await;
                let _ = this.update(cx, |hub, cx| hub.forget(&id, cx));
            })
            .detach();
        }
        if cx.windows().is_empty() && !self.saved.reachable && !self.post.is_busy() {
            cx.defer(crate::leave);
        }
    }

    pub fn forget(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(at) = self.post.sendings.iter().position(|sending| sending.id == id) else { return };
        match self.post.sendings[at].state {
            State::Running => self.post.sendings[at].progress.cancelled.store(true, Relaxed),
            State::Waiting => {
                self.post.letters.drop_letter(id);
                self.post.sendings.remove(at);
            }
            _ => drop(self.post.sendings.remove(at)),
        }
        cx.notify();
    }
}
