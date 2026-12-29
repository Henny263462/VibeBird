use std::collections::{BTreeMap, VecDeque};

const MOST: usize = 512 * 1024;
const SPARE: usize = 64 * 1024;
const LINE: usize = 4096;

#[derive(Default)]
pub struct Past {
    data: VecDeque<u8>,
    modes: BTreeMap<u16, bool>,
}

impl Past {
    pub fn push(&mut self, data: &[u8]) {
        self.data.extend(data);
        if self.data.len() <= MOST + SPARE {
            return;
        }
        let least = self.data.len() - MOST;
        let line = self.data.iter().skip(least).take(LINE).position(|byte| *byte == b'\n').map_or(0, |at| at + 1);
        let gone: Vec<u8> = self.data.drain(..least + line).collect();
        modes(&gone, |mode, on| {
            self.modes.insert(mode, on);
        });
    }

    pub fn replay(&self) -> Vec<u8> {
        let mut all: Vec<u8> = self.modes.iter().flat_map(|(mode, on)| format!("\x1b[?{mode}{}", if *on { 'h' } else { 'l' }).into_bytes()).collect();
        all.extend(&self.data);
        all
    }

    pub fn title(&self) -> String {
        let all: Vec<u8> = self.data.iter().copied().collect();
        let begins = |at: &usize| matches!(&all[*at..], [0x1b, b']', b'0' | b'2', b';', ..]);
        let found = (0..all.len().saturating_sub(3)).rev().filter(begins).find_map(|at| {
            let rest = &all[at + 4..];
            let end = rest.iter().take(300).position(|byte| matches!(byte, 0x07 | 0x1b))?;
            Some(String::from_utf8_lossy(&rest[..end]).trim().to_string())
        });
        found.unwrap_or_default()
    }
}

fn modes(data: &[u8], mut found: impl FnMut(u16, bool)) {
    let mut rest = data;
    while let Some(at) = rest.windows(3).position(|part| part == b"\x1b[?") {
        rest = &rest[at + 3..];
        let length = rest.iter().position(|byte| !matches!(byte, b'0'..=b'9' | b';')).unwrap_or(rest.len());
        let on = match rest.get(length) {
            Some(b'h') => true,
            Some(b'l') => false,
            _ => continue,
        };
        String::from_utf8_lossy(&rest[..length]).split(';').filter_map(|mode| mode.parse().ok()).for_each(|mode| found(mode, on));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_past_keeps_its_end_and_its_modes() {
        let mut past = Past::default();
        past.push(b"\x1b[?1049h\x1b[?25;2004h\x1b[?25l");
        (0..80_000).for_each(|line| past.push(format!("Zeile {line}\r\n").as_bytes()));
        let text = String::from_utf8(past.replay()).unwrap();
        let rest = text.strip_prefix("\x1b[?25l\x1b[?1049h\x1b[?2004h").unwrap();
        assert!(rest.starts_with("Zeile ") && rest.ends_with("Zeile 79999\r\n"));
        assert!(rest.len() > MOST - LINE && rest.len() <= MOST + SPARE);
    }

    #[test]
    fn the_last_title_counts() {
        let mut past = Past::default();
        assert_eq!(past.title(), "");
        past.push("\x1b]0;alt\x07 Text \x1b]2;größe: bauen\x1b\\ mehr".as_bytes());
        assert_eq!(past.title(), "größe: bauen");
        past.push(b"\x1b]2;offen");
        assert_eq!(past.title(), "größe: bauen");
    }
}
