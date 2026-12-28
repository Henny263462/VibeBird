use crate::{Result, Session};
use russh_sftp::client::SftpSession;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;
use tokio::fs;

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub name: String,
    pub folder: bool,
    pub size: u64,
    pub changed: Option<SystemTime>,
    pub hidden: bool,
}

#[derive(Clone)]
pub enum Place {
    Here,
    There(Arc<SftpSession>),
}

impl Place {
    pub async fn remote(session: &Session) -> Result<Self> {
        let channel = session.channel().await?;
        channel.request_subsystem(true, "sftp").await?;
        Ok(Self::There(Arc::new(SftpSession::new(channel.into_stream()).await?)))
    }

    pub fn is_here(&self) -> bool {
        matches!(self, Self::Here)
    }

    pub async fn start(&self) -> Result<String> {
        match self {
            Self::Here => {
                let folder = dirs::download_dir().or_else(dirs::home_dir).unwrap_or_else(|| PathBuf::from("C:\\"));
                Ok(folder.to_string_lossy().into_owned())
            }
            Self::There(sftp) => Ok(sftp.canonicalize(".").await?.to_string_lossy().into_owned()),
        }
    }

    pub async fn list(&self, folder: &str) -> Result<Vec<Entry>> {
        let mut entries = Vec::new();
        match self {
            Self::Here if folder.is_empty() => return Ok(drives()),
            Self::Here => {
                let mut reading = fs::read_dir(folder).await?;
                while let Some(item) = reading.next_entry().await? {
                    let Ok(about) = fs::metadata(item.path()).await else { continue };
                    let name = item.file_name().to_string_lossy().into_owned();
                    entries.push(Entry {
                        hidden: is_hidden(&name) || is_marked(&item).await,
                        name,
                        folder: about.is_dir(),
                        size: about.len(),
                        changed: about.modified().ok(),
                    });
                }
            }
            Self::There(sftp) => {
                for item in sftp.read_dir(folder).await? {
                    let name = item.file_name().to_string_lossy().into_owned();
                    if name.contains(['/', '\\']) {
                        continue;
                    }
                    let mut about = item.metadata();
                    if about.file_type().is_symlink()
                        && let Ok(target) = sftp.metadata(self.join(folder, &name)).await
                    {
                        about = target;
                    }
                    let hidden = is_hidden(&name);
                    entries.push(Entry { name, folder: about.file_type().is_dir(), size: about.len(), changed: about.modified().ok(), hidden });
                }
            }
        }
        entries.sort_by(|left, right| right.folder.cmp(&left.folder).then_with(|| left.name.cmp(&right.name)));
        Ok(entries)
    }

    pub fn join(&self, folder: &str, name: &str) -> String {
        match self {
            Self::Here if folder.is_empty() => name.to_string(),
            Self::Here => Path::new(folder).join(name).to_string_lossy().into_owned(),
            Self::There(_) if folder.ends_with('/') => format!("{folder}{name}"),
            Self::There(_) => format!("{folder}/{name}"),
        }
    }

    pub fn parent(&self, folder: &str) -> Option<String> {
        match self {
            Self::Here if folder.is_empty() => None,
            Self::Here => Some(Path::new(folder).parent().map(|parent| parent.to_string_lossy().into_owned()).unwrap_or_default()),
            Self::There(_) => {
                let (parent, _) = folder.trim_end_matches('/').rsplit_once('/')?;
                Some(if parent.is_empty() { "/".into() } else { parent.into() })
            }
        }
    }

    pub async fn make_folder(&self, path: &str) -> Result<()> {
        match self {
            Self::Here => fs::create_dir(path).await?,
            Self::There(sftp) => sftp.create_dir(path).await?,
        }
        Ok(())
    }

    pub async fn rename(&self, from: &str, to: &str) -> Result<()> {
        if from.to_lowercase() != to.to_lowercase() && self.exists(to).await {
            return Err(std::io::Error::other("Den Namen gibt es dort schon.").into());
        }
        match self {
            Self::Here => fs::rename(from, to).await?,
            Self::There(sftp) => sftp.rename(from, to).await?,
        }
        Ok(())
    }

    pub async fn drop_entry(&self, path: &str, folder: bool) -> Result<()> {
        match self {
            Self::Here => return Err(std::io::Error::other("Dafür gibt es den Papierkorb.").into()),
            Self::There(sftp) if folder => sftp.remove_dir(path).await?,
            Self::There(sftp) => sftp.remove_file(path).await?,
        }
        Ok(())
    }

    pub async fn spots(&self) -> Vec<(String, String)> {
        let known = [("Desktop", "Desktop"), ("Documents", "Dokumente"), ("Downloads", "Downloads"), ("Pictures", "Bilder"), ("Videos", "Videos")];
        match self {
            Self::Here => {
                let folders =
                    [dirs::home_dir(), dirs::desktop_dir(), dirs::document_dir(), dirs::download_dir(), dirs::picture_dir(), dirs::video_dir()];
                let labels = std::iter::once("Benutzer").chain(known.map(|(_, label)| label));
                let found = labels.zip(folders).filter_map(|(label, folder)| Some((label.to_string(), folder?.to_string_lossy().into_owned())));
                found.chain(drives().into_iter().map(|drive| (drive.name.trim_end_matches('\\').to_string(), drive.name))).collect()
            }
            Self::There(_) => {
                let Ok(home) = self.start().await else { return Vec::new() };
                let inside = self.list(&home).await.unwrap_or_default();
                let has = |name: &str| inside.iter().any(|entry| entry.folder && entry.name == name);
                let mut spots = vec![("Benutzer".to_string(), home.clone())];
                spots.extend(known.into_iter().filter(|(name, _)| has(name)).map(|(name, label)| (label.to_string(), self.join(&home, name))));
                let whole = self.list("/").await.unwrap_or_default();
                match home.as_bytes().get(2) {
                    Some(b':') => spots.extend(whole.into_iter().map(|drive| (drive.name.clone(), format!("/{}", drive.name)))),
                    _ => spots.push(("Ganzer Server".into(), "/".into())),
                }
                spots
            }
        }
    }

    pub async fn exists(&self, path: &str) -> bool {
        match self {
            Self::Here => fs::try_exists(path).await.unwrap_or(false),
            Self::There(sftp) => sftp.try_exists(path).await.unwrap_or(false),
        }
    }
}

fn is_hidden(name: &str) -> bool {
    name.starts_with(['.', '$']) || name.eq_ignore_ascii_case("desktop.ini")
}

#[cfg(windows)]
async fn is_marked(item: &fs::DirEntry) -> bool {
    use std::os::windows::fs::MetadataExt;
    item.metadata().await.is_ok_and(|about| about.file_attributes() & 2 != 0)
}

#[cfg(not(windows))]
async fn is_marked(_: &fs::DirEntry) -> bool {
    false
}

fn drives() -> Vec<Entry> {
    (b'A'..=b'Z')
        .map(|letter| format!("{}:\\", letter as char))
        .filter(|drive| Path::new(drive).is_dir())
        .map(|name| Entry { name, folder: true, size: 0, changed: None, hidden: false })
        .collect()
}
