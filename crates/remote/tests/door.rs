use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;
use tokio::net::TcpStream;
use tokio::time::timeout;
use vibebird_remote::{Access, Extra, HOST_PORT, HOST_USER, HostKey, Kind, Session, Shell, answer, knock};

const HERE: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);

async fn enter() -> Option<Session> {
    let stream = TcpStream::connect((HERE, HOST_PORT)).await.ok()?;
    let access = Access { user: HOST_USER.into(), ..Default::default() };
    timeout(Duration::from_secs(10), Session::open(stream, &access)).await.ok()?.ok()
}

#[tokio::test(flavor = "multi_thread")]
async fn door_greets_refuses_strangers_and_cuts_when_closed() {
    let folder = tempfile::tempdir().unwrap();
    let key = HostKey::load(&folder.path().join("host.key")).unwrap();
    let address = SocketAddr::new(HERE, HOST_PORT);
    let closed = tokio::spawn(answer(address, key.clone(), |_| false, Extra::default()));
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(knock(HERE, HOST_PORT).await.0, Kind::Plain);
    assert!(enter().await.is_none());
    closed.abort();
    let _ = closed.await;
    let open = tokio::spawn(answer(address, key, |from| from == HERE, Extra::default()));
    tokio::time::sleep(Duration::from_millis(2500)).await;
    let (kind, about) = knock(HERE, HOST_PORT).await;
    assert!(!about.system.is_empty() && !about.version.is_empty());
    assert_eq!(kind, if cfg!(windows) { Kind::Desktop } else { Kind::Server });
    let session = enter().await.unwrap();
    let (_shell, mut output) = Shell::open(&session, "", 80, 24).await.unwrap();
    assert!(timeout(Duration::from_secs(20), output.recv()).await.unwrap().is_some());
    open.abort();
    timeout(Duration::from_secs(5), async { while output.recv().await.is_some() {} }).await.unwrap();
    assert!(session.is_closed());
}
