use crate::HOST_PORT;
use crate::host::{Extra, HostKey, serve};
use std::net::{IpAddr, Shutdown, SocketAddr};
use std::time::Duration;
use tokio::io::AsyncReadExt;
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinSet;
use tokio::time::{sleep, timeout};

const GUESTS: usize = 64;
const PATIENCE: Duration = Duration::from_secs(4);

#[cfg(windows)]
pub const GREETING: &str = "SSH-2.0-VibeBird_desktop";
#[cfg(not(windows))]
pub const GREETING: &str = "SSH-2.0-VibeBird_server";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Desktop,
    Server,
    Plain,
    Silent,
}

struct Cut(std::net::TcpStream);

impl Drop for Cut {
    fn drop(&mut self) {
        let _ = self.0.shutdown(Shutdown::Both);
    }
}

pub async fn answer(address: SocketAddr, key: HostKey, welcome: impl Fn(IpAddr) -> bool, extra: Extra) {
    let mut guests = JoinSet::new();
    loop {
        let Ok(listener) = TcpListener::bind(address).await else {
            sleep(Duration::from_secs(2)).await;
            continue;
        };
        loop {
            tokio::select! {
                Some(_) = guests.join_next() => {}
                came = listener.accept() => match came {
                    Ok((stream, from)) if guests.len() < GUESTS && welcome(from.ip()) => {
                        guests.spawn(entertain(stream, key.clone(), extra.clone()));
                    }
                    Ok(_) => {}
                    Err(_) => break,
                },
            }
        }
        sleep(Duration::from_millis(300)).await;
    }
}

async fn entertain(stream: TcpStream, key: HostKey, extra: Extra) -> std::io::Result<()> {
    stream.set_nodelay(true)?;
    let ends = (stream.local_addr()?.ip(), stream.peer_addr()?.ip());
    let stream = stream.into_std()?;
    let _cut = Cut(stream.try_clone()?);
    let _ = serve(TcpStream::from_std(stream)?, &key, Some(ends), extra).await;
    Ok(())
}

pub async fn knock(address: IpAddr) -> Kind {
    let asking = async {
        let mut stream = match TcpStream::connect((address, HOST_PORT)).await {
            Ok(stream) => stream,
            Err(error) if error.kind() == std::io::ErrorKind::ConnectionRefused => return Kind::Plain,
            Err(_) => return Kind::Silent,
        };
        let mut words = vec![0u8; GREETING.len()];
        match stream.read_exact(&mut words).await {
            Ok(_) if words.ends_with(b"_desktop") => Kind::Desktop,
            Ok(_) if words.starts_with(b"SSH-2.0-VibeBird") => Kind::Server,
            _ => Kind::Plain,
        }
    };
    timeout(PATIENCE, asking).await.unwrap_or(Kind::Silent)
}
