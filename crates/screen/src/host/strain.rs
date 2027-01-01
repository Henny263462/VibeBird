use super::post::Mail;
use super::{Line, ears};
use crate::net::join::Whole;
use crate::net::socket;
use crate::view::ears::{Eyes, run};
use crate::view::wire::{Event, Wire};
use std::net::{IpAddr, Ipv4Addr, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

const HERE: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);
const LONG: usize = 20;

#[derive(Clone, Copy)]
struct Road {
    megabits: fn(f32) -> f32,
    delay: f32,
    jitter: f32,
    loss: f32,
    buffer: f32,
    busy: fn(f32) -> bool,
    burst: fn(u32) -> f32,
}

const TRIP: Road = Road { megabits: |_| 28., delay: 33., jitter: 8., loss: 0., buffer: 250., busy: |_| true, burst: |_| 1. };

struct Dice(u32);

impl Dice {
    fn roll(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 as f32 / u32::MAX as f32).clamp(1e-6, 1.)
    }
}

fn pipe(from: UdpSocket, to: UdpSocket, road: Road, narrow: bool) {
    let (sender, waiting) = mpsc::channel::<(Instant, Vec<u8>)>();
    std::thread::spawn(move || {
        while let Ok((due, packet)) = waiting.recv() {
            std::thread::sleep(due.saturating_duration_since(Instant::now()));
            let _ = to.send(&packet);
        }
    });
    std::thread::spawn(move || {
        let (mut dice, mut buffer, begun) = (Dice(if narrow { 77 } else { 99 }), [0u8; 2048], Instant::now());
        let (mut free, mut last, mut shake, mut next) = (begun, begun, 0., begun);
        loop {
            let Ok(length) = from.recv(&mut buffer) else { continue };
            let now = Instant::now();
            let speed = if narrow { (road.megabits)(now.duration_since(begun).as_secs_f32()) } else { 1000. };
            let full = free.saturating_duration_since(now).as_secs_f32() * 1000. > road.buffer;
            if full || dice.roll() < road.loss {
                continue;
            }
            if now >= next {
                next = now + Duration::from_millis(20);
                shake = -dice.roll().ln() * road.jitter * if dice.roll() < 0.05 { 4. } else { 1. };
            }
            free = free.max(now) + Duration::from_secs_f32(length as f32 * 8. / speed / 1e6);
            last = last.max(free + Duration::from_secs_f32((road.delay + shake) / 1000.));
            if sender.send((last, buffer[..length].to_vec())).is_err() {
                return;
            }
        }
    });
}

struct Blind;

impl Eyes for Blind {
    fn frame(&mut self, _: Whole) {}
    fn sound(&mut self, _: u32, _: &[u8]) {}
    fn decode(&self) -> f32 {
        0.
    }
}

fn join(one: &UdpSocket, other: &UdpSocket) {
    one.connect(other.local_addr().unwrap()).unwrap();
    other.connect(one.local_addr().unwrap()).unwrap();
}

fn film(line: &Arc<Line>, road: Road) {
    let (mut mail, mut dice, begun, mut due) = (Mail::new(line.clone()), Dice(5), Instant::now(), Instant::now());
    let mut count = 0;
    while !line.stopped() {
        let key = line.fresh.swap(false, Ordering::Relaxed);
        if key || (road.busy)(begun.elapsed().as_secs_f32()) {
            let share = line.rate.lock().unwrap().kilobits() as f32 * 1000. / 8. / 60.;
            let size = share * (0.7 + 0.6 * dice.roll()) * if key { 4. } else { (road.burst)(count) };
            count += 1;
            mail.send(&vec![7; size as usize + 1], key);
        }
        due += Duration::from_micros(16_667);
        std::thread::sleep(due.saturating_duration_since(Instant::now()));
    }
}

#[derive(Debug)]
struct Second {
    rate: f32,
    frames: f32,
    queue: f32,
}

