use alacritty_terminal::term::TermMode;
use gpui::Keystroke;

pub fn bytes(stroke: &Keystroke, mode: TermMode) -> Option<Vec<u8>> {
    let held = stroke.modifiers;
    let app = mode.contains(TermMode::APP_CURSOR);
    let level = 1 + held.shift as u8 + 2 * held.alt as u8 + 4 * held.control as u8;
    let arrow = |letter: char| match (level, app) {
        (1, true) => format!("\x1bO{letter}"),
        (1, false) => format!("\x1b[{letter}"),
        _ => format!("\x1b[1;{level}{letter}"),
    };
    let tilde = |number: u8| if level == 1 { format!("\x1b[{number}~") } else { format!("\x1b[{number};{level}~") };
    let early = |letter: char| if level == 1 { format!("\x1bO{letter}") } else { format!("\x1b[1;{level}{letter}") };
    let text = match stroke.key.as_str() {
        "enter" if held.alt => "\x1b\r".into(),
        "enter" => "\r".into(),
        "tab" if held.shift => "\x1b[Z".into(),
        "tab" => "\t".into(),
        "escape" => "\x1b".into(),
        "backspace" if held.control => "\x17".into(),
        "backspace" if held.alt => "\x1b\x7f".into(),
        "backspace" => "\x7f".into(),
        "up" => arrow('A'),
        "down" => arrow('B'),
        "right" => arrow('C'),
        "left" => arrow('D'),
        "home" => arrow('H'),
        "end" => arrow('F'),
        "insert" => tilde(2),
        "delete" => tilde(3),
        "pageup" => tilde(5),
        "pagedown" => tilde(6),
        "f1" => early('P'),
        "f2" => early('Q'),
        "f3" => early('R'),
        "f4" => early('S'),
        "f5" => tilde(15),
        "f6" => tilde(17),
        "f7" => tilde(18),
        "f8" => tilde(19),
        "f9" => tilde(20),
        "f10" => tilde(21),
        "f11" => tilde(23),
        "f12" => tilde(24),
        "space" if held.control => "\0".into(),
        key if held.control && !held.alt => control(key)?.to_string(),
        key if held.alt && !held.control && key.chars().count() == 1 => {
            format!("\x1b{}", if held.shift { key.to_uppercase() } else { key.to_string() })
        }
        _ => return None,
    };
    Some(text.into_bytes())
}

fn control(key: &str) -> Option<char> {
    let mut letters = key.chars();
    let (Some(letter), None) = (letters.next(), letters.next()) else { return None };
    match letter {
        'a'..='z' => Some((letter as u8 - b'a' + 1) as char),
        '[' => Some('\x1b'),
        '\\' | '<' => Some('\x1c'),
        ']' | '+' => Some('\x1d'),
        '^' => Some('\x1e'),
        '-' | '_' => Some('\x1f'),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(keys: &'static str, mode: TermMode) -> Option<String> {
        bytes(&Keystroke::parse(keys).unwrap(), mode).map(|data| String::from_utf8(data).unwrap())
    }

    #[test]
    fn keys_become_escape_codes() {
        let plain = TermMode::empty();
        assert_eq!(press("up", plain).as_deref(), Some("\x1b[A"));
        assert_eq!(press("up", TermMode::APP_CURSOR).as_deref(), Some("\x1bOA"));
        assert_eq!(press("ctrl-right", plain).as_deref(), Some("\x1b[1;5C"));
        assert_eq!(press("ctrl-c", plain).as_deref(), Some("\x03"));
        assert_eq!(press("alt-b", plain).as_deref(), Some("\x1bb"));
        assert_eq!(press("shift-tab", plain).as_deref(), Some("\x1b[Z"));
        assert_eq!(press("a", plain), None);
    }
}
