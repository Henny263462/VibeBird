use crate::{Done, load};
use ring::signature::{ED25519, Ed25519KeyPair, UnparsedPublicKey};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct File {
    pub size: u64,
    pub sha256: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Release {
    pub version: String,
    pub files: BTreeMap<String, File>,
    #[serde(skip)]
    pub(crate) place: String,
}

impl Release {
    pub fn describe(version: &str, files: &[&Path]) -> Done<Self> {
        let mut found = BTreeMap::new();
        for path in files {
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            found.insert(name, load::measure(path)?);
        }
        Ok(Self { version: version.into(), files: found, place: String::new() })
    }

    pub fn sign(&self, pair: &Ed25519KeyPair) -> String {
        let body = serde_json::to_string_pretty(self).unwrap_or_default();
        format!("{}\n{body}", hex(pair.sign(body.as_bytes()).as_ref()))
    }

    pub fn is_newer_than(&self, version: &str) -> bool {
        numbers(&self.version) > numbers(version)
    }

    pub fn fetch(&self, name: &str, target: &Path) -> Done {
        let file = self.files.get(name).ok_or(format!("{name} fehlt in Version {}.", self.version))?;
        if load::measure(target).is_ok_and(|there| there == *file) {
            return Ok(());
        }
        load::file(&format!("{}/{name}", self.place), file, target)
    }
}

pub fn read(text: &str, key: &[u8]) -> Done<Release> {
    let (signature, body) = text.split_once('\n').ok_or("Die Liste ist leer.")?;
    let signature = bytes(signature.trim()).ok_or("Die Signatur ist unlesbar.")?;
    UnparsedPublicKey::new(&ED25519, key).verify(body.as_bytes(), &signature).map_err(|_| "Die Signatur passt nicht.")?;
    let release: Release = serde_json::from_str(body).map_err(|error| format!("Liste: {error}"))?;
    if numbers(&release.version).is_none() {
        return Err(format!("Unbekannte Version {}", release.version));
    }
    Ok(release)
}

pub fn numbers(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.trim().split('.').map(|part| part.parse().ok());
    let found = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(found)
}

pub fn hex(data: &[u8]) -> String {
    data.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn bytes(text: &str) -> Option<Vec<u8>> {
    if !text.is_ascii() || text.len() % 2 != 0 {
        return None;
    }
    (0..text.len()).step_by(2).map(|at| u8::from_str_radix(&text[at..at + 2], 16).ok()).collect()
}

#[cfg(test)]
mod tests {
    use super::numbers;

    #[test]
    fn versions_compare_by_number() {
        assert!(numbers("0.86.10") > numbers("0.86.9"));
        assert!(numbers("1.0.0") > numbers("0.99.9"));
        for wrong in ["", "0.86", "0.86.1-rc1", "0.86.1.2", "../../x"] {
            assert_eq!(numbers(wrong), None, "{wrong}");
        }
    }
}
