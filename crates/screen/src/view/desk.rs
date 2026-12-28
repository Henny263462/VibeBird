use super::wire::{Event, Wire, meet, talk};
use super::{ears, pane, show};
use crate::net::join::Whole;
use crate::sound::play::Player;
use crate::words::{Act, Ask, Codec, Mode, Shape, Tell, Wish};
use crate::{clip, video};
use anyhow::Result;
use std::net::IpAddr;
use std::ops::Deref;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock, mpsc};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Place {
    pub window: isize,
    pub width: u32,
    pub height: u32,
    pub hidden: u32,
    pub picture: (u32, u32),
}

pub(crate) struct Shared {
    pub wire: Arc<Wire>,
    pub place: Mutex<Place>,
    pub shape: Mutex<Option<Shape>>,
    pub shown: AtomicBool,
    pub game: AtomicBool,
    pub grab_keys: AtomicBool,
}

impl Deref for Shared {
    type Target = Wire;

    fn deref(&self) -> &Wire {
        &self.wire
    }
}

impl Shared {
    pub fn poke(&self) {
        pane::poke(self.place.lock().unwrap().window);
    }
}

struct Window {
    frames: mpsc::Sender<Whole>,
    player: Option<Player>,
}

impl ears::Eyes for Window {
    fn frame(&mut self, whole: Whole) {
        let _ = self.frames.send(whole);
    }

    fn sound(&mut self, number: u32, body: &[u8]) {
        if let Some(player) = &mut self.player {
            player.hear(number, body);
        }
    }

    fn decode(&self) -> f32 {
        show::DECODE.load(Ordering::Relaxed) as f32 / 1000.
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
    let (wire, received, reader, writer) = meet(stream, peer, codecs, wish, monitor).await?.split();
    let shared = Arc::new(Shared {
        wire,
        place: Mutex::default(),
        shape: Mutex::default(),
        shown: AtomicBool::new(true),
        game: AtomicBool::new(wish.mode == Mode::Game),
        grab_keys: AtomicBool::new(true),
    });
    let (frames, waiting) = mpsc::channel();
    let (ask, asks) = unbounded_channel();
    std::thread::Builder::new().name("show".into()).spawn({
        let shared = shared.clone();
        move || show::run(&shared, &waiting)
    })?;
    std::thread::Builder::new().name("ears".into()).spawn({
        let wire = shared.wire.clone();
        move || ears::run(&wire, &mut Window { frames, player: Player::new().ok() })
    })?;
    let clipboard = Arc::new(clip::Clipboard::watch({
        let ask = ask.clone();
        move |text| drop(ask.send(Ask::Clip(text)))
    }));
    clipboard.switch(wish.clipboard);
    let (inside, pasted) = (shared.clone(), clipboard.clone());
    tokio::spawn(async move {
        let take = |word| match word {
            Tell::Pointer(shape) => {
                *inside.shape.lock().unwrap() = Some(shape);
                inside.poke();
            }
            Tell::PointerShown(shown) => {
                inside.shown.store(shown, Ordering::Relaxed);
                inside.poke();
            }
            Tell::Clip(text) => pasted.put(text),
            _ => {}
        };
        talk(reader, writer, inside.wire.clone(), asks, take).await;
    });
    Ok((Viewer { shared, ask, clipboard }, received))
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
        self.shared.watch(on);
    }

    pub fn grab_keys(&self, on: bool) {
        self.shared.grab_keys.store(on, Ordering::Relaxed);
    }

    pub fn act(&self, act: Act) {
        self.shared.act(act);
    }
}
