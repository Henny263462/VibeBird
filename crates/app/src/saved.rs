use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;
use vibebird_screen::words::Wish;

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

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Met {
    pub system: String,
    pub version: String,
    pub last: u64,
    pub lans: Vec<vibebird_remote::Lan>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pen {
    pub palette: usize,
    pub size: f32,
    pub airy: bool,
    pub bar: bool,
}

impl Default for Pen {
    fn default() -> Self {
        Self { palette: 0, size: 13.5, airy: true, bar: false }
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct View {
    pub wish: Wish,
    pub grab: bool,
    pub stats: bool,
    #[serde(skip)]
    pub watch: bool,
}

impl Default for View {
    fn default() -> Self {
        Self { wish: Wish::default(), grab: true, stats: true, watch: false }
    }
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Saved {
    pub views: BTreeMap<String, View>,
    pub look: Look,
    pub reachable: bool,
    pub drop_on_quit: bool,
    pub manual_updates: bool,
    pub known: BTreeMap<String, Known>,
    pub recent: Vec<String>,
    pub legacy: bool,
    pub met: BTreeMap<String, Met>,
    pub pen: Pen,
    pub hidden_files: bool,
    pub language: String,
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
