use crate::{Result, Session};
use russh_sftp::client::SftpSession;
use std::cmp::Ordering;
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
                    entries.push(Entry {
                        name: item.file_name().to_string_lossy().into_owned(),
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
                    entries.push(Entry {
                        name,
                        folder: about.file_type().is_dir(),
                        size: about.len(),
                        changed: about.modified().ok(),
                    });
                }
            }
        }
        entries.sort_by(order);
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

    pub async fn exists(&self, path: &str) -> bool {
        match self {
            Self::Here => fs::try_exists(path).await.unwrap_or(false),
            Self::There(sftp) => sftp.try_exists(path).await.unwrap_or(false),
        }
    }
}

fn order(left: &Entry, right: &Entry) -> Ordering {
    let hidden = |entry: &Entry| entry.name.starts_with('.');
    right.folder.cmp(&left.folder).then_with(|| hidden(left).cmp(&hidden(right))).then_with(|| left.name.to_lowercase().cmp(&right.name.to_lowercase()))
}

fn drives() -> Vec<Entry> {
    (b'A'..=b'Z')
        .map(|letter| format!("{}:\\", letter as char))
        .filter(|drive| Path::new(drive).is_dir())
        .map(|name| Entry { name, folder: true, size: 0, changed: None })
        .collect()
}
