use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::null;
use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, GetLastError, WAIT_OBJECT_0};
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW};
use windows_sys::Win32::System::Threading::{
    CreateEventW, GetExitCodeProcess, INFINITE, OpenEventW, SYNCHRONIZATION_SYNCHRONIZE, SetEvent, WaitForSingleObject,
};
use windows_sys::Win32::UI::Shell::{
    FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_WANTNUKEWARNING, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, SHFILEOPSTRUCTW, SHFileOperationW,
    ShellExecuteExW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const NAME: &str = "VibeBird";
pub const HIDDEN: &str = "--hidden";
pub const CHANGE: &str = "--change";

fn wide(text: &str) -> Vec<u16> {
    std::ffi::OsStr::new(text).encode_wide().chain([0]).collect()
}

pub fn recycle(paths: &[PathBuf]) -> bool {
    if paths.is_empty() || !paths.iter().all(|path| path.is_absolute()) {
        return false;
    }
    let list: Vec<u16> = paths.iter().flat_map(|path| path.as_os_str().encode_wide().chain([0])).chain([0]).collect();
    let mut order = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: list.as_ptr(),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_WANTNUKEWARNING) as u16,
        ..Default::default()
    };
    unsafe { SHFileOperationW(&mut order) == 0 && order.fAnyOperationsAborted == 0 }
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

fn bell(name: &str) -> (usize, bool) {
    let place = crate::saved::folder().to_string_lossy().to_lowercase().replace(['\\', ':'], "_");
    let name = wide(&format!("VibeBird{place}{name}"));
    let event = unsafe { CreateEventW(null(), 0, 0, name.as_ptr()) };
    (event as usize, unsafe { GetLastError() } == ERROR_ALREADY_EXISTS)
}

pub fn ring(name: &str) {
    unsafe { SetEvent(bell(name).0 as _) };
}

pub fn listen(name: &str, heard: impl Fn() + Send + 'static) {
    let (event, _) = bell(name);
    std::thread::spawn(move || {
        while unsafe { WaitForSingleObject(event as _, INFINITE) } == WAIT_OBJECT_0 {
            heard();
        }
    });
}

pub fn is_running() -> bool {
    bell("").1
}

pub fn name_entry(label: &str) {
    for kind in ["*", "Directory"] {
        let entry = wide(&format!(r"Software\Classes\{kind}\shell\VibeBird"));
        let label = wide(label);
        let known = unsafe {
            RegGetValueW(HKEY_CURRENT_USER, entry.as_ptr(), null(), RRF_RT_REG_SZ, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut())
        };
        if known == 0 {
            unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, entry.as_ptr(), null(), REG_SZ, label.as_ptr().cast(), (label.len() * 2) as u32) };
        }
    }
}

fn service() -> PathBuf {
    std::env::var_os("ProgramFiles").map_or_else(|| r"C:\Program Files".into(), PathBuf::from).join("VibeBird").join("vibebird-service.exe")
}

pub fn has_stage() -> bool {
    service().with_file_name("bildschirm.an").exists()
}

pub fn is_stage_busy() -> bool {
    let name = wide("Global\\VibeBirdBesuch");
    let event = unsafe { OpenEventW(SYNCHRONIZATION_SYNCHRONIZE, 0, name.as_ptr()) };
    if event.is_null() {
        return unsafe { GetLastError() } == ERROR_ACCESS_DENIED;
    }
    unsafe { CloseHandle(event) };
    true
}

pub fn allow_stage(on: bool) -> bool {
    let Ok(app) = std::env::current_exe() else { return false };
    let installed = service();
    let words = if on { format!("install \"{}\" --screen", app.display()) } else { "allow off".into() };
    let program = if on { app.with_file_name("vibebird-service.exe") } else { installed };
    as_admin(&program, &words) && has_stage() == on
}

pub fn change_as_admin(words: &str) -> bool {
    std::env::current_exe().is_ok_and(|program| as_admin(&program, words))
}

fn as_admin(program: &Path, words: &str) -> bool {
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
