use std::os::windows::ffi::OsStrExt;
use std::ptr::null;
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, WAIT_OBJECT_0};
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW};
use windows_sys::Win32::System::Threading::{CreateEventW, GetExitCodeProcess, INFINITE, SetEvent, WaitForSingleObject};
use windows_sys::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const NAME: &str = "VibeBird";
pub const HIDDEN: &str = "--hidden";
pub const CHANGE: &str = "--change";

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

pub fn as_admin(words: &str) -> bool {
    let Ok(program) = std::env::current_exe() else { return false };
    let (verb, program, words) = (wide("runas"), wide(&program.to_string_lossy()), wide(words));
    let mut about = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: verb.as_ptr(),
        lpFile: program.as_ptr(),
        lpParameters: words.as_ptr(),
        nShow: SW_HIDE,
        ..Default::default()
    };
    let mut code = 1;
    unsafe {
        if ShellExecuteExW(&mut about) == 0 || about.hProcess.is_null() {
            return false;
        }
        WaitForSingleObject(about.hProcess, INFINITE);
        GetExitCodeProcess(about.hProcess, &mut code);
        CloseHandle(about.hProcess);
    }
    code == 0
}
