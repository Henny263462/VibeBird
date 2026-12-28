use super::Line;
use crate::net::packet::LARGEST;
use std::sync::Arc;
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};

const BURST: usize = 12;
const LEAST: u32 = 40_000;

pub fn open(line: Arc<Line>) -> Sender<Vec<Vec<u8>>> {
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
