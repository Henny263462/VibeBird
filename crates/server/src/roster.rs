use serde::Deserialize;
use std::process::Command;
use vibebird_remote::Peer;

const ASK: [&str; 2] = ["status", "--json"];

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Known {
    fqdn: String,
    netbird_ip: String,
    status: String,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Peers {
    details: Vec<Known>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Status {
    peers: Peers,
    #[serde(flatten)]
    own: Known,
}

fn run(program: &str, words: &[&str]) -> Option<String> {
    let output = Command::new(program).args(words).output().ok()?;
    output.status.success().then(|| String::from_utf8_lossy(&output.stdout).into_owned())
}

pub fn peers() -> Vec<Peer> {
    if let Some(text) = run("netbird", &ASK) {
        return read(&text);
    }
    let all = run("docker", &["ps", "--format", "{{.Names}} {{.Image}}"]).unwrap_or_default();
    let boxes = all.lines().filter_map(|line| line.split_once(' ')).filter(|(_, image)| image.starts_with("netbirdio/netbird:"));
    boxes.into_iter().find_map(|(name, _)| run("docker", &["exec", name, "netbird", ASK[0], ASK[1]])).map(|text| read(&text)).unwrap_or_default()
}

fn read(text: &str) -> Vec<Peer> {
    let Ok(status) = serde_json::from_str::<Status>(text) else { return Vec::new() };
    let peer = |known: Known, own: bool| Peer {
        name: known.fqdn.split('.').next().unwrap_or_default().into(),
        address: known.netbird_ip.split('/').next().unwrap_or_default().into(),
        linked: own || known.status == "Connected",
        own,
    };
    let others = status.peers.details.into_iter().map(|known| peer(known, false));
    std::iter::once(peer(status.own, true)).chain(others).filter(|peer| !peer.address.is_empty()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_status_of_netbird_becomes_a_list() {
        let text = r#"{"peers":{"total":1,"details":[{"fqdn":"pc.netbird.selfhosted","netbirdIp":"100.64.0.2","status":"Connected","latency":5}]},
            "netbirdIp":"100.64.0.1/16","fqdn":"server.netbird.selfhosted","daemonVersion":"0.86.0"}"#;
        let peer = |name: &str, address: &str, own| Peer { name: name.into(), address: address.into(), linked: true, own };
        assert_eq!(read(text), [peer("server", "100.64.0.1", true), peer("pc", "100.64.0.2", false)]);
        assert!(read("").is_empty() && read("{}").is_empty());
    }
}
