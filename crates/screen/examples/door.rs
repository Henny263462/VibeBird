use std::net::{Ipv4Addr, SocketAddr};
use vibebird_remote::{Extra, HOST_PORT, HostKey, Meeting, answer};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let folder = std::env::args().nth(1).unwrap_or_else(|| "target".into());
    let key = HostKey::load(&std::path::Path::new(&folder).join("door.key")).map_err(|error| anyhow::anyhow!("{error}"))?;
    let extra = Extra::new(|Meeting { stream, own, peer, .. }| {
        tokio::spawn(async move { println!("{:?}", vibebird_screen::host::serve(stream, own, peer).await) });
    });
    answer(SocketAddr::from((Ipv4Addr::LOCALHOST, HOST_PORT)), key, |_| true, extra).await;
    Ok(())
}
