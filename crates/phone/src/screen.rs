use crate::keys::scan;
use crate::video::{Frame, frame};
use crate::words::{Arrow, News, Trouble, Wish};
use std::net::IpAddr;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::mpsc::{UnboundedSender, unbounded_channel};
use vibebird_screen::net::join::Whole;
use vibebird_screen::net::packet;
use vibebird_screen::sound::tones::{Ear, Tones};
use vibebird_screen::view::ears::{self, Eyes};
use vibebird_screen::view::wire::{Wire, meet, talk};
use vibebird_screen::words::{Act, Ask, Codec, Tell};

const CODECS: [Codec; 2] = [Codec::H264, Codec::Hevc];

#[uniffi::export(with_foreign)]
pub trait ScreenWatcher: Send + Sync {
    fn frame(&self, frame: Frame);
    fn news(&self, news: News);
    fn pointer(&self, shape: Arrow);
    fn pointer_shown(&self, shown: bool);
    fn clip(&self, text: String);
}

struct Phone {
    watcher: Arc<dyn ScreenWatcher>,
    tones: Arc<Tones>,
    ear: Option<Ear>,
}

impl Eyes for Phone {
    fn frame(&mut self, whole: Whole) {
        if let Some(frame) = frame(&whole.data, whole.key) {
            self.watcher.frame(frame);
        }
    }

    fn sound(&mut self, number: u32, body: &[u8]) {
        if let Some(ear) = &mut self.ear {
            self.tones.put(ear.hear(number, body));
        }
    }

    fn decode(&self) -> f32 {
        0.
    }
}

#[derive(uniffi::Object)]
pub struct Screen {
    wire: Arc<Wire>,
    ask: Mutex<Option<UnboundedSender<Ask>>>,
    tones: Arc<Tones>,
    can_type: bool,
}

impl Drop for Screen {
    fn drop(&mut self) {
        self.close();
    }
}

impl Screen {
    pub(crate) async fn open<S>(
        stream: S,
        peer: IpAddr,
        wish: Wish,
        monitor: u32,
        watcher: Arc<dyn ScreenWatcher>,
        can_type: bool,
    ) -> Result<Arc<Self>, Trouble>
    where
        S: AsyncRead + AsyncWrite + Send + 'static,
    {
        let met = meet(stream, peer, CODECS.to_vec(), wish.into(), monitor).await.map_err(Trouble::new)?;
        let (wire, mut events, reader, writer) = met.split();
        let tones = Arc::new(Tones::default());
        let mut phone = Phone { watcher: watcher.clone(), tones: tones.clone(), ear: Ear::new().ok() };
        let listening = wire.clone();
        std::thread::Builder::new().name("ears".into()).spawn(move || ears::run(&listening, &mut phone)).map_err(Trouble::new)?;
        let teller = watcher.clone();
        tokio::spawn(async move {
            while let Some(event) = events.recv().await {
                if let Some(news) = News::from(event) {
                    teller.news(news);
                }
            }
        });
        let (ask, asks) = unbounded_channel();
        let inside = wire.clone();
        tokio::spawn(async move {
            let take = |word| match word {
                Tell::Pointer(shape) => watcher.pointer(shape.into()),
                Tell::PointerShown(shown) => watcher.pointer_shown(shown),
                Tell::Clip(text) => watcher.clip(text),
                _ => {}
            };
            talk(reader, writer, inside, asks, take).await;
        });
        Ok(Arc::new(Self { wire, ask: Mutex::new(Some(ask)), tones, can_type }))
    }

    fn ask(&self, word: Ask) {
        if let Some(ask) = &*self.ask.lock().unwrap() {
            let _ = ask.send(word);
        }
    }
}

fn part(value: f32) -> u16 {
    (value.clamp(0., 1.) * 65535.) as u16
}

#[uniffi::export]
impl Screen {
    pub fn wish(&self, wish: Wish) {
        self.ask(Ask::Wish(wish.into()));
    }

    pub fn monitor(&self, monitor: u32) {
        self.ask(Ask::Monitor(monitor));
    }

    pub fn watch(&self, only: bool) {
        self.wire.watch(only);
    }

    pub fn point(&self, x: f32, y: f32) {
        self.wire.act(Act::Move { x: part(x), y: part(y) });
    }

    pub fn nudge(&self, x: i16, y: i16) {
        self.wire.act(Act::Nudge { x, y });
    }

    pub fn button(&self, which: u8, down: bool) {
        self.wire.act(Act::Button { which, down });
    }

    pub fn wheel(&self, x: i16, y: i16) {
        self.wire.act(Act::Wheel { x, y });
    }

    pub fn key(&self, usage: u16, down: bool) {
        if let Some(code) = scan(usage) {
            self.wire.act(Act::Key { code, down });
        }
    }

    pub fn write(&self, text: String) {
        if self.can_type {
            text.chars().for_each(|letter| self.wire.act(Act::Type(letter)));
        }
    }

    pub fn can_write(&self) -> bool {
        self.can_type
    }

    pub fn release(&self) {
        self.wire.act(Act::Release);
    }

    pub fn clip(&self, text: String) {
        self.ask(Ask::Clip(text));
    }

    pub fn sound(&self, frames: u32) -> Vec<u8> {
        self.tones.fill(frames as usize * 2).into_iter().flat_map(i16::to_le_bytes).collect()
    }

    pub fn again(&self) {
        let _ = self.wire.socket.send(&packet::fresh());
    }

    pub fn close(&self) {
        self.wire.act(Act::Release);
        self.wire.stop.store(true, Relaxed);
        self.ask.lock().unwrap().take();
    }
}
