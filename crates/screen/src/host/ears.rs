use super::Line;
use super::desk::Desk;
use super::press::Press;
use crate::net::packet::{self, Packet};
use std::sync::atomic::Ordering;
use std::time::Instant;
use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_HIGHEST};

pub fn run(line: &Line) {
    let _ = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST) };
    let mut press = Press::default();
    let mut desk = Desk::default();
    let mut buffer = [0u8; 2048];
    let _ = line.socket.send(&packet::pong(&line.pong(0)));
    while !line.stopped() {
        let Ok(length) = line.socket.recv(&mut buffer) else { continue };
        *line.heard.lock().unwrap() = Instant::now();
        match packet::read(&buffer[..length]) {
            Some(Packet::Acts(first, acts)) => {
                if desk.follow_sometimes() {
                    press.forget();
                }
                let monitor = line.monitor.lock().unwrap().clone();
                let mut done = line.done.load(Ordering::Relaxed);
                for (number, act) in (first..).zip(acts) {
                    if number >= done {
                        if let Some(monitor) = &monitor {
                            press.act(act, monitor);
                        }
                        done = number + 1;
                    }
                }
                line.done.store(done, Ordering::Relaxed);
                let _ = line.socket.send(&packet::pong(&line.pong(0)));
            }
            Some(Packet::Report(report)) => {
                line.rate.lock().unwrap().hear(&report, Instant::now());
                let _ = line.socket.send(&packet::pong(&line.pong(report.stamp)));
            }
            Some(Packet::Miss(frame, pieces)) => {
                let (now, mut bytes) = (Instant::now(), 0);
                if line.rate.lock().unwrap().has_room(now) {
                    for packet in line.shelf.lock().unwrap().find(frame, &pieces) {
                        let _ = line.socket.send(packet);
                        bytes += packet.len();
                    }
                    line.rate.lock().unwrap().sent(bytes, now);
                }
            }
            Some(Packet::Fresh) => line.fresh.store(true, Ordering::Relaxed),
            _ => {}
        }
    }
}
