use crate::fetch::{fetch, newest};
use crate::place::{Done, Explain, NETBIRD, TUNNEL, netbird, note, own, say};
use std::path::Path;
use std::process::Command;
use std::time::Duration;
use vibebird_update::numbers;

pub fn tell(words: &[&str]) -> Done<String> {
    say(Command::new(netbird().join(NETBIRD)).args(words))
}

fn works() -> bool {
    (0..30).any(|_| {
        std::thread::sleep(Duration::from_secs(1));
        tell(&["service", "status"]).is_ok_and(|text| text.to_lowercase().contains("running")) && tell(&["status"]).is_ok()
    })
}

fn shift(from: &Path, to: &Path) -> Done {
    for name in [NETBIRD, TUNNEL] {
        let mut last = Ok(());
        for _ in 0..20 {
            last = std::fs::rename(from.join(name), to.join(name));
            if last.is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        last.explain(name)?;
    }
    Ok(())
}

pub fn update() -> Done {
    let now = tell(&["version"])?;
    if numbers(&newest()?) <= numbers(&now) {
        return Ok(());
    }
    let (fresh, before) = (own().join("Neu"), own().join("Vorher"));
    let version = fetch(&fresh)?;
    let _ = std::fs::remove_dir_all(&before);
    std::fs::create_dir_all(&before).explain("Ordner")?;
    tell(&["service", "stop"])?;
    let moved = shift(&netbird(), &before).and_then(|()| shift(&fresh, &netbird()));
    let started = moved.and_then(|()| tell(&["service", "start"])).is_ok() && works();
    if started {
        note(&format!("NetBird {now} auf {version} aktualisiert"));
        let _ = std::fs::remove_dir_all(&fresh);
        return Ok(());
    }
    let _ = tell(&["service", "stop"]);
    for name in [NETBIRD, TUNNEL] {
        if before.join(name).exists() {
            let _ = std::fs::remove_file(netbird().join(name));
            let _ = std::fs::rename(before.join(name), netbird().join(name));
        }
    }
    tell(&["service", "start"])?;
    Err(format!("NetBird {version} startet nicht, {now} läuft weiter."))
}

pub fn begin() -> Done {
    let _ = tell(&["service", "install"]);
    tell(&["service", "start"])?;
    if works() { Ok(()) } else { Err("Der NetBird-Dienst antwortet nicht.".into()) }
}
