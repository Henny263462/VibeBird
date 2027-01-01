use super::awake::Awake;
use super::desk::Desk;
use super::post::Mail;
use super::{Line, Teller};
use crate::video::codec;
use crate::video::encoder::{Encoder, Plan};
use crate::video::grab::{Grab, News, Output, outputs};
use crate::video::quality::Kind;
use crate::video::{gpu, pick};
use crate::words::{Ask, Codec, Mode, Tell, Wish, mark};
use anyhow::{Context, Result};
use std::collections::HashSet;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST};

const POLISH: u32 = 20;
const POLISH_GAP: Duration = Duration::from_millis(40);
const QUIET: Duration = Duration::from_secs(3);
const SOFT_PIXELS: f32 = 2_100_000.;

static BROKEN: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Mutex::default);

pub struct Film {
    line: Arc<Line>,
    tell: Teller,
    codecs: Vec<Codec>,
    wish: Wish,
    monitor: u32,
    mail: Mail,
}

enum End {
    Over,
    Again,
}

impl Film {
    pub fn new(line: Arc<Line>, tell: Teller, codecs: Vec<Codec>, wish: Wish, monitor: u32) -> Self {
        Self { mail: Mail::new(line.clone()), line, tell, codecs, wish, monitor }
    }

    pub fn run(mut self, orders: &Receiver<Ask>) {
        let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
        if codec::begin().is_err() {
            return;
        }
        let mut desk = Desk::default();
        desk.follow();
        let _awake = Awake::keep();
        let mut failing = None;
        let mut told = false;
        while !self.line.stopped() {
            desk.follow();
            let began = Instant::now();
            let problem = match self.scene(orders) {
                Ok(End::Over) => return,
                Ok(End::Again) => {
                    failing = None;
                    continue;
                }
                Err(problem) => problem,
            };
            if began.elapsed() > QUIET {
                failing = None;
                told = false;
            }
            let since = *failing.get_or_insert_with(Instant::now);
            if since.elapsed() > Duration::from_millis(1200) && !std::mem::replace(&mut told, true) {
                let _ = self.tell.send(Tell::Trouble(Some(format!("{problem}"))));
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }

    fn scene(&mut self, orders: &Receiver<Ask>) -> Result<End> {
        let all = outputs();
        let _ = self.tell.send(Tell::Monitors(all.iter().map(|output| output.about.clone()).collect()));
        let main = all.iter().position(|output| output.about.main).unwrap_or(0);
        let index = Some(self.monitor as usize).filter(|index| *index < all.len()).unwrap_or(main);
        let output: &Output = all.get(index).context("An diesem PC ist kein Bildschirm an.")?;
        let mut grab = Grab::open(output)?;
        *self.line.monitor.lock().unwrap() = Some(output.about.clone());
        let mut encoder = self.encoder(&mut grab)?;
        let (codec, (width, height)) = (encoder.codec, encoder.size);
        let _ = self.tell.send(Tell::Trouble(None));
        let _ = self.tell.send(Tell::Picture { codec, width, height, monitor: index as u32, encoder: encoder.name.clone() });
        let (mut dirty, mut key, mut polish, mut due, mut last) = (true, true, POLISH, Instant::now(), Instant::now());
        loop {
            if self.line.stopped() {
                return Ok(End::Over);
            }
            if let Some(end) = self.obey(orders) {
                return Ok(end);
            }
            let news = if dirty {
                std::thread::sleep(due.saturating_duration_since(Instant::now()));
                grab.next(0)?
            } else {
                grab.next(if polish > 0 { POLISH_GAP.as_millis() as u32 } else { 100 })?
            };
            if news.picture {
                (dirty, polish) = (true, POLISH);
            }
            self.pointer(news);
            key |= self.line.fresh.swap(false, Ordering::Relaxed);
            let refine = polish > 0 && last.elapsed() >= POLISH_GAP;
            if !(dirty || key || refine) || self.line.heard.lock().unwrap().elapsed() > QUIET {
                continue;
            }
            let now = Instant::now();
            let kind = match (std::mem::take(&mut key), dirty) {
                (true, _) => Kind::Key,
                (_, true) => Kind::Moving,
                _ => Kind::Still,
            };
            let kilobits = self.line.rate.lock().unwrap().kilobits();
            let pace = self.pace(kilobits, width * height);
            let gap = Duration::from_secs(1) / pace;
            if !dirty {
                polish = polish.saturating_sub(1);
            }
            (dirty, last, due) = (false, now, (due + gap).max(now));
            encoder.steer(kilobits, pace);
            let coded = encoder.encode(&grab.picture, kind)?;
            self.line.encode.store((now.elapsed().as_micros() / 100) as u16, Ordering::Relaxed);
            let data = [&mark(encoder.codec, encoder.size)[..], &coded.data].concat();
            self.mail.send(&data, coded.key);
        }
    }

    fn pace(&self, kilobits: u32, pixels: u32) -> u32 {
        let most = u32::from(self.wish.frames.clamp(5, 240));
        let (bits, least) = if self.wish.mode == Mode::Game { (0.01, 30) } else { (0.02, 15) };
        ((kilobits as f32 * 1000. / (pixels as f32 * bits)) as u32).clamp(least.min(most), most)
    }

    fn obey(&mut self, orders: &Receiver<Ask>) -> Option<End> {
        loop {
            match orders.try_recv() {
                Ok(Ask::Monitor(monitor)) => {
                    self.monitor = monitor;
                    return Some(End::Again);
                }
                Ok(Ask::Wish(wish)) => {
                    let old = std::mem::replace(&mut self.wish, wish);
                    self.line.rate.lock().unwrap().limit(wish.most_kilobits());
                    if (old.mode, old.frames, old.percent) != (wish.mode, wish.frames, wish.percent) {
                        return Some(End::Again);
                    }
                }
                Ok(_) => {}
                Err(TryRecvError::Empty) => return None,
                Err(TryRecvError::Disconnected) => return Some(End::Over),
            }
        }
    }

    fn pointer(&self, news: News) {
        if let Some(shape) = news.shape {
            let _ = self.tell.send(Tell::Pointer(shape));
        }
        if let Some(shown) = news.shown {
            let _ = self.tell.send(Tell::PointerShown(shown));
        }
    }

    fn encoder(&self, grab: &mut Grab) -> Result<Encoder> {
        let raw = gpu::size(&grab.picture);
        let mut problem = None;
        for choice in pick::encoders(&self.codecs, grab.gpu.luid) {
            let name = format!("{} {}", choice.name, choice.codec.name());
            if BROKEN.lock().unwrap().contains(&name) {
                continue;
            }
            let (width, height) = (grab.about.width as f32, grab.about.height as f32);
            let mut part = f32::from(self.wish.percent.clamp(25, 100)) / 100.;
            if !choice.hardware {
                part = part.min((SOFT_PIXELS / (width * height)).sqrt());
            }
            let even = |length: f32| (length * part).round() as u32 & !1;
            let plan = Plan {
                size: (even(width), even(height)),
                frames: u32::from(self.wish.frames.clamp(5, 240)),
                kilobits: self.line.rate.lock().unwrap().kilobits(),
                mode: self.wish.mode,
                turned: grab.turn,
            };
            let opened = Encoder::open(&choice, &grab.gpu, raw, &plan).and_then(|mut encoder| {
                encoder.encode(&grab.picture, Kind::Key)?;
                Ok(encoder)
            });
            match opened {
                Ok(encoder) => return Ok(encoder),
                Err(error) => {
                    BROKEN.lock().unwrap().insert(name);
                    problem = Some(error);
                }
            }
        }
        BROKEN.lock().unwrap().clear();
        Err(problem.unwrap_or_else(|| anyhow::anyhow!("Dieser PC kann kein Video erzeugen.")))
    }
}
