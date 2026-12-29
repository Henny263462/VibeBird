use vibebird_speech::fill;
use std::net::{IpAddr, SocketAddr};
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;
use vibebird_remote::{Extra, HOST_PORT, HostKey, Shells, answer};

pub fn guests(from: &str) -> Result<Vec<IpAddr>, String> {
    let read = |word: &str| word.trim().parse::<IpAddr>().ok().filter(inside).ok_or(fill("{} ist keine NetBird-Adresse.", &[&word]));
    from.split(',').map(read).collect()
}

fn inside(address: &IpAddr) -> bool {
    matches!(address, IpAddr::V4(address) if address.octets()[0] == 100 && (64..128).contains(&address.octets()[1]))
}

fn own_address() -> Option<IpAddr> {
    let output = Command::new("ip").args(["-4", "-o", "addr", "show"]).output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    let addresses =
        text.lines().filter(|line| line.contains(" wt")).filter_map(|line| line.split_whitespace().nth(3)?.split('/').next()?.parse().ok());
    addresses.into_iter().find(inside)
}

pub fn run(from: &str) -> Result<(), String> {
    let guests = guests(from)?;
    let folder = std::env::var_os("STATE_DIRECTORY").map_or_else(|| PathBuf::from("."), PathBuf::from);
    let key = HostKey::load(&folder.join("host.key")).map_err(|error| error.to_string())?;
    let runtime = tokio::runtime::Runtime::new().map_err(|error| error.to_string())?;
    runtime.block_on(async move {
        let shells = Shells::default();
        loop {
            let Some(own) = own_address() else {
                tokio::time::sleep(Duration::from_secs(3)).await;
                continue;
            };
            println!("{}", fill("Erreichbar unter {}:{}", &[&own, &HOST_PORT]));
            let allowed = guests.clone();
            let extra = Extra::default().roster(crate::roster::peers).mail(std::sync::Arc::new(crate::mail::Home)).shells(shells.clone());
            tokio::select! {
                () = answer(SocketAddr::new(own, HOST_PORT), key.clone(), move |from| allowed.contains(&from), extra) => {}
                () = moved(own) => {}
            }
        }
    })
}

async fn moved(own: IpAddr) {
    loop {
        tokio::time::sleep(Duration::from_secs(15)).await;
        if own_address().is_some_and(|now| now != own) {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::guests;

    #[test]
    fn only_netbird_addresses_are_accepted() {
        assert_eq!(guests("100.69.1.2, 100.127.0.1").unwrap().len(), 2);
        for wrong in ["", "0.0.0.0", "192.168.1.4", "100.128.0.1", "100.69.1.2,", "alle"] {
            assert!(guests(wrong).is_err(), "{wrong}");
        }
    }
}
