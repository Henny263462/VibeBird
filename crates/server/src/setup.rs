use vibebird_speech::{fill, heard};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;

pub const PROGRAM: &str = "/usr/local/bin/vibebird-server";
const UNITS: &str = "/etc/systemd/system";
pub const HOST: &str = "vibebird-server.service";
const UPDATE: &str = "vibebird-update.service";
const TIMER: &str = "vibebird-update.timer";

type Done = Result<(), String>;

pub fn tell(program: &str, words: &[&str]) -> Done {
    let ended = Command::new(program).args(words).status().map_err(|error| format!("{program}: {error}"))?;
    if ended.success() { Ok(()) } else { Err(fill("{} {} ist fehlgeschlagen.", &[&program, &words.join(" ")])) }
}

fn write(path: &str, text: &str) -> Done {
    fs::write(path, text).map_err(|error| format!("{path}: {error}"))
}

fn shell_of(user: &str) -> Result<String, String> {
    let people = fs::read_to_string("/etc/passwd").map_err(|error| error.to_string())?;
    let line = people.lines().find(|line| line.split(':').next() == Some(user)).ok_or(fill("Den Benutzer {} gibt es nicht.", &[&user]))?;
    Ok(line.rsplit(':').next().filter(|shell| !shell.is_empty()).unwrap_or("/bin/sh").to_string())
}

pub fn install(user: &str, from: &str) -> Done {
    let guests = crate::run::guests(from)?;
    let from: Vec<String> = guests.iter().map(ToString::to_string).collect();
    let shell = shell_of(user)?;
    let source = std::env::current_exe().map_err(|error| error.to_string())?;
    if source != std::path::Path::new(PROGRAM) {
        let fresh = format!("{PROGRAM}.new");
        fs::copy(&source, &fresh).map_err(|error| fill("{}: {}. Mit sudo starten.", &[&fresh, &heard(&error.to_string())]))?;
        fs::set_permissions(&fresh, fs::Permissions::from_mode(0o755)).map_err(|error| error.to_string())?;
        fs::rename(&fresh, PROGRAM).map_err(|error| error.to_string())?;
    }
    let host = format!(
        "[Unit]\nDescription=VibeBird\nAfter=network-online.target\nWants=network-online.target\n\n[Service]\nUser={user}\nEnvironment=SHELL={shell}\nExecStart={PROGRAM} run --from {}\nStateDirectory=vibebird\nStateDirectoryMode=0700\nRestart=always\nRestartSec=3\n\n[Install]\nWantedBy=multi-user.target\n",
        from.join(",")
    );
    let update = format!("[Unit]\nDescription=VibeBird und NetBird aktuell halten\n\n[Service]\nType=oneshot\nExecStart={PROGRAM} update\n");
    let timer = "[Unit]\nDescription=VibeBird und NetBird aktuell halten\n\n[Timer]\nOnCalendar=*-*-* 04:30:00\nRandomizedDelaySec=1h\nPersistent=true\n\n[Install]\nWantedBy=timers.target\n";
    write(&format!("{UNITS}/{HOST}"), &host)?;
    write(&format!("{UNITS}/{UPDATE}"), &update)?;
    write(&format!("{UNITS}/{TIMER}"), timer)?;
    tell("systemctl", &["daemon-reload"])?;
    tell("systemctl", &["enable", HOST])?;
    tell("systemctl", &["restart", HOST])?;
    tell("systemctl", &["enable", "--now", TIMER])
}

pub fn remove() -> Done {
    let _ = tell("systemctl", &["disable", "--now", HOST, TIMER]);
    for unit in [HOST, UPDATE, TIMER] {
        let _ = fs::remove_file(format!("{UNITS}/{unit}"));
    }
    let _ = fs::remove_dir_all("/var/lib/vibebird");
    let _ = fs::remove_file(PROGRAM);
    tell("systemctl", &["daemon-reload"])
}
