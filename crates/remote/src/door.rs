use crate::about::{self, About};
use std::net::IpAddr;
use std::time::{Duration, Instant};
use tokio::io::AsyncReadExt;
use tokio::net::TcpStream;
use tokio::time::timeout;

const LONGEST: usize = 512;
const PATIENCE: Duration = Duration::from_secs(4);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Desktop,
    Server,
    Plain,
    Silent,
}

pub async fn knock(address: IpAddr, port: u16) -> (Kind, About) {
    let begun = Instant::now();
    let asking = async {
        let mut stream = match TcpStream::connect((address, port)).await {
            Ok(stream) => stream,
            Err(error) if error.kind() == std::io::ErrorKind::ConnectionRefused => return (Kind::Plain, About::default()),
            Err(_) => return (Kind::Silent, About::default()),
        };
        let trip = begun.elapsed();
        let mut words = Vec::new();
        while words.len() < LONGEST && !words.ends_with(b"\n") && stream.read_buf(&mut words).await.is_ok_and(|count| count > 0) {}
        let line = String::from_utf8_lossy(&words);
        match about::read(line.lines().next().unwrap_or_default()) {
            Some((true, about)) => (Kind::Desktop, About { trip, ..about }),
            Some((false, about)) => (Kind::Server, About { trip, ..about }),
            None => (Kind::Plain, About { trip, ..Default::default() }),
        }
    };
    timeout(PATIENCE, asking).await.unwrap_or((Kind::Silent, About::default()))
}
