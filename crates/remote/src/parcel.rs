use crate::{Error, Result};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

const LONGEST: usize = 16 * 1024 * 1024;
const FORBIDDEN: [char; 9] = ['<', '>', ':', '"', '/', '\\', '|', '?', '*'];
const DEVICES: [&str; 6] = ["con", "prn", "aux", "nul", "com", "lpt"];

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Piece {
    pub path: String,
    pub folder: bool,
    pub size: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Parcel {
    pub id: String,
    pub text: Option<String>,
    pub pieces: Vec<Piece>,
}

impl Parcel {
    pub fn size(&self) -> u64 {
        self.pieces.iter().map(|piece| piece.size).sum()
    }

    pub fn names(&self) -> Vec<String> {
        self.pieces.iter().filter(|piece| !piece.path.contains('/')).map(|piece| piece.path.clone()).collect()
    }
}

#[derive(Debug, Clone, Default)]
pub struct Packed {
    pub parcel: Parcel,
    pub(crate) files: Vec<PathBuf>,
}

impl Packed {
    pub fn text(text: String) -> Self {
        Self { parcel: Parcel { text: Some(text), ..Default::default() }, files: Vec::new() }
    }

    pub fn files(paths: &[PathBuf]) -> Result<Self> {
        let (mut packed, mut used) = (Self::default(), HashSet::new());
        for path in paths {
            let own = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy();
            let own = clean(&own).unwrap_or_else(|| "Datei".into());
            let name = (1..).map(|number| numbered(&own, number)).find(|name| used.insert(name.to_lowercase())).unwrap_or(own);
            packed.add(path, name).map_err(|error| unreadable(path, &error))?;
        }
        Ok(packed)
    }

    fn add(&mut self, path: &Path, name: String) -> io::Result<()> {
        let about = std::fs::metadata(path)?;
        if !about.is_dir() {
            self.parcel.pieces.push(Piece { path: name, folder: false, size: about.len() });
            self.files.push(path.into());
            return Ok(());
        }
        self.parcel.pieces.push(Piece { path: name.clone(), folder: true, size: 0 });
        for item in std::fs::read_dir(path)? {
            let item = item?;
            if !item.file_type()?.is_symlink() {
                self.add(&item.path(), format!("{name}/{}", item.file_name().to_string_lossy()))?;
            }
        }
        Ok(())
    }
}

pub(crate) fn unreadable(path: &Path, error: &io::Error) -> Error {
    let name = path.file_name().unwrap_or(path.as_os_str()).to_string_lossy();
    io::Error::other(format!("„{name}“ lässt sich nicht lesen: {error}")).into()
}

pub(crate) fn numbered(name: &str, number: usize) -> String {
    let (stem, end) = match name.rfind('.') {
        Some(at) if at > 0 => name.split_at(at),
        _ => (name, ""),
    };
    if number < 2 { name.into() } else { format!("{stem} ({number}){end}") }
}

pub(crate) fn clean(name: &str) -> Option<String> {
    let plain: String = name.chars().map(|letter| if letter.is_control() || FORBIDDEN.contains(&letter) { '_' } else { letter }).collect();
    let plain = plain.trim_end_matches(['.', ' ']).trim_start();
    if plain.is_empty() {
        return None;
    }
    let stem = plain.split('.').next().unwrap_or_default().trim_end().to_lowercase();
    let device = DEVICES.contains(&stem.trim_end_matches(|letter: char| letter.is_ascii_digit())) && stem.len() < 5;
    Some(if device { format!("_{plain}") } else { plain.into() })
}

pub(crate) fn clean_path(path: &str) -> Option<PathBuf> {
    path.split('/').map(clean).collect()
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub(crate) struct Answer {
    pub problem: Option<String>,
}

impl Answer {
    pub fn of(result: &Result<()>) -> Self {
        Self { problem: result.as_ref().err().map(ToString::to_string) }
    }

    pub fn read(self) -> Result<()> {
        self.problem.map_or(Ok(()), |problem| Err(io::Error::other(problem).into()))
    }
}

pub(crate) async fn tell(to: &mut (impl AsyncWrite + Unpin), word: &impl Serialize) -> Result<()> {
    let body = serde_json::to_vec(word).map_err(io::Error::other)?;
    to.write_all(&(body.len() as u32).to_le_bytes()).await?;
    to.write_all(&body).await?;
    to.flush().await?;
    Ok(())
}

pub(crate) async fn hear<T: DeserializeOwned>(from: &mut (impl AsyncRead + Unpin)) -> Result<T> {
    let length = from.read_u32_le().await? as usize;
    if length > LONGEST {
        return Err(io::Error::other("Die Nachricht ist zu lang.").into());
    }
    let mut body = vec![0; length];
    from.read_exact(&mut body).await?;
    serde_json::from_slice(&body).map_err(|_| Error::Old)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_cannot_leave_the_folder() {
        assert_eq!(clean_path("Urlaub/a:b?.jpg"), Some(PathBuf::from("Urlaub").join("a_b_.jpg")));
        assert_eq!(clean("..\\..\\boot.ini").as_deref(), Some(".._.._boot.ini"));
        for wrong in ["..", ".", "", "a//b", "../x", "/etc/passwd", "a/../b", " "] {
            assert_eq!(clean_path(wrong), None, "{wrong}");
        }
        assert_eq!(clean("NUL.txt").as_deref(), Some("_NUL.txt"));
        assert_eq!(clean("com1").as_deref(), Some("_com1"));
        assert_eq!(clean("console.log").as_deref(), Some("console.log"));
        assert_eq!(clean("Ende. ").as_deref(), Some("Ende"));
    }

    #[test]
    fn numbers_go_before_the_ending() {
        assert_eq!(numbered("Foto.jpg", 1), "Foto.jpg");
        assert_eq!(numbered("Foto.jpg", 2), "Foto (2).jpg");
        assert_eq!(numbered(".env", 3), ".env (3)");
        assert_eq!(numbered("Ordner", 2), "Ordner (2)");
    }
}
