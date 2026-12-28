use crate::{PROGRAM, folder, install, stop};
use std::process::{Child, Command};
use std::time::Duration;

const BEFORE: &str = "vibebird.vorher";
const TRIAL: Duration = Duration::from_secs(10);

fn start(shown: bool) -> Option<Child> {
    let mut app = Command::new(folder().join(PROGRAM));
    if !shown {
        app.arg("--hidden");
    }
    app.spawn().ok()
}

fn stays(app: Option<Child>) -> bool {
    let Some(mut app) = app else { return false };
    std::thread::sleep(TRIAL);
    !matches!(app.try_wait(), Ok(Some(ended)) if !ended.success())
}

pub fn run(wanted: bool, shown: bool) {
    let (program, before) = (folder().join(PROGRAM), folder().join(BEFORE));
    let ran = stop() || wanted;
    let _ = std::fs::copy(&program, &before);
    let installed = install().is_ok();
    let works = !ran || stays(start(shown));
    if !works && before.exists() {
        stop();
        let _ = std::fs::copy(&before, &program);
        start(shown);
    }
    let _ = std::fs::remove_file(before);
    if !installed || !works {
        std::process::exit(1);
    }
}
