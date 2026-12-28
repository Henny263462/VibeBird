use anyhow::{Result, ensure};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

const LONGEST: usize = 32 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Codec {
    H264,
    Hevc,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Mode {
    #[default]
    Work,
    Game,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Wish {
    pub mode: Mode,
    pub frames: u16,
    pub megabits: u16,
    pub percent: u8,
    pub sound: bool,
    pub clipboard: bool,
}

impl Default for Wish {
    fn default() -> Self {
        Self { mode: Mode::Work, frames: 60, megabits: 0, percent: 100, sound: true, clipboard: true }
    }
}

impl Wish {
    pub fn most_kilobits(&self) -> u32 {
        match (self.megabits, self.mode) {
            (0, Mode::Work) => 40_000,
            (0, Mode::Game) => 80_000,
            (megabits, _) => u32::from(megabits) * 1000,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Monitor {
    pub name: String,
    pub left: i32,
    pub top: i32,
    pub width: u32,
    pub height: u32,
    pub main: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Shape {
    pub width: u32,
    pub height: u32,
    pub hot_x: u32,
    pub hot_y: u32,
    pub pixels: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Ask {
    Hello { port: u16, codecs: Vec<Codec>, wish: Wish, monitor: u32 },
    Wish(Wish),
    Monitor(u32),
    Clip(String),
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Tell {
    Welcome { port: u16, monitors: Vec<Monitor> },
    Monitors(Vec<Monitor>),
    Picture { codec: Codec, width: u32, height: u32, monitor: u32, encoder: String },
    Pointer(Shape),
    PointerShown(bool),
    Clip(String),
    Trouble(Option<String>),
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Act {
    Move { x: u16, y: u16 },
    Nudge { x: i16, y: i16 },
    Button { which: u8, down: bool },
    Wheel { x: i16, y: i16 },
    Key { code: u16, down: bool },
    Release,
    Skip,
    Type(char),
}

pub fn mark(codec: Codec, (width, height): (u32, u32)) -> [u8; 5] {
    let ([a, b], [c, d]) = ((width as u16).to_le_bytes(), (height as u16).to_le_bytes());
    [u8::from(codec == Codec::Hevc), a, b, c, d]
}

pub fn unmark(data: &[u8]) -> Option<(Codec, (u32, u32), &[u8])> {
    let ([kind, a, b, c, d], rest) = data.split_first_chunk::<5>()?;
    let codec = if *kind == 1 { Codec::Hevc } else { Codec::H264 };
    Some((codec, (u16::from_le_bytes([*a, *b]).into(), u16::from_le_bytes([*c, *d]).into()), rest))
}

pub async fn say<W: AsyncWrite + Unpin>(to: &mut W, word: &impl Serialize) -> Result<()> {
    let body = postcard::to_stdvec(word)?;
    let mut whole = Vec::with_capacity(body.len() + 4);
    whole.extend_from_slice(&(body.len() as u32).to_le_bytes());
    whole.extend_from_slice(&body);
    to.write_all(&whole).await?;
    to.flush().await?;
    Ok(())
}

pub async fn hear<R: AsyncRead + Unpin, T: DeserializeOwned>(from: &mut R) -> Result<T> {
    let length = from.read_u32_le().await? as usize;
    ensure!(length <= LONGEST, "Die Nachricht ist zu lang.");
    let mut body = vec![0; length];
    from.read_exact(&mut body).await?;
    Ok(postcard::from_bytes(&body)?)
}
