use crate::place::{Done, Explain, note, own, say};
use std::process::Command;
use vibebird_update::{SERVICE, newest};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn renew() -> Done<bool> {
    let release = newest()?;
    if !release.is_newer_than(VERSION) {
        return Ok(false);
    }
    let (now, fresh, before) = (own().join(SERVICE), own().join("Dienst-neu.exe"), own().join("Dienst-vorher.exe"));
    release.fetch(SERVICE, &fresh)?;
    let answer = say(Command::new(&fresh).arg("version"))?;
    if answer != release.version {
        return Err(format!("Der neue Dienst meldet {answer} statt {}.", release.version));
    }
    let _ = std::fs::remove_file(&before);
    std::fs::rename(&now, &before).explain("Dienst")?;
    if let Err(problem) = std::fs::rename(&fresh, &now) {
        std::fs::rename(&before, &now).explain("Dienst")?;
        return Err(format!("Dienst: {problem}"));
    }
    note(&format!("VibeBird {VERSION} auf {} aktualisiert", release.version));
    Ok(true)
}
