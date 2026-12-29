use crate::door::Door;
use crate::files::Load;
use crate::words::Trouble;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::runtime::Handle;
use tokio::sync::{Mutex, MutexGuard};
use vibebird_remote::{Mailbox, Packed, Parcel, Progress};

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Letter {
    pub id: String,
    pub text: Option<String>,
    pub names: Vec<String>,
    pub size: u64,
}

impl From<&Parcel> for Letter {
    fn from(parcel: &Parcel) -> Self {
        Self { id: parcel.id.clone(), text: parcel.text.clone(), names: parcel.names(), size: parcel.size() }
    }
}

#[derive(uniffi::Object)]
pub struct Post {
    mailbox: Option<Mutex<Mailbox>>,
    runtime: Handle,
}

impl Post {
    async fn mailbox(&self) -> MutexGuard<'_, Mailbox> {
        self.mailbox.as_ref().expect("Mailbox").lock().await
    }
}

impl Drop for Post {
    fn drop(&mut self) {
        let _inside = self.runtime.enter();
        self.mailbox = None;
    }
}

#[uniffi::export(async_runtime = "tokio")]
impl Post {
    pub async fn letters(&self) -> Vec<Letter> {
        self.mailbox().await.waiting.iter().map(Letter::from).collect()
    }

    pub async fn take(&self, id: String, folder: String, load: Arc<Load>) -> Result<Vec<String>, Trouble> {
        let landed = self.mailbox().await.take(&id, Path::new(&folder), &load.0).await?;
        Ok(landed.into_iter().map(|path| path.to_string_lossy().into_owned()).collect())
    }

    pub async fn done(&self, id: String) -> Result<(), Trouble> {
        Ok(self.mailbox().await.done(&id).await?)
    }
}

#[uniffi::export(async_runtime = "tokio")]
impl Door {
    pub async fn give_files(&self, paths: Vec<String>, load: Arc<Load>) -> Result<(), Trouble> {
        let paths: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
        let packed = tokio::task::spawn_blocking(move || Packed::files(&paths)).await.map_err(Trouble::new)??;
        Ok(self.session.give(&packed, &load.0).await?)
    }

    pub async fn give_text(&self, text: String) -> Result<(), Trouble> {
        Ok(self.session.give(&Packed::text(text), &Progress::default()).await?)
    }

    pub async fn post(&self) -> Result<Arc<Post>, Trouble> {
        let mailbox = Some(Mutex::new(self.session.mailbox().await?));
        Ok(Arc::new(Post { mailbox, runtime: Handle::current() }))
    }
}
