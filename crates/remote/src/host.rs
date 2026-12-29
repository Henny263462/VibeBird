use crate::desk::DESK;
use crate::host_desk::{Power, attend};
use crate::host_files::Shelf;
use crate::host_mail::{Mail, hand_out, receive};
use crate::kept::{Seated, Shells};
use crate::roster::{Peer, tell};
use crate::send::{FETCH, GIVE};
use crate::shell::NAME;
use crate::{HOST_USER, Result};
use russh::keys::ssh_key::rand_core::UnwrapErr;
use russh::keys::{Algorithm, PrivateKey, load_secret_key};
use russh::server::{Auth, ChannelOpenHandle, Config, Handler, Msg, Session};
use russh::{Channel, ChannelId, ChannelStream, MethodKind, MethodSet, Pty, Sig, SshId};
use std::collections::HashMap;
use std::net::IpAddr;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite};

pub struct Meeting {
    pub stream: ChannelStream<Msg>,
    pub own: IpAddr,
    pub peer: IpAddr,
    pub visit: Option<Visit>,
}

#[derive(Clone, Default)]
pub struct Extra {
    show: Option<Arc<dyn Fn(Meeting) + Send + Sync>>,
    only_screen: bool,
    roster: Option<Arc<dyn Fn() -> Vec<Peer> + Send + Sync>>,
    mail: Option<Arc<dyn Mail>>,
    pub(crate) power: Option<Arc<dyn Power>>,
    pub(crate) shells: Shells,
    visits: Arc<AtomicUsize>,
}

impl Extra {
    pub fn new(show: impl Fn(Meeting) + Send + Sync + 'static) -> Self {
        Self { show: Some(Arc::new(show)), ..Default::default() }
    }

    pub fn only_screen(self) -> Self {
        Self { only_screen: true, ..self }
    }

    pub fn roster(self, list: impl Fn() -> Vec<Peer> + Send + Sync + 'static) -> Self {
        Self { roster: Some(Arc::new(list)), ..self }
    }

    pub fn mail(self, mail: Arc<dyn Mail>) -> Self {
        Self { mail: Some(mail), ..self }
    }

    pub fn power(self, power: Arc<dyn Power>) -> Self {
        Self { power: Some(power), ..self }
    }

    pub fn shells(self, shells: Shells) -> Self {
        Self { shells, ..self }
    }

    pub fn is_busy(&self) -> bool {
        self.visits.load(Ordering::Relaxed) > 0
    }

    fn visit(&self) -> Visit {
        self.visits.fetch_add(1, Ordering::Relaxed);
        Visit(self.visits.clone())
    }
}

pub struct Visit(Arc<AtomicUsize>);

impl Drop for Visit {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::Relaxed);
    }
}

#[derive(Clone)]
pub struct HostKey(Arc<Config>);

impl HostKey {
    pub fn load(path: &Path) -> Result<Self> {
        Self::load_as(path, crate::about::greeting())
    }

    pub fn load_as(path: &Path, greeting: &str) -> Result<Self> {
        let key = match load_secret_key(path, None) {
            Ok(key) => key,
            Err(_) => create(path)?,
        };
        let mut config = Config::default();
        config.server_id = SshId::Standard(greeting.to_string().into());
        config.methods = MethodSet::from(&[MethodKind::None][..]);
        config.keys = vec![key];
        config.window_size = 8 * 1024 * 1024;
        config.maximum_packet_size = 65535;
        config.keepalive_interval = Some(Duration::from_secs(20));
        config.nodelay = true;
        Ok(Self(Arc::new(config)))
    }
}

fn create(path: &Path) -> Result<PrivateKey> {
    let failed = |error: russh::keys::ssh_key::Error| std::io::Error::other(error.to_string());
    let key = PrivateKey::random(&mut UnwrapErr(getrandom::SysRng), Algorithm::Ed25519).map_err(failed)?;
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    std::io::Write::write_all(&mut options.open(path)?, key.to_openssh(Default::default()).map_err(failed)?.as_bytes())?;
    Ok(key)
}

pub async fn serve<S>(stream: S, key: &HostKey, ends: Option<(IpAddr, IpAddr)>, extra: Extra) -> Result<()>
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let running = russh::server::run_stream(key.0.clone(), stream, Guest { ends, extra, ..Default::default() }).await?;
    running.await?;
    Ok(())
}

#[derive(Default)]
struct Guest {
    channels: HashMap<ChannelId, Channel<Msg>>,
    visits: HashMap<ChannelId, Visit>,
    sizes: HashMap<ChannelId, (u16, u16)>,
    names: HashMap<ChannelId, String>,
    terminals: HashMap<ChannelId, Seated>,
    ends: Option<(IpAddr, IpAddr)>,
    extra: Extra,
}

impl Handler for Guest {
    type Error = russh::Error;

    async fn auth_none(&mut self, user: &str) -> std::result::Result<Auth, Self::Error> {
        Ok(if user == HOST_USER { Auth::Accept } else { Auth::reject() })
    }

