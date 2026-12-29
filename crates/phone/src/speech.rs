use std::fmt::Display;
use vibebird_speech::{begin, fill};

#[uniffi::export]
pub fn speak(code: String) {
    begin(&code);
}

#[uniffi::export]
pub fn spoken(text: String, parts: Vec<String>) -> String {
    let parts: Vec<&dyn Display> = parts.iter().map(|part| part as &dyn Display).collect();
    fill(&text, &parts)
}
