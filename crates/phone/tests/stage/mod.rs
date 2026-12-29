use anyhow::{Result, bail};
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::io::{AsyncRead, AsyncWrite, AsyncWriteExt};
use vibebird_remote::{Came, Deed, Extra, HostKey, Lan, Mail, Meeting, Packed, Peer, Power, answer};
use vibebird_screen::net::packet::{self, Packet, Pong};
use vibebird_screen::net::split::{Shelf, split};
use vibebird_screen::sound::{FRAME, opus::Packer};
use vibebird_screen::words::{Act, Ask, Monitor, Shape, Tell, hear, say};

const GREETING: &str = "SSH-2.0-VibeBird_desktop 9.9.9;Windows 11";
const PICTURE: Duration = Duration::from_millis(33);
const TONE: Duration = Duration::from_millis(10);
const EDGE: u32 = 24;

pub type Diary = Arc<Mutex<Vec<String>>>;

#[derive(Clone)]
pub struct Film {
    pub frames: Vec<(bool, Vec<u8>)>,
    pub size: (u32, u32),
}

struct Table {
    folder: PathBuf,
    diary: Diary,
    waiting: Mutex<Vec<Packed>>,
}

impl Mail for Table {
    fn folder(&self) -> Option<PathBuf> {
        Some(self.folder.join("angekommen"))
    }

    fn takes_text(&self) -> bool {
        true
    }

    fn came(&self, _: IpAddr, what: Came) {
        let line = match what {
            Came::Files(paths) => paths.iter().filter_map(|path| path.file_name()).map(|name| format!("Datei {}", name.to_string_lossy())).collect(),
            Came::Text(text) => vec![format!("Text {text}")],
        };
        self.diary.lock().unwrap().extend(line);
    }

    fn waiting(&self, _: IpAddr) -> Vec<Packed> {
        self.waiting.lock().unwrap().clone()
    }

    fn taken(&self, _: IpAddr, id: &str) {
        self.waiting.lock().unwrap().retain(|packed| packed.parcel.id != id);
        self.diary.lock().unwrap().push(format!("Abgeholt {id}"));
    }
}

struct Button(Diary);

impl Power for Button {
    fn lans(&self) -> Vec<Lan> {
        vec![Lan { mac: [2, 0, 0, 0, 0, 1], address: [192, 0, 2, 11].into(), prefix: 24 }]
    }

    fn act(&self, deed: Deed) {
        self.0.lock().unwrap().push(format!("Taste {deed:?}"));
    }
}

fn letters(folder: &Path) -> Vec<Packed> {
    let note = folder.join("Packliste.txt");
    std::fs::write(&note, "Zelt\nLampe\n").unwrap();
    let mut all = vec![Packed::files(&[note]).unwrap(), Packed::text("https://netbird.io".into())];
    all.iter_mut().enumerate().for_each(|(index, packed)| packed.parcel.id = format!("brief-{index}"));
    all
}

pub async fn open(address: SocketAddr, folder: &Path, film: Film, peers: Vec<Peer>, diary: Diary) -> Result<()> {
    let key = HostKey::load_as(&folder.join("stage.key"), GREETING)?;
    let table = Table { folder: folder.into(), diary: diary.clone(), waiting: Mutex::new(letters(folder)) };
    let power = Arc::new(Button(diary.clone()));
    let extra = Extra::new(move |meeting| {
        let (film, diary) = (film.clone(), diary.clone());
        tokio::spawn(async move { drop(show(meeting, film, diary).await) });
    });
    answer(address, key, |_| true, extra.roster(move || peers.clone()).mail(Arc::new(table)).power(power)).await;
    Ok(())
}

fn monitors((width, height): (u32, u32)) -> Vec<Monitor> {
    let monitor =
        |index: i32| Monitor { name: format!("Monitor {index}"), left: (index - 1) * width as i32, top: 0, width, height, main: index == 1 };
    (1..=2).map(monitor).collect()
}

