use std::net::{Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};
use tokio::io::DuplexStream;
use vibebird_screen::words::{Ask, Tell, hear, say};

fn pipe(from: UdpSocket, to: UdpSocket, target: SocketAddr, delay: Duration, loss: u32) {
    let (sender, waiting) = channel::<(Instant, Vec<u8>)>();
    std::thread::spawn(move || {
        while let Ok((due, packet)) = waiting.recv() {
            std::thread::sleep(due.saturating_duration_since(Instant::now()));
            let _ = to.send_to(&packet, target);
        }
    });
    std::thread::spawn(move || {
        let (mut buffer, mut seed) = ([0u8; 2048], 12345u32);
        loop {
            let Ok(length) = from.recv(&mut buffer) else { continue };
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            if (seed >> 8) % 1000 >= loss {
                let _ = sender.send((Instant::now() + delay, buffer[..length].to_vec()));
            }
        }
    });
}

pub async fn run(viewer: DuplexStream, host: DuplexStream, delay: Duration, loss: u32) -> anyhow::Result<()> {
    let here = |port: u16| SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let (near, far) = (UdpSocket::bind(here(0))?, UdpSocket::bind(here(0))?);
    let (mut viewer_in, mut viewer_out) = tokio::io::split(viewer);
    let (mut host_in, mut host_out) = tokio::io::split(host);
    let Ask::Hello { port: viewer_port, codecs, wish, monitor } = hear(&mut viewer_in).await? else { anyhow::bail!("hello") };
    say(&mut host_out, &Ask::Hello { port: far.local_addr()?.port(), codecs, wish, monitor }).await?;
    let Tell::Welcome { port: host_port, monitors } = hear(&mut host_in).await? else { anyhow::bail!("welcome") };
    pipe(near.try_clone()?, far.try_clone()?, here(host_port), delay, loss);
    pipe(far.try_clone()?, near.try_clone()?, here(viewer_port), delay, loss);
    say(&mut viewer_out, &Tell::Welcome { port: near.local_addr()?.port(), monitors }).await?;
    tokio::select! {
        ended = tokio::io::copy(&mut viewer_in, &mut host_out) => ended?,
        ended = tokio::io::copy(&mut host_in, &mut viewer_out) => ended?,
    };
    Ok(())
}
