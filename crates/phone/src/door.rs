use vibebird_speech::{fill, say};
use crate::files::Files;
use crate::look::{Peer, resolve};
use crate::screen::{Screen, ScreenWatcher};
use crate::shell::{Shell, ShellWatcher};
use crate::words::{Kind, Trouble, Wish};
use std::io::ErrorKind;
use std::net::IpAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::TcpStream;
use tokio::time::timeout;
use vibebird_remote::{Access, Error, HOST_PORT, HOST_USER, Place, STAGE_PORT, Session};

const PATIENCE: Duration = Duration::from_secs(12);
const TYPING: (u32, u32) = (0, 7);

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Target {
    pub name: String,
    pub address: String,
    pub kind: Kind,
    pub stage: bool,
    pub version: String,
    pub port: Option<u16>,
    pub user: String,
    pub password: Option<String>,
    pub key: Option<String>,
    pub known: Option<String>,
}

impl Target {
    fn is_ours(&self) -> bool {
        matches!(self.kind, Kind::Desktop | Kind::Server)
    }

    fn port(&self) -> u16 {
        match (self.stage, self.is_ours()) {
            (true, _) => STAGE_PORT,
            (_, true) => HOST_PORT,
            _ => 22,
        }
    }

    fn can_type(&self) -> bool {
        let mut parts = self.version.split('.').map(|part| part.parse::<u32>().unwrap_or(0));
        (parts.next().unwrap_or(0), parts.next().unwrap_or(0)) >= TYPING
    }

    fn access(&self) -> Access {
        if self.is_ours() {
            return Access { user: HOST_USER.into(), known: self.known.clone(), ..Default::default() };
        }
        let filled = |text: &Option<String>| text.clone().filter(|text| !text.is_empty());
        Access { user: self.user.clone(), password: filled(&self.password), known: self.known.clone(), key: filled(&self.key) }
    }

    fn explain(&self, kind: ErrorKind) -> Trouble {
        let name = &self.name;
        Trouble::new(match kind {
            ErrorKind::ConnectionRefused if self.is_ours() => {
                fill("{} ist gerade nicht freigegeben. Schalte dort in VibeBird „Für deine Geräte erreichbar“ ein.", &[&name])
            }
            ErrorKind::ConnectionRefused => fill("Auf {} läuft kein SSH-Server. Installiere dort VibeBird oder schalte SSH ein.", &[&name]),
            _ => fill("{} antwortet nicht. Ist das Gerät an und NetBird auf dem iPhone verbunden?", &[&name]),
        })
    }
}

#[derive(uniffi::Object)]
pub struct Door {
    pub(crate) session: Session,
    peer: IpAddr,
    can_type: bool,
}

#[uniffi::export(async_runtime = "tokio")]
impl Door {
    #[uniffi::constructor]
    pub async fn open(target: Target) -> Result<Arc<Self>, Trouble> {
        let peer = resolve(&target.address).await?;
        let port = target.port.unwrap_or_else(|| target.port());
        let stream = match timeout(PATIENCE, TcpStream::connect((peer, port))).await {
            Ok(Ok(stream)) => stream,
            Ok(Err(error)) => return Err(target.explain(error.kind())),
            Err(_) => return Err(target.explain(ErrorKind::TimedOut)),
        };
        let _ = stream.set_nodelay(true);
        let opened = Session::open(stream, &target.access()).await;
        let session = opened.map_err(|error| match error {
            Error::Denied if target.is_ours() => Trouble::new(fill("{} hat die Anmeldung abgelehnt.", &[&target.name])),
            Error::Denied => Trouble::Access { wrong: target.access().password.is_some() || target.access().key.is_some() },
            Error::Changed { found } => Trouble::Changed { found },
            _ if target.is_ours() => target.explain(ErrorKind::ConnectionRefused),
            other => other.into(),
        })?;
        Ok(Arc::new(Self { session, peer, can_type: target.can_type() }))
    }

    pub fn identity(&self) -> String {
        self.session.identity.clone()
    }

    pub fn is_closed(&self) -> bool {
        self.session.is_closed()
    }

    pub async fn close(&self) {
        self.session.close().await;
    }

    pub async fn peers(&self) -> Result<Vec<Peer>, Trouble> {
        let all = timeout(PATIENCE, self.session.roster()).await.map_err(|_| Trouble::new(say("Die Liste kam nicht an.")))??;
        Ok(all.into_iter().map(|peer| Peer { name: peer.name, address: peer.address, linked: peer.linked, own: peer.own }).collect())
    }

    pub async fn shell(&self, id: String, columns: u32, rows: u32, watcher: Arc<dyn ShellWatcher>) -> Result<Arc<Shell>, Trouble> {
        Shell::open(&self.session, &id, (columns, rows), watcher).await
    }

    pub async fn files(&self) -> Result<Arc<Files>, Trouble> {
        Ok(Arc::new(Files::new(Place::remote(&self.session).await?)))
    }

    pub async fn screen(&self, wish: Wish, monitor: u32, watcher: Arc<dyn ScreenWatcher>) -> Result<Arc<Screen>, Trouble> {
        let stream = self.session.screen().await?;
        Screen::open(stream, self.peer, wish, monitor, watcher, self.can_type).await
    }
}
