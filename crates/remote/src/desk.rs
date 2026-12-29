use crate::parcel::{hear, tell};
use crate::shell::Running;
use crate::{Error, Result, Session};
use serde::{Deserialize, Serialize};
use std::net::Ipv4Addr;
use std::time::Duration;
use tokio::time::timeout;

pub(crate) const DESK: &str = "desk";
const PATIENCE: Duration = Duration::from_secs(12);

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Lan {
    pub mac: [u8; 6],
    pub address: Ipv4Addr,
    pub prefix: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Deed {
    Lock,
    Sleep,
    Restart,
    Off,
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) enum Request {
    Shells,
    EndShell(String),
    Lans,
    Wake(Vec<Lan>),
    Do(Deed),
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Reply {
    pub problem: Option<String>,
    pub shells: Vec<Running>,
    pub lans: Vec<Lan>,
    pub sent: bool,
}

impl Session {
    async fn desk(&self, request: Request) -> Result<Reply> {
        let mut stream = self.subsystem(DESK).await?;
        let asking = async {
            tell(&mut stream, &request).await?;
            hear::<Reply>(&mut stream).await
        };
        let reply = timeout(PATIENCE, asking).await.map_err(|_| Error::Silent)??;
        match reply.problem {
            Some(problem) => Err(std::io::Error::other(problem).into()),
            None => Ok(reply),
        }
    }

    pub async fn shells(&self) -> Result<Vec<Running>> {
        Ok(self.desk(Request::Shells).await?.shells)
    }

    pub async fn end_shell(&self, id: &str) -> Result<()> {
        self.desk(Request::EndShell(id.into())).await.map(drop)
    }

    pub async fn lans(&self) -> Result<Vec<Lan>> {
        Ok(self.desk(Request::Lans).await?.lans)
    }

    pub async fn wake(&self, lans: Vec<Lan>) -> Result<bool> {
        Ok(self.desk(Request::Wake(lans)).await?.sent)
    }

    pub async fn power(&self, deed: Deed) -> Result<()> {
        self.desk(Request::Do(deed)).await.map(drop)
    }
}
