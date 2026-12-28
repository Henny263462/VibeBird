use vibebird_link::NetBird;

#[tokio::main]
async fn main() {
    let net = NetBird::new();
    println!("{:#?}", net.overview().await);
    println!("{:?}", net.exits().await);
}
