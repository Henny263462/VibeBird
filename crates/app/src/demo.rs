use crate::saved::Met;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use vibebird_link::{Device, Network, Overview, Profile, State};
use vibebird_remote::{Kind, Lan};

const DEVICES: [(&str, &str, bool, bool, f64); 6] = [
    ("Arbeitszimmer", "100.64.0.11", true, false, 4.2),
    ("Laptop", "100.64.0.12", true, false, 11.),
    ("Heimserver", "100.64.0.20", true, false, 3.1),
    ("Webserver", "100.64.0.21", true, true, 24.),
    ("iPhone", "100.64.0.31", true, false, 38.),
    ("Wohnzimmer", "100.64.0.14", false, false, 0.),
];

pub static OFF: AtomicBool = AtomicBool::new(false);

pub fn dress(now: Overview) -> Overview {
    let device = |(name, address, linked, relayed, latency_ms): (&str, &str, bool, bool, f64)| Device {
        name: name.into(),
        address: address.into(),
        linked,
        relayed,
        latency_ms,
        received: (latency_ms * 300_000_000.) as u64,
        sent: (latency_ms * 80_000_000.) as u64,
    };
    Overview {
        state: if OFF.load(Relaxed) { State::Off } else { State::Connected },
        name: "Notebook".into(),
        address: "100.64.0.2".into(),
        server: "https://netbird.example.com".into(),
        devices: DEVICES.map(device).into(),
        ..now
    }
}

pub fn exits() -> Vec<Network> {
    let exit = |id: &str| Network { id: id.into(), range: "0.0.0.0/0".into(), domains: Vec::new(), selected: false };
    vec![exit("Exit-Zuhause"), exit("Exit-Server")]
}

pub fn profiles() -> Vec<Profile> {
    let profile = |name: &str, active| Profile { name: name.into(), active, id: name.to_lowercase() };
    vec![profile("Privat", true), profile("Schule", false)]
}

pub fn place(address: &str) -> String {
    if address == "100.64.0.11" { "127.0.0.1".into() } else { address.into() }
}

pub fn own(_: std::net::IpAddr) -> std::net::IpAddr {
    std::net::Ipv4Addr::LOCALHOST.into()
}

pub fn met(name: &str) -> Met {
    let system = match name {
        "Arbeitszimmer" | "Laptop" | "spiegel" => "Windows 11",
        "Wohnzimmer" => "Windows 10",
        "Heimserver" => "Debian 13",
        "Webserver" => "Ubuntu 24.04",
        _ => return Met::default(),
    };
    Met { system: system.into(), version: env!("CARGO_PKG_VERSION").into(), last: crate::device::now() - 90_000, lans: lans(name) }
}

fn lans(name: &str) -> Vec<Lan> {
    let lan = Lan { mac: [2, 0, 0, 0, 0, 20], address: [203, 0, 113, 20].into(), prefix: 24 };
    if name == "Wohnzimmer" { vec![lan] } else { Vec::new() }
}

pub fn kind(name: &str) -> Option<Kind> {
    match name {
        "Arbeitszimmer" | "Laptop" | "Wohnzimmer" | "spiegel" => Some(Kind::Desktop),
        "Heimserver" | "Webserver" => Some(Kind::Server),
        _ => Some(Kind::Plain),
    }
}
