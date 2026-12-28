use std::collections::HashMap;
use std::time::Instant;
use vibebird_link::Device;
use vibebird_remote::Kind;

#[derive(Clone, PartialEq)]
pub struct Target {
    pub name: String,
    pub address: String,
    pub vibebird: bool,
    pub desktop: bool,
    pub deep: bool,
    pub stage: bool,
}

#[derive(Clone, PartialEq)]
pub struct Item {
    pub target: Target,
    pub online: bool,
    pub linked: bool,
    pub relayed: bool,
    pub latency: f64,
}

impl Target {
    pub fn key(&self) -> String {
        if self.stage { format!("{}/bildschirm", self.address) } else { self.address.clone() }
    }

    pub fn place(&self) -> String {
        #[cfg(feature = "demo")]
        return crate::demo::place(&self.address);
        #[cfg(not(feature = "demo"))]
        self.address.clone()
    }

    pub fn is_phone(&self) -> bool {
        let name = self.name.to_lowercase();
        ["iphone", "ipad", "android", "pixel"].iter().any(|part| name.contains(part))
    }

    pub fn icon(&self) -> &'static str {
        match (self.is_phone(), self.desktop) {
            (true, _) => "phone",
            (_, true) => "mon",
            _ => "server",
        }
    }
}

impl Item {
    pub fn state(&self) -> String {
        match (self.online, self.linked) {
            (false, _) => "Offline".into(),
            (true, false) => "Online".into(),
            (true, true) if self.latency < 0.05 => "Verbunden".into(),
            (true, true) if self.latency < 1.0 => "< 1 ms".into(),
            (true, true) => format!("{:.0} ms", self.latency),
        }
    }

    pub fn way(&self) -> &'static str {
        match (self.online, self.linked, self.relayed) {
            (false, ..) => "Offline",
            (_, false, _) => "Online",
            (.., true) => "Über Relay verbunden",
            _ => "Direkt verbunden",
        }
    }
}

pub struct Seen {
    pub asked: Instant,
    kind: Option<Kind>,
    alive: bool,
    deep: bool,
}

impl Seen {
    pub fn new() -> Self {
        Self { asked: Instant::now(), kind: None, alive: false, deep: false }
    }

    pub fn answered(&mut self, kind: Kind, stage: Kind) {
        self.deep = stage == Kind::Desktop;
        self.alive = kind != Kind::Silent || self.deep;
        if kind != Kind::Silent {
            self.kind = Some(kind);
        }
    }
}

pub fn all(devices: Vec<Device>) -> Vec<Device> {
    #[cfg(feature = "mirror")]
    let devices =
        [devices.clone(), vec![Device { address: "127.0.0.1".into(), name: "spiegel".into(), linked: true, ..devices[0].clone() }]].concat();
    devices
}

pub fn items(devices: &[Device], seen: &HashMap<String, Seen>) -> Vec<Item> {
    let mut items: Vec<Item> = devices.iter().map(|device| item(device, seen.get(&device.address))).collect();
    items.sort_by_key(|item| (!item.online, item.target.name.to_lowercase()));
    items
}

fn item(device: &Device, seen: Option<&Seen>) -> Item {
    let kind = seen.and_then(|seen| seen.kind);
    #[cfg(feature = "demo")]
    let kind = crate::demo::kind(&device.name).or(kind);
    let deep = seen.is_some_and(|seen| seen.deep);
    let target = Target {
        name: device.name.clone(),
        address: device.address.clone(),
        vibebird: deep || matches!(kind, Some(Kind::Desktop | Kind::Server)),
        desktop: deep || kind == Some(Kind::Desktop),
        deep,
        stage: false,
    };
    Item {
        target,
        online: device.linked || seen.is_some_and(|seen| seen.alive),
        linked: device.linked,
        relayed: device.relayed,
        latency: device.latency_ms,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(name: &str, address: &str, linked: bool) -> Device {
        Device { name: name.into(), address: address.into(), linked, relayed: false, latency_ms: 0.0 }
    }

    fn seen(kinds: &[Kind]) -> Seen {
        let mut seen = Seen::new();
        kinds.iter().for_each(|kind| seen.answered(*kind, Kind::Silent));
        seen
    }

    #[test]
    fn online_devices_come_first_and_silence_keeps_what_was_learned() {
        let devices = [device("Zug", "1", true), device("alt", "2", false), device("Bus", "3", false), device("pc", "4", false)];
        let known = HashMap::from([("3".to_string(), seen(&[Kind::Server])), ("4".to_string(), seen(&[Kind::Desktop, Kind::Silent]))]);
        let found = items(&devices, &known);
        let names: Vec<_> = found.iter().map(|item| (item.target.name.as_str(), item.online, item.target.vibebird, item.target.desktop)).collect();
        assert_eq!(names, [("Bus", true, true, false), ("Zug", true, false, false), ("alt", false, false, false), ("pc", false, true, true)]);
    }
}
