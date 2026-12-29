use vibebird_speech::fill;
use crate::words::{Kind, Trouble};
use std::net::IpAddr;
use std::time::Duration;
use tokio::net::lookup_host;
use tokio::time::timeout;
use vibebird_remote::{HOST_PORT, STAGE_PORT, knock};

const PATIENCE: Duration = Duration::from_secs(5);
const SSH: u16 = 22;

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Found {
    pub kind: Kind,
    pub stage: bool,
    pub system: String,
    pub version: String,
    pub milliseconds: f32,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct Peer {
    pub name: String,
    pub address: String,
    pub linked: bool,
    pub own: bool,
}

pub(crate) async fn resolve(address: &str) -> Result<IpAddr, Trouble> {
    let address = address.trim();
    if let Ok(found) = address.parse() {
        return Ok(found);
    }
    let unknown = || Trouble::new(fill("„{}“ ist keine Adresse, die ich finde.", &[&address]));
    let mut found = timeout(PATIENCE, lookup_host((address, 0))).await.map_err(|_| unknown())?.map_err(|_| unknown())?;
    let all: Vec<IpAddr> = found.by_ref().map(|place| place.ip()).collect();
    all.iter().find(|place| place.is_ipv4()).or(all.first()).copied().ok_or_else(unknown)
}

#[uniffi::export(async_runtime = "tokio")]
pub async fn look(address: String) -> Result<Found, Trouble> {
    let place = resolve(&address).await?;
    let ((kind, about), (deep, more)) = tokio::join!(knock(place, HOST_PORT), knock(place, STAGE_PORT));
    let stage = deep == vibebird_remote::Kind::Desktop;
    let known = matches!(kind, vibebird_remote::Kind::Desktop | vibebird_remote::Kind::Server);
    let (kind, about) = match (known, stage) {
        (true, _) => (kind, about),
        (false, true) => (vibebird_remote::Kind::Desktop, more),
        (false, false) => {
            let (ssh, about) = knock(place, SSH).await;
            (if ssh == vibebird_remote::Kind::Silent { kind } else { ssh }, about)
        }
    };
    let milliseconds = about.trip.as_secs_f32() * 1000.;
    Ok(Found { kind: kind.into(), stage, system: about.system, version: about.version, milliseconds })
}

fn is_netbird(address: &IpAddr) -> bool {
    matches!(address, IpAddr::V4(address) if address.octets()[0] == 100 && (64..128).contains(&address.octets()[1]))
}

#[uniffi::export]
pub fn netbird_address() -> Option<String> {
    let all = if_addrs::get_if_addrs().unwrap_or_default();
    let tunnel = |name: &str| ["utun", "wt", "wg"].iter().any(|start| name.starts_with(start)) || cfg!(windows);
    all.into_iter().filter(|link| tunnel(&link.name)).map(|link| link.ip()).find(is_netbird).map(|address| address.to_string())
}
