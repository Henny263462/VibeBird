use vibebird_speech::{fill, heard, say};
use crate::{HELPER, PROGRAM, ask, folder, local};
use std::path::PathBuf;
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::Threading::{GetExitCodeProcess, INFINITE, WaitForSingleObject};
use windows::Win32::UI::Shell::{SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows::Win32::UI::WindowsAndMessaging::{IDOK, MB_ICONINFORMATION, MB_ICONWARNING, MB_OKCANCEL, SW_HIDE};
use windows::core::{HSTRING, PCWSTR, w};

fn about() -> &'static str {
    say("VibeBird verbindet jetzt den ganzen PC und hält NetBird selbst aktuell.\n\nIst „Für deine Geräte erreichbar“ an, können deine Geräte danach auch Admin-Abfragen und den Sperrbildschirm bedienen.\n\nFalls die NetBird-App installiert ist, wird sie dabei ersetzt. Deine Anmeldung und deine Adresse bleiben. Die Verbindung ist kurz weg.\n\nWindows fragt gleich nach Administratorrechten.")
}

fn programs() -> PathBuf {
    std::env::var_os("ProgramFiles").map_or_else(|| r"C:\Program Files".into(), PathBuf::from).join("VibeBird")
}

pub fn installed() -> PathBuf {
    programs().join(HELPER)
}

fn reachable() -> bool {
    let saved = std::fs::read_to_string(local().join("VibeBird").join("settings.json")).unwrap_or_default();
    saved.lines().any(|line| line.trim().trim_end_matches(',') == "\"reachable\": true")
}

fn current() -> bool {
    let read = |path: PathBuf| std::fs::read(path).ok();
    read(installed()).is_some_and(|there| Some(there) == read(folder().join(HELPER)))
}

pub fn run(words: &str) -> Option<u32> {
    let (program, words) = (HSTRING::from(folder().join(HELPER).as_path()), HSTRING::from(words));
    let mut about = SHELLEXECUTEINFOW {
        cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: w!("runas"),
        lpFile: PCWSTR(program.as_ptr()),
        lpParameters: PCWSTR(words.as_ptr()),
        nShow: SW_HIDE.0,
        ..Default::default()
    };
    let mut code = 1;
    unsafe {
        ShellExecuteExW(&mut about).ok()?;
        WaitForSingleObject(about.hProcess, INFINITE);
        let _ = GetExitCodeProcess(about.hProcess, &mut code);
        let _ = CloseHandle(about.hProcess);
    }
    Some(code)
}

pub fn service() {
    if current() || ask(about(), MB_ICONINFORMATION | MB_OKCANCEL) != IDOK {
        return;
    }
    let app = folder().join(PROGRAM);
    let screen = if reachable() { " --screen" } else { "" };
    match run(&format!("install \"{}\"{screen}", app.display())) {
        Some(0) => {}
        None => {
            ask(say("Ohne Administratorrechte bleibt alles, wie es war. Starte das Setup einfach noch einmal."), MB_ICONWARNING);
        }
        Some(_) => {
            let log = std::fs::read_to_string(programs().join("service.log")).unwrap_or_default();
            let reason = log.lines().last().and_then(|line| line.split_once(' ')).map_or("", |(_, reason)| reason);
            ask(&fill("Der Dienst konnte nicht eingerichtet werden.\n\n{}\n\nStarte das Setup bitte noch einmal.", &[&heard(reason)]), MB_ICONWARNING);
        }
    }
}
