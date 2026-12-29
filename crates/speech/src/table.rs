use crate::Tongue;
use std::collections::HashMap;
use std::sync::OnceLock;

type Table = HashMap<&'static str, &'static str>;

macro_rules! texts {
    ($code:literal) => {
        [
            include_str!(concat!("../texts/", $code, "/main.txt")),
            include_str!(concat!("../texts/", $code, "/settings.txt")),
            include_str!(concat!("../texts/", $code, "/phone.txt")),
            include_str!(concat!("../texts/", $code, "/system.txt")),
            include_str!(concat!("../texts/", $code, "/post.txt")),
        ]
    };
}

fn texts(tongue: Tongue) -> [&'static str; 5] {
    match tongue {
        Tongue::German => [""; 5],
        Tongue::English => texts!("en"),
        Tongue::French => texts!("fr"),
        Tongue::Spanish => texts!("es"),
        Tongue::Italian => texts!("it"),
        Tongue::Polish => texts!("pl"),
        Tongue::Turkish => texts!("tr"),
    }
}

fn plain(text: &'static str) -> &'static str {
    if text.contains("\\n") { text.replace("\\n", "\n").leak() } else { text }
}

fn table(tongue: Tongue) -> &'static Table {
    static TABLES: [OnceLock<Table>; Tongue::ALL.len()] = [const { OnceLock::new() }; Tongue::ALL.len()];
    TABLES[tongue as usize].get_or_init(|| {
        let lines = texts(tongue).into_iter().flat_map(str::lines);
        lines.filter_map(|line| line.split_once(" = ")).map(|(key, text)| (plain(key), plain(text))).collect()
    })
}

pub fn keys(tongue: Tongue) -> impl Iterator<Item = (&'static str, &'static str)> {
    table(tongue).iter().map(|(key, text)| (*key, *text))
}

pub fn find(tongue: Tongue, text: &str) -> Option<&'static str> {
    table(tongue).get(text).copied()
}

pub fn pattern(tongue: Tongue, text: &str) -> Option<(&'static str, Vec<&str>)> {
    let solid = |key: &str| key.chars().filter(|letter| letter.is_alphabetic()).count();
    let fitting = table(tongue).keys().filter(|key| key.contains("{}") && solid(key) >= 8);
    fitting.filter_map(|key| Some((*key, parts(key, text)?))).max_by_key(|(key, _)| solid(key))
}

fn parts<'a>(key: &str, text: &'a str) -> Option<Vec<&'a str>> {
    let mut pieces = key.split("{}");
    let mut rest = text.strip_prefix(pieces.next()?)?;
    let pieces: Vec<&str> = pieces.collect();
    let (last, middle) = pieces.split_last()?;
    let mut found = Vec::new();
    for piece in middle {
        let (part, after) = rest.split_once(piece)?;
        found.push(part);
        rest = after;
    }
    found.push(rest.strip_suffix(last)?);
    Some(found)
}
