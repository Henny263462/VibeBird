use vibebird_speech::say;
use crate::saved::Met;
use std::collections::{BTreeMap, HashMap};
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use vibebird_link::Device;
use vibebird_remote::{About, Kind};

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
    pub received: u64,
    pub sent: u64,
    pub met: Met,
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

    pub fn picks_up(&self) -> bool {
        let name = self.name.to_lowercase();
        !self.vibebird && ["iphone", "ipad"].iter().any(|part| name.contains(part))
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
    pub fn takes_post(&self) -> bool {
        self.target.picks_up() || (self.online && self.target.vibebird)
    }

    pub fn state(&self) -> String {
        match (self.online, self.linked) {
            (false, _) => say("Offline").into(),
            (true, false) => say("Online").into(),
            (true, true) if self.latency < 0.05 => say("Verbunden").into(),
            (true, true) if self.latency < 1.0 => "< 1 ms".into(),
            (true, true) => format!("{:.0} ms", self.latency),
        }
    }

    pub fn way(&self) -> &'static str {
        match (self.online, self.linked, self.relayed) {
            (false, ..) => say("Offline"),
            (_, false, _) => say("Online"),
            (.., true) => say("Über Relay verbunden"),
            _ => say("Direkt verbunden"),
        }
    }
}

pub struct Seen {
    pub asked: Instant,
    kind: Option<Kind>,
    alive: bool,
    deep: bool,
    about: About,
}

impl Seen {
    pub fn new() -> Self {
        Self { asked: Instant::now(), kind: None, alive: false, deep: false, about: About::default() }
    }

    pub fn learned(&self, met: &Met) -> Option<Met> {
        let now = now();
        let fresh = !self.about.system.is_empty() && (self.about.system != met.system || self.about.version != met.version);
        let met = if fresh { Met { system: self.about.system.clone(), version: self.about.version.clone(), last: met.last } } else { met.clone() };
        (self.alive && (fresh || now > met.last + 300)).then_some(Met { last: now, ..met })
    }

    pub fn answered(&mut self, kind: Kind, stage: Kind, about: About) {
        if !about.system.is_empty() {
            self.about = about;
        }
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

pub fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |passed| passed.as_secs())
}

pub fn items(devices: &[Device], seen: &HashMap<String, Seen>, met: &BTreeMap<String, Met>) -> Vec<Item> {
    let mut items: Vec<Item> = devices.iter().map(|device| item(device, seen.get(&device.address), met.get(&device.address))).collect();
    items.sort_by_key(|item| (!item.online, item.target.name.to_lowercase()));
    items
}

fn item(device: &Device, seen: Option<&Seen>, met: Option<&Met>) -> Item {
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
        received: device.received,
        sent: device.sent,
        #[cfg(feature = "demo")]
        met: met.cloned().unwrap_or_else(|| crate::demo::met(&device.name)),
        #[cfg(not(feature = "demo"))]
        met: met.cloned().unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(name: &str, address: &str, linked: bool) -> Device {
        Device { name: name.into(), address: address.into(), linked, relayed: false, latency_ms: 0.0, received: 0, sent: 0 }
    }

    fn seen(kinds: &[Kind]) -> Seen {
        let mut seen = Seen::new();
        kinds.iter().for_each(|kind| seen.answered(*kind, Kind::Silent, About::default()));
        seen
    }

    #[test]
    fn online_devices_come_first_and_silence_keeps_what_was_learned() {
        let devices = [device("Zug", "1", true), device("alt", "2", false), device("Bus", "3", false), device("pc", "4", false)];
        let known = HashMap::from([("3".to_string(), seen(&[Kind::Server])), ("4".to_string(), seen(&[Kind::Desktop, Kind::Silent]))]);
        let found = items(&devices, &known, &BTreeMap::new());
        let names: Vec<_> = found.iter().map(|item| (item.target.name.as_str(), item.online, item.target.vibebird, item.target.desktop)).collect();
        assert_eq!(names, [("Bus", true, true, false), ("Zug", true, false, false), ("alt", false, false, false), ("pc", false, true, true)]);
    }

    #[test]
    fn systems_and_last_visits_are_remembered() {
        let mut seen = Seen::new();
        assert_eq!(seen.learned(&Met::default()), None);
        seen.answered(Kind::Server, Kind::Silent, About { system: "Ubuntu 24.04".into(), version: "1.0".into(), ..Default::default() });
        let met = seen.learned(&Met::default()).unwrap();
        assert_eq!((met.system.as_str(), met.version.as_str(), met.last > 0), ("Ubuntu 24.04", "1.0", true));
        assert_eq!(seen.learned(&met), None);
        assert!(seen.learned(&Met { last: met.last - 400, ..met }).is_some());
    }
}
