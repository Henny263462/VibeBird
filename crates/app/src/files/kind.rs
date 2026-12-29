use vibebird_speech::fill;
use crate::theme::Colors;
use gpui::{Rgba, rgb};
use std::cmp::Ordering;
use std::time::{SystemTime, UNIX_EPOCH};
use vibebird_remote::Entry;
use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows_sys::Win32::System::Time::{FileTimeToSystemTime, SystemTimeToTzSpecificLocalTime};

#[derive(Clone, Copy, PartialEq)]
pub enum Sort {
    Name,
    Changed,
    Size,
}

pub fn order(left: &Entry, right: &Entry, sort: Sort, down: bool) -> Ordering {
    let name = || natural(&left.name, &right.name);
    let inside = match sort {
        Sort::Name => name(),
        Sort::Changed => left.changed.cmp(&right.changed).then_with(name),
        Sort::Size => left.size.cmp(&right.size).then_with(name),
    };
    right.folder.cmp(&left.folder).then(if down { inside.reverse() } else { inside })
}

fn natural(left: &str, right: &str) -> Ordering {
    let (left, right) = (left.to_lowercase(), right.to_lowercase());
    let (mut one, mut two) = (left.chars().peekable(), right.chars().peekable());
    loop {
        match (one.peek().copied(), two.peek().copied()) {
            (Some(a), Some(b)) if a.is_ascii_digit() && b.is_ascii_digit() => {
                let number = |letters: &mut std::iter::Peekable<std::str::Chars>| {
                    let mut value = 0u64;
                    while let Some(digit) = letters.peek().and_then(|letter| letter.to_digit(10)) {
                        value = value.saturating_mul(10).saturating_add(digit as u64);
                        letters.next();
                    }
                    value
                };
                let found = number(&mut one).cmp(&number(&mut two));
                if found != Ordering::Equal {
                    return found;
                }
            }
            (Some(a), Some(b)) if a == b => {
                one.next();
                two.next();
            }
            (a, b) => return a.cmp(&b).then_with(|| left.cmp(&right)),
        }
    }
}

pub fn symbol(entry: &Entry, c: &Colors) -> (&'static str, Rgba) {
    if entry.folder {
        return if entry.name.ends_with(":\\") { ("disk", c.mid) } else { ("folder", c.accent) };
    }
    let end = entry.name.rsplit_once('.').map(|(_, end)| end.to_lowercase()).unwrap_or_default();
    match end.as_str() {
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "ico" | "heic" | "psd" => ("picture", rgb(0x9b7bea)),
        "mp4" | "mkv" | "mov" | "avi" | "webm" | "m4v" => ("film", rgb(0xdb5f97)),
        "mp3" | "wav" | "flac" | "ogg" | "m4a" | "opus" => ("music", rgb(0x2fa87a)),
        "zip" | "7z" | "rar" | "gz" | "tar" | "xz" | "zst" | "tgz" | "jar" => ("box", rgb(0xc7922c)),
        "exe" | "msi" | "bat" | "cmd" | "ps1" | "sh" | "appx" | "ipa" | "apk" => ("app", rgb(0x4c93e6)),
        "iso" | "img" | "vhd" | "vhdx" | "qcow2" => ("disk", c.mid),
        "rs" | "js" | "ts" | "tsx" | "py" | "java" | "c" | "cpp" | "h" | "cs" | "go" | "html" | "css" | "json" | "toml" | "yml" | "yaml" | "xml"
        | "lua" | "sql" => ("code", rgb(0x3f9fbf)),
        _ => ("doc", c.low),
    }
}

pub fn date(changed: Option<SystemTime>) -> String {
    let local = changed.and_then(|changed| Some((local(changed)?, local(SystemTime::now())?)));
    let Some((then, now)) = local else { return String::new() };
    let day = |time: &SYSTEMTIME| (time.wYear, time.wMonth, time.wDay);
    match day(&then) == day(&now) {
        true => fill("Heute {}", &[&format!("{:02}:{:02}", then.wHour, then.wMinute)]),
        false => vibebird_speech::date(then.wYear, then.wMonth, then.wDay),
    }
}

fn local(time: SystemTime) -> Option<SYSTEMTIME> {
    let ticks = (time.duration_since(UNIX_EPOCH).ok()?.as_secs() + 11_644_473_600).checked_mul(10_000_000)?;
    let ticks = FILETIME { dwLowDateTime: ticks as u32, dwHighDateTime: (ticks >> 32) as u32 };
    let (mut world, mut here) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    let worked =
        unsafe { FileTimeToSystemTime(&ticks, &mut world) != 0 && SystemTimeToTzSpecificLocalTime(std::ptr::null(), &world, &mut here) != 0 };
    worked.then_some(here)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn entry(name: &str, folder: bool, size: u64) -> Entry {
        Entry { name: name.into(), folder, size, changed: None, hidden: false }
    }

    #[test]
    fn folders_stay_on_top_and_numbers_count() {
        let mut all = [entry("bild10.png", false, 5), entry("Bild2.png", false, 9), entry("zoo", true, 0), entry("alt", true, 0)];
        let names = |all: &[Entry]| all.iter().map(|entry| entry.name.clone()).collect::<Vec<_>>();
        all.sort_by(|left, right| order(left, right, Sort::Name, false));
        assert_eq!(names(&all), ["alt", "zoo", "Bild2.png", "bild10.png"]);
        all.sort_by(|left, right| order(left, right, Sort::Size, true));
        assert_eq!(names(&all)[2..], ["Bild2.png", "bild10.png"]);
    }

    #[test]
    fn dates_are_short() {
        assert!(date(Some(SystemTime::now())).starts_with("Heute "));
        assert_eq!(date(Some(UNIX_EPOCH + Duration::from_secs(1_000_000_000))), "09.09.2001");
        assert_eq!(date(None), "");
    }
}
