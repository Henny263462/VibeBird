use crate::{Error, Result};
use russh::client::{self, AuthResult, Handle, KeyboardInteractiveAuthResponse};
use russh::keys::{HashAlg, PrivateKeyWithHashAlg, PublicKeyOrCertificate, decode_secret_key, load_secret_key};
use russh::{Channel, ChannelMsg, ChannelStream, Disconnect};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::time::timeout;

const PATIENCE: Duration = Duration::from_secs(20);
const MOST_KEYS: usize = 5;

#[derive(Clone, Default)]
pub struct Access {
    pub user: String,
    pub password: Option<String>,
    pub known: Option<String>,
    pub key: Option<String>,
}

#[derive(Default)]
struct Seen {
    found: String,
    refused: bool,
}

struct Watch {
    known: Option<String>,
    seen: Arc<Mutex<Seen>>,
}

impl client::Handler for Watch {
    type Error = russh::Error;

    async fn check_server_key(&mut self, key: &PublicKeyOrCertificate) -> std::result::Result<bool, Self::Error> {
        let found = match key {
            PublicKeyOrCertificate::PublicKey { key, .. } => key.fingerprint(HashAlg::Sha256).to_string(),
            PublicKeyOrCertificate::Certificate(certificate) => certificate.public_key().fingerprint(HashAlg::Sha256).to_string(),
        };
        let fits = self.known.as_ref().is_none_or(|known| *known == found);
        let mut seen = self.seen.lock().unwrap();
        seen.found = found;
        seen.refused = !fits;
        Ok(fits)
    }
}

#[derive(Clone)]
pub struct Session {
    handle: Arc<Handle<Watch>>,
    pub identity: String,
}

impl Session {
    pub async fn open<S>(stream: S, access: &Access) -> Result<Self>
    where
        S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
    {
        let seen = Arc::new(Mutex::new(Seen::default()));
        let watch = Watch { known: access.known.clone(), seen: seen.clone() };
        let mut config = client::Config::default();
        config.window_size = 8 * 1024 * 1024;
        config.maximum_packet_size = 65535;
        config.keepalive_interval = Some(Duration::from_secs(20));
        config.nodelay = true;
        let connected = timeout(PATIENCE, client::connect_stream(Arc::new(config), stream, watch)).await;
        let (identity, refused) = {
            let seen = seen.lock().unwrap();
            (seen.found.clone(), seen.refused)
        };
        if refused {
            return Err(Error::Changed { found: identity });
        }
        let mut handle = connected.map_err(|_| Error::Silent)??;
        if !sign_in(&mut handle, access).await? {
            return Err(Error::Denied);
        }
        Ok(Self { handle: Arc::new(handle), identity })
    }

    pub(crate) async fn channel(&self) -> Result<Channel<client::Msg>> {
        Ok(self.handle.channel_open_session().await?)
    }

    pub async fn screen(&self) -> Result<ChannelStream<client::Msg>> {
        self.subsystem("screen").await
    }

    pub(crate) async fn subsystem(&self, name: &str) -> Result<ChannelStream<client::Msg>> {
        let mut channel = self.channel().await?;
        channel.request_subsystem(true, name).await?;
        match timeout(PATIENCE, channel.wait()).await {
            Ok(Some(ChannelMsg::Success)) => Ok(channel.into_stream()),
            _ => Err(Error::Old),
        }
    }

    pub fn is_closed(&self) -> bool {
        self.handle.is_closed()
    }

    pub async fn close(&self) {
        let _ = self.handle.disconnect(Disconnect::ByApplication, "", "").await;
    }
}

async fn sign_in(handle: &mut Handle<Watch>, access: &Access) -> Result<bool> {
    if let Some(password) = &access.password {
        return with_password(handle, &access.user, password).await;
    }
    if matches!(handle.authenticate_none(&access.user).await?, AuthResult::Success) {
        return Ok(true);
    }
    let own = access.key.iter().filter_map(|text| decode_secret_key(text, None).ok());
    for key in own.chain(key_files().iter().filter_map(|path| load_secret_key(path, None).ok())) {
        let hash = handle.best_supported_rsa_hash().await?.flatten();
        let key = PrivateKeyWithHashAlg::new(Arc::new(key), hash);
        if matches!(handle.authenticate_publickey(&access.user, key).await?, AuthResult::Success) {
            return Ok(true);
        }
    }
    Ok(false)
}

async fn with_password(handle: &mut Handle<Watch>, user: &str, password: &str) -> Result<bool> {
    if matches!(handle.authenticate_password(user, password).await?, AuthResult::Success) {
        return Ok(true);
    }
    let mut answer = handle.authenticate_keyboard_interactive_start(user, None).await?;
    for _ in 0..3 {
        match answer {
            KeyboardInteractiveAuthResponse::Success => return Ok(true),
            KeyboardInteractiveAuthResponse::Failure { .. } => return Ok(false),
            KeyboardInteractiveAuthResponse::InfoRequest { prompts, .. } => {
                let replies = prompts.iter().map(|_| password.to_string()).collect();
                answer = handle.authenticate_keyboard_interactive_respond(replies).await?;
            }
        }
    }
    Ok(false)
}

fn key_files() -> Vec<PathBuf> {
    let Ok(found) = std::fs::read_dir(dirs::home_dir().unwrap_or_default().join(".ssh")) else { return Vec::new() };
    let mut keys: Vec<PathBuf> = found
        .flatten()
        .map(|item| item.path())
        .filter(|path| path.extension().is_some_and(|ending| ending == "pub"))
        .map(|path| path.with_extension(""))
        .filter(|path| path.is_file())
        .collect();
    keys.sort_by_key(|path| (!path.file_name().is_some_and(|name| name.to_string_lossy().starts_with("id_")), path.clone()));
    keys.truncate(MOST_KEYS);
    keys
}