fn drive(name: &str, road: Road) -> Vec<Second> {
    let [host, near, far, viewer] = [(); 4].map(|()| socket(HERE).unwrap());
    join(&host, &near);
    join(&far, &viewer);
    pipe(near.try_clone().unwrap(), far.try_clone().unwrap(), road, true);
    pipe(far, near, road, false);
    let line = Arc::new(Line::new(host, 40_000));
    let (events, mut heard) = tokio::sync::mpsc::unbounded_channel();
    let wire = Arc::new(Wire { socket: viewer, acts: Mutex::default(), watch_only: AtomicBool::new(false), stop: AtomicBool::new(false), events });
    let _ = wire.socket.send(&crate::net::packet::fresh());
    let mut seconds = Vec::new();
    std::thread::scope(|scope| {
        scope.spawn(|| ears::run(&line));
        scope.spawn(|| film(&line, road));
        scope.spawn(|| run(&wire, &mut Blind));
        for _ in 0..LONG {
            std::thread::sleep(Duration::from_secs(1));
            let rate = line.rate.lock().unwrap().kilobits() as f32 / 1000.;
            let mut all = Vec::new();
            while let Ok(event) = heard.try_recv() {
                if let Event::Stats(stats) = event {
                    all.push(stats);
                }
            }
            let mean = |what: fn(&crate::view::wire::Stats) -> f32| all.iter().map(what).sum::<f32>() / all.len().max(1) as f32;
            seconds.push(Second { rate, frames: mean(|stats| stats.frames), queue: mean(|stats| stats.queue) });
        }
        line.stop.store(true, Ordering::Relaxed);
        wire.stop.store(true, Ordering::Relaxed);
    });
    let row = |what: fn(&Second) -> f32| seconds.iter().map(|second| format!("{:5.1}", what(second))).collect::<String>();
    println!("{name}\n  Mbit   {}\n  Bilder {}\n  Stau   {}", row(|s| s.rate), row(|s| s.frames), row(|s| s.queue));
    seconds
}

fn least(seconds: &[Second], what: fn(&Second) -> f32) -> f32 {
    seconds.iter().map(what).fold(f32::MAX, f32::min)
}

fn mean(seconds: &[Second], what: fn(&Second) -> f32) -> f32 {
    seconds.iter().map(what).sum::<f32>() / seconds.len() as f32
}

#[test]
#[ignore]
fn shaky_but_wide() {
    let seconds = drive("unterwegs", TRIP);
    assert!(least(&seconds[3..], |s| s.rate) > 6. && mean(&seconds[5..], |s| s.rate) > 12.);
    assert!(mean(&seconds[2..], |s| s.frames) > 55.);
}

#[test]
#[ignore]
fn shaky_and_lossy() {
    let seconds = drive("unterwegs mit 1 % Verlust", Road { loss: 0.01, ..TRIP });
    assert!(least(&seconds[3..], |s| s.rate) > 5. && mean(&seconds[2..], |s| s.frames) > 50.);
}

#[test]
#[ignore]
fn mostly_still() {
    let seconds = drive("meist ruhig", Road { busy: |at| at % 3. < 0.7, ..TRIP });
    assert!(least(&seconds[3..], |s| s.rate) > 6.);
}

#[test]
#[ignore]
fn truly_narrow() {
    let seconds = drive("nur 4 Mbit", Road { megabits: |_| 4., ..TRIP });
    assert!(least(&seconds[4..], |s| s.rate) > 1.5 && mean(&seconds[4..], |s| s.rate) < 4.);
    assert!(mean(&seconds[4..], |s| s.queue) < 70. && mean(&seconds[4..], |s| s.frames) > 50.);
}

#[test]
#[ignore]
fn narrow_for_a_while() {
    let seconds = drive("20, dann 3, dann 20 Mbit", Road { megabits: |at| if (6. ..12.).contains(&at) { 3. } else { 20. }, ..TRIP });
    assert!(mean(&seconds[8..11], |s| s.rate) < 3.3 && seconds[19].rate > 8.);
}

#[test]
#[ignore]
fn big_changes() {
    let seconds = drive("große Bildwechsel", Road { burst: |count| if count % 20 == 0 { 8. } else { 0.5 }, ..TRIP });
    assert!(least(&seconds[3..], |s| s.rate) > 6. && mean(&seconds[2..], |s| s.frames) > 55.);
}

#[test]
#[ignore]
fn at_home() {
    let seconds = drive("zu Hause", Road { megabits: |_| 400., delay: 1., jitter: 0.3, ..TRIP });
    assert!(least(&seconds[5..], |s| s.rate) > 35.);
}