    async fn channel_open_session(
        &mut self,
        channel: Channel<Msg>,
        reply: ChannelOpenHandle,
        _: &mut Session,
    ) -> std::result::Result<(), Self::Error> {
        self.visits.insert(channel.id(), self.extra.visit());
        self.channels.insert(channel.id(), channel);
        reply.accept().await;
        Ok(())
    }

    async fn pty_request(
        &mut self,
        channel: ChannelId,
        _: &str,
        columns: u32,
        rows: u32,
        _: u32,
        _: u32,
        _: &[(Pty, u32)],
        session: &mut Session,
    ) -> std::result::Result<(), Self::Error> {
        self.sizes.insert(channel, (small(columns), small(rows)));
        session.channel_success(channel)
    }

    async fn env_request(&mut self, channel: ChannelId, name: &str, value: &str, _: &mut Session) -> std::result::Result<(), Self::Error> {
        let good = (1..=64).contains(&value.len()) && value.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-');
        if name == NAME && good {
            self.names.insert(channel, value.to_string());
        }
        Ok(())
    }

    async fn signal(&mut self, channel: ChannelId, _: Sig, _: &mut Session) -> std::result::Result<(), Self::Error> {
        self.terminals.get(&channel).into_iter().for_each(|seat| seat.terminal.end());
        Ok(())
    }

    async fn shell_request(&mut self, channel: ChannelId, session: &mut Session) -> std::result::Result<(), Self::Error> {
        if self.extra.only_screen {
            return session.channel_failure(channel);
        }
        let size = self.sizes.get(&channel).copied().unwrap_or((80, 24));
        let (id, visit) = (self.names.remove(&channel), self.visits.remove(&channel));
        match self.extra.shells.join(id, size, channel, visit, session) {
            Ok(seat) => {
                self.terminals.insert(channel, seat);
                session.channel_success(channel)
            }
            Err(_) => session.channel_failure(channel),
        }
    }

    async fn subsystem_request(&mut self, channel: ChannelId, name: &str, session: &mut Session) -> std::result::Result<(), Self::Error> {
        match self.channels.remove(&channel) {
            Some(open) if name == "screen" => match (&self.extra.show, self.ends) {
                (Some(show), Some((own, peer))) => {
                    session.channel_success(channel)?;
                    show(Meeting { stream: open.into_stream(), own, peer, visit: self.visits.remove(&channel) });
                    Ok(())
                }
                _ => session.channel_failure(channel),
            },
            Some(open) if name == "roster" => match self.extra.roster.clone() {
                Some(list) => {
                    session.channel_success(channel)?;
                    let asking = tokio::task::spawn_blocking(move || list());
                    tokio::spawn(async move { tell(open.into_stream(), asking.await.unwrap_or_default()).await });
                    Ok(())
                }
                None => session.channel_failure(channel),
            },
            Some(open) if name == DESK && !self.extra.only_screen => {
                session.channel_success(channel)?;
                tokio::spawn(attend(open.into_stream(), self.extra.clone()));
                Ok(())
            }
            Some(open) if name == GIVE || name == FETCH => match (&self.extra.mail, self.ends) {
                (Some(mail), Some((_, peer))) if !self.extra.only_screen => {
                    session.channel_success(channel)?;
                    let (mail, giving, stream) = (mail.clone(), name == GIVE, open.into_stream());
                    let visit = self.visits.remove(&channel);
                    tokio::spawn(async move {
                        let _visit = visit;
                        if giving { receive(stream, mail, peer).await } else { hand_out(stream, mail, peer).await }
                    });
                    Ok(())
                }
                _ => session.channel_failure(channel),
            },
            Some(open) if name == "sftp" && !self.extra.only_screen => {
                session.channel_success(channel)?;
                tokio::spawn(russh_sftp::server::run(open.into_stream(), Shelf::default()));
                Ok(())
            }
            _ => session.channel_failure(channel),
        }
    }

    async fn data(&mut self, channel: ChannelId, data: &[u8], _: &mut Session) -> std::result::Result<(), Self::Error> {
        if let Some(seat) = self.terminals.get(&channel) {
            seat.terminal.send(data.to_vec());
        }
        Ok(())
    }

    async fn window_change_request(
        &mut self,
        channel: ChannelId,
        columns: u32,
        rows: u32,
        _: u32,
        _: u32,
        _: &mut Session,
    ) -> std::result::Result<(), Self::Error> {
        if let Some(seat) = self.terminals.get(&channel) {
            seat.terminal.resize((small(columns), small(rows)));
        }
        Ok(())
    }

    async fn channel_eof(&mut self, channel: ChannelId, _: &mut Session) -> std::result::Result<(), Self::Error> {
        self.visits.remove(&channel);
        Ok(())
    }

    async fn channel_close(&mut self, channel: ChannelId, _: &mut Session) -> std::result::Result<(), Self::Error> {
        self.channels.remove(&channel);
        self.visits.remove(&channel);
        self.terminals.remove(&channel);
        Ok(())
    }
}

fn small(value: u32) -> u16 {
    value.clamp(1, 1000) as u16
}
