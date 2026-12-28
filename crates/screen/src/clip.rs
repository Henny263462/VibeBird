use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use windows::Win32::Foundation::{HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::*;
use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock};
use windows::Win32::System::Ole::CF_UNICODETEXT;

const PULSE: Duration = Duration::from_millis(250);
const LONGEST: usize = 8 * 1024 * 1024;

#[derive(Default)]
struct Shared {
    on: AtomicBool,
    stop: AtomicBool,
    incoming: Mutex<Option<String>>,
}

pub struct Clipboard(Arc<Shared>);

impl Drop for Clipboard {
    fn drop(&mut self) {
        self.0.stop.store(true, Ordering::Relaxed);
    }
}

impl Clipboard {
    pub fn watch(tell: impl Fn(String) + Send + 'static) -> Self {
        let shared = Arc::new(Shared::default());
        let state = shared.clone();
        std::thread::spawn(move || {
            let mut known = unsafe { GetClipboardSequenceNumber() };
            let mut last = String::new();
            while !state.stop.load(Ordering::Relaxed) {
                std::thread::sleep(PULSE);
                let incoming = state.incoming.lock().unwrap().take();
                if !state.on.load(Ordering::Relaxed) {
                    known = unsafe { GetClipboardSequenceNumber() };
                    continue;
                }
                if let Some(text) = incoming {
                    if write(&text).is_none() {
                        state.incoming.lock().unwrap().get_or_insert(text);
                        continue;
                    }
                    last = text;
                    known = unsafe { GetClipboardSequenceNumber() };
                    continue;
                }
                let now = unsafe { GetClipboardSequenceNumber() };
                if now == known {
                    continue;
                }
                known = now;
                if let Some(text) = read()
                    && text != last
                {
                    last.clone_from(&text);
                    tell(text);
                }
            }
        });
        Self(shared)
    }

    pub fn switch(&self, on: bool) {
        self.0.on.store(on, Ordering::Relaxed);
    }

    pub fn put(&self, text: String) {
        *self.0.incoming.lock().unwrap() = Some(text);
    }
}

struct Open;

impl Open {
    fn now() -> Option<Self> {
        for _ in 0..10 {
            if unsafe { OpenClipboard(None) }.is_ok() {
                return Some(Self);
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        None
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        let _ = unsafe { CloseClipboard() };
    }
}

fn read() -> Option<String> {
    let _open = Open::now()?;
    unsafe {
        let memory = HGLOBAL(GetClipboardData(u32::from(CF_UNICODETEXT.0)).ok()?.0);
        let length = GlobalSize(memory) / 2;
        let start = GlobalLock(memory).cast::<u16>();
        if start.is_null() || length > LONGEST {
            return None;
        }
        let text = std::slice::from_raw_parts(start, length);
        let end = text.iter().position(|letter| *letter == 0).unwrap_or(length);
        let text = String::from_utf16_lossy(&text[..end]);
        let _ = GlobalUnlock(memory);
        Some(text).filter(|text| !text.is_empty())
    }
}

fn write(text: &str) -> Option<()> {
    let _open = Open::now()?;
    let letters: Vec<u16> = text.encode_utf16().chain([0]).collect();
    unsafe {
        let memory = GlobalAlloc(GMEM_MOVEABLE, letters.len() * 2).ok()?;
        let start = GlobalLock(memory).cast::<u16>();
        if start.is_null() {
            return None;
        }
        std::ptr::copy_nonoverlapping(letters.as_ptr(), start, letters.len());
        let _ = GlobalUnlock(memory);
        EmptyClipboard().ok()?;
        SetClipboardData(u32::from(CF_UNICODETEXT.0), Some(HANDLE(memory.0))).ok()?;
    }
    Some(())
}
