use std::sync::OnceLock;
use std::time::Duration;

const START: &str = "SSH-2.0-VibeBird_";
const LONGEST: usize = 200;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct About {
    pub system: String,
    pub version: String,
    pub trip: Duration,
}

pub fn greeting() -> &'static str {
    static WORDS: OnceLock<String> = OnceLock::new();
    WORDS.get_or_init(|| {
        let kind = if cfg!(windows) { "desktop" } else { "server" };
        let words = format!("{START}{kind} {};{}", env!("CARGO_PKG_VERSION"), system());
        words.chars().filter(|letter| (' '..='~').contains(letter)).take(LONGEST).collect()
    })
}

pub fn read(line: &str) -> Option<(bool, About)> {
    let words = line.trim_end().strip_prefix(START)?;
    let (kind, rest) = words.split_once(' ').unwrap_or((words, ""));
    let (version, system) = rest.split_once(';').unwrap_or((rest, ""));
    Some((kind == "desktop", About { system: system.into(), version: version.into(), trip: Duration::ZERO }))
}

#[cfg(windows)]
fn system() -> String {
    let build = std::process::Command::new("cmd").args(["/d", "/c", "ver"]).creation_flags(0x0800_0000).output();
    let text = build.map(|output| String::from_utf8_lossy(&output.stdout).into_owned()).unwrap_or_default();
    windows(&text)
}

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(any(windows, test))]
fn windows(text: &str) -> String {
    let build = text.split(|letter: char| !letter.is_ascii_digit()).filter_map(|part| part.parse::<u32>().ok()).nth(2);
    match build {
        Some(22000..) => "Windows 11".into(),
        Some(10240..) => "Windows 10".into(),
        _ => "Windows".into(),
    }
}

#[cfg(not(windows))]
fn system() -> String {
    linux(&std::fs::read_to_string("/etc/os-release").unwrap_or_default())
}

#[cfg(any(not(windows), test))]
fn linux(text: &str) -> String {
    let find = |key: &str| {
        let line = text.lines().find_map(|line| line.strip_prefix(key)?.strip_prefix('='));
        line.map(|value| value.trim_matches('"').to_string()).unwrap_or_default()
    };
    let name = find("NAME");
    let name = name.split(" GNU/").next().unwrap_or_default();
    let whole = format!("{name} {}", find("VERSION_ID"));
    if name.is_empty() { "Linux".into() } else { whole.trim().into() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn systems_are_named_and_old_greetings_still_work() {
        assert_eq!(windows("\r\nMicrosoft Windows [Version 10.0.26300.1]\r\n"), "Windows 11");
        assert_eq!(windows("Microsoft Windows [Version 10.0.19045.3803]"), "Windows 10");
        assert_eq!(linux("NAME=\"Ubuntu\"\nVERSION_ID=\"24.04\"\n"), "Ubuntu 24.04");
        assert_eq!(linux("PRETTY_NAME=\"x\"\nNAME=\"Debian GNU/Linux\"\nVERSION_ID=\"12\"\n"), "Debian 12");
        assert_eq!(linux(""), "Linux");
        let (desktop, about) = read(greeting()).unwrap();
        assert_eq!((desktop, about.version.as_str()), (cfg!(windows), env!("CARGO_PKG_VERSION")));
        assert!(!about.system.is_empty());
        assert_eq!(read("SSH-2.0-VibeBird_server\r\n"), Some((false, About::default())));
        assert_eq!(read("SSH-2.0-VibeBird_desktop\r\n"), Some((true, About::default())));
        assert_eq!(read("SSH-2.0-OpenSSH_9.6p1 Ubuntu-3"), None);
    }
}
