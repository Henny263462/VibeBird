use vibebird_speech::fill;
use crate::setup::{HOST, PROGRAM, tell};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;
use std::time::Duration;
use vibebird_update::{SERVER, newest};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");

fn said(error: impl std::fmt::Display) -> String {
    error.to_string()
}

fn consoles_open() -> bool {
    let members = fs::read_to_string(format!("/sys/fs/cgroup/system.slice/{HOST}/cgroup.procs")).unwrap_or_default();
    members.lines().count() > 1
}

fn version_of(program: &str) -> Option<String> {
    let output = Command::new(program).arg("version").output().ok()?;
    output.status.success().then(|| String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn works() -> bool {
    std::thread::sleep(Duration::from_secs(5));
    tell("systemctl", &["is-active", "--quiet", HOST]).is_ok()
}

pub fn renew() -> Result<(), String> {
    let release = newest()?;
    if !release.is_newer_than(VERSION) {
        println!("{}", fill("VibeBird {} ist aktuell.", &[&VERSION]));
        return Ok(());
    }
    if consoles_open() {
        println!("{}", fill("Es ist noch eine Konsole offen, VibeBird {} kommt beim nächsten Mal.", &[&release.version]));
        return Ok(());
    }
    let (fresh, before) = (format!("{PROGRAM}.neu"), format!("{PROGRAM}.vorher"));
    release.fetch(SERVER, Path::new(&fresh))?;
    fs::set_permissions(&fresh, fs::Permissions::from_mode(0o755)).map_err(said)?;
    if version_of(&fresh).as_deref() != Some(release.version.as_str()) {
        return Err(fill("VibeBird {} läuft hier nicht.", &[&release.version]));
    }
    fs::copy(PROGRAM, &before).map_err(said)?;
    fs::rename(&fresh, PROGRAM).map_err(said)?;
    if tell("systemctl", &["restart", HOST]).is_ok() && works() {
        println!("{}", fill("VibeBird {} auf {} aktualisiert", &[&VERSION, &release.version]));
        return fs::remove_file(before).map_err(said);
    }
    fs::rename(&before, PROGRAM).map_err(said)?;
    tell("systemctl", &["restart", HOST])?;
    Err(fill("VibeBird {} startet nicht, {} läuft weiter.", &[&release.version, &VERSION]))
}
