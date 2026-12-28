use vibebird_link::{Device, Overview};
use vibebird_remote::Kind;

const DEVICES: [(&str, &str, bool, bool, f64); 6] = [
    ("Arbeitszimmer", "100.64.0.11", true, false, 4.2),
    ("Laptop", "100.64.0.12", true, false, 11.),
    ("Heimserver", "100.64.0.20", true, false, 3.1),
    ("Webserver", "100.64.0.21", true, true, 24.),
    ("iPhone", "100.64.0.31", true, false, 38.),
    ("Wohnzimmer", "100.64.0.14", false, false, 0.),
];

pub fn dress(now: Overview) -> Overview {
    let device = |(name, address, linked, relayed, latency_ms): (&str, &str, bool, bool, f64)| Device {
        name: name.into(),
        address: address.into(),
        linked,
        relayed,
        latency_ms,
    };
    Overview {
        name: "Notebook".into(),
        address: "100.64.0.2".into(),
        server: "https://netbird.example.com".into(),
        devices: DEVICES.map(device).into(),
        ..now
    }
}

pub fn place(address: &str) -> String {
    if address == "100.64.0.11" { "127.0.0.1".into() } else { address.into() }
}

pub fn kind(name: &str) -> Option<Kind> {
    match name {
        "Arbeitszimmer" | "Laptop" | "Wohnzimmer" => Some(Kind::Desktop),
        "Heimserver" | "Webserver" => Some(Kind::Server),
        _ => Some(Kind::Plain),
    }
}
