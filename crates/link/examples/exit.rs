use std::time::Duration;
use vibebird_link::NetBird;

#[tokio::main]
async fn main() {
    let net = NetBird::new();
    let before = net.exits().await.unwrap().into_iter().find(|exit| exit.selected).map(|exit| exit.id);
    let wanted = std::env::args().nth(1).unwrap();
    println!("gewählt: {:?}", net.choose_exit(Some(&wanted)).await);
    tokio::time::sleep(Duration::from_secs(4)).await;
    println!("{:?}", net.exits().await);
    let seen = tokio::task::spawn_blocking(|| std::process::Command::new("curl").args(["-s4", "-m", "6", "https://api.ipify.org"]).output()).await;
    println!("Adresse im Netz: {}", String::from_utf8_lossy(&seen.unwrap().unwrap().stdout));
    println!("zurück: {:?}", net.choose_exit(before.as_deref()).await);
    println!("{:?}", net.exits().await);
}
