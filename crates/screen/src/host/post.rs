use super::Line;
use crate::net::packet::LARGEST;
use crate::net::split::split;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};

const BURST: usize = 12;
const LEAST: u32 = 40_000;

pub struct Mail {
    line: Arc<Line>,
    frame: u32,
    begun: Instant,
    post: Sender<Vec<Vec<u8>>>,
}

impl Mail {
    pub fn new(line: Arc<Line>) -> Self {
        Self { frame: 0, begun: Instant::now(), post: open(line.clone()), line }
    }

    pub fn send(&mut self, data: &[u8], key: bool) {
        self.frame += 1;
        let spare = self.line.rate.lock().unwrap().spare();
        let stamp = (self.begun.elapsed().as_micros() / 100) as u32;
        let packets = split(self.frame, key, stamp, data, spare);
        self.line.rate.lock().unwrap().sent(packets.iter().map(Vec::len).sum(), Instant::now());
        self.line.shelf.lock().unwrap().keep(self.frame, packets.clone());
        self.line.newest.store(self.frame, Ordering::Relaxed);
        let _ = self.post.send(packets);
    }
}

fn open(line: Arc<Line>) -> Sender<Vec<Vec<u8>>> {
    let (sender, frames) = channel::<Vec<Vec<u8>>>();
    std::thread::spawn(move || {
        while let Ok(packets) = frames.recv() {
            let kilobits = (line.rate.lock().unwrap().kilobits() * 3).max(LEAST);
            let gap = Duration::from_micros((BURST * LARGEST * 8) as u64 * 1000 / u64::from(kilobits));
            let mut due = Instant::now();
            for burst in packets.chunks(BURST) {
                let now = Instant::now();
                if due > now {
                    std::thread::sleep(due - now);
                }
                for packet in burst {
                    let _ = line.socket.send(packet);
                }
                due += gap;
            }
        }
    });
    sender
}
