use super::acts::Acts;
use crate::net;
use crate::words::{Act, Ask, Codec, Monitor, Tell, Wish, hear, say};
use anyhow::{Result, bail};
use std::net::{IpAddr, Ipv4Addr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite, ReadHalf, WriteHalf};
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

pub struct Wire {
    pub socket: UdpSocket,
    pub acts: Mutex<Acts>,
    pub watch_only: AtomicBool,
    pub stop: AtomicBool,
    pub events: UnboundedSender<Event>,
}

impl Wire {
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

    pub fn watch(&self, only: bool) {
        self.act(Act::Release);
        self.watch_only.store(only, Ordering::Relaxed);
    }

    pub fn event(&self, event: Event) {
        let _ = self.events.send(event);
    }
}

pub struct Talk<S> {
    pub wire: Arc<Wire>,
    pub events: UnboundedReceiver<Event>,
    reader: ReadHalf<S>,
    writer: WriteHalf<S>,
}

pub async fn meet<S>(stream: S, peer: IpAddr, codecs: Vec<Codec>, wish: Wish, monitor: u32) -> Result<Talk<S>>
where
    S: AsyncRead + AsyncWrite + Send + 'static,
{
    let (mut reader, mut writer) = tokio::io::split(stream);
    let socket = net::socket(if peer.is_loopback() { peer } else { Ipv4Addr::UNSPECIFIED.into() })?;
    say(&mut writer, &Ask::Hello { port: socket.local_addr()?.port(), codecs, wish, monitor }).await?;
    let hello = tokio::time::timeout(Duration::from_secs(10), hear(&mut reader)).await;
    let Tell::Welcome { port, monitors } = hello?? else { bail!("Das andere Gerät antwortet unverständlich.") };
    socket.connect((peer, port))?;
    let (sender, events) = unbounded_channel();
    let _ = sender.send(Event::Monitors(monitors));
    let wire = Arc::new(Wire { socket, acts: Mutex::default(), watch_only: AtomicBool::new(false), stop: AtomicBool::new(false), events: sender });
    Ok(Talk { wire, events, reader, writer })
}

pub async fn talk<R, W>(mut reader: R, mut writer: W, wire: Arc<Wire>, mut asks: UnboundedReceiver<Ask>, take: impl Fn(Tell))
where
    R: AsyncRead + Unpin,
    W: AsyncWrite + Unpin,
{
    let listening = async {
        loop {
            match hear(&mut reader).await? {
                Tell::Welcome { .. } => {}
                Tell::Monitors(monitors) => wire.event(Event::Monitors(monitors)),
                Tell::Picture { codec, width, height, monitor, encoder } => wire.event(Event::Picture { codec, width, height, monitor, encoder }),
                Tell::Trouble(trouble) => wire.event(Event::Trouble(trouble)),
                word => take(word),
            }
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
    wire.stop.store(true, Ordering::Relaxed);
    wire.event(Event::Closed(ended.err().map(|_| "Die Verbindung wurde getrennt.".into())));
}

impl<S> Talk<S> {
    pub fn split(self) -> (Arc<Wire>, UnboundedReceiver<Event>, ReadHalf<S>, WriteHalf<S>) {
        (self.wire, self.events, self.reader, self.writer)
    }
}
