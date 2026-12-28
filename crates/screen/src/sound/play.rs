use super::opus::Unpacker;
use super::{Device, FRAME};
use anyhow::Result;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use windows::Win32::Media::Audio::IAudioRenderClient;
use windows::Win32::System::Threading::WaitForSingleObject;

const READY: usize = FRAME * 2 * 3;
const MOST: usize = FRAME * 2 * 10;

#[derive(Default)]
struct Shared {
    waiting: Mutex<VecDeque<i16>>,
    stop: AtomicBool,
}

pub struct Player {
    shared: Arc<Shared>,
    unpacker: Unpacker,
    next: Option<u32>,
}

impl Drop for Player {
    fn drop(&mut self) {
        self.shared.stop.store(true, Ordering::Relaxed);
    }
}

impl Player {
    pub fn new() -> Result<Self> {
        let shared = Arc::new(Shared::default());
        let state = shared.clone();
        std::thread::spawn(move || {
            while !state.stop.load(Ordering::Relaxed) {
                let _ = play(&state);
                std::thread::sleep(Duration::from_millis(300));
            }
        });
        Ok(Self { shared, unpacker: Unpacker::new()?, next: None })
    }

    pub fn hear(&mut self, number: u32, body: &[u8]) {
        let Some((length, rest)) = body.split_first_chunk::<2>() else { return };
        let Some((now, before)) = rest.split_at_checked(usize::from(u16::from_le_bytes(*length))) else { return };
        let gap = self.next.map_or(0, |next| number.wrapping_sub(next));
        if gap > u32::MAX / 2 {
            return;
        }
        let mut samples = Vec::new();
        if (1..10).contains(&gap) {
            for _ in 1..gap {
                samples.extend(self.unpacker.unpack(None));
            }
            samples.extend(self.unpacker.unpack(Some(before).filter(|before| !before.is_empty())));
        }
        samples.extend(self.unpacker.unpack(Some(now)));
        self.next = Some(number.wrapping_add(1));
        let mut waiting = self.shared.waiting.lock().unwrap();
        waiting.extend(samples);
        if waiting.len() > MOST {
            let extra = waiting.len() - READY;
            waiting.drain(..extra);
        }
    }
}

fn play(state: &Shared) -> Result<()> {
    let device = Device::open(0)?;
    let target: IAudioRenderClient = unsafe { device.client.GetService()? };
    let room = unsafe { device.client.GetBufferSize()? };
    unsafe { device.client.Start()? };
    let (mut flowing, mut checked) = (false, Instant::now());
    while !state.stop.load(Ordering::Relaxed) {
        unsafe { WaitForSingleObject(device.ring, 100) };
        let free = room - unsafe { device.client.GetCurrentPadding()? };
        if free > 0 {
            let mut waiting = state.waiting.lock().unwrap();
            flowing = if flowing { !waiting.is_empty() } else { waiting.len() >= READY };
            let count = if flowing { free as usize * 2 } else { 0 };
            let samples: Vec<i16> = (0..free as usize * 2).map(|at| if at < count { waiting.pop_front().unwrap_or(0) } else { 0 }).collect();
            drop(waiting);
            unsafe {
                let start = target.GetBuffer(free)?;
                std::ptr::copy_nonoverlapping(samples.as_ptr(), start.cast::<i16>(), samples.len());
                target.ReleaseBuffer(free, 0)?;
            }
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
