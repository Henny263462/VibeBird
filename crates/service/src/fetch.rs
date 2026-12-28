use crate::place::{Done, Explain, NETBIRD, TUNNEL, say, system};
use crate::signature::check;
use std::path::Path;
use std::process::Command;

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

pub fn numbers(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.trim().split('.').map(|part| part.parse().ok());
    let found = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(found)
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

#[cfg(test)]
mod tests {
    use super::numbers;

    #[test]
    fn versions_compare_by_number() {
        assert!(numbers("0.86.10") > numbers("0.86.9"));
        assert!(numbers("1.0.0") > numbers("0.99.9"));
        for wrong in ["", "0.86", "0.86.1-rc1", "0.86.1.2", "../../x"] {
            assert_eq!(numbers(wrong), None, "{wrong}");
        }
    }
}
