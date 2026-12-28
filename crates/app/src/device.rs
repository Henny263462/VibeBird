use vibebird_link::Device;

pub const SUFFIX: &str = "-vibebird";

#[derive(Clone, PartialEq)]
pub struct Target {
    pub name: String,
    pub address: String,
    pub vibebird: bool,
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
    pub fn is_phone(&self) -> bool {
        let name = self.name.to_lowercase();
        ["iphone", "ipad", "android", "pixel"].iter().any(|part| name.contains(part))
    }

    pub fn icon(&self) -> &'static str {
        match (self.is_phone(), self.vibebird) {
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

pub fn items(devices: &[Device]) -> Vec<Item> {
    let mut items: Vec<Item> = devices.iter().map(item).collect();
    let twins: Vec<String> = items.iter().filter(|item| item.target.vibebird).map(|item| item.target.name.clone()).collect();
    items.retain(|item| item.target.vibebird || !twins.contains(&item.target.name));
    items.sort_by(|left, right| {
        right.online.cmp(&left.online).then_with(|| left.target.name.to_lowercase().cmp(&right.target.name.to_lowercase()))
    });
    items
}

fn item(device: &Device) -> Item {
    let (name, vibebird) = match device.name.split_once(SUFFIX) {
        Some((name, _)) => (name.to_string(), true),
        None => (device.name.clone(), false),
    };
    Item {
        target: Target { name, address: device.address.clone(), vibebird },
        online: device.online,
        linked: device.linked,
        relayed: device.relayed,
        latency: device.latency_ms,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn device(name: &str, online: bool) -> Device {
        Device { name: name.into(), address: "100.64.0.1".into(), online, linked: false, relayed: false, latency_ms: 0.0 }
    }

    #[test]
    fn vibebird_replaces_its_twin_and_online_comes_first() {
        let found = items(&[device("zug", true), device("alt", false), device("laptop", true), device("laptop-vibebird", true)]);
        let names: Vec<_> = found.iter().map(|item| (item.target.name.as_str(), item.target.vibebird)).collect();
        assert_eq!(names, [("laptop", true), ("zug", false), ("alt", false)]);
    }
}
