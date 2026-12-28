use crate::{Error, Result, Session};
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWrite, AsyncWriteExt};

const LONGEST: u64 = 4 * 1024 * 1024;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Peer {
    pub name: String,
    pub address: String,
    pub linked: bool,
    pub own: bool,
}

impl Session {
    pub async fn roster(&self) -> Result<Vec<Peer>> {
        let mut text = Vec::new();
        self.subsystem("roster").await?.take(LONGEST).read_to_end(&mut text).await?;
        serde_json::from_slice(&text).map_err(|_| Error::Old)
    }
}

pub async fn tell(mut stream: impl AsyncWrite + Unpin, peers: Vec<Peer>) {
    let _ = stream.write_all(&serde_json::to_vec(&peers).unwrap_or_default()).await;
    let _ = stream.shutdown().await;
}
