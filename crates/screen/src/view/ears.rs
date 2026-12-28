use super::{Event, Shared, Stats, show::Word};
use crate::net::join::{Join, Need};
use crate::net::packet::{self, Packet, Report};
use crate::sound::play::Player;
use std::collections::VecDeque;
use std::io::ErrorKind;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};
use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST};

const REPORT: Duration = Duration::from_millis(50);
const STATS: Duration = Duration::from_millis(500);
const WINDOW: usize = 600;

#[derive(Default)]
struct Queue(VecDeque<i64>);

impl Queue {
    fn add(&mut self, delay: i64) {
        self.0.push_back(delay);
        if self.0.len() > WINDOW {
            self.0.pop_front();
        }
    }

    fn now(&self) -> f32 {
        let least = self.0.iter().min().copied().unwrap_or(0);
        let mut last: Vec<i64> = self.0.iter().rev().take(5).copied().collect();
        last.sort_unstable();
        last.get(last.len() / 2).map_or(0., |delay| (delay - least) as f32 / 10.)
    }
}

pub fn run(shared: &Shared, frames: &Sender<Word>) {
    let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
    let epoch = Instant::now();
    let clock = |now: Instant| now.duration_since(epoch).as_micros() as i64 / 100;
    let (mut join, mut queue, mut stats) = (Join::new(), Queue::default(), Stats::default());
    let (mut player, mut buffer) = (Player::new().ok(), [0u8; 2048]);
    let (mut bytes, mut shown_bytes, mut count, mut loss) = (0usize, 0usize, 0u32, 0f32);
    let mut trip = Duration::from_millis(40);
    let (mut reported, mut told, mut begged) = (epoch - REPORT, epoch, epoch - STATS);
    while !shared.stopped() {
        match shared.socket.recv(&mut buffer) {
            Ok(length) => {
                let now = Instant::now();
                bytes += length;
                shown_bytes += length;
                match packet::read(&buffer[..length]) {
                    Some(Packet::Video(head, piece)) => {
                        if head.index == 0 {
                            queue.add(clock(now) - i64::from(head.stamp));
                        }
                        join.put(head, piece, now);
                        while let Some(whole) = join.take() {
                            count += 1;
                            let _ = frames.send(Word::Frame(whole));
                        }
                    }
                    Some(Packet::Sound(number, body)) => {
                        if let Some(player) = &mut player {
                            player.hear(number, body);
                        }
                    }
                    Some(Packet::Pong(pong)) => {
                        if pong.stamp > 0 {
                            let took = Duration::from_micros((clock(now) - i64::from(pong.stamp)).max(0) as u64 * 100);
                            trip = (trip * 7 + took) / 8;
                        }
                        stats.encode = f32::from(pong.encode) / 10.;
                        join.reach(pong.newest, now);
                        shared.acts.lock().unwrap().arrived(pong.done);
                    }
                    _ => {}
                }
            }
            Err(error) if matches!(error.kind(), ErrorKind::TimedOut | ErrorKind::WouldBlock) => {}
            Err(_) => std::thread::sleep(Duration::from_millis(5)),
        }
        let now = Instant::now();
        for need in join.needs(trip, now) {
            if let Need::Pieces(frame, pieces) = need {
                let _ = shared.socket.send(&packet::miss(frame, &pieces));
            }
        }
        if join.is_blind() && now.duration_since(begged) > (trip * 2).max(Duration::from_millis(200)) {
            begged = now;
            let _ = shared.socket.send(&packet::fresh());
        }
        if let Some(packet) = shared.acts.lock().unwrap().again(trip + Duration::from_millis(10)) {
            let _ = shared.socket.send(&packet);
        }
        let since = now.duration_since(reported);
        if since >= REPORT {
            reported = now;
            let part = if join.expected > 0 { join.lost as f32 / (join.expected + join.lost) as f32 } else { 0. };
            loss = loss * 0.9 + part * 0.1;
            (join.lost, join.expected) = (0, 0);
            stats.queue = queue.now();
            let kilobits = (std::mem::take(&mut bytes) * 8) as f32 / since.as_millis().max(1) as f32;
            let report =
                Report { stamp: clock(now).max(1) as u32, loss: (part * 1000.) as u16, queue: stats.queue as u16, kilobits: kilobits as u32 };
            let _ = shared.socket.send(&packet::report(&report));
        }
        let since = now.duration_since(told);
        if since >= STATS {
            told = now;
            stats.frames = std::mem::take(&mut count) as f32 / since.as_secs_f32();
            stats.megabits = (std::mem::take(&mut shown_bytes) * 8) as f32 / since.as_micros() as f32;
            stats.trip = trip.as_secs_f32() * 1000.;
            stats.loss = loss * 100.;
            stats.decode = super::show::DECODE.load(std::sync::atomic::Ordering::Relaxed) as f32 / 1000.;
            shared.event(Event::Stats(stats.clone()));
        }
    }
}
