use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use vibebird_speech::{Tongue, keys};

const SHOWN: [&str; 7] =
    ["crates/app/src", "crates/phone/src", "crates/setup/src", "crates/server/src", "iphone/App", "iphone/Both", "iphone/Share"];
const CALLS: [&str; 7] = ["say(", "fill(", "input(", "field(", "heard(", "#[error(", "name:"];

struct Literal {
    text: String,
    before: String,
    after: String,
    place: String,
}

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn files(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            files(&path, found);
        } else if path.extension().is_some_and(|end| end == "rs" || end == "swift") {
            found.push(path);
        }
    }
}

fn escaped(text: &str) -> bool {
    text.chars().rev().take_while(|letter| *letter == '\\').count() % 2 == 1
}

fn unescape(raw: &str) -> String {
    raw.replace("\\n", "\n").replace("\\\"", "\"").replace("\\\\", "\\")
}

fn nameless(text: &str) -> String {
    let mut plain = String::new();
    let mut inside = false;
    for letter in text.chars() {
        inside = (inside || letter == '{') && letter != '}';
        if !inside || letter == '{' {
            plain.push(letter);
        }
    }
    plain
}

fn literals(folder: &str) -> Vec<Literal> {
    let mut paths = Vec::new();
    files(&root().join(folder), &mut paths);
    let mut found = Vec::new();
    for path in paths.iter().filter(|path| !path.ends_with("demo.rs")) {
        let whole = std::fs::read_to_string(path).unwrap().replace("\r\n", "\n");
        let code = whole.split("#[cfg(test)]\nmod ").next().unwrap();
        let mut at = 0;
        while let Some(start) = code[at..].find('"').map(|index| at + index) {
            if code[..start].ends_with('\'') && code[start + 1..].starts_with('\'') {
                at = start + 2;
                continue;
            }
            let close = |end: &usize| code[*end..].starts_with('"') && !escaped(&code[start + 1..*end]);
            let raw = code[..start].ends_with("r#").then(|| code[start..].find("\"#").map(|index| start + index)).flatten();
            let end = raw.or_else(|| (start + 1..code.len()).filter(|end| code.is_char_boundary(*end)).find(close)).unwrap_or(code.len() - 1);
            let from = code[..start].char_indices().rev().nth(40).map_or(0, |(index, _)| index);
            let to = code[end + 1..].char_indices().nth(6).map_or(code.len(), |(index, _)| end + 1 + index);
            found.push(Literal {
                text: unescape(&code[start + 1..end]),
                before: code[from..start].trim_end().to_string(),
                after: code[end + 1..to].trim_start().to_string(),
                place: format!("{}:{}", path.file_name().unwrap().to_string_lossy(), code[..start].lines().count()),
            });
            at = end + 1;
        }
    }
    found
}

fn known() -> BTreeMap<&'static str, &'static str> {
    keys(Tongue::English).collect()
}

fn others() -> impl Iterator<Item = Tongue> {
    Tongue::ALL.into_iter().filter(|tongue| *tongue != Tongue::German)
}

#[test]
fn every_language_is_complete() {
    let known = known();
    assert!(known.len() > 400);
    for tongue in others() {
        let table: BTreeMap<_, _> = keys(tongue).collect();
        assert_eq!(known.keys().collect::<Vec<_>>(), table.keys().collect::<Vec<_>>(), "{tongue:?}");
        for (key, text) in table {
            assert!(!text.trim().is_empty(), "{tongue:?} {key}");
            assert_eq!(key.matches("{}").count(), text.matches("{}").count(), "{tongue:?} {key}");
            assert_eq!(key.matches('\n').count(), text.matches('\n').count(), "{tongue:?} {key}");
        }
    }
}

#[test]
fn every_shown_text_is_translated() {
    let known = known();
    let asked = |literal: &Literal| ["say(", "fill(", "input("].iter().any(|call| literal.before.ends_with(call));
    let missing: Vec<_> = SHOWN.into_iter().flat_map(literals).filter(asked).filter(|literal| !known.contains_key(literal.text.as_str())).collect();
    let missing: Vec<_> = missing.iter().map(|literal| format!("{} {}", literal.place, literal.text)).collect();
    assert!(missing.is_empty(), "{}", missing.join("\n"));
}

#[test]
fn no_german_text_slips_through() {
    let known = known();
    let wrapped = |literal: &Literal| CALLS.iter().any(|call| literal.before.ends_with(call));
    let german = |text: &str| known.contains_key(text) || text.contains(['ä', 'ö', 'ü', 'Ä', 'Ö', 'Ü', 'ß', '„']);
    let loose = |literal: &Literal| german(&literal.text) && !wrapped(literal) && !literal.after.starts_with("=>") && !literal.after.starts_with(':');
    let found: Vec<_> = SHOWN.into_iter().flat_map(literals).filter(loose).map(|literal| format!("{} {}", literal.place, literal.text)).collect();
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
fn no_translation_is_left_over() {
    let places = SHOWN.into_iter().skip(4).chain(["crates"]);
    let used: BTreeSet<_> = places.flat_map(literals).map(|literal| nameless(&literal.text)).collect();
    let left: Vec<_> = known().into_keys().filter(|key| !used.contains(*key)).collect();
    assert!(left.is_empty(), "{}", left.join("\n"));
}
