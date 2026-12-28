#![windows_subsystem = "windows"]

mod entries;
mod raise;
mod remove;

use flate2::read::DeflateDecoder;
use std::io::{Error, Read, Result};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;
use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MESSAGEBOX_RESULT, MESSAGEBOX_STYLE, MessageBoxW};
use windows::core::HSTRING;

const APP: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/app"));
const SERVICE: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/service"));
const NO_WINDOW: u32 = 0x0800_0000;
const PROGRAM: &str = "vibebird.exe";
const HELPER: &str = "vibebird-service.exe";
const LIBRARY: &str = "vibebird_net.dll";
const REMOVER: &str = "deinstallieren.exe";

fn local() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default()
}

fn folder() -> PathBuf {
    local().join("Programs").join("VibeBird")
}

fn ask(text: &str, style: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    unsafe { MessageBoxW(None, &HSTRING::from(text), &HSTRING::from("VibeBird"), style) }
}

fn quiet(program: &str, arguments: &[&str]) -> bool {
    Command::new(program).args(arguments).creation_flags(NO_WINDOW).output().is_ok_and(|done| done.status.success())
}

fn stop() -> bool {
    quiet("taskkill", &["/F", "/IM", PROGRAM])
}

fn unpack(data: &[u8], target: &Path) -> Result<()> {
    let mut whole = Vec::new();
    DeflateDecoder::new(data).read_to_end(&mut whole)?;
    if whole.is_empty() {
        return Err(Error::other("Das Setup ist unvollständig."));
    }
    let mut last = Ok(());
    for _ in 0..20 {
        last = std::fs::write(target, &whole);
        if last.is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
    last
}

fn install() -> Result<bool> {
    let folder = folder();
    std::fs::create_dir_all(&folder)?;
    let ran = stop();
    unpack(APP, &folder.join(PROGRAM))?;
    unpack(SERVICE, &folder.join(HELPER))?;
    let _ = std::fs::remove_file(folder.join(LIBRARY));
    std::fs::copy(std::env::current_exe()?, folder.join(REMOVER))?;
    entries::create(&folder).map_err(|error| Error::other(error.message()))?;
    Ok(ran)
}

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let has = |wanted: &str| arguments.iter().any(|argument| argument == wanted);
    if has("--remove") {
        remove::run(has("--quiet"));
        return;
    }
    match install() {
        Ok(ran) if has("--quiet") => {
            if ran {
                let _ = Command::new(folder().join(PROGRAM)).arg("--hidden").spawn();
            }
        }
        Ok(_) => {
            let _ = Command::new(folder().join(PROGRAM)).spawn();
            raise::service();
        }
        Err(error) => {
            ask(&format!("VibeBird konnte nicht installiert werden.\n\n{error}"), MB_ICONERROR);
            std::process::exit(1);
        }
    }
}
