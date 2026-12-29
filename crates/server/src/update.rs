use vibebird_speech::fill;
use crate::setup::tell;
use std::path::Path;
use std::process::Command;

const FOLDER: &str = "{{ index .Config.Labels \"com.docker.compose.project.working_dir\" }}";
const FILES: &str = "{{ index .Config.Labels \"com.docker.compose.project.config_files\" }}";
const IMAGE: &str = "{{ .Config.Image }}";

fn read(program: &str, words: &[&str]) -> Option<String> {
    let output = Command::new(program).args(words).output().ok()?;
    output.status.success().then(|| String::from_utf8_lossy(&output.stdout).trim().to_string())
}

pub fn update() -> Result<(), String> {
    if Path::new("/usr/bin/netbird").exists() && Path::new("/usr/bin/apt-get").exists() {
        tell("apt-get", &["update", "-q"])?;
        return tell("apt-get", &["install", "-q", "-y", "--only-upgrade", "netbird"]);
    }
    let names = read("docker", &["ps", "--format", "{{.Names}}"]).unwrap_or_default();
    for name in names.lines() {
        let look = |format: &str| read("docker", &["inspect", "--format", format, name]).unwrap_or_default();
        let image = look(IMAGE);
        if image != "netbirdio/netbird:latest" {
            continue;
        }
        let (folder, files) = (look(FOLDER), look(FILES));
        if folder.is_empty() || files.is_empty() {
            println!("{}", fill("{} gehört zu keinem Compose-Projekt und bleibt, wie es ist.", &[&name]));
            continue;
        }
        let mut compose = vec!["compose", "--project-directory", &folder];
        files.split(',').for_each(|file| compose.extend(["-f", file]));
        tell("docker", &[&compose[..], &["pull", "-q"]].concat())?;
        tell("docker", &[&compose[..], &["up", "-d"]].concat())?;
    }
    Ok(())
}
