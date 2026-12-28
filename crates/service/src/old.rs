use crate::place::{Done, Explain, programs, say, system};
use std::os::windows::process::CommandExt;
use std::process::Command;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    HKEY, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY, REG_SAM_FLAGS, RRF_RT_REG_SZ, RegCloseKey, RegEnumKeyExW, RegGetValueW,
    RegOpenKeyExW,
};
use windows::core::{HSTRING, PWSTR, w};

const RESTART_LATER: i32 = 3010;
const LIST: windows::core::PCWSTR = w!(r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall");

fn text(list: HKEY, entry: &str, value: &str) -> String {
    let (mut data, mut size) = ([0u16; 1024], 2048u32);
    let found = unsafe {
        RegGetValueW(list, &HSTRING::from(entry), &HSTRING::from(value), RRF_RT_REG_SZ, None, Some(data.as_mut_ptr().cast()), Some(&mut size))
    };
    if found == ERROR_SUCCESS { String::from_utf16_lossy(&data[..(size as usize / 2).saturating_sub(1)]) } else { String::new() }
}

fn entries(view: REG_SAM_FLAGS) -> Vec<(String, String)> {
    let mut list = HKEY::default();
    let mut found = Vec::new();
    if unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, LIST, None, KEY_READ | view, &mut list) } != ERROR_SUCCESS {
        return found;
    }
    for index in 0.. {
        let (mut name, mut size) = ([0u16; 256], 256u32);
        if unsafe { RegEnumKeyExW(list, index, Some(PWSTR(name.as_mut_ptr())), &mut size, None, None, None, None) } != ERROR_SUCCESS {
            break;
        }
        let entry = String::from_utf16_lossy(&name[..size as usize]);
        if text(list, &entry, "DisplayName").eq_ignore_ascii_case("netbird") {
            found.push((entry.clone(), text(list, &entry, "UninstallString")));
        }
    }
    let _ = unsafe { RegCloseKey(list) };
    found
}

pub fn remove() -> Done {
    let folder = programs().join("NetBird");
    let mut entries: Vec<_> = [KEY_WOW64_64KEY, KEY_WOW64_32KEY].into_iter().flat_map(entries).collect();
    entries.dedup();
    for (entry, command) in entries {
        if entry.starts_with('{') {
            let ended = Command::new(system("msiexec.exe")).args(["/x", &entry, "/qn", "/norestart"]).status().explain("msiexec")?;
            if !matches!(ended.code(), Some(0 | RESTART_LATER)) {
                return Err(format!("Die NetBird-App lässt sich nicht entfernen: {ended}"));
            }
            continue;
        }
        let remover = folder.join("netbird_uninstall.exe");
        if command.trim_matches('"').eq_ignore_ascii_case(&remover.to_string_lossy()) && remover.exists() {
            say(Command::new(&remover).raw_arg(format!("/S _?={}", folder.display())))?;
            std::fs::remove_file(&remover).explain("NetBird-App")?;
            let _ = std::fs::remove_dir(&folder);
        }
    }
    Ok(())
}
