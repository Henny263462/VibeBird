#[path = "../tests/stage/mod.rs"]
mod stage;

use stage::{Diary, Film, open};
use std::net::{Ipv4Addr, SocketAddr};
use std::path::Path;
use std::time::Duration;
use vibebird_remote::Peer;
use vibebird_screen::words::unmark;

fn read(path: &str) -> anyhow::Result<Film> {
    let data = std::fs::read(path)?;
    let (mut rest, mut frames) = (&data[..], Vec::new());
    while let Some((head, more)) = rest.split_first_chunk::<5>() {
        let length = u32::from_le_bytes([head[0], head[1], head[2], head[3]]) as usize;
        frames.push((head[4] == 1, more[..length].to_vec()));
        rest = &more[length..];
    }
    let size = frames.first().and_then(|(_, data)| unmark(data)).map(|(_, size, _)| size);
    Ok(Film { size: size.ok_or_else(|| anyhow::anyhow!("leer"))?, frames })
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let given: Vec<String> = std::env::args().skip(1).collect();
    let (film, diary) = (read(&given[0])?, Diary::default());
    let peer = |name: &str, address: &str, linked, own| Peer { name: name.into(), address: address.into(), linked, own };
    let peers =
        vec![peer("Arbeitszimmer", "127.0.0.1", true, true), peer("Laptop", "127.0.0.2", true, false), peer("server", "127.0.0.3", false, false)];
    let notes = diary.clone();
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_millis(100)).await;
            notes.lock().unwrap().drain(..).for_each(|line| println!("{line}"));
        }
    });
    open(SocketAddr::from((Ipv4Addr::LOCALHOST, 22622)), Path::new(&given[1]), film, peers, diary).await
}
