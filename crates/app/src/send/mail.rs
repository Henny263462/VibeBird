use super::Things;
use crate::saved::folder;
use serde::{Deserialize, Serialize};
use std::net::IpAddr;
use std::path::PathBuf;
use std::sync::Mutex;
use tokio::sync::mpsc::UnboundedSender;
use vibebird_remote::{Came, Mail, Packed};

pub enum News {
    Came(IpAddr, Came),
    Taken(String),
    Lost(String, String),
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Letter {
    pub id: String,
    pub to: String,
    pub things: Things,
}

pub struct Letters {
    waiting: Mutex<Vec<Letter>>,
    tell: UnboundedSender<News>,
}

fn place() -> PathBuf {
    folder().join("post.json")
}

impl Letters {
    pub fn load(tell: UnboundedSender<News>) -> Self {
        let waiting = std::fs::read(place()).ok().and_then(|text| serde_json::from_slice(&text).ok()).unwrap_or_default();
        Self { waiting: Mutex::new(waiting), tell }
    }

    pub fn all(&self) -> Vec<Letter> {
        self.waiting.lock().unwrap().clone()
    }

    fn change(&self, edit: impl FnOnce(&mut Vec<Letter>)) {
        let mut waiting = self.waiting.lock().unwrap();
        edit(&mut waiting);
        let _ = std::fs::create_dir_all(folder());
        let _ = std::fs::write(place(), serde_json::to_vec(&*waiting).unwrap_or_default());
    }

    pub fn add(&self, letter: Letter) {
        self.change(|waiting| waiting.push(letter));
    }

    pub fn drop_letter(&self, id: &str) {
        self.change(|waiting| waiting.retain(|letter| letter.id != id));
    }
}

impl Mail for Letters {
    fn folder(&self) -> Option<PathBuf> {
        #[cfg(feature = "demo")]
        return Some(folder().join("Geladen"));
        #[cfg(not(feature = "demo"))]
        dirs::download_dir().or_else(dirs::home_dir)
    }

    fn takes_text(&self) -> bool {
        true
    }

    fn came(&self, from: IpAddr, what: Came) {
        let _ = self.tell.send(News::Came(from, what));
    }

    fn waiting(&self, to: IpAddr) -> Vec<Packed> {
        let to = to.to_string();
        let (mut ready, mut lost) = (Vec::new(), Vec::new());
        for letter in self.all().into_iter().filter(|letter| letter.to == to) {
            match letter.things.pack() {
                Ok(mut packed) => {
                    packed.parcel.id = letter.id;
                    ready.push(packed);
                }
                Err(error) => lost.push((letter.id, error.to_string())),
            }
        }
        for (id, reason) in lost {
            self.drop_letter(&id);
            let _ = self.tell.send(News::Lost(id, reason));
        }
        ready
    }

    fn taken(&self, _: IpAddr, id: &str) {
        self.drop_letter(id);
        let _ = self.tell.send(News::Taken(id.into()));
    }
}
