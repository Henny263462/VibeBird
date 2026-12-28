use crate::fetch::fetch;
use crate::place::{Done, Explain, NETBIRD, TUNNEL, netbird, note, own, say, system};
use crate::update::{begin, tell};
use crate::{old, place, stage};
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::time::Duration;

const PROGRAM: &str = "vibebird-service.exe";
const NAME: &str = "VibeBird";
const SCREEN: &str = "VibeBird Bildschirm";

fn control(words: &str) -> Done<String> {
    say(Command::new(system("sc.exe")).raw_arg(words))
}

fn firewall(words: &str) -> Done<String> {
    say(Command::new(system("netsh.exe")).raw_arg(format!("advfirewall firewall {words}")))
}

pub fn allow(on: bool) -> Done {
    let _ = firewall(&format!("delete rule name=\"{SCREEN}\""));
    if on {
        let program = own().join(PROGRAM);
        let words = r#"dir=in action=allow protocol=TCP localport=22623 remoteip=100.64.0.0/10"#;
        firewall(&format!(r#"add rule name="{SCREEN}" {words} program="{}""#, program.display()))?;
    }
    stage::allow(on)
}

pub fn install(app: Option<&str>, screen: bool) -> Done {
    std::fs::create_dir_all(own()).explain("Ordner")?;
    if !netbird().join(NETBIRD).exists() {
        let fresh = own().join("Neu");
        let version = fetch(&fresh)?;
        old::remove()?;
        std::fs::create_dir_all(netbird()).explain("Ordner")?;
        for name in [NETBIRD, TUNNEL] {
            std::fs::rename(fresh.join(name), netbird().join(name)).explain(name)?;
        }
        let _ = std::fs::remove_dir_all(fresh);
        note(&format!("NetBird {version} eingerichtet"));
    }
    if !tell(&["service", "status"]).is_ok_and(|text| text.to_lowercase().contains("running")) {
        begin()?;
    }
    if let Some(app) = app {
        let _ = firewall("delete rule name=VibeBird");
        firewall(&format!(r#"add rule name=VibeBird dir=in action=allow protocol=TCP localport=22622 remoteip=100.64.0.0/10 program="{app}""#))?;
    }
    let _ = control(&format!("stop {NAME}"));
    let target = own().join(PROGRAM);
    let mut copied = Ok(0);
    for _ in 0..20 {
        copied = std::fs::copy(std::env::current_exe().explain("Programm")?, &target);
        if copied.is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_millis(500));
    }
    copied.explain(PROGRAM)?;
    if screen {
        allow(true)?;
    }
    if control(&format!("query {NAME}")).is_err() {
        control(&format!(r#"create {NAME} binPath= "\"{}\" run" start= auto DisplayName= VibeBird"#, target.display()))?;
        control(&format!("failure {NAME} reset= 86400 actions= restart/60000/restart/60000//"))?;
    }
    control(&format!("start {NAME}")).map(|_| ())
}

pub fn remove() -> Done {
    let _ = control(&format!("stop {NAME}"));
    let _ = control(&format!("delete {NAME}"));
    let _ = firewall("delete rule name=VibeBird");
    let _ = allow(false);
    let _ = std::fs::remove_dir_all(stage::private());
    if netbird().join(NETBIRD).exists() {
        let _ = tell(&["service", "stop"]);
        let _ = tell(&["service", "uninstall"]);
    }
    std::thread::sleep(Duration::from_secs(3));
    std::fs::remove_dir_all(place::own()).explain("Ordner")
}
