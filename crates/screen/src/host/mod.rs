pub mod awake;
mod desk;
#[cfg(test)]
mod dragging;
mod ears;
mod film;
mod post;
pub mod press;
#[cfg(feature = "trial")]
pub mod proof;
#[cfg(test)]
mod strain;
#[cfg(test)]
mod typing;

use crate::net::packet::Pong;
use crate::net::rate::Rate;
use crate::net::split::Shelf;
use crate::words::{Ask, Monitor, Tell, hear, say};
use crate::{clip, net, sound};
use anyhow::{Result, bail};
use std::net::{IpAddr, UdpSocket};
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Instant;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::mpsc::UnboundedSender;

pub(crate) struct Line {
    pub socket: UdpSocket,
    pub shelf: Mutex<Shelf>,
    pub rate: Mutex<Rate>,
    pub monitor: Mutex<Option<Monitor>>,
    pub heard: Mutex<Instant>,
    pub newest: AtomicU32,
    pub done: AtomicU32,
    pub encode: AtomicU16,
    pub fresh: AtomicBool,
    pub stop: AtomicBool,
}

impl Line {
    pub fn new(socket: UdpSocket, most: u32) -> Self {
        Self {
            socket,
            shelf: Mutex::default(),
            rate: Mutex::new(Rate::new(most)),
            monitor: Mutex::default(),
            heard: Mutex::new(Instant::now()),
            newest: AtomicU32::new(0),
            done: AtomicU32::new(0),
            encode: AtomicU16::new(0),
            fresh: AtomicBool::new(false),
            stop: AtomicBool::new(false),
        }
    }

    pub fn stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    pub fn pong(&self, stamp: u32) -> Pong {
        Pong {
            stamp,
            newest: self.newest.load(Ordering::Relaxed),
            done: self.done.load(Ordering::Relaxed),
            encode: self.encode.load(Ordering::Relaxed),
        }
    }
}

struct Ending(Arc<Line>);

impl Drop for Ending {
    fn drop(&mut self) {
        self.0.stop.store(true, Ordering::Relaxed);
    }
}

pub type Teller = UnboundedSender<Tell>;

pub async fn serve<S>(stream: S, own: IpAddr, peer: IpAddr) -> Result<()>
where
    S: AsyncRead + AsyncWrite + Send + 'static,
{
    let (mut reader, mut writer) = tokio::io::split(stream);
    let Ask::Hello { port, codecs, wish, monitor } = hear(&mut reader).await? else { bail!("Unbekannte Begrüßung") };
    let socket = net::socket(own)?;
    socket.connect((peer, port))?;
    let monitors = crate::video::grab::outputs().into_iter().map(|output| output.about).collect();
    say(&mut writer, &Tell::Welcome { port: socket.local_addr()?.port(), monitors }).await?;
    let line = Arc::new(Line::new(socket, wish.most_kilobits()));
    let _ending = Ending(line.clone());
    let (tell, mut tells) = tokio::sync::mpsc::unbounded_channel();
    let (order, orders) = mpsc::channel();
    let film = film::Film::new(line.clone(), tell.clone(), codecs, wish, monitor);
    std::thread::Builder::new().name("film".into()).spawn(move || film.run(&orders))?;
    std::thread::Builder::new().name("ears".into()).spawn({
        let line = line.clone();
        move || ears::run(&line)
    })?;
    let sound = sound::record::Recorder::new({
        let line = line.clone();
        move |packet: &[u8]| drop(line.socket.send(packet))
    });
    sound.switch(wish.sound);
    let clipboard = clip::Clipboard::watch(move |text| drop(tell.send(Tell::Clip(text))));
    clipboard.switch(wish.clipboard);
    let listening = async {
        loop {
            match hear(&mut reader).await? {
                Ask::Clip(text) => clipboard.put(text),
                Ask::Hello { .. } => bail!("Doppelte Begrüßung"),
                ask => {
                    if let Ask::Wish(wish) = &ask {
                        sound.switch(wish.sound);
                        clipboard.switch(wish.clipboard);
                    }
                    order.send(ask)?;
                }
            }
        }
    };
    let telling = async {
        while let Some(word) = tells.recv().await {
            say(&mut writer, &word).await?;
        }
        Ok(())
    };
    tokio::select! {
        ended = listening => ended,
        ended = telling => ended,
    }
}
