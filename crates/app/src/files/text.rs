use vibebird_speech::{fill, number, say};
use std::time::Duration;

pub fn bytes(size: u64) -> String {
    let units = ["B", "KB", "MB", "GB", "TB"];
    let (mut value, mut unit) = (size as f64, 0);
    while value >= 1000. && unit + 1 < units.len() {
        value /= 1024.;
        unit += 1;
    }
    let digits = if unit > 1 && value < 100. { 1 } else { 0 };
    format!("{} {}", number(value, digits), units[unit])
}

pub fn rest(left: Duration) -> String {
    match left.as_secs() {
        0..60 => fill("noch {} s", &[&left.as_secs().max(1)]),
        60..3600 => fill("noch {} min", &[&left.as_secs().div_ceil(60)]),
        seconds => fill("noch {} h {} min", &[&(seconds / 3600), &(seconds % 3600 / 60)]),
    }
}

pub fn path(folder: &str) -> String {
    let mut letters = folder.chars();
    let windows = letters.next() == Some('/') && letters.next().is_some_and(|letter| letter.is_ascii_alphabetic()) && letters.next() == Some(':');
    match folder {
        "" => say("Laufwerke").into(),
        _ if windows => folder[1..].replace('/', "\\"),
        _ => folder.into(),
    }
}

pub fn crumbs(folder: &str, here: bool) -> Vec<(String, String)> {
    let whole = path(folder);
    let windows = here || whole.as_bytes().get(1) == Some(&b':') || folder.is_empty();
    let mut crumbs = vec![if windows { (say("Laufwerke").to_string(), if here { String::new() } else { "/".into() }) } else { ("/".into(), "/".into()) }];
    if folder.is_empty() || folder == "/" {
        return crumbs;
    }
    let mut so_far = String::new();
    for part in whole.split(['/', '\\']).filter(|part| !part.is_empty()) {
        so_far += match (here, so_far.is_empty(), so_far.ends_with('\\')) {
            (true, true, _) | (true, _, true) => "",
            (true, ..) => "\\",
            _ => "/",
        };
        so_far += part;
        if here && so_far.len() == 2 {
            so_far.push('\\');
        }
        crumbs.push((part.to_string(), so_far.clone()));
    }
    crumbs
}

pub fn last(folder: &str) -> String {
    let whole = path(folder);
    whole.trim_end_matches(['/', '\\']).rsplit(['/', '\\']).next().filter(|name| !name.is_empty()).unwrap_or(&whole).to_string()
}

pub fn typed(path: &str, here: bool) -> String {
    let path = path.trim();
    let drive = path.as_bytes().first().is_some_and(u8::is_ascii_alphabetic) && path.as_bytes().get(1) == Some(&b':');
    match (here, drive) {
        (true, true) if path.len() == 2 => format!("{path}\\"),
        (false, true) => format!("/{}", path.replace('\\', "/")),
        _ => path.to_string(),
    }
}

pub fn is_valid(name: &str) -> bool {
    !name.is_empty() && name != "." && name != ".." && !name.contains(['/', '\\'])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_and_paths_read_well() {
        assert_eq!(bytes(214 * 1024), "214 KB");
        assert_eq!(bytes(1_932_735_283), "1,8 GB");
        assert_eq!(bytes(0), "0 B");
        assert_eq!(rest(Duration::from_secs(14)), "noch 14 s");
        assert_eq!(rest(Duration::from_secs(61)), "noch 2 min");
        assert_eq!(path("/C:/Users"), "C:\\Users");
        assert_eq!(path("/srv"), "/srv");
        assert_eq!(last("/srv/backups"), "backups");
        assert_eq!(last("/"), "/");
        assert_eq!(typed("C:\\Users", false), "/C:/Users");
        assert_eq!(typed("C:\\Users", true), "C:\\Users");
        assert_eq!(typed(" D: ", true), "D:\\");
        assert_eq!(typed("/srv", false), "/srv");
        let paths = |folder, here| crumbs(folder, here).into_iter().map(|(_, path)| path).collect::<Vec<_>>();
        assert_eq!(paths("C:\\Users\\a", true), ["", "C:\\", "C:\\Users", "C:\\Users\\a"]);
        assert_eq!(paths("", true), [""]);
        assert_eq!(paths("/C:/Users", false), ["/", "/C:", "/C:/Users"]);
        assert_eq!(paths("/srv/b", false), ["/", "/srv", "/srv/b"]);
        assert_eq!(crumbs("/srv/b", false)[2].0, "b");
        assert!(is_valid("neu.txt") && !is_valid("..") && !is_valid("a/b"));
    }
}
