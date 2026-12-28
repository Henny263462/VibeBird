use crate::place::{Done, Explain, NETBIRD, TUNNEL, say, system};
use crate::signature::check;
use std::path::Path;
use std::process::Command;
use vibebird_update::numbers;

const RELEASES: &str = "https://api.github.com/repos/netbirdio/netbird/releases/latest";
const FILES: &str = "https://github.com/netbirdio/netbird/releases/download";

fn load() -> Command {
    let mut curl = Command::new(system("curl.exe"));
    curl.args(["-fsSL", "--proto", "=https", "--retry", "3", "--max-time", "600", "-A", "VibeBird"]);
    curl
}

pub fn newest() -> Done<String> {
    let answer = say(load().arg(RELEASES))?;
    let answer: serde_json::Value = serde_json::from_str(&answer).explain("Versionsliste")?;
    let version = answer["tag_name"].as_str().unwrap_or_default().trim_start_matches('v').to_string();
    if numbers(&version).is_some() { Ok(version) } else { Err(format!("Unbekannte Version {version}")) }
}

pub fn fetch(folder: &Path) -> Done<String> {
    let version = newest()?;
    let _ = std::fs::remove_dir_all(folder);
    std::fs::create_dir_all(folder).explain("Ordner")?;
    let packed = folder.join("netbird.tar.gz");
    say(load().arg("-o").arg(&packed).arg(format!("{FILES}/v{version}/netbird_{version}_windows_amd64_signed.tar.gz")))?;
    say(Command::new(system("tar.exe")).arg("-xzf").arg(&packed).arg("-C").arg(folder).args([NETBIRD, TUNNEL]))?;
    std::fs::remove_file(packed).explain("Aufräumen")?;
    check(&folder.join(NETBIRD), "NetBird GmbH")?;
    check(&folder.join(TUNNEL), "WireGuard LLC")?;
    Ok(version)
}
