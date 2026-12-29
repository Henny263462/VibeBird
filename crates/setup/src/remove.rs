use vibebird_speech::say;
use crate::{HELPER, LIBRARY, NO_WINDOW, PROGRAM, REMOVER, ask, entries, folder, local, raise, stop};
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::time::Duration;
use windows::Win32::UI::WindowsAndMessaging::{IDCANCEL, IDYES, MB_ICONQUESTION, MB_YESNOCANCEL};

pub fn run(quiet: bool) {
    let mut forget = false;
    if !quiet {
        let answer = ask(
            say("VibeBird wird entfernt, zusammen mit der NetBird-Verbindung dieses PCs.\n\nSollen auch deine Einstellungen gelöscht werden?"),
            MB_ICONQUESTION | MB_YESNOCANCEL,
        );
        if answer == IDCANCEL {
            return;
        }
        forget = answer == IDYES;
    }
    stop();
    std::thread::sleep(Duration::from_millis(500));
    if !quiet && raise::installed().exists() {
        raise::run("remove");
    }
    entries::delete();
    let folder = folder();
    for name in [PROGRAM, HELPER, LIBRARY] {
        let _ = std::fs::remove_file(folder.join(name));
    }
    if forget {
        for name in ["settings.json", "netbird.json", "netbird-state.json", "host.key", "post.json"] {
            let _ = std::fs::remove_file(local().join("VibeBird").join(name));
        }
        for name in ["Update", "Auftrag", "Ablage"] {
            let _ = std::fs::remove_dir_all(local().join("VibeBird").join(name));
        }
        let _ = std::fs::remove_dir(local().join("VibeBird"));
    }
    let last = format!("/C ping -n 3 127.0.0.1 >nul & del \"{}\" & rmdir \"{}\"", folder.join(REMOVER).display(), folder.display());
    let _ = Command::new("cmd").raw_arg(last).current_dir(local()).creation_flags(NO_WINDOW).spawn();
}
