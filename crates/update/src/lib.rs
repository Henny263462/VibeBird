mod list;
mod load;

pub use list::{File, Release, numbers};

pub const SETUP: &str = "VibeBird-Setup.exe";
pub const SERVICE: &str = "vibebird-service.exe";
pub const SERVER: &str = "vibebird-server";
pub const LIST: &str = "update.txt";

const PLACE: &str = "https://github.com/Henny263462/VibeBird/releases";
const KEY: &[u8] = include_bytes!("../release.pub");

pub type Done<T = ()> = Result<T, String>;

pub fn newest() -> Done<Release> {
    newest_at(PLACE, KEY)
}

pub fn newest_at(place: &str, key: &[u8]) -> Done<Release> {
    let text = load::text(&format!("{place}/latest/download/{LIST}"))?;
    let mut release = list::read(&text, key)?;
    release.place = format!("{place}/download/v{}", release.version);
    Ok(release)
}
