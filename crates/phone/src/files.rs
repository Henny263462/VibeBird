use crate::words::Trouble;
use std::sync::Arc;
use std::sync::atomic::Ordering::Relaxed;
use std::time::UNIX_EPOCH;
use vibebird_remote::{Place, Progress, copy};
use vibebird_speech::heard;

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Item {
    pub name: String,
    pub path: String,
    pub folder: bool,
    pub size: u64,
    pub changed: Option<f64>,
    pub hidden: bool,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Spot {
    pub name: String,
    pub path: String,
}

#[derive(Default, uniffi::Object)]
pub struct Load(pub(crate) Progress);

#[uniffi::export]
impl Load {
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        Arc::default()
    }

    pub fn total(&self) -> u64 {
        self.0.total.load(Relaxed)
    }

    pub fn done(&self) -> u64 {
        self.0.done.load(Relaxed)
    }

    pub fn cancel(&self) {
        self.0.cancelled.store(true, Relaxed);
    }
}

#[derive(uniffi::Object)]
pub struct Files(Place);

impl Files {
    pub(crate) fn new(place: Place) -> Self {
        Self(place)
    }
}

#[uniffi::export(async_runtime = "tokio")]
impl Files {
    pub async fn start(&self) -> Result<String, Trouble> {
        Ok(self.0.start().await?)
    }

    pub async fn list(&self, folder: String) -> Result<Vec<Item>, Trouble> {
        let entries = self.0.list(&folder).await?;
        let item = |entry: vibebird_remote::Entry| Item {
            path: self.0.join(&folder, &entry.name),
            changed: entry.changed.and_then(|time| time.duration_since(UNIX_EPOCH).ok()).map(|passed| passed.as_secs_f64()),
            name: entry.name,
            folder: entry.folder,
            size: entry.size,
            hidden: entry.hidden,
        };
        Ok(entries.into_iter().map(item).collect())
    }

    pub async fn spots(&self) -> Vec<Spot> {
        self.0.spots().await.into_iter().map(|(name, path)| Spot { name: heard(&name), path }).collect()
    }

    pub fn join(&self, folder: String, name: String) -> String {
        self.0.join(&folder, &name)
    }

    pub fn parent(&self, folder: String) -> Option<String> {
        self.0.parent(&folder)
    }

    pub async fn exists(&self, path: String) -> bool {
        self.0.exists(&path).await
    }

    pub async fn make_folder(&self, path: String) -> Result<(), Trouble> {
        Ok(self.0.make_folder(&path).await?)
    }

    pub async fn rename(&self, from: String, to: String) -> Result<(), Trouble> {
        Ok(self.0.rename(&from, &to).await?)
    }

    pub async fn remove(&self, path: String, folder: bool) -> Result<(), Trouble> {
        Ok(self.0.drop_entry(&path, folder).await?)
    }

    pub async fn download(&self, path: String, local: String, load: Arc<Load>) -> Result<(), Trouble> {
        Ok(copy(&self.0, &path, &Place::Here, &local, &load.0).await?)
    }

    pub async fn upload(&self, local: String, path: String, load: Arc<Load>) -> Result<(), Trouble> {
        Ok(copy(&Place::Here, &local, &self.0, &path, &load.0).await?)
    }
}