fn arrow() -> Shape {
    let inside = |x: u32, y: u32| x <= y && x * 10 <= 160 - y * 2 && y < 20;
    let pixel = |at: u32| {
        let (x, y) = (at % EDGE, at / EDGE);
        let border = inside(x, y) && !(x > 0 && inside(x + 1, y) && inside(x, y + 1));
        if border { [0, 0, 0, 255] } else { [255, 255, 255, if inside(x, y) { 255 } else { 0 }] }
    };
    Shape { width: EDGE, height: EDGE, hot_x: 0, hot_y: 0, pixels: (0..EDGE * EDGE).flat_map(pixel).collect() }
}

async fn show(meeting: Meeting, film: Film, diary: Diary) -> Result<()> {
    let Meeting { stream, own, peer, visit: _visit } = meeting;
    let (mut reader, mut writer) = tokio::io::split(stream);
    let Ask::Hello { port, .. } = hear(&mut reader).await? else { bail!("Hello") };
    let socket = UdpSocket::bind((own, 0))?;
    socket.connect((peer as IpAddr, port))?;
    socket.set_nonblocking(true)?;
    say(&mut writer, &Tell::Welcome { port: socket.local_addr()?.port(), monitors: monitors(film.size) }).await?;
    greet(&mut writer, film.size, 0).await?;
    let playing = play(&socket, &film, &diary);
    tokio::select! {
        ended = playing => ended,
        ended = listen(&mut reader, &mut writer, film.size, &diary) => ended,
    }
}

async fn greet(writer: &mut (impl AsyncWrite + Unpin), (width, height): (u32, u32), monitor: u32) -> Result<()> {
    let codec = vibebird_screen::words::Codec::H264;
    say(writer, &Tell::Picture { codec, width, height, monitor, encoder: "Bühne".into() }).await?;
    say(writer, &Tell::Pointer(arrow())).await
}

async fn listen(reader: &mut (impl AsyncRead + Unpin), writer: &mut (impl AsyncWriteExt + Unpin), size: (u32, u32), diary: &Diary) -> Result<()> {
    loop {
        let ask = hear(reader).await?;
        diary.lock().unwrap().push(format!("{ask:?}"));
        match ask {
            Ask::Monitor(monitor) => greet(writer, size, monitor).await?,
            Ask::Clip(text) => say(writer, &Tell::Clip(format!("zurück: {text}"))).await?,
            _ => {}
        }
    }
}

async fn play(socket: &UdpSocket, film: &Film, diary: &Diary) -> Result<()> {
    let (mut shelf, mut packer, begun) = (Shelf::default(), Packer::new()?, Instant::now());
    let (mut frame, mut at, mut done, mut tones, mut fresh) = (0u32, 0usize, 0u32, 0u32, true);
    let mut buffer = [0u8; 2048];
    loop {
        while let Ok(length) = socket.recv(&mut buffer) {
            match packet::read(&buffer[..length]) {
                Some(Packet::Acts(first, acts)) => {
                    let fresh = acts.iter().skip(done.saturating_sub(first) as usize).filter(|act| **act != Act::Skip);
                    diary.lock().unwrap().extend(fresh.map(|act| format!("{act:?}")));
                    done = done.max(first + acts.len() as u32);
                }
                Some(Packet::Report(report)) => {
                    let _ = socket.send(&packet::pong(&Pong { stamp: report.stamp, newest: frame, done, encode: 40 }));
                }
                Some(Packet::Miss(missing, pieces)) => shelf.find(missing, &pieces).for_each(|packet| drop(socket.send(packet))),
                Some(Packet::Fresh) => fresh = true,
                _ => {}
            }
        }
        if begun.elapsed() >= PICTURE * frame {
            if std::mem::take(&mut fresh) {
                at = 0;
            }
            let (key, data) = &film.frames[at];
            at = (at + 1) % film.frames.len();
            frame += 1;
            let packets = split(frame, *key, (begun.elapsed().as_micros() / 100) as u32, data, 0.05);
            packets.iter().for_each(|packet| drop(socket.send(packet)));
            shelf.keep(frame, packets);
        }
        if begun.elapsed() >= TONE * tones {
            let body = packer.pack(&[0; FRAME * 2]);
            let _ = socket.send(&packet::sound(tones, &[&(body.len() as u16).to_le_bytes()[..], &body].concat()));
            tones += 1;
        }
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
}
