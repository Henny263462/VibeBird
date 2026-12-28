pub mod acts;
mod canvas;
mod cursor;
mod ears;
mod keys;
pub mod pane;
mod show;

use crate::words::{Act, Ask, Codec, Mode, Monitor, Shape, Tell, Wish, hear, say};
use crate::{clip, net, video};
use acts::Acts;
use anyhow::{Result, bail};
use std::net::{IpAddr, Ipv4Addr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, mpsc};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Stats {
    pub frames: f32,
    pub megabits: f32,
    pub trip: f32,
    pub encode: f32,
    pub decode: f32,
    pub queue: f32,
    pub loss: f32,
}

impl Stats {
    pub fn delay(&self) -> f32 {
        self.trip / 2. + self.encode + self.decode + self.queue
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Monitors(Vec<Monitor>),
    Picture { codec: Codec, width: u32, height: u32, monitor: u32, encoder: String },
    Trouble(Option<String>),
    Stats(Stats),
    Edge(bool),
    Full,
    Closed(Option<String>),
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Place {
    pub window: isize,
    pub width: u32,
    pub height: u32,
    pub hidden: u32,
    pub picture: (u32, u32),
}

pub(crate) struct Shared {
    pub socket: UdpSocket,
    pub acts: Mutex<Acts>,
    pub place: Mutex<Place>,
    pub shape: Mutex<Option<Shape>>,
    pub shown: AtomicBool,
    pub game: AtomicBool,
    pub watch_only: AtomicBool,
    pub grab_keys: AtomicBool,
    pub stop: AtomicBool,
    pub events: UnboundedSender<Event>,
}

impl Shared {
    pub fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    pub fn act(&self, act: Act) {
        if self.watch_only.load(Ordering::Relaxed) {
            return;
        }
        let packet = self.acts.lock().unwrap().push(act);
        let _ = self.socket.send(&packet);
    }

    pub fn event(&self, event: Event) {
        let _ = self.events.send(event);
    }

    pub fn poke(&self) {
        pane::poke(self.place.lock().unwrap().window);
    }
}

pub struct Viewer {
    pub(crate) shared: Arc<Shared>,
    ask: UnboundedSender<Ask>,
    clipboard: Arc<clip::Clipboard>,
}

impl Drop for Viewer {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
    }
}

fn codecs() -> Vec<Codec> {
    static KNOWN: OnceLock<Vec<Codec>> = OnceLock::new();
    let look = || video::codec::begin().and_then(|()| video::gpu::Gpu::on(None)).map(|gpu| video::pick::readable(&gpu));
    KNOWN.get_or_init(|| look().unwrap_or_else(|_| vec![Codec::H264])).clone()
}

pub async fn open<S>(stream: S, peer: IpAddr, wish: Wish, monitor: u32) -> Result<(Viewer, UnboundedReceiver<Event>)>
where
    S: AsyncRead + AsyncWrite + Send + 'static,
{
    let codecs = tokio::task::spawn_blocking(codecs).await?;
    let (mut reader, mut writer) = tokio::io::split(stream);
    let socket = net::socket(if peer.is_loopback() { peer } else { Ipv4Addr::UNSPECIFIED.into() })?;
    say(&mut writer, &Ask::Hello { port: socket.local_addr()?.port(), codecs, wish, monitor }).await?;
    let hello = tokio::time::timeout(Duration::from_secs(10), hear(&mut reader)).await;
    let Tell::Welcome { port, monitors } = hello?? else { bail!("Das andere Gerät antwortet unverständlich.") };
    socket.connect((peer, port))?;
    let (events, received) = unbounded_channel();
    let _ = events.send(Event::Monitors(monitors));
    let shared = Arc::new(Shared {
        socket,
        acts: Mutex::default(),
        place: Mutex::default(),
        shape: Mutex::default(),
        shown: AtomicBool::new(true),
        game: AtomicBool::new(wish.mode == Mode::Game),
        watch_only: AtomicBool::new(false),
        grab_keys: AtomicBool::new(true),
        stop: AtomicBool::new(false),
        events,
    });
    let (frames, waiting) = mpsc::channel();
    let (ask, mut asks) = unbounded_channel();
    std::thread::Builder::new().name("show".into()).spawn({
        let shared = shared.clone();
        move || show::run(&shared, &waiting)
    })?;
    std::thread::Builder::new().name("ears".into()).spawn({
        let shared = shared.clone();
        move || ears::run(&shared, &frames)
    })?;
    let clipboard = Arc::new(clip::Clipboard::watch({
        let ask = ask.clone();
        move |text| drop(ask.send(Ask::Clip(text)))
    }));
    clipboard.switch(wish.clipboard);
    let (inside, pasted) = (shared.clone(), clipboard.clone());
    tokio::spawn(async move {
        let listening = async {
            loop {
                take(hear(&mut reader).await?, &inside, &pasted);
            }
        };
        let asking = async {
            while let Some(word) = asks.recv().await {
                say(&mut writer, &word).await?;
            }
            Ok(())
        };
        let ended: Result<()> = tokio::select! {
            ended = listening => ended,
            ended = asking => ended,
        };
        inside.stop.store(true, Ordering::Relaxed);
        inside.event(Event::Closed(ended.err().map(|_| "Die Verbindung wurde getrennt.".into())));
    });
    Ok((Viewer { shared, ask, clipboard }, received))
}

fn take(word: Tell, shared: &Shared, clipboard: &clip::Clipboard) {
    match word {
        Tell::Welcome { .. } => {}
        Tell::Monitors(monitors) => shared.event(Event::Monitors(monitors)),
        Tell::Picture { codec, width, height, monitor, encoder } => shared.event(Event::Picture { codec, width, height, monitor, encoder }),
        Tell::Pointer(shape) => {
            *shared.shape.lock().unwrap() = Some(shape);
            shared.poke();
        }
        Tell::PointerShown(shown) => {
            shared.shown.store(shown, Ordering::Relaxed);
            shared.poke();
        }
        Tell::Clip(text) => clipboard.put(text),
        Tell::Trouble(trouble) => shared.event(Event::Trouble(trouble)),
    }
}

impl Viewer {
    pub fn wish(&self, wish: Wish) {
        self.shared.game.store(wish.mode == Mode::Game, Ordering::Relaxed);
        self.clipboard.switch(wish.clipboard);
        let _ = self.ask.send(Ask::Wish(wish));
        self.shared.poke();
    }

    pub fn monitor(&self, monitor: u32) {
        let _ = self.ask.send(Ask::Monitor(monitor));
    }

    pub fn watch_only(&self, on: bool) {
        self.shared.act(Act::Release);
        self.shared.watch_only.store(on, Ordering::Relaxed);
    }

    pub fn grab_keys(&self, on: bool) {
        self.shared.grab_keys.store(on, Ordering::Relaxed);
    }

    pub fn act(&self, act: Act) {
        self.shared.act(act);
    }
}
