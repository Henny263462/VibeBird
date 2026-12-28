use crate::about::{self, About};
use crate::host::{Extra, HostKey, serve};
use std::net::{IpAddr, Shutdown, SocketAddr};
use std::time::Duration;
use tokio::io::AsyncReadExt;
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinSet;
use tokio::time::{sleep, timeout};

const GUESTS: usize = 64;
const LONGEST: usize = 512;
const PATIENCE: Duration = Duration::from_secs(4);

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

pub async fn knock(address: IpAddr, port: u16) -> (Kind, About) {
    let asking = async {
        let mut stream = match TcpStream::connect((address, port)).await {
            Ok(stream) => stream,
            Err(error) if error.kind() == std::io::ErrorKind::ConnectionRefused => return (Kind::Plain, About::default()),
            Err(_) => return (Kind::Silent, About::default()),
        };
        let mut words = Vec::new();
        while words.len() < LONGEST && !words.ends_with(b"\n") && stream.read_buf(&mut words).await.is_ok_and(|count| count > 0) {}
        let line = String::from_utf8_lossy(&words);
        match about::read(line.lines().next().unwrap_or_default()) {
            Some((true, about)) => (Kind::Desktop, about),
            Some((false, about)) => (Kind::Server, about),
            None => (Kind::Plain, About::default()),
        }
    };
    timeout(PATIENCE, asking).await.unwrap_or((Kind::Silent, About::default()))
}
