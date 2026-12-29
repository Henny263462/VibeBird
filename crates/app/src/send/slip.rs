use crate::saved::folder;
use std::path::PathBuf;

pub const SEND: &str = "--send";

fn place() -> PathBuf {
    folder().join("Auftrag")
}

pub fn leave(paths: &[String]) {
    let paths: Vec<PathBuf> = paths.iter().filter_map(|path| std::path::absolute(path).ok()).collect();
    let _ = std::fs::create_dir_all(place());
    let name = place().join(std::process::id().to_string());
    if std::fs::write(name.with_extension("new"), serde_json::to_vec(&paths).unwrap_or_default()).is_ok() {
        let _ = std::fs::rename(name.with_extension("new"), name.with_extension("json"));
    }
}

pub fn collect() -> Vec<PathBuf> {
    let mut slips: Vec<_> = std::fs::read_dir(place())
        .into_iter()
        .flatten()
        .flatten()
        .map(|item| item.path())
        .filter(|path| path.extension().is_some_and(|end| end == "json"))
        .collect();
    slips.sort();
    let read = |slip: PathBuf| {
        let paths: Vec<PathBuf> = std::fs::read(&slip).ok().and_then(|text| serde_json::from_slice(&text).ok()).unwrap_or_default();
        let _ = std::fs::remove_file(slip);
        paths
    };
    slips.into_iter().flat_map(read).filter(|path| path.exists()).collect()
}
