use super::Device;
use super::tones::{Ear, Tones};
use anyhow::Result;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use windows::Win32::Media::Audio::IAudioRenderClient;
use windows::Win32::System::Threading::WaitForSingleObject;

#[derive(Default)]
struct Shared {
    tones: Tones,
    stop: AtomicBool,
}

pub struct Player {
    shared: Arc<Shared>,
    ear: Ear,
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
        Ok(Self { shared, ear: Ear::new()? })
    }

    pub fn hear(&mut self, number: u32, body: &[u8]) {
        self.shared.tones.put(self.ear.hear(number, body));
    }
}

fn play(state: &Shared) -> Result<()> {
    let device = Device::open(0)?;
    let target: IAudioRenderClient = unsafe { device.client.GetService()? };
    let room = unsafe { device.client.GetBufferSize()? };
    unsafe { device.client.Start()? };
    let mut checked = Instant::now();
    while !state.stop.load(Ordering::Relaxed) {
        unsafe { WaitForSingleObject(device.ring, 100) };
        let free = room - unsafe { device.client.GetCurrentPadding()? };
        if free > 0 {
            let samples = state.tones.fill(free as usize * 2);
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
