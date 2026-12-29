mod table;
mod tongue;

use std::fmt::Display;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
pub use table::keys;
pub use tongue::Tongue;

static NOW: AtomicUsize = AtomicUsize::new(0);

pub fn begin(wish: &str) {
    let system = || sys_locale::get_locales().find_map(|code| Tongue::from_code(&code)).unwrap_or(Tongue::English);
    let tongue = Tongue::from_code(wish).unwrap_or_else(system);
    NOW.store(Tongue::ALL.iter().position(|other| *other == tongue).unwrap_or(0), Relaxed);
}

pub fn current() -> Tongue {
    Tongue::ALL[NOW.load(Relaxed)]
}

pub fn say(text: &'static str) -> &'static str {
    table::find(current(), text).unwrap_or(text)
}

pub fn fill(text: &str, parts: &[&dyn Display]) -> String {
    let mut parts = parts.iter();
    let mut pieces = table::find(current(), text).unwrap_or(text).split("{}");
    let mut whole = pieces.next().unwrap_or_default().to_string();
    for piece in pieces {
        if let Some(part) = parts.next() {
            whole += &part.to_string();
        }
        whole += piece;
    }
    whole
}

pub fn heard(text: &str) -> String {
    let tongue = current();
    if let Some(found) = table::find(tongue, text) {
        return found.to_string();
    }
    match table::pattern(tongue, text) {
        Some((key, parts)) => {
            let parts: Vec<String> = parts.into_iter().map(heard).collect();
            let shown: Vec<&dyn Display> = parts.iter().map(|part| part as &dyn Display).collect();
            fill(key, &shown)
        }
        None => text.to_string(),
    }
}

pub fn number(value: impl Into<f64>, digits: usize) -> String {
    let text = format!("{:.digits$}", value.into());
    if current() == Tongue::English { text } else { text.replace('.', ",") }
}

pub fn date(year: u16, month: u16, day: u16) -> String {
    match current() {
        Tongue::English => format!("{year}-{month:02}-{day:02}"),
        Tongue::French | Tongue::Spanish | Tongue::Italian => format!("{day:02}/{month:02}/{year}"),
        Tongue::German | Tongue::Polish | Tongue::Turkish => format!("{day:02}.{month:02}.{year}"),
    }
}
