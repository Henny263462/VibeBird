use vibebird_screen::view::Event;
use vibebird_screen::words::{self, Codec, Mode};
use vibebird_speech::heard;

#[derive(Debug, Clone, PartialEq, thiserror::Error, uniffi::Error)]
pub enum Trouble {
    #[error("Benutzer oder Passwort fehlt.")]
    Access { wrong: bool },
    #[error("Das Gerät hat eine andere Kennung als beim letzten Mal.")]
    Changed { found: String },
    #[error("{reason}")]
    Failed { reason: String },
}

impl Trouble {
    pub fn new(reason: impl ToString) -> Self {
        Self::Failed { reason: heard(&reason.to_string()) }
    }
}

impl From<vibebird_remote::Error> for Trouble {
    fn from(error: vibebird_remote::Error) -> Self {
        Self::new(error)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, uniffi::Enum)]
pub enum Kind {
    Desktop,
    Server,
    Plain,
    Silent,
}

impl From<vibebird_remote::Kind> for Kind {
    fn from(kind: vibebird_remote::Kind) -> Self {
        match kind {
            vibebird_remote::Kind::Desktop => Self::Desktop,
            vibebird_remote::Kind::Server => Self::Server,
            vibebird_remote::Kind::Plain => Self::Plain,
            vibebird_remote::Kind::Silent => Self::Silent,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct Wish {
    pub gaming: bool,
    pub frames: u16,
    pub megabits: u16,
    pub percent: u8,
    pub sound: bool,
    pub clipboard: bool,
}

impl From<Wish> for words::Wish {
    fn from(wish: Wish) -> Self {
        let Wish { gaming, frames, megabits, percent, sound, clipboard } = wish;
        Self { mode: if gaming { Mode::Game } else { Mode::Work }, frames, megabits, percent, sound, clipboard }
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Monitor {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub main: bool,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Arrow {
    pub width: u32,
    pub height: u32,
    pub hot_x: u32,
    pub hot_y: u32,
    pub pixels: Vec<u8>,
}

impl From<words::Shape> for Arrow {
    fn from(shape: words::Shape) -> Self {
        let words::Shape { width, height, hot_x, hot_y, pixels } = shape;
        Self { width, height, hot_x, hot_y, pixels }
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum News {
    Monitors { all: Vec<Monitor> },
    Picture { codec: String, width: u32, height: u32, monitor: u32, encoder: String },
    Trouble { reason: Option<String> },
    Stats { frames: f32, megabits: f32, delay: f32, loss: f32 },
    Closed { reason: Option<String> },
}

impl News {
    pub fn from(event: Event) -> Option<Self> {
        Some(match event {
            Event::Monitors(all) => Self::Monitors {
                all: all.into_iter().map(|about| Monitor { name: heard(&about.name), width: about.width, height: about.height, main: about.main }).collect(),
            },
            Event::Picture { codec, width, height, monitor, encoder } => {
                let codec = if codec == Codec::Hevc { "HEVC" } else { "H.264" }.into();
                Self::Picture { codec, width, height, monitor, encoder }
            }
            Event::Trouble(reason) => Self::Trouble { reason: reason.map(|text| heard(&text)) },
            Event::Stats(stats) => Self::Stats { frames: stats.frames, megabits: stats.megabits, delay: stats.delay(), loss: stats.loss },
            Event::Closed(reason) => Self::Closed { reason: reason.map(|text| heard(&text)) },
            Event::Edge(_) | Event::Full => return None,
        })
    }
}
