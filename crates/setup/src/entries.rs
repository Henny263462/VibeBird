use crate::{PROGRAM, REMOVER};
use std::path::{Path, PathBuf};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, IPersistFile};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_DWORD, REG_SZ, RegDeleteKeyValueW, RegDeleteTreeW, RegSetKeyValueW};
use windows::Win32::UI::Shell::{IShellLinkW, SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify, ShellLink};
use vibebird_speech::say;
use windows::core::{HSTRING, Interface, PCWSTR, Result, w};

const ENTRY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\VibeBird");
const MENUS: [PCWSTR; 2] =
    [w!("Software\\Classes\\*\\shell\\VibeBird"), w!("Software\\Classes\\Directory\\shell\\VibeBird")];
const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");

pub fn shortcut() -> PathBuf {
    std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_default().join("Microsoft/Windows/Start Menu/Programs/VibeBird.lnk")
}

pub fn create(folder: &Path) -> Result<()> {
    let program = folder.join(PROGRAM);
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        link.SetPath(&HSTRING::from(program.as_path()))?;
        link.SetWorkingDirectory(&HSTRING::from(folder))?;
        link.cast::<IPersistFile>()?.Save(&HSTRING::from(shortcut().as_path()), true)?;
    }
    for menu in MENUS {
        put(menu, w!(""), say("Mit VibeBird senden"))?;
        put(menu, w!("Icon"), &program.to_string_lossy())?;
        put(menu, w!("MultiSelectModel"), "Player")?;
        let command: HSTRING = unsafe { format!("{}\\command", menu.to_string()?) }.into();
        put(PCWSTR(command.as_ptr()), w!(""), &format!("\"{}\" --send \"%1\"", program.display()))?;
    }
    let remover = folder.join(REMOVER);
    text(w!("DisplayName"), "VibeBird")?;
    text(w!("DisplayVersion"), env!("CARGO_PKG_VERSION"))?;
    text(w!("Publisher"), "VibeBird")?;
    text(w!("DisplayIcon"), &program.to_string_lossy())?;
    text(w!("InstallLocation"), &folder.to_string_lossy())?;
    text(w!("UninstallString"), &format!("\"{}\" --remove", remover.display()))?;
    text(w!("QuietUninstallString"), &format!("\"{}\" --remove --quiet", remover.display()))?;
    number(w!("NoModify"), 1)?;
    number(w!("NoRepair"), 1)?;
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
    Ok(())
}

pub fn delete() {
    let _ = std::fs::remove_file(shortcut());
    unsafe {
        let _ = RegDeleteTreeW(HKEY_CURRENT_USER, ENTRY);
        for menu in MENUS {
            let _ = RegDeleteTreeW(HKEY_CURRENT_USER, menu);
        }
        let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, w!("VibeBird"));
    }
}

fn text(name: PCWSTR, value: &str) -> Result<()> {
    put(ENTRY, name, value)
}

fn put(place: PCWSTR, name: PCWSTR, value: &str) -> Result<()> {
    let value: Vec<u16> = value.encode_utf16().chain([0]).collect();
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, place, name, REG_SZ.0, Some(value.as_ptr().cast()), (value.len() * 2) as u32).ok() }
}

fn number(name: PCWSTR, value: u32) -> Result<()> {
    unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, ENTRY, name, REG_DWORD.0, Some((&raw const value).cast()), 4).ok() }
}
