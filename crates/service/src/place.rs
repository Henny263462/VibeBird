use std::io::Write;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;

pub type Done<T = ()> = Result<T, String>;

const NO_WINDOW: u32 = 0x0800_0000;
const LOG_LIMIT: u64 = 256 * 1024;

pub const NETBIRD: &str = "netbird.exe";
pub const TUNNEL: &str = "wintun.dll";

fn known(variable: &str, otherwise: &str) -> PathBuf {
    std::env::var_os(variable).map_or_else(|| otherwise.into(), PathBuf::from)
}

pub fn programs() -> PathBuf {
    known("ProgramFiles", r"C:\Program Files")
}

pub fn own() -> PathBuf {
    programs().join("VibeBird")
}

pub fn netbird() -> PathBuf {
    own().join("NetBird")
}

pub fn system(program: &str) -> PathBuf {
    known("SystemRoot", r"C:\Windows").join("System32").join(program)
}

pub fn say(command: &mut Command) -> Done<String> {
    let name = command.get_program().to_string_lossy().into_owned();
    let output = command.creation_flags(NO_WINDOW).output().map_err(|error| format!("{name}: {error}"))?;
    let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
    if output.status.success() {
        return Ok(text);
    }
    Err(format!("{name}: {} {text} {}", output.status, String::from_utf8_lossy(&output.stderr).trim()))
}

pub fn note(text: &str) {
    let path = own().join("service.log");
    if path.metadata().is_ok_and(|found| found.len() > LOG_LIMIT) {
        let _ = std::fs::remove_file(&path);
    }
    let seconds = std::time::UNIX_EPOCH.elapsed().unwrap_or_default().as_secs();
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(file, "{seconds} {text}");
    }
}

pub trait Explain<T> {
    fn explain(self, what: &str) -> Done<T>;
}

impl<T, E: std::fmt::Display> Explain<T> for Result<T, E> {
    fn explain(self, what: &str) -> Done<T> {
        self.map_err(|error| format!("{what}: {error}"))
    }
}
