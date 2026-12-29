use crate::copy::Progress;
use crate::freight::{load, unload};
use crate::parcel::{Answer, Packed, Parcel, Piece, hear, tell};
use crate::send::Order;
use crate::{Error, Result};
use std::net::IpAddr;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::io::{AsyncRead, AsyncWrite, AsyncWriteExt};

pub enum Came {
    Files(Vec<PathBuf>),
    Text(String),
}

pub trait Mail: Send + Sync {
    fn folder(&self) -> Option<PathBuf>;

    fn came(&self, from: IpAddr, what: Came);

    fn takes_text(&self) -> bool {
        false
    }

    fn waiting(&self, _: IpAddr) -> Vec<Packed> {
        Vec::new()
    }

    fn taken(&self, _: IpAddr, _: &str) {}
}

pub(crate) async fn receive(mut stream: impl AsyncRead + AsyncWrite + Send + Unpin, mail: Arc<dyn Mail>, from: IpAddr) -> Result<()> {
    let parcel: Parcel = hear(&mut stream).await?;
    let folder = mail.folder();
    let ready = match (&parcel.text, &folder) {
        (Some(_), _) if !mail.takes_text() => Err(refusal("Das Gerät hat keine Zwischenablage. Schick den Text an einen PC.")),
        (None, None) => Err(refusal("Auf dem anderen Gerät fehlt der Ordner für Downloads.")),
        _ => Ok(()),
    };
    tell(&mut stream, &Answer::of(&ready)).await?;
    ready?;
    let came = match (parcel.text.clone(), folder) {
        (None, Some(folder)) => unload(&parcel, &mut stream, &folder, &Progress::default()).await.map(Came::Files),
        (text, _) => Ok(Came::Text(text.unwrap_or_default())),
    };
    let came = came.map(|came| mail.came(from, came));
    tell(&mut stream, &Answer::of(&came)).await?;
    let _ = stream.shutdown().await;
    came
}

pub(crate) async fn hand_out(mut stream: impl AsyncRead + AsyncWrite + Send + Unpin, mail: Arc<dyn Mail>, to: IpAddr) -> Result<()> {
    let asked = mail.clone();
    let waiting = tokio::task::spawn_blocking(move || asked.waiting(to)).await.unwrap_or_default();
    let shown: Vec<Parcel> = waiting.iter().map(|packed| short(&packed.parcel)).collect();
    tell(&mut stream, &shown).await?;
    loop {
        let order: Order = hear(&mut stream).await?;
        let (Order::Take(id) | Order::Done(id)) = &order;
        let Some(packed) = waiting.iter().find(|packed| packed.parcel.id == *id) else {
            tell(&mut stream, &Answer::of(&Err(refusal("Das Paket gibt es nicht mehr.")))).await?;
            continue;
        };
        tell(&mut stream, &Answer::default()).await?;
        match order {
            Order::Take(_) => {
                tell(&mut stream, &packed.parcel).await?;
                load(packed, &mut stream, &Progress::default()).await?;
            }
            Order::Done(id) => mail.taken(to, &id),
        }
    }
}

fn short(parcel: &Parcel) -> Parcel {
    let inside = |folder: &str| parcel.pieces.iter().filter(|piece| piece.path.split('/').next() == Some(folder)).map(|piece| piece.size).sum();
    let tops = parcel.pieces.iter().filter(|piece| !piece.path.contains('/'));
    Parcel { pieces: tops.map(|piece| Piece { size: inside(&piece.path), ..piece.clone() }).collect(), ..parcel.clone() }
}

fn refusal(text: &str) -> Error {
    std::io::Error::other(text).into()
}
