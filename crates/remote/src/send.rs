use crate::copy::Progress;
use crate::freight::{load, unload};
use crate::parcel::{Answer, Packed, Parcel, hear, tell};
use crate::{Error, Result, Session};
use russh::ChannelStream;
use russh::client::Msg;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::time::timeout;

pub(crate) const GIVE: &str = "give";
pub(crate) const FETCH: &str = "fetch";
const PATIENCE: Duration = Duration::from_secs(20);

#[derive(Debug, Serialize, Deserialize)]
pub(crate) enum Order {
    Take(String),
    Done(String),
}

fn cut(error: Error) -> Error {
    use std::io::ErrorKind::{BrokenPipe, ConnectionReset, UnexpectedEof};
    match error {
        Error::Io(inner) if matches!(inner.kind(), BrokenPipe | ConnectionReset | UnexpectedEof) => std::io::Error::other("Die Verbindung brach ab.").into(),
        other => other,
    }
}

async fn reply(stream: &mut ChannelStream<Msg>) -> Result<()> {
    timeout(PATIENCE, hear::<Answer>(stream)).await.map_err(|_| Error::Silent)?.map_err(cut)?.read()
}

impl Session {
    pub async fn give(&self, packed: &Packed, progress: &Progress) -> Result<()> {
        let mut stream = self.subsystem(GIVE).await?;
        tell(&mut stream, &packed.parcel).await?;
        reply(&mut stream).await?;
        match load(packed, &mut stream, progress).await {
            Ok(()) => timeout(PATIENCE * 3, hear::<Answer>(&mut stream)).await.map_err(|_| Error::Silent)?.map_err(cut)?.read(),
            Err(Error::Cancelled) => Err(Error::Cancelled),
            Err(error) => match timeout(Duration::from_secs(1), hear::<Answer>(&mut stream)).await {
                Ok(Ok(Answer { problem: Some(problem) })) => Err(std::io::Error::other(problem).into()),
                _ => Err(cut(error)),
            },
        }
    }

    pub async fn mailbox(&self) -> Result<Mailbox> {
        let mut stream = self.subsystem(FETCH).await?;
        let waiting = timeout(PATIENCE, hear(&mut stream)).await.map_err(|_| Error::Silent)??;
        Ok(Mailbox { stream, waiting })
    }
}

pub struct Mailbox {
    stream: ChannelStream<Msg>,
    pub waiting: Vec<Parcel>,
}

impl Mailbox {
    pub async fn take(&mut self, id: &str, folder: &Path, progress: &Progress) -> Result<Vec<PathBuf>> {
        tell(&mut self.stream, &Order::Take(id.into())).await?;
        reply(&mut self.stream).await?;
        let parcel: Parcel = hear(&mut self.stream).await?;
        unload(&parcel, &mut self.stream, folder, progress).await.map_err(cut)
    }

    pub async fn done(&mut self, id: &str) -> Result<()> {
        tell(&mut self.stream, &Order::Done(id.into())).await?;
        reply(&mut self.stream).await
    }
}
