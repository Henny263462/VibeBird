use crate::host::{Extra, HostKey, serve};
use std::net::{IpAddr, Shutdown, SocketAddr};
use std::time::Duration;
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinSet;
use tokio::time::sleep;

const GUESTS: usize = 64;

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
