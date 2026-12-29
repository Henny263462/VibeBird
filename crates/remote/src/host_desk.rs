use crate::desk::{Deed, Lan, Reply, Request};
use crate::host::Extra;
use crate::parcel::{hear, tell};
use std::net::{IpAddr, Ipv4Addr, UdpSocket};
use std::time::Duration;
use tokio::io::{AsyncRead, AsyncWrite, AsyncWriteExt};

const PORTS: [u16; 2] = [9, 7];
const TIMES: usize = 3;

pub trait Power: Send + Sync {
    fn lans(&self) -> Vec<Lan>;

    fn act(&self, deed: Deed);
}

pub(crate) async fn attend(mut stream: impl AsyncRead + AsyncWrite + Unpin, extra: Extra) {
    while let Ok(request) = hear::<Request>(&mut stream).await {
        let (shells, power) = (extra.shells.clone(), extra.power.clone());
        let mut deed = None;
        let reply = match request {
            Request::Shells => aside(move || Reply { shells: shells.list(), ..Default::default() }).await,
            Request::EndShell(id) => {
                shells.end(&id);
                Reply::default()
            }
            Request::Lans => aside(move || Reply { lans: power.map(|power| power.lans()).unwrap_or_default(), ..Default::default() }).await,
            Request::Wake(lans) => aside(move || Reply { sent: call(&lans), ..Default::default() }).await,
            Request::Do(asked) if power.is_some() => {
                deed = Some(asked);
                Reply::default()
            }
            Request::Do(_) => Reply { problem: Some("Das geht nur bei Windows-PCs.".into()), ..Default::default() },
        };
        if tell(&mut stream, &reply).await.is_err() {
            break;
        }
        if let (Some(deed), Some(power)) = (deed, extra.power.clone()) {
            tokio::time::sleep(Duration::from_millis(400)).await;
            aside(move || {
                power.act(deed);
                Reply::default()
            })
            .await;
        }
    }
    let _ = stream.shutdown().await;
}

async fn aside(work: impl FnOnce() -> Reply + Send + 'static) -> Reply {
    tokio::task::spawn_blocking(work).await.unwrap_or_default()
}

fn mask(prefix: u8) -> u32 {
    u32::MAX.checked_shl(32 - u32::from(prefix.min(32))).unwrap_or(0)
}

fn fits(lan: &Lan, own: Ipv4Addr) -> bool {
    lan.prefix >= 8 && u32::from(lan.address) & mask(lan.prefix) == u32::from(own) & mask(lan.prefix)
}

fn magic(mac: [u8; 6]) -> Vec<u8> {
    std::iter::repeat_n(0xFF, 6).chain(std::iter::repeat_n(mac, 16).flatten()).collect()
}

pub fn call(lans: &[Lan]) -> bool {
    lans.iter().fold(false, |sent, lan| shout(lan) || sent)
}

fn shout(lan: &Lan) -> bool {
    let own = if_addrs::get_if_addrs().unwrap_or_default().into_iter().filter_map(|card| match card.ip() {
        IpAddr::V4(own) if !own.is_loopback() && fits(lan, own) => Some(own),
        _ => None,
    });
    let everyone = Ipv4Addr::from(u32::from(lan.address) | !mask(lan.prefix));
    let mut sent = false;
    for own in own {
        let Ok(socket) = UdpSocket::bind((own, 0)) else { continue };
        let _ = socket.set_broadcast(true);
        for _ in 0..TIMES {
            for (place, port) in [everyone, Ipv4Addr::BROADCAST].into_iter().flat_map(|place| PORTS.map(|port| (place, port))) {
                sent |= socket.send_to(&magic(lan.mac), (place, port)).is_ok();
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    sent
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_neighbours_are_called() {
        let lan = |prefix| Lan { mac: [1, 2, 3, 4, 5, 6], address: Ipv4Addr::new(192, 168, 4, 20), prefix };
        assert!(fits(&lan(24), Ipv4Addr::new(192, 168, 4, 2)));
        assert!(!fits(&lan(24), Ipv4Addr::new(192, 168, 5, 2)));
        assert!(fits(&lan(16), Ipv4Addr::new(192, 168, 5, 2)));
        assert!(!fits(&lan(0), Ipv4Addr::new(10, 0, 0, 1)));
        let packet = magic([1, 2, 3, 4, 5, 6]);
        assert_eq!((packet.len(), &packet[..7], &packet[96..]), (102, &[255, 255, 255, 255, 255, 255, 1][..], &[1, 2, 3, 4, 5, 6][..]));
    }
}
