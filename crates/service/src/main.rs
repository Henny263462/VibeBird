#![windows_subsystem = "windows"]

#[cfg(windows)]
mod fetch;
#[cfg(windows)]
mod install;
#[cfg(windows)]
mod launch;
#[cfg(windows)]
mod old;
#[cfg(windows)]
mod place;
#[cfg(windows)]
mod renew;
#[cfg(windows)]
mod signature;
#[cfg(windows)]
mod stage;
#[cfg(windows)]
mod update;
#[cfg(windows)]
mod watch;

#[cfg(windows)]
fn main() {
    let given: Vec<String> = std::env::args().skip(1).collect();
    let done = match given.first().map(String::as_str) {
        Some("install") => install::install(given.get(1).map(String::as_str), given.iter().any(|word| word == "--screen")),
        Some("allow") => install::allow(given.get(1).is_some_and(|word| word == "on")),
        Some("screen") => stage::run(),
        Some("remove") => install::remove(),
        Some("run") => watch::run(),
        Some("version") => {
            println!("{}", renew::VERSION);
            Ok(())
        }
        Some("fetch") => fetch::fetch(std::path::Path::new(&given[1])).map(|_| ()),
        _ => Err("install, remove, allow oder run".into()),
    };
    if let Err(problem) = done {
        place::note(&problem);
        std::process::exit(1);
    }
}

#[cfg(not(windows))]
fn main() {}
