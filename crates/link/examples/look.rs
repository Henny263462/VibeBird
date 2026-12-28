#[tokio::main]
async fn main() {
    let net = vibebird_link::NetBird::new();
    println!("{:#?}", net.config().await);
    println!("{:#?}", net.networks().await);
    println!("{:#?}", net.profiles().await);
    if std::env::args().nth(1).as_deref() == Some("same") {
        let now = net.config().await.unwrap();
        let change = vibebird_link::Change { silent: Some(now.silent), ..Default::default() };
        println!("{:?}", net.change(change).await);
    }
}
