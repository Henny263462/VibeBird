use super::canvas::Canvas;
use super::{Event, Shared};
use crate::net::join::Whole;
use crate::video::codec;
use crate::video::decoder::{Decoder, Picture};
use crate::video::gpu::Gpu;
use crate::words::{Codec, unmark};
use anyhow::Result;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};
use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST};

pub static DECODE: AtomicU32 = AtomicU32::new(0);

pub enum Word {
    Frame(Whole),
}

struct Show {
    gpu: Gpu,
    decoder: Option<(Codec, (u32, u32), Decoder)>,
    canvas: Option<Canvas>,
    last: Option<Picture>,
}

pub fn run(shared: &Shared, words: &Receiver<Word>) {
    let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
    let opened = codec::begin().and_then(|()| Gpu::on(None));
    let mut show = match opened {
        Ok(gpu) => Show { gpu, decoder: None, canvas: None, last: None },
        Err(error) => return shared.event(Event::Trouble(Some(format!("{error}")))),
    };
    let mut waiting = 0;
    while !shared.stopped() {
        let word = match words.recv_timeout(Duration::from_millis(8)) {
            Ok(word) => Some(word),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => return,
        };
        let more: Vec<Word> = words.try_iter().collect();
        let frames: Vec<Word> = word.into_iter().chain(more).collect();
        let count = frames.len();
        let mut fresh = false;
        for Word::Frame(whole) in frames {
            let begun = Instant::now();
            match show.decode(&whole, shared) {
                Ok(true) => fresh = true,
                Ok(false) => {}
                Err(error) => {
                    show.decoder = None;
                    let _ = shared.socket.send(&crate::net::packet::fresh());
                    waiting += 1;
                    if waiting == 20 {
                        shared.event(Event::Trouble(Some(format!("{error}"))));
                    }
                    continue;
                }
            }
            waiting = 0;
            DECODE.store(begun.elapsed().as_micros() as u32, Ordering::Relaxed);
        }
        if show.present(shared, fresh && count > 0).is_err() {
            show.canvas = None;
        }
    }
}

impl Show {
    fn decode(&mut self, whole: &Whole, shared: &Shared) -> Result<bool> {
        let Some((codec, size, data)) = unmark(&whole.data) else { return Ok(false) };
        if self.decoder.as_ref().is_none_or(|(known, old, _)| *known != codec || *old != size) {
            if !whole.key {
                let _ = shared.socket.send(&crate::net::packet::fresh());
                return Ok(false);
            }
            self.last = None;
            self.decoder = Some((codec, size, Decoder::open(codec, &self.gpu, size)?));
            shared.place.lock().unwrap().picture = size;
        }
        let Some((.., decoder)) = &mut self.decoder else { return Ok(false) };
        let Some(picture) = decoder.decode(data)? else { return Ok(false) };
        self.last = Some(picture);
        Ok(true)
    }

    fn present(&mut self, shared: &Shared, fresh: bool) -> Result<()> {
        let place = *shared.place.lock().unwrap();
        if place.window == 0 || place.width == 0 || place.height == 0 {
            self.canvas = None;
            return Ok(());
        }
        if self.canvas.as_ref().is_none_or(|canvas| canvas.window != place.window) {
            self.canvas = Some(Canvas::new(&self.gpu, &place)?);
        }
        let Some(canvas) = &mut self.canvas else { return Ok(()) };
        let changed = canvas.fit(&place)?;
        match &self.last {
            Some(picture) if fresh || changed => canvas.draw(&self.gpu, picture, &place),
            _ => Ok(()),
        }
    }
}
