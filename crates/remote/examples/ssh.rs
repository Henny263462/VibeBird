use std::time::{Duration, Instant};
use tokio::net::TcpStream;
use tokio::time::timeout;
use vibebird_remote::{Access, Place, Session, Shell};

#[tokio::main]
async fn main() {
    let mut given = std::env::args().skip(1);
    let (address, user) = (given.next().unwrap(), given.next().unwrap());
    let begin = Instant::now();
    let stream = TcpStream::connect(&address).await.unwrap();
    let session = Session::open(stream, &Access { user, ..Default::default() }).await.unwrap();
    println!("angemeldet nach {:?}, {}", begin.elapsed(), session.identity);
    let place = Place::remote(&session).await.unwrap();
    let start = place.start().await.unwrap();
    println!("{start}: {} Einträge, /etc: {}", place.list(&start).await.unwrap().len(), place.list("/etc").await.unwrap().len());
    let (shell, mut output) = Shell::open(&session, "", 100, 30).await.unwrap();
    shell.send("echo $((40+2)) $TERM; exit\n");
    let mut text = String::new();
    let _ = timeout(Duration::from_secs(10), async {
        while let Some(data) = output.recv().await {
            text += &String::from_utf8_lossy(data.data());
        }
    })
    .await;
    println!("42 gefunden: {}, beendet: {}", text.contains("42 xterm-256color"), output.is_closed());
}
