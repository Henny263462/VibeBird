use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

const RECENT: usize = 12;

#[derive(Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub enum Look {
    #[default]
    System,
    Dark,
    Light,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Known {
    pub user: String,
    pub identity: String,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    pub server: String,
    pub signed_in: bool,
    pub look: Look,
    pub reachable: bool,
    pub known: BTreeMap<String, Known>,
    pub recent: Vec<String>,
}

pub fn folder() -> PathBuf {
    match std::env::var_os("VIBEBIRD_HOME") {
        Some(folder) => folder.into(),
        None => dirs::data_local_dir().unwrap_or_default().join("VibeBird"),
    }
}

impl Saved {
    pub fn load() -> Self {
        let text = std::fs::read(folder().join("settings.json")).unwrap_or_default();
        serde_json::from_slice(&text).unwrap_or_default()
    }

    pub fn store(&self) {
        let folder = folder();
        let partial = folder.join("settings.json.new");
        let Ok(text) = serde_json::to_vec_pretty(self) else { return };
        if std::fs::create_dir_all(&folder).and_then(|()| std::fs::write(&partial, text)).is_ok() {
            let _ = std::fs::rename(partial, folder.join("settings.json"));
        }
    }

    pub fn used(&mut self, address: &str) {
        self.recent.retain(|other| other != address);
        self.recent.insert(0, address.to_string());
        self.recent.truncate(RECENT);
    }
}
