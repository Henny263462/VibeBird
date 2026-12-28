use super::opus::Packer;
use super::{Device, FRAME};
use crate::net::packet;
use anyhow::Result;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows::Win32::Media::Audio::{AUDCLNT_BUFFERFLAGS_SILENT, AUDCLNT_STREAMFLAGS_LOOPBACK, IAudioCaptureClient};
use windows::Win32::System::Threading::WaitForSingleObject;

const HUSH: u32 = 30;

#[derive(Default)]
struct Shared {
    on: AtomicBool,
    stop: AtomicBool,
}

pub struct Recorder(Arc<Shared>);

impl Drop for Recorder {
    fn drop(&mut self) {
        self.0.stop.store(true, Ordering::Relaxed);
    }
}

impl Recorder {
    pub fn new(send: impl Fn(&[u8]) + Send + 'static) -> Self {
        let shared = Arc::new(Shared::default());
        let state = shared.clone();
        std::thread::spawn(move || {
            let mut number = 0;
            while !state.stop.load(Ordering::Relaxed) {
                if state.on.load(Ordering::Relaxed) {
                    let _ = record(&state, &mut number, &send);
                }
                std::thread::sleep(Duration::from_millis(300));
            }
        });
        Self(shared)
    }

    pub fn switch(&self, on: bool) {
        self.0.on.store(on, Ordering::Relaxed);
    }
}

fn record(state: &Shared, number: &mut u32, send: &impl Fn(&[u8])) -> Result<()> {
    let device = Device::open(AUDCLNT_STREAMFLAGS_LOOPBACK)?;
    let source: IAudioCaptureClient = unsafe { device.client.GetService()? };
    unsafe { device.client.Start()? };
    let (mut packer, mut waiting, mut before) = (Packer::new()?, Vec::<i16>::new(), Vec::new());
    let (mut quiet, mut checked) = (0, Instant::now());
    while state.on.load(Ordering::Relaxed) && !state.stop.load(Ordering::Relaxed) {
        unsafe { WaitForSingleObject(device.ring, 100) };
        while unsafe { source.GetNextPacketSize()? } > 0 {
            take(&source, &mut waiting)?;
        }
        while waiting.len() >= FRAME * 2 {
            let samples: Vec<i16> = waiting.drain(..FRAME * 2).collect();
            quiet = if samples.iter().all(|sample| *sample == 0) { quiet + 1 } else { 0 };
            if quiet > HUSH {
                continue;
            }
            let packed = packer.pack(&samples);
            let body = [&(packed.len() as u16).to_le_bytes()[..], &packed, &before].concat();
            send(&packet::sound(*number, &body));
            *number = number.wrapping_add(1);
            before = packed;
        }
        if checked.elapsed() > Duration::from_secs(2) {
            checked = Instant::now();
            if !device.is_current() {
                return Ok(());
            }
        }
    }
    Ok(())
}

fn take(source: &IAudioCaptureClient, into: &mut Vec<i16>) -> Result<()> {
    let (mut start, mut count, mut flags) = (std::ptr::null_mut(), 0, 0);
    unsafe {
        source.GetBuffer(&mut start, &mut count, &mut flags, None, None)?;
        let length = count as usize * 2;
        if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 {
            into.resize(into.len() + length, 0);
        } else {
            into.extend_from_slice(std::slice::from_raw_parts(start.cast::<i16>(), length));
        }
        source.ReleaseBuffer(count)?;
    }
    Ok(())
}
