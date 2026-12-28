use std::os::windows::ffi::OsStrExt;
use std::ptr::null;
use windows_sys::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, WAIT_OBJECT_0};
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW};
use windows_sys::Win32::System::Threading::{CreateEventW, INFINITE, SetEvent, WaitForSingleObject};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const NAME: &str = "VibeBird";
pub const HIDDEN: &str = "--hidden";

fn wide(text: &str) -> Vec<u16> {
    std::ffi::OsStr::new(text).encode_wide().chain([0]).collect()
}

pub fn starts_with_windows() -> bool {
    let (run, name) = (wide(RUN), wide(NAME));
    let found = unsafe {
        RegGetValueW(HKEY_CURRENT_USER, run.as_ptr(), name.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut())
    };
    found == 0
}

pub fn start_with_windows(on: bool) {
    let (run, name) = (wide(RUN), wide(NAME));
    if !on {
        unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, run.as_ptr(), name.as_ptr()) };
        return;
    }
    let Ok(program) = std::env::current_exe() else { return };
    let command = wide(&format!("\"{}\" {HIDDEN}", program.display()));
    unsafe {
        RegSetKeyValueW(HKEY_CURRENT_USER, run.as_ptr(), name.as_ptr(), REG_SZ, command.as_ptr().cast(), (command.len() * 2) as u32);
    }
}

pub fn only_once(show: impl Fn() + Send + 'static) -> bool {
    let place = crate::saved::folder().to_string_lossy().to_lowercase().replace(['\\', ':'], "_");
    let name = wide(&format!("VibeBird{place}"));
    let event = unsafe { CreateEventW(null(), 0, 0, name.as_ptr()) };
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        unsafe { SetEvent(event) };
        return false;
    }
    let event = event as usize;
    std::thread::spawn(move || {
        while unsafe { WaitForSingleObject(event as _, INFINITE) } == WAIT_OBJECT_0 {
            show();
        }
    });
    true
}
