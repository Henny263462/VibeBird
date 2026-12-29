#[cfg(unix)]
mod mail;
#[cfg(unix)]
mod renew;
#[cfg(unix)]
mod roster;
#[cfg(unix)]
mod setup;
#[cfg(unix)]
mod update;

#[cfg(unix)]
mod run;

#[cfg(unix)]
use vibebird_speech::say;

#[cfg(unix)]
fn help() -> &'static str {
    say(
        "VibeBird für Server

  sudo vibebird-server install --user NAME --from ADRESSE[,ADRESSE]
  sudo vibebird-server remove

--user  Als dieser Benutzer öffnen sich Konsole und Dateien.
--from  Nur diese NetBird-Adressen dürfen herein, ohne Passwort.",
    )
}

#[cfg(unix)]
fn main() {
    vibebird_speech::begin("");
    let given: Vec<String> = std::env::args().skip(1).collect();
    let value = |name: &str| given.iter().position(|word| word == name).and_then(|index| given.get(index + 1)).cloned();
    let done = match (given.first().map(String::as_str), value("--user"), value("--from")) {
        (Some("install"), Some(user), Some(from)) => setup::install(&user, &from),
        (Some("remove"), ..) => setup::remove(),
        (Some("run"), _, Some(from)) => run::run(&from),
        (Some("update"), ..) => update::update().and(renew::renew()),
        (Some("version"), ..) => {
            println!("{}", renew::VERSION);
            Ok(())
        }
        _ => Err(help().into()),
    };
    if let Err(problem) = done {
        eprintln!("{problem}");
        std::process::exit(1);
    }
}

#[cfg(not(unix))]
fn main() {}
